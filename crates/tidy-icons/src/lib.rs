//! The icons that the apps share: files, media, arrows, sketching, solids, views.
//!
//! With `tidy-ui`, a [`Drawing`] goes wherever an icon goes, in the colours of
//! the theme. Without it, [`Drawing::svg`] gives a picture file, and
//! [`outlines`] the points of its lines. `docs/icons-dark.png` shows them all.
//!
//! All are our own. New ones belong here and not into an app: then every app
//! has them. A name stays as it is, because apps keep it in their settings.

mod drawings;
mod path;

pub use path::{Outline, outlines, triangles};

/// An icon on 24 by 24 units: filled shapes, and lines 1.5 wide over them.
#[derive(Debug, PartialEq, Eq)]
pub struct Drawing {
    /// Its name in files.
    pub name: &'static str,
    /// Its name for people, in English.
    pub title: &'static str,
    /// Filled shapes, as SVG paths. The unused ones are empty.
    pub fills: [(&'static str, Shade); 3],
    /// Lines, as an SVG path.
    pub lines: &'static str,
}

/// How strong the colour of a filled shape is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shade {
    /// Behind lines.
    Pale,
    /// A side in full light.
    Light,
    /// A side.
    Middle,
    /// A side in the shade.
    Dark,
}

/// All drawings.
pub fn all() -> impl Iterator<Item = &'static Drawing> {
    drawings::VIEWS.iter().chain(drawings::DRAWINGS)
}

/// The drawing with this name.
pub fn named(name: &str) -> Option<&'static Drawing> {
    all().find(|d| d.name == name)
}

/// The drawing with this title, in capital letters or not.
pub fn titled(title: &str) -> Option<&'static Drawing> {
    all().find(|d| d.title.eq_ignore_ascii_case(title))
}

impl Drawing {
    /// The filled shapes that are used.
    pub fn filled(&self) -> impl Iterator<Item = (&'static str, Shade)> {
        self.fills.into_iter().filter(|(path, _)| !path.is_empty())
    }

    /// As an SVG file, in blue with dark lines.
    pub fn svg(&self) -> String {
        let fills = self.filled().map(|(path, shade)| {
            let colour = match shade {
                Shade::Pale => "#8fbfec",
                Shade::Light => "#6aaae6",
                Shade::Middle => "#3d8bd9",
                Shade::Dark => "#2a6cb0",
            };
            format!(r#"<path d="{path}" fill="{colour}"/>"#)
        });
        let fills: String = fills.collect();
        let lines = self.lines;
        format!(
            r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" width="24" height="24" fill="none" stroke="#333" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round">{fills}<path d="{lines}"/></svg>"##
        )
    }
}
