// SPDX-FileCopyrightText: 2026 Patrick Pohl
// SPDX-License-Identifier: GPL-3.0-only
//! Schnellspeichern mitten im Einsatz: Das Original sichert nur zwischen den Einsätzen. Hier kommt der ganze nachgebildete PC
//! in eine eigene Datei, Speicher, Prozessor, offene Dateien und Ton. Die Spielstände des Spiels bleiben davon unberührt.
//! Geladen wird jederzeit, auch aus dem Menü oder dem Vorspann.

use super::*;
use serde::{Deserialize, Serialize};
use std::{fs, io::{self, Write}, path::PathBuf};

const MAGIC: &[u8; 4] = b"SRQS";
/// Erhöhen, wenn eine alte Datei nicht mehr passt: andere Nummern in `Ail::attach` oder andere eigene Strukturen im Speicher.
const FORMAT: u32 = 1;
const PAGE: usize = 4096;

/// Was aus Schnellspeichern oder Schnellladen wurde.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Outcome {
    Saved = 1,
    Loaded = 2,
    /// Gerade läuft kein Einsatz, oder sein Ausgang steht schon fest.
    Refused = 3,
    /// Es gibt keinen Stand, oder er passt nicht zu dieser Fassung.
    Missing = 4,
    /// Die Datei ließ sich nicht schreiben.
    Failed = 5,
    /// Wer nur ein Leben hat, soll es nicht zurückholen: Auch das Original lässt ihn nicht selbst speichern.
    Mortal = 6,
}

/// Was der Spieler wünscht und wo die Datei liegt. `fresh`: Der nächste Spielschritt schließt nicht an den letzten an.
#[derive(Default)]
pub struct Quick { pub file: Option<PathBuf>, pub save: bool, pub load: bool, pub fresh: bool }

/// Alles außer dem Speicher. Uhr, Befehlszähler, Cheats und Einstellungen gehören zum laufenden Programm und fehlen hier.
#[derive(Serialize, Deserialize)]
struct State {
    r: [u32; 9], eip: u32, flags: u32, sel: [u16; 6], base: [u32; 6], desc: Vec<u32>, fpu: crate::fpu::Kept,
    /// Nummer, Name, zum Schreiben offen, Stelle.
    files: Vec<(u16, String, bool, u32)>,
    drive: u8, folder: [String; 2], language: String,
    vectors: Vec<(u16, u32)>, next_selector: u32, limits: BTreeMap<u32, u32>, dos_blocks: BTreeMap<u32, (u32, u32)>, dos_freed: bool, own: u32, blocks: BTreeMap<u32, u32>, dta: u32,
    mode: Option<u16>, bank: u32, line: usize, start: usize, palette: Vec<u8>, dac: usize, dac_read: usize,
    typed: VecDeque<u16>, shift: u8, held: Vec<u32>, mouse: ([f32; 2], [i32; 4], u16, (u32, u32)),
    pit: u32, pit_left: f64, width: u32, canvas: u32, zoom: Option<f32>, scratch: u32, sent: Option<u32>,
    /// Anfang, Stelle, Ende, spielt, angehalten, Lautstärke.
    cd: (u32, u32, u32, bool, bool, u8),
    ail: Ail, crowd: crowd::State, houses: Vec<u8>,
}

/// Schreibt die Seiten, in denen etwas steht: Nummer und Inhalt, am Ende eine Nummer, die es nicht gibt.
fn put_pages(out: &mut impl Write, data: &[u8]) -> io::Result<()> {
    for (i, page) in data.chunks_exact(PAGE).enumerate() {
        if page.iter().any(|&b| b != 0) { out.write_all(&(i as u32).to_le_bytes())?; out.write_all(page)?; }
    }
    out.write_all(&u32::MAX.to_le_bytes())
}
fn number(data: &mut &[u8]) -> Option<u32> { let (n, rest) = data.split_at_checked(4)?; *data = rest; Some(u32::from_le_bytes(n.try_into().ok()?)) }
fn pages(data: &mut &[u8], size: usize) -> Option<Vec<u8>> {
    let mut all = vec![0; size];
    loop {
        let i = number(data)?;
        if i == u32::MAX { return Some(all); }
        let (page, rest) = data.split_at_checked(PAGE)?;
        all.get_mut(i as usize * PAGE..(i as usize + 1) * PAGE)?.copy_from_slice(page);
        *data = rest;
    }
}

impl Machine {
    /// Nach dem Bild eines Einsatzes: Das Spiel ist mit seinem Schritt fertig, nichts hängt in der Luft.
    pub(super) fn quicksave(&mut self, decided: bool) {
        if !std::mem::take(&mut self.quick.save) { return; }
        let result = if decided || self.depth > 0 { Outcome::Refused } else if self.c.rd8(game::GAME_FLAGS) & 0x10 != 0 { Outcome::Mortal } else { match self.keep() { Ok(()) => Outcome::Saved, Err(e) => { self.host.log(&format!("Schnellspeichern: {e}")); Outcome::Failed } } };
        self.host.quick(result);
    }
    fn keep(&mut self) -> io::Result<()> {
        let Some(file) = self.quick.file.clone() else { return Err(io::ErrorKind::NotFound.into()) };
        self.store_bank();
        let mut files = vec![];
        for (&id, (name, write)) in &self.opened { if let Some(h) = self.handles.get_mut(&id) { files.push((id, name.clone(), *write, h.seek(SeekFrom::Current(0))?)); } }
        let (c, m, cd) = (&self.c, &self.mouse, &self.cd);
        let state = State {
            r: c.r, eip: c.eip, flags: c.flags(), sel: c.sel, base: c.base, desc: c.desc.clone(), fpu: c.fpu.keep(), files,
            drive: self.drives.drive, folder: self.drives.folder.clone(), language: self.drives.language.clone(),
            vectors: self.vectors.clone(), next_selector: self.next_selector, limits: self.limits.clone(), dos_blocks: self.dos_blocks.clone(), dos_freed: self.dos_freed, own: self.own, blocks: self.blocks.clone(), dta: self.dta,
            mode: match self.mode { Mode::Text => None, Mode::Vga => Some(0x13), Mode::Vesa(m) => Some(m) }, bank: self.bank, line: self.line, start: self.start, palette: self.palette.to_vec(), dac: self.dac, dac_read: self.dac_read,
            typed: self.typed.clone(), shift: self.shift, held: self.held.iter().copied().collect(), mouse: ([m.x, m.y], m.range, m.mask, m.handler),
            pit: self.pit, pit_left: self.pit_left, width: self.width, canvas: self.canvas, zoom: self.zoom, scratch: self.scratch, sent: self.sent,
            cd: (cd.start, cd.at, cd.end, cd.playing, cd.paused, cd.volume), ail: self.ail.clone(), crowd: self.crowd.clone(), houses: self.hud.as_ref().map_or(vec![], |h| h.map.houses.clone()),
        };
        let text = serde_json::to_vec(&state)?;
        // Erst daneben schreiben: Bricht es ab, bleibt der alte Stand heil
        let new = file.with_extension("neu");
        let mut out = io::BufWriter::with_capacity(1 << 20, fs::File::create(&new)?);
        out.write_all(MAGIC)?;
        for n in [FORMAT, text.len() as u32] { out.write_all(&n.to_le_bytes())?; }
        out.write_all(&text)?;
        put_pages(&mut out, &self.c.mem[..MEMORY])?;
        put_pages(&mut out, &self.video)?;
        out.into_inner().map_err(|e| e.into_error())?.sync_all()?;
        fs::rename(new, file)
    }

    pub(super) fn quickload(&mut self) {
        self.quick.load = false;
        let result = if self.fetch().is_some() { Outcome::Loaded } else { Outcome::Missing };
        self.host.quick(result);
    }
    /// `None`: Es ist noch alles, wie es war.
    fn fetch(&mut self) -> Option<()> {
        let all = fs::read(self.quick.file.as_ref()?).ok()?;
        let mut rest = all.strip_prefix(MAGIC)?;
        if number(&mut rest)? != FORMAT { return None; }
        let length = number(&mut rest)? as usize;
        let (text, mut rest) = rest.split_at_checked(length)?;
        let s: State = serde_json::from_slice(text).ok()?;
        let (mem, video) = (pages(&mut rest, MEMORY)?, pages(&mut rest, self.video.len())?);
        if s.desc.len() != self.c.desc.len() || s.vectors.len() != 256 || s.palette.len() != 768 { return None; }
        let mut handles: BTreeMap<u16, Handle> = (0..5).map(|h| (h, Handle::Console)).collect();
        let mut opened = BTreeMap::new();
        let language = std::mem::replace(&mut self.drives.language, s.language.clone());
        for (id, name, write, at) in s.files {
            let file = self.drives.open(&name, write).ok().and_then(|mut h| h.seek(SeekFrom::Start(at as u64)).ok().map(|_| h));
            let Some(file) = file else { self.drives.language = language; return None };
            handles.insert(id, file);
            opened.insert(id, (name, write));
        }

        // Ab hier gelingt alles. Lag das Spiel mitten im Malen, gilt das nicht mehr
        for at in PAINTERS { self.c.go_on(at); }
        (self.narrow, self.open_scene, self.bare, self.shown, self.paused, self.last_hud, self.shown_desk) = (None, false, None, None, None, None, None);
        (self.pausing, self.decided, self.odd, self.menu_due, self.irq_in_service, self.extended, self.pit_low) = (false, false, false, true, false, false, None);
        (self.menu, self.chase, self.found) = Default::default();
        self.desk.forget();
        self.commands.clear();
        self.keys.clear();
        let c = &mut self.c;
        for (i, page) in mem.chunks_exact(PAGE).enumerate() { c.dirty[i] = page.iter().any(|&b| b != 0) as u8; }
        c.mem[..MEMORY].copy_from_slice(&mem);
        c.changed(0, MEMORY as u32);
        (c.r, c.eip, c.sel, c.base, c.desc, c.trap) = (s.r, s.eip, s.sel, s.base, s.desc, None);
        c.set_flags(s.flags);
        c.fpu.restore(s.fpu);
        (self.handles, self.opened) = (handles, opened);
        (self.drives.drive, self.drives.folder) = (s.drive, s.folder);
        (self.vectors, self.next_selector, self.limits, self.dos_blocks, self.dos_freed, self.own, self.blocks, self.dta) = (s.vectors, s.next_selector, s.limits, s.dos_blocks, s.dos_freed, s.own, s.blocks, s.dta);
        self.mode = match s.mode { None => Mode::Text, Some(0x13) => Mode::Vga, Some(m) => Mode::Vesa(m) };
        (self.video, self.bank, self.line, self.start, self.dac, self.dac_read) = (video, s.bank, s.line, s.start, s.dac, s.dac_read);
        self.palette.copy_from_slice(&s.palette);
        (self.typed, self.shift, self.pit, self.pit_left) = (s.typed, s.shift, s.pit, s.pit_left);
        (self.width, self.canvas, self.zoom, self.scratch, self.sent, self.crowd) = (s.width, s.canvas, s.zoom, s.scratch, s.sent, s.crowd);
        self.ail.restore(s.ail);
        Ail::timbres(self);
        let ([x, y], range, mask, handler) = s.mouse;
        self.mouse = Mouse { x, y, range, mask, handler, buttons: self.mouse.buttons, ..Default::default() };
        let cd = &mut self.cd;
        (cd.start, cd.at, cd.end, cd.playing, cd.paused, cd.volume) = s.cd;
        cd.left.clear();
        cd.file = self.drives.disc.as_ref().and_then(|d| d.audio().ok());
        if let Some(h) = &mut self.hud { let told = h.told; *h = Default::default(); (h.told, h.map.houses) = (told, s.houses); }
        // Was wir zeigen, läuft weiter, bis das nächste Bild da ist
        self.own_picture = self.hud.is_some();
        (self.next_frame, self.menu_turn) = (self.ms as f64, self.ms as f64);
        self.quick.fresh = true;

        // Tasten und Knöpfe, die beim Speichern gedrückt waren, sind es jetzt vielleicht nicht mehr, und umgekehrt
        let before: HashSet<u32> = s.held.into_iter().collect();
        let (gone, new): (Vec<u32>, Vec<u32>) = (before.difference(&self.held).copied().collect(), self.held.difference(&before).copied().collect());
        for (codes, down) in [(gone, false), (new, true)] {
            for code in codes {
                if code >= 0x1000 { self.mouse.pending |= 2 << (2 * (code - 0x1000).min(2) as u16 + !down as u16); continue; }
                if code & 0x100 != 0 { self.keys.push_back(0xe0); }
                self.keys.push_back(code as u8 | if down { 0 } else { 0x80 });
            }
        }
        self.point();
        Some(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pages_come_back_and_broken_files_are_noticed() {
        let mut data = vec![0u8; PAGE * 5];
        data[PAGE * 3 + 7] = 9;
        let mut out = vec![];
        put_pages(&mut out, &data).unwrap();
        assert_eq!(out.len(), 4 + PAGE + 4);
        assert_eq!(pages(&mut out.as_slice(), data.len()).unwrap(), data);
        assert!(pages(&mut &out[..out.len() - 1], data.len()).is_none());
        // Eine Seite hinter dem Ende
        assert!(pages(&mut out.as_slice(), PAGE * 3).is_none());
    }
}
