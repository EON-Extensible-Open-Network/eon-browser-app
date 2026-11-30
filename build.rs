// SPDX-License-Identifier: GPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 EON contributors

//! The filter lists shipped with a release (plan madde 50e): the release workflow downloads
//! them into a folder and names it in `EON_BROWSER_SEED_DIR`; each `<list id>.txt` there is
//! compiled into the program, so blocking works on first start without one request.
//! A build without the variable ships no lists (development builds).

use std::fmt::Write as _;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

fn main() {
    windows_resources("EON Browser", "EON Browser", "eon-browser.exe");
    println!("cargo:rerun-if-env-changed=EON_BROWSER_SEED_DIR");
    let out = PathBuf::from(std::env::var("OUT_DIR").unwrap_or_else(|_| ".".into()));
    let mut code = String::from("pub const SEED: &[(&str, &[u8])] = &[\n");
    let mut at = 0u64;
    if let Ok(dir) = std::env::var("EON_BROWSER_SEED_DIR") {
        println!("cargo:rerun-if-changed={dir}");
        let mut files: Vec<PathBuf> = std::fs::read_dir(&dir)
            .map(|d| d.flatten().map(|e| e.path()).collect())
            .unwrap_or_default();
        files.sort();
        let mut count = 0;
        for p in files {
            if p.extension().and_then(|e| e.to_str()) != Some("txt") {
                continue;
            }
            let Some(id) = p.file_stem().and_then(|s| s.to_str()) else {
                continue;
            };
            let _ = writeln!(
                code,
                "    ({id:?}, include_bytes!({:?})),",
                p.display().to_string()
            );
            count += 1;
        }
        // A release asked for lists and got none: stop, rather than ship a browser that
        // blocks nothing (v0.0.0's Windows build did, from a POSIX path it could not read).
        if count == 0 {
            println!("cargo::error=EON_BROWSER_SEED_DIR={dir} holds no <list id>.txt files");
        }
        at = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());
    }
    let _ = writeln!(code, "];\npub const SEED_AT: u64 = {at};");
    if std::fs::write(out.join("seed.rs"), code).is_err() {
        std::process::exit(1);
    }
}

/// Windows only: version information (product, publisher, description, version) and an
/// application manifest in the executable. Without them an unsigned program is a blank
/// file to `SmartScreen` and to Defender's machine-learning verdicts, which flag such files
/// far more often (`Trojan:Win32/Wacatac.B!ml` is the usual false positive). Written from
/// `Cargo.toml`'s version at build time, so it cannot drift; nothing on other platforms.
fn windows_resources(product: &str, description: &str, file: &str) {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let Ok(out) = std::env::var("OUT_DIR") else {
        return;
    };
    let out = std::path::PathBuf::from(out);
    let version = std::env::var("CARGO_PKG_VERSION").unwrap_or_default();
    let part = |name: &str| {
        std::env::var(name)
            .ok()
            .and_then(|v| v.parse::<u16>().ok())
            .unwrap_or(0)
    };
    let (major, minor, patch) = (
        part("CARGO_PKG_VERSION_MAJOR"),
        part("CARGO_PKG_VERSION_MINOR"),
        part("CARGO_PKG_VERSION_PATCH"),
    );
    let stem = file.trim_end_matches(".exe");
    let manifest = format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0">
  <assemblyIdentity type="win32" name="EON.{stem}" version="{major}.{minor}.{patch}.0"/>
  <description>{description}</description>
  <trustInfo xmlns="urn:schemas-microsoft-com:asm.v3">
    <security><requestedPrivileges><requestedExecutionLevel level="asInvoker" uiAccess="false"/></requestedPrivileges></security>
  </trustInfo>
  <compatibility xmlns="urn:schemas-microsoft-com:compatibility.v1">
    <application><supportedOS Id="{{8e0f7a12-bfb3-4fe8-b9a5-48fd50a15a9a}}"/></application>
  </compatibility>
  <application xmlns="urn:schemas-microsoft-com:asm.v3">
    <windowsSettings>
      <dpiAware xmlns="http://schemas.microsoft.com/SMI/2005/WindowsSettings">true/pm</dpiAware>
      <dpiAwareness xmlns="http://schemas.microsoft.com/SMI/2016/WindowsSettings">PerMonitorV2</dpiAwareness>
      <longPathAware xmlns="http://schemas.microsoft.com/SMI/2016/WindowsSettings">true</longPathAware>
    </windowsSettings>
  </application>
</assembly>
"#
    );
    let manifest_path = out.join(format!("{stem}.manifest"));
    let rc = format!(
        r#"1 VERSIONINFO
FILEVERSION {major},{minor},{patch},0
PRODUCTVERSION {major},{minor},{patch},0
FILEFLAGSMASK 0x3fL
FILEFLAGS 0x0L
FILEOS 0x40004L
FILETYPE 0x1L
FILESUBTYPE 0x0L
BEGIN
  BLOCK "StringFileInfo"
  BEGIN
    BLOCK "040904b0"
    BEGIN
      VALUE "CompanyName", "EON contributors"
      VALUE "FileDescription", "{description}"
      VALUE "FileVersion", "{version}"
      VALUE "InternalName", "{stem}"
      VALUE "LegalCopyright", "GPL-3.0-or-later. EON contributors"
      VALUE "OriginalFilename", "{file}"
      VALUE "ProductName", "{product}"
      VALUE "ProductVersion", "{version}"
    END
  END
  BLOCK "VarFileInfo"
  BEGIN
    VALUE "Translation", 0x409, 1200
  END
END
1 24 "{}"
"#,
        manifest_path.display().to_string().replace('\\', "/")
    );
    let rc_path = out.join(format!("{stem}.rc"));
    if std::fs::write(&manifest_path, manifest).is_err() || std::fs::write(&rc_path, rc).is_err() {
        return;
    }
    if let Err(e) = embed_resource::compile(&rc_path, embed_resource::NONE).manifest_optional() {
        println!("cargo:warning=Windows resources not embedded: {e}");
    }
}
