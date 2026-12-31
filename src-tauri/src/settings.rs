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
    /// Wie aufwendig die Engine zeichnet: 0 niedrig, 1 mittel, 2 hoch.
    pub quality: u32,
    /// Nebel und nasse Straßen in dieser Engine.
    pub weather: bool,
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
        Settings { language: String::new(), game_language: String::new(), folder: String::new(), fps: 16, frames: 60, double: false, engine: true, shadows: true, wide: true, quality: 2, weather: true, through: true, saving: false, brightness: 100, keys: BTreeMap::new(), volume: 100, smooth: true, modern_hud: true, modern_menus: true, fullscreen: false, pause: true, width: 0, height: 0 }
    }
}

impl Settings {
    pub fn load(folder: &Path) -> Settings {
        std::fs::read_to_string(folder.join(FILE)).ok().and_then(|t| serde_json::from_str::<Settings>(&t).ok()).unwrap_or_default().checked()
    }
    pub fn save(&self, folder: &Path) {
        let _ = std::fs::create_dir_all(folder);
        if let Ok(t) = serde_json::to_string_pretty(self) { let _ = std::fs::write(folder.join(FILE), t); }
    }
    pub fn checked(mut self) -> Settings {
        self.fps = self.fps.clamp(10, 30);
        if ![0, 30, 60, 120].contains(&self.frames) { self.frames = 60; }
        self.quality = self.quality.min(2);
        self.brightness = self.brightness.clamp(50, 200);
        self.volume = self.volume.min(100);
        self
    }
}
