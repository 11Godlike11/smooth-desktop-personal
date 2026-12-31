// The standalone WinRust library test executables don't inherit the shell's resources.
// Request the same Common Controls v6 exports when linking them on Windows.
fn main() {
    println!("cargo:rerun-if-changed=../../qa/tool_manifest.rs");
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        println!("cargo:rustc-link-arg=/MANIFEST:EMBED");
        println!("cargo:rustc-link-arg=/MANIFESTDEPENDENCY:type='win32' name='Microsoft.Windows.Common-Controls' version='6.0.0.0' processorArchitecture='*' publicKeyToken='6595b64144ccf1df' language='*'");
    }
}
