//! Charts drawn with the egui painter: column, line/area, horizontal bar,
//! donut, sparkline and progress ring. All colours come from the [`Palette`];
//! every chart exposes a text summary to the accessibility tree and shows
//! exact values on hover, so colour is never the only signal.

use super::theme::Palette;
use eframe::egui::{
    self, pos2, vec2, Align2, Color32, CornerRadius, FontId, Pos2, Rect, Response, Sense, Shape,
    Stroke, StrokeKind, Ui,
};
use smbcraft_core::model::CurrencyCode;
use std::f32::consts::{PI, TAU};

/// One named data series.
pub struct Series<'a> {
    pub name: &'a str,
    pub color: Color32,
    pub values: &'a [f64],
}

/// Compact euro label for axes and chart annotations.
pub fn eur_short(v: f64) -> String {
    money_short(v, CurrencyCode::Eur)
}

/// A short amount for axes and chart labels, in the given currency.
pub fn money_short(v: f64, currency: CurrencyCode) -> String {
    let symbol = match currency {
        CurrencyCode::Eur => "€",
        CurrencyCode::Gbp => "£",
        CurrencyCode::Usd => "$",
    };
    let a = v.abs();
    let sign = if v < 0.0 { "-" } else { "" };
    if a >= 1_000_000.0 {
        format!("{sign}{symbol}{:.1}M", a / 1_000_000.0)
    } else if a >= 10_000.0 {
        format!("{sign}{symbol}{:.0}k", a / 1_000.0)
    } else if a >= 1_000.0 {
        format!("{sign}{symbol}{:.1}k", a / 1_000.0)
    } else {
        format!("{sign}{symbol}{a:.0}")
    }
}

/// Round up to 1, 2, 2.5 or 5 times a power of ten.
pub fn nice_ceiling(v: f64) -> f64 {
    if !v.is_finite() || v <= 0.0 {
        return 1.0;
    }
    let mag = 10f64.powf(v.log10().floor());
    for step in [1.0, 2.0, 2.5, 5.0, 10.0] {
        if v <= step * mag {
            return step * mag;
        }
    }
    10.0 * mag
}

fn small_font() -> FontId {
    FontId::proportional(11.5)
}

fn label_a11y(resp: &Response, text: String) {
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Image, true, text.clone()));
}

fn empty(ui: &Ui, pal: &Palette, rect: Rect, msg: &str) {
    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        msg,
        FontId::proportional(13.0),
        pal.muted,
    );
}

struct Axes {
    plot: Rect,
    max: f64,
}

/// Y grid with value labels and X category labels; returns the plot rect.
fn draw_axes(
    ui: &Ui,
    pal: &Palette,
    rect: Rect,
    labels: &[String],
    max: f64,
    fmt: &dyn Fn(f64) -> String,
) -> Axes {
    let max = nice_ceiling(max);
    let painter = ui.painter();
    let plot = Rect::from_min_max(
        pos2(rect.left() + 58.0, rect.top() + 8.0),
        pos2(rect.right() - 6.0, rect.bottom() - 22.0),
    );
    let steps = 4;
    for i in 0..=steps {
        let frac = i as f32 / steps as f32;
        let y = plot.bottom() - frac * plot.height();
        let stroke = if i == 0 {
            Stroke::new(1.0, pal.outline)
        } else {
            Stroke::new(1.0, pal.border)
        };
        painter.hline(plot.x_range(), y, stroke);
        painter.text(
            pos2(plot.left() - 8.0, y),
            Align2::RIGHT_CENTER,
            fmt(max * frac as f64),
            small_font(),
            pal.muted,
        );
    }
    if !labels.is_empty() {
        let slot = plot.width() / labels.len() as f32;
        let every = ((52.0 / slot).ceil() as usize).max(1);
        for (i, l) in labels.iter().enumerate() {
            if i % every != 0 {
                continue;
            }
            painter.text(
                pos2(plot.left() + slot * (i as f32 + 0.5), plot.bottom() + 5.0),
                Align2::CENTER_TOP,
                l,
                small_font(),
                pal.muted,
            );
        }
    }
    Axes { plot, max }
}

fn legend(ui: &mut Ui, pal: &Palette, series: &[Series<'_>]) {
    ui.horizontal_wrapped(|ui| {
        for s in series {
            swatch(ui, s.color);
            ui.label(egui::RichText::new(s.name).size(12.5).color(pal.text));
            ui.add_space(8.0);
        }
    });
}

/// A small filled square used in legends and badges.
pub fn swatch(ui: &mut Ui, color: Color32) {
    let (r, _) = ui.allocate_exact_size(vec2(11.0, 11.0), Sense::hover());
    ui.painter().rect_filled(r, CornerRadius::same(3), color);
}

fn series_max(series: &[Series<'_>]) -> f64 {
    series
        .iter()
        .flat_map(|s| s.values.iter().copied())
        .fold(0.0, f64::max)
}

/// Grouped vertical columns, one group per label.
pub fn columns(
    ui: &mut Ui,
    pal: &Palette,
    labels: &[String],
    series: &[Series<'_>],
    height: f32,
    fmt: &dyn Fn(f64) -> String,
) -> Response {
    legend(ui, pal, series);
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
    let max = series_max(series);
    label_a11y(
        &resp,
        format!(
            "Column chart of {} over {} periods",
            series.iter().map(|s| s.name).collect::<Vec<_>>().join(", "),
            labels.len()
        ),
    );
    if labels.is_empty() || max <= 0.0 {
        empty(ui, pal, rect, "No data in this period yet");
        return resp;
    }
    let axes = draw_axes(ui, pal, rect, labels, max, fmt);
    let painter = ui.painter();
    let slot = axes.plot.width() / labels.len() as f32;
    let group_w = slot * 0.72;
    let bar_w = (group_w / series.len().max(1) as f32 - 3.0).max(3.0);
    let hovered = resp
        .hover_pos()
        .filter(|p| axes.plot.contains(*p))
        .map(|p| (((p.x - axes.plot.left()) / slot) as usize).min(labels.len() - 1));

    if let Some(h) = hovered {
        let x0 = axes.plot.left() + slot * h as f32;
        painter.rect_filled(
            Rect::from_x_y_ranges(x0..=x0 + slot, axes.plot.y_range()),
            CornerRadius::same(4),
            pal.tint(pal.accent, 0.10),
        );
    }
    for (i, _) in labels.iter().enumerate() {
        let gx = axes.plot.left() + slot * i as f32 + (slot - group_w) / 2.0;
        for (si, s) in series.iter().enumerate() {
            let v = s.values.get(i).copied().unwrap_or(0.0).max(0.0);
            let h = (v / axes.max) as f32 * axes.plot.height();
            if h <= 0.0 {
                continue;
            }
            let x = gx + si as f32 * (bar_w + 3.0);
            let r = Rect::from_min_max(
                pos2(x, axes.plot.bottom() - h),
                pos2(x + bar_w, axes.plot.bottom()),
            );
            painter.rect_filled(
                r,
                CornerRadius {
                    nw: 4,
                    ne: 4,
                    sw: 0,
                    se: 0,
                },
                s.color,
            );
        }
    }
    match hovered {
        Some(h) => {
            let mut tip = labels[h].clone();
            for s in series {
                tip.push_str(&format!(
                    "\n{}: {}",
                    s.name,
                    fmt(s.values.get(h).copied().unwrap_or(0.0))
                ));
            }
            resp.on_hover_text_at_pointer(tip)
        }
        None => resp,
    }
}

/// Line chart with a soft area under the first series and a hover crosshair.
pub fn line(
    ui: &mut Ui,
    pal: &Palette,
    labels: &[String],
    series: &[Series<'_>],
    height: f32,
    fmt: &dyn Fn(f64) -> String,
) -> Response {
    legend(ui, pal, series);
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
    let max = series_max(series);
    label_a11y(
        &resp,
        format!(
            "Line chart of {} over {} points",
            series.iter().map(|s| s.name).collect::<Vec<_>>().join(", "),
            labels.len()
        ),
    );
    if labels.is_empty() || max <= 0.0 {
        empty(ui, pal, rect, "No data yet");
        return resp;
    }
    let axes = draw_axes(ui, pal, rect, labels, max, fmt);
    let painter = ui.painter();
    let slot = axes.plot.width() / labels.len() as f32;
    let pt = |i: usize, v: f64| -> Pos2 {
        pos2(
            axes.plot.left() + slot * (i as f32 + 0.5),
            axes.plot.bottom() - (v.max(0.0) / axes.max) as f32 * axes.plot.height(),
        )
    };
    for (si, s) in series.iter().enumerate() {
        let pts: Vec<Pos2> = s
            .values
            .iter()
            .enumerate()
            .map(|(i, v)| pt(i, *v))
            .collect();
        if si == 0 && pts.len() > 1 {
            let fill = Color32::from_rgba_unmultiplied(s.color.r(), s.color.g(), s.color.b(), 46);
            for w in pts.windows(2) {
                painter.add(Shape::convex_polygon(
                    vec![
                        w[0],
                        w[1],
                        pos2(w[1].x, axes.plot.bottom()),
                        pos2(w[0].x, axes.plot.bottom()),
                    ],
                    fill,
                    Stroke::NONE,
                ));
            }
        }
        if pts.len() > 1 {
            painter.line(pts.clone(), Stroke::new(2.5, s.color));
        }
        for p in &pts {
            painter.circle_filled(*p, 3.5, s.color);
            painter.circle_stroke(*p, 3.5, Stroke::new(1.5, pal.card));
        }
    }
    let hovered = resp
        .hover_pos()
        .filter(|p| axes.plot.contains(*p))
        .map(|p| (((p.x - axes.plot.left()) / slot) as usize).min(labels.len() - 1));
    match hovered {
        Some(h) => {
            let x = axes.plot.left() + slot * (h as f32 + 0.5);
            painter.vline(x, axes.plot.y_range(), Stroke::new(1.0, pal.outline));
            let mut tip = labels[h].clone();
            for s in series {
                let v = s.values.get(h).copied().unwrap_or(0.0);
                painter.circle_filled(pt(h, v), 5.5, s.color);
                tip.push_str(&format!("\n{}: {}", s.name, fmt(v)));
            }
            resp.on_hover_text_at_pointer(tip)
        }
        None => resp,
    }
}

/// Horizontal bars: label, bar and value on one row each.
pub fn hbars(
    ui: &mut Ui,
    pal: &Palette,
    items: &[(String, f64, Color32)],
    fmt: &dyn Fn(f64) -> String,
) -> Response {
    let row_h = 26.0;
    let height = (items.len().max(1) as f32) * row_h;
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
    label_a11y(
        &resp,
        format!(
            "Bar chart: {}",
            items
                .iter()
                .map(|(l, v, _)| format!("{l} {}", fmt(*v)))
                .collect::<Vec<_>>()
                .join("; ")
        ),
    );
    let max = items.iter().map(|i| i.1).fold(0.0, f64::max);
    if items.is_empty() || max <= 0.0 {
        empty(ui, pal, rect, "Nothing to chart yet");
        return resp;
    }
    let painter = ui.painter();
    let label_w = (rect.width() * 0.32).clamp(90.0, 220.0);
    let value_w = 84.0;
    let track = Rect::from_min_max(
        pos2(rect.left() + label_w, rect.top()),
        pos2(rect.right() - value_w, rect.bottom()),
    );
    let hovered_row = resp
        .hover_pos()
        .map(|p| ((p.y - rect.top()) / row_h) as usize)
        .filter(|r| *r < items.len());
    for (i, (label, v, color)) in items.iter().enumerate() {
        let y = rect.top() + row_h * i as f32;
        let mid = y + row_h / 2.0;
        if hovered_row == Some(i) {
            painter.rect_filled(
                Rect::from_x_y_ranges(rect.x_range(), y..=y + row_h),
                CornerRadius::same(4),
                pal.tint(pal.accent, 0.08),
            );
        }
        painter.text(
            pos2(rect.left() + 2.0, mid),
            Align2::LEFT_CENTER,
            truncate(label, 28),
            FontId::proportional(12.5),
            pal.text,
        );
        let bg = Rect::from_x_y_ranges(track.x_range(), mid - 6.0..=mid + 6.0);
        painter.rect_filled(bg, CornerRadius::same(6), pal.tint(pal.outline, 0.18));
        let w = (v.max(0.0) / max) as f32 * track.width();
        if w > 0.0 {
            painter.rect_filled(
                Rect::from_min_size(bg.min, vec2(w.max(6.0), bg.height())),
                CornerRadius::same(6),
                *color,
            );
        }
        painter.text(
            pos2(rect.right() - 2.0, mid),
            Align2::RIGHT_CENTER,
            fmt(*v),
            FontId::proportional(12.5),
            pal.text,
        );
    }
    match hovered_row {
        Some(r) => {
            let (l, v, _) = &items[r];
            resp.on_hover_text_at_pointer(format!("{l}: {}", fmt(*v)))
        }
        None => resp,
    }
}

fn truncate(s: &str, n: usize) -> String {
    if s.chars().count() <= n {
        s.to_string()
    } else {
        let mut out: String = s.chars().take(n.saturating_sub(1)).collect();
        out.push_str("...");
        out
    }
}

fn arc_points(center: Pos2, radius: f32, a0: f32, a1: f32) -> Vec<Pos2> {
    let n = (((a1 - a0).abs() / TAU) * 96.0).ceil().max(2.0) as usize;
    (0..=n)
        .map(|i| {
            let a = a0 + (a1 - a0) * i as f32 / n as f32;
            pos2(center.x + radius * a.cos(), center.y + radius * a.sin())
        })
        .collect()
}

/// Donut chart with a centre caption and a legend with values and shares.
pub fn donut(
    ui: &mut Ui,
    pal: &Palette,
    items: &[(String, f64, Color32)],
    size: f32,
    center: &str,
    fmt: &dyn Fn(f64) -> String,
) {
    let total: f64 = items.iter().map(|i| i.1.max(0.0)).sum();
    ui.horizontal(|ui| {
        let (rect, resp) = ui.allocate_exact_size(vec2(size, size), Sense::hover());
        label_a11y(
            &resp,
            format!(
                "Donut chart, total {}: {}",
                fmt(total),
                items
                    .iter()
                    .map(|(l, v, _)| format!("{l} {}", fmt(*v)))
                    .collect::<Vec<_>>()
                    .join("; ")
            ),
        );
        let painter = ui.painter();
        let c = rect.center();
        let thickness = size * 0.16;
        let radius = size / 2.0 - thickness / 2.0 - 4.0;
        track(painter, c, radius, thickness, pal.tint(pal.outline, 0.15));
        let mut hovered: Option<usize> = None;
        if let Some(p) = resp.hover_pos() {
            let d = p - c;
            let dist = d.length();
            if dist > radius - thickness && dist < radius + thickness {
                let mut ang = d.y.atan2(d.x) + PI / 2.0;
                if ang < 0.0 {
                    ang += TAU;
                }
                let mut acc = 0.0;
                for (i, it) in items.iter().enumerate() {
                    acc += (it.1.max(0.0) / total.max(f64::MIN_POSITIVE)) as f32 * TAU;
                    if ang <= acc {
                        hovered = Some(i);
                        break;
                    }
                }
            }
        }
        if total > 0.0 {
            let mut a = -PI / 2.0;
            let gap = if items.len() > 1 { 0.025 } else { 0.0 };
            for (i, (_, v, color)) in items.iter().enumerate() {
                let sweep = (v.max(0.0) / total) as f32 * TAU;
                if sweep <= 0.0 {
                    continue;
                }
                let w = if hovered == Some(i) {
                    thickness * 1.25
                } else {
                    thickness
                };
                let pts = arc_points(c, radius, a + gap, a + sweep - gap);
                painter.add(Shape::line(pts, Stroke::new(w, *color)));
                a += sweep;
            }
        }
        painter.text(
            c + vec2(0.0, -8.0),
            Align2::CENTER_CENTER,
            fmt(total),
            FontId::proportional((size * 0.12).clamp(13.0, 22.0)),
            pal.text,
        );
        painter.text(
            c + vec2(0.0, 12.0),
            Align2::CENTER_CENTER,
            center,
            small_font(),
            pal.muted,
        );
        if let Some(h) = hovered {
            let (l, v, _) = &items[h];
            let share = if total > 0.0 { v / total * 100.0 } else { 0.0 };
            resp.on_hover_text_at_pointer(format!("{l}: {} ({share:.0}%)", fmt(*v)));
        }

        ui.add_space(8.0);
        ui.vertical(|ui| {
            for (l, v, color) in items {
                ui.horizontal(|ui| {
                    swatch(ui, *color);
                    let share = if total > 0.0 { v / total * 100.0 } else { 0.0 };
                    ui.label(egui::RichText::new(truncate(l, 26)).color(pal.text));
                    ui.label(
                        egui::RichText::new(format!("{}  {share:.0}%", fmt(*v)))
                            .size(12.0)
                            .color(pal.muted),
                    );
                });
            }
        });
    });
}

/// A tiny trend line for KPI cards.
pub fn sparkline(ui: &mut Ui, values: &[f64], color: Color32, size: egui::Vec2) -> Response {
    let (rect, resp) = ui.allocate_exact_size(size, Sense::hover());
    label_a11y(&resp, format!("Trend over {} points", values.len()));
    if values.len() < 2 {
        return resp;
    }
    let (lo, hi) = values
        .iter()
        .fold((f64::MAX, f64::MIN), |(lo, hi), v| (lo.min(*v), hi.max(*v)));
    let span = if (hi - lo).abs() < f64::EPSILON {
        1.0
    } else {
        hi - lo
    };
    let pts: Vec<Pos2> = values
        .iter()
        .enumerate()
        .map(|(i, v)| {
            pos2(
                rect.left() + rect.width() * i as f32 / (values.len() - 1) as f32,
                rect.bottom() - 2.0 - ((v - lo) / span) as f32 * (rect.height() - 4.0),
            )
        })
        .collect();
    let painter = ui.painter();
    let fill = Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 40);
    for w in pts.windows(2) {
        painter.add(Shape::convex_polygon(
            vec![
                w[0],
                w[1],
                pos2(w[1].x, rect.bottom()),
                pos2(w[0].x, rect.bottom()),
            ],
            fill,
            Stroke::NONE,
        ));
    }
    if let Some(last) = pts.last().copied() {
        painter.line(pts, Stroke::new(2.0, color));
        painter.circle_filled(last, 3.0, color);
    }
    resp
}

/// The full circle behind an arc of the same radius and thickness.
fn track(painter: &egui::Painter, c: Pos2, radius: f32, thickness: f32, color: Color32) {
    let pts = arc_points(c, radius, 0.0, TAU);
    painter.add(Shape::closed_line(pts, Stroke::new(thickness, color)));
}

/// Circular progress indicator with a percentage and caption.
pub fn ring(ui: &mut Ui, pal: &Palette, fraction: f32, color: Color32, size: f32, caption: &str) {
    let (rect, resp) = ui.allocate_exact_size(vec2(size, size), Sense::hover());
    let f = fraction.clamp(0.0, 1.0);
    resp.widget_info(|| {
        egui::WidgetInfo::labeled(
            egui::Role::ProgressIndicator,
            true,
            format!("{caption}: {:.0}%", f * 100.0),
        )
    });
    let painter = ui.painter();
    let c = rect.center();
    let thickness = size * 0.11;
    let radius = size / 2.0 - thickness;
    track(painter, c, radius, thickness, pal.tint(pal.outline, 0.2));
    if f > 0.0 {
        let pts = arc_points(c, radius, -PI / 2.0, -PI / 2.0 + f * TAU);
        painter.add(Shape::line(pts, Stroke::new(thickness, color)));
    }
    painter.text(
        c + vec2(0.0, -6.0),
        Align2::CENTER_CENTER,
        format!("{:.0}%", f * 100.0),
        FontId::proportional((size * 0.2).clamp(13.0, 24.0)),
        pal.text,
    );
    painter.text(
        c + vec2(0.0, size * 0.16),
        Align2::CENTER_CENTER,
        caption,
        small_font(),
        pal.muted,
    );
}

/// Thin horizontal progress bar.
pub fn meter(ui: &mut Ui, pal: &Palette, fraction: f32, color: Color32, width: f32) {
    let (rect, resp) = ui.allocate_exact_size(vec2(width, 8.0), Sense::hover());
    let f = fraction.clamp(0.0, 1.0);
    resp.widget_info(|| {
        egui::WidgetInfo::labeled(
            egui::Role::ProgressIndicator,
            true,
            format!("{:.0}%", f * 100.0),
        )
    });
    let painter = ui.painter();
    painter.rect_filled(rect, CornerRadius::same(4), pal.tint(pal.outline, 0.22));
    if f > 0.0 {
        painter.rect_filled(
            Rect::from_min_size(rect.min, vec2((rect.width() * f).max(4.0), rect.height())),
            CornerRadius::same(4),
            color,
        );
    }
    painter.rect_stroke(
        rect,
        CornerRadius::same(4),
        Stroke::new(1.0, pal.outline),
        StrokeKind::Inside,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nice_ceiling_is_never_below_input() {
        for v in [0.3, 1.0, 7.0, 13.0, 260.0, 999.0, 4_200.0, 55_555.0, 1.2e6] {
            let n = nice_ceiling(v);
            assert!(n >= v, "{v} -> {n}");
            assert!(n <= v * 2.6, "{v} -> {n} too loose");
        }
        assert!(nice_ceiling(0.0) > 0.0);
        assert!(nice_ceiling(f64::NAN) > 0.0);
    }

    #[test]
    fn eur_short_keeps_sign_and_shrinks_large_values() {
        assert!(eur_short(-1500.0).starts_with('-'));
        assert!(eur_short(2_500_000.0).len() < "2500000".len() + 2);
    }
}
