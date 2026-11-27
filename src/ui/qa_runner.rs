use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use egui::{vec2, Context, ViewportCommand};

use crate::model::ThemeMode;
use crate::ui::nav::NavRoute;
use crate::ui::theme::install_prism_fonts_and_theme;

#[derive(Clone, Debug)]
pub struct QaShotSpec {
    pub filename: &'static str,
    pub route: NavRoute,
    pub theme: ThemeMode,
    pub size: [f32; 2],
}

pub type PendingScreenshot = Arc<Mutex<Option<(PathBuf, Arc<egui::ColorImage>)>>>;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum QaPhase {
    ApplyState,
    Settle,
    AwaitImage,
    Done,
}

pub struct QaScreenshotRunner {
    pub output_dir: PathBuf,
    pub steps: Vec<QaShotSpec>,
    pub step_idx: usize,
    pub phase: QaPhase,
    pub settle_frames: u8,
    pub pending_save: PendingScreenshot,
}

impl QaScreenshotRunner {
    pub fn new(output_dir: PathBuf) -> Self {
        let _ = std::fs::create_dir_all(&output_dir);
        let steps = vec![
            QaShotSpec {
                filename: "01_home_dark_920x640.png",
                route: NavRoute::Home,
                theme: ThemeMode::ObsidianForest,
                size: [920.0, 640.0],
            },
            QaShotSpec {
                filename: "02_displays_dark_920x640.png",
                route: NavRoute::Displays,
                theme: ThemeMode::ObsidianForest,
                size: [920.0, 640.0],
            },
            QaShotSpec {
                filename: "03_presets_dark_920x640.png",
                route: NavRoute::Presets,
                theme: ThemeMode::ObsidianForest,
                size: [920.0, 640.0],
            },
            QaShotSpec {
                filename: "04_profiles_dark_920x640.png",
                route: NavRoute::Profiles,
                theme: ThemeMode::ObsidianForest,
                size: [920.0, 640.0],
            },
            QaShotSpec {
                filename: "05_automation_dark_920x640.png",
                route: NavRoute::Automation,
                theme: ThemeMode::ObsidianForest,
                size: [920.0, 640.0],
            },
            QaShotSpec {
                filename: "06_settings_dark_920x640.png",
                route: NavRoute::Settings,
                theme: ThemeMode::ObsidianForest,
                size: [920.0, 640.0],
            },
            QaShotSpec {
                filename: "07_diagnostics_dark_920x640.png",
                route: NavRoute::Diagnostics,
                theme: ThemeMode::ObsidianForest,
                size: [920.0, 640.0],
            },
            QaShotSpec {
                filename: "08_home_light_920x640.png",
                route: NavRoute::Home,
                theme: ThemeMode::BotanicalPaper,
                size: [920.0, 640.0],
            },
            QaShotSpec {
                filename: "09_presets_light_920x640.png",
                route: NavRoute::Presets,
                theme: ThemeMode::BotanicalPaper,
                size: [920.0, 640.0],
            },
            QaShotSpec {
                filename: "10_home_dark_800x600.png",
                route: NavRoute::Home,
                theme: ThemeMode::ObsidianForest,
                size: [800.0, 600.0],
            },
            QaShotSpec {
                filename: "11_home_dark_760x520.png",
                route: NavRoute::Home,
                theme: ThemeMode::ObsidianForest,
                size: [760.0, 520.0],
            },
        ];
        Self {
            output_dir,
            steps,
            step_idx: 0,
            phase: QaPhase::ApplyState,
            settle_frames: 0,
            pending_save: Arc::new(Mutex::new(None)),
        }
    }

    /// Advances the screenshot sequence. Returns true when all screenshots have finished.
    pub fn step(
        &mut self,
        ctx: &Context,
        current_route: &mut NavRoute,
        current_theme: &mut ThemeMode,
    ) -> bool {
        // Check if screenshot callback finished and save buffer
        let captured = self.pending_save.lock().ok().and_then(|mut g| g.take());
        if let Some((path, img)) = captured {
            let rgba: Vec<u8> = img.pixels.iter().flat_map(|c| c.to_array()).collect();
            let _ = image::save_buffer(
                &path,
                &rgba,
                img.size[0] as u32,
                img.size[1] as u32,
                image::ColorType::Rgba8,
            );
            self.step_idx += 1;
            self.phase = if self.step_idx < self.steps.len() {
                QaPhase::ApplyState
            } else {
                QaPhase::Done
            };
        }

        match self.phase {
            QaPhase::ApplyState => {
                let spec = self.steps[self.step_idx].clone();
                *current_route = spec.route;
                if *current_theme != spec.theme {
                    *current_theme = spec.theme;
                    install_prism_fonts_and_theme(ctx, spec.theme, true);
                }
                ctx.send_viewport_cmd(ViewportCommand::InnerSize(vec2(spec.size[0], spec.size[1])));
                self.settle_frames = 0;
                self.phase = QaPhase::Settle;
                ctx.request_repaint();
                false
            }
            QaPhase::Settle => {
                self.settle_frames += 1;
                if self.settle_frames >= 4 {
                    let spec = &self.steps[self.step_idx];
                    let path = self.output_dir.join(spec.filename);
                    let slot = Arc::clone(&self.pending_save);
                    let ctx_cb = ctx.clone();
                    ctx.request_screenshot(move |img| {
                        if let Ok(mut guard) = slot.lock() {
                            *guard = Some((path, img));
                        }
                        ctx_cb.request_repaint();
                    });
                    self.phase = QaPhase::AwaitImage;
                }
                ctx.request_repaint();
                false
            }
            QaPhase::AwaitImage => {
                ctx.request_repaint_after(Duration::from_millis(50));
                false
            }
            QaPhase::Done => true,
        }
    }
}
