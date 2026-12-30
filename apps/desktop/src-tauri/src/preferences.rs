//! Only non-content UI preferences may be stored outside the encrypted vault.
use crate::session::{Reply, idle_duration};
use serde::{Deserialize, Serialize};
use std::{fs, io::Read, path::Path};
use tempfile::NamedTempFile;

#[derive(Clone, Copy, Deserialize, Serialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Theme {
    #[default]
    System,
    Light,
    Dark,
}
#[derive(Clone, Copy, Deserialize, Serialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    #[default]
    En,
    Ar,
}
#[derive(Clone, Copy, Deserialize, Serialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Interaction {
    #[default]
    Assisted,
    Passive,
}
#[derive(Clone, Copy, Deserialize, Serialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum SearchKey {
    #[default]
    K,
    J,
    F,
}

#[derive(Clone, Copy, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Preferences {
    theme: Theme,
    language: Language,
    pub minutes: u8,
    interaction: Interaction,
    search_key: SearchKey,
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            theme: Theme::default(),
            language: Language::default(),
            minutes: 10,
            interaction: Interaction::default(),
            search_key: SearchKey::default(),
        }
    }
}

const NAME: &str = "appearance.json";

pub fn read(dir: &Path) -> Option<Preferences> {
    let path = dir.join(NAME);
    let meta = path.symlink_metadata().ok()?;
    if !meta.is_file() || meta.len() > 4096 {
        return None;
    }
    let prefs: Preferences = serde_json::from_reader(fs::File::open(path).ok()?.take(4096)).ok()?;
    idle_duration(prefs.minutes).ok()?;
    Some(prefs)
}

pub fn save(dir: &Path, prefs: Preferences) -> Reply<()> {
    idle_duration(prefs.minutes)?;
    let mut builder = fs::DirBuilder::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        builder.mode(0o700);
    }
    builder
        .recursive(true)
        .create(dir)
        .map_err(|_| "settings")?;
    if !dir.symlink_metadata().is_ok_and(|m| m.is_dir()) {
        return Err("settings");
    }
    let mut temp = NamedTempFile::new_in(dir).map_err(|_| "settings")?;
    serde_json::to_writer(&mut temp, &prefs).map_err(|_| "settings")?;
    temp.persist(dir.join(NAME)).map_err(|_| "settings")?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_valid_display_preferences_round_trip() {
        let root = tempfile::tempdir().unwrap();
        let dir = root.path();
        let mut prefs = Preferences::default();
        save(dir, prefs).unwrap();
        assert_eq!(read(dir).unwrap().minutes, 10);
        prefs.minutes = 0;
        assert!(save(dir, prefs).is_err());
        fs::write(dir.join(NAME), "{}").unwrap();
        assert!(read(dir).is_none());
        let mut input = serde_json::to_value(prefs).unwrap();
        input["passphrase"] = "private".into();
        assert!(serde_json::from_value::<Preferences>(input).is_err());
    }
}
