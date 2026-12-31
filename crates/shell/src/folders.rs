//! Folder destinations shared by Start, search, jump lists and the optional Windows handoff.
//! Only known locations or actual directories are passed to --files. Never forward raw switches.
use crate::parts::FILES;
use smooth_core::config::{Tool, Tools};
use smooth_core::tasks::EXPLORER;
use smooth_platform::{apps, util};
use std::path::Path;
use windows::core::HSTRING;
use windows::Win32::UI::Shell::{IShellItem, SHCreateItemFromParsingName, SIGDN_FILESYSPATH};
use winrust_common::{is_this_pc_address, launch, BIN_FOLDER as BIN, THIS_PC};

mod external;
pub use external::{enable, opened};

const NETWORK: &str = "::{F02C1A0D-BE21-4350-88B0-7367FC96EF3C}";

#[derive(Clone, Debug, Eq, PartialEq)]
struct Place {
    folder: String,
    child: Option<String>,
}

fn special(s: &str) -> Option<&'static str> {
    if is_this_pc_address(s) {
        return Some(THIS_PC);
    }
    let bare = s.get(..6).filter(|p| p.eq_ignore_ascii_case("shell:")).map_or(s, |_| &s[6..]);
    if bare.eq_ignore_ascii_case(NETWORK) || s.eq_ignore_ascii_case("shell:NetworkPlacesFolder") {
        Some(NETWORK)
    } else if bare.eq_ignore_ascii_case("::{645FF040-5081-101B-9F08-00AA002F954E}") || s.eq_ignore_ascii_case(BIN) {
        Some(BIN)
    } else {
        None
    }
}

fn directory(s: &str) -> Option<String> {
    if let Some(known) = special(s) {
        return Some(known.into());
    }
    // Resolve aliases with Windows so redirection, OneDrive and localized names work.
    let path = if s.starts_with("::{") || s.get(..6).is_some_and(|p| p.eq_ignore_ascii_case("shell:")) || s.get(..8).is_some_and(|p| p.eq_ignore_ascii_case("file:///")) {
        unsafe {
            let item: IShellItem = SHCreateItemFromParsingName(&HSTRING::from(s), None).ok()?;
            util::take(item.GetDisplayName(SIGDN_FILESYSPATH).ok()?)
        }
    } else {
        s.to_owned()
    };
    let p = Path::new(&path);
    (p.is_absolute() && p.is_dir()).then_some(path)
}

impl Place {
    fn at(folder: String) -> Self { Self { folder, child: None } }

    fn selected(path: &str) -> Option<Self> {
        let p = Path::new(path);
        if !p.is_absolute() || !p.exists() { return None; }
        let child = p.file_name()?.to_str()?.to_owned();
        Some(Self { folder: p.parent()?.to_str()?.into(), child: Some(child) })
    }

    fn open(&self, tools: &Tools) -> bool {
        if let Some(other) = tools.chosen(Tool::Files) {
            // Third-party tools have different selection switches.
            return Path::new(&self.folder).is_absolute() && Path::new(other).is_file()
                && launch::executable_args(Path::new(other), &[&self.folder]);
        }
        tools.own_files && self.built_in()
    }

    fn built_in(&self) -> bool {
        let Ok(exe) = std::env::current_exe() else { return false };
        if let Some(name) = &self.child {
            let path = Path::new(&self.folder).join(name);
            return path.to_str().is_some_and(|path| launch::executable_args(&exe, &[FILES, "--select", path]));
        }
        launch::executable_args(&exe, &[FILES, &self.folder])
    }
}

fn explorer(exe: &str) -> bool {
    ["explorer", "explorer.exe", EXPLORER].iter().any(|s| exe.eq_ignore_ascii_case(s))
        || exe.eq_ignore_ascii_case(&util::explorer())
}

/// A single destination, including a selected subdirectory. Leave multi-target or unfamiliar commands to Windows.
fn command_place(args: &str) -> Option<Place> {
    let mut rest = args.trim();
    while let Some((verb, tail)) = rest.split_once(',') {
        if !["/e", "/n", "/separate", "/reuse"].iter().any(|v| verb.trim().eq_ignore_ascii_case(v)) { break; }
        rest = tail.trim_start();
    }
    let select = rest.get(..7).is_some_and(|s| s.eq_ignore_ascii_case("/select"))
        && rest.as_bytes().get(7).is_some_and(|c| *c == b',' || c.is_ascii_whitespace());
    if select { rest = rest[8..].trim_start(); }
    let raw = rest.strip_prefix('"').and_then(|s| s.strip_suffix('"')).unwrap_or(rest);
    if raw.is_empty() || raw.contains(['"', '\0']) { return None; }
    if select { Place::selected(raw) } else { directory(raw).map(Place::at) }
}

pub fn command(tools: &Tools, exe: &str, args: &str) -> bool {
    if !tools.take_files() { return false; }
    // Some jump-list entries point straight at a folder or shortcut.
    if !explorer(exe) { return args.trim().is_empty() && destination(tools, exe); }
    if args.trim().is_empty() {
        if let Some(other) = tools.chosen(Tool::Files).map(Path::new) {
            return other.is_file() && launch::executable_args(other, &[]);
        }
        return crate::parts::route(tools, Tool::Files, "explorer.exe");
    }
    command_place(args).is_some_and(|target| target.open(tools))
}

fn shortcut(tools: &Tools, id: &str) -> bool {
    let (target, args) = apps::behind(id);
    if explorer(&target) { return command(tools, &target, &args); }
    args.is_empty() && directory(&target).is_some_and(|d| Place::at(d).open(tools))
}

// Start stores classic shortcuts by AppsFolder ID as well as by absolute .lnk path.
fn desktop_id(id: &str) -> bool {
    !id.is_empty() && !id.contains(['!', ':', '/', '\\'])
}

pub fn application(tools: &Tools, id: &str) -> bool {
    if desktop_id(id) { tools.take_files() && shortcut(tools, id) } else { destination(tools, id) }
}

/// Resolve only folder shortcuts. Never treat the arguments of another program as Explorer's.
pub fn destination(tools: &Tools, path: &str) -> bool {
    if !tools.take_files() { return false; }
    if Path::new(path).is_absolute() && Path::new(path).extension().is_some_and(|e| e.eq_ignore_ascii_case("lnk")) {
        return shortcut(tools, path);
    }
    directory(path).is_some_and(|d| Place::at(d).open(tools))
}

pub fn document(tools: &Tools, id: &str, files: &[String]) -> bool {
    let [path] = files else { return false };
    tools.take_files() && explorer(id) && destination(tools, path)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn explorer_destinations_keep_the_selected_child() {
        let root = std::env::temp_dir().join(format!("Smooth selection, 中文 {}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let file = root.join("a b, c.txt");
        std::fs::write(&file, "").unwrap();
        let folder = root.to_str().unwrap();
        let expect = Place { folder: folder.into(), child: Some("a b, c.txt".into()) };
        assert_eq!(command_place(&format!(r#"/e,/SELECT,"{}""#, file.display())), Some(expect.clone()));
        assert_eq!(command_place(&format!(r#"/select "{}""#, file.display())), Some(expect));
        assert_eq!(command_place(&format!("/select,{folder}")).unwrap().child.as_deref(), root.file_name().unwrap().to_str());
        assert_eq!(command_place(&format!(r#"/n,"{folder}""#)), Some(Place::at(folder.into())));
        assert_eq!(command_place(&format!(r#""{folder}" /other"#)), None);
        std::fs::remove_file(file).unwrap();
        std::fs::remove_dir(root).unwrap();
    }
    #[test]
    fn explorer_only_claims_supported_destinations() {
        assert!(desktop_id("Microsoft.AutoGenerated.{1234}"));
        for id in ["", "steam://run/1", "Package!App", r"C:\Other\folder.lnk", "shell:Downloads"] {
            assert!(!desktop_id(id));
        }
        assert!(explorer("Explorer.EXE") && explorer(&util::explorer()) && explorer(EXPLORER));
        assert!(!explorer(r"C:\Other\explorer.exe") && !explorer("shellexplorer.exe"));
        assert_eq!(special("shell:::{20D04FE0-3AEA-1069-A2D8-08002B30309D}"), Some(THIS_PC));
        assert_eq!(special("shell:NetworkPlacesFolder"), Some(NETWORK));
        assert_eq!(special("::{645FF040-5081-101B-9F08-00AA002F954E}"), Some(BIN));
        assert_eq!(special("shell:ControlPanelFolder"), None);
        for value in ["", "file.txt", "/select,", "/root,C:\\", "/idlist,:1", "--tasks", "https://example.org", "shell:AppsFolder", "shell:ControlPanelFolder"] {
            assert_eq!(command_place(value), None, "{value}");
        }
    }
}
