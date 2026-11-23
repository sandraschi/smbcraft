//! Skins: named colour palettes plus the egui style built from them.
//!
//! Every colour the app draws comes from a [`Palette`], so switching the skin
//! restyles widgets, charts and badges together. Palettes are checked for
//! WCAG contrast in the tests below (text 4.5:1, controls and chart marks 3:1).

use eframe::egui::{self, Color32, CornerRadius, Stroke};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Skin {
    #[default]
    Midnight,
    Daylight,
    Fjord,
    Sakura,
    Ember,
    HighContrast,
}

impl Skin {
    pub const ALL: [Skin; 6] = [
        Skin::Midnight,
        Skin::Daylight,
        Skin::Fjord,
        Skin::Sakura,
        Skin::Ember,
        Skin::HighContrast,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Skin::Midnight => "Midnight",
            Skin::Daylight => "Daylight",
            Skin::Fjord => "Fjord",
            Skin::Sakura => "Sakura",
            Skin::Ember => "Ember",
            Skin::HighContrast => "High Contrast",
        }
    }

    pub fn next(self) -> Skin {
        let idx = Self::ALL.iter().position(|s| *s == self).unwrap_or(0);
        Self::ALL[(idx + 1) % Self::ALL.len()]
    }

    pub fn palette(self) -> Palette {
        match self {
            Skin::Midnight => Palette {
                dark: true,
                bg: hex(0x0B1220),
                panel: hex(0x0F172A),
                card: hex(0x162033),
                border: hex(0x2A3A55),
                outline: hex(0x7C8BA3),
                text: hex(0xF1F5F9),
                muted: hex(0xA9B6CA),
                accent: hex(0x38BDF8),
                on_accent: hex(0x082F49),
                good: hex(0x4ADE80),
                warn: hex(0xFBBF24),
                bad: hex(0xF87171),
                info: hex(0xA78BFA),
                series: [
                    hex(0x38BDF8),
                    hex(0x4ADE80),
                    hex(0xFBBF24),
                    hex(0xF472B6),
                    hex(0xA78BFA),
                    hex(0xFB923C),
                    hex(0x2DD4BF),
                    hex(0xE879F9),
                ],
            },
            Skin::Daylight => Palette {
                dark: false,
                bg: hex(0xF4F6FA),
                panel: hex(0xE9EEF5),
                card: hex(0xFFFFFF),
                border: hex(0xB8C2D1),
                outline: hex(0x7A8699),
                text: hex(0x0F172A),
                muted: hex(0x475569),
                accent: hex(0x0B63CE),
                on_accent: hex(0xFFFFFF),
                good: hex(0x15803D),
                warn: hex(0xB45309),
                bad: hex(0xB91C1C),
                info: hex(0x6D28D9),
                series: [
                    hex(0x0B63CE),
                    hex(0x15803D),
                    hex(0xB45309),
                    hex(0xBE185D),
                    hex(0x6D28D9),
                    hex(0xC2410C),
                    hex(0x0F766E),
                    hex(0xA21CAF),
                ],
            },
            Skin::Fjord => Palette {
                dark: true,
                bg: hex(0x2B303B),
                panel: hex(0x242933),
                card: hex(0x313744),
                border: hex(0x4C566A),
                outline: hex(0x8390A8),
                text: hex(0xECEFF4),
                muted: hex(0xC0C8D6),
                accent: hex(0x88C0D0),
                on_accent: hex(0x1D2630),
                good: hex(0xA3BE8C),
                warn: hex(0xEBCB8B),
                bad: hex(0xE8959A),
                info: hex(0xC4A3BF),
                series: [
                    hex(0x88C0D0),
                    hex(0xA3BE8C),
                    hex(0xEBCB8B),
                    hex(0xD08770),
                    hex(0xC4A3BF),
                    hex(0x81A1C1),
                    hex(0x8FBCBB),
                    hex(0xE8959A),
                ],
            },
            Skin::Sakura => Palette {
                dark: false,
                bg: hex(0xFBF5F7),
                panel: hex(0xF4E6EC),
                card: hex(0xFFFFFF),
                border: hex(0xD9B3C3),
                outline: hex(0xA8738A),
                text: hex(0x2A1420),
                muted: hex(0x6B4455),
                accent: hex(0xC2185B),
                on_accent: hex(0xFFFFFF),
                good: hex(0x2E7D32),
                warn: hex(0x9A5800),
                bad: hex(0xB3261E),
                info: hex(0x5E35B1),
                series: [
                    hex(0xC2185B),
                    hex(0x2E7D32),
                    hex(0x9A5800),
                    hex(0x1565C0),
                    hex(0x6A1B9A),
                    hex(0xD84315),
                    hex(0x00796B),
                    hex(0x8E24AA),
                ],
            },
            Skin::Ember => Palette {
                dark: true,
                bg: hex(0x1E1814),
                panel: hex(0x17120F),
                card: hex(0x2A211B),
                border: hex(0x4A3A2E),
                outline: hex(0x9A836F),
                text: hex(0xFBF3EA),
                muted: hex(0xCDB9A5),
                accent: hex(0xFB923C),
                on_accent: hex(0x2A1407),
                good: hex(0x86EFAC),
                warn: hex(0xFDE047),
                bad: hex(0xFCA5A5),
                info: hex(0xC4B5FD),
                series: [
                    hex(0xFB923C),
                    hex(0xFDE047),
                    hex(0x86EFAC),
                    hex(0x67E8F9),
                    hex(0xC4B5FD),
                    hex(0xF9A8D4),
                    hex(0xFCA5A5),
                    hex(0xFDBA74),
                ],
            },
            Skin::HighContrast => Palette {
                dark: true,
                bg: hex(0x000000),
                panel: hex(0x000000),
                card: hex(0x0A0A0A),
                border: hex(0xFFFFFF),
                outline: hex(0xFFFFFF),
                text: hex(0xFFFFFF),
                muted: hex(0xE5E5E5),
                accent: hex(0xFFD400),
                on_accent: hex(0x000000),
                good: hex(0x00FF7F),
                warn: hex(0xFFD400),
                bad: hex(0xFF6B6B),
                info: hex(0x66CCFF),
                series: [
                    hex(0xFFD400),
                    hex(0x00FF7F),
                    hex(0x66CCFF),
                    hex(0xFF6B6B),
                    hex(0xFF99FF),
                    hex(0xFFA500),
                    hex(0xFFFFFF),
                    hex(0x00FFFF),
                ],
            },
        }
    }
}

/// Theme tokens. `border` is decorative (card edges, grid lines); `outline`
/// is for interactive controls and meets 3:1 against `card` and `panel`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Palette {
    pub dark: bool,
    pub bg: Color32,
    pub panel: Color32,
    pub card: Color32,
    pub border: Color32,
    pub outline: Color32,
    pub text: Color32,
    pub muted: Color32,
    pub accent: Color32,
    pub on_accent: Color32,
    pub good: Color32,
    pub warn: Color32,
    pub bad: Color32,
    pub info: Color32,
    pub series: [Color32; 8],
}

impl Palette {
    pub fn series(&self, idx: usize) -> Color32 {
        self.series[idx % self.series.len()]
    }

    /// `a` blended toward `b` by `t` (0..=1), opaque.
    pub fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
        let t = t.clamp(0.0, 1.0);
        let f = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
        Color32::from_rgb(f(a.r(), b.r()), f(a.g(), b.g()), f(a.b(), b.b()))
    }

    /// Fill behind selected items; body text stays readable on it.
    pub fn selection(&self) -> Color32 {
        Self::mix(self.card, self.accent, if self.dark { 0.32 } else { 0.22 })
    }

    /// A colour as a faint fill on a card.
    pub fn tint(&self, c: Color32, strength: f32) -> Color32 {
        Self::mix(self.card, c, strength)
    }
}

const fn hex(v: u32) -> Color32 {
    Color32::from_rgb(
        ((v >> 16) & 0xFF) as u8,
        ((v >> 8) & 0xFF) as u8,
        (v & 0xFF) as u8,
    )
}

#[cfg(test)]
fn rel_luminance(c: Color32) -> f32 {
    let ch = |v: u8| {
        let s = v as f32 / 255.0;
        if s <= 0.039_28 {
            s / 12.92
        } else {
            ((s + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * ch(c.r()) + 0.7152 * ch(c.g()) + 0.0722 * ch(c.b())
}

/// WCAG 2 contrast ratio between two opaque colours.
#[cfg(test)]
pub fn contrast(a: Color32, b: Color32) -> f32 {
    let (la, lb) = (rel_luminance(a), rel_luminance(b));
    let (hi, lo) = if la > lb { (la, lb) } else { (lb, la) };
    (hi + 0.05) / (lo + 0.05)
}

/// Install the palette as the egui style for both light and dark themes.
pub fn apply(ctx: &egui::Context, pal: &Palette) {
    let theme = if pal.dark {
        egui::Theme::Dark
    } else {
        egui::Theme::Light
    };
    let mut style = (*ctx.style_of(theme)).clone();
    for (ts, font) in [
        (egui::TextStyle::Heading, egui::FontId::proportional(22.0)),
        (egui::TextStyle::Body, egui::FontId::proportional(14.5)),
        (egui::TextStyle::Button, egui::FontId::proportional(14.0)),
        (egui::TextStyle::Monospace, egui::FontId::monospace(13.0)),
        (egui::TextStyle::Small, egui::FontId::proportional(12.0)),
    ] {
        style.text_styles.insert(ts, font);
    }
    style.spacing.item_spacing = egui::Vec2::new(10.0, 8.0);
    style.spacing.button_padding = egui::Vec2::new(12.0, 6.0);
    style.spacing.interact_size.y = 30.0;

    let mut v = if pal.dark {
        egui::Visuals::dark()
    } else {
        egui::Visuals::light()
    };
    v.override_text_color = Some(pal.text);
    v.panel_fill = pal.panel;
    v.window_fill = pal.card;
    v.extreme_bg_color = Palette::mix(pal.card, pal.bg, 0.6);
    v.faint_bg_color = Palette::mix(pal.card, pal.border, 0.25);
    v.code_bg_color = Palette::mix(pal.card, pal.bg, 0.5);
    v.hyperlink_color = pal.accent;
    v.warn_fg_color = pal.warn;
    v.error_fg_color = pal.bad;
    v.window_stroke = Stroke::new(1.0, pal.border);
    v.window_corner_radius = CornerRadius::same(12);
    v.menu_corner_radius = CornerRadius::same(8);
    v.striped = true;
    v.selection.bg_fill = pal.selection();
    v.selection.stroke = Stroke::new(1.5, pal.accent);

    let radius = CornerRadius::same(7);
    let w = &mut v.widgets;
    w.noninteractive.bg_fill = pal.card;
    w.noninteractive.weak_bg_fill = pal.card;
    w.noninteractive.bg_stroke = Stroke::new(1.0, pal.border);
    w.noninteractive.fg_stroke = Stroke::new(1.0, pal.text);
    w.noninteractive.corner_radius = radius;

    let control = Palette::mix(pal.card, pal.outline, 0.12);
    w.inactive.bg_fill = control;
    w.inactive.weak_bg_fill = control;
    w.inactive.bg_stroke = Stroke::new(1.0, pal.outline);
    w.inactive.fg_stroke = Stroke::new(1.0, pal.text);
    w.inactive.corner_radius = radius;

    let hover = Palette::mix(pal.card, pal.accent, 0.22);
    w.hovered.bg_fill = hover;
    w.hovered.weak_bg_fill = hover;
    w.hovered.bg_stroke = Stroke::new(1.5, pal.accent);
    w.hovered.fg_stroke = Stroke::new(1.5, pal.text);
    w.hovered.corner_radius = radius;

    let active = Palette::mix(pal.card, pal.accent, 0.35);
    w.active.bg_fill = active;
    w.active.weak_bg_fill = active;
    w.active.bg_stroke = Stroke::new(2.0, pal.accent);
    w.active.fg_stroke = Stroke::new(2.0, pal.text);
    w.active.corner_radius = radius;

    w.open.bg_fill = hover;
    w.open.weak_bg_fill = hover;
    w.open.bg_stroke = Stroke::new(1.0, pal.accent);
    w.open.fg_stroke = Stroke::new(1.0, pal.text);
    w.open.corner_radius = radius;

    style.visuals = v;
    ctx.set_style_of(theme, style);
    ctx.set_theme(theme);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_skin_meets_wcag_contrast() {
        for skin in Skin::ALL {
            let p = skin.palette();
            for surface in [p.bg, p.panel, p.card] {
                assert!(contrast(p.text, surface) >= 4.5, "{skin:?} text");
                assert!(contrast(p.muted, surface) >= 4.5, "{skin:?} muted");
                assert!(contrast(p.outline, surface) >= 3.0, "{skin:?} outline");
            }
            assert!(contrast(p.on_accent, p.accent) >= 4.5, "{skin:?} on_accent");
            assert!(
                contrast(p.text, p.selection()) >= 4.5,
                "{skin:?} selected text"
            );
            for c in [p.accent, p.good, p.warn, p.bad, p.info]
                .into_iter()
                .chain(p.series)
            {
                assert!(contrast(c, p.card) >= 3.0, "{skin:?} mark {c:?}");
            }
        }
    }

    #[test]
    fn skin_cycle_visits_every_skin() {
        let mut s = Skin::Midnight;
        let mut seen = vec![s];
        for _ in 1..Skin::ALL.len() {
            s = s.next();
            seen.push(s);
        }
        assert_eq!(s.next(), Skin::Midnight);
        seen.dedup();
        assert_eq!(seen.len(), Skin::ALL.len());
    }
}
