//! The engine's main thread runs the window, the title screen and play.
//! Linux gives a program's main thread 8 MiB of stack; Windows gives 1 MiB
//! unless the executable asks for more, and the engine overflowed it on
//! Windows. Reserve 16 MiB there (reserved address space, not memory in
//! use).

fn main() {
    const STACK: u32 = 16 * 1024 * 1024;
    let os = std::env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    let env = std::env::var("CARGO_CFG_TARGET_ENV").unwrap_or_default();
    if os == "windows" {
        if env == "msvc" {
            println!("cargo:rustc-link-arg-bins=/STACK:{STACK}");
        } else {
            println!("cargo:rustc-link-arg-bins=-Wl,--stack,{STACK}");
        }
    }
    println!("cargo:rerun-if-changed=build.rs");
}
