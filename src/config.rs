use std::fs;
use std::path::{Path, PathBuf};

use directories::ProjectDirs;
use serde::{Deserialize, Serialize};

use crate::assets::{AccessoryId, SpeciesId};

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct PhysicsConfig {
    pub gravity: f32,
    pub walk_speed: f32,
    pub jump_height: f32,
    pub hunger_frequency: f32,
    pub playfulness: f32,
    pub idle_snooze_timer: f32,
    pub scale: f32,
    pub snap_to_taskbar: bool,
    pub walk_on_window_ledges: bool,
    pub allow_grab_and_toss: bool,
    #[serde(default = "default_true")]
    pub chase_and_grab_cursor: bool,
    pub screen_edge_clamping: bool,
    pub dpi_auto_detect: bool,
}

impl Default for PhysicsConfig {
    fn default() -> Self {
        Self {
            gravity: 980.0,
            walk_speed: 68.0,
            jump_height: 260.0,
            hunger_frequency: 0.45,
            playfulness: 0.55,
            idle_snooze_timer: 22.0,
            scale: 2.0,
            snap_to_taskbar: true,
            walk_on_window_ledges: false,
            allow_grab_and_toss: true,
            chase_and_grab_cursor: true,
            screen_edge_clamping: true,
            dpi_auto_detect: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum MonitorSelection {
    #[default]
    Primary,
    All,
    Named(String),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct SystemConfig {
    pub autostart: bool,
    pub close_to_tray: bool,
    pub always_on_top: bool,
    pub multi_pet_mode: bool,
    pub monitor_selection: MonitorSelection,
}

impl Default for SystemConfig {
    fn default() -> Self {
        Self {
            autostart: false,
            close_to_tray: true,
            always_on_top: true,
            multi_pet_mode: false,
            monitor_selection: MonitorSelection::Primary,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SavedPetEntry {
    pub name: String,
    pub species: SpeciesId,
    pub skin_id: String,
    #[serde(default)]
    pub accessory: AccessoryId,
}

impl Default for SavedPetEntry {
    fn default() -> Self {
        Self {
            name: "Bunny".to_string(),
            species: SpeciesId::Bunny,
            skin_id: "classic_white".to_string(),
            accessory: AccessoryId::None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AppConfig {
    pub schema_version: u32,
    pub physics: PhysicsConfig,
    pub system: SystemConfig,
    pub pets: Vec<SavedPetEntry>,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            schema_version: 1,
            physics: PhysicsConfig::default(),
            system: SystemConfig::default(),
            pets: vec![SavedPetEntry::default()],
        }
    }
}

impl AppConfig {
    pub fn project_dirs() -> Option<ProjectDirs> {
        ProjectDirs::from("io", "pawsel", "Pawsel")
    }

    pub fn default_config_path() -> PathBuf {
        Self::project_dirs()
            .map(|d| d.config_dir().join("config.json"))
            .unwrap_or_else(|| PathBuf::from("pawsel_config.json"))
    }

    pub fn default_custom_assets_dir() -> PathBuf {
        Self::project_dirs()
            .map(|d| d.data_local_dir().join("Assets").join("Custom"))
            .unwrap_or_else(|| PathBuf::from("Assets").join("Custom"))
    }

    pub fn load_or_default(path: &Path) -> Self {
        match fs::read_to_string(path) {
            Ok(raw) => match serde_json::from_str::<AppConfig>(&raw) {
                Ok(mut cfg) => {
                    cfg.sanitize();
                    cfg
                }
                Err(err) => {
                    log::warn!(
                        "Corrupt config at {}: {err}. Falling back to defaults.",
                        path.display()
                    );
                    Self::default()
                }
            },
            Err(_) => Self::default(),
        }
    }

    pub fn save(&self, path: &Path) -> Result<(), String> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("Failed to create config directory: {e}"))?;
        }
        let json = serde_json::to_string_pretty(self)
            .map_err(|e| format!("Failed to serialize config: {e}"))?;
        let tmp = path.with_extension("json.tmp");
        fs::write(&tmp, &json).map_err(|e| format!("Failed to write temp config: {e}"))?;
        fs::rename(&tmp, path).map_err(|e| format!("Failed to replace config file: {e}"))?;
        Ok(())
    }

    pub fn sanitize(&mut self) {
        self.physics.gravity = self.physics.gravity.clamp(100.0, 3000.0);
        self.physics.walk_speed = self.physics.walk_speed.clamp(10.0, 320.0);
        self.physics.jump_height = self.physics.jump_height.clamp(60.0, 800.0);
        self.physics.hunger_frequency = self.physics.hunger_frequency.clamp(0.05, 1.0);
        self.physics.playfulness = self.physics.playfulness.clamp(0.05, 1.0);
        self.physics.idle_snooze_timer = self.physics.idle_snooze_timer.clamp(4.0, 120.0);
        self.physics.scale = self.physics.scale.clamp(1.0, 4.0);
        if self.pets.is_empty() {
            self.pets.push(SavedPetEntry::default());
        }
    }
}
