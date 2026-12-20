// Embeds the icon, version information and the manifest into ScreenCraft.exe.
#[path = "build_res.rs"]
mod build_res;
#[path = "src/icon_px.rs"]
mod icon_px;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=build_res.rs");
    println!("cargo:rerun-if-changed=src/icon_px.rs");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let out = std::path::PathBuf::from(std::env::var("OUT_DIR").unwrap());
    build_res::build(
        &out,
        "screencraft",
        "ScreenCraft",
        icon_px::app_icon_rgba,
        &build_res::manifest("asInvoker"),
        "ScreenCraft – Bildschirmaufnahme und Bildbearbeitung",
    );
}
