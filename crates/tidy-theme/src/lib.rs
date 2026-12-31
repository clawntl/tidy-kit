//! Colours, sizes and fonts for egui apps.
//!
//! [`install`] once at the start; controls then read the [`Theme`] of the
//! light or dark mode that is on with [`Theme::of`]. An app changes any value
//! by handing its own themes to [`install_with`].
//!
//! The look is "floating plates": sunken grooves with raised pieces in them,
//! round handles, and cards that let the page show through.

use egui::{Color32, Context, CornerRadius, FontFamily, FontId, Frame, Id, Margin, Shadow, Stroke, vec2};

const fn rgb(hex: u32) -> Color32 {
    Color32::from_rgb((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}

/// Every colour the controls draw with.
///
/// One rule runs through them: what is sunk ([`Theme::groove`]) holds a value
/// or a choice, what is raised ([`Theme::control`]) is there to press, and the
/// accent marks what is chosen.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Theme {
    /// Dark or light, which decides egui's own base style.
    pub dark: bool,
    /// Behind everything.
    pub background: Color32,
    /// Sunk: lists, tabs, fields, the tracks of sliders and switches.
    pub groove: Color32,
    /// The raised piece in a groove that marks what is chosen.
    pub plate: Color32,
    /// Cards.
    pub card: Color32,
    /// What floats over the page: a card over a picture, open lists, hints.
    pub glass: Color32,
    /// How much shows through [`Theme::glass`], from 0 to 1.
    pub see_through: f32,
    /// Buttons.
    pub control: Color32,
    /// Buttons under the pointer.
    pub hover: Color32,
    /// The round handles of sliders and switches.
    pub handle: Color32,
    /// Around cards and what floats.
    pub border: Color32,
    /// Between rows.
    pub rule: Color32,
    /// Under what is raised.
    pub shadow: Color32,
    /// Text.
    pub text: Color32,
    /// Less important text.
    pub dim: Color32,
    /// Text and marks of what is chosen, and the filled part of a slider.
    pub accent: Color32,
    /// The main button, and switches that are on.
    pub primary: Color32,
    /// The main button under the pointer.
    pub primary_hover: Color32,
    /// Text on [`Theme::primary`].
    pub on_primary: Color32,
    /// Behind selected text and badges.
    pub selected: Color32,
    /// Text on [`Theme::selected`].
    pub selected_text: Color32,
    /// Something went wrong.
    pub error: Color32,
    /// Something needs attention.
    pub warning: Color32,
    /// Something works, or is there.
    pub good: Color32,
}

/// Sizes in points, the same in every theme.
pub mod size {
    /// Height of buttons, fields and segments.
    pub const CONTROL: f32 = 30.0;
    /// Height of tabs with a picture above each name.
    pub const TABS: f32 = 62.0;
    /// Width and height of the picture in such a tab.
    pub const TAB_ICON: f32 = 22.0;
    /// Height of a row in a list or in the list of pages.
    pub const ROW: f32 = 34.0;
    /// Width of a field for a word.
    pub const FIELD: f32 = 180.0;
    /// Width of a field or a choice with longer texts.
    pub const WIDE: f32 = 280.0;
    /// Width of the panel with the list of pages.
    pub const SIDEBAR: f32 = 212.0;
    /// Corners of controls.
    pub const RADIUS: u8 = 7;
    /// Corners of grooves that hold raised pieces.
    pub const GROOVE_RADIUS: u8 = 10;
    /// Between a groove's edge and the pieces in it.
    pub const GROOVE_MARGIN: i8 = 4;
    /// Corners of cards.
    pub const CARD_RADIUS: u8 = 12;
    /// Small text: group names, badges, hints.
    pub const SMALL: f32 = 11.5;
    /// Text.
    pub const BODY: f32 = 13.0;
    /// A card's title.
    pub const TITLE: f32 = 14.0;
    /// A page's heading.
    pub const HEADING: f32 = 20.0;
    /// The one thing that a card is about, such as the number of a version.
    pub const DISPLAY: f32 = 26.0;
}

impl Theme {
    /// The dark theme.
    pub const DARK: Self = Self {
        dark: true,
        background: rgb(0x30343C),
        groove: rgb(0x212429),
        plate: rgb(0x3D434E),
        card: rgb(0x383D46),
        glass: rgb(0x363A43),
        see_through: 0.22,
        control: rgb(0x555C6B),
        hover: rgb(0x626A7B),
        handle: rgb(0xE6E9EF),
        border: rgb(0x4C525E),
        rule: rgb(0x474C57),
        shadow: Color32::from_black_alpha(80),
        text: rgb(0xECEEF2),
        dim: rgb(0xB4BAC6),
        accent: rgb(0x7DB4FF),
        primary: rgb(0x3B74C9),
        primary_hover: rgb(0x336ABD),
        on_primary: rgb(0xFFFFFF),
        selected: rgb(0x2E4A73),
        selected_text: rgb(0xB5D5FF),
        error: rgb(0xFF9490),
        warning: rgb(0xF0B65A),
        good: rgb(0x7FD29A),
    };

    /// The light theme.
    pub const LIGHT: Self = Self {
        dark: false,
        background: rgb(0xE9ECF1),
        groove: rgb(0xCED5DF),
        plate: rgb(0xFFFFFF),
        card: rgb(0xF6F8FA),
        glass: rgb(0xF8FAFC),
        see_through: 0.2,
        control: rgb(0xBFC8D6),
        hover: rgb(0xB0BBCC),
        handle: rgb(0xFFFFFF),
        border: rgb(0xCBD2DC),
        rule: rgb(0xDDE2E9),
        shadow: Color32::from_black_alpha(40),
        text: rgb(0x1B2430),
        dim: rgb(0x455262),
        accent: rgb(0x1A5CA3),
        primary: rgb(0x2A6CB8),
        primary_hover: rgb(0x225EA5),
        on_primary: rgb(0xFFFFFF),
        selected: rgb(0xCFE2F6),
        selected_text: rgb(0x17487A),
        error: rgb(0xA1342C),
        warning: rgb(0x855000),
        good: rgb(0x1C6337),
    };

    /// The theme of the mode that is on.
    pub fn of(ctx: &Context) -> Self {
        let dark = ctx.theme() == egui::Theme::Dark;
        let own: Option<Self> = ctx.data(|d| d.get_temp(key(dark)));
        own.unwrap_or(if dark { Self::DARK } else { Self::LIGHT })
    }

    /// What floats, with its transparency.
    pub fn glass_fill(&self) -> Color32 {
        self.glass.gamma_multiply(1.0 - self.see_through.clamp(0.0, 1.0))
    }

    /// The frame of what floats.
    pub fn glass_frame(&self) -> Frame {
        Frame::NONE
            .fill(self.glass_fill())
            .stroke(Stroke::new(1.0, self.border))
            .corner_radius(size::CARD_RADIUS)
            .shadow(Shadow { offset: [0, 5], blur: 16, spread: 0, color: self.shadow.gamma_multiply(0.7) })
    }

    /// Right under a raised piece.
    pub fn plate_shadow(&self) -> Shadow {
        Shadow { offset: [0, 1], blur: 4, spread: 0, color: self.shadow }
    }

    fn style(&self, s: &mut egui::Style) {
        let mut v = if self.dark { egui::Visuals::dark() } else { egui::Visuals::light() };
        v.panel_fill = self.background;
        v.window_fill = self.glass_fill();
        v.window_stroke = Stroke::new(1.0, self.border);
        v.window_corner_radius = CornerRadius::same(size::CARD_RADIUS);
        v.menu_corner_radius = CornerRadius::same(size::GROOVE_RADIUS);
        v.popup_shadow = self.glass_frame().shadow;
        v.window_shadow = v.popup_shadow;
        v.extreme_bg_color = self.groove;
        v.text_edit_bg_color = Some(self.groove);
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
            (&mut w.inactive, self.control, Color32::TRANSPARENT),
            (&mut w.hovered, self.hover, Color32::TRANSPARENT),
            (&mut w.active, self.hover, self.accent),
            (&mut w.open, self.hover, Color32::TRANSPARENT),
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
            // Glass over the darkest and the lightest it floats on.
            let over = |under: Color32| t.glass.lerp_to_gamma(under, t.see_through);
            let glass = [over(t.groove), over(t.background), over(t.control)];
            let quiet = [t.background, t.groove, t.plate, t.card];
            for fill in quiet.into_iter().chain(glass) {
                for ink in [t.text, t.dim] {
                    let c = contrast(ink, fill);
                    assert!(c >= 4.5, "{ink:?} on {fill:?}: {c}");
                }
            }
            for (ink, fill) in [
                (t.text, t.control),
                (t.text, t.hover),
                (t.accent, t.plate),
                (t.selected_text, t.selected),
                (t.on_primary, t.primary),
                (t.on_primary, t.primary_hover),
                (t.error, t.background),
                (t.warning, t.background),
                (t.warning, t.groove),
                (t.error, t.groove),
                (t.dim, t.groove),
                (t.warning, over(t.background)),
            ] {
                let c = contrast(ink, fill);
                assert!(c >= 4.5, "{ink:?} on {fill:?}: {c}");
            }
        }
    }

    #[test]
    fn what_is_pressed_differs_from_what_is_behind_it() {
        for t in [Theme::LIGHT, Theme::DARK] {
            for behind in [t.background, t.card, t.glass] {
                for piece in [t.control, t.groove] {
                    let c = contrast(piece, behind);
                    assert!(c >= 1.2, "{piece:?} on {behind:?}: {c}");
                }
            }
            assert!(contrast(t.plate, t.groove) >= 1.3);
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
