// SPDX-FileCopyrightText: 2026 Patrick Pohl
// SPDX-License-Identifier: GPL-3.0-only
//! Die Laufwerke des Spiels: C:\SWARS liegt auf den Originaldateien, geschrieben wird aber nur in
//! einen eigenen Ordner darüber. D: ist das CD-Abbild (game.gog, 2352 Byte je Sektor).

use std::{collections::HashMap, fs::{self, File}, io::{self, Read, Seek, SeekFrom, Write}, path::{Path, PathBuf}, sync::Arc};

const RAW: u64 = 2352;

#[derive(Clone, Copy, Debug)]
pub struct Entry { pub lba: u32, pub size: u32, pub folder: bool }

/// Eine Tonspur: erster Sektor im Abbild.
#[derive(Clone, Copy, Debug)]
pub struct Track { pub number: u8, pub start: u32, pub end: u32, pub audio: bool }

pub struct Disc { path: PathBuf, pub entries: HashMap<String, Entry>, pub tracks: Vec<Track> }

fn sector(f: &mut File, lba: u32, out: &mut [u8]) -> io::Result<()> { f.seek(SeekFrom::Start(lba as u64 * RAW + 16))?; f.read_exact(out) }

impl Disc {
    pub fn open(path: &Path) -> io::Result<Disc> {
        let mut f = File::open(path)?;
        let total = (f.metadata()?.len() / RAW) as u32;
        let mut s = [0u8; 2048];
        sector(&mut f, 16, &mut s)?;
        if &s[1..6] != b"CD001" { return Err(io::Error::new(io::ErrorKind::InvalidData, "kein CD-Abbild")); }
        let d32 = |b: &[u8], o: usize| u32::from_le_bytes(b[o..o + 4].try_into().unwrap());
        let mut entries = HashMap::new();
        let mut todo = vec![(String::new(), d32(&s, 158), d32(&s, 166), 0)];
        while let Some((name, lba, size, depth)) = todo.pop() {
            for i in 0..size.div_ceil(2048).min(512) {
                sector(&mut f, lba + i, &mut s)?;
                let mut o = 0;
                while o + 34 < 2048 && s[o] as usize >= 34 && o + s[o] as usize <= 2048 {
                    let r = &s[o..o + s[o] as usize];
                    let id = &r[33..(33 + r[32] as usize).min(r.len())];
                    if id.first().is_some_and(|&c| c > 1) {
                        let id = String::from_utf8_lossy(id).split(';').next().unwrap().trim_end_matches('.').to_uppercase();
                        let full = format!("{name}\\{id}");
                        let e = Entry { lba: d32(r, 2), size: d32(r, 10), folder: r[25] & 2 != 0 };
                        if e.folder && depth < 8 { todo.push((full.clone(), e.lba, e.size, depth + 1)); }
                        entries.insert(full, e);
                    }
                    o += r.len();
                }
            }
        }
        Ok(Disc { path: path.into(), entries, tracks: tracks(path, total) })
    }
    pub fn file(self: &Arc<Self>, e: Entry) -> io::Result<OnDisc> { Ok(OnDisc { file: File::open(&self.path)?, at: e, pos: 0 }) }
    /// Tonsektoren als 16-Bit-Stereo.
    pub fn audio(&self) -> io::Result<File> { File::open(&self.path) }
}

/// Liest die Spuren aus der Beschreibung neben dem Abbild (game.ins oder cue).
fn tracks(image: &Path, total: u32) -> Vec<Track> {
    let mut list: Vec<Track> = vec![];
    let text = ["ins", "cue", "INS", "CUE"].iter().find_map(|e| fs::read_to_string(image.with_extension(e)).ok()).unwrap_or_default();
    let mut audio = false;
    let mut number = 1;
    for line in text.lines() {
        let w: Vec<&str> = line.split_whitespace().collect();
        match w[..] {
            ["TRACK", n, kind] => { number = n.parse().unwrap_or(1); audio = kind == "AUDIO"; }
            ["INDEX", "01", t] => {
                let p: Vec<u32> = t.split(':').filter_map(|v| v.parse().ok()).collect();
                if let [m, s, f] = p[..] { list.push(Track { number, start: (m * 60 + s) * 75 + f, end: total, audio }); }
            }
            _ => {}
        }
    }
    if list.is_empty() { list.push(Track { number: 1, start: 0, end: total, audio: false }); }
    for i in 1..list.len() { list[i - 1].end = list[i].start; }
    list
}

pub struct OnDisc { file: File, at: Entry, pos: u32 }
impl Read for OnDisc {
    fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
        let left = self.at.size.saturating_sub(self.pos) as usize;
        let off = self.pos as usize % 2048;
        let n = out.len().min(left).min(2048 - off);
        if n == 0 { return Ok(0); }
        self.file.seek(SeekFrom::Start((self.at.lba + self.pos / 2048) as u64 * RAW + 16 + off as u64))?;
        self.file.read_exact(&mut out[..n])?;
        self.pos += n as u32;
        Ok(n)
    }
}

pub enum Handle { Disk(File), Disc(OnDisc), Console }
impl Handle {
    pub fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
        let mut n = 0;
        while n < out.len() {
            let k = match self { Handle::Disk(f) => f.read(&mut out[n..])?, Handle::Disc(f) => f.read(&mut out[n..])?, Handle::Console => 0 };
            if k == 0 { break; }
            n += k;
        }
        Ok(n)
    }
    pub fn write(&mut self, data: &[u8]) -> io::Result<()> {
        match self {
            // Schreiben von 0 Byte schneidet unter DOS die Datei ab
            Handle::Disk(f) if data.is_empty() => { let p = f.stream_position()?; f.set_len(p) }
            Handle::Disk(f) => f.write_all(data),
            Handle::Disc(_) => Err(io::ErrorKind::PermissionDenied.into()),
            Handle::Console => Ok(()),
        }
    }
    pub fn seek(&mut self, to: SeekFrom) -> io::Result<u32> {
        match self {
            Handle::Disk(f) => f.seek(to).map(|p| p as u32),
            Handle::Disc(f) => {
                f.pos = match to { SeekFrom::Start(p) => p as i64, SeekFrom::Current(d) => f.pos as i64 + d, SeekFrom::End(d) => f.at.size as i64 + d }.clamp(0, u32::MAX as i64) as u32;
                Ok(f.pos)
            }
            Handle::Console => Ok(0),
        }
    }
}

#[derive(Clone, Debug)]
pub struct Found { pub name: String, pub size: u32, pub folder: bool }

/// Dateien, die es je Sprache gibt.
const SPOKEN: [&str; 8] = ["CONFIG.INI", "ALLTEXT.IDX", "ALLTEXT.WAD", "TEXT.DAT", "SOUND.DAT", "INTRO.SMK", "CHU_ELE.SMK", "SYN_ELE.SMK"];

pub struct Drives {
    /// Originalordner SWARS, wird nur gelesen.
    pub base: PathBuf,
    /// Unser Ordner für alles Geschriebene.
    pub over: PathBuf,
    pub disc: Option<Arc<Disc>>,
    /// Sprache des Spiels (ENG, GER, FRE, ITA, SPA, SWE); leer: wie installiert.
    pub language: String,
    /// Aktuelles Laufwerk (2 ist C, 3 ist D) und Ordner darauf.
    pub drive: u8,
    pub folder: [String; 2],
}

impl Drives {
    pub fn new(base: &Path, over: &Path, disc: Option<Disc>) -> Drives {
        Drives { base: base.into(), over: over.into(), disc: disc.map(Arc::new), language: String::new(), drive: 2, folder: ["\\SWARS".into(), String::new()] }
    }
    /// Macht aus einem DOS-Namen Laufwerk und vollen Pfad in Großbuchstaben.
    pub fn full(&self, name: &str) -> (u8, String) {
        let name = name.trim().replace('/', "\\").to_uppercase();
        let (drive, rest) = match name.as_bytes() { [d, b':', ..] => (d.wrapping_sub(b'A'), &name[2..]), _ => (self.drive, &name[..]) };
        let mut parts: Vec<&str> = if rest.starts_with('\\') { vec![] } else { self.folder[(drive == 3) as usize].split('\\').filter(|p| !p.is_empty()).collect() };
        for p in rest.split('\\') { match p { "" | "." => {} ".." => { parts.pop(); } p => parts.push(p.trim_end_matches('.')) } }
        let path: String = parts.iter().map(|p| format!("\\{p}")).collect();
        // Den Vorspann spielte im Original ein eigenes Programm; MAIN.EXE sucht ihn an anderer Stelle.
        (drive, if path == "\\SWARS\\INTRO\\INTRO.SMK" { "\\SWARS\\QDATA\\INTRO.SMK".into() } else { path })
    }
    /// Der Teil unterhalb von C:\SWARS.
    fn inside(path: &str) -> Option<&str> { path.strip_prefix("\\SWARS").filter(|r| r.is_empty() || r.starts_with('\\')) }
    /// Sucht einen Pfad ohne Rücksicht auf Groß und Klein.
    fn real(root: &Path, rest: &str) -> Option<PathBuf> {
        let mut p = root.to_path_buf();
        for part in rest.split('\\').filter(|p| !p.is_empty()) {
            let direct = p.join(part);
            p = if direct.exists() { direct } else { fs::read_dir(&p).ok()?.flatten().find(|e| e.file_name().to_string_lossy().eq_ignore_ascii_case(part))?.path() };
        }
        p.exists().then_some(p)
    }
    fn find(&self, rest: &str) -> Option<PathBuf> { Self::real(&self.over, rest).or_else(|| Self::real(&self.base, rest)) }

    pub fn open(&self, name: &str, write: bool) -> Result<Handle, u16> {
        let (drive, path) = self.full(name);
        if path.ends_with("\\CON") || path.ends_with("\\NUL") { return Ok(Handle::Console); }
        if drive == 3 {
            let disc = self.disc.as_ref().ok_or(3u16)?;
            let e = disc.entries.get(&path).filter(|e| !e.folder).ok_or(2u16)?;
            if write { return Err(5); }
            return disc.file(*e).map(Handle::Disc).map_err(|_| 2);
        }
        let rest = Self::inside(&path).ok_or(2u16)?;
        if let Some(h) = self.spoken(rest).filter(|_| !write) { return Ok(h); }
        let found = self.find(rest).filter(|p| p.is_file()).ok_or(2u16)?;
        if !write { return File::open(found).map(Handle::Disk).map_err(|_| 5); }
        // Geändert wird immer unsere Kopie.
        let to = self.target(rest).map_err(|_| 5u16)?;
        if found.starts_with(&self.base) && !found.starts_with(&self.over) { fs::write(&to, fs::read(&found).map_err(|_| 5u16)?).map_err(|_| 5u16)?; }
        fs::OpenOptions::new().read(true).write(true).open(to).map(Handle::Disk).map_err(|_| 5)
    }
    /// Texte, Stimmen und Filme in der gewählten Sprache. Der Installateur kopierte sie an ihren Platz; wir lesen
    /// sie direkt aus dem Sprachordner oder von der CD.
    fn spoken(&self, rest: &str) -> Option<Handle> {
        let name = rest.rsplit('\\').next()?;
        if self.language.is_empty() || !SPOKEN.contains(&name) || rest.starts_with("\\LANGUAGE") { return None; }
        // Die CONFIG.INI jeder Sprache heißt _GER, _FRE und so weiter. Aus ihr weiß das Spiel, dass seiner Schrift
        // die kleinen Umlaute fehlen; mit der falschen liest es hinter der Schrift weiter und bleibt hängen.
        let inside = if name == "CONFIG.INI" { format!("\\LANGUAGE\\_{}", self.language) } else { format!("\\LANGUAGE\\{}\\{name}", self.language) };
        if let Some(p) = Self::real(&self.base, &inside) { return File::open(p).ok().map(Handle::Disk); }
        let disc = self.disc.as_ref()?;
        disc.file(*disc.entries.get(&format!("\\GAME{inside}"))?).ok().map(Handle::Disc)
    }
    /// Sprachen, die in dieser Installation oder auf ihrer CD liegen.
    pub fn languages(&self) -> Vec<&'static str> {
        ["ENG", "GER", "FRE", "ITA", "SPA", "SWE"].into_iter().filter(|l| {
            let text = format!("\\LANGUAGE\\{l}\\TEXT.DAT");
            Self::real(&self.base, &text).is_some() || self.disc.as_ref().is_some_and(|d| d.entries.contains_key(&format!("\\GAME{text}")))
        }).collect()
    }
    fn target(&self, rest: &str) -> io::Result<PathBuf> {
        let p = Self::real(&self.over, rest).unwrap_or_else(|| rest.split('\\').filter(|p| !p.is_empty()).fold(self.over.clone(), |p, n| p.join(n)));
        if let Some(d) = p.parent() { fs::create_dir_all(d)?; }
        Ok(p)
    }
    pub fn create(&self, name: &str) -> Result<Handle, u16> {
        let (drive, path) = self.full(name);
        if path.ends_with("\\NUL") { return Ok(Handle::Console); }
        let rest = Self::inside(&path).filter(|_| drive == 2).ok_or(5u16)?;
        let p = self.target(rest).map_err(|_| 3u16)?;
        fs::OpenOptions::new().read(true).write(true).create(true).truncate(true).open(p).map(Handle::Disk).map_err(|_| 5)
    }
    pub fn delete(&self, name: &str) -> Result<(), u16> {
        let (_, path) = self.full(name);
        let p = Self::inside(&path).and_then(|r| Self::real(&self.over, r)).ok_or(2u16)?;
        fs::remove_file(p).map_err(|_| 5)
    }
    pub fn rename(&self, from: &str, to: &str) -> Result<(), u16> {
        let (a, b) = (self.full(from).1, self.full(to).1);
        let a = Self::inside(&a).and_then(|r| Self::real(&self.over, r)).ok_or(2u16)?;
        let b = Self::inside(&b).and_then(|r| self.target(r).ok()).ok_or(3u16)?;
        fs::rename(a, b).map_err(|_| 5)
    }
    pub fn make_folder(&self, name: &str) -> Result<(), u16> {
        let (drive, path) = self.full(name);
        let rest = Self::inside(&path).filter(|_| drive == 2).ok_or(5u16)?;
        if self.find(rest).is_some() { return Err(5); }
        fs::create_dir_all(self.target(rest).map_err(|_| 3u16)?).map_err(|_| 5)
    }
    pub fn stat(&self, name: &str) -> Option<Found> {
        let (drive, path) = self.full(name);
        let name = path.rsplit('\\').next().unwrap_or("").to_string();
        if path.is_empty() { return Some(Found { name, size: 0, folder: true }); }
        if drive == 3 { return self.disc.as_ref()?.entries.get(&path).map(|e| Found { name, size: e.size, folder: e.folder }); }
        let m = fs::metadata(self.find(Self::inside(&path)?)?).ok()?;
        Some(Found { name, size: m.len() as u32, folder: m.is_dir() })
    }
    pub fn change(&mut self, name: &str) -> bool {
        let (drive, path) = self.full(name);
        let ok = matches!(drive, 2 | 3) && self.stat(name).is_some_and(|f| f.folder);
        if ok { self.folder[(drive == 3) as usize] = path; }
        ok
    }
    /// Alle Einträge zu einem Muster wie *.DAT.
    pub fn search(&self, pattern: &str) -> Vec<Found> {
        let (drive, path) = self.full(pattern);
        let (dir, mask) = path.rsplit_once('\\').unwrap_or(("", &path));
        let mut all: Vec<Found> = vec![];
        if drive == 3 {
            for (n, e) in self.disc.iter().flat_map(|d| &d.entries) {
                if let Some((d, name)) = n.rsplit_once('\\') { if d == dir { all.push(Found { name: name.into(), size: e.size, folder: e.folder }); } }
            }
        } else if let Some(rest) = Self::inside(dir) {
            for root in [&self.over, &self.base] {
                for e in Self::real(root, rest).and_then(|p| fs::read_dir(p).ok()).into_iter().flatten().flatten() {
                    let name = e.file_name().to_string_lossy().to_uppercase();
                    if let Ok(m) = e.metadata() { if !all.iter().any(|f| f.name == name) { all.push(Found { name, size: m.len() as u32, folder: m.is_dir() }); } }
                }
            }
        }
        all.retain(|f| matches(mask, &f.name));
        all.sort_by(|a, b| a.name.cmp(&b.name));
        all
    }
}

fn matches(mask: &str, name: &str) -> bool {
    let split = |s: &str| -> (String, String) { s.split_once('.').map(|(a, b)| (a.into(), b.into())).unwrap_or((s.into(), String::new())) };
    let one = |m: &str, n: &str| {
        let (m, n) = (m.as_bytes(), n.as_bytes());
        for i in 0.. {
            match (m.get(i), n.get(i)) { (Some(b'*'), _) => return true, (Some(b'?'), _) => {} (a, b) if a != b => return false, (None, None) => return true, _ => {} }
            if i > 260 { break; }
        }
        true
    };
    let ((a, b), (c, d)) = (split(mask), split(name));
    one(&a, &c) && one(&b, &d)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn patterns() {
        assert!(matches("*.*", "A.DAT") && matches("*.*", "A") && matches("SYN?.SAV", "SYN1.SAV") && matches("A.B", "A.B"));
        assert!(!matches("*.DAT", "A.TAB") && !matches("SYN.SAV", "SYN1.SAV") && !matches("AB.C", "A.C"));
    }
    #[test]
    fn paths() {
        let d = Drives::new(Path::new("x"), Path::new("y"), None);
        assert_eq!(d.full("data/pal.dat"), (2, "\\SWARS\\DATA\\PAL.DAT".into()));
        assert_eq!(d.full("d:\\game\\..\\misc"), (3, "\\MISC".into()));
        assert_eq!(d.full("C:\\..\\..\\Windows"), (2, "\\WINDOWS".into()));
        assert!(d.open("C:\\WINDOWS\\WIN.INI", false).is_err());
    }
    #[test]
    fn settings_follow_the_language() {
        let base = std::env::temp_dir().join(format!("swcore-sprache-{}", std::process::id()));
        fs::create_dir_all(base.join("LANGUAGE/GER")).unwrap();
        for (name, text) in [("CONFIG.INI", "English"), ("LANGUAGE/_GER", "German"), ("LANGUAGE/GER/TEXT.DAT", "Texte")] { fs::write(base.join(name), text).unwrap(); }
        let mut d = Drives::new(&base, &base.join("over"), None);
        let read = |d: &Drives, name| { let mut t = [0; 16]; let n = d.open(name, false).ok().unwrap().read(&mut t).unwrap(); String::from_utf8_lossy(&t[..n]).into_owned() };
        assert_eq!(read(&d, "config.ini"), "English");
        d.language = "GER".into();
        assert_eq!((read(&d, "config.ini"), read(&d, "data/text.dat")), ("German".into(), "Texte".into()));
        fs::remove_dir_all(&base).unwrap();
    }
}
