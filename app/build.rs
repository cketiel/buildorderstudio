//! Windows resources of the executable: icon, version information and manifest.
//!
//! The script writes a `.res` file (the binary Win32 resource format) directly
//! and hands it to the MSVC linker, which accepts it as is. No `rc.exe`, crate
//! or external tool is needed.

use std::path::PathBuf;

const RT_ICON: u16 = 3;
const RT_GROUP_ICON: u16 = 14;
const RT_VERSION: u16 = 16;
const RT_MANIFEST: u16 = 24;
const LANG_NEUTRAL: u16 = 0;
/// English (United States), the default language of the version information.
const LANG_EN_US: u16 = 0x0409;
const CODEPAGE_UNICODE: u16 = 1200;
/// `VS_FIXEDFILEINFO.dwSignature`.
const VS_FFI_SIGNATURE: u32 = 0xFEEF_04BD;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=../assets/app.ico");
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() != Ok("msvc") {
        return;
    }
    let ico = std::fs::read("../assets/app.ico").expect("missing assets/app.ico (run scripts/make-app-icon.ps1)");

    let mut res = Vec::new();
    // A .res file always starts with an empty entry.
    entry(&mut res, 0, 0, 0, 0, &[]);
    icons(&mut res, &ico);
    entry(&mut res, RT_VERSION, 1, LANG_EN_US, 0x0030, &version_info());
    entry(&mut res, RT_MANIFEST, 1, LANG_NEUTRAL, 0x0030, MANIFEST.as_bytes());

    let out = PathBuf::from(std::env::var("OUT_DIR").expect("Cargo sets OUT_DIR")).join("app.res");
    std::fs::write(&out, res).expect("cannot write app.res");
    println!("cargo:rustc-link-arg-bins={}", out.display());
}

/// Appends a resource with a numeric type and name.
fn entry(res: &mut Vec<u8>, kind: u16, name: u16, lang: u16, flags: u16, data: &[u8]) {
    let mut h = Vec::with_capacity(32);
    h.extend(u32::try_from(data.len()).expect("resource under 4 GiB").to_le_bytes()); // DataSize
    h.extend(32u32.to_le_bytes()); // HeaderSize
    h.extend([0xff, 0xff]);
    h.extend(kind.to_le_bytes());
    h.extend([0xff, 0xff]);
    h.extend(name.to_le_bytes());
    h.extend(0u32.to_le_bytes()); // DataVersion
    h.extend(flags.to_le_bytes()); // MemoryFlags
    h.extend(lang.to_le_bytes());
    h.extend(0u32.to_le_bytes()); // Version
    h.extend(0u32.to_le_bytes()); // Characteristics
    res.extend(h);
    res.extend(data);
    pad4(res);
}

/// Pads to a 4-byte boundary.
fn pad4(v: &mut Vec<u8>) {
    while !v.len().is_multiple_of(4) {
        v.push(0);
    }
}

fn u16_at(b: &[u8], i: usize) -> u16 {
    u16::from_le_bytes([b[i], b[i + 1]])
}

fn u32_at(b: &[u8], i: usize) -> u32 {
    u32::from_le_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]])
}

/// Each image of the .ico becomes an `RT_ICON`, and its directory an
/// `RT_GROUP_ICON` named 1 (the one the window loads with `LoadIconW(instance, 1)`).
fn icons(res: &mut Vec<u8>, ico: &[u8]) {
    let count = usize::from(u16_at(ico, 4));
    let mut group = Vec::new();
    group.extend(0u16.to_le_bytes());
    group.extend(1u16.to_le_bytes());
    group.extend(u16::try_from(count).expect("count read as u16").to_le_bytes());
    for i in 0..count {
        let e = 6 + i * 16;
        let size = usize::try_from(u32_at(ico, e + 8)).expect("32-bit or wider target");
        let offset = usize::try_from(u32_at(ico, e + 12)).expect("32-bit or wider target");
        let id = u16::try_from(i + 1).expect("count read as u16");
        entry(res, RT_ICON, id, LANG_NEUTRAL, 0x1010, &ico[offset..offset + size]);
        // GRPICONDIRENTRY: the first 12 bytes as in the .ico, then the ID instead of the offset.
        group.extend(&ico[e..e + 12]);
        group.extend(id.to_le_bytes());
    }
    entry(res, RT_GROUP_ICON, 1, LANG_NEUTRAL, 0x1030, &group);
}

/// A `VS_VERSIONINFO` node: length, value length, type, key, value and children,
/// each part aligned to 4 bytes.
fn node(key: &str, value: &[u8], value_len: u16, text: bool, children: &[Vec<u8>]) -> Vec<u8> {
    let mut v = vec![0, 0];
    v.extend(value_len.to_le_bytes());
    v.extend(u16::from(text).to_le_bytes());
    for c in key.encode_utf16().chain([0]) {
        v.extend(c.to_le_bytes());
    }
    pad4(&mut v);
    v.extend(value);
    for c in children {
        pad4(&mut v);
        v.extend(c);
    }
    let len = u16::try_from(v.len()).expect("version node under 64 KiB");
    v[0..2].copy_from_slice(&len.to_le_bytes());
    v
}

/// A string node of the version information.
fn string(key: &str, value: &str) -> Vec<u8> {
    let wide: Vec<u16> = value.encode_utf16().chain([0]).collect();
    let bytes: Vec<u8> = wide.iter().flat_map(|c| c.to_le_bytes()).collect();
    node(key, &bytes, u16::try_from(wide.len()).expect("short string"), true, &[])
}

/// Version information built from the crate version.
fn version_info() -> Vec<u8> {
    let part = |name: &str| std::env::var(name).expect("Cargo sets the version").parse::<u32>().unwrap_or(0);
    let (major, minor, patch) = (part("CARGO_PKG_VERSION_MAJOR"), part("CARGO_PKG_VERSION_MINOR"), part("CARGO_PKG_VERSION_PATCH"));
    let version = std::env::var("CARGO_PKG_VERSION").expect("Cargo sets the version");
    let ms = (major << 16) | minor;
    let ls = patch << 16;

    // VS_FIXEDFILEINFO.
    let mut fixed = Vec::new();
    for v in [VS_FFI_SIGNATURE, 0x0001_0000, ms, ls, ms, ls, 0x3f, 0, 0x0004_0004, 1, 0, 0, 0u32] {
        fixed.extend(v.to_le_bytes());
    }

    let table = node(
        &format!("{LANG_EN_US:04X}{CODEPAGE_UNICODE:04X}"),
        &[],
        0,
        true,
        &[
            string("FileDescription", "Build Order Studio: StarCraft replay build order viewer"),
            string("FileVersion", &version),
            string("ProductName", "Build Order Studio"),
            string("ProductVersion", &version),
            string("InternalName", "buildorderstudio"),
            string("OriginalFilename", "buildorderstudio.exe"),
        ],
    );
    let strings = node("StringFileInfo", &[], 0, true, &[table]);
    let mut translation = Vec::new();
    translation.extend(LANG_EN_US.to_le_bytes());
    translation.extend(CODEPAGE_UNICODE.to_le_bytes());
    let var = node("Translation", &translation, 4, false, &[]);
    let vars = node("VarFileInfo", &[], 0, true, &[var]);
    node("VS_VERSION_INFO", &fixed, u16::try_from(fixed.len()).expect("52 bytes"), false, &[strings, vars])
}

/// Manifest: Windows 10/11, per-monitor DPI awareness (v2) and Common Controls
/// v6 (dialogs and message boxes in the current system style).
const MANIFEST: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0">
  <assemblyIdentity type="win32" name="BuildOrderStudio" version="1.0.0.0"/>
  <compatibility xmlns="urn:schemas-microsoft-com:compatibility.v1">
    <application>
      <supportedOS Id="{8e0f7a12-bfb3-4fe8-b9a5-48fd50a15a9a}"/>
    </application>
  </compatibility>
  <application xmlns="urn:schemas-microsoft-com:asm.v3">
    <windowsSettings>
      <dpiAware xmlns="http://schemas.microsoft.com/SMI/2005/WindowsSettings">true/pm</dpiAware>
      <dpiAwareness xmlns="http://schemas.microsoft.com/SMI/2016/WindowsSettings">PerMonitorV2</dpiAwareness>
    </windowsSettings>
  </application>
  <dependency>
    <dependentAssembly>
      <assemblyIdentity type="win32" name="Microsoft.Windows.Common-Controls" version="6.0.0.0" processorArchitecture="*" publicKeyToken="6595b64144ccf1df" language="*"/>
    </dependentAssembly>
  </dependency>
</assembly>
"#;
