//! Configuration model, TOML/settings parsing, and clamping for `viper_rusty_anchor_band`.

use crate::data::RUSTY_ANCHOR_POI;

pub const MIN_BAND_SIZE: u8 = 1;
pub const MAX_BAND_SIZE: u8 = 4;
pub const MIN_SPAWN_RADIUS: f32 = 15.0;
pub const MAX_SPAWN_RADIUS: f32 = 120.0;
pub const MIN_HYSTERESIS_M: f32 = 10.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ModConfig {
    pub enabled: bool,
    pub band_size: u8,
    pub emitter_enabled: bool,
    pub emitter_volume: u8,
    pub station_index: u16,
    pub spawn_props: bool,
    pub spawn_radius: f32,
    pub despawn_radius: f32,
    pub custom_stage: bool,
    pub stage_pos: [f32; 3],
    pub stage_heading: f32,
    pub notifications: bool,
}

impl Default for ModConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            band_size: 3,
            emitter_enabled: true,
            emitter_volume: 75,
            station_index: 0,
            spawn_props: true,
            spawn_radius: 45.0,
            despawn_radius: 65.0,
            custom_stage: false,
            stage_pos: RUSTY_ANCHOR_POI,
            stage_heading: 0.0,
            notifications: true,
        }
    }
}

impl ModConfig {
    /// Clamps all numeric fields to safe ranges and enforces spawn/despawn hysteresis.
    pub fn normalize(&mut self) {
        self.band_size = self.band_size.clamp(MIN_BAND_SIZE, MAX_BAND_SIZE);
        self.emitter_volume = self.emitter_volume.min(100);
        self.spawn_radius = if self.spawn_radius.is_finite() {
            self.spawn_radius.clamp(MIN_SPAWN_RADIUS, MAX_SPAWN_RADIUS)
        } else {
            45.0
        };
        let min_despawn = self.spawn_radius + MIN_HYSTERESIS_M;
        self.despawn_radius = if self.despawn_radius.is_finite() {
            self.despawn_radius.clamp(min_despawn, MAX_SPAWN_RADIUS + 40.0)
        } else {
            min_despawn.max(65.0)
        };
        if !self.stage_pos.iter().all(|v| v.is_finite()) {
            self.stage_pos = RUSTY_ANCHOR_POI;
            self.custom_stage = false;
        }
        if !self.stage_heading.is_finite() {
            self.stage_heading = 0.0;
        }
    }

    /// Returns emitter volume normalized to `0.0..=1.0`.
    pub fn emitter_volume_norm(&self) -> f32 {
        (self.emitter_volume.min(100) as f32) / 100.0
    }

    /// Applies key/value string lookups from `viper.toml` / `mods/<mod>.toml`.
    pub fn apply_lookup<'a>(&mut self, mut get: impl FnMut(&str) -> Option<&'a str>) {
        if let Some(v) = get("enabled").and_then(parse_bool) {
            self.enabled = v;
        }
        if let Some(v) = get("band_size").and_then(|s| s.trim().parse::<u8>().ok()) {
            self.band_size = v;
        }
        if let Some(v) = get("emitter_enabled").and_then(parse_bool) {
            self.emitter_enabled = v;
        }
        if let Some(v) = get("emitter_volume").and_then(|s| s.trim().parse::<u8>().ok()) {
            self.emitter_volume = v;
        }
        if let Some(v) = get("station_index").and_then(|s| s.trim().parse::<u16>().ok()) {
            self.station_index = v;
        }
        if let Some(v) = get("spawn_props").and_then(parse_bool) {
            self.spawn_props = v;
        }
        if let Some(v) = get("spawn_radius").and_then(|s| s.trim().parse::<f32>().ok()) {
            self.spawn_radius = v;
        }
        if let Some(v) = get("despawn_radius").and_then(|s| s.trim().parse::<f32>().ok()) {
            self.despawn_radius = v;
        }
        if let Some(v) = get("custom_stage").and_then(parse_bool) {
            self.custom_stage = v;
        }
        if let Some(v) = get("stage_x").and_then(|s| s.trim().parse::<f32>().ok()) {
            self.stage_pos[0] = v;
        }
        if let Some(v) = get("stage_y").and_then(|s| s.trim().parse::<f32>().ok()) {
            self.stage_pos[1] = v;
        }
        if let Some(v) = get("stage_z").and_then(|s| s.trim().parse::<f32>().ok()) {
            self.stage_pos[2] = v;
        }
        if let Some(v) = get("stage_heading").and_then(|s| s.trim().parse::<f32>().ok()) {
            self.stage_heading = v;
        }
        if let Some(v) = get("notifications").and_then(parse_bool) {
            self.notifications = v;
        }
        self.normalize();
    }
}

pub fn parse_bool(s: &str) -> Option<bool> {
    match s.trim() {
        "true" | "1" | "yes" | "on" | "TRUE" | "True" => Some(true),
        "false" | "0" | "no" | "off" | "FALSE" | "False" => Some(false),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_config_is_normalized() {
        let mut cfg = ModConfig::default();
        let before = cfg;
        cfg.normalize();
        assert_eq!(cfg, before);
        assert!((cfg.emitter_volume_norm() - 0.75).abs() < 1e-6);
    }

    #[test]
    fn normalize_clamps_bounds_and_hysteresis() {
        let mut cfg = ModConfig {
            band_size: 99,
            emitter_volume: 150,
            spawn_radius: 50.0,
            despawn_radius: 40.0, // invalid: less than spawn_radius
            stage_heading: f32::NAN,
            ..ModConfig::default()
        };
        cfg.normalize();
        assert_eq!(cfg.band_size, MAX_BAND_SIZE);
        assert_eq!(cfg.emitter_volume, 100);
        assert_eq!(cfg.spawn_radius, 50.0);
        assert!(cfg.despawn_radius >= cfg.spawn_radius + MIN_HYSTERESIS_M);
        assert_eq!(cfg.stage_heading, 0.0);
    }

    #[test]
    fn apply_lookup_parses_all_fields() {
        let mut cfg = ModConfig::default();
        cfg.apply_lookup(|k| match k {
            "enabled" => Some("false"),
            "band_size" => Some("4"),
            "emitter_enabled" => Some("true"),
            "emitter_volume" => Some("60"),
            "station_index" => Some("3"),
            "spawn_props" => Some("false"),
            "spawn_radius" => Some("35"),
            "despawn_radius" => Some("55"),
            "custom_stage" => Some("true"),
            "stage_x" => Some("-2245.5"),
            "stage_y" => Some("-5272.0"),
            "stage_z" => Some("4.2"),
            "stage_heading" => Some("1.57"),
            "notifications" => Some("off"),
            _ => None,
        });
        assert!(!cfg.enabled);
        assert_eq!(cfg.band_size, 4);
        assert!(cfg.emitter_enabled);
        assert_eq!(cfg.emitter_volume, 60);
        assert_eq!(cfg.station_index, 3);
        assert!(!cfg.spawn_props);
        assert_eq!(cfg.spawn_radius, 35.0);
        assert_eq!(cfg.despawn_radius, 55.0);
        assert!(cfg.custom_stage);
        assert_eq!(cfg.stage_pos, [-2245.5, -5272.0, 4.2]);
        assert!((cfg.stage_heading - 1.57).abs() < 1e-4);
        assert!(!cfg.notifications);
    }
}
