//! Shared building blocks: cards, KPI tiles, status badges, page header.

use super::charts;
use super::theme::{CardDecorStyle, Palette};
use eframe::egui::{
    self, vec2, Color32, CornerRadius, Margin, Response, RichText, Sense, Shadow, Stroke,
    StrokeKind, Ui,
};

fn card_frame(pal: &Palette, margin: i8) -> egui::Frame {
    let corner = match pal.decor {
        CardDecorStyle::LcarsBracket => CornerRadius::same(14),
        CardDecorStyle::OrnateDoubleBorder => CornerRadius::same(4),
        _ => CornerRadius::same(12),
    };
    let bw = match pal.decor {
        CardDecorStyle::Clean => 1.0,
        CardDecorStyle::DropShadow => 1.0,
        _ => 1.8,
    };
    let border_col = match pal.decor {
        CardDecorStyle::NeonGlow => pal.accent,
        _ => pal.border,
    };
    let shadow = match pal.decor {
        CardDecorStyle::Clean => Shadow::NONE,
        CardDecorStyle::DropShadow => Shadow {
            offset: [3, 4],
            blur: 14,
            spread: 1,
            color: Color32::from_rgba_unmultiplied(0, 0, 0, if pal.dark { 125 } else { 42 }),
        },
        CardDecorStyle::NeonGlow => Shadow {
            offset: [0, 0],
            blur: 16,
            spread: 1,
            color: Color32::from_rgba_unmultiplied(
                pal.accent.r(),
                pal.accent.g(),
                pal.accent.b(),
                110,
            ),
        },
        CardDecorStyle::OrnateDoubleBorder => Shadow {
            offset: [3, 4],
            blur: 12,
            spread: 1,
            color: Color32::from_rgba_unmultiplied(
                pal.border.r(),
                pal.border.g(),
                pal.border.b(),
                64,
            ),
        },
        CardDecorStyle::LcarsBracket => Shadow {
            offset: [0, 0],
            blur: 12,
            spread: 1,
            color: Color32::from_rgba_unmultiplied(
                pal.accent.r(),
                pal.accent.g(),
                pal.accent.b(),
                72,
            ),
        },
    };
    egui::Frame::new()
        .fill(pal.card)
        .stroke(Stroke::new(bw, border_col))
        .shadow(shadow)
        .corner_radius(corner)
        .inner_margin(Margin::same(margin))
}

fn paint_card_decor(ui: &Ui, pal: &Palette, rect: egui::Rect) {
    let painter = ui.painter();
    match pal.decor {
        CardDecorStyle::OrnateDoubleBorder => {
            let inset = rect.shrink(4.0);
            let gold = Color32::from_rgba_unmultiplied(
                pal.border.r(),
                pal.border.g(),
                pal.border.b(),
                175,
            );
            painter.rect_stroke(
                inset,
                CornerRadius::same(2),
                Stroke::new(1.0, gold),
                StrokeKind::Inside,
            );
            for pt in [
                rect.left_top(),
                rect.right_top(),
                rect.left_bottom(),
                rect.right_bottom(),
            ] {
                painter.circle_filled(pt, 3.0, pal.accent);
            }
        }
        CardDecorStyle::LcarsBracket => {
            let left_bar = egui::Rect::from_min_max(
                egui::pos2(rect.left() + 1.5, rect.top() + 10.0),
                egui::pos2(rect.left() + 6.5, rect.bottom() - 10.0),
            );
            painter.rect_filled(left_bar, CornerRadius::same(3), pal.accent);
            let top_pill = egui::Rect::from_min_max(
                egui::pos2(rect.left() + 12.0, rect.top() + 1.5),
                egui::pos2(
                    (rect.left() + 74.0).min(rect.right() - 12.0),
                    rect.top() + 5.0,
                ),
            );
            painter.rect_filled(top_pill, CornerRadius::same(2), pal.accent_alt());
        }
        CardDecorStyle::NeonGlow => {
            let alt = pal.accent_alt();
            painter.rect_stroke(
                rect.shrink(2.0),
                CornerRadius::same(10),
                Stroke::new(
                    1.0,
                    Color32::from_rgba_unmultiplied(alt.r(), alt.g(), alt.b(), 110),
                ),
                StrokeKind::Inside,
            );
        }
        _ => {}
    }
}

/// A raised surface for grouping content, styled with the active DJCraft-inspired skin decor.
pub fn card<R>(ui: &mut Ui, pal: &Palette, add: impl FnOnce(&mut Ui) -> R) -> R {
    let inner = card_frame(pal, 16).show(ui, |ui| {
        ui.set_width(ui.available_width());
        add(ui)
    });
    paint_card_decor(ui, pal, inner.response.rect);
    inner.inner
}

/// Vector-painted 26x26 Sun / Crescent Moon toggle (switches between Daylight and dark skin).
pub fn theme_toggle_button(ui: &mut Ui, pal: &Palette) -> bool {
    let (rect, resp) = ui.allocate_exact_size(vec2(26.0, 26.0), Sense::click());
    if ui.is_rect_visible(rect) {
        let visuals = ui.style().interact(&resp);
        ui.painter().rect(
            rect,
            CornerRadius::same(6),
            visuals.bg_fill,
            visuals.bg_stroke,
            StrokeKind::Inside,
        );
        let center = rect.center();
        let painter = ui.painter();
        if pal.dark {
            let sun = Color32::from_rgb(251, 191, 36);
            painter.circle_filled(center, 4.2, sun);
            for i in 0..8 {
                let angle = (i as f32) * std::f32::consts::TAU / 8.0;
                let dir = vec2(angle.cos(), angle.sin());
                painter.line_segment(
                    [center + dir * 6.0, center + dir * 8.6],
                    Stroke::new(1.5, sun),
                );
            }
        } else {
            let moon = pal.accent;
            painter.circle_filled(center, 6.2, moon);
            painter.circle_filled(center + vec2(3.0, -2.0), 5.2, visuals.bg_fill);
        }
    }
    resp.widget_info(|| {
        egui::WidgetInfo::labeled(
            egui::Role::Button,
            true,
            if pal.dark {
                "Switch to Daylight"
            } else {
                "Switch to Dark Skin"
            },
        )
    });
    resp.on_hover_text(if pal.dark {
        "Switch to Daylight (Light)"
    } else {
        "Switch to Dark Skin"
    })
    .clicked()
}

/// A titled card.
pub fn panel<R>(
    ui: &mut Ui,
    pal: &Palette,
    title: &str,
    subtitle: Option<&str>,
    add: impl FnOnce(&mut Ui) -> R,
) -> R {
    card(ui, pal, |ui| {
        ui.label(RichText::new(title).size(15.5).strong().color(pal.text));
        if let Some(s) = subtitle {
            ui.label(RichText::new(s).size(12.0).color(pal.muted));
        }
        ui.add_space(6.0);
        add(ui)
    })
}

/// Two panes side by side when wide enough, otherwise stacked.
pub fn two_up(ui: &mut Ui, left: impl FnOnce(&mut Ui), right: impl FnOnce(&mut Ui)) {
    two_up_at(ui, 860.0, left, right);
}

/// [`two_up`] with a custom minimum width for the side-by-side form.
pub fn two_up_at(
    ui: &mut Ui,
    min_width: f32,
    left: impl FnOnce(&mut Ui),
    right: impl FnOnce(&mut Ui),
) {
    if ui.available_width() >= min_width {
        ui.columns(2, |cols| {
            left(&mut cols[0]);
            right(&mut cols[1]);
        });
    } else {
        left(ui);
        ui.add_space(10.0);
        right(ui);
    }
}

/// A KPI tile: caption, big value, optional sparkline. Clickable.
pub struct Kpi<'a> {
    pub title: &'a str,
    pub value: String,
    pub accent: Color32,
    pub trend: Option<&'a [f64]>,
    pub hint: Option<String>,
}

/// Lay out KPI tiles in rows that fill the width; returns the clicked index.
pub fn kpi_row(ui: &mut Ui, pal: &Palette, tiles: &[Kpi<'_>]) -> Option<usize> {
    let gap = 12.0;
    let min_w = 190.0;
    let avail = ui.available_width();
    let per_row = (((avail + gap) / (min_w + gap)).floor() as usize).clamp(1, tiles.len().max(1));
    let w = ((avail - gap * (per_row as f32 - 1.0)) / per_row as f32).floor();
    let mut clicked = None;
    for (row_idx, row) in tiles.chunks(per_row).enumerate() {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            for (i, t) in row.iter().enumerate() {
                if kpi_tile(ui, pal, t, w).clicked() {
                    clicked = Some(row_idx * per_row + i);
                }
            }
        });
        ui.add_space(gap - 8.0);
    }
    clicked
}

fn kpi_tile(ui: &mut Ui, pal: &Palette, t: &Kpi<'_>, width: f32) -> Response {
    let inner = card_frame(pal, 14).show(ui, |ui| {
        ui.set_width(width - 30.0);
        ui.vertical(|ui| {
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(vec2(4.0, 16.0), Sense::hover());
                ui.painter().rect_filled(r, CornerRadius::same(2), t.accent);
                ui.label(RichText::new(t.title).size(12.5).color(pal.muted));
            });
            ui.label(RichText::new(&t.value).size(23.0).strong().color(pal.text));
            match t.trend {
                Some(v) if v.len() > 1 => {
                    charts::sparkline(ui, v, t.accent, vec2(width - 30.0, 30.0));
                }
                _ => {
                    ui.add_space(30.0);
                }
            }
        });
    });
    paint_card_decor(ui, pal, inner.response.rect);
    let resp = inner.response.interact(Sense::click());
    if resp.hovered() {
        ui.painter().rect_stroke(
            resp.rect,
            CornerRadius::same(12),
            Stroke::new(1.5, t.accent),
            egui::StrokeKind::Inside,
        );
    }
    let label = format!("{}: {}", t.title, t.value);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label.clone()));
    match &t.hint {
        Some(h) => resp.on_hover_text(h),
        None => resp,
    }
}

/// A status pill: coloured dot plus text, so meaning never rests on colour.
pub fn badge(ui: &mut Ui, pal: &Palette, text: &str, color: Color32) -> Response {
    egui::Frame::new()
        .fill(pal.tint(color, 0.16))
        .stroke(Stroke::new(1.0, color))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::symmetric(8, 2))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 5.0;
                let (r, _) = ui.allocate_exact_size(vec2(7.0, 7.0), Sense::hover());
                ui.painter().circle_filled(r.center(), 3.5, color);
                ui.label(RichText::new(text).size(12.0).color(pal.text));
            });
        })
        .response
}

/// Primary call-to-action button in the accent colour.
pub fn primary(ui: &mut Ui, pal: &Palette, text: &str) -> Response {
    ui.add(
        egui::Button::new(RichText::new(text).color(pal.on_accent).strong())
            .fill(pal.accent)
            .stroke(Stroke::new(1.0, pal.accent))
            .corner_radius(CornerRadius::same(8)),
    )
}

/// Breadcrumb header drawn above every page.
pub fn page_header(ui: &mut Ui, pal: &Palette, craft: &str, page: &str, accent: Color32) {
    ui.horizontal(|ui| {
        let (r, _) = ui.allocate_exact_size(vec2(5.0, 34.0), Sense::hover());
        ui.painter().rect_filled(r, CornerRadius::same(3), accent);
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            ui.label(RichText::new(craft).size(12.0).color(pal.muted));
            ui.label(RichText::new(page).size(22.0).strong().color(pal.text));
        });
    });
    ui.add_space(10.0);
}

/// Muted placeholder line.
pub fn empty_state(ui: &mut Ui, pal: &Palette, msg: &str) {
    ui.add_space(6.0);
    ui.label(RichText::new(msg).italics().color(pal.muted));
    ui.add_space(6.0);
}

/// Column header text for grids.
pub fn th(ui: &mut Ui, pal: &Palette, text: &str) {
    ui.label(RichText::new(text).size(12.0).strong().color(pal.muted));
}

/// Case-insensitive match of a filter against any of the given fields.
pub fn matches(filter: &str, fields: &[&str]) -> bool {
    let f = filter.trim().to_lowercase();
    f.is_empty() || fields.iter().any(|s| s.to_lowercase().contains(&f))
}
