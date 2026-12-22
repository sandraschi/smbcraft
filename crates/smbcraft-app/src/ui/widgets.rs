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

/// [`panel`] with buttons at the right end of the title row, laid out from
/// the right.
pub fn panel_with(
    ui: &mut Ui,
    pal: &Palette,
    title: &str,
    subtitle: Option<&str>,
    actions: impl FnOnce(&mut Ui),
    add: impl FnOnce(&mut Ui),
) {
    card(ui, pal, |ui| {
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(RichText::new(title).size(15.5).strong().color(pal.text));
                if let Some(s) = subtitle {
                    ui.label(RichText::new(s).size(12.0).color(pal.muted));
                }
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), actions);
        });
        ui.add_space(6.0);
        add(ui);
    });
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

/// One line of `text`, cut with an ellipsis at `width`.
fn line_galley(ui: &Ui, text: RichText, width: f32) -> std::sync::Arc<egui::Galley> {
    egui::WidgetText::from(text).into_galley(
        ui,
        Some(egui::TextWrapMode::Truncate),
        width.max(0.0),
        egui::TextStyle::Body,
    )
}

/// Paint `galley` vertically centred on `y`, starting at `x`.
fn paint_line(ui: &Ui, galley: std::sync::Arc<egui::Galley>, x: f32, y: f32, color: Color32) {
    let top = y - galley.size().y / 2.0;
    ui.painter().galley(egui::pos2(x, top), galley, color);
}

/// Hover fill and focus ring of a row or tile that is drawn by hand.
fn paint_row_state(ui: &Ui, pal: &Palette, resp: &Response, rest: Option<Color32>) {
    let corner = CornerRadius::same(8);
    let fill = if resp.hovered() || resp.has_focus() {
        Some(pal.tint(pal.accent, 0.14))
    } else {
        rest
    };
    if let Some(fill) = fill {
        ui.painter().rect_filled(resp.rect, corner, fill);
    }
    if resp.has_focus() {
        ui.painter().rect_stroke(
            resp.rect,
            corner,
            Stroke::new(2.0, pal.accent),
            StrokeKind::Inside,
        );
    }
}

fn name_button(ui: &Ui, resp: &Response, name: String) {
    let enabled = ui.is_enabled();
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, &name));
}

/// A clickable row across the full width: a coloured tag (always with its
/// word), the text, and a value at the right end.
pub fn list_row(
    ui: &mut Ui,
    pal: &Palette,
    (tag, color): (&str, Color32),
    text: &str,
    value: &str,
) -> Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 32.0), Sense::click());
    name_button(
        ui,
        &resp,
        format!("{tag}: {text} {value}").trim().to_string(),
    );
    if !ui.is_rect_visible(rect) {
        return resp;
    }
    paint_row_state(ui, pal, &resp, Some(pal.tint(color, 0.07)));
    let y = rect.center().y;
    let bar = egui::Rect::from_min_size(rect.min, vec2(4.0, rect.height()));
    ui.painter().rect_filled(bar, CornerRadius::same(2), color);
    let tag = line_galley(
        ui,
        RichText::new(tag).size(12.0).strong().color(pal.muted),
        80.0,
    );
    paint_line(ui, tag, rect.left() + 14.0, y, pal.muted);
    let value = line_galley(ui, RichText::new(value).size(13.5).color(pal.text), 160.0);
    let value_x = rect.right() - 10.0 - value.size().x;
    let text_x = rect.left() + 78.0;
    let text = line_galley(
        ui,
        RichText::new(text).size(13.5).color(pal.text),
        value_x - 10.0 - text_x,
    );
    paint_line(ui, text, text_x, y, pal.text);
    paint_line(ui, value, value_x, y, pal.text);
    resp
}

/// A palette entry: label at the left, what it is at the right.
pub fn choice_row(ui: &mut Ui, pal: &Palette, label: &str, tag: &str) -> Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 30.0), Sense::click());
    name_button(ui, &resp, format!("{label}, {tag}"));
    if !ui.is_rect_visible(rect) {
        return resp;
    }
    paint_row_state(ui, pal, &resp, None);
    let y = rect.center().y;
    let tag = line_galley(ui, RichText::new(tag).size(12.0).color(pal.muted), 120.0);
    let tag_x = rect.right() - 10.0 - tag.size().x;
    let text_x = rect.left() + 10.0;
    let text = line_galley(
        ui,
        RichText::new(label).size(14.5).color(pal.text),
        tag_x - 10.0 - text_x,
    );
    paint_line(ui, text, text_x, y, pal.text);
    paint_line(ui, tag, tag_x, y, pal.muted);
    resp
}

/// A page entry in the sidebar, across its full width.
pub fn nav_row(ui: &mut Ui, pal: &Palette, label: &str, active: bool, accent: Color32) -> Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 27.0), Sense::click());
    resp.widget_info(|| {
        egui::WidgetInfo::selected(egui::Role::Button, ui.is_enabled(), active, label)
    });
    if !ui.is_rect_visible(rect) {
        return resp;
    }
    paint_row_state(ui, pal, &resp, active.then(|| pal.selection()));
    if active {
        let bar =
            egui::Rect::from_min_size(rect.min + vec2(0.0, 5.0), vec2(3.0, rect.height() - 10.0));
        ui.painter().rect_filled(bar, CornerRadius::same(2), accent);
    }
    let mut text = RichText::new(label).size(13.5).color(pal.text);
    if active {
        text = text.strong();
    }
    let text = line_galley(ui, text, rect.width() - 16.0);
    paint_line(ui, text, rect.left() + 10.0, rect.center().y, pal.text);
    resp
}

/// A count in a rounded pill, right-aligned at `right`.
pub fn paint_count(ui: &Ui, pal: &Palette, right: egui::Pos2, count: usize, color: Color32) {
    let text = line_galley(
        ui,
        RichText::new(count.to_string())
            .size(11.5)
            .strong()
            .color(pal.text),
        60.0,
    );
    let size = vec2((text.size().x + 12.0).max(20.0), 18.0);
    let rect =
        egui::Rect::from_min_size(egui::pos2(right.x - size.x, right.y - size.y / 2.0), size);
    ui.painter().rect(
        rect,
        CornerRadius::same(9),
        pal.tint(color, 0.20),
        Stroke::new(1.0, color),
        StrokeKind::Inside,
    );
    let x = rect.center().x - text.size().x / 2.0;
    paint_line(ui, text, x, rect.center().y, pal.text);
}

/// A small figure with its source, for [`stat_grid`].
pub struct Stat {
    pub title: &'static str,
    pub value: String,
    pub detail: String,
    /// State of the figure; `detail` says the same in words.
    pub color: Color32,
}

/// Small tiles in rows of equal width; returns the clicked index.
pub fn stat_grid(ui: &mut Ui, pal: &Palette, stats: &[Stat]) -> Option<usize> {
    let gap = 10.0;
    let avail = ui.available_width();
    let per_row = tiles_per_row(stats.len(), avail, 200.0, gap);
    let w = (avail - gap * (per_row as f32 - 1.0)) / per_row as f32;
    let mut clicked = None;
    ui.spacing_mut().item_spacing = vec2(gap, gap);
    for (r, row) in stats.chunks(per_row).enumerate() {
        ui.horizontal(|ui| {
            for (i, s) in row.iter().enumerate() {
                let (rect, resp) = ui.allocate_exact_size(vec2(w, 74.0), Sense::click());
                name_button(ui, &resp, format!("{}: {}, {}", s.title, s.value, s.detail));
                if resp.clicked() {
                    clicked = Some(r * per_row + i);
                }
                if !ui.is_rect_visible(rect) {
                    continue;
                }
                paint_row_state(ui, pal, &resp, Some(pal.tint(pal.outline, 0.10)));
                let x = rect.left() + 12.0;
                let inner = rect.width() - 24.0;
                ui.painter().circle_filled(
                    egui::pos2(rect.right() - 14.0, rect.top() + 16.0),
                    4.0,
                    s.color,
                );
                for (text, y, color) in [
                    (RichText::new(s.title).size(12.0), 16.0, pal.muted),
                    (RichText::new(&s.value).size(16.5).strong(), 37.0, pal.text),
                    (RichText::new(&s.detail).size(12.0), 58.0, pal.muted),
                ] {
                    let galley = line_galley(ui, text.color(color), inner);
                    paint_line(ui, galley, x, rect.top() + y, color);
                }
            }
        });
    }
    clicked
}

/// A KPI tile: caption, big value, and a sparkline or a note. Clickable.
pub struct Kpi<'a> {
    pub title: &'a str,
    pub value: String,
    pub accent: Color32,
    pub trend: Option<&'a [f64]>,
    /// One line below the value when there is no trend.
    pub note: Option<String>,
    pub hint: Option<String>,
}

/// Tiles per row: as many as fit, but evenly spread, so that 8 tiles where 5
/// fit become 4 + 4 and not 5 + 3.
fn tiles_per_row(count: usize, avail: f32, min_width: f32, gap: f32) -> usize {
    let fits = (((avail + gap) / (min_width + gap)) as usize).max(1);
    let rows = count.div_ceil(fits).max(1);
    count.div_ceil(rows).max(1)
}

/// Lay out KPI tiles in rows that fill the width; returns the clicked index.
pub fn kpi_row(ui: &mut Ui, pal: &Palette, tiles: &[Kpi<'_>]) -> Option<usize> {
    let gap = 12.0;
    let avail = ui.available_width();
    let per_row = tiles_per_row(tiles.len(), avail, 180.0, gap);
    let w = ((avail - gap * (per_row as f32 - 1.0)) / per_row as f32).floor();
    let mut clicked = None;
    for (row_idx, row) in tiles.chunks(per_row).enumerate() {
        // Tiles in a row share one height; a row without trends is lower.
        let foot = if row.iter().any(|t| t.trend.is_some_and(|v| v.len() > 1)) {
            30.0
        } else {
            16.0
        };
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            for (i, t) in row.iter().enumerate() {
                if kpi_tile(ui, pal, t, w, foot).clicked() {
                    clicked = Some(row_idx * per_row + i);
                }
            }
        });
        ui.add_space(gap - 8.0);
    }
    clicked
}

fn kpi_tile(ui: &mut Ui, pal: &Palette, t: &Kpi<'_>, width: f32, foot: f32) -> Response {
    let inner = card_frame(pal, 14).show(ui, |ui| {
        ui.set_width(width - 30.0);
        ui.vertical(|ui| {
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(vec2(4.0, 16.0), Sense::hover());
                ui.painter().rect_filled(r, CornerRadius::same(2), t.accent);
                ui.label(RichText::new(t.title).size(12.5).color(pal.muted));
            });
            // A long amount is drawn smaller rather than cut.
            let value = |size: f32| RichText::new(&t.value).size(size).strong().color(pal.text);
            let full = line_galley(ui, value(23.0), f32::INFINITY).size().x;
            let size = 23.0 * ((width - 30.0) / full.max(1.0)).clamp(0.55, 1.0);
            // A smaller value keeps the height of its neighbours.
            let (rect, _) = ui.allocate_exact_size(vec2(width - 30.0, 30.0), Sense::hover());
            let value = line_galley(ui, value(size), rect.width());
            paint_line(ui, value, rect.left(), rect.center().y, pal.text);
            match t.trend {
                Some(v) if v.len() > 1 => {
                    charts::sparkline(ui, v, t.accent, vec2(width - 30.0, foot));
                }
                _ => {
                    let (rect, _) =
                        ui.allocate_exact_size(vec2(width - 30.0, foot), Sense::hover());
                    let note = RichText::new(t.note.as_deref().unwrap_or_default());
                    let note = line_galley(ui, note.size(12.0).color(pal.muted), rect.width());
                    paint_line(ui, note, rect.left(), rect.top() + 8.0, pal.muted);
                }
            }
        });
    });
    paint_card_decor(ui, pal, inner.response.rect);
    let resp = inner.response.interact(Sense::click());
    if resp.hovered() || resp.has_focus() {
        ui.painter().rect_stroke(
            resp.rect,
            CornerRadius::same(12),
            Stroke::new(if resp.has_focus() { 2.5 } else { 1.5 }, t.accent),
            egui::StrokeKind::Inside,
        );
    }
    let label = match &t.note {
        Some(note) => format!("{}: {}, {note}", t.title, t.value),
        None => format!("{}: {}", t.title, t.value),
    };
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

/// Breadcrumb header drawn above every page, with the page's own buttons at
/// the right end (laid out from the right).
pub fn page_header(
    ui: &mut Ui,
    pal: &Palette,
    craft: &str,
    page: &str,
    accent: Color32,
    actions: impl FnOnce(&mut Ui),
) {
    ui.horizontal(|ui| {
        let (r, _) = ui.allocate_exact_size(vec2(5.0, 34.0), Sense::hover());
        ui.painter().rect_filled(r, CornerRadius::same(3), accent);
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            ui.label(RichText::new(craft).size(12.0).color(pal.muted));
            ui.label(RichText::new(page).size(22.0).strong().color(pal.text));
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), actions);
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
