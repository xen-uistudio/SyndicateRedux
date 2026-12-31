// SPDX-FileCopyrightText: 2026 Patrick Pohl
// SPDX-License-Identifier: GPL-3.0-only
//! Sucht die Installation des Spiels. Gelesen wird sie, wo sie liegt; kopiert wird nichts.

use std::path::{Path, PathBuf};
use swcore::game;

/// Liegt hier das Programm, das wir kennen?
pub fn is_game(folder: &Path) -> bool {
    file(folder, "MAIN.EXE").and_then(|p| p.metadata().ok()).is_some_and(|m| m.len() == game::SIZE as u64) && file(folder, "DATA").is_some()
}

/// Eintrag eines Ordners ohne Rücksicht auf Groß und Klein.
fn file(folder: &Path, name: &str) -> Option<PathBuf> {
    folder.read_dir().ok()?.flatten().find(|e| e.file_name().eq_ignore_ascii_case(name)).map(|e| e.path())
}

/// Sucht den Spielordner in einem gewählten Ordner; am Mac liegt er tief im Programmpaket.
pub fn inside(folder: &Path) -> Option<PathBuf> {
    let mut level = vec![folder.to_path_buf()];
    let mut left = 3000;
    for _ in 0..8 {
        if let Some(p) = level.iter().find(|p| is_game(p)) { return Some(p.clone()); }
        left -= level.len().min(left);
        if left == 0 { break; }
        level = level.iter().filter_map(|p| p.read_dir().ok()).flatten().flatten().filter(|e| e.file_type().is_ok_and(|t| t.is_dir())).map(|e| e.path()).collect();
    }
    None
}

/// Ein Film oder Bild aus den Menüs des Spiels, etwa `WEP-00.FLI`.
pub fn film(folder: &Path, name: &str) -> Option<Vec<u8>> {
    [&["DATA", "EQUIP"], &["QDATA", "EQUIP"]].into_iter().find_map(|way| std::fs::read(file(&way.iter().try_fold(folder.to_path_buf(), |p, n| file(&p, n))?, name)?).ok())
}

/// Das CD-Abbild neben dem Spiel oder im Ordner darüber.
pub fn disc(folder: &Path) -> Option<PathBuf> {
    [Some(folder), folder.parent()].into_iter().flatten().find_map(|d| file(d, "game.gog").filter(|p| p.is_file()))
}

/// Die üblichen Orte.
pub fn installed() -> Option<PathBuf> {
    let beside = std::env::current_exe().ok().and_then(|p| Some(p.parent()?.join("game_files")));
    places().into_iter().chain(beside).filter(|p| p.is_dir()).find_map(|p| inside(&p))
}

#[cfg(windows)]
fn places() -> Vec<PathBuf> {
    use winreg::{enums::HKEY_LOCAL_MACHINE, RegKey};
    let noted = ["SOFTWARE\\WOW6432Node\\GOG.com\\Games\\1207659193", "SOFTWARE\\GOG.com\\Games\\1207659193"].iter()
        .filter_map(|k| RegKey::predef(HKEY_LOCAL_MACHINE).open_subkey(k).ok()?.get_value::<String, _>("path").ok());
    noted.map(PathBuf::from).chain(["C:\\Program Files (x86)\\GOG Galaxy\\Games\\Syndicate Wars", "C:\\GOG Games\\Syndicate Wars"].map(PathBuf::from)).collect()
}
#[cfg(not(windows))]
fn places() -> Vec<PathBuf> {
    let home = PathBuf::from(std::env::var_os("HOME").unwrap_or_default());
    vec!["/Applications/Syndicate Wars.app".into(), home.join("Applications/Syndicate Wars.app"), home.join("GOG Games/Syndicate Wars")]
}
