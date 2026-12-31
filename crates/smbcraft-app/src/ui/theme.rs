//! Skins: DJCraft-inspired studio skin engine with 10 WCAG-checked palettes,
//! card decoration styles (DropShadow, NeonGlow, OrnateDoubleBorder, PillBracket),
//! and subtle vector-painted backdrops.
//!
//! Every colour the app draws comes from a [`Palette`], so switching the skin
//! restyles widgets, cards, backdrops, charts, and badges together. Palettes are
//! mathematically checked for WCAG 2 contrast in unit tests (text 4.5:1,
//! controls and chart marks 3:1).

use eframe::egui::{self, Color32, CornerRadius, Stroke};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum CardDecorStyle {
    Clean,
    #[default]
    DropShadow,
    NeonGlow,
    OrnateDoubleBorder,
    #[serde(alias = "LcarsBracket")]
    PillBracket,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum BackdropStyle {
    #[default]
    Solid,
    AmbientGlow,
    CarbonWeave,
    StarfieldGrid,
    BaroqueDamask,
    NeonHorizon,
    RobotCircuit,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Skin {
    #[default]
    Midnight,
    Daylight,
    Fjord,
    Sakura,
    Ember,
    CarbonStudio,
    #[serde(alias = "LcarsStarfleet")]
    StarshipConsole,
    BaroqueGold,
    SynthwaveOutrun,
    HighContrast,
}

impl Skin {
    pub const ALL: [Skin; 10] = [
        Skin::Midnight,
        Skin::Daylight,
        Skin::Fjord,
        Skin::Sakura,
        Skin::Ember,
        Skin::CarbonStudio,
        Skin::StarshipConsole,
        Skin::BaroqueGold,
        Skin::SynthwaveOutrun,
        Skin::HighContrast,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Skin::Midnight => "Midnight",
            Skin::Daylight => "Daylight",
            Skin::Fjord => "Fjord",
            Skin::Sakura => "Sakura",
            Skin::Ember => "Ember",
            Skin::CarbonStudio => "Carbon Studio",
            Skin::StarshipConsole => "Starship Console",
            Skin::BaroqueGold => "Baroque Velvet & Gold",
            Skin::SynthwaveOutrun => "Synthwave Outrun",
            Skin::HighContrast => "High Contrast",
        }
    }

    pub fn next(self) -> Skin {
        let idx = Self::ALL.iter().position(|s| *s == self).unwrap_or(0);
        Self::ALL[(idx + 1) % Self::ALL.len()]
    }

    pub fn from_str_loose(raw: &str) -> Option<Skin> {
        match raw
            .trim()
            .to_ascii_lowercase()
            .replace(['-', '_', ' '], "")
            .as_str()
        {
            "midnight" | "dark" => Some(Skin::Midnight),
            "daylight" | "light" => Some(Skin::Daylight),
            "fjord" | "nord" => Some(Skin::Fjord),
            "sakura" | "blossom" => Some(Skin::Sakura),
            "ember" | "amber" => Some(Skin::Ember),
            "carbon" | "carbonstudio" | "studio" => Some(Skin::CarbonStudio),
            "starship" | "starshipconsole" | "lcars" | "starfleet" | "lcarsstarfleet"
            | "startrek" => Some(Skin::StarshipConsole),
            "baroque" | "baroquegold" | "gold" | "velvet" => Some(Skin::BaroqueGold),
            "synthwave" | "synthwaveoutrun" | "outrun" | "neon" => Some(Skin::SynthwaveOutrun),
            "highcontrast" | "hc" | "contrast" => Some(Skin::HighContrast),
            _ => None,
        }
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
                decor: CardDecorStyle::DropShadow,
                backdrop: BackdropStyle::AmbientGlow,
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
                decor: CardDecorStyle::DropShadow,
                backdrop: BackdropStyle::Solid,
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
                decor: CardDecorStyle::DropShadow,
                backdrop: BackdropStyle::AmbientGlow,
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
                decor: CardDecorStyle::DropShadow,
                backdrop: BackdropStyle::Solid,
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
                decor: CardDecorStyle::DropShadow,
                backdrop: BackdropStyle::AmbientGlow,
            },
            Skin::CarbonStudio => Palette {
                dark: true,
                bg: hex(0x0E1014),
                panel: hex(0x14181F),
                card: hex(0x1D222B),
                border: hex(0x3D4657),
                outline: hex(0x8692A6),
                text: hex(0xF4F7FA),
                muted: hex(0xB0B9C8),
                accent: hex(0x2DD4BF),
                on_accent: hex(0x082622),
                good: hex(0x4ADE80),
                warn: hex(0xFBBF24),
                bad: hex(0xFB7185),
                info: hex(0x60A5FA),
                series: [
                    hex(0x2DD4BF),
                    hex(0xFB923C),
                    hex(0x60A5FA),
                    hex(0xFACC15),
                    hex(0x4ADE80),
                    hex(0xFB7185),
                    hex(0xC084FC),
                    hex(0xF472B6),
                ],
                decor: CardDecorStyle::DropShadow,
                backdrop: BackdropStyle::CarbonWeave,
            },
            Skin::StarshipConsole => Palette {
                dark: true,
                bg: hex(0x060710),
                panel: hex(0x101224),
                card: hex(0x161830),
                border: hex(0xFF9900),
                outline: hex(0xCC99FF),
                text: hex(0xFFF4D6),
                muted: hex(0xCC99FF),
                accent: hex(0xFF9900),
                on_accent: hex(0x140A00),
                good: hex(0x55CCFF),
                warn: hex(0xFFCC66),
                bad: hex(0xFF6666),
                info: hex(0x9999FF),
                series: [
                    hex(0xFF9900),
                    hex(0x9999FF),
                    hex(0x55CCFF),
                    hex(0xFFCC66),
                    hex(0xFF9966),
                    hex(0xCC99CC),
                    hex(0xFF6666),
                    hex(0x66EEAA),
                ],
                decor: CardDecorStyle::PillBracket,
                backdrop: BackdropStyle::StarfieldGrid,
            },
            Skin::BaroqueGold => Palette {
                dark: true,
                bg: hex(0x18060E),
                panel: hex(0x260A15),
                card: hex(0x320E1B),
                border: hex(0xE5B84B),
                outline: hex(0xD4A843),
                text: hex(0xFFF6E0),
                muted: hex(0xECCB86),
                accent: hex(0xF5C542),
                on_accent: hex(0x1E080F),
                good: hex(0x34D399),
                warn: hex(0xFBBF24),
                bad: hex(0xFB7185),
                info: hex(0x93C5FD),
                series: [
                    hex(0xF5C542),
                    hex(0x34D399),
                    hex(0x93C5FD),
                    hex(0xFB7185),
                    hex(0xC084FC),
                    hex(0xFDBA74),
                    hex(0xF472B6),
                    hex(0xFDE047),
                ],
                decor: CardDecorStyle::OrnateDoubleBorder,
                backdrop: BackdropStyle::BaroqueDamask,
            },
            Skin::SynthwaveOutrun => Palette {
                dark: true,
                bg: hex(0x0D0624),
                panel: hex(0x180A3E),
                card: hex(0x210F52),
                border: hex(0x00F0FF),
                outline: hex(0xF472B6),
                text: hex(0xFCF6FF),
                muted: hex(0xF0A6FF),
                accent: hex(0x00F0FF),
                on_accent: hex(0x0A0420),
                good: hex(0x4ADE80),
                warn: hex(0xFFB800),
                bad: hex(0xFF5C8D),
                info: hex(0xC084FC),
                series: [
                    hex(0x00F0FF),
                    hex(0xFF5CA8),
                    hex(0xFFB800),
                    hex(0xC084FC),
                    hex(0x4ADE80),
                    hex(0x67E8F9),
                    hex(0xFDE047),
                    hex(0xFB7185),
                ],
                decor: CardDecorStyle::NeonGlow,
                backdrop: BackdropStyle::NeonHorizon,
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
                decor: CardDecorStyle::Clean,
                backdrop: BackdropStyle::Solid,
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
    pub decor: CardDecorStyle,
    pub backdrop: BackdropStyle,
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
        Self::mix(self.card, self.accent, if self.dark { 0.30 } else { 0.22 })
    }

    /// A colour as a faint fill on a card.
    pub fn tint(&self, c: Color32, strength: f32) -> Color32 {
        Self::mix(self.card, c, strength)
    }

    /// Secondary accent colour (used for bracket caps, neon rims, and highlights).
    pub fn accent_alt(&self) -> Color32 {
        self.series[1]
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

/// Paint a crisp, deterministic DJCraft-inspired backdrop on the background layer.
pub fn paint_backdrop(ctx: &egui::Context, pal: &Palette) {
    let rect = ctx.content_rect();
    let painter = ctx.layer_painter(egui::LayerId::background());
    painter.rect_filled(rect, 0.0, pal.bg);

    match pal.backdrop {
        BackdropStyle::Solid => {}
        BackdropStyle::AmbientGlow => {
            let glow_a =
                Color32::from_rgba_unmultiplied(pal.accent.r(), pal.accent.g(), pal.accent.b(), 18);
            let glow_b =
                Color32::from_rgba_unmultiplied(pal.info.r(), pal.info.g(), pal.info.b(), 14);
            painter.circle_filled(
                egui::pos2(
                    rect.left() + rect.width() * 0.18,
                    rect.top() + rect.height() * 0.14,
                ),
                260.0,
                glow_a,
            );
            painter.circle_filled(
                egui::pos2(
                    rect.left() + rect.width() * 0.84,
                    rect.top() + rect.height() * 0.78,
                ),
                300.0,
                glow_b,
            );
        }
        BackdropStyle::CarbonWeave => {
            let step = 18.0_f32;
            let col_a =
                Color32::from_rgba_unmultiplied(pal.accent.r(), pal.accent.g(), pal.accent.b(), 20);
            let col_b =
                Color32::from_rgba_unmultiplied(pal.border.r(), pal.border.g(), pal.border.b(), 24);
            let h = rect.height();
            let mut x = rect.left() - h;
            let mut i = 0u32;
            while x < rect.right() + h {
                let c = if i.is_multiple_of(2) { col_a } else { col_b };
                painter.line_segment(
                    [egui::pos2(x, rect.top()), egui::pos2(x + h, rect.bottom())],
                    Stroke::new(1.2, c),
                );
                x += step;
                i += 1;
            }
        }
        BackdropStyle::StarfieldGrid => {
            // Subtle grid + deterministic starfield dots.
            let grid_col =
                Color32::from_rgba_unmultiplied(pal.accent.r(), pal.accent.g(), pal.accent.b(), 18);
            let step = 64.0_f32;
            let mut x = rect.left();
            while x < rect.right() {
                painter.line_segment(
                    [egui::pos2(x, rect.top()), egui::pos2(x, rect.bottom())],
                    Stroke::new(0.8, grid_col),
                );
                x += step;
            }
            let mut y = rect.top();
            while y < rect.bottom() {
                painter.line_segment(
                    [egui::pos2(rect.left(), y), egui::pos2(rect.right(), y)],
                    Stroke::new(0.8, grid_col),
                );
                y += step;
            }
            let star_col = Color32::from_rgba_unmultiplied(255, 244, 214, 70);
            for i in 0..42u32 {
                let fx = ((i.wrapping_mul(73) % 97) as f32 + 1.5) / 100.0;
                let fy = ((i.wrapping_mul(41) % 89) as f32 + 2.5) / 94.0;
                let r = if i.is_multiple_of(5) { 1.8 } else { 1.1 };
                painter.circle_filled(
                    egui::pos2(
                        rect.left() + rect.width() * fx,
                        rect.top() + rect.height() * fy,
                    ),
                    r,
                    star_col,
                );
            }
        }
        BackdropStyle::BaroqueDamask => {
            // Gilded diamond lattice & ornate rosette medallion filigree (DJCraft standard).
            let tile = 54.0_f32;
            let gold =
                Color32::from_rgba_unmultiplied(pal.border.r(), pal.border.g(), pal.border.b(), 64);
            let accent =
                Color32::from_rgba_unmultiplied(pal.accent.r(), pal.accent.g(), pal.accent.b(), 44);
            let mut y = rect.top() - tile;
            let mut row = 0u32;
            while y < rect.bottom() + tile {
                let mut x = rect.left() - tile
                    + if row.is_multiple_of(2) {
                        0.0
                    } else {
                        tile * 0.5
                    };
                while x < rect.right() + tile {
                    let cx = x + tile * 0.5;
                    let cy = y + tile * 0.5;
                    let r = tile * 0.44;
                    let top = egui::pos2(cx, cy - r);
                    let right = egui::pos2(cx + r, cy);
                    let bot = egui::pos2(cx, cy + r);
                    let left = egui::pos2(cx - r, cy);
                    painter.line_segment([top, right], Stroke::new(1.4, gold));
                    painter.line_segment([right, bot], Stroke::new(1.4, gold));
                    painter.line_segment([bot, left], Stroke::new(1.4, gold));
                    painter.line_segment([left, top], Stroke::new(1.4, gold));
                    painter.circle_stroke(egui::pos2(cx, cy), r * 0.42, Stroke::new(1.2, gold));
                    painter.circle_filled(egui::pos2(cx, cy), r * 0.16, accent);
                    x += tile;
                }
                y += tile * 0.85;
                row += 1;
            }
        }
        BackdropStyle::NeonHorizon => {
            // Outrun cyan/magenta ambient orbs + perspective horizon lines.
            let cyan =
                Color32::from_rgba_unmultiplied(pal.accent.r(), pal.accent.g(), pal.accent.b(), 22);
            let mag = Color32::from_rgba_unmultiplied(
                pal.accent_alt().r(),
                pal.accent_alt().g(),
                pal.accent_alt().b(),
                22,
            );
            painter.circle_filled(
                egui::pos2(
                    rect.left() + rect.width() * 0.22,
                    rect.top() + rect.height() * 0.22,
                ),
                240.0,
                mag,
            );
            painter.circle_filled(
                egui::pos2(
                    rect.left() + rect.width() * 0.78,
                    rect.top() + rect.height() * 0.75,
                ),
                280.0,
                cyan,
            );
            let horizon_y = rect.top() + rect.height() * 0.62;
            for i in 0..8 {
                let t = (i as f32) / 7.0;
                let y = horizon_y + (rect.bottom() - horizon_y) * (t * t);
                painter.line_segment(
                    [egui::pos2(rect.left(), y), egui::pos2(rect.right(), y)],
                    Stroke::new(1.0, cyan),
                );
            }
        }
        BackdropStyle::RobotCircuit => {
            // Procedural PCB traces, chamfered elbows, servo gears, and minimalist robot-visor tiles.
            let tile = 96.0_f32;
            let trace_col =
                Color32::from_rgba_unmultiplied(pal.accent.r(), pal.accent.g(), pal.accent.b(), 44);
            let node_col = Color32::from_rgba_unmultiplied(
                pal.accent_alt().r(),
                pal.accent_alt().g(),
                pal.accent_alt().b(),
                58,
            );
            let chassis_col =
                Color32::from_rgba_unmultiplied(pal.border.r(), pal.border.g(), pal.border.b(), 52);
            let mut row = 0u32;
            let mut y = rect.top();
            while y < rect.bottom() + tile {
                let mut col = 0u32;
                let mut x = rect.left();
                while x < rect.right() + tile {
                    let cx = x + tile * 0.5;
                    let cy = y + tile * 0.5;
                    let p0 = egui::pos2(x + 8.0, y + 18.0);
                    let p1 = egui::pos2(x + tile * 0.42, y + 18.0);
                    let p2 = egui::pos2(x + tile * 0.58, y + 34.0);
                    let p3 = egui::pos2(x + tile - 10.0, y + 34.0);
                    painter.line_segment([p0, p1], Stroke::new(1.3, trace_col));
                    painter.line_segment([p1, p2], Stroke::new(1.3, trace_col));
                    painter.line_segment([p2, p3], Stroke::new(1.3, trace_col));
                    painter.circle_stroke(p0, 3.0, Stroke::new(1.2, node_col));
                    painter.circle_filled(p3, 2.4, trace_col);
                    if (row + col).is_multiple_of(2) {
                        let gr = 14.0_f32;
                        painter.circle_stroke(
                            egui::pos2(cx, cy + 14.0),
                            gr,
                            Stroke::new(1.3, chassis_col),
                        );
                        painter.circle_stroke(
                            egui::pos2(cx, cy + 14.0),
                            5.0,
                            Stroke::new(1.1, trace_col),
                        );
                        for tooth in 0..6u32 {
                            let ang = (tooth as f32) * std::f32::consts::FRAC_PI_3;
                            let a = egui::pos2(cx + ang.cos() * gr, cy + 14.0 + ang.sin() * gr);
                            let b = egui::pos2(
                                cx + ang.cos() * (gr + 4.5),
                                cy + 14.0 + ang.sin() * (gr + 4.5),
                            );
                            painter.line_segment([a, b], Stroke::new(2.0, chassis_col));
                        }
                    } else {
                        let head = egui::Rect::from_center_size(
                            egui::pos2(cx, cy + 16.0),
                            egui::vec2(26.0, 20.0),
                        );
                        painter.rect_stroke(
                            head,
                            CornerRadius::same(4),
                            Stroke::new(1.3, chassis_col),
                            egui::StrokeKind::Inside,
                        );
                        painter.line_segment(
                            [egui::pos2(cx, head.top()), egui::pos2(cx, head.top() - 7.0)],
                            Stroke::new(1.2, chassis_col),
                        );
                        painter.circle_filled(egui::pos2(cx, head.top() - 8.5), 2.2, node_col);
                        painter.circle_filled(egui::pos2(cx - 5.5, cy + 15.5), 2.2, trace_col);
                        painter.circle_filled(egui::pos2(cx + 5.5, cy + 15.5), 2.2, trace_col);
                    }
                    x += tile;
                    col += 1;
                }
                y += tile;
                row += 1;
            }
        }
    }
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
    v.extreme_bg_color = Palette::mix(pal.card, pal.bg, 0.30);
    v.faint_bg_color = Palette::mix(pal.card, pal.border, 0.25);
    v.code_bg_color = Palette::mix(pal.card, pal.bg, 0.5);
    v.hyperlink_color = pal.accent;
    v.warn_fg_color = pal.warn;
    v.error_fg_color = pal.bad;
    v.window_stroke = Stroke::new(1.2, pal.border);
    v.window_corner_radius = match pal.decor {
        CardDecorStyle::PillBracket => CornerRadius::same(14),
        CardDecorStyle::OrnateDoubleBorder => CornerRadius::same(4),
        _ => CornerRadius::same(12),
    };
    v.menu_corner_radius = CornerRadius::same(8);
    v.striped = true;
    v.selection.bg_fill = pal.selection();
    v.selection.stroke = Stroke::new(1.5, pal.accent);

    let radius = match pal.decor {
        CardDecorStyle::PillBracket => CornerRadius::same(10),
        CardDecorStyle::OrnateDoubleBorder => CornerRadius::same(4),
        _ => CornerRadius::same(7),
    };
    let w = &mut v.widgets;
    w.noninteractive.bg_fill = pal.card;
    w.noninteractive.weak_bg_fill = pal.card;
    w.noninteractive.bg_stroke = Stroke::new(1.0, pal.border);
    w.noninteractive.fg_stroke = Stroke::new(1.0, pal.text);
    w.noninteractive.corner_radius = radius;

    let control = Palette::mix(pal.card, pal.outline, 0.16);
    w.inactive.bg_fill = control;
    w.inactive.weak_bg_fill = control;
    w.inactive.bg_stroke = Stroke::new(1.2, pal.outline);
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
