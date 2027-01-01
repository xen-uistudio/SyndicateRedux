// SPDX-FileCopyrightText: 2026 Patrick Pohl
// SPDX-License-Identifier: GPL-3.0-only
//! Einstellungen des Launchers, als JSON in unserem Datenordner.

use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, path::Path};

pub const FILE: &str = "einstellungen.json";

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Sprache der Oberfläche: "de" oder "en", leer wie das System.
    pub language: String,
    /// Sprache des Spiels wie in `Drives::language`; leer: passend zur Oberfläche.
    pub game_language: String,
    /// Ordner mit MAIN.EXE.
    pub folder: String,
    /// Die Spieldaten dort benutzen, wo sie liegen, statt sie zu uns zu kopieren.
    pub external: bool,
    /// Spielschritte je Sekunde: das Tempo des Spiels.
    pub fps: u32,
    /// Bilder je Sekunde im Einsatz; 0: eines je Spielschritt wie im Original.
    pub frames: u32,
    /// Einsatz in doppelter Auflösung malen.
    pub double: bool,
    /// Einsatz mit unserer Engine auf der Grafikkarte zeichnen statt mit den Zeichnern des Spiels.
    pub engine: bool,
    /// Schatten, dunklere Ecken und Licht von Lampen und Feuer in dieser Engine.
    pub shadows: bool,
    /// Der Einsatz füllt mit dieser Engine die ganze Breite des Fensters.
    pub wide: bool,
    /// Kantenglättung: Proben je Bildpunkt, 0, 2 oder 4.
    pub antialias: u32,
    /// Auflösung der Engine in Prozent des Fensters.
    pub resolution: u32,
    /// Wie fein die Engine Schatten und Spiegelungen zeichnet: 0 niedrig, 1 mittel, 2 hoch.
    pub quality: u32,
    /// Nebel in dieser Engine; bis 0.1.0 auch die nassen Straßen.
    pub weather: bool,
    /// Spiegelungen auf Straßen und Pfützen.
    pub wet: bool,
    /// Lichtschein und Kontrast mit mehr Farbtiefe.
    pub strong_light: bool,
    /// Kein Flimmern in der Ferne, weicher Rand der Karte.
    pub calm: bool,
    /// Bilder je Sekunde im Einsatz anzeigen.
    pub counter: bool,
    /// An allem, was zu den Zielen gehört, steht im Einsatz, was damit zu tun ist.
    pub hints: bool,
    /// Häuser vor Agenten und verfolgten Fahrzeugen scheinen in dieser Engine durch.
    pub through: bool,
    /// Auf der sparsamen Grafikkarte zeichnen statt auf der schnellen; gilt ab dem nächsten Start.
    pub saving: bool,
    /// Helligkeit in Prozent.
    pub brightness: u32,
    /// Geänderte Tasten: Aktion und Taste, wie die Oberfläche sie nennt.
    pub keys: BTreeMap<String, String>,
    /// Prozent.
    pub volume: u32,
    pub smooth: bool,
    /// Anzeige im Einsatz neu gezeichnet statt der alten.
    pub modern_hud: bool,
    /// Menüs, Auftragskarte und Pause zeichnet der Launcher scharf neu.
    pub modern_menus: bool,
    pub fullscreen: bool,
    /// Anhalten, wenn das Fenster nicht vorn ist.
    pub pause: bool,
    pub width: u32,
    pub height: u32,
}

impl Default for Settings {
    fn default() -> Self {
        Settings { language: String::new(), game_language: String::new(), folder: String::new(), external: false, fps: 16, frames: 60, double: false, engine: true, shadows: true, wide: true, antialias: 4, resolution: 100, quality: 2, weather: true, wet: true, strong_light: true, calm: true, counter: false, hints: true, through: true, saving: false, brightness: 100, keys: BTreeMap::new(), volume: 100, smooth: true, modern_hud: true, modern_menus: true, fullscreen: false, pause: true, width: 0, height: 0 }
    }
}

impl Settings {
    pub fn load(folder: &Path) -> Settings {
        std::fs::read_to_string(folder.join(FILE)).ok().and_then(|t| Self::parse(&t)).unwrap_or_default().checked()
    }
    fn parse(text: &str) -> Option<Settings> {
        let old: serde_json::Value = serde_json::from_str(text).ok()?;
        let mut s: Settings = serde_json::from_str(text).ok()?;
        // Bis 0.1.0 steckte beides in einer gemeinsamen Einstellung
        if old.get("wet").is_none() { s.wet = s.weather; }
        if old.get("antialias").is_none() { s.antialias = s.quality.min(2) * 2; if s.quality == 0 { s.resolution = 70; } }
        Some(s)
    }
    pub fn save(&self, folder: &Path) {
        let _ = std::fs::create_dir_all(folder);
        if let Ok(t) = serde_json::to_string_pretty(self) { let _ = std::fs::write(folder.join(FILE), t); }
    }
    pub fn checked(mut self) -> Settings {
        self.fps = self.fps.clamp(10, 30);
        if ![0, 30, 60, 120].contains(&self.frames) { self.frames = 60; }
        self.quality = self.quality.min(2);
        if ![0, 2, 4].contains(&self.antialias) { self.antialias = 4; }
        self.resolution = self.resolution.clamp(50, 100);
        self.brightness = self.brightness.clamp(50, 200);
        self.volume = self.volume.min(100);
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_old_settings() {
        let s = Settings::parse(r#"{"quality":0,"weather":false,"frames":120}"#).unwrap();
        assert_eq!((s.antialias, s.resolution, s.wet, s.weather, s.frames), (0, 70, false, false, 120));
        let s = Settings::parse(r#"{"quality":0,"antialias":2,"resolution":90,"weather":false,"wet":true}"#).unwrap();
        assert_eq!((s.antialias, s.resolution, s.wet), (2, 90, true));
    }
}
