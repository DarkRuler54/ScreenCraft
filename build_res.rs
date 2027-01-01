//! Writes a Windows resource file (.res) with the program icon, version information and the
//! manifest, and hands it to the linker. Used by the build scripts of ScreenCraft and its setup.
//! No resource compiler is needed: the .res format is written directly.

use std::path::Path;

fn push_u16(v: &mut Vec<u8>, x: u16) {
    v.extend_from_slice(&x.to_le_bytes());
}
fn push_u32(v: &mut Vec<u8>, x: u32) {
    v.extend_from_slice(&x.to_le_bytes());
}
fn align4(v: &mut Vec<u8>) {
    while !v.len().is_multiple_of(4) {
        v.push(0);
    }
}
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// One resource entry with numeric type and name.
fn entry(out: &mut Vec<u8>, typ: u16, name: u16, lang: u16, data: &[u8]) {
    push_u32(out, data.len() as u32);
    push_u32(out, 32);
    push_u16(out, 0xFFFF);
    push_u16(out, typ);
    push_u16(out, 0xFFFF);
    push_u16(out, name);
    push_u32(out, 0); // data version
    push_u16(out, 0x1030); // moveable, pure, discardable
    push_u16(out, lang);
    push_u32(out, 0);
    push_u32(out, 0);
    out.extend_from_slice(data);
    align4(out);
}

fn icon_dib(rgba: &[u8], s: u32) -> Vec<u8> {
    let mut d = Vec::new();
    let mask_row = s.div_ceil(32) * 4;
    push_u32(&mut d, 40);
    push_u32(&mut d, s);
    push_u32(&mut d, s * 2);
    push_u16(&mut d, 1);
    push_u16(&mut d, 32);
    push_u32(&mut d, 0);
    push_u32(&mut d, s * s * 4 + mask_row * s);
    for _ in 0..4 {
        push_u32(&mut d, 0);
    }
    for y in (0..s).rev() {
        for x in 0..s {
            let i = ((y * s + x) * 4) as usize;
            d.extend_from_slice(&[rgba[i + 2], rgba[i + 1], rgba[i], rgba[i + 3]]);
        }
    }
    d.extend(std::iter::repeat_n(0u8, (mask_row * s) as usize));
    d
}

/// VS_VERSIONINFO block (shown in the file's properties and by installers).
fn version_info(product: &str, description: &str, file_name: &str, version: [u16; 4]) -> Vec<u8> {
    fn block(key: &str, value_type: u16, value: &[u8], value_len: u16, children: &[u8]) -> Vec<u8> {
        let mut b = Vec::new();
        push_u16(&mut b, 0); // length, patched below
        push_u16(&mut b, value_len);
        push_u16(&mut b, value_type);
        for c in wide(key) {
            push_u16(&mut b, c);
        }
        align4(&mut b);
        b.extend_from_slice(value);
        align4(&mut b);
        b.extend_from_slice(children);
        let len = b.len() as u16;
        b[0..2].copy_from_slice(&len.to_le_bytes());
        align4(&mut b);
        b
    }
    let vstr = format!(
        "{}.{}.{}.{}",
        version[0], version[1], version[2], version[3]
    );
    let strings = [
        ("CompanyName", "ScreenCraft (Freeware)"),
        ("FileDescription", description),
        ("FileVersion", vstr.as_str()),
        ("InternalName", file_name),
        ("LegalCopyright", "Freeware – frei weitergeben erlaubt"),
        ("OriginalFilename", file_name),
        ("ProductName", product),
        ("ProductVersion", vstr.as_str()),
    ];
    let mut table_children = Vec::new();
    for (k, v) in strings {
        let w = wide(v);
        let bytes: Vec<u8> = w.iter().flat_map(|c| c.to_le_bytes()).collect();
        table_children.extend(block(k, 1, &bytes, w.len() as u16, &[]));
    }
    let table = block("040704B0", 1, &[], 0, &table_children);
    let sfi = block("StringFileInfo", 1, &[], 0, &table);
    let mut trans = Vec::new();
    push_u16(&mut trans, 0x0407);
    push_u16(&mut trans, 0x04B0);
    let var = block("Translation", 0, &trans, 4, &[]);
    let vfi = block("VarFileInfo", 1, &[], 0, &var);
    let mut fixed = Vec::new();
    push_u32(&mut fixed, 0xFEEF04BD);
    push_u32(&mut fixed, 0x00010000);
    push_u32(&mut fixed, ((version[0] as u32) << 16) | version[1] as u32);
    push_u32(&mut fixed, ((version[2] as u32) << 16) | version[3] as u32);
    push_u32(&mut fixed, ((version[0] as u32) << 16) | version[1] as u32);
    push_u32(&mut fixed, ((version[2] as u32) << 16) | version[3] as u32);
    push_u32(&mut fixed, 0x3F);
    push_u32(&mut fixed, 0);
    push_u32(&mut fixed, 0x00040004); // VOS_NT_WINDOWS32
    push_u32(&mut fixed, 1); // VFT_APP
    push_u32(&mut fixed, 0);
    push_u32(&mut fixed, 0);
    push_u32(&mut fixed, 0);
    let mut children = sfi;
    children.extend(vfi);
    block("VS_VERSION_INFO", 0, &fixed, fixed.len() as u16, &children)
}

fn file_version() -> [u16; 4] {
    [
        env!("CARGO_PKG_VERSION_MAJOR").parse().unwrap(),
        env!("CARGO_PKG_VERSION_MINOR").parse().unwrap(),
        env!("CARGO_PKG_VERSION_PATCH").parse().unwrap(),
        0,
    ]
}

pub fn manifest(level: &str) -> String {
    let [major, minor, patch, revision] = file_version();
    format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0">
  <assemblyIdentity type="win32" name="ScreenCraft" version="{major}.{minor}.{patch}.{revision}" processorArchitecture="amd64"/>
  <trustInfo xmlns="urn:schemas-microsoft-com:asm.v3">
    <security><requestedPrivileges><requestedExecutionLevel level="{level}" uiAccess="false"/></requestedPrivileges></security>
  </trustInfo>
  <compatibility xmlns="urn:schemas-microsoft-com:compatibility.v1">
    <application><supportedOS Id="{{8e0f7a12-bfb3-4fe8-b9a5-48fd50a15a9a}}"/><supportedOS Id="{{1f676c76-80e1-4239-95bb-83d0f6d0da78}}"/></application>
  </compatibility>
  <dependency><dependentAssembly><assemblyIdentity type="win32" name="Microsoft.Windows.Common-Controls" version="6.0.0.0" processorArchitecture="*" publicKeyToken="6595b64144ccf1df" language="*"/></dependentAssembly></dependency>
</assembly>
"#
    )
}

/// Writes `<out_dir>/<name>.res` and links it into the binary `bin`.
pub fn build(
    out_dir: &Path,
    name: &str,
    bin: &str,
    icon: impl Fn(u32) -> Vec<u8>,
    manifest_xml: &str,
    description: &str,
) {
    let mut res = Vec::new();
    // the empty first entry every .res file starts with
    push_u32(&mut res, 0);
    push_u32(&mut res, 32);
    push_u16(&mut res, 0xFFFF);
    push_u16(&mut res, 0);
    push_u16(&mut res, 0xFFFF);
    push_u16(&mut res, 0);
    for _ in 0..4 {
        push_u32(&mut res, 0);
    }
    let sizes = [16u32, 24, 32, 48, 64, 128, 256];
    let mut group = Vec::new();
    push_u16(&mut group, 0);
    push_u16(&mut group, 1);
    push_u16(&mut group, sizes.len() as u16);
    for (i, s) in sizes.iter().enumerate() {
        let dib = icon_dib(&icon(*s), *s);
        let id = (i + 1) as u16;
        entry(&mut res, 3, id, 0x0407, &dib); // RT_ICON
        group.push(if *s >= 256 { 0 } else { *s as u8 });
        group.push(if *s >= 256 { 0 } else { *s as u8 });
        group.push(0);
        group.push(0);
        push_u16(&mut group, 1);
        push_u16(&mut group, 32);
        push_u32(&mut group, dib.len() as u32);
        push_u16(&mut group, id);
    }
    entry(&mut res, 14, 1, 0x0407, &group); // RT_GROUP_ICON
    entry(
        &mut res,
        16,
        1,
        0x0407,
        &version_info(
            "ScreenCraft",
            description,
            &format!("{}.exe", bin),
            file_version(),
        ),
    ); // RT_VERSION
    entry(&mut res, 24, 1, 0x0409, manifest_xml.as_bytes()); // RT_MANIFEST
    let path = out_dir.join(format!("{}.res", name));
    std::fs::write(&path, res).expect("write .res");
    println!("cargo:rustc-link-arg-bin={}={}", bin, path.display());
}
