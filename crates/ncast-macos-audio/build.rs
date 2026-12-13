fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos") {
        let source = "src/macos_system_audio.m";
        let mut build = cc::Build::new();
        build
            .file(source)
            .flag("-fobjc-arc")
            .flag("-fmodules")
            .compile("ncast_macos_system_audio");
        for framework in [
            "ScreenCaptureKit",
            "AVFoundation",
            "CoreMedia",
            "CoreVideo",
            "CoreAudio",
            "Foundation",
            "AppKit",
        ] {
            println!("cargo:rustc-link-lib=framework={framework}");
        }
        // Rebuild when the Objective-C source changes.
        println!("cargo:rerun-if-changed={source}");
    }
}
