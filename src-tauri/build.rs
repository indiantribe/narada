fn main() {
    // Only relevant when actually building for macOS — corelocation-rs (and
    // its Swift bridge) isn't in the build for any other target.
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos") {
        link_swift_runtime();
        // Tell the finished app where macOS keeps its Swift libraries.
        // corelocation-rs asks for this too, but Cargo doesn't pass a
        // dependency's linker arguments on to us. Without it the release app
        // crashes on launch ("Library not loaded: libswift_Concurrency");
        // debug builds treat that library as optional, which hid the problem.
        println!("cargo:rustc-link-arg=-Wl,-rpath,/usr/lib/swift");
    }
    tauri_build::build()
}

// The `corelocation-rs` crate (used by our location-permission signal) compiles
// a small Swift bridge, and linking it needs Apple's Swift "compatibility"
// static libs (libswiftCompatibility56.a, ...). That crate's own build script
// only adds the path where those libs live inside a *full Xcode.app* install.
// On a Command Line Tools-only machine (what this project uses) the same libs
// sit at a different path, so the final link fails with "swiftCompatibility56
// not found". Here we look up the active developer directory and add whichever
// Swift lib folder actually exists, covering both install types.
fn link_swift_runtime() {
    use std::path::Path;
    use std::process::Command;

    let Ok(output) = Command::new("xcode-select").arg("-p").output() else {
        return;
    };
    if !output.status.success() {
        return;
    }
    let dev_dir = String::from_utf8_lossy(&output.stdout).trim().to_string();

    let candidates = [
        // Command Line Tools layout
        format!("{dev_dir}/usr/lib/swift/macosx"),
        // Full Xcode.app layout
        format!("{dev_dir}/Toolchains/XcodeDefault.xctoolchain/usr/lib/swift/macosx"),
    ];
    for path in candidates {
        if Path::new(&path).is_dir() {
            println!("cargo:rustc-link-search=native={path}");
        }
    }
}
