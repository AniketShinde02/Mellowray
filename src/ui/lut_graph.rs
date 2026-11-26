use egui::{
    epaint::PathShape, pos2, vec2, Color32, CornerRadius, Pos2, Rect, Sense, Stroke, StrokeKind, Ui,
};
use elegance::{Segment, SegmentedControl, SegmentedSize, Theme};

use crate::color::GammaRamp;
use crate::model::MonitorFilterConfig;

use super::theme::channel_colors;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum LutPlotMode {
    #[default]
    RgbCurves,
    DeltaFromBaseline,
    ValuesTable,
}

/// Interactive 256-point hardware gamma LUT plot with baseline reference, target curves,
/// hover coordinate readout, and mode switcher.
pub fn render_lut_graph(
    ui: &mut Ui,
    config: &MonitorFilterConfig,
    baseline: &GammaRamp,
    mode: &mut LutPlotMode,
    height: f32,
) {
    let theme = Theme::current(ui.ctx());
    let p = &theme.palette;
    let (c_r, c_g, c_b) = channel_colors(p.is_dark);

    let target = GammaRamp::from_config_with_baseline(config, baseline);

    ui.horizontal(|ui| {
        let mut mode_idx = match *mode {
            LutPlotMode::RgbCurves => 0usize,
            LutPlotMode::DeltaFromBaseline => 1,
            LutPlotMode::ValuesTable => 2,
        };
        if ui
            .add(
                SegmentedControl::from_segments(
                    &mut mode_idx,
                    [
                        Segment::text("RGB Curve"),
                        Segment::text("Delta"),
                        Segment::text("Values"),
                    ],
                )
                .size(SegmentedSize::Small),
            )
            .changed()
        {
            *mode = match mode_idx {
                1 => LutPlotMode::DeltaFromBaseline,
                2 => LutPlotMode::ValuesTable,
                _ => LutPlotMode::RgbCurves,
            };
        }
    });

    ui.add_space(6.0);

    if *mode == LutPlotMode::ValuesTable {
        let frame = egui::Frame::new()
            .fill(p.input_bg)
            .stroke(Stroke::new(1.0, p.border))
            .corner_radius(CornerRadius::same(10))
            .inner_margin(egui::Margin::same(10));
        frame.show(ui, |ui| {
            ui.set_min_height((height - 22.0).max(80.0));
            egui::Grid::new("lut_values_grid")
                .num_columns(5)
                .spacing([18.0, 6.0])
                .show(ui, |ui| {
                    ui.label(egui::RichText::new("Input").size(11.0).color(p.text_muted));
                    ui.label(
                        egui::RichText::new("Baseline")
                            .size(11.0)
                            .color(p.text_muted),
                    );
                    ui.label(egui::RichText::new("Red").size(11.0).color(c_r));
                    ui.label(egui::RichText::new("Green").size(11.0).color(c_g));
                    ui.label(egui::RichText::new("Blue").size(11.0).color(c_b));
                    ui.end_row();

                    for idx in [0usize, 64, 128, 192, 255] {
                        let pct = (idx as f32 / 255.0) * 100.0;
                        ui.label(
                            egui::RichText::new(format!("{pct:.0}%"))
                                .monospace()
                                .size(11.0),
                        );
                        ui.label(
                            egui::RichText::new(format!(
                                "{:.1}%",
                                baseline.green[idx] as f32 / 655.35
                            ))
                            .monospace()
                            .size(11.0)
                            .color(p.text_muted),
                        );
                        ui.label(
                            egui::RichText::new(format!("{:.1}%", target.red[idx] as f32 / 655.35))
                                .monospace()
                                .size(11.0),
                        );
                        ui.label(
                            egui::RichText::new(format!(
                                "{:.1}%",
                                target.green[idx] as f32 / 655.35
                            ))
                            .monospace()
                            .size(11.0),
                        );
                        ui.label(
                            egui::RichText::new(format!(
                                "{:.1}%",
                                target.blue[idx] as f32 / 655.35
                            ))
                            .monospace()
                            .size(11.0),
                        );
                        ui.end_row();
                    }
                });
        });
        return;
    }

    let desired = vec2(ui.available_width(), height);
    let (rect, response) = ui.allocate_exact_size(desired, Sense::hover());
    let painter = ui.painter_at(rect);

    painter.rect_filled(rect, CornerRadius::same(10), p.input_bg);
    painter.rect_stroke(
        rect,
        CornerRadius::same(10),
        Stroke::new(1.0, p.border),
        StrokeKind::Inside,
    );

    let pad_l = 32.0;
    let pad_r = 14.0;
    let pad_t = 22.0;
    let pad_b = 20.0;
    let plot_rect = Rect::from_min_max(
        pos2(rect.min.x + pad_l, rect.min.y + pad_t),
        pos2(rect.max.x - pad_r, rect.max.y - pad_b),
    );
    if plot_rect.width() <= 20.0 || plot_rect.height() <= 20.0 {
        return;
    }

    let grid_stroke = Stroke::new(
        0.75,
        Color32::from_rgba_unmultiplied(p.border.r(), p.border.g(), p.border.b(), 140),
    );
    for step in 0..=4 {
        let f = step as f32 / 4.0;
        let y = plot_rect.max.y - f * plot_rect.height();
        painter.line_segment(
            [pos2(plot_rect.min.x, y), pos2(plot_rect.max.x, y)],
            grid_stroke,
        );

        let x = plot_rect.min.x + f * plot_rect.width();
        painter.line_segment(
            [pos2(x, plot_rect.min.y), pos2(x, plot_rect.max.y)],
            grid_stroke,
        );

        if step == 0 || step == 2 || step == 4 {
            let lbl = match *mode {
                LutPlotMode::RgbCurves => format!("{:.0}%", f * 100.0),
                LutPlotMode::DeltaFromBaseline => format!("{:+.0}%", (f - 0.5) * 100.0),
                LutPlotMode::ValuesTable => String::new(),
            };
            painter.text(
                pos2(plot_rect.min.x - 4.0, y),
                egui::Align2::RIGHT_CENTER,
                lbl,
                egui::FontId::monospace(9.5),
                p.text_faint,
            );
            painter.text(
                pos2(x, plot_rect.max.y + 4.0),
                egui::Align2::CENTER_TOP,
                format!("{:.0}%", f * 100.0),
                egui::FontId::monospace(9.5),
                p.text_faint,
            );
        }
    }

    let samples = 65usize;
    let mut base_pts = Vec::with_capacity(samples);
    let mut r_pts = Vec::with_capacity(samples);
    let mut g_pts = Vec::with_capacity(samples);
    let mut b_pts = Vec::with_capacity(samples);

    for s in 0..samples {
        let frac = s as f32 / (samples - 1) as f32;
        let idx = (frac * 255.0).round() as usize;
        let x = plot_rect.min.x + frac * plot_rect.width();

        let (yb, yr, yg, yg_b, yb_b) = match *mode {
            LutPlotMode::RgbCurves => {
                let y_base =
                    plot_rect.max.y - (baseline.green[idx] as f32 / 65535.0) * plot_rect.height();
                let y_r = plot_rect.max.y - (target.red[idx] as f32 / 65535.0) * plot_rect.height();
                let y_g =
                    plot_rect.max.y - (target.green[idx] as f32 / 65535.0) * plot_rect.height();
                let y_b =
                    plot_rect.max.y - (target.blue[idx] as f32 / 65535.0) * plot_rect.height();
                (y_base, y_r, y_g, y_b, y_b)
            }
            LutPlotMode::DeltaFromBaseline => {
                let mid_y = plot_rect.center().y;
                let half_h = plot_rect.height() * 0.5;
                let d_r = (target.red[idx] as f32 - baseline.red[idx] as f32) / 65535.0;
                let d_g = (target.green[idx] as f32 - baseline.green[idx] as f32) / 65535.0;
                let d_b = (target.blue[idx] as f32 - baseline.blue[idx] as f32) / 65535.0;
                (
                    mid_y,
                    (mid_y - d_r * 2.0 * half_h).clamp(plot_rect.min.y, plot_rect.max.y),
                    (mid_y - d_g * 2.0 * half_h).clamp(plot_rect.min.y, plot_rect.max.y),
                    (mid_y - d_b * 2.0 * half_h).clamp(plot_rect.min.y, plot_rect.max.y),
                    0.0,
                )
            }
            LutPlotMode::ValuesTable => (0.0, 0.0, 0.0, 0.0, 0.0),
        };
        let _ = yb_b;
        base_pts.push(Pos2::new(x, yb));
        r_pts.push(Pos2::new(x, yr));
        g_pts.push(Pos2::new(x, yg));
        b_pts.push(Pos2::new(x, yg_b));
    }

    // Baseline dashed curve
    for seg in base_pts.as_chunks::<2>().0 {
        painter.line_segment(
            [seg[0], seg[1]],
            Stroke::new(
                1.0,
                Color32::from_rgba_unmultiplied(
                    p.text_faint.r(),
                    p.text_faint.g(),
                    p.text_faint.b(),
                    150,
                ),
            ),
        );
    }

    painter.add(PathShape::line(b_pts, Stroke::new(1.75, c_b)));
    painter.add(PathShape::line(g_pts, Stroke::new(1.75, c_g)));
    painter.add(PathShape::line(r_pts, Stroke::new(1.75, c_r)));

    // Hover crosshair & readout
    let mut readout_idx = 255usize;
    if let Some(hover_pos) = response.hover_pos() {
        if plot_rect.contains(hover_pos) {
            let f = ((hover_pos.x - plot_rect.min.x) / plot_rect.width()).clamp(0.0, 1.0);
            readout_idx = (f * 255.0).round() as usize;
            let x = plot_rect.min.x + f * plot_rect.width();
            painter.line_segment(
                [pos2(x, plot_rect.min.y), pos2(x, plot_rect.max.y)],
                Stroke::new(1.0, p.text_faint),
            );
        }
    }

    // Top bar inside plot: Baseline legend + live R/G/B readout
    painter.text(
        pos2(plot_rect.min.x, rect.min.y + 6.0),
        egui::Align2::LEFT_TOP,
        format!("LUT [{}]", readout_idx),
        egui::FontId::monospace(10.5),
        p.text_muted,
    );

    let r_pct = target.red[readout_idx] as f32 / 655.35;
    let g_pct = target.green[readout_idx] as f32 / 655.35;
    let b_pct = target.blue[readout_idx] as f32 / 655.35;
    let summary = format!("R {r_pct:.0}%   G {g_pct:.0}%   B {b_pct:.0}%");
    painter.text(
        pos2(plot_rect.max.x, rect.min.y + 6.0),
        egui::Align2::RIGHT_TOP,
        summary,
        egui::FontId::monospace(10.5),
        p.focus,
    );
}
