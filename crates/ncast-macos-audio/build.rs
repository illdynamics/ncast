#[cfg(target_os = "macos")]
fn build_native() {
    let source = "src/macos_system_audio.m";
    let mut build = cc::Build::new();
    build
        .file(source)
        .file("src/macos_screen_video.m")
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
    println!("cargo:rerun-if-changed=src/macos_screen_video.m");
}

#[cfg(not(target_os = "macos"))]
fn build_native() {
    // The `cc` build-dependency is only declared for macOS hosts, so this
    // stubbed build script must not mention it. Only reachable when the host
    // is not macOS (CI Linux), where there is nothing native to compile.
}

fn main() {
    build_native();
}
