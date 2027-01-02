fn main() {
    println!("cargo:rerun-if-changed=native/reference_frames.m");
    println!("cargo:rerun-if-changed=native/audio_macos.c");
    println!("cargo:rerun-if-changed=native/gamepad_macos.c");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos") {
        cc::Build::new()
            .file("native/reference_frames.m")
            .flag("-fobjc-arc")
            .flag("-Wno-deprecated-declarations")
            .compile("nova_frames");
        cc::Build::new().file("native/audio_macos.c").compile("nova_audio_mac");
        cc::Build::new().file("native/gamepad_macos.c").compile("nova_gamepad_mac");
        for lib in [
            "AVFoundation",
            "AudioToolbox",
            "CoreFoundation",
            "IOKit",
            "Foundation",
            "CoreMedia",
            "CoreGraphics",
            "AppKit",
        ] {
            println!("cargo:rustc-link-lib=framework={lib}");
        }
    }
}
