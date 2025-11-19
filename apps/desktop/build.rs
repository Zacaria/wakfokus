use std::env;
use std::fs;
use std::path::PathBuf;

fn main() {
    if env::var_os("CARGO_CFG_TARGET_OS") == Some("macos".into()) {
        println!("cargo:rustc-link-lib=framework=AppKit");
        println!("cargo:rustc-link-lib=framework=ApplicationServices");
    }

    // Embed default notification sound
    println!("cargo:rerun-if-changed=assets/sounds/oplata.wav");
    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let source = manifest_dir.join("../../assets/sounds/oplata.wav");
    let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap());
    let default_sound = fs::read(&source).expect("missing oplata.wav");
    let sound_path = out_dir.join("oplata.wav");
    fs::write(&sound_path, default_sound).expect("unable to copy sound asset");
}
