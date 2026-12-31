//! Gives the program its icons, its manifest and what Explorer says about it.
fn main() {
    println!("cargo:rerun-if-changed=res");
    // Static MSVC releases import Windows components, never copies next to the EXE.
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        println!("cargo:rustc-link-arg-bins=/DEPENDENTLOADFLAG:0x800");
    }
    let mut r = winresource::WindowsResource::new();
    r.set_icon("res/smooth-desktop.ico")
        .set_manifest_file("res/smooth-desktop.manifest")
        .set("ProductName", "Smooth Desktop Personal")
        .set("FileDescription", "Smooth Desktop Personal")
        .set("CompanyName", "Smooth Desktop")
        .set("OriginalFilename", "SmoothDesktopPersonal.exe")
        .set("InternalName", "SmoothDesktopPersonal")
        .set("LegalCopyright", "Smooth contributors, GPL-3.0. Files and Task Manager: (c) 2026 Lemxy, MIT or Apache-2.0");
    // The windows of the file manager (1) and the task manager (2), one icon for each look: see winrust_common::icons.
    for (part, id) in [("files", 120), ("tasks", 220)] {
        for look in 0..8 {
            r.set_icon_with_id(&format!("res/{part}/c{look}.ico"), &(id + look).to_string());
        }
    }
    if let Err(e) = r.compile() {
        // The program works without it, for those who build without the resource compiler.
        println!("cargo:warning=no icon: {e}");
    }
}
