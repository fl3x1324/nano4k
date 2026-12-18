use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::error::AppResult;
use crate::gemini::catalog::DEFAULT_MODEL;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    /// Where images are written. `None` = `<Pictures>/nano4k`.
    pub output_dir: Option<String>,
    pub default_model: String,
    pub default_size: String,
    pub default_aspect_ratio: String,
    /// `png` (lossless, large at 8K) or `jpeg`.
    pub output_format: String,
    /// `custom` (app-drawn title bar) or `system` (native decorations).
    pub title_bar: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            output_dir: None,
            default_model: DEFAULT_MODEL.into(),
            default_size: "4K".into(),
            default_aspect_ratio: "16:9".into(),
            output_format: "png".into(),
            title_bar: "custom".into(),
        }
    }
}

impl Settings {
    pub fn custom_title_bar(&self) -> bool {
        self.title_bar != "system"
    }

    /// Missing or corrupt file → defaults (never block startup on settings).
    pub fn load(path: &Path) -> Self {
        std::fs::read_to_string(path)
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    pub fn save(&self, path: &Path) -> AppResult<()> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let tmp = path.with_extension("json.tmp");
        std::fs::write(
            &tmp,
            serde_json::to_vec_pretty(self).expect("settings serialize"),
        )?;
        std::fs::rename(tmp, path)?;
        Ok(())
    }

    pub fn resolved_output_dir(&self) -> PathBuf {
        match self
            .output_dir
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            Some(d) => PathBuf::from(d),
            None => default_output_dir(),
        }
    }
}

pub fn default_output_dir() -> PathBuf {
    dirs::picture_dir()
        .or_else(dirs::home_dir)
        .unwrap_or_else(std::env::temp_dir)
        .join("nano4k")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_are_pro_4k() {
        let s = Settings::default();
        assert_eq!(s.default_model, "gemini-3-pro-image");
        assert_eq!(s.default_size, "4K");
        assert!(s.custom_title_bar());
    }

    #[test]
    fn title_bar_setting() {
        let s = Settings {
            title_bar: "system".into(),
            ..Default::default()
        };
        assert!(!s.custom_title_bar());
        // older settings files without the field get the custom bar
        let s: Settings = serde_json::from_str(r#"{"defaultSize":"2K"}"#).unwrap();
        assert!(s.custom_title_bar());
    }

    #[test]
    fn roundtrip_and_corrupt_file() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("cfg/settings.json");
        assert_eq!(Settings::load(&p), Settings::default());
        let s = Settings {
            output_dir: Some("/x".into()),
            ..Default::default()
        };
        s.save(&p).unwrap();
        assert_eq!(Settings::load(&p), s);
        std::fs::write(&p, "{not json").unwrap();
        assert_eq!(Settings::load(&p), Settings::default());
        // partial file fills in defaults
        std::fs::write(&p, r#"{"defaultSize":"2K"}"#).unwrap();
        let s = Settings::load(&p);
        assert_eq!(
            (s.default_size.as_str(), s.default_model.as_str()),
            ("2K", "gemini-3-pro-image")
        );
    }

    #[test]
    fn output_dir_resolution() {
        let s = Settings {
            output_dir: Some("  ".into()),
            ..Default::default()
        };
        assert!(s.resolved_output_dir().ends_with("nano4k"));
        let s = Settings {
            output_dir: Some("/data/out".into()),
            ..Default::default()
        };
        assert_eq!(s.resolved_output_dir(), PathBuf::from("/data/out"));
    }
}
