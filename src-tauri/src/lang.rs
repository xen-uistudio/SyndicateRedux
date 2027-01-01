// SPDX-FileCopyrightText: 2026 Patrick Pohl
// SPDX-License-Identifier: GPL-3.0-only
//! Texte aus dem Programm: Deutsch steht im Code, Englisch hier. Die der Oberfläche stehen in ui/lang.js.

use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

static ENGLISH: AtomicBool = AtomicBool::new(false);

pub fn code() -> &'static str { if ENGLISH.load(Relaxed) { "en" } else { "de" } }

/// "de" oder "en"; alles andere: wie das System.
pub fn choose(code: &str) {
    ENGLISH.store(match code { "de" => false, "en" => true, _ => !system().starts_with("de") }, Relaxed);
}

#[cfg(windows)]
fn system() -> String {
    winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER).open_subkey("Control Panel\\International").and_then(|k| k.get_value("LocaleName")).unwrap_or_default()
}
#[cfg(not(windows))]
fn system() -> String {
    let set = std::env::var("LANG").unwrap_or_default();
    if !set.is_empty() { return set; }
    // aus dem Finder gestartete Programme haben kein LANG
    std::process::Command::new("defaults").args(["read", "-g", "AppleLocale"]).output().map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default()
}

pub fn tr(de: &'static str) -> &'static str {
    if !ENGLISH.load(Relaxed) { return de; }
    TEXTS.iter().find(|t| t.0 == de).map_or(de, |t| t.1)
}

const TEXTS: &[(&str, &str)] = &[
    ("Wähle den Ordner, in dem Syndicate Wars von GOG installiert ist.", "Choose the folder where Syndicate Wars from GOG is installed."),
    ("Hier liegt keine passende Fassung von Syndicate Wars.", "There is no supported version of Syndicate Wars here."),
    ("In diesem Ordner liegt keine passende Fassung von Syndicate Wars.", "This folder does not contain a supported version of Syndicate Wars."),
    ("Das CD-Abbild game.gog fehlt: Das Spiel läuft, aber ohne Musik.", "The CD image game.gog is missing: the game runs, but without music."),
    ("Ordner von Syndicate Wars wählen", "Choose the Syndicate Wars folder"),
    ("In den Ordner des Programms lässt sich nicht schreiben.", "The program's folder is not writable."),
    ("Der Umzug der Daten ist fehlgeschlagen:", "Moving the data failed:"),
    ("Das Kopieren der Spieldaten ist fehlgeschlagen:", "Copying the game data failed:"),
    ("Bitte warte, bis das Kopieren fertig ist.", "Please wait until copying has finished."),
    ("Bitte beende zuerst das Spiel.", "Please quit the game first."),
    ("Das Spiel läuft schon.", "The game is already running."),
    ("Das Spiel wurde unerwartet beendet. Näheres steht in", "The game ended unexpectedly. Details are in"),
];
