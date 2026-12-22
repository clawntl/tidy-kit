//! Colours, sizes and fonts for egui apps.
//!
//! [`install`] once at the start; controls then read the [`Theme`] of the
//! light or dark mode that is on with [`Theme::of`]. An app changes any value
//! by handing its own themes to [`install_with`].
//!
//! The colours and sizes follow SolidCraft's built-in light and dark tokens
//! (`crates/theme` of <https://github.com/tangency-labs/solidcraft> at
//! `3d7e31e8`, MIT OR Apache-2.0).

use egui::{Color32, Context, CornerRadius, FontFamily, FontId, Id, Margin, Stroke, vec2};

const fn rgb(hex: u32) -> Color32 {
    Color32::from_rgb((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}

/// Every colour the controls draw with.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Theme {
    /// Dark or light, which decides egui's own base style.
    pub dark: bool,
    /// Behind everything.
    pub background: Color32,
    /// The list of pages at the side, and cards' headers.
    pub sidebar: Color32,
    /// Cards.
    pub card: Color32,
    /// Buttons, segments and list rows.
    pub control: Color32,
    /// Text fields.
    pub field: Color32,
    /// Under the pointer.
    pub hover: Color32,
    /// Around cards and panels.
    pub border: Color32,
    /// Around controls.
    pub control_border: Color32,
    /// Between rows, and a slider's track.
    pub rule: Color32,
    /// Text.
    pub text: Color32,
    /// Less important text.
    pub dim: Color32,
    /// What is on or chosen, and the main button.
    pub accent: Color32,
    /// Text on [`Theme::accent`].
    pub on_accent: Color32,
    /// Behind a selected row.
    pub selected: Color32,
    /// Text on [`Theme::selected`].
    pub selected_text: Color32,
    /// Something went wrong.
    pub error: Color32,
    /// Something needs attention.
    pub warning: Color32,
}

/// Sizes in points, the same in every theme.
pub mod size {
    /// Height of buttons, fields and segments.
    pub const CONTROL: f32 = 28.0;
    /// Height of a row in a list or in the list of pages.
    pub const ROW: f32 = 32.0;
    /// Width of a field for a word.
    pub const FIELD: f32 = 180.0;
    /// Width of a field or a choice with longer texts.
    pub const WIDE: f32 = 280.0;
    /// Width of the panel with the list of pages.
    pub const SIDEBAR: f32 = 200.0;
    /// Corners of controls.
    pub const RADIUS: u8 = 6;
    /// Corners of cards.
    pub const CARD_RADIUS: u8 = 8;
    /// Small text: group names, badges, hints.
    pub const SMALL: f32 = 11.5;
    /// Text.
    pub const BODY: f32 = 13.0;
    /// A card's title.
    pub const TITLE: f32 = 14.0;
    /// A page's heading.
    pub const HEADING: f32 = 20.0;
}

impl Theme {
    /// The dark theme.
    pub const DARK: Self = Self {
        dark: true,
        background: rgb(0x272B34),
        sidebar: rgb(0x2F343E),
        card: rgb(0x2F343E),
        control: rgb(0x1C1F26),
        field: rgb(0x1E2229),
        hover: rgb(0x363D4A),
        border: rgb(0x3F4552),
        control_border: rgb(0x4A5262),
        rule: rgb(0x3F4552),
        text: rgb(0xDEE2E8),
        dim: rgb(0xB4BBC8),
        accent: rgb(0x3A88EE),
        on_accent: rgb(0x0F1620),
        selected: rgb(0x2A466E),
        selected_text: rgb(0x9CC7F5),
        error: rgb(0xF06460),
        warning: rgb(0xECAA46),
    };

    /// The light theme.
    pub const LIGHT: Self = Self {
        dark: false,
        background: rgb(0xFFFFFF),
        sidebar: rgb(0xF4F6F9),
        card: rgb(0xF4F6F9),
        control: rgb(0xFFFFFF),
        field: rgb(0xFFFFFF),
        hover: rgb(0xE2EAF6),
        border: rgb(0xD5DBE3),
        control_border: rgb(0xC3CBD6),
        rule: rgb(0xE0E5EC),
        text: rgb(0x1B2430),
        dim: rgb(0x4A5868),
        accent: rgb(0x236EAD),
        on_accent: rgb(0xFFFFFF),
        selected: rgb(0xE8F1FA),
        selected_text: rgb(0x1A507F),
        error: rgb(0xA1342C),
        warning: rgb(0x9A5B00),
    };

    /// The theme of the mode that is on.
    pub fn of(ctx: &Context) -> Self {
        let dark = ctx.theme() == egui::Theme::Dark;
        let own: Option<Self> = ctx.data(|d| d.get_temp(key(dark)));
        own.unwrap_or(if dark { Self::DARK } else { Self::LIGHT })
    }

    /// The outline of a control.
    pub fn outline(&self) -> Stroke {
        Stroke::new(1.0, self.control_border)
    }

    fn style(&self, s: &mut egui::Style) {
        let mut v = if self.dark { egui::Visuals::dark() } else { egui::Visuals::light() };
        v.panel_fill = self.background;
        v.window_fill = self.background;
        v.window_stroke = Stroke::new(1.0, self.border);
        v.window_corner_radius = CornerRadius::same(size::CARD_RADIUS);
        v.menu_corner_radius = CornerRadius::same(size::RADIUS);
        v.extreme_bg_color = self.field;
        v.text_edit_bg_color = Some(self.field);
        v.faint_bg_color = self.card;
        v.weak_text_color = Some(self.dim);
        v.hyperlink_color = self.accent;
        v.error_fg_color = self.error;
        v.warn_fg_color = self.warning;
        v.selection.bg_fill = self.selected;
        v.selection.stroke = Stroke::new(1.0, self.accent);
        let w = &mut v.widgets;
        for (state, fill, border) in [
            (&mut w.noninteractive, self.background, self.border),
            (&mut w.inactive, self.control, self.control_border),
            (&mut w.hovered, self.hover, self.control_border),
            (&mut w.active, self.selected, self.accent),
            (&mut w.open, self.hover, self.control_border),
        ] {
            state.bg_fill = fill;
            state.weak_bg_fill = fill;
            state.bg_stroke = Stroke::new(1.0, border);
            state.fg_stroke = Stroke::new(1.0, self.text);
            state.corner_radius = CornerRadius::same(size::RADIUS);
            state.expansion = 0.0;
        }
        s.visuals = v;
        s.spacing.item_spacing = vec2(8.0, 6.0);
        s.spacing.button_padding = vec2(10.0, 4.0);
        s.spacing.interact_size.y = size::CONTROL;
        s.spacing.menu_margin = Margin::same(4);
        s.spacing.scroll = egui::style::ScrollStyle::thin();
        // Hints also show while the pointer moves.
        s.interaction.show_tooltips_only_when_still = false;
        s.interaction.tooltip_delay = 0.3;
        for (kind, font) in [
            (egui::TextStyle::Body, regular(size::BODY)),
            (egui::TextStyle::Button, regular(size::BODY)),
            (egui::TextStyle::Small, regular(size::SMALL)),
            (egui::TextStyle::Heading, semibold(size::HEADING)),
        ] {
            s.text_styles.insert(kind, font);
        }
    }
}

fn key(dark: bool) -> Id {
    Id::unique(("tidy-theme", dark))
}

/// The regular font.
pub fn regular(size: f32) -> FontId {
    FontId::proportional(size)
}

/// The semibold font, for headings and what is chosen. Needs [`install`].
pub fn semibold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(SEMIBOLD.into()))
}

const SEMIBOLD: &str = "tidy-semibold";

/// Sets up an app: the fonts, and both themes. Which one is on follows the
/// system until the app calls [`Context::set_theme`].
pub fn install(ctx: &Context) {
    install_with(ctx, Theme::LIGHT, Theme::DARK);
}

/// [`install`] with an app's own themes.
pub fn install_with(ctx: &Context, light: Theme, dark: Theme) {
    ctx.set_fonts(fonts());
    set(ctx, light, dark);
}

/// Changes the themes while the app runs.
pub fn set(ctx: &Context, light: Theme, dark: Theme) {
    for (theme, mode) in [(light, egui::Theme::Light), (dark, egui::Theme::Dark)] {
        ctx.data_mut(|d| d.insert_temp(key(mode == egui::Theme::Dark), theme));
        ctx.style_mut_of(mode, |s| theme.style(s));
    }
    ctx.request_repaint();
}

/// IBM Plex Sans, then what egui has for other characters.
pub fn fonts() -> egui::FontDefinitions {
    const PLEX: &[u8] = include_bytes!("../fonts/IBMPlexSans-Variable.ttf");

    let mut fonts = egui::FontDefinitions::default();
    let rest = fonts.families.entry(FontFamily::Proportional).or_default().clone();
    for (family, weight) in [(FontFamily::Proportional, 400.0), (FontFamily::Name(SEMIBOLD.into()), 600.0)] {
        let name = format!("IBM Plex Sans {weight}");
        let data = egui::FontData::from_static(PLEX).tweak(egui::FontTweak {
            coords: egui::epaint::text::VariationCoords::new([(b"wght", weight)]),
            ..Default::default()
        });
        fonts.font_data.insert(name.clone(), data.into());
        let mut all = vec![name];
        all.extend(rest.iter().cloned());
        fonts.families.insert(family, all);
    }
    fonts
}

/// WCAG contrast of two opaque colours: 1 for the same, 21 for black and
/// white. Text needs 4.5.
pub fn contrast(a: Color32, b: Color32) -> f32 {
    let light = |c: Color32| {
        let [r, g, b, _] = egui::Rgba::from(c).to_array();
        0.2126 * r + 0.7152 * g + 0.0722 * b
    };
    let (a, b) = (light(a), light(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_can_be_read() {
        for t in [Theme::LIGHT, Theme::DARK] {
            for fill in [t.background, t.sidebar, t.card, t.control, t.field, t.hover] {
                for ink in [t.text, t.dim] {
                    let c = contrast(ink, fill);
                    assert!(c >= 4.5, "{ink:?} on {fill:?}: {c}");
                }
            }
            for (ink, fill) in [(t.selected_text, t.selected), (t.on_accent, t.accent)] {
                let c = contrast(ink, fill);
                assert!(c >= 4.5, "{ink:?} on {fill:?}: {c}");
            }
            for ink in [t.error, t.warning] {
                let c = contrast(ink, t.background);
                assert!(c >= 4.5, "{ink:?}: {c}");
            }
        }
    }

    #[test]
    fn own_themes_are_found_again() {
        let ctx = Context::default();
        let mine = Theme { accent: Color32::RED, ..Theme::DARK };
        install_with(&ctx, Theme::LIGHT, mine);
        ctx.set_theme(egui::Theme::Dark);
        assert_eq!(Theme::of(&ctx), mine);
        ctx.set_theme(egui::Theme::Light);
        assert_eq!(Theme::of(&ctx), Theme::LIGHT);
    }
}
