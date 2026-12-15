use std::path::{Path, PathBuf};

/// Story mode: Rodeoo talks, the Backteller narrates, and losing by checkmate
/// plays the sword cinematic. Free Play: just the board, no voices, no gate.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum GameMode {
    #[default]
    Story,
    FreePlay,
}

impl GameMode {
    pub fn as_str(self) -> &'static str {
        match self {
            GameMode::Story => "story",
            GameMode::FreePlay => "free",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "story" => Some(GameMode::Story),
            "free" | "freeplay" | "free_play" => Some(GameMode::FreePlay),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct GuiConfig {
    pub mode: GameMode,
    pub rodeo_dialogue: bool,
    pub backteller: bool,
    pub animations: bool,
    pub effects: bool,
    pub dialogue_speed: f32,
    pub dialogue_cooldown: f32,
    pub time_minutes: u32,
    pub increment_seconds: u32,
}

impl Default for GuiConfig {
    fn default() -> Self {
        Self {
            mode: GameMode::Story,
            rodeo_dialogue: true,
            backteller: true,
            animations: true,
            effects: true,
            dialogue_speed: 38.0,
            dialogue_cooldown: 4.0,
            time_minutes: 5,
            increment_seconds: 3,
        }
    }
}

impl GuiConfig {
    pub fn load() -> Self {
        Self::load_from(&Self::path()).unwrap_or_default()
    }

    pub fn save(&self) {
        let _ = self.save_to(&Self::path());
    }

    pub fn load_from(path: &Path) -> Option<Self> {
        let text = std::fs::read_to_string(path).ok()?;
        let mut config = Self::default();
        for line in text.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let Some((key, value)) = line.split_once('=') else {
                continue;
            };
            let key = key.trim();
            let value = value.trim();
            match key {
                "mode" => {
                    if let Some(mode) = GameMode::parse(value) {
                        config.mode = mode;
                    }
                }
                "rodeo_dialogue" => config.rodeo_dialogue = parse_bool(value),
                "backteller" => config.backteller = parse_bool(value),
                "animations" => config.animations = parse_bool(value),
                "effects" => config.effects = parse_bool(value),
                "dialogue_speed" => {
                    if let Ok(speed) = value.parse::<f32>() {
                        config.dialogue_speed = speed.clamp(8.0, 120.0);
                    }
                }
                "dialogue_cooldown" => {
                    if let Ok(cooldown) = value.parse::<f32>() {
                        config.dialogue_cooldown = cooldown.clamp(0.0, 30.0);
                    }
                }
                "time_minutes" => {
                    if let Ok(minutes) = value.parse::<u32>() {
                        config.time_minutes = minutes.clamp(1, 120);
                    }
                }
                "increment_seconds" => {
                    if let Ok(seconds) = value.parse::<u32>() {
                        config.increment_seconds = seconds.min(60);
                    }
                }
                _ => {}
            }
        }
        Some(config)
    }

    pub fn save_to(&self, path: &Path) -> std::io::Result<()> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let text = format!(
            "# Rodeoo GUI settings\n\
             mode={}\n\
             rodeo_dialogue={}\n\
             backteller={}\n\
             animations={}\n\
             effects={}\n\
             dialogue_speed={:.1}\n\
             dialogue_cooldown={:.1}\n\
             time_minutes={}\n\
             increment_seconds={}\n",
            self.mode.as_str(),
            self.rodeo_dialogue,
            self.backteller,
            self.animations,
            self.effects,
            self.dialogue_speed,
            self.dialogue_cooldown,
            self.time_minutes,
            self.increment_seconds,
        );
        std::fs::write(path, text)
    }

    pub fn path() -> PathBuf {
        config_root().join("rodeo").join("gui.conf")
    }
}

fn parse_bool(value: &str) -> bool {
    matches!(
        value.trim().to_ascii_lowercase().as_str(),
        "1" | "true" | "yes" | "on"
    )
}

fn config_root() -> PathBuf {
    if let Some(dir) = std::env::var_os("XDG_CONFIG_HOME") {
        return PathBuf::from(dir);
    }
    if cfg!(target_os = "windows") {
        if let Some(dir) = std::env::var_os("APPDATA") {
            return PathBuf::from(dir);
        }
    }
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
        .join(".config")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn config_round_trip() {
        let path = std::env::temp_dir().join(format!(
            "rodeo-gui-config-{}-{}.conf",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let config = GuiConfig {
            mode: GameMode::FreePlay,
            rodeo_dialogue: false,
            backteller: true,
            animations: false,
            effects: true,
            dialogue_speed: 55.0,
            dialogue_cooldown: 7.5,
            time_minutes: 12,
            increment_seconds: 8,
        };
        config.save_to(&path).expect("save config");
        let loaded = GuiConfig::load_from(&path).expect("load config");
        assert_eq!(loaded, config);
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn malformed_config_falls_back_to_defaults() {
        let path = std::env::temp_dir().join(format!(
            "rodeo-gui-config-bad-{}-{}.conf",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::write(&path, "dialogue_speed=wat\nrodeo_dialogue=no\n").unwrap();
        let loaded = GuiConfig::load_from(&path).expect("load config");
        assert!(!loaded.rodeo_dialogue);
        assert_eq!(loaded.dialogue_speed, GuiConfig::default().dialogue_speed);
        let _ = std::fs::remove_file(path);
    }
}
