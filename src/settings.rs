use std::path::PathBuf;

use serde::{Deserialize, Serialize};

/// Preferências que sobrevivem ao fechamento do app. Tudo é opcional: sem
/// arquivo (ou com JSON inválido) o app abre com os valores padrão.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// `system`, `light` ou `dark`.
    pub theme: String,
    /// Chaves das fontes ligadas; `None` significa todas.
    pub sources: Option<Vec<String>>,
    pub project: Option<String>,
    /// Chave de [`Period`](crate::Period).
    pub period: String,
    /// Largura e altura em pontos, como o egui informa.
    pub window: Option<[f32; 2]>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            theme: "system".to_string(),
            sources: None,
            project: None,
            period: "any".to_string(),
            window: None,
        }
    }
}

impl Settings {
    pub fn load() -> Self {
        let Some(path) = path() else {
            return Self::default();
        };
        let Ok(raw) = std::fs::read(&path) else {
            return Self::default();
        };
        serde_json::from_slice(&raw).unwrap_or_default()
    }

    pub fn save(&self) -> anyhow::Result<()> {
        let Some(path) = path() else {
            return Ok(());
        };
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        std::fs::write(&path, serde_json::to_vec_pretty(self)?)?;
        Ok(())
    }
}

fn path() -> Option<PathBuf> {
    let base = directories::BaseDirs::new()?;
    Some(base.data_dir().join("chathist").join("settings.json"))
}

#[cfg(test)]
mod tests {
    use super::Settings;

    #[test]
    fn round_trips_and_fills_missing_fields() {
        let settings = Settings {
            theme: "light".to_string(),
            sources: Some(vec!["claude".to_string(), "goose".to_string()]),
            project: Some("/tmp/projeto".to_string()),
            period: "week".to_string(),
            window: Some([1100.0, 700.0]),
        };
        let json = serde_json::to_string(&settings).unwrap();
        assert_eq!(serde_json::from_str::<Settings>(&json).unwrap(), settings);

        let partial = serde_json::from_str::<Settings>(r#"{"theme":"dark"}"#).unwrap();
        assert_eq!(partial.theme, "dark");
        assert_eq!(partial.period, "any");
        assert!(partial.sources.is_none());
        assert_eq!(partial.window, None);
    }
}
