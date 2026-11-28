//! Reglas de automatizacion, ajustes y su persistencia en %APPDATA%.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

fn default_true() -> bool {
    true
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Rule {
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default)]
    pub process: String,
    /// `true` = el plan se aplica cuando el proceso esta abierto.
    #[serde(default = "default_true")]
    pub when_present: bool,
    #[serde(default)]
    pub plan: String,
}

impl Rule {
    pub fn empty(plan: String) -> Self {
        Self {
            enabled: true,
            process: String::new(),
            when_present: true,
            plan,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Config {
    #[serde(default)]
    pub rules: Vec<Rule>,
    /// Plan que se aplica cuando ninguna regla coincide.
    #[serde(default)]
    pub default_plan: Option<String>,
    #[serde(default)]
    pub start_with_windows: bool,
    /// Por defecto el boton de cerrar deja la app en la bandeja.
    #[serde(default = "default_true")]
    pub close_to_tray: bool,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            rules: Vec::new(),
            default_plan: None,
            start_with_windows: false,
            close_to_tray: true,
        }
    }
}

impl Config {
    pub fn path() -> Option<PathBuf> {
        let base = std::env::var_os("APPDATA")?;
        Some(
            PathBuf::from(base)
                .join("EnergySwitcher")
                .join("config.json"),
        )
    }

    pub fn load() -> Self {
        Self::path()
            .and_then(|p| std::fs::read_to_string(p).ok())
            .and_then(|raw| serde_json::from_str(&raw).ok())
            .unwrap_or_default()
    }

    pub fn save(&self) {
        let Some(path) = Self::path() else { return };
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        if let Ok(raw) = serde_json::to_string_pretty(self) {
            let _ = std::fs::write(path, raw);
        }
    }
}
