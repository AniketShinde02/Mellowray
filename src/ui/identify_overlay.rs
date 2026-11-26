use std::time::{Duration, Instant};

use egui::{
    pos2, vec2, Align2, Color32, Context, CornerRadius, FontFamily, FontId, Id, LayerId, Order,
    Stroke, ViewportBuilder, ViewportId,
};

use crate::model::MonitorInfo;
use crate::ui::theme::paint_prism_emblem;

/// State driving transient native borderless identify badges on every physical display.
#[derive(Default)]
pub struct IdentifyOverlayState {
    until: Option<Instant>,
    snapshots: Vec<MonitorInfo>,
}

impl IdentifyOverlayState {
    pub fn trigger(&mut self, monitors: &[MonitorInfo], duration: Duration) {
        self.snapshots = monitors.to_vec();
        self.until = Some(Instant::now() + duration);
    }

    pub fn is_active(&self) -> bool {
        self.until.is_some_and(|t| Instant::now() < t)
    }

    pub fn clear(&mut self) {
        self.until = None;
        self.snapshots.clear();
    }

    pub fn show(&mut self, ctx: &Context) {
        let Some(until) = self.until else {
            return;
        };
        let now = Instant::now();
        if now >= until {
            self.clear();
            return;
        }

        // Request an explicit wakeup at `remaining` rather than spinning continuously.
        let remaining = until.saturating_duration_since(now);
        ctx.request_repaint_after(remaining.min(Duration::from_millis(250)));

        let dpi_scale = ctx.pixels_per_point().max(1.0);
        for (idx, mon) in self.snapshots.iter().enumerate() {
            let vp_id = ViewportId::from_hash_of(("mellowray_identify", &mon.id, idx));
            let badge_w = 240.0;
            let badge_h = 112.0;

            // Convert physical screen origin + dimensions to logical points.
            let log_x = (mon.geometry.x as f32) / dpi_scale + 42.0;
            let log_y = (mon.geometry.y as f32) / dpi_scale + 42.0;

            let mon_num = idx + 1;
            let name = mon.friendly_name.clone();
            let meta = format!(
                "{} • {}×{} @ {} Hz{}",
                mon.connector.label(),
                mon.geometry.width,
                mon.geometry.height,
                mon.geometry.refresh_rate,
                if mon.geometry.is_primary {
                    " • Primary"
                } else {
                    ""
                }
            );
            let cap = mon.capability.label().to_string();

            let builder = ViewportBuilder::default()
                .with_title(format!("Mellowray Identify {mon_num}"))
                .with_position(pos2(log_x, log_y))
                .with_inner_size(vec2(badge_w, badge_h))
                .with_decorations(false)
                .with_always_on_top()
                .with_resizable(false)
                .with_transparent(false)
                .with_taskbar(false);

            ctx.show_viewport_deferred(vp_id, builder, move |vp_ctx, _class| {
                let rect = vp_ctx.content_rect();
                let painter = vp_ctx.layer_painter(LayerId::new(
                    Order::Foreground,
                    Id::unique(("identify_paint", mon_num)),
                ));

                let bg = Color32::from_rgb(0x10, 0x1A, 0x16);
                let border = Color32::from_rgb(0x3B, 0xD1, 0x7A);
                let fg = Color32::from_rgb(0xEA, 0xF1, 0xEC);
                let muted = Color32::from_rgb(0x9A, 0xAB, 0xA0);

                painter.rect(
                    rect,
                    CornerRadius::same(12),
                    bg,
                    Stroke::new(2.0, border),
                    egui::StrokeKind::Inside,
                );

                let num_rect =
                    egui::Rect::from_min_size(rect.min + vec2(16.0, 18.0), vec2(44.0, 44.0));
                painter.rect_filled(
                    num_rect,
                    CornerRadius::same(10),
                    border.gamma_multiply(0.18),
                );
                painter.text(
                    num_rect.center(),
                    Align2::CENTER_CENTER,
                    format!("{mon_num}"),
                    FontId::new(24.0, FontFamily::Proportional),
                    border,
                );

                let text_x = num_rect.right() + 14.0;
                painter.text(
                    pos2(text_x, rect.min.y + 22.0),
                    Align2::LEFT_TOP,
                    &name,
                    FontId::new(15.0, FontFamily::Proportional),
                    fg,
                );
                painter.text(
                    pos2(text_x, rect.min.y + 44.0),
                    Align2::LEFT_TOP,
                    &meta,
                    FontId::new(11.5, FontFamily::Proportional),
                    muted,
                );
                painter.text(
                    pos2(text_x, rect.min.y + 64.0),
                    Align2::LEFT_TOP,
                    &cap,
                    FontId::new(11.5, FontFamily::Proportional),
                    border,
                );

                let emblem_rect = egui::Rect::from_min_size(
                    pos2(rect.right() - 28.0, rect.bottom() - 28.0),
                    vec2(16.0, 16.0),
                );
                paint_prism_emblem(&painter, emblem_rect, border, false);
            });
        }
    }
}
