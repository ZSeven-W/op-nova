fn main() {
    println!("cargo:rerun-if-changed=native/reference_frames.m");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos") {
        cc::Build::new()
            .file("native/reference_frames.m")
            .flag("-fobjc-arc")
            .flag("-Wno-deprecated-declarations")
            .compile("nova_frames");
        for lib in ["AVFoundation", "Foundation", "CoreMedia", "CoreGraphics", "AppKit"] {
            println!("cargo:rustc-link-lib=framework={lib}");
        }
    }
}
