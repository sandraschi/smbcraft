//! Shared building blocks: cards, KPI tiles, status badges, page header.

use super::charts;
use super::theme::Palette;
use eframe::egui::{
    self, vec2, Color32, CornerRadius, Margin, Response, RichText, Sense, Stroke, Ui,
};

/// A raised surface for grouping content.
pub fn card<R>(ui: &mut Ui, pal: &Palette, add: impl FnOnce(&mut Ui) -> R) -> R {
    egui::Frame::new()
        .fill(pal.card)
        .stroke(Stroke::new(1.0, pal.border))
        .corner_radius(CornerRadius::same(12))
        .inner_margin(Margin::same(16))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui)
        })
        .inner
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
    let inner = egui::Frame::new()
        .fill(pal.card)
        .stroke(Stroke::new(1.0, pal.border))
        .corner_radius(CornerRadius::same(12))
        .inner_margin(Margin::same(14))
        .show(ui, |ui| {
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
