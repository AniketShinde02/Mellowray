use std::collections::HashMap;
use std::path::PathBuf;

use egui::{vec2, CornerRadius, RichText, Stroke, Ui};
use egui_phosphor::variants::regular as ph;
use elegance::{
    Accent, Button, ButtonSize, Callout, CalloutTone, Modal, TextArea, TextInput, Theme,
};

use crate::model::{AppConfig, MonitorFilterConfig, MonitorInfo, Profile};
use crate::persistence::{export_profiles_json, import_profiles_json};
use crate::ui::theme::{ph_char, phosphor_glyph};

#[derive(Default)]
pub struct ProfilesViewState {
    pub edit_modal_open: bool,
    pub edit_target_id: Option<String>,
    pub draft_name: String,
    pub draft_desc: String,
    pub import_export_open: bool,
    pub io_json_buffer: String,
    pub io_file_path: String,
    pub io_feedback: Option<(bool, String)>,
}

pub enum ProfilesAction {
    None,
    ProfileActivated { smooth: bool },
    ConfigEdited,
}

pub fn render_profiles_view(
    ui: &mut Ui,
    state: &mut ProfilesViewState,
    config: &mut AppConfig,
    monitors: &[MonitorInfo],
) -> ProfilesAction {
    let mut action = ProfilesAction::None;
    let theme = Theme::current(ui.ctx());
    let p = theme.palette.clone();
    let avail_w = ui.available_width();

    ui.horizontal_wrapped(|ui| {
        ui.vertical(|ui| {
            ui.label(RichText::new("Workspace Profiles").size(16.0).strong().color(p.text));
            ui.label(
                RichText::new("Switch complete multi-display calibration setups or export/import JSON bundles.")
                    .size(12.0)
                    .color(p.text_muted),
            );
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui
                .add(
                    Button::icon_text(ph_char(ph::PLUS), "New Profile")
                        .accent(Accent::Green)
                        .size(ButtonSize::Small),
                )
                .clicked()
            {
                state.edit_target_id = None;
                state.draft_name.clear();
                state.draft_desc = "Custom multi-monitor preset arrangement.".to_string();
                state.edit_modal_open = true;
            }
            if ui
                .add(
                    Button::icon_text(ph_char(ph::ARROWS_LEFT_RIGHT), "Import / Export")
                        .outline()
                        .size(ButtonSize::Small),
                )
                .clicked()
            {
                state.io_feedback = None;
                state.io_json_buffer = export_profiles_json(&config.profiles).unwrap_or_default();
                if state.io_file_path.is_empty() {
                    state.io_file_path = default_export_path().to_string_lossy().to_string();
                }
                state.import_export_open = true;
            }
        });
    });

    ui.add_space(12.0);

    let gap = 12.0;
    let cols = if avail_w >= 640.0 { 2 } else { 1 };
    let card_w = ((avail_w - gap * (cols as f32 - 1.0)) / cols as f32).max(240.0);

    let mut activate_id: Option<String> = None;
    let mut duplicate_id: Option<String> = None;
    let mut delete_id: Option<String> = None;
    let mut make_default_id: Option<String> = None;

    let can_delete = config.profiles.len() > 1;
    let snapshots = config.profiles.clone();

    for row in snapshots.chunks(cols) {
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            for prof in row {
                let is_active = prof.id == config.active_profile_id;
                let is_default = prof.id == config.default_profile_id;

                ui.allocate_ui_with_layout(
                    vec2(card_w, 10.0),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| {
                        let stroke = if is_active {
                            Stroke::new(1.5, p.green)
                        } else {
                            Stroke::new(1.0, p.border)
                        };
                        egui::Frame::new()
                            .fill(p.card)
                            .stroke(stroke)
                            .corner_radius(CornerRadius::same(12))
                            .inner_margin(egui::Margin::same(14))
                            .show(ui, |ui| {
                                ui.set_min_width((card_w - 30.0).max(180.0));
                                ui.horizontal(|ui| {
                                    ui.add(egui::Label::new(phosphor_glyph(
                                        if is_active {
                                            ph::CHECK_CIRCLE
                                        } else {
                                            ph::BOOKMARK_SIMPLE
                                        },
                                        16.0,
                                        if is_active { p.green } else { p.text_muted },
                                    )));
                                    ui.label(
                                        RichText::new(&prof.name).size(14.5).strong().color(p.text),
                                    );
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            if is_active {
                                                badge_chip(ui, &p, "Active", p.green);
                                            }
                                            if is_default {
                                                badge_chip(ui, &p, "Default", p.focus);
                                            }
                                        },
                                    );
                                });
                                ui.add_space(4.0);
                                ui.label(
                                    RichText::new(&prof.description)
                                        .size(12.0)
                                        .color(p.text_muted),
                                );
                                ui.add_space(6.0);
                                ui.label(
                                    RichText::new(format!(
                                        "{} monitor override(s) saved",
                                        prof.per_monitor.len()
                                    ))
                                    .size(11.0)
                                    .color(p.text_faint),
                                );

                                ui.add_space(10.0);
                                ui.horizontal_wrapped(|ui| {
                                    if !is_active
                                        && ui
                                            .add(
                                                Button::new("Activate")
                                                    .accent(Accent::Green)
                                                    .size(ButtonSize::Small),
                                            )
                                            .clicked()
                                    {
                                        activate_id = Some(prof.id.clone());
                                    }
                                    if ui
                                        .add(
                                            Button::new("Rename").outline().size(ButtonSize::Small),
                                        )
                                        .clicked()
                                    {
                                        state.edit_target_id = Some(prof.id.clone());
                                        state.draft_name = prof.name.clone();
                                        state.draft_desc = prof.description.clone();
                                        state.edit_modal_open = true;
                                    }
                                    if ui
                                        .add(
                                            Button::new("Duplicate")
                                                .outline()
                                                .size(ButtonSize::Small),
                                        )
                                        .clicked()
                                    {
                                        duplicate_id = Some(prof.id.clone());
                                    }
                                    if !is_default
                                        && ui
                                            .add(
                                                Button::new("Set Default")
                                                    .outline()
                                                    .size(ButtonSize::Small),
                                            )
                                            .clicked()
                                    {
                                        make_default_id = Some(prof.id.clone());
                                    }
                                    if can_delete
                                        && ui
                                            .add(
                                                Button::icon(ph_char(ph::TRASH), "Delete profile")
                                                    .accent(Accent::Red)
                                                    .outline()
                                                    .size(ButtonSize::Small),
                                            )
                                            .clicked()
                                    {
                                        delete_id = Some(prof.id.clone());
                                    }
                                });
                            });
                    },
                );
            }
        });
        ui.add_space(10.0);
    }

    if let Some(id) = activate_id {
        config.active_profile_id = id;
        action = ProfilesAction::ProfileActivated { smooth: true };
    }
    if let Some(id) = make_default_id {
        config.default_profile_id = id;
        action = ProfilesAction::ConfigEdited;
    }
    if let Some(id) = duplicate_id {
        if let Some(orig) = config.profiles.iter().find(|pr| pr.id == id).cloned() {
            let new_id = unique_profile_id(&orig.name, &config.profiles);
            let mut copy = orig;
            copy.id = new_id;
            copy.name = format!("{} (Copy)", copy.name);
            config.profiles.push(copy);
            action = ProfilesAction::ConfigEdited;
        }
    }
    if let Some(id) = delete_id {
        if config.profiles.len() > 1 {
            config.profiles.retain(|pr| pr.id != id);
            if config.default_profile_id == id {
                config.default_profile_id = config.profiles[0].id.clone();
            }
            if config.active_profile_id == id {
                config.active_profile_id = config.default_profile_id.clone();
                action = ProfilesAction::ProfileActivated { smooth: true };
            } else {
                action = ProfilesAction::ConfigEdited;
            }
        }
    }

    // Create / Rename Modal
    if state.edit_modal_open {
        let mut open = state.edit_modal_open;
        let is_rename = state.edit_target_id.is_some();
        let mut submit = false;
        Modal::new("profile_edit_modal", &mut open)
            .heading(if is_rename {
                "Edit Profile"
            } else {
                "New Workspace Profile"
            })
            .subtitle("New profiles snapshot your currently active display configurations.")
            .max_width(420.0)
            .footer(|ui| {
                if ui
                    .add(
                        Button::new(if is_rename { "Save" } else { "Create Profile" })
                            .accent(Accent::Green)
                            .size(ButtonSize::Small),
                    )
                    .clicked()
                {
                    submit = true;
                }
                if ui
                    .add(Button::new("Cancel").outline().size(ButtonSize::Small))
                    .clicked()
                {
                    state.edit_modal_open = false;
                }
            })
            .show(ui.ctx(), |ui| {
                ui.add(
                    TextInput::new(&mut state.draft_name)
                        .label("Profile Name")
                        .hint("e.g. Deep Focus"),
                );
                ui.add_space(8.0);
                ui.add(TextInput::new(&mut state.draft_desc).label("Description"));
            });

        if !open {
            state.edit_modal_open = false;
        }
        if submit {
            let trimmed = state.draft_name.trim();
            if !trimmed.is_empty() {
                if let Some(target_id) = state.edit_target_id.clone() {
                    if let Some(p_mut) = config.profiles.iter_mut().find(|pr| pr.id == target_id) {
                        p_mut.name = trimmed.to_string();
                        p_mut.description = state.draft_desc.trim().to_string();
                    }
                    action = ProfilesAction::ConfigEdited;
                } else {
                    let mut seed_map: HashMap<String, MonitorFilterConfig> = config
                        .active_profile()
                        .map(|pr| pr.per_monitor.clone())
                        .unwrap_or_default();
                    for m in monitors {
                        seed_map.entry(m.id.clone()).or_default();
                    }
                    let id = unique_profile_id(trimmed, &config.profiles);
                    config.profiles.push(Profile {
                        id: id.clone(),
                        name: trimmed.to_string(),
                        description: state.draft_desc.trim().to_string(),
                        per_monitor: seed_map,
                        hotkey: None,
                    });
                    config.active_profile_id = id;
                    action = ProfilesAction::ProfileActivated { smooth: true };
                }
                state.edit_modal_open = false;
            }
        }
    }

    // Import / Export Modal (bounded, validated, atomic-config-safe)
    if state.import_export_open {
        let mut open = state.import_export_open;
        let mut do_import = false;
        let mut do_close = false;
        Modal::new("profile_io_modal", &mut open)
            .heading("Export & Import Profiles")
            .subtitle("Share or back up workspace profiles as validated JSON (512 KB limit).")
            .max_width(520.0)
            .footer(|ui| {
                if ui
                    .add(
                        Button::new("Import & Merge")
                            .accent(Accent::Green)
                            .size(ButtonSize::Small),
                    )
                    .clicked()
                {
                    do_import = true;
                }
                if ui
                    .add(Button::new("Close").outline().size(ButtonSize::Small))
                    .clicked()
                {
                    do_close = true;
                }
            })
            .show(ui.ctx(), |ui| {
                ui.add(TextInput::new(&mut state.io_file_path).label("Local JSON File Path"));
                ui.add_space(6.0);
                ui.horizontal_wrapped(|ui| {
                    if ui
                        .add(
                            Button::new("Save to File")
                                .outline()
                                .size(ButtonSize::Small),
                        )
                        .clicked()
                    {
                        match export_profiles_json(&config.profiles) {
                            Ok(json) => match std::fs::write(&state.io_file_path, json) {
                                Ok(()) => {
                                    state.io_feedback =
                                        Some((true, "Exported profiles JSON to file.".to_string()));
                                }
                                Err(e) => {
                                    state.io_feedback = Some((false, format!("Write failed: {e}")));
                                }
                            },
                            Err(e) => {
                                state.io_feedback = Some((false, e.to_string()));
                            }
                        }
                    }
                    if ui
                        .add(
                            Button::new("Load from File")
                                .outline()
                                .size(ButtonSize::Small),
                        )
                        .clicked()
                    {
                        match std::fs::read_to_string(&state.io_file_path) {
                            Ok(contents) => {
                                state.io_json_buffer = contents;
                                state.io_feedback = Some((
                                    true,
                                    "Loaded JSON into editor. Click Import & Merge.".to_string(),
                                ));
                            }
                            Err(e) => {
                                state.io_feedback = Some((false, format!("Read failed: {e}")));
                            }
                        }
                    }
                    if ui
                        .add(Button::new("Copy JSON").outline().size(ButtonSize::Small))
                        .clicked()
                    {
                        ui.ctx().copy_text(state.io_json_buffer.clone());
                        state.io_feedback =
                            Some((true, "Copied JSON bundle to clipboard.".to_string()));
                    }
                });
                ui.add_space(8.0);
                ui.add(
                    TextArea::new(&mut state.io_json_buffer)
                        .label("JSON Payload")
                        .monospace(true)
                        .rows(8),
                );
                if let Some((ok, msg)) = &state.io_feedback {
                    ui.add_space(6.0);
                    Callout::new(if *ok {
                        CalloutTone::Success
                    } else {
                        CalloutTone::Danger
                    })
                    .tinted()
                    .title(msg.as_str())
                    .show(ui, |_| {});
                }
            });

        if do_import {
            match import_profiles_json(&state.io_json_buffer) {
                Ok(imported) => {
                    let count = merge_imported_profiles(&mut config.profiles, imported);
                    state.io_feedback =
                        Some((true, format!("Imported/updated {count} profile(s).")));
                    action = ProfilesAction::ConfigEdited;
                }
                Err(e) => {
                    state.io_feedback = Some((false, e.to_string()));
                }
            }
        }
        if do_close || !open {
            state.import_export_open = false;
        }
    }

    action
}

fn badge_chip(ui: &mut Ui, p: &elegance::Palette, text: &str, color: egui::Color32) {
    egui::Frame::new()
        .fill(color.gamma_multiply(0.16))
        .stroke(Stroke::new(1.0, color.gamma_multiply(0.45)))
        .corner_radius(CornerRadius::same(99))
        .inner_margin(egui::Margin::symmetric(8, 2))
        .show(ui, |ui| {
            ui.label(
                RichText::new(text)
                    .size(10.5)
                    .strong()
                    .color(if color == p.green { p.green } else { color }),
            );
        });
}

fn unique_profile_id(name: &str, existing: &[Profile]) -> String {
    let base: String = name
        .to_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .collect();
    let base = if base.is_empty() {
        "profile".to_string()
    } else {
        base
    };
    let mut candidate = base.clone();
    let mut n = 2;
    while existing.iter().any(|p| p.id == candidate) {
        candidate = format!("{base}_{n}");
        n += 1;
    }
    candidate
}

fn merge_imported_profiles(dst: &mut Vec<Profile>, imported: Vec<Profile>) -> usize {
    let mut count = 0;
    for mut imp in imported {
        if let Some(existing) = dst.iter_mut().find(|p| p.id == imp.id) {
            existing.name = imp.name;
            existing.description = imp.description;
            existing.per_monitor = imp.per_monitor;
        } else {
            imp.id = unique_profile_id(&imp.id, dst);
            dst.push(imp);
        }
        count += 1;
    }
    count
}

fn default_export_path() -> PathBuf {
    crate::persistence::get_config_path()
        .parent()
        .map(|d| d.join("Mellowray-profiles-export.json"))
        .unwrap_or_else(|| PathBuf::from("Mellowray-profiles-export.json"))
}
