use std::collections::{HashMap, VecDeque};

use egui::{RichText, ScrollArea, Ui};
use egui_phosphor::variants::regular as ph;
use elegance::{Accent, Button, ButtonSize, Card, SegmentedControl, SegmentedSize, Theme};

use crate::color::GammaRamp;
use crate::engine::worker::{DiagnosticLogEntry, LogLevel};
use crate::model::{HardwareBrightnessSupport, MonitorId, MonitorInfo};
use crate::persistence::get_logs_dir;
use crate::ui::components::capability_badge;
use crate::ui::theme::{ph_char, phosphor_glyph};

#[derive(Default)]
pub struct DiagnosticsViewState {
    pub level_filter: usize, // 0=All, 1=Warn/Error, 2=Error
}

pub enum DiagnosticsAction {
    None,
    RefreshMonitors,
    RestoreAllNow,
}

pub fn render_diagnostics_view(
    ui: &mut Ui,
    state: &mut DiagnosticsViewState,
    monitors: &[MonitorInfo],
    baselines: &HashMap<MonitorId, GammaRamp>,
    logs: &VecDeque<DiagnosticLogEntry>,
    worker_health: Option<&(String, String)>,
) -> DiagnosticsAction {
    let mut action = DiagnosticsAction::None;
    let theme = Theme::current(ui.ctx());
    let p = theme.palette.clone();

    ui.horizontal_wrapped(|ui| {
        ui.label(
            RichText::new("Display & Engine Diagnostics")
                .size(16.0)
                .strong()
                .color(p.text),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui
                .add(
                    Button::icon_text(ph_char(ph::FOLDER_OPEN), "Logs Folder")
                        .outline()
                        .size(ButtonSize::Small),
                )
                .clicked()
            {
                let dir = get_logs_dir();
                let _ = std::process::Command::new("explorer.exe").arg(dir).spawn();
            }
            if ui
                .add(
                    Button::icon_text(ph_char(ph::ARROW_COUNTER_CLOCKWISE), "Restore Baseline")
                        .outline()
                        .size(ButtonSize::Small),
                )
                .clicked()
            {
                action = DiagnosticsAction::RestoreAllNow;
            }
            if ui
                .add(
                    Button::icon_text(ph_char(ph::ARROWS_CLOCKWISE), "Re-probe Displays")
                        .accent(Accent::Green)
                        .size(ButtonSize::Small),
                )
                .clicked()
            {
                action = DiagnosticsAction::RefreshMonitors;
            }
        });
    });
    ui.label(
        RichText::new(
            "Real-time Win32 GDI/DisplayConfig state, captured baseline digests, and worker events.",
        )
        .size(12.0)
        .color(p.text_muted),
    );

    ui.add_space(12.0);

    // Hardware & Capability Card
    Card::new().padding(egui::Margin::same(14)).show(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.add(egui::Label::new(phosphor_glyph(ph::MONITOR, 15.0, p.green)));
            ui.label(RichText::new("Per-Display Telemetry").size(14.0).strong().color(p.text));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let health_txt = match worker_health {
                    Some((t, op)) => format!("Worker: Healthy ({t} • {op})"),
                    None => "Worker: Initializing".to_string(),
                };
                ui.label(RichText::new(health_txt).size(11.0).monospace().color(p.green));
            });
        });
        ui.add_space(8.0);

        if monitors.is_empty() {
            ui.label(RichText::new("No active monitor descriptors.").size(12.0).color(p.text_muted));
        } else {
            for (idx, mon) in monitors.iter().enumerate() {
                if idx > 0 {
                    ui.separator();
                    ui.add_space(4.0);
                }
                ui.horizontal_wrapped(|ui| {
                    ui.label(
                        RichText::new(format!("#{} {}", idx + 1, mon.friendly_name))
                            .size(13.0)
                            .strong()
                            .color(p.text),
                    );
                    capability_badge(ui, &mon.capability);
                });
                let base_digest = baselines
                    .get(&mon.id)
                    .map(|r| format!("0x{:08X}", r.digest()))
                    .unwrap_or_else(|| "Not captured".to_string());
                let ddc_str = match &mon.ddc_brightness {
                    HardwareBrightnessSupport::NotProbed => "Not probed".to_string(),
                    HardwareBrightnessSupport::DdcCi { min, current, max } => {
                        format!("Supported ({current} in {min}..={max})")
                    }
                    HardwareBrightnessSupport::Unsupported { reason } => {
                        format!("Unsupported ({reason})")
                    }
                };
                ui.label(
                    RichText::new(format!(
                        "Backend: {} | State: {} | ID: {} | GDI: {} | {} | {}×{} @ {} Hz | Cloned: {} | Baseline CRC: {} | SDR White: {} | DDC/CI: {}",
                        mon.capability.backend_name(),
                        mon.capability.label(),
                        mon.id,
                        mon.gdi_device_name,
                        mon.color_mgmt.summary(),
                        mon.geometry.width,
                        mon.geometry.height,
                        mon.geometry.refresh_rate,
                        if mon.is_cloned { "Yes" } else { "No" },
                        base_digest,
                        mon.color_mgmt
                            .sdr_white_level_nits
                            .map(|n| format!("{n:.0} nits"))
                            .unwrap_or_else(|| "N/A".to_string()),
                        ddc_str,
                    ))
                    .size(11.0)
                    .monospace()
                    .color(p.text_muted),
                );
                if let Some(detail) = mon.capability.detail() {
                    ui.label(
                        RichText::new(format!("Status note: {detail}"))
                            .size(11.0)
                            .color(p.warning),
                    );
                }
                ui.add_space(4.0);
            }
        }
    });

    ui.add_space(12.0);

    // Log Event Stream Card
    Card::new().padding(egui::Margin::same(14)).show(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.add(egui::Label::new(phosphor_glyph(ph::PULSE, 15.0, p.green)));
            ui.label(
                RichText::new("Engine Event Log")
                    .size(14.0)
                    .strong()
                    .color(p.text),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui
                    .add(Button::new("Copy Logs").outline().size(ButtonSize::Small))
                    .clicked()
                {
                    let dumped: String = logs
                        .iter()
                        .map(|e| format!("[{}] {:?}: {}\n", e.time_hm, e.level, e.message))
                        .collect();
                    ui.ctx().copy_text(dumped);
                }
                ui.add(
                    SegmentedControl::new(&mut state.level_filter, ["All", "Warn+", "Errors"])
                        .size(SegmentedSize::Small)
                        .accent(Accent::Green),
                );
            });
        });

        ui.add_space(8.0);
        ScrollArea::vertical()
            .id_salt("diag_log_scroll")
            .max_height(210.0)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let mut shown_any = false;
                for entry in logs.iter().rev() {
                    let include = match state.level_filter {
                        1 => matches!(entry.level, LogLevel::Warn | LogLevel::Error),
                        2 => matches!(entry.level, LogLevel::Error),
                        _ => true,
                    };
                    if !include {
                        continue;
                    }
                    shown_any = true;
                    let (tag, color) = match entry.level {
                        LogLevel::Info => ("INFO", p.green),
                        LogLevel::Warn => ("WARN", p.warning),
                        LogLevel::Error => ("ERR ", p.danger),
                    };
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(format!("[{}] {}", entry.time_hm, tag))
                                .size(11.0)
                                .monospace()
                                .color(color),
                        );
                        ui.label(RichText::new(&entry.message).size(11.5).color(p.text_muted));
                    });
                }
                if !shown_any {
                    ui.label(
                        RichText::new("No matching diagnostic events recorded yet.")
                            .size(12.0)
                            .color(p.text_muted),
                    );
                }
            });
    });

    action
}
