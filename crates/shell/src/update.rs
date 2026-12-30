//! Personal releases only. Keep a read lock on the checked image until an explicit
//! update or a quiet moment. The previous binary supervises startup and can roll back.
use crate::jobs::{Link, Msg};
use crate::{guard, win};
use smooth_core::i18n::tr;
use smooth_core::release::{self, Memory, Release, Version, LARGEST, REPO};
use smooth_core::store;
use smooth_platform::util::{sha256, thread};
use smooth_platform::web;
use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use windows::core::HSTRING;
use windows::Win32::Storage::FileSystem::{MoveFileW, FILE_SHARE_READ};
use windows::Win32::System::Threading::{CREATE_NEW_PROCESS_GROUP, CREATE_NO_WINDOW, DETACHED_PROCESS};

pub enum Answer {
    Newest(Release),
    Nothing,
    Silence,
    Invalid,
}

pub fn memory_file() -> PathBuf {
    crate::app::file("update.json")
}
fn blocked_file() -> PathBuf {
    crate::app::file("rolled-back.txt")
}
/// The one-time message in update.json is consumed on start. The block must last
/// across restarts until a later release arrives or the user explicitly retries.
pub fn blocked() -> Option<Version> {
    Version::parse(&fs::read_to_string(blocked_file()).ok()?)
}

pub fn look(link: &Link, manual: bool) {
    let link = link.clone();
    thread("update", move || {
        let reply = match web::get(&format!("https://api.github.com/repos/{REPO}/releases/latest")) {
            Ok(t) => release::read(&t).map_or(Answer::Invalid, Answer::Newest),
            Err(e) if web::missing(&e) => Answer::Nothing,
            Err(_) => Answer::Silence,
        };
        link.send(Msg::Release(reply, manual));
    });
}

pub fn fetch(link: &Link, r: Release, manual: bool) {
    let link = link.clone();
    thread("update", move || {
        let result = bytes(&link, &r).and_then(|b| {
            let exe = std::env::current_exe().map_err(change_error)?;
            prepare(&exe, &b, &r)
        });
        link.send(Msg::Prepared(result, manual));
    });
}
fn bytes(link: &Link, r: &Release) -> Result<Vec<u8>, String> {
    let mut told = 0;
    let part = |n: usize| {
        let p = (n as u64 * 100 / r.size.max(1)).min(100);
        if p >= told + 2 {
            told = p;
            link.send(Msg::Fetched(p as f32 / 100.0));
        }
    };
    web::fetch(&r.url, r.size.min(LARGEST) as usize, part).map_err(|e| e.message())
}

fn change_error(e: impl std::fmt::Display) -> String {
    format!("{} {e}", tr("Smooth cannot change its own file:"))
}
fn bad_file() -> String {
    tr("What arrived is not what was published").into()
}
fn valid_hash(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|c| c.is_ascii_hexdigit())
}
fn hash(file: &Path) -> Option<String> {
    let meta = file.symlink_metadata().ok()?;
    if !meta.is_file() || meta.len() > LARGEST {
        return None;
    }
    let h = sha256(&fs::read(file).ok()?);
    valid_hash(&h).then_some(h)
}
fn backup(exe: &Path, digest: &str) -> PathBuf {
    exe.with_extension(format!("sdp-backup-{digest}.exe"))
}
fn next(exe: &Path) -> PathBuf {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_nanos();
    exe.with_extension(format!("sdp-{}-{now}.exe", std::process::id()))
}
/// MoveFileW always fails when 'to' exists. A colliding filename must never be overwritten.
fn move_to(from: &Path, to: &Path) -> Result<(), String> {
    unsafe { MoveFileW(&HSTRING::from(from.as_os_str()), &HSTRING::from(to.as_os_str())) }.map_err(change_error)
}

pub struct Prepared {
    file: PathBuf,
    lock: Option<File>,
    current: PathBuf,
    before: String,
    sum: String,
    version: Version,
    remove: bool,
}
impl Drop for Prepared {
    fn drop(&mut self) {
        self.lock.take();
        if self.remove {
            let _ = fs::remove_file(&self.file);
        }
    }
}

fn prepare(exe: &Path, bytes: &[u8], r: &Release) -> Result<Prepared, String> {
    if r.version <= Version::own() || !valid_hash(&r.sum) || !(1..=LARGEST).contains(&r.size) || bytes.len() as u64 != r.size || sha256(bytes) != r.sum {
        return Err(bad_file());
    }
    let before = hash(exe).ok_or_else(bad_file)?;
    let path = next(exe);
    let mut f = File::create_new(&path).map_err(change_error)?;
    let mut new = Prepared { file: path, lock: None, current: exe.into(), before, sum: r.sum.clone(), version: r.version, remove: true };
    let written = f.write_all(bytes).and_then(|_| f.sync_all());
    drop(f);
    written.map_err(change_error)?;
    // No writes or renames while the image waits. Verify disk contents before launching the probe.
    new.lock = Some(OpenOptions::new().read(true).share_mode(FILE_SHARE_READ.0).open(&new.file).map_err(change_error)?);
    if hash(&new.file).as_ref() != Some(&new.sum) {
        return Err(bad_file());
    }
    if says(&new.file).as_deref() != Some(&format!("{} {}", smooth_core::APP, r.version)) {
        return Err(tr("The new version does not start on this computer").into());
    }
    Ok(new)
}

impl Prepared {
    /// Only the short commit runs on the UI thread. A quit/restore command cannot
    /// interrupt the pair of renames, and the old instance still saves normally.
    pub fn install(mut self, trial: bool) -> Result<(), String> {
        let exe = &self.current;
        let old = backup(exe, &self.before);
        // Another installation may have replaced our path while this release waited for idle.
        if hash(exe).as_ref() != Some(&self.before) {
            return Err(bad_file());
        }
        if guard::tools_running() {
            return Err(tr("Close the built-in file manager and Task Manager first.").into());
        }
        move_to(exe, &old)?;
        self.lock.take();
        if let Err(e) = move_to(&self.file, exe) {
            move_to(&old, exe)?;
            return Err(e);
        }
        self.remove = false;
        let started = Command::new(&old)
            .args(["--handover", &std::process::id().to_string(), &self.version.to_string(), &self.sum])
            .args(trial.then_some("--try"))
            .creation_flags(CREATE_NEW_PROCESS_GROUP.0 | DETACHED_PROCESS.0)
            .spawn();
        if let Err(e) = started {
            restore(exe, &old, &self.sum)?;
            return Err(e.to_string());
        }
        Ok(())
    }
}

fn restore(exe: &Path, old: &Path, expected: &str) -> Result<(), String> {
    let failed = next(exe);
    move_to(exe, &failed)?;
    if let Err(e) = move_to(old, exe) {
        let _ = move_to(&failed, exe);
        return Err(e);
    }
    // Preserve any unexpected content that another installer put here in the meantime.
    if hash(&failed).as_deref() == Some(expected) {
        let _ = fs::remove_file(failed);
    }
    Ok(())
}

/// The old code and its guard may still be running. Only remove the precise backup
/// given to this launch, and only when it still contains the image we put there.
const PREVIOUS: &str = "SMOOTH_PERSONAL_PREVIOUS_SHA256";
pub fn clean_previous() {
    let Ok(sum) = std::env::var(PREVIOUS) else { return };
    std::env::remove_var(PREVIOUS);
    if valid_hash(&sum) {
        thread("clean-update", move || {
            std::thread::sleep(Duration::from_secs(60));
            let Ok(exe) = std::env::current_exe() else { return };
            let old = backup(&exe, &sum);
            if hash(&old) == Some(sum) {
                let _ = fs::remove_file(old);
            }
        });
    }
}

fn says(exe: &Path) -> Option<String> {
    let mut p = Command::new(exe).arg("--version").stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).creation_flags(CREATE_NO_WINDOW.0).spawn().ok()?;
    let end = wait(&mut p, Duration::from_secs(20));
    if end.is_none() {
        let _ = p.kill();
    }
    let out = p.wait_with_output().ok()?;
    end.filter(|ok| *ok).map(|_| String::from_utf8_lossy(&out.stdout).trim().to_string())
}
fn wait(p: &mut Child, time: Duration) -> Option<bool> {
    let since = Instant::now();
    loop {
        if let Ok(Some(s)) = p.try_wait() {
            return Some(s.success());
        }
        if since.elapsed() > time {
            return None;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// Invoked on a renamed copy of this exact program, never on the main executable.
/// Only start a new shell after the old one has left. Never terminate a caller-provided PID.
pub fn hand_over(pid: u32, tag: &str, sum: &str, trial: bool) {
    let Some(version) = Version::parse(tag).filter(|v| *v > Version::own()) else { return };
    let Ok(me) = std::env::current_exe() else { return };
    let Some(before) = hash(&me) else { return };
    let exe = me.with_extension("").with_extension("exe");
    if pid == 0 || backup(&exe, &before) != me || !valid_hash(sum) || !guard::ended(pid, Duration::from_secs(40)) {
        return;
    }
    let start = || {
        let mut c = Command::new(&exe);
        c.args(trial.then_some("--try")).creation_flags(CREATE_NEW_PROCESS_GROUP.0 | DETACHED_PROCESS.0);
        c
    };
    let good = hash(&exe).as_deref() == Some(sum)
        && start().env(PREVIOUS, &before).spawn().is_ok_and(|mut p| match wait(&mut p, Duration::from_secs(25)) {
            // A deliberate, clean quit should not start the app again.
            Some(ok) => ok,
            None if win::there() => true,
            None => {
                let _ = p.kill();
                let _ = p.wait();
                false
            }
        });
    if good {
        return;
    }
    if restore(&exe, &me, sum).is_ok() {
        let mut m: Memory = store::load(&memory_file());
        m.failed = version.to_string();
        let _ = store::write_atomic(&blocked_file(), m.failed.as_bytes());
        let _ = store::save(&memory_file(), &m);
        let _ = start().spawn();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fixture() -> PathBuf {
        let dir = next(&std::env::temp_dir().join("smooth-personal"));
        fs::create_dir(&dir).unwrap();
        dir
    }
    fn release(b: &[u8]) -> Release {
        Release { version: Version(u32::MAX, 0, 0), notes: vec![], url: String::new(), size: b.len() as u64, sum: sha256(b), page: String::new() }
    }
    #[test]
    fn backup_names_keep_the_full_original_name() {
        let exe = Path::new(r"C:\Some.folder\Smooth.Desktop.exe");
        assert_eq!(backup(exe, &"1".repeat(64)).with_extension("").with_extension("exe"), exe);
        assert!(!valid_hash("../another/path"));
        assert!(!valid_hash(&"z".repeat(64)));
    }
    #[test]
    fn malformed_downloads_cannot_change_or_start_the_current_program() {
        let dir = fixture();
        let exe = dir.join("SmoothDesktopPersonal.exe");
        fs::write(&exe, b"original").unwrap();
        let b = b"not a program";
        let mut r = release(b);
        assert!(prepare(&exe, b"other", &r).is_err());
        r.sum = sha256(b"other");
        assert!(prepare(&exe, b, &r).is_err());
        r = release(b);
        assert!(prepare(&exe, b, &r).is_err());
        assert_eq!(fs::read(&exe).unwrap(), b"original");
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 1);
        fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn rollback_preserves_unrelated_neighbours_and_never_replaces_an_existing_backup() {
        let dir = fixture();
        let exe = dir.join("personal.exe");
        let old = backup(&exe, &"a".repeat(64));
        let other = dir.join("personal.old.exe");
        fs::write(&old, b"previous").unwrap();
        fs::write(&exe, b"new").unwrap();
        fs::write(&other, b"untouched").unwrap();
        assert!(move_to(&exe, &old).is_err());
        restore(&exe, &old, &sha256(b"new")).unwrap();
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 2);
        move_to(&exe, &old).unwrap();
        fs::write(&exe, b"unexpected").unwrap();
        restore(&exe, &old, &sha256(b"new")).unwrap();
        assert!(fs::read_dir(&dir).unwrap().flatten().any(|f| fs::read(f.path()).unwrap() == b"unexpected"));
        assert_eq!(fs::read(&exe).unwrap(), b"previous");
        assert_eq!(fs::read(&other).unwrap(), b"untouched");
        fs::remove_dir_all(dir).unwrap();
    }
}
