// SPDX-FileCopyrightText: 2026 Patrick Pohl
// SPDX-License-Identifier: GPL-3.0-only
//! Wo unsere Daten liegen: im Ordner `gamedata` neben dem Programm oder in den Anwendungsdaten des Benutzers. Dorthin
//! kopiert der Launcher die Spieldaten, und dort stehen auch Spielstände, Einstellungen und Protokoll.

use crate::{find, game, lang::tr, settings};
use std::{fs, io::{self, Read, Write}, path::{Path, PathBuf}};

/// Der Ordner neben dem Programm.
pub const GAMEDATA: &str = "gamedata";
/// Die kopierten Spieldaten darin.
pub const GAME: &str = "SWARS";
/// Liegt in den Anwendungsdaten, wenn der Benutzer gewählt hat: "programm" oder "benutzer".
const CHOICE: &str = "ablage.txt";
/// Was wir anlegen; die Spieldaten zuerst: Ist kein Platz für sie, bleibt auch der Rest, wo er ist.
const OURS: [&str; 5] = [GAME, settings::FILE, game::SAVES, game::QUICK, game::LOG];
/// Gehört zur Installation von GOG, nicht zum Spiel.
const FOREIGN: [&str; 4] = ["DOSBOX", "__support", "unins", "goggame"];

/// Meldet, wie viel von wie viel geschafft ist.
pub type Tell<'a> = &'a mut dyn FnMut(u64, u64);

pub struct Places { program: Option<PathBuf>, user: PathBuf, fixed: bool, settled: bool }

impl Places {
    /// `user`: unser Ordner in den Anwendungsdaten; `fixed`: genau diesen nehmen, zum Prüfen.
    pub fn new(user: PathBuf, fixed: bool) -> Places {
        let program = program();
        let settled = !fixed && program.as_deref().is_some_and(settled);
        Places { program: program.map(|p| p.join(GAMEDATA)), user, fixed, settled }
    }
    /// Liegt alles neben dem Programm? Solange nichts gewählt ist: ja, außer es geht dort nicht.
    pub fn beside(&self) -> bool {
        if self.fixed || self.program.is_none() { return false; }
        match fs::read_to_string(self.user.join(CHOICE)).as_deref().map(str::trim) { Ok("benutzer") => false, Ok("programm") => true, _ => self.settled }
    }
    pub fn home(&self) -> PathBuf { self.at(self.beside()) }
    fn at(&self, beside: bool) -> PathBuf { self.program.as_ref().filter(|_| beside).unwrap_or(&self.user).clone() }

    /// Bis 0.1.0 lag alles in den Anwendungsdaten; neben dem Programm zieht es beim ersten Start hierher um.
    pub fn adopt(&self) { if self.beside() { let _ = bring(&self.user, &self.home(), &mut |_, _| ()); } }

    /// Wählt den Ort; was wir schon haben, zieht mit um.
    pub fn choose(&self, beside: bool, tell: Tell) -> Result<(), String> {
        if self.fixed || beside == self.beside() { return Ok(()); }
        let (from, to) = (self.at(!beside), self.at(beside));
        if beside && !to.parent().is_some_and(writable) { return Err(tr("In den Ordner des Programms lässt sich nicht schreiben.").into()); }
        bring(&from, &to, tell).map_err(|e| format!("{} {e}", tr("Der Umzug der Daten ist fehlgeschlagen:")))?;
        let _ = fs::create_dir_all(&self.user);
        fs::write(self.user.join(CHOICE), if beside { "programm" } else { "benutzer" }).map_err(|e| e.to_string())
    }
}

/// Der Ordner, in dem das Programm liegt; am Mac der neben dem Programmpaket.
fn program() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let bundle = exe.ancestors().find(|p| p.extension().is_some_and(|e| e == "app"));
    Some(bundle.unwrap_or(&exe).parent()?.to_path_buf())
}

/// Liegt das Programm dort, wo es bleibt und wo wir schreiben dürfen? Direkt aus einer ZIP gestartet liegt es im Ordner für
/// vorübergehende Dateien; am Mac hat neben einem installierten Programm niemand einen Ordner.
fn settled(dir: &Path) -> bool {
    let Ok(dir) = dir.canonicalize() else { return false };
    !std::env::temp_dir().canonicalize().is_ok_and(|t| dir.starts_with(t)) && dir.file_name().is_none_or(|n| n != "Applications") && writable(&dir)
}

fn writable(dir: &Path) -> bool {
    let probe = dir.join(format!("syndicate-{}.tmp", std::process::id()));
    let ok = fs::OpenOptions::new().write(true).create_new(true).open(&probe).is_ok();
    let _ = fs::remove_file(probe);
    ok
}

/// Der Name, unter dem etwas entsteht, bis es vollständig ist.
fn unfinished(to: &Path) -> PathBuf { to.with_file_name(format!("{}.neu", to.file_name().unwrap_or_default().to_string_lossy())) }
fn remove(p: &Path) -> io::Result<()> { if p.is_dir() { fs::remove_dir_all(p) } else if p.exists() { fs::remove_file(p) } else { Ok(()) } }

/// Zieht um, was uns gehört, ganz oder gar nicht. Was es am neuen Ort schon gibt, bleibt dort und das andere, wo es ist.
fn bring(from: &Path, to: &Path, tell: Tell) -> io::Result<()> {
    let mut done = vec![];
    let end = bring_all(from, to, tell, &mut done);
    if end.is_err() { for name in done { let _ = relocate(&to.join(name), &from.join(name), &mut |_, _| ()); } }
    end
}
fn bring_all(from: &Path, to: &Path, tell: Tell, done: &mut Vec<&str>) -> io::Result<()> {
    for name in OURS {
        let (old, new) = (from.join(name), to.join(name));
        if !old.exists() || new.exists() { continue; }
        fs::create_dir_all(to)?;
        relocate(&old, &new, tell)?;
        done.push(name);
    }
    Ok(())
}
/// Auf einem anderen Laufwerk verschwindet das Alte erst, wenn das Neue vollständig da ist.
fn relocate(old: &Path, new: &Path, tell: Tell) -> io::Result<()> {
    if fs::rename(old, new).is_ok() { return Ok(()); }
    copy(&[(old.to_path_buf(), PathBuf::new())], new, tell)?;
    // was sich nicht löschen lässt, stört nicht
    let _ = remove(old);
    Ok(())
}

/// Kopiert die Spieldaten samt CD-Abbild nach `home` und liefert ihren neuen Ordner. Das Original wird nur gelesen.
pub fn import(folder: &Path, home: &Path, tell: Tell) -> Result<PathBuf, String> {
    let to = home.join(GAME);
    if folder == to { return Ok(to); }
    let mut run = || -> io::Result<()> {
        let mut parts: Vec<(PathBuf, PathBuf)> = vec![];
        for e in fs::read_dir(folder)? {
            let e = e?;
            let name = e.file_name().to_string_lossy().to_ascii_lowercase();
            // auch nicht unser eigener Ordner, falls das Programm im Spielordner liegt
            if FOREIGN.iter().any(|f| name.starts_with(&f.to_ascii_lowercase())) || home.starts_with(e.path()) { continue; }
            parts.push((e.path(), e.file_name().into()));
        }
        if let Some(disc) = find::disc(folder).filter(|d| d.parent() != Some(folder)) { parts.push((disc, "game.gog".into())); }
        fs::create_dir_all(home)?;
        copy(&parts, &to, tell)
    };
    run().map_err(|e| format!("{} {e}", tr("Das Kopieren der Spieldaten ist fehlgeschlagen:")))?;
    Ok(to)
}

/// Kopiert Dateien und Ordner (Quelle, Platz in `to`); `to` entsteht erst, wenn alles da ist, und ersetzt dann ein altes.
fn copy(parts: &[(PathBuf, PathBuf)], to: &Path, tell: Tell) -> io::Result<()> {
    let new = unfinished(to);
    remove(&new)?;
    let mut run = || -> io::Result<()> {
        let mut files = vec![];
        let join = |a: &Path, b: &Path| if b.as_os_str().is_empty() { a.to_path_buf() } else { a.join(b) };
        for (from, place) in parts { list(from, &join(&new, place), &mut files)?; }
        let (total, mut done) = (files.iter().map(|f| f.2).sum::<u64>(), 0);
        let mut buffer = vec![0; 4 << 20];
        for (from, place, _) in &files {
            if let Some(p) = place.parent() { fs::create_dir_all(p)?; }
            let (mut source, mut target) = (fs::File::open(from)?, fs::File::create(place)?);
            loop {
                let n = source.read(&mut buffer)?;
                if n == 0 { break; }
                target.write_all(&buffer[..n])?;
                done += n as u64;
                tell(done, total);
            }
        }
        if done != total { return Err(io::ErrorKind::UnexpectedEof.into()); }
        if !new.exists() { fs::create_dir_all(&new)?; } // ein leerer Ordner
        remove(to)?;
        fs::rename(&new, to)
    };
    let end = run();
    if end.is_err() { let _ = remove(&new); }
    end
}
fn list(from: &Path, to: &Path, files: &mut Vec<(PathBuf, PathBuf, u64)>) -> io::Result<()> {
    let m = fs::metadata(from)?;
    if m.is_file() { files.push((from.into(), to.into(), m.len())); return Ok(()); }
    for e in fs::read_dir(from)? { let e = e?; list(&e.path(), &to.join(e.file_name()), files)?; }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> PathBuf {
        let p = std::env::temp_dir().join(format!("syndicate-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&p);
        fs::create_dir_all(&p).unwrap();
        p
    }
    fn put(p: &Path, text: &str) { fs::create_dir_all(p.parent().unwrap()).unwrap(); fs::write(p, text).unwrap(); }

    #[test]
    fn copies_game_without_installer() {
        let dir = folder("import");
        let (game, home) = (dir.join("gog/SWARS"), dir.join("gamedata"));
        put(&game.join("MAIN.EXE"), "code");
        put(&game.join("DATA/EQUIP/A.FLI"), "film");
        put(&game.join("unins000.exe"), "weg");
        put(&dir.join("gog/game.gog"), "cd");
        put(&home.join("SWARS/ALT"), "alt");
        put(&home.join("SWARS.neu/REST"), "abgebrochen");
        let mut last = (0, 1);
        let to = import(&game, &home, &mut |a, b| last = (a, b)).unwrap();
        assert_eq!(last, (10, 10));
        assert_eq!(fs::read_to_string(to.join("DATA/EQUIP/A.FLI")).unwrap(), "film");
        assert_eq!(fs::read_to_string(to.join("game.gog")).unwrap(), "cd");
        assert!(!to.join("unins000.exe").exists() && !to.join("ALT").exists() && !home.join("SWARS.neu").exists());
        assert!(game.join("MAIN.EXE").exists());
        // fehlt die Quelle, bleibt die alte Kopie
        assert!(import(&dir.join("nichts"), &home, &mut |_, _| ()).is_err());
        assert!(to.join("MAIN.EXE").exists());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn moves_without_overwriting() {
        let dir = folder("umzug");
        let places = Places { program: Some(dir.join("p/gamedata")), user: dir.join("u"), fixed: false, settled: true };
        fs::create_dir_all(dir.join("p")).unwrap();
        put(&dir.join("u/spielstand/A.SAV"), "1");
        put(&dir.join("u/einstellungen.json"), "alt");
        put(&dir.join("p/gamedata/einstellungen.json"), "neu");
        places.adopt();
        assert_eq!(fs::read_to_string(dir.join("p/gamedata/spielstand/A.SAV")).unwrap(), "1");
        assert_eq!(fs::read_to_string(dir.join("p/gamedata/einstellungen.json")).unwrap(), "neu");
        assert_eq!(fs::read_to_string(dir.join("u/einstellungen.json")).unwrap(), "alt");
        places.choose(false, &mut |_, _| ()).unwrap();
        assert!(!places.beside() && dir.join("u/spielstand/A.SAV").exists());
        places.choose(true, &mut |_, _| ()).unwrap();
        assert!(places.beside() && places.home().join("spielstand/A.SAV").exists());
        // wie auf ein anderes Laufwerk
        copy(&[(dir.join("p/gamedata/spielstand"), PathBuf::new())], &dir.join("x/spielstand"), &mut |_, _| ()).unwrap();
        assert!(dir.join("x/spielstand/A.SAV").exists());
        fs::remove_dir_all(dir).unwrap();
    }
}
