//! The installer: `tidy-setup.exe` with the app in its resources, where a
//! signature covers it.

use std::io::{Cursor, Write};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::{Config, Error, Result};

/// The resource with [`App`] as JSON.
pub const APP: &str = "APP";
/// The resource with the app's files as a ZIP archive.
pub const FILES: &str = "FILES";

/// The resource with the largest picture of the app's icon as a PNG file.
pub const ICON: &str = "ICON";

/// What the installer knows of the app.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[allow(missing_docs)] // As in `Config`.
pub struct App {
    pub name: String,
    pub program: String,
    pub version: String,
    pub publisher: String,
    pub homepage: String,
    pub id: String,
    pub running: Vec<String>,
    pub path: bool,
    pub folders: Vec<String>,
    pub registry: Vec<String>,
    pub inno: Option<String>,
    /// The text of the licence.
    pub license: Option<String>,
}

impl App {
    /// The program's file name.
    pub fn exe(&self) -> String {
        format!("{}.exe", self.program)
    }
}

/// A ZIP archive with these files, by the paths they get.
pub(crate) fn zip(files: &[(String, PathBuf)]) -> Result<Vec<u8>> {
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let options = zip::write::SimpleFileOptions::default().compression_level(Some(9));
    for (name, file) in files {
        let data = std::fs::read(file).map_err(|e| Error::file(file, e))?;
        zip.start_file(name.as_str(), options).map_err(|e| Error::file(file, e))?;
        zip.write_all(&data).map_err(|e| Error::file(file, e))?;
    }
    Ok(zip.finish().map_err(|e| Error(e.to_string()))?.into_inner())
}

/// Makes the installer from `tidy-setup.exe` (`stub`).
#[cfg(windows)]
pub(crate) fn make(
    config: &Config,
    version: &str,
    files: &[(String, PathBuf)],
    stub: &Path,
    out: &Path,
) -> Result<()> {
    use crate::resources::{self, Resource};

    let windows = config.windows.as_ref().ok_or_else(|| Error("tidy.toml has no [windows]".into()))?;
    let license = config.license_file.as_ref().map(|f| config.path(f));
    let license = license.map(|f| std::fs::read_to_string(&f).map_err(|e| Error::file(&f, e))).transpose()?;
    let app = App {
        name: config.name.clone(),
        program: config.program.clone(),
        version: version.into(),
        publisher: config.publisher.clone(),
        homepage: config.homepage.clone(),
        id: windows.id.clone(),
        running: windows.running.clone(),
        path: windows.path,
        folders: windows.folders.clone(),
        registry: windows.registry.clone(),
        inno: windows.inno.clone(),
        license,
    };
    let icon = config.path(&windows.icon);
    let icon = std::fs::read(&icon).map_err(|e| Error::file(&icon, e))?;
    let app = serde_json::to_vec(&app).map_err(|e| Error(e.to_string()))?;
    let mut all = resources::icon(&icon)?;
    all.extend(resources::largest_png(&all).map(|png| Resource::data(ICON, Some(png))));
    all.push(resources::version(config, version));
    all.push(resources::manifest());
    all.push(Resource::data(APP, Some(app)));
    all.push(Resource::data(FILES, Some(zip(files)?)));
    std::fs::copy(stub, out).map_err(|e| Error::file(stub, e))?;
    resources::change(out, &all).map_err(|e| Error::file(out, e))
}

/// The installer can only be made on Windows.
#[cfg(not(windows))]
pub(crate) fn make(_: &Config, _: &str, _: &[(String, PathBuf)], _: &Path, _: &Path) -> Result<()> {
    Err(Error("the Windows installer can only be made on Windows".into()))
}
