// Embeds the icon, version information and a manifest that asks for administrator rights
// (UAC prompt), so the setup can install into C:\Program Files.
#[path = "../build_res.rs"]
mod build_res;
#[path = "../src/icon_px.rs"]
mod icon_px;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=../build_res.rs");
    println!("cargo:rerun-if-changed=../src/icon_px.rs");
    let out = std::path::PathBuf::from(std::env::var("OUT_DIR").unwrap());
    build_res::build(
        &out,
        "setup",
        "ScreenCraft-Setup",
        icon_px::app_icon_rgba,
        &build_res::manifest("requireAdministrator"),
        "ScreenCraft Setup",
    );
}
