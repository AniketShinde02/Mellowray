use egui::{pos2, vec2, Color32, CornerRadius, Margin, Pos2, RichText, Stroke, Ui};
use egui_phosphor::variants::{fill as ph_fill, regular as ph};

use crate::model::{DisplayCapabilityState, MonitorInfo};
use crate::ui::components::nav_rail_button;
use crate::ui::theme::{paint_prism_emblem, sidebar_border};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum NavRoute {
    Home,
    Displays,
    Presets,
    Profiles,
    Automation,
    Settings,
    Diagnostics,
}

#[allow(clippy::too_many_arguments)]
pub fn render_nav_rail(
    ui: &mut Ui,
    p: &elegance::Palette,
    current_route: &mut NavRoute,
    sidebar_manual_collapsed: &mut bool,
    collapsed: bool,
    auto_narrow: bool,
    sb_fg: Color32,
    sb_muted: Color32,
    is_light: bool,
    master_enabled: bool,
    auto_paused_for: Option<&str>,
    monitors: &[MonitorInfo],
    update_available: bool,
) {
    // Brand Header
    ui.horizontal(|ui| {
        let (emblem_rect, _) = ui.allocate_exact_size(vec2(28.0, 28.0), egui::Sense::hover());
        paint_prism_emblem(ui.painter(), emblem_rect, p.green, true);
        if !collapsed {
            ui.add_space(4.0);
            ui.vertical(|ui| {
                ui.label(RichText::new("Mellowray").size(15.0).strong().color(sb_fg));
                ui.label(RichText::new("Display Comfort").size(10.5).color(sb_muted));
            });
        }
    });

    ui.add_space(16.0);

    let nav_items = [
        (NavRoute::Home, ph::HOUSE, ph_fill::HOUSE, "Home"),
        (
            NavRoute::Displays,
            ph::MONITOR,
            ph_fill::MONITOR,
            "Displays",
        ),
        (NavRoute::Presets, ph::STACK, ph_fill::STACK, "Presets"),
        (
            NavRoute::Profiles,
            ph::BOOKMARK_SIMPLE,
            ph_fill::BOOKMARK_SIMPLE,
            "Profiles",
        ),
        (
            NavRoute::Automation,
            ph::LIGHTNING,
            ph_fill::LIGHTNING,
            "Automation",
        ),
    ];

    for (route, icon_r, icon_f, label) in nav_items {
        if nav_rail_button(
            ui,
            collapsed,
            *current_route == route,
            icon_r,
            icon_f,
            label,
            sb_fg,
            sb_muted,
            p.green,
        )
        .clicked()
        {
            *current_route = route;
        }
        ui.add_space(3.0);
    }

    ui.add_space(10.0);
    let sep_y = ui.cursor().top();
    ui.painter().line_segment(
        [
            pos2(ui.max_rect().left() + 4.0, sep_y),
            pos2(ui.max_rect().right() - 4.0, sep_y),
        ],
        Stroke::new(1.0, sidebar_border(p)),
    );
    ui.add_space(10.0);

    let settings_title = if update_available {
        "Settings • 1"
    } else {
        "Settings"
    };

    for (route, icon_r, icon_f, label) in [
        (
            NavRoute::Settings,
            ph::GEAR_SIX,
            ph_fill::GEAR_SIX,
            settings_title,
        ),
        (
            NavRoute::Diagnostics,
            ph::PULSE,
            ph_fill::PULSE,
            "Diagnostics",
        ),
    ] {
        if nav_rail_button(
            ui,
            collapsed,
            *current_route == route,
            icon_r,
            icon_f,
            label,
            sb_fg,
            sb_muted,
            p.green,
        )
        .clicked()
        {
            *current_route = route;
        }
        ui.add_space(3.0);
    }

    // Bottom ambient botanical contour + Shield Active Pill + collapse toggle
    ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
        if !auto_narrow {
            if nav_rail_button(
                ui,
                collapsed,
                false,
                if collapsed {
                    ph::CARET_RIGHT
                } else {
                    ph::CARET_LEFT
                },
                if collapsed {
                    ph::CARET_RIGHT
                } else {
                    ph::CARET_LEFT
                },
                if collapsed { "Expand" } else { "Collapse Rail" },
                sb_fg,
                sb_muted,
                p.green,
            )
            .clicked()
            {
                *sidebar_manual_collapsed = !*sidebar_manual_collapsed;
            }
            ui.add_space(6.0);
        }

        if !collapsed {
            let any_lut = monitors.iter().any(|m| {
                matches!(
                    m.capability,
                    DisplayCapabilityState::AppliedBestEffort { .. }
                )
            });
            let any_overlay = monitors.iter().any(|m| {
                matches!(
                    m.capability,
                    DisplayCapabilityState::SoftwareOverlayActive { .. }
                )
            });
            let any_blocked = monitors
                .iter()
                .any(|m| matches!(m.capability, DisplayCapabilityState::HdrOrAcmBlocked { .. }));
            let any_err = monitors.iter().any(|m| {
                matches!(
                    m.capability,
                    DisplayCapabilityState::ApplyFailed { .. }
                        | DisplayCapabilityState::Unsupported { .. }
                )
            });

            let (status_title, dot_color, detail_sub) = if !master_enabled {
                (
                    "Shield Paused",
                    sb_muted,
                    format!("{} display(s) • Baseline", monitors.len()),
                )
            } else if let Some(app) = auto_paused_for {
                ("Auto-Paused", p.warning, app.to_string())
            } else if any_lut {
                (
                    "Shield Active",
                    p.green,
                    format!("{} display(s) • Gamma LUT", monitors.len()),
                )
            } else if any_overlay {
                (
                    "Overlay Active",
                    p.green,
                    format!("{} display(s) • Software tint", monitors.len()),
                )
            } else if any_err {
                ("Filter Error", p.danger, "Check Diagnostics".to_string())
            } else if any_blocked {
                (
                    "HDR / ACM Blocked",
                    p.warning,
                    "Legacy LUT disabled".to_string(),
                )
            } else {
                (
                    "Standby",
                    sb_muted,
                    format!("{} display(s) • Ready", monitors.len()),
                )
            };

            let pill_frame = egui::Frame::new()
                .fill(if is_light {
                    Color32::from_rgba_unmultiplied(255, 255, 255, 18)
                } else {
                    p.input_bg
                })
                .stroke(Stroke::new(1.0, dot_color.gamma_multiply(0.38)))
                .corner_radius(CornerRadius::same(10))
                .inner_margin(Margin::symmetric(12, 10));

            let resp = pill_frame
                .show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    ui.set_min_height(40.0);
                    ui.horizontal(|ui| {
                        let (dot_rect, _) =
                            ui.allocate_exact_size(vec2(10.0, 14.0), egui::Sense::hover());
                        ui.painter()
                            .circle_filled(dot_rect.center(), 4.5, dot_color);
                        ui.add_space(2.0);
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 2.0;
                            ui.label(RichText::new(status_title).size(12.5).strong().color(sb_fg));
                            ui.label(RichText::new(detail_sub).size(11.0).color(sb_muted));
                        });
                    });
                })
                .response;
            if resp.interact(egui::Sense::click()).clicked() {
                *current_route = NavRoute::Diagnostics;
            }

            // Subtle layered horizon wave painted neatly behind the lower sidebar space
            let panel_rect = ui.max_rect();
            if ui.available_height() > 54.0 {
                let wave_h = 46.0;
                let wave_top = ui.cursor().bottom() - wave_h;
                let pts: Vec<Pos2> = (0..=16)
                    .map(|i| {
                        let t = i as f32 / 16.0;
                        let x = panel_rect.left() + t * panel_rect.width();
                        let y = wave_top + 18.0 + (t * std::f32::consts::PI * 1.4).sin() * 9.0;
                        pos2(x, y)
                    })
                    .collect();
                ui.painter().add(egui::Shape::line(
                    pts,
                    Stroke::new(1.2, p.green.gamma_multiply(0.22)),
                ));
            }
        } else {
            let dot_color = if master_enabled && auto_paused_for.is_none() {
                p.green
            } else {
                sb_muted
            };
            ui.horizontal(|ui| {
                ui.add_space(14.0);
                let (dot_rect, r) = ui.allocate_exact_size(vec2(16.0, 16.0), egui::Sense::click());
                ui.painter()
                    .circle_filled(dot_rect.center(), 5.0, dot_color);
                if r.clicked() {
                    *current_route = NavRoute::Diagnostics;
                }
            });
        }
    });
}
