use log::warn;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

pub const SCHEMA_VERSION: u32 = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum UnitSystem {
    Metric,
    Imperial,
    Mixed,
}

impl std::fmt::Display for UnitSystem {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let name = match self {
            UnitSystem::Metric => "metric",
            UnitSystem::Imperial => "imperial",
            UnitSystem::Mixed => "mixed",
        };
        f.write_str(name)
    }
}

impl std::str::FromStr for UnitSystem {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.trim().to_lowercase().as_str() {
            "metric" | "si" => Ok(UnitSystem::Metric),
            "imperial" | "us" | "uk" => Ok(UnitSystem::Imperial),
            "mixed" | "both" => Ok(UnitSystem::Mixed),
            other => Err(format!(
                "units system is metric, imperial or mixed, not {other}"
            )),
        }
    }
}

pub const MIN_PRECISION: u32 = 2;
pub const MAX_PRECISION: u32 = 17;
pub const MIN_KEEP_FILES: u32 = 1;
pub const MAX_KEEP_FILES: u32 = 10;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Settings {
    pub units_system: UnitSystem,
    pub precision: u32,
    #[serde(default = "default_keep_files")]
    pub keep_files: u32,
}

fn default_keep_files() -> u32 {
    crate::log::RETENTION_DAYS
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            units_system: UnitSystem::Metric,
            precision: 10,
            keep_files: default_keep_files(),
        }
    }
}

impl Settings {
    fn check(&self) -> Result<(), String> {
        if !(MIN_PRECISION..=MAX_PRECISION).contains(&self.precision) {
            return Err(format!(
                "precision is {MIN_PRECISION} to {MAX_PRECISION}, not {}",
                self.precision
            ));
        }
        if !(MIN_KEEP_FILES..=MAX_KEEP_FILES).contains(&self.keep_files) {
            return Err(format!(
                "keep_files is {MIN_KEEP_FILES} to {MAX_KEEP_FILES}, not {}",
                self.keep_files
            ));
        }
        Ok(())
    }

    fn parse(text: &str) -> Result<Settings, String> {
        let s: Settings = toml::from_str(text).map_err(|e| e.to_string())?;
        s.check()?;
        Ok(s)
    }

    pub fn keys() -> Vec<String> {
        vec![
            "units_system".to_string(),
            "precision".to_string(),
            "keep_files".to_string(),
        ]
    }

    pub fn precisions() -> &'static [u32] {
        crate::engine::PRECISION_CHOICES
    }
    pub fn get(&self, key: &str) -> Result<String, String> {
        match key {
            "units_system" => Ok(self.units_system.to_string()),
            "precision" => Ok(self.precision.to_string()),
            "keep_files" => Ok(self.keep_files.to_string()),
            other => Err(format!(
                "no setting {other}: known settings are {}",
                Settings::keys().join(", ")
            )),
        }
    }

    pub fn set(&mut self, key: &str, value: &str) -> Result<(), String> {
        match key {
            "units_system" => self.units_system = value.parse()?,
            "precision" => {
                let n: u32 = value
                    .trim()
                    .parse()
                    .map_err(|_| format!("precision is a whole number, not {value}"))?;
                self.precision = n;
            }
            "keep_files" => {
                let n: u32 = value
                    .trim()
                    .parse()
                    .map_err(|_| format!("keep_files is a whole number, not {value}"))?;
                self.keep_files = n;
            }
            other => {
                return Err(format!(
                    "no setting {other}: known settings are {}",
                    Settings::keys().join(", ")
                ));
            }
        }
        self.check()
    }

    pub fn to_toml(&self) -> Result<String, String> {
        toml::to_string(self).map_err(|e| e.to_string())
    }
}

pub fn data_dir() -> PathBuf {
    crate::log::data_dir()
}

pub fn store_path() -> PathBuf {
    data_dir().join("settings.toml")
}

fn seed_path() -> PathBuf {
    data_dir().join("config.toml")
}

fn seeded() -> PathBuf {
    data_dir().join("config.toml.seeded")
}

pub fn load() -> Settings {
    let store = store_path();
    if let Ok(text) = std::fs::read_to_string(&store) {
        return match Settings::parse(&text) {
            Ok(s) => s,
            Err(e) => {
                warn!(
                    "settings {} are unreadable, using defaults: {e}",
                    store.display()
                );
                Settings::default()
            }
        };
    }
    migrate()
}

fn migrate() -> Settings {
    let seed = seed_path();
    let done = seeded();
    if done.exists() {
        return Settings::default();
    }
    let settings = match std::fs::read_to_string(&seed) {
        Ok(text) => match Settings::parse(&text) {
            Ok(s) => {
                log::info!("seeded settings from {}", seed.display());
                s
            }
            Err(e) => {
                warn!(
                    "{} was not usable settings, starting from defaults: {e}",
                    seed.display()
                );
                Settings::default()
            }
        },
        Err(_) => Settings::default(),
    };
    save(&settings).ok();
    if let Err(e) = std::fs::write(
        &done,
        format!("calcbench settings schema {SCHEMA_VERSION}\n"),
    ) {
        warn!("could not record the seed migration: {e}");
    }
    settings
}

pub fn save(settings: &Settings) -> Result<(), String> {
    settings.check()?;
    let path = store_path();
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
    }
    std::fs::write(&path, settings.to_toml()?).map_err(|e| format!("{}: {e}", path.display()))
}

pub fn export(from: &Path, to: &Path) -> Result<String, String> {
    let text = if from == Path::new("-") {
        load().to_toml()?
    } else {
        std::fs::read_to_string(from).map_err(|e| format!("{}: {e}", from.display()))?
    };
    Settings::parse(&text)?;
    if let Some(parent) = to.parent().filter(|p| !p.as_os_str().is_empty()) {
        std::fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
    }
    std::fs::write(to, text).map_err(|e| format!("{}: {e}", to.display()))?;
    Ok(format!("wrote settings to {}", to.display()))
}

pub fn import(from: &Path) -> Result<Settings, String> {
    let text = std::fs::read_to_string(from).map_err(|e| format!("{}: {e}", from.display()))?;
    let settings = Settings::parse(&text)?;
    save(&settings)?;
    Ok(settings)
}
