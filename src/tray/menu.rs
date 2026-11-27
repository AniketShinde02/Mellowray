use std::sync::mpsc::{channel, Receiver};
use std::sync::Arc;
use tray_icon::menu::{
    CheckMenuItem, Menu, MenuEvent, MenuId, MenuItem, PredefinedMenuItem, Submenu,
};
use tray_icon::{Icon, MouseButton, TrayIcon, TrayIconBuilder, TrayIconEvent};

use crate::model::Profile;

use super::icon_gen::generate_prism_icon_rgba;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TrayAction {
    OpenWindow,
    TogglePause,
    SwitchProfile(String),
    ResetDisplays,
    OpenSettings,
    QuitAndRestore,
}

pub struct TrayManager {
    _tray_icon: Option<TrayIcon>,
    menu_open_id: MenuId,
    menu_pause_id: MenuId,
    menu_reset_id: MenuId,
    menu_settings_id: MenuId,
    menu_quit_id: MenuId,
    pause_item: Option<MenuItem>,
    profile_items: Vec<(String, CheckMenuItem)>,
    tray_rx: Receiver<TrayIconEvent>,
    menu_rx: Receiver<MenuEvent>,
    pub init_error: Option<String>,
}

impl TrayManager {
    pub fn new(
        profiles: &[Profile],
        active_profile_id: &str,
        master_enabled: bool,
        wake_ui: impl Fn() + Send + Sync + Clone + 'static,
    ) -> Self {
        let menu = Menu::new();
        let open_item = MenuItem::new("Open Mellowray", true, None);
        let pause_label = if master_enabled {
            "Pause Filtering"
        } else {
            "Resume Filtering"
        };
        let pause_item = MenuItem::new(pause_label, true, None);
        let reset_item = MenuItem::new("Reset Displays to Baseline", true, None);
        let settings_item = MenuItem::new("Settings", true, None);
        let quit_item = MenuItem::new("Quit Mellowray & Restore Displays", true, None);

        let mut profile_items = Vec::new();
        let profiles_sub = Submenu::new("Switch Profile", true);
        for prof in profiles {
            let checked = prof.id == active_profile_id;
            let check_item = CheckMenuItem::new(&prof.name, true, checked, None);
            let _ = profiles_sub.append(&check_item);
            profile_items.push((prof.id.clone(), check_item));
        }

        let _ = menu.append(&open_item);
        let _ = menu.append(&PredefinedMenuItem::separator());
        let _ = menu.append(&pause_item);
        let _ = menu.append(&profiles_sub);
        let _ = menu.append(&reset_item);
        let _ = menu.append(&PredefinedMenuItem::separator());
        let _ = menu.append(&settings_item);
        let _ = menu.append(&quit_item);

        let icon_res = Icon::from_rgba(generate_prism_icon_rgba(32), 32, 32);
        let mut init_error = None;

        let (tray_tx, tray_rx) = channel::<TrayIconEvent>();
        let (menu_tx, menu_rx) = channel::<MenuEvent>();

        let tray_icon = match icon_res {
            Ok(icon) => {
                let wake1 = wake_ui.clone();
                let t_tx = tray_tx;
                TrayIconEvent::set_event_handler(Some(move |ev| {
                    let _ = t_tx.send(ev);
                    wake1();
                }));
                let wake2 = wake_ui;
                let m_tx = menu_tx;
                MenuEvent::set_event_handler(Some(Arc::new(move |ev| {
                    let _ = m_tx.send(ev);
                    wake2();
                })));

                match TrayIconBuilder::new()
                    .with_menu(Box::new(menu))
                    .with_tooltip("Mellowray — Display Comfort")
                    .with_icon(icon)
                    .with_menu_on_left_click(false)
                    .with_id("mellowray_tray")
                    .build()
                {
                    Ok(t) => Some(t),
                    Err(e) => {
                        init_error = Some(format!("Tray icon creation failed: {e}"));
                        None
                    }
                }
            }
            Err(e) => {
                init_error = Some(format!("Tray icon RGBA failed: {e}"));
                None
            }
        };

        Self {
            _tray_icon: tray_icon,
            menu_open_id: open_item.id().clone(),
            menu_pause_id: pause_item.id().clone(),
            menu_reset_id: reset_item.id().clone(),
            menu_settings_id: settings_item.id().clone(),
            menu_quit_id: quit_item.id().clone(),
            pause_item: Some(pause_item),
            profile_items,
            tray_rx,
            menu_rx,
            init_error,
        }
    }

    pub fn update_status(&self, master_enabled: bool, active_profile_id: &str, status_text: &str) {
        if let Some(item) = &self.pause_item {
            item.set_text(if master_enabled {
                "Pause Filtering"
            } else {
                "Resume Filtering"
            });
        }
        for (id, check_item) in &self.profile_items {
            check_item.set_checked(id == active_profile_id);
        }
        if let Some(tray) = &self._tray_icon {
            let _ = tray.set_tooltip(Some(format!("Mellowray — {status_text}")));
        }
    }

    pub fn poll_actions(&self) -> Vec<TrayAction> {
        let mut actions = Vec::new();

        while let Ok(ev) = self.tray_rx.try_recv() {
            match ev {
                TrayIconEvent::Click {
                    button: MouseButton::Left,
                    ..
                }
                | TrayIconEvent::DoubleClick {
                    button: MouseButton::Left,
                    ..
                } => {
                    actions.push(TrayAction::OpenWindow);
                }
                _ => {}
            }
        }

        while let Ok(ev) = self.menu_rx.try_recv() {
            if ev.id == self.menu_open_id {
                actions.push(TrayAction::OpenWindow);
            } else if ev.id == self.menu_pause_id {
                actions.push(TrayAction::TogglePause);
            } else if ev.id == self.menu_reset_id {
                actions.push(TrayAction::ResetDisplays);
            } else if ev.id == self.menu_settings_id {
                actions.push(TrayAction::OpenSettings);
            } else if ev.id == self.menu_quit_id {
                actions.push(TrayAction::QuitAndRestore);
            } else if let Some((prof_id, _)) = self
                .profile_items
                .iter()
                .find(|(_, item)| *item.id() == ev.id)
            {
                actions.push(TrayAction::SwitchProfile(prof_id.clone()));
            }
        }

        actions
    }
}
