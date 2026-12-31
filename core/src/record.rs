// SPDX-FileCopyrightText: 2026 Patrick Pohl
// SPDX-License-Identifier: GPL-3.0-only
//! Zeichnung für die Grafikkarte: Statt Dreiecke, Linien und Figuren Punkt für Punkt zu malen, schreiben wir auf, was das
//! Spiel zeichnen will, in seiner Reihenfolge. Texturen und Figuren liegen dazu auf Seiten von 256 mal 256 Punkten, die
//! alle Zeichner gemeinsam in einem `Store` führen und die Oberfläche nur einmal bekommt.

use crate::{cpu::*, game, hud, space::{self, Space, NOWHERE}};
use std::{collections::HashMap, sync::Mutex};

/// Seiten, die die Grafikkarte gleichzeitig hält; so viele davon höchstens für Figuren.
pub const PAGES: usize = 64;
const SPRITE_PAGES: usize = 28;
const SIDE: usize = 256;
/// Teile eines Bildpunkts (von 640 mal 480), in denen Ecken angegeben sind.
const PARTS: f32 = 16.0;

// Womit eine Fläche gefüllt ist; ohne TEXTURED mit einer Farbe
const TEXTURED: u8 = 1;
/// Farbe 0 ist durchsichtig.
const KEYED: u8 = 2;
/// Hell nach dem Wert der Ecken.
const SHADED: u8 = 4;
/// Halb durchsichtig.
const GHOST: u8 = 8;
/// Zur Hälfte mit der Farbe gemischt.
const TINTED: u8 = 16;
/// Dunkelt ab, was dahinter liegt; wie stark, sagt die Textur oder die Farbe.
const DARKEN: u8 = 32;
/// Glas: Nur die dunklen Farben 0 bis 12 sind halb durchsichtig.
const GLASS: u8 = 64;
/// Eine Figur und keine Fläche.
const FIGURE: u8 = 128;
/// Ein rundes Licht; die Farbe ist 1 für Rot oder 2 für Blau. Ohne Textur gibt es diese Mischung sonst nicht.
const BEACON: u8 = GHOST | TINTED | FIGURE;
/// Schalter einer Figur beim zweiten Zeichner: Helligkeit nach der Tabelle.
const DIMMED: u16 = 0x800;

/// Ein neues Stück einer Seite.
pub struct Upload { pub page: u8, pub x: u8, pub y: u8, pub width: u16, pub height: u16, pub pixels: Vec<u8> }

#[derive(Clone, Copy, PartialEq)]
enum Use { Free, Texture(u64), Sprites }
struct Shelf { page: usize, y: usize, height: usize, x: usize }
struct Pages { used: [Use; PAGES], seen: [u32; PAGES], turn: u32, textures: HashMap<u64, u8>, sprites: HashMap<u64, Stored>, shelves: Vec<Shelf>, new: Vec<Upload>, city: u64, houses: Option<Vec<u8>> }
/// Seite und Ecke einer Figur und die mittlere Farbe ihrer Punkte (0 bis 1).
#[derive(Clone, Copy)]
struct Stored { page: u8, x: u8, y: u8, colour: [f32; 3] }

pub struct Store(Mutex<Pages>);
impl Default for Store { fn default() -> Self { Store(Mutex::new(Pages { used: [Use::Free; PAGES], seen: [0; PAGES], turn: 0, textures: HashMap::new(), sprites: HashMap::new(), shelves: vec![], new: vec![], city: 0, houses: None })) } }

fn hash(data: &[u8], seed: u64) -> u64 {
    data.chunks(8).fold(seed ^ 0x9e3779b97f4a7c15, |h, c| { let mut b = [0; 8]; b[..c.len()].copy_from_slice(c); (h ^ u64::from_le_bytes(b)).wrapping_mul(0xff51afd7ed558ccd).rotate_left(29) })
}

impl Pages {
    /// Eine Seite, die gerade niemand braucht: frei oder am längsten nicht benutzt.
    fn vacate(&mut self) -> usize {
        let i = (0..PAGES).filter(|&i| self.used[i] != Use::Sprites).min_by_key(|&i| (self.used[i] != Use::Free, self.seen[i])).unwrap_or(0);
        if let Use::Texture(h) = self.used[i] { self.textures.remove(&h); }
        self.seen[i] = self.turn;
        i
    }
    fn place(&mut self, width: usize, height: usize) -> (usize, usize, usize) {
        if let Some(s) = self.shelves.iter_mut().filter(|s| s.height >= height && s.height <= height + height / 3 + 2 && s.x + width <= SIDE).min_by_key(|s| s.height) {
            s.x += width;
            return (s.page, s.x - width, s.y);
        }
        // Neue Reihe unter der letzten einer Seite, sonst eine neue Seite
        let mut ends = HashMap::new();
        for s in &self.shelves { let e = ends.entry(s.page).or_insert(0); *e = (*e).max(s.y + s.height); }
        let (page, y) = ends.into_iter().filter(|e| e.1 + height <= SIDE).min().unwrap_or_else(|| {
            if self.used.iter().filter(|u| **u == Use::Sprites).count() >= SPRITE_PAGES {
                // Alles voll: von vorn, was noch gebraucht wird, kommt gleich wieder
                self.sprites.clear();
                self.shelves.clear();
                for u in &mut self.used { if *u == Use::Sprites { *u = Use::Free; } }
            }
            let i = self.vacate();
            self.used[i] = Use::Sprites;
            (i, 0)
        });
        self.shelves.push(Shelf { page, y, height, x: width });
        (page, 0, y)
    }
}

impl Store {
    fn texture(&self, data: &[u8]) -> u8 {
        let h = hash(data, 0);
        let p = &mut *self.0.lock().unwrap();
        let i = match p.textures.get(&h) {
            Some(&i) => i,
            None => {
                let i = p.vacate();
                p.used[i] = Use::Texture(h);
                p.textures.insert(h, i as u8);
                p.new.push(Upload { page: i as u8, x: 0, y: 0, width: SIDE as u16, height: SIDE as u16, pixels: data.to_vec() });
                i as u8
            }
        };
        p.seen[i as usize] = p.turn;
        i
    }
    fn sprite(&self, key: u64, make: impl FnOnce() -> (usize, usize, Vec<u8>, [f32; 3])) -> Stored {
        let p = &mut *self.0.lock().unwrap();
        if let Some(&s) = p.sprites.get(&key) { return s; }
        let (width, height, pixels, colour) = make();
        let (page, x, y) = p.place(width, height);
        let s = Stored { page: page as u8, x: x as u8, y: y as u8, colour };
        p.sprites.insert(key, s);
        p.new.push(Upload { page: s.page, x: s.x, y: s.y, width: width as u16, height: height as u16, pixels });
        s
    }
    /// Was die Oberfläche noch nicht kennt.
    pub fn news(&self) -> Vec<Upload> { std::mem::take(&mut self.0.lock().unwrap().new) }
    /// Die Häuser, wenn sie sich seit dem letzten Mal geändert haben.
    pub fn houses(&self) -> Option<Vec<u8>> { self.0.lock().unwrap().houses.take() }
    /// Schaut nach, ob die Stadt noch dieselbe ist.
    pub fn build(&self, c: &mut Cpu) {
        let city = space::city(c);
        let h = hash(&city, 1);
        let p = &mut *self.0.lock().unwrap();
        if std::mem::replace(&mut p.city, h) != h { p.houses = Some(city); }
    }
}

/// Zeichnung eines Bilds. Je Ecke 24 Bytes: X, Y in 16teln, U, V und Helligkeit in 256teln (32 ist normal), Seite, Art,
/// Farbe, ob es sich bewegt, die Grenzen der Textur (U, V kleinste und größte), die Tiefe, die Nummer des Hauses und 2 leere
/// Bytes, alles in dieser Reihenfolge.
pub struct Record<'a> { pub vertices: Vec<u8>, store: &'a Store, textures: HashMap<u32, u8>, scale: f32, width: f32, size: Option<[f32; 6]>, dark: u8, palette: [u8; 768], pub space: Space }

struct Point { x: f32, y: f32, u: f32, v: f32, s: f32, deep: i16 }

impl<'a> Record<'a> {
    /// `scale`: so viele Punkte des Spiels sind einer von `width` mal 480.
    pub fn new(store: &'a Store, scale: f32, width: u32, palette: &[u8; 768]) -> Record<'a> {
        store.0.lock().unwrap().turn += 1;
        // Farbe 0 heißt auf unseren Seiten durchsichtig; schwarze Punkte einer Figur bekommen das nächste Schwarz
        let dark = (1..=255u8).min_by_key(|&i| palette[i as usize * 3..][..3].iter().map(|&v| v as u32).sum::<u32>()).unwrap_or(1);
        Record { vertices: Vec::with_capacity(1 << 19), store, textures: HashMap::new(), scale, width: width as f32, size: None, dark, palette: *palette, space: Space::default() }
    }

    fn triangle(&mut self, p: [&Point; 3], page: u8, kind: u8, colour: u8, bounds: [u8; 4]) {
        for (at, most) in [(p.map(|p| p.x), self.width), (p.map(|p| p.y), 480.0)] {
            if at.iter().all(|&v| v < 0.0) || at.iter().all(|&v| v > most * self.scale) { return; }
        }
        for p in p {
            for v in [p.x, p.y] { self.vertices.extend(((v * PARTS / self.scale).round().clamp(-32768.0, 32767.0) as i16).to_le_bytes()); }
            for v in [p.u, p.v, p.s] { self.vertices.extend(((v * 256.0).round().clamp(0.0, 65535.0) as u16).to_le_bytes()); }
            self.vertices.extend([page, kind, colour, self.space.part]);
            self.vertices.extend(bounds);
            self.vertices.extend(p.deep.to_le_bytes());
            self.vertices.extend((self.space.house as u32).to_le_bytes());
        }
    }

    /// Ein Dreieck des Spiels: Ecken in EAX, EDX, EBX.
    pub fn poly(&mut self, c: &mut Cpu) {
        let (mode, mut colour) = (c.rd8(game::VECTOR_MODE), c.rd8(game::VECTOR_COLOUR));
        let mut p = [EAX, EDX, EBX].map(|r| {
            let at = c.r[r];
            let v = |i: u32| c.peek(at + i * 4) as i32 as f32;
            Point { x: v(0), y: v(1), u: v(2) / 65536.0 + 0.5, v: v(3) / 65536.0 + 0.5, s: v(4) / 65536.0, deep: NOWHERE }
        });
        // Von hinten sieht man eine Fläche nicht
        if (p[2].y - p[1].y) * (p[1].x - p[0].x) - (p[2].x - p[1].x) * (p[1].y - p[0].y) <= 0.0 { return; }
        let kind = match mode {
            0 | 1 => 0,
            2 => TEXTURED,
            3 => TEXTURED | KEYED,
            4 => SHADED,
            5 | 7 | 11 | 27 => TEXTURED | SHADED,
            6 | 8 => TEXTURED | SHADED | KEYED,
            9 => TEXTURED | KEYED | DARKEN,
            10 => TEXTURED | KEYED | DARKEN | TINTED,
            12 | 13 => TEXTURED | TINTED,
            14 | 15 => GHOST,
            16 | 17 => SHADED | GHOST,
            18 | 19 => TEXTURED | GHOST,
            20 | 21 => TEXTURED | SHADED | GHOST,
            22 | 23 => TEXTURED | KEYED | GHOST,
            24 | 25 => TEXTURED | SHADED | KEYED | GHOST,
            26 => TEXTURED | SHADED | GLASS,
            _ => return,
        };
        if mode == 1 { colour = p[0].s as u8; }
        if self.space.special && kind & (GHOST | TEXTURED) == GHOST { let at = colour as usize * 3; self.space.beam([0, 1, 2].map(|k| self.palette[at + k] as f32 / 255.0)); }
        if matches!(mode, 7 | 8 | 11) { for p in &mut p { p.s = colour as f32; } }
        let (mut page, mut bounds) = (0, [0; 4]);
        if kind & TEXTURED != 0 {
            let map = c.peek(game::VECTOR_MAP);
            page = match self.textures.get(&map) { Some(&i) => i, None => { let i = self.store.texture(c.slice(map, SIDE * SIDE)); self.textures.insert(map, i); i } };
            let ends = |f: fn(&Point) -> f32| { let v = [f(&p[0]), f(&p[1]), f(&p[2])]; (v.iter().fold(255.0f32, |a, &b| a.min(b)).max(0.0) as u8, v.iter().fold(0.0f32, |a, &b| a.max(b)).min(255.0) as u8) };
            let (u, v) = (ends(|p| p.u), ends(|p| p.v));
            bounds = [u.0, v.0, u.1, v.1];
        }
        for p in &mut p { p.deep = self.space.depth(p.x as i32, p.y as i32); }
        if p.iter().any(|p| p.deep == NOWHERE) { for p in &mut p { p.deep = NOWHERE; } }
        self.triangle([&p[0], &p[1], &p[2]], page, kind, colour, bounds);
    }

    /// Eine Linie: Enden in EAX, EDX; ein Punkt breit.
    pub fn line(&mut self, c: &mut Cpu) {
        let end = |r: usize| (c.peek(c.r[r]) as i32 as f32, c.peek(c.r[r] + 4) as i32 as f32);
        let (a, b) = (end(EAX), end(EDX));
        self.stroke(a, b, c.peek(game::VECTOR_COLOUR) as u8, 0);
    }
    fn stroke(&mut self, a: (f32, f32), b: (f32, f32), colour: u8, kind: u8) {
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let half = self.scale * 0.5 / dx.hypot(dy).max(0.01);
        let (nx, ny) = (-dy * half, dx * half);
        let at = |p: (f32, f32), k: f32| Point { x: p.0 + self.scale * 0.5 + nx * k, y: p.1 + self.scale * 0.5 + ny * k, u: 0.0, v: 0.0, s: 32.0, deep: NOWHERE };
        let p = [at(a, 1.0), at(a, -1.0), at(b, 1.0), at(b, -1.0)];
        self.triangle([&p[0], &p[1], &p[2]], 0, kind, colour, [0; 4]);
        self.triangle([&p[2], &p[1], &p[3]], 0, kind, colour, [0; 4]);
    }
    /// Ein gefülltes Rechteck.
    pub fn block(&mut self, [x, y, width, height]: [f32; 4], colour: u8, ghost: bool) { self.quad([x, y, width, height], [0.0; 4], 0, if ghost { GHOST } else { 0 }, colour, 32.0) }

    fn quad(&mut self, [x, y, width, height]: [f32; 4], [u0, v0, u1, v1]: [f32; 4], page: u8, kind: u8, colour: u8, s: f32) {
        let deep = if kind & FIGURE != 0 { self.space.flat() } else { NOWHERE };
        let p = [(x, y, u0, v0), (x + width, y, u1, v0), (x, y + height, u0, v1), (x + width, y + height, u1, v1)].map(|(x, y, u, v)| Point { x, y, u, v, s, deep });
        let bounds = [u0.min(u1) as u8, v0.min(v1) as u8, (u0.max(u1) - 1.0) as u8, (v0.max(v1) - 1.0) as u8];
        self.triangle([&p[0], &p[1], &p[2]], page, kind, colour, bounds);
        self.triangle([&p[2], &p[1], &p[3]], page, kind, colour, bounds);
    }

    /// Merkt sich die Größe, in der die nächsten Figuren gemalt werden: Lage in EAX und EDX, Größe der Figur in EBX und ECX,
    /// die auf dem Bildschirm auf dem Stapel.
    pub fn size(&mut self, c: &mut Cpu) {
        let sp = c.r[ESP];
        self.size = Some([c.r[EAX], c.r[EDX], c.r[EBX], c.r[ECX], c.peek(sp + 4), c.peek(sp + 8)].map(|v| v as i32 as f32));
    }
    /// Ein Teil einer Figur in dieser Größe; EAX und EDX sind sein Platz in der Figur, EBX sein Eintrag.
    pub fn sized(&mut self, c: &mut Cpu) {
        let Some([x, y, from_x, from_y, to_x, to_y]) = self.size else { return };
        let (kx, ky) = (to_x / from_x.max(1.0), to_y / from_y.max(1.0));
        let flags = c.rd16(game::SPRITE_FLAGS);
        // Die Tabelle, durch die das Spiel die Farben schickt, ist eine Zeile der Helligkeiten
        let row = c.rd32(game::SPRITE_SHADE).wrapping_sub(game::SHADES) / 256;
        let plain = flags & (8 | DIMMED) == 0 || row > 63;
        let at = [x + c.r[EAX] as i32 as f32 * kx, y + c.r[EDX] as i32 as f32 * ky];
        self.figure(c, at, [kx, ky], flags, if flags & 4 != 0 || plain { 32.0 } else { row as f32 }, flags & 4 != 0);
    }
    /// Ein Bild an EAX, EDX, das das Spiel ohne eigene Größe malt; `factor` mal so groß wie seine Punkte.
    pub fn plain(&mut self, c: &mut Cpu, factor: f32) {
        let (at, flags) = ([c.r[EAX] as i32 as f32, c.r[EDX] as i32 as f32], c.rd16(game::SPRITE_FLAGS));
        // Ohne eigene Größe malt das Spiel im Einsatz nur, was über allem liegt: die Nummern der Agenten
        let part = self.space.part;
        if part == 0 { self.space.part = space::LABEL; }
        self.figure(c, at, [self.scale * factor; 2], flags, 32.0, flags & 0xc != 0);
        self.space.part = part;
    }
    fn figure(&mut self, c: &mut Cpu, [x, y]: [f32; 2], [kx, ky]: [f32; 2], flags: u16, shade: f32, ghost: bool) {
        let entry = c.r[EBX];
        let (data, width, height) = (c.rd32(entry), c.rd8(entry + 4) as usize, c.rd8(entry + 5) as usize);
        if width == 0 || height == 0 { return; }
        let key = hash(c.slice(data, 48), (data as u64) << 32 | (width as u64) << 8 | height as u64);
        let dark = self.dark;
        // Ringsum bleibt ein durchsichtiger Rand, damit keine Nachbarn hereinscheinen
        let palette = self.palette;
        let Stored { page, x: u, y: v, colour } = self.store.sprite(key, || {
            let p = hud::sprite(c, entry);
            let (w, h) = ((width + 2).min(SIDE), (height + 2).min(SIDE));
            let mut pixels = vec![0; w * h];
            for y in 0..height.min(h - 2) { for x in 0..width.min(w - 2) {
                let i = y * width + x;
                if p.mask[i] != 0 { pixels[(y + 1) * w + x + 1] = if p.pixels[i] == 0 { dark } else { p.pixels[i] }; }
            } }
            let (mut sum, mut count) = ([0.0; 3], 0.0f32);
            for &p in pixels.iter().filter(|&&p| p != 0) { count += 1.0; for k in 0..3 { sum[k] += palette[p as usize * 3 + k] as f32 / 255.0; } }
            (w, h, pixels, sum.map(|v| v / count.max(1.0)))
        });
        // Feuer und durchscheinende Blitze beleuchten ihre Umgebung, grauer Rauch nicht
        if if self.space.fire { colour[0] > 0.35 && (colour[0] - colour[2] > 0.2 || colour[0] > 0.8) } else { ghost && colour[0] > 0.35 } { self.space.glow(x + width as f32 * kx * 0.5, y + height as f32 * ky * 0.5, height as f32 * ky, colour); }
        let (mut u0, mut u1, mut v0, mut v1) = (u as f32, (u as usize + (width + 2).min(SIDE)) as f32, v as f32, (v as usize + (height + 2).min(SIDE)) as f32);
        if flags & 1 != 0 { (u0, u1) = (u1, u0); }
        if flags & 2 != 0 { (v0, v1) = (v1, v0); }
        self.quad([x - kx, y - ky, (width + 2) as f32 * kx, (height + 2) as f32 * ky], [u0, v0, u1, v1], page, TEXTURED | KEYED | SHADED | FIGURE | if ghost { GHOST } else { 0 }, 0, shade);
        self.beacon();
    }

    /// Die beiden Lampen auf scharfem Sprengstoff, gleich nach ihm gemalt: Was davor steht, verdeckt sie.
    fn beacon(&mut self) {
        let Some(b) = self.space.reached.take() else { return };
        let Some((lamps, halo, _)) = self.space.camera().map(|k| b.place(k)) else { return };
        for (i, at) in lamps.into_iter().enumerate() { self.quad([at[0] - halo, at[1] - halo, halo * 2.0, halo * 2.0], [0.0, 0.0, 1.0, 1.0], 0, BEACON, i as u8 + 1, b.bright[i] * 32.0); }
        self.space.lights.push(b.light());
    }

    /// Was noch Punkt für Punkt im Bild gelandet ist, zeilenweise.
    pub fn rest(&mut self, start: usize, row: &[u8], width: usize) {
        let mut x = 0;
        while x < row.len() {
            let colour = row[x];
            let long = row[x..].iter().take_while(|&&v| v == colour).count().min(width - (start + x) % width);
            if colour != 0 { self.block([((start + x) % width) as f32, ((start + x) / width) as f32, long as f32 + self.scale - 1.0, self.scale], colour, false); }
            x += long;
        }
    }

    /// Farben, die in jeder Helligkeit gleich leuchten: Neon, Fenster, Schüsse.
    pub fn glowing(c: &Cpu, palette: &[u8; 768]) -> Vec<u8> {
        let light = |i: u8| palette[i as usize * 3..][..3].iter().map(|&v| v as u32).sum::<u32>();
        let half = c.slice(game::SHADES + 16 * 256, 256);
        (0..=255u8).map(|i| (light(i) > 60 && light(half[i as usize]) * 10 > light(i) * 8) as u8 * 255).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_page_is_sent_once() {
        let s = Store::default();
        let (a, b) = (vec![1; SIDE * SIDE], vec![2; SIDE * SIDE]);
        let first = s.texture(&a);
        assert_ne!(first, s.texture(&b));
        assert_eq!(first, s.texture(&a));
        assert_eq!((s.news().len(), s.news().len()), (2, 0));
    }

    #[test]
    fn sprites_never_overlap_and_leave_room_for_textures() {
        let s = Store::default();
        for i in 0..4000u64 {
            let (w, h) = (10 + i as usize % 37, 12 + i as usize % 29);
            s.sprite(i, || (w, h, vec![0; w * h], [0.0; 3]));
        }
        let p = s.0.lock().unwrap();
        assert!(p.used.iter().filter(|u| **u == Use::Sprites).count() <= SPRITE_PAGES);
        let mut taken = vec![false; PAGES * SIDE * SIDE];
        for u in p.new.iter().filter(|u| u.width > 0).take(1500) {
            for y in 0..u.height as usize { for x in 0..u.width as usize {
                let i = (u.page as usize * SIDE + u.y as usize + y) * SIDE + u.x as usize + x;
                assert!(!std::mem::replace(&mut taken[i], true));
            } }
        }
    }

    #[test]
    fn old_pages_make_room() {
        let s = Store::default();
        for i in 0..200u32 { s.0.lock().unwrap().turn += 1; s.texture(&vec![0; 8].into_iter().chain(i.to_le_bytes()).collect::<Vec<_>>()); }
        assert_eq!(s.0.lock().unwrap().textures.len(), PAGES);
    }

    #[test]
    fn only_front_faces_are_drawn() {
        let mut c = Cpu::new(crate::machine::MEMORY);
        for (i, (x, y)) in [(10, 10), (20, 10), (10, 20)].into_iter().enumerate() { c.wr32(0x900000 + i as u32 * 20, x); c.wr32(0x900004 + i as u32 * 20, y); }
        let store = Store::default();
        let mut r = Record::new(&store, 1.0, 640, &[0; 768]);
        (c.r[EAX], c.r[EDX], c.r[EBX]) = (0x900000, 0x900014, 0x900028);
        r.poly(&mut c);
        assert_eq!(r.vertices.len(), 72);
        assert_eq!(r.vertices[..4], [160, 0, 160, 0]);
        c.r.swap(EDX, EBX);
        r.poly(&mut c);
        assert_eq!(r.vertices.len(), 72);
    }
}
