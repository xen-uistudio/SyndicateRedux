// SPDX-FileCopyrightText: 2026 Patrick Pohl
// SPDX-License-Identifier: GPL-3.0-only
//! Die Menüs: Das Spiel sammelt je Bild Kästen, Texte, Symbole und Laserstrahlen in einer Liste und malt sie dann.
//! Wir lesen die Liste mit, damit der Launcher dasselbe scharf zeichnen kann.
//!
//! Was fertig aufgebaut ist, kopiert das Spiel in seinen Hintergrund und lässt es in den folgenden Bildern weg.
//! Diese Einträge behalten wir in `kept`; der Hintergrund ohne sie steht in `base`.

use crate::{cpu::*, game, hud::{sprite, Patch}, view::{letter, upper}};
use serde::Serialize;
use std::collections::HashMap;

const W: usize = 640;
const SIZE: usize = 640 * 480;

/// Text einer Zeile in einer Farbe. `y` ist die Grundlinie, `height` die Höhe der Großbuchstaben, `alphabet` die Breite
/// von A bis Z in der Schrift des Spiels.
#[derive(Serialize, Clone, PartialEq, Debug)]
pub struct Run { pub x: i32, pub y: i32, pub width: i32, pub height: i32, pub alphabet: i32, pub colour: u8, pub text: String }

#[derive(Serialize, Clone, PartialEq, Debug)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Shape {
    Box { x: i32, y: i32, width: i32, height: i32, colour: u8, flags: u16 },
    /// `prose`: Fließtext mit kleinen Buchstaben und keine Beschriftung, auch solange erst sein Anfang dasteht.
    Text { runs: Vec<Run>, flags: u16, prose: bool },
    Sprite { x: i32, y: i32, width: i32, height: i32, id: u32, colour: u8, flags: u16 },
    /// Laserstrahl: Dreieck vom Projektor zu einer Strecke.
    Ray { x1: i32, y1: i32, x2: i32, y2: i32, colour: u8 },
    Line { x1: i32, y1: i32, x2: i32, y2: i32, colour: u8, flags: u16 },
    Triangle { points: [i32; 6], colour: u8, flags: u16 },
    Noise { x: i32, y: i32, width: i32, height: i32 },
    /// Was eine Funktion des Spiels selbst gemalt hat; die Bildpunkte stehen in `Menu::pictures`.
    Picture { picture: usize },
}

#[derive(Serialize, Clone, PartialEq, Debug)]
pub struct Item {
    #[serde(flatten)]
    pub shape: Shape,
    /// Nur dieser Ausschnitt gilt (links, oben, rechts, unten).
    pub clip: Option<[i32; 4]>,
    #[serde(skip)]
    pixels: Option<Patch>,
}

#[derive(Serialize, Clone, Default)]
pub struct Menu {
    pub items: Vec<Item>,
    /// Woher die Laserstrahlen kommen.
    pub origin: [i32; 2],
    pub pictures: Vec<Patch>,
}

#[derive(Default)]
pub struct State {
    /// Hintergrund des Spiels, wie wir ihn zuletzt gesehen haben, und derselbe ohne `kept`.
    known: Vec<u8>,
    pub base: Vec<u8>,
    kept: Vec<Item>,
    /// Im laufenden Bild übernommen; gilt ab dem nächsten, denn in diesem steht es noch in `items`.
    fresh: Vec<Item>,
    items: Vec<Item>,
    /// Läuft gerade: Eintrag, Schrift, Text und Stelle darin.
    at: u32,
    text: Option<(u32, Vec<u8>, usize)>,
    before: Vec<u8>,
    /// Neue Symbole seit dem letzten Abholen.
    pub sprites: Vec<(u32, Patch)>,
    seen: HashMap<u32, ()>,
    pub drawn: Option<Menu>,
    /// Im letzten Bild wurde noch etwas aufgebaut.
    pub building: bool,
    letters: usize,
    /// In dieser Liste steht die Detailstufe des Spiels; siehe `view::is_detail`.
    pub detail: bool,
}

fn short(c: &mut Cpu, a: u32) -> i32 { c.rd16(a) as i16 as i32 }
fn buffer(c: &mut Cpu, pointer: u32) -> Option<u32> {
    let (at, w, h) = (c.rd32(pointer), c.rd32(game::SCREEN), c.rd32(game::SCREEN + 4));
    (at != 0 && w == 640 && h == 480).then_some(at)
}
fn hash(p: &Patch) -> u32 {
    p.pixels.iter().zip(&p.mask).fold(0x811c_9dc5 ^ p.width as u32, |h, (&a, &b)| (h ^ a as u32 ^ (b as u32) << 8).wrapping_mul(0x0100_0193))
}
/// Unterschiede zweier Bilder als Ausschnitt; `None`, wenn sie gleich sind.
fn difference(old: &[u8], new: &[u8]) -> Option<Patch> {
    let (mut x1, mut y1, mut x2, mut y2) = (W, 480, 0, 0);
    for y in 0..480 {
        let (a, b) = (&old[y * W..][..W], &new[y * W..][..W]);
        if a == b { continue; }
        x1 = x1.min(a.iter().zip(b).position(|(a, b)| a != b).unwrap());
        x2 = x2.max(a.iter().zip(b).rposition(|(a, b)| a != b).unwrap() + 1);
        y1 = y1.min(y);
        y2 = y + 1;
    }
    if x2 == 0 { return None; }
    let mut p = Patch { x: x1 as i32, y: y1 as i32, width: x2 - x1, height: y2 - y1, ..Default::default() };
    for y in y1..y2 { for i in y * W + x1..y * W + x2 { p.pixels.push(new[i]); p.mask.push((new[i] != old[i]) as u8); } }
    Some(p)
}

/// `new` über `old`.
fn merge(old: &Patch, new: &Patch) -> Patch {
    let (x, y) = (old.x.min(new.x), old.y.min(new.y));
    let end = |p: &Patch| (p.x + p.width as i32, p.y + p.height as i32);
    let (width, height) = ((end(old).0.max(end(new).0) - x) as usize, (end(old).1.max(end(new).1) - y) as usize);
    let mut p = Patch { x, y, width, height, pixels: vec![0; width * height], mask: vec![0; width * height] };
    for part in [old, new] {
        for (i, _) in part.mask.iter().enumerate().filter(|m| *m.1 != 0) {
            let at = ((part.y - y) as usize + i / part.width) * width + (part.x - x) as usize + i % part.width;
            (p.pixels[at], p.mask[at]) = (part.pixels[i], 1);
        }
    }
    p
}

impl Item {
    fn new(shape: Shape) -> Item { Item { shape, clip: None, pixels: None } }
    /// Links, oben, rechts, unten.
    fn bounds(&self) -> [i32; 4] {
        let around = |p: &[(i32, i32)]| [p.iter().map(|p| p.0).min().unwrap(), p.iter().map(|p| p.1).min().unwrap(), p.iter().map(|p| p.0).max().unwrap() + 1, p.iter().map(|p| p.1).max().unwrap() + 1];
        let b = match &self.shape {
            Shape::Box { x, y, width, height, .. } | Shape::Sprite { x, y, width, height, .. } | Shape::Noise { x, y, width, height } => [*x, *y, x + width, y + height],
            Shape::Text { runs, .. } => runs.iter().fold([i32::MAX, i32::MAX, i32::MIN, i32::MIN], |b, r| [b[0].min(r.x), b[1].min(r.y - r.height), b[2].max(r.x + r.width), b[3].max(r.y)]),
            Shape::Ray { x1, y1, x2, y2, .. } | Shape::Line { x1, y1, x2, y2, .. } => around(&[(*x1, *y1), (*x2, *y2)]),
            Shape::Triangle { points: p, .. } => around(&[(p[0], p[1]), (p[2], p[3]), (p[4], p[5])]),
            Shape::Picture { .. } => self.pixels.as_ref().map_or([0; 4], |p| [p.x, p.y, p.x + p.width as i32, p.y + p.height as i32]),
        };
        self.clip.map_or(b, |c| cut(b, c))
    }
}
fn cut(a: [i32; 4], b: [i32; 4]) -> [i32; 4] { [a[0].max(b[0]), a[1].max(b[1]), a[2].min(b[2]), a[3].min(b[3])] }
fn empty(a: [i32; 4]) -> bool { a[0] >= a[2] || a[1] >= a[3] }

impl State {
    /// Vor dem Malen der Liste: Hat das Spiel seinen Hintergrund selbst geändert?
    pub fn begin(&mut self, c: &mut Cpu) {
        self.items.clear();
        self.detail = false;
        self.at = 0;
        self.text = None;
        let (Some(back), Some(screen)) = (buffer(c, game::BACKGROUND), buffer(c, game::WSCREEN)) else { self.known.clear(); return };
        let back = c.slice(back, SIZE).to_vec();
        if self.known.len() != SIZE { self.known = back.clone(); self.base = back.clone(); self.kept.clear(); }
        else if back != self.known {
            let changed: Vec<bool> = back.iter().zip(&self.known).map(|(a, b)| a != b).collect();
            for (i, _) in changed.iter().enumerate().filter(|c| *c.1) { self.base[i] = back[i]; }
            self.kept.retain(|item| {
                let [x1, y1, x2, y2] = cut(item.bounds(), [0, 0, 640, 480]);
                let (mut hit, mut all) = (0, 0);
                for y in y1..y2 { for x in x1..x2 { all += 1; hit += changed[y as usize * W + x as usize] as usize; } }
                hit * 20 <= all
            });
            self.known = back;
        }
        self.before = c.slice(screen, SIZE).to_vec();
        if let Some(p) = difference(&self.known, &self.before) { self.picture(p); }
    }
    fn picture(&mut self, p: Patch) { self.items.push(Item { shape: Shape::Picture { picture: 0 }, clip: None, pixels: Some(p) }); }

    /// Vor jedem Eintrag der Liste.
    pub fn item(&mut self, c: &mut Cpu, at: u32) {
        self.at = at;
        self.text = None;
        if self.known.is_empty() { return; }
        let (kind, flags) = (c.rd8(at + 0x17), c.rd16(at + 0x18));
        let v: [i32; 6] = std::array::from_fn(|i| short(c, at + 2 * i as u32));
        let colour = c.rd8(at + 8);
        let [x, y, width, height, ..] = v;
        let shape = match kind {
            1 => Shape::Box { x, y, width, height, colour, flags },
            2 => {
                let font = c.rd32(at + 0x10);
                let mut text = vec![];
                for a in c.rd32(at + 0xc).. { let b = c.rd8(a); if b == 0 || text.len() > 20_000 { break; } text.push(b); }
                let prose = prose(&text);
                self.text = Some((font, text, 0));
                Shape::Text { runs: vec![], flags, prose }
            }
            4 => { self.keep(cut([x, y, x + width, y + height], [0, 0, 640, 480])); return; }
            5 => {
                let p = sprite(c, c.peek(at + 4));
                let id = hash(&p);
                let s = Shape::Sprite { x, y, width: p.width as i32, height: p.height as i32, id, colour, flags };
                if self.seen.insert(id, ()).is_none() { self.sprites.push((id, p)); }
                s
            }
            6 => Shape::Ray { x1: x, y1: y, x2: width, y2: height, colour },
            7 => {
                // Was bis hierher übernommen wurde, stammt aus der Liste und nicht von der Funktion
                if let Some(b) = buffer(c, game::BACKGROUND) { self.known.copy_from_slice(c.slice(b, SIZE)); }
                if let Some(s) = buffer(c, game::WSCREEN) { self.before.clear(); self.before.extend_from_slice(c.slice(s, SIZE)); }
                return;
            }
            8 => Shape::Noise { x, y, width, height },
            9 | 10 => Shape::Line { x1: x, y1: y, x2: width, y2: height, colour, flags },
            11 => Shape::Triangle { points: v, colour: c.rd8(at + 12), flags },
            _ => return,
        };
        self.items.push(Item::new(shape));
    }
    /// Nach einer Funktion, die das Spiel aus der Liste heraus selbst malen ließ.
    pub fn painted(&mut self, c: &mut Cpu) {
        let Some(s) = buffer(c, game::WSCREEN).filter(|_| self.before.len() == SIZE) else { return };
        if let Some(p) = difference(&self.before, c.slice(s, SIZE)) { self.picture(p); }
        // Manche malen gleich in den Hintergrund, etwa den Körper in den Kältekammern; jedes Bild ändert nur ein
        // paar Punkte, darum wächst daraus ein einziges Bildstück
        let Some(back) = buffer(c, game::BACKGROUND) else { return };
        let back = c.slice(back, SIZE);
        let Some(p) = difference(&self.known, back) else { return };
        self.known.copy_from_slice(back);
        let near = |i: &Item| matches!(i.shape, Shape::Picture { .. }) && i.clip.is_none() && !empty(cut(i.bounds(), [p.x, p.y, p.x + p.width as i32, p.y + p.height as i32]));
        match self.kept.iter_mut().find(|i| near(i)) {
            Some(old) => old.pixels = old.pixels.take().map(|o| merge(&o, &p)),
            None => self.kept.push(Item { shape: Shape::Picture { picture: 0 }, clip: None, pixels: Some(p) }),
        }
    }
    /// Ein Zeichen wird gemalt: Bild und Lage in den Registern, Farbe in ECX oder die der Schrift.
    pub fn glyph(&mut self, c: &mut Cpu, one_colour: bool) {
        let Some((font, text, pos)) = &mut self.text else { return };
        let (entry, x, y) = (c.r[EBX], c.r[EAX] as i32, c.r[EDX] as i32);
        let number = entry.wrapping_sub(*font) / 6 + 31;
        if number > 255 { return; }
        // Die Schrift kennt oft nur Großbuchstaben; im Text steht, was gemeint war.
        let mut k = *pos;
        while k < text.len() && text[k] < 32 { k += if text[k] == 14 { 2 } else { 1 }; }
        let same = |b: u8| b as u32 == number || upper(b) as u32 == number;
        if k < text.len() && !same(text[k]) && number != b'-' as u32 { while k < text.len() && !same(text[k]) { k += 1; } }
        let byte = if k < text.len() && same(text[k]) { *pos = k + 1; text[k] } else { number as u8 };
        let (font, wide) = (*font, c.rd8(entry + 4) as i32);
        let colour = if one_colour { c.r[ECX] as u8 } else { usual(&sprite(c, entry)) };
        // Höhe und Grundlinie eines großen A
        let a = sprite(c, font + (b'A' as u32 - 31) * 6);
        let full: Vec<usize> = (0..a.height).filter(|&r| a.mask[r * a.width..][..a.width].contains(&1)).collect();
        let (top, end) = (full.first().copied().unwrap_or(0) as i32, full.last().copied().unwrap_or(0) as i32 + 1);
        let alphabet = (b'A'..=b'Z').map(|l| c.rd8(font + (l as u32 - 31) * 6 + 4) as i32).sum();
        let Some(Item { shape: Shape::Text { runs, .. }, .. }) = self.items.last_mut() else { return };
        match runs.last_mut() {
            // Kleine Buchstaben setzt das Spiel etwas tiefer, sie gehören trotzdem in dieselbe Zeile
            Some(r) if (r.y - y - end).abs() <= 3 && (r.x + r.width - x).abs() <= 1 && (r.colour == colour || byte == b' ') => { r.text.push(letter(byte)); r.width = x + wide - r.x; r.y = r.y.min(y + end); }
            _ => runs.push(Run { x, y: y + end, width: wide, height: end - top, alphabet, colour, text: letter(byte).into() }),
        }
    }
    /// Das Spiel übernimmt einen Ausschnitt in den Hintergrund.
    fn keep(&mut self, area: [i32; 4]) {
        if empty(area) { return; }
        for item in &self.items {
            let clip = cut(item.bounds(), area);
            if empty(clip) || matches!(&item.shape, Shape::Ray { .. }) { continue; }
            let kept = Item { clip: (clip != item.bounds() || item.clip.is_some()).then_some(clip), ..item.clone() };
            if !self.kept.contains(&kept) && !self.fresh.contains(&kept) { self.fresh.push(kept); }
        }
    }
    pub fn end(&mut self, c: &mut Cpu) {
        if self.known.is_empty() { return; }
        if let Some(back) = buffer(c, game::BACKGROUND) { self.known.copy_from_slice(c.slice(back, SIZE)); }
        // Laser oder Texte, die noch länger werden
        let letters = self.items.iter().map(|i| match &i.shape { Shape::Text { runs, .. } => runs.iter().map(|r| r.text.len()).sum(), _ => 0 }).sum();
        self.building = letters > std::mem::replace(&mut self.letters, letters) || self.items.iter().any(|i| matches!(&i.shape, Shape::Ray { .. }));
        let mut menu = Menu { origin: [short(c, game::PROJECTOR), short(c, game::PROJECTOR + 2)], ..Default::default() };
        for item in self.kept.iter().chain(&self.items) {
            if matches!(&item.shape, Shape::Text { runs, .. } if runs.is_empty()) { continue; }
            let mut item = item.clone();
            if let (Shape::Picture { picture }, Some(p)) = (&mut item.shape, item.pixels.take()) { *picture = menu.pictures.len(); menu.pictures.push(p); }
            menu.items.push(item);
        }
        for new in self.fresh.drain(..) {
            // Ein Text, der beim Übernehmen erst halb dastand
            if let Shape::Text { runs, .. } = &new.shape { if let Some(r) = runs.first() { self.kept.retain(|k| !matches!(&k.shape, Shape::Text { runs, .. } if runs.first().is_some_and(|o| o.x == r.x && o.y == r.y))); } }
            self.kept.push(new);
        }
        self.drawn = Some(menu);
    }
}

fn prose(text: &[u8]) -> bool {
    let mut colour = false; // nach 14 steht die Nummer einer Farbe
    text.iter().any(|&b| !std::mem::replace(&mut colour, b == 14) && b.is_ascii_lowercase())
}

/// Die häufigste Farbe eines Zeichens.
fn usual(p: &Patch) -> u8 {
    let mut n = [0u16; 256];
    for (&c, &m) in p.pixels.iter().zip(&p.mask) { n[c as usize] += m as u16; }
    (0..=255u8).max_by_key(|&i| n[i as usize]).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn prose_has_small_letters() {
        assert!(prose(b"\x0e\x02London: Zivil"));
        assert!(!prose(b"REF:"));
        assert!(!prose(b"\x0eaKURZ"));
    }
    #[test]
    fn difference_and_merge() {
        let (old, mut new) = (vec![0; SIZE], vec![0; SIZE]);
        (new[2 * W + 3], new[4 * W + 5]) = (7, 9);
        let a = difference(&old, &new).unwrap();
        assert_eq!((a.x, a.y, a.width, a.height), (3, 2, 3, 3));
        assert_eq!(a.mask.iter().filter(|&&m| m == 1).count(), 2);
        let b = Patch { x: 5, y: 4, width: 2, height: 1, pixels: vec![1, 2], mask: vec![1, 0] };
        let m = merge(&a, &b);
        assert_eq!((m.x, m.y, m.width, m.height), (3, 2, 4, 3));
        assert_eq!((m.pixels[0], m.pixels[2 * 4 + 2], m.mask[2 * 4 + 3]), (7, 1, 0));
        assert!(difference(&new, &new).is_none());
    }
}
