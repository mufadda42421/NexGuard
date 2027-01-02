fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=tauri.conf.json");

    // tauri-build is only available (and only needed) when building the
    // desktop shell on Windows. Core checks on Linux skip it.
    #[cfg(target_os = "windows")]
    {
        if std::env::var("CARGO_FEATURE_DESKTOP").is_ok() {
            tauri_build::build();
        }
    }
}
