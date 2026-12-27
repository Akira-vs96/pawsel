use tray_icon::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};

use crate::assets::pixel_art;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayAction {
    OpenManager,
    SpawnPet,
    TogglePetsVisible,
    PetAll,
    FeedAll,
    SleepAll,
    TogglePause,
    Quit,
}

pub struct TrayController {
    _tray: Option<TrayIcon>,
    id_open: String,
    id_spawn: String,
    id_toggle_visible: String,
    id_pet_all: String,
    id_feed_all: String,
    id_sleep_all: String,
    id_pause: String,
    id_quit: String,
    pub available: bool,
}

impl TrayController {
    pub fn new() -> Self {
        let icon_img = pixel_art::generate_app_icon(32);
        let icon = Icon::from_rgba(icon_img.into_raw(), 32, 32).ok();

        let item_open = MenuItem::new("Open Customizer", true, None);
        let item_spawn = MenuItem::new("Spawn New Pet", true, None);
        let item_toggle_visible = MenuItem::new("Show / Hide Pets", true, None);
        let item_pet_all = MenuItem::new("Pet All", true, None);
        let item_feed_all = MenuItem::new("Feed All", true, None);
        let item_sleep_all = MenuItem::new("Sleep All", true, None);
        let item_pause = MenuItem::new("Pause / Resume Physics", true, None);
        let item_quit = MenuItem::new("Quit Pawsel", true, None);

        let id_open = item_open.id().0.clone();
        let id_spawn = item_spawn.id().0.clone();
        let id_toggle_visible = item_toggle_visible.id().0.clone();
        let id_pet_all = item_pet_all.id().0.clone();
        let id_feed_all = item_feed_all.id().0.clone();
        let id_sleep_all = item_sleep_all.id().0.clone();
        let id_pause = item_pause.id().0.clone();
        let id_quit = item_quit.id().0.clone();

        let menu = Menu::new();
        let _ = menu.append(&item_open);
        let _ = menu.append(&item_spawn);
        let _ = menu.append(&item_toggle_visible);
        let _ = menu.append(&PredefinedMenuItem::separator());
        let _ = menu.append(&item_pet_all);
        let _ = menu.append(&item_feed_all);
        let _ = menu.append(&item_sleep_all);
        let _ = menu.append(&PredefinedMenuItem::separator());
        let _ = menu.append(&item_pause);
        let _ = menu.append(&PredefinedMenuItem::separator());
        let _ = menu.append(&item_quit);

        let mut builder = TrayIconBuilder::new()
            .with_menu(Box::new(menu))
            .with_menu_on_left_click(false)
            .with_tooltip("Pawsel — Desktop Pet");
        if let Some(ic) = icon {
            builder = builder.with_icon(ic);
        }

        let tray = match builder.build() {
            Ok(t) => {
                log::info!("System tray icon created");
                Some(t)
            }
            Err(err) => {
                log::warn!("System tray unavailable: {err}. App continues without tray icon.");
                None
            }
        };

        let available = tray.is_some();
        Self {
            _tray: tray,
            id_open,
            id_spawn,
            id_toggle_visible,
            id_pet_all,
            id_feed_all,
            id_sleep_all,
            id_pause,
            id_quit,
            available,
        }
    }

    pub fn poll(&self) -> Option<TrayAction> {
        let receiver = MenuEvent::receiver();
        if let Ok(event) = receiver.try_recv() {
            let id = event.id.0.as_str();
            if id == self.id_open {
                return Some(TrayAction::OpenManager);
            } else if id == self.id_spawn {
                return Some(TrayAction::SpawnPet);
            } else if id == self.id_toggle_visible {
                return Some(TrayAction::TogglePetsVisible);
            } else if id == self.id_pet_all {
                return Some(TrayAction::PetAll);
            } else if id == self.id_feed_all {
                return Some(TrayAction::FeedAll);
            } else if id == self.id_sleep_all {
                return Some(TrayAction::SleepAll);
            } else if id == self.id_pause {
                return Some(TrayAction::TogglePause);
            } else if id == self.id_quit {
                return Some(TrayAction::Quit);
            }
        }

        let icon_rx = TrayIconEvent::receiver();
        while let Ok(ev) = icon_rx.try_recv() {
            match ev {
                TrayIconEvent::Click {
                    button: MouseButton::Left,
                    button_state: MouseButtonState::Up,
                    ..
                }
                | TrayIconEvent::DoubleClick {
                    button: MouseButton::Left,
                    ..
                } => {
                    return Some(TrayAction::OpenManager);
                }
                _ => {}
            }
        }
        None
    }
}

impl Default for TrayController {
    fn default() -> Self {
        Self::new()
    }
}
