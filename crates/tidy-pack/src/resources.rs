//! The resources of a Windows program: icon, version, manifest and data. The
//! only module with `unsafe`; every block says why it is sound.
#![cfg(windows)]
#![allow(unsafe_code)]

use std::io;
use std::os::windows::ffi::OsStrExt;
use std::path::Path;

use windows_sys::Win32::System::LibraryLoader::{BeginUpdateResourceW, EndUpdateResourceW, UpdateResourceW};

use crate::{Config, Error, Result};

const ICON: u16 = 3;
const DATA: u16 = 10;
const GROUP_ICON: u16 = 14;
const VERSION: u16 = 16;
const MANIFEST: u16 = 24;
const ENGLISH: u16 = 0x409;
const NEUTRAL: u16 = 0;

/// The name of a resource.
#[derive(Debug, Clone)]
enum Name {
    Number(u16),
    Text(Vec<u16>),
}

/// One resource, to be written or deleted.
#[derive(Debug, Clone)]
pub struct Resource {
    kind: u16,
    name: Name,
    language: u16,
    data: Option<Vec<u8>>,
}

impl Resource {
    /// One of the app's own (`RT_RCDATA`). Without data, it is deleted.
    pub fn data(name: &str, data: Option<Vec<u8>>) -> Self {
        let name = Name::Text(name.encode_utf16().chain([0]).collect());
        Self { kind: DATA, name, language: NEUTRAL, data }
    }

    fn numbered(kind: u16, number: u16, data: Vec<u8>) -> Self {
        Self { kind, name: Name::Number(number), language: ENGLISH, data: Some(data) }
    }
}

/// Changes the resources of a program file.
pub fn change(file: &Path, resources: &[Resource]) -> io::Result<()> {
    let path: Vec<u16> = file.as_os_str().encode_wide().chain([0]).collect();
    // SAFETY: `path` ends with a zero.
    let update = unsafe { BeginUpdateResourceW(path.as_ptr(), 0) };
    if update.is_null() {
        return Err(io::Error::last_os_error());
    }
    let mut result = Ok(());
    for r in resources {
        let name = match &r.name {
            // MAKEINTRESOURCE
            Name::Number(n) => *n as usize as *const u16,
            Name::Text(text) => text.as_ptr(),
        };
        let (data, len) = r.data.as_ref().map_or((std::ptr::null(), 0), |d| (d.as_ptr().cast(), d.len()));
        // SAFETY: `update` is open; the name is a number or ends with a zero;
        // `data` has `len` bytes, or both say that the resource goes.
        let ok = unsafe {
            UpdateResourceW(update, r.kind as usize as *const u16, name, r.language, data, len as u32)
        };
        if ok == 0 {
            result = Err(io::Error::last_os_error());
            break;
        }
    }
    // SAFETY: `update` is open, and not used again.
    if unsafe { EndUpdateResourceW(update, result.is_err().into()) } == 0 && result.is_ok() {
        result = Err(io::Error::last_os_error());
    }
    result
}

/// The pictures of an `.ico` file, and the list of them. The list's entries
/// are those of the file, but with the picture's number instead of its place.
pub(crate) fn icon(ico: &[u8]) -> Result<Vec<Resource>> {
    let parse = || {
        let count = usize::from(u16::from_le_bytes(ico.get(4..6)?.try_into().ok()?));
        let mut group = ico.get(..6)?.to_vec();
        let mut out = Vec::new();
        for i in 0..count {
            let entry = ico.get(6 + i * 16..22 + i * 16)?;
            let number =
                |at: usize| Some(u32::from_le_bytes(entry.get(at..at + 4)?.try_into().ok()?) as usize);
            let (len, start) = (number(8)?, number(12)?);
            let id = i as u16 + 1;
            group.extend(&entry[..12]);
            group.extend(id.to_le_bytes());
            out.push(Resource::numbered(ICON, id, ico.get(start..start.checked_add(len)?)?.to_vec()));
        }
        out.push(Resource::numbered(GROUP_ICON, 1, group));
        (count > 0 && ico.starts_with(&[0, 0, 1, 0])).then_some(out)
    };
    parse().ok_or_else(|| Error("the icon is no .ico file".into()))
}

/// The largest of an icon's pictures that are PNG files: those of 256 pixels
/// usually are.
pub(crate) fn largest_png(icon: &[Resource]) -> Option<Vec<u8>> {
    let pictures = icon.iter().filter(|r| r.kind == ICON).filter_map(|r| r.data.as_ref());
    pictures.filter(|p| p.starts_with(b"\x89PNG")).max_by_key(|p| p.len()).cloned()
}

/// A block of `VS_VERSIONINFO`: length, value length, whether it is text, key,
/// value, children; each starts at a multiple of four.
fn block(key: &str, text: bool, value_len: usize, value: &[u8], children: &[Vec<u8>]) -> Vec<u8> {
    let pad = |out: &mut Vec<u8>| out.resize(out.len().next_multiple_of(4), 0);
    let mut out = vec![0, 0];
    out.extend((value_len as u16).to_le_bytes());
    out.extend(u16::from(text).to_le_bytes());
    out.extend(key.encode_utf16().chain([0]).flat_map(u16::to_le_bytes));
    pad(&mut out);
    out.extend(value);
    for child in children {
        pad(&mut out);
        out.extend(child);
    }
    let len = out.len() as u16;
    out[..2].copy_from_slice(&len.to_le_bytes());
    out
}

/// What Explorer shows under Details.
pub(crate) fn version(config: &Config, version: &str) -> Resource {
    let parsed: semver::Version = version.parse().unwrap_or(semver::Version::new(0, 0, 0));
    let [high, low] =
        [(parsed.major << 16 | parsed.minor & 0xffff) as u32, ((parsed.patch & 0xffff) << 16) as u32];
    // VS_FIXEDFILEINFO: signature, structure version, file and product
    // version, flags mask, flags, NT, application.
    let fixed = [0xfeef04bd, 0x10000, high, low, high, low, 0x3f, 0, 0x40004, 1, 0, 0, 0];
    let fixed: Vec<u8> = fixed.iter().flat_map(|v: &u32| v.to_le_bytes()).collect();
    let text = |key: &str, value: &str| {
        let wide: Vec<u16> = value.encode_utf16().chain([0]).collect();
        let bytes: Vec<u8> = wide.iter().flat_map(|c| c.to_le_bytes()).collect();
        block(key, true, wide.len(), &bytes, &[])
    };
    let strings = [
        text("CompanyName", &config.publisher),
        text("FileDescription", &format!("{} Setup", config.name)),
        text("FileVersion", version),
        text("ProductName", &config.name),
        text("ProductVersion", version),
    ];
    // English, Unicode.
    let table = block("040904b0", true, 0, &[], &strings);
    let strings = block("StringFileInfo", true, 0, &[], &[table]);
    let translation = block("Translation", false, 4, &[0x09, 0x04, 0xb0, 0x04], &[]);
    let var = block("VarFileInfo", true, 0, &[], &[translation]);
    Resource::numbered(VERSION, 1, block("VS_VERSION_INFO", false, 52, &fixed, &[strings, var]))
}

/// Says that the installer asks for administrator rights itself, if it needs
/// them. Without this, Windows guesses from the name.
pub(crate) fn manifest() -> Resource {
    let text = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0">
  <trustInfo xmlns="urn:schemas-microsoft-com:asm.v3"><security><requestedPrivileges>
    <requestedExecutionLevel level="asInvoker" uiAccess="false"/>
  </requestedPrivileges></security></trustInfo>
  <dependency><dependentAssembly>
    <assemblyIdentity type="win32" name="Microsoft.Windows.Common-Controls" version="6.0.0.0" processorArchitecture="*" publicKeyToken="6595b64144ccf1df" language="*"/>
  </dependentAssembly></dependency>
  <compatibility xmlns="urn:schemas-microsoft-com:compatibility.v1"><application>
    <supportedOS Id="{8e0f7a12-bfb3-4fe8-b9a5-48fd50a15a9a}"/>
  </application></compatibility>
  <application xmlns="urn:schemas-microsoft-com:asm.v3"><windowsSettings>
    <dpiAwareness xmlns="http://schemas.microsoft.com/SMI/2016/WindowsSettings">PerMonitorV2</dpiAwareness>
    <longPathAware xmlns="http://schemas.microsoft.com/SMI/2016/WindowsSettings">true</longPathAware>
  </windowsSettings></application>
</assembly>
"#;
    Resource::numbered(MANIFEST, 1, text.into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn icons_are_split() {
        // Two pictures of 3 and 2 bytes.
        let mut ico = vec![0, 0, 1, 0, 2, 0];
        for (size, len, start) in [(16u8, 3u32, 38u32), (0, 2, 41)] {
            ico.extend([size, size, 0, 0, 1, 0, 32, 0]);
            ico.extend(len.to_le_bytes());
            ico.extend(start.to_le_bytes());
        }
        ico.extend([1, 2, 3, 4, 5]);
        let all = icon(&ico).unwrap();
        let data: Vec<_> = all.iter().map(|r| r.data.clone().unwrap()).collect();
        assert_eq!(data[..2], [vec![1, 2, 3], vec![4, 5]]);
        assert_eq!(data[2].len(), 6 + 2 * 14);
        assert_eq!(data[2][18..20], [1, 0]);
        ico.pop();
        assert!(icon(&ico).is_err());
        assert!(icon(b"png").is_err());
    }
}
