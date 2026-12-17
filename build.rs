fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").unwrap() == "macos" {
        println!("cargo:rerun-if-changed=native/screen.m");
        cc::Build::new()
            .file("native/screen.m")
            .flag("-fobjc-arc")
            .flag("-mmacosx-version-min=14.0")
            .compile("screen");
        for f in ["AppKit", "CoreGraphics", "ScreenCaptureKit", "Foundation"] {
            println!("cargo:rustc-link-lib=framework={f}")
        }
    }
}
