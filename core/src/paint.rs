// SPDX-FileCopyrightText: 2026 Patrick Pohl
// SPDX-License-Identifier: GPL-3.0-only
//! Zwischenbilder: Das Spiel rechnet 16 Schritte je Sekunde und malt nach jedem ein Bild. Ein `Painter` ist ein zweiter
//! Prozessor mit einer Kopie des Speichers, auf der er nur die Malfunktion des Spiels laufen lässt, mit Kamera und Figuren
//! irgendwo zwischen zwei Schritten und auf Wunsch in doppelter Auflösung. Das Spiel selbst merkt davon nichts: Tempo,
//! Zufall und Regeln bleiben, wie sie sind.

use crate::{ail::Ail, beacon, crowd, cpu::*, game, machine::{BACK, FLAT_CS, FLAT_DS, MEMORY}, quick, record::{Record, Store}, zoom};

const PAGE: usize = 4096;
/// Puffer für Bilder in doppelter Auflösung, hinter dem Speicher des Spiels.
const LARGE: u32 = MEMORY as u32 + 4096;
/// Eigene Zeilentabelle für die Dreiecke: die des Spiels reicht nur für 576 Zeilen.
const LINES: u32 = LARGE + 0x150000;
const RAIN: u16 = 0x3fc;
const SPRITE: u16 = 0x3fb;
/// Ein paar Befehle, die ein Bild vergrößert malen: Größe einstellen, malen, Register zurück.
const STUB: u32 = LARGE + 0x1f0000;
const BACK_ID: u16 = 0xffff;
const STOP: u16 = 0x3fe;
const MOVIE: u16 = 0x3fd;
const GROUND: u16 = 0x3fa;
const HOUSE: u16 = 0x3f9;
const ROW: u16 = 0x3f8;
const THINGS: u16 = 0x3f7;
/// Für die Grafikkarte malt das Spiel in ein Bild, das viermal so breit und hoch ist: Seine Ecken liegen auf ganzen Punkten.
const FINE: usize = 4;
const CANVAS: usize = LARGE as usize + 0x200000;
const CANVAS_SIZE: usize = zoom::WIDEST as usize * 480 * FINE * FINE;
// Zeichner, deren Aufrufe wir dann aufschreiben
const TRIANGLE: u16 = 0x3e0;
const LINE: u16 = 0x3e1;
const SIZE: u16 = 0x3e2;
const SIZED: u16 = 0x3e3;
const IMAGE: u16 = 0x3e4;
const IMAGE_DOUBLE: u16 = 0x3e5;
const ITEM: u16 = 0x3e6;
const RECORDED: [(u32, u16); 11] = [(game::TRIANGLE, TRIANGLE), (game::TRIANGLE_SMOOTH, TRIANGLE), (game::LINE, LINE), (game::SPRITE_SIZE, SIZE), (game::FIGURE_SIZE, SIZE),
    (game::SPRITE_SIZED, SIZED), (game::FIGURE_SIZED, SIZED), (game::IMAGE, IMAGE), (game::IMAGE_DOUBLE, IMAGE_DOUBLE),
    (game::ITEMS[0], ITEM), (game::ITEMS[1], ITEM)];

#[derive(Clone, Copy, PartialEq)]
struct Pose { kind: u32, at: [i32; 3] }

/// Wo beim Malen alles steht.
#[derive(Clone, Default)]
pub struct Poses { camera: [i32; 4], eye: i32, scale: i32, things: Vec<Pose>, matrices: Vec<i32> }

fn int(c: &Cpu, a: u32) -> i32 { c.peek(a) as i32 }
impl Poses {
    pub fn read(c: &Cpu) -> Poses {
        let (things, small) = (c.peek(game::THINGS), c.peek(game::SMALL_THINGS));
        // Die kleinen Dinge zählt das Spiel rückwärts
        let all = (0..game::THING_COUNT).map(|i| things + i * game::THING_SIZE).chain((1..game::SMALL_THING_COUNT).map(|i| small.wrapping_sub(i * game::SMALL_THING_SIZE)));
        Poses {
            camera: game::CAMERA.map(|a| int(c, a)), eye: int(c, game::EYE_HEIGHT), scale: (c.peek(game::SCALE) & 0xffff) as i32,
            things: all.map(|t| Pose { kind: c.peek(t + 8) & 0xffff | (c.peek(t + 0x16) & 0xffff) << 16, at: [0x18, 0x1c, 0x20].map(|o| int(c, t + o)) }).collect(),
            matrices: (0..game::MATRIX_COUNT * 9).map(|i| int(c, game::MATRICES + i * 4)).collect(),
        }
    }
}

/// Ein Spielschritt: was sich im Speicher geändert hat und wie es im letzten Bild aussah.
pub struct Scene {
    pub pages: Vec<(u32, Box<[u8]>)>,
    pub r: [u32; 9],
    pub sel: [u16; 6],
    pub base: [u32; 6],
    pub desc: Vec<u32>,
    pub fpu: crate::fpu::Fpu,
    pub before: Poses,
    /// Hier wurde ein Stand geladen: `pages` ist der ganze Speicher, und davor gab es nichts.
    pub fresh: bool,
    /// Gewählte Überzeugte; sie bekommen einen Kreis.
    pub picked: Vec<u16>,
    /// Maßstab, den der Spieler gewählt hat.
    pub zoom: Option<f32>,
    /// Breite des Bilds für die Grafikkarte: 640 oder mehr. Selbst malt das Spiel nur 640.
    pub width: u32,
    pub palette: [u8; 768],
    /// Farben, die im Dunkeln leuchten; siehe `Record::glowing`.
    pub glowing: Vec<u8>,
    /// Spielzeit in Millisekunden, ab der dieser Schritt zu sehen ist, und seine Dauer.
    pub from: f64,
    pub step: f64,
}

impl Scene {
    pub fn take(c: &mut Cpu, before: Poses, picked: Vec<u16>, zoom: Option<f32>, width: u32, palette: [u8; 768], from: f64, step: f64) -> Scene {
        let pages = c.dirty.iter().enumerate().filter(|d| *d.1 != 0).map(|(i, _)| (i as u32, c.mem[i * PAGE..((i + 1) * PAGE + 4).min(c.mem.len())].into())).collect();
        c.dirty.fill(0);
        Scene { pages, r: c.r, sel: c.sel, base: c.base, desc: c.desc.clone(), fpu: c.fpu.clone(), before, fresh: false, picked, zoom, width, palette, glowing: Record::glowing(c, &palette), from, step }
    }
}

pub struct Painter { c: Cpu, clean: Vec<u8>, hooked: bool, factor: usize, limits: Vec<u32> }

impl Default for Painter { fn default() -> Self { Self::new() } }

impl Painter {
    pub fn new() -> Painter { Painter { c: Cpu::new(CANVAS + CANVAS_SIZE + PAGE), clean: vec![0; MEMORY + 16], hooked: false, factor: 1, limits: vec![] } }

    /// Übernimmt einen Spielschritt. Jeder Zeichner braucht alle, in ihrer Reihenfolge.
    pub fn follow(&mut self, s: &Scene) {
        if s.fresh { *self = Self::new(); }
        self.restore();
        for (page, data) in &s.pages {
            let at = *page as usize * PAGE;
            self.clean[at..at + data.len()].copy_from_slice(data);
            self.c.put(at as u32, data);
        }
        self.c.desc.clone_from(&s.desc);
        if !std::mem::replace(&mut self.hooked, true) {
            self.c.stop_at(game::PANEL, STOP);
            self.c.stop_at(game::MOVIE, MOVIE);
            self.c.stop_at(game::RAINDROP, RAIN);
            self.c.stop_at(game::SPRITE, SPRITE);
            self.c.stop_at(game::GROUND_CORNER, GROUND);
            self.c.stop_at(game::HOUSE_CORNER, HOUSE);
            self.c.stop_at(game::GROUND_ROW, ROW);
            self.c.stop_at(game::THINGS_ROW, THINGS);
            let to = |at: u32, target: u32| target.wrapping_sub(at + 5).to_le_bytes();
            let mut code = vec![0xe8];
            code.extend(to(STUB, game::SPRITE_SIZE));
            code.extend([0x31, 0xc0, 0x31, 0xd2, 0x89, 0xf3, 0xe8]); // eax = edx = 0, ebx = esi
            code.extend(to(STUB + 11, game::SPRITE_SIZED));
            code.extend([0x61, 0xc3]);
            self.c.write(STUB, &code);
            for a in game::TRIANGLES.0..game::TRIANGLES.1 { if self.c.peek(a) == game::POLY_LINES { self.c.wr32(a, LINES); } }
            // Das gehört zum festen Stand
            for (i, d) in self.c.dirty.iter_mut().enumerate() { if std::mem::take(d) != 0 { let r = i * PAGE..(i + 1) * PAGE; if r.end <= MEMORY { self.clean[r.clone()].copy_from_slice(&self.c.mem[r]); } } }
        }
    }
    /// Ändert den Code des Spiels, bis wir es zurücknehmen.
    fn patch(&mut self, at: u32, data: &[u8]) {
        self.clean[at as usize..at as usize + data.len()].copy_from_slice(data);
        self.c.put(at, data);
    }
    /// Macht rückgängig, was das letzte Malen im Speicher verändert hat.
    fn restore(&mut self) {
        for i in 0..self.c.dirty.len() {
            if std::mem::take(&mut self.c.dirty[i]) == 0 { continue; }
            let at = i * PAGE;
            if at >= CANVAS { self.c.mem[at..at + PAGE].fill(0); }
            if at >= MEMORY { continue; }
            let end = (at + PAGE + 4).min(self.clean.len());
            self.c.put(at as u32, &self.clean[at..end]);
        }
    }

    /// Malt das Bild `part` (0 bis 1) nach dem letzten des Spiels. `None`, wenn das Spiel beim Malen etwas anderes will.
    pub fn paint(&mut self, s: &Scene, part: f32, large: bool) -> Option<Vec<u8>> {
        let factor = if large { 2 } else { 1 };
        self.prepare(s, factor);
        let screen = if large { LARGE } else { self.c.peek(game::WSCREEN) };
        let size = 640 * 480 * factor * factor;
        self.c.write(screen, &vec![0; size]);
        self.draw(s, part, factor, screen, None)?;
        Some(self.c.slice(screen, size).to_vec())
    }

    /// Schreibt dasselbe Bild für die Grafikkarte auf: Ecken wie in `Record`, Kamera und Lichter wie in `Space::pack`.
    pub fn record(&mut self, s: &Scene, part: f32, store: &Store) -> Option<(Vec<u8>, Vec<u8>)> {
        self.prepare(s, FINE);
        let mut record = Record::new(store, FINE as f32, s.width, &s.palette);
        self.draw(s, part, FINE, CANVAS as u32, Some(&mut record))?;
        for page in CANVAS / PAGE..self.c.dirty.len() {
            let at = page * PAGE;
            if self.c.dirty[page] == 0 || at >= CANVAS + CANVAS_SIZE { continue; }
            record.rest(at - CANVAS, &self.c.mem[at..(at + PAGE).min(CANVAS + CANVAS_SIZE)], s.width as usize * FINE);
        }
        store.build(&mut self.c);
        Some((record.vertices, record.space.pack(&self.c, &s.picked, FINE as f32)))
    }

    /// Was mit wem zu tun ist, passend zum eben gemalten Bild; siehe `hint::pack`.
    pub fn hints(&mut self, width: u32) -> Vec<u8> { crate::hint::pack(&mut self.c, self.factor as f32, width) }

    /// Stellt den Stand des Spiels her und richtet seinen Code auf ein so viel größeres Bild ein.
    fn prepare(&mut self, s: &Scene, factor: usize) {
        self.restore();
        let old = std::mem::replace(&mut self.factor, factor);
        if factor != old {
            for (at, id) in RECORDED { if factor == FINE { self.c.stop_at(at, id); } else if old == FINE { self.c.go_on(at); } }
            // Mehr als 2000 Punkte neben dem Ursprung rechnet das Spiel nicht; im feinen Bild liegt das noch im Fenster
            let limit = |factor: usize| game::LIMIT * if factor == FINE { FINE as i32 } else { 1 };
            if self.limits.is_empty() {
                let known = [game::LIMIT, -game::LIMIT].map(|v| v as u32);
                self.limits = game::LIMITS.into_iter().flat_map(|(a, b)| a..b).filter(|&a| known.contains(&self.c.peek(a))).collect();
            }
            for at in self.limits.clone() {
                let v = if (self.c.peek(at) as i32) < 0 { -limit(factor) } else { limit(factor) };
                self.patch(at, &v.to_le_bytes());
            }
            let shift = factor.trailing_zeros() as u8;
            for at in game::SHADOW_ROUND { self.patch(at, &[0x40 >> shift]); }
            for at in game::SHADOW_WIDTH { self.patch(at, &[7 - shift]); }
            self.patch(game::SHADOW_LENGTH, &[0x10 + shift]);
        }
        let c = &mut self.c;
        (c.r, c.sel, c.base, c.fpu) = (s.r, s.sel, s.base, s.fpu.clone());
    }

    fn draw(&mut self, s: &Scene, part: f32, factor: usize, screen: u32, mut record: Option<&mut Record>) -> Option<()> {
        let width = if record.is_some() { s.width } else { zoom::NARROW };
        let c = &mut self.c;
        // Was in einem Schritt schon gemalt ist, lässt das Spiel weg; das nächste Bild gehört zum nächsten
        let turn = c.rd32(game::TURN);
        c.wr32(game::TURN, turn.wrapping_add(1));
        // Maßstab, den das Spiel als Nächstes nähme; es nähert sich seinem Ziel Bild für Bild
        let player = game::PLAYERS + (c.rd8(game::LOCAL_PLAYER) as u32) * game::PLAYER_SIZE;
        let active = c.rd16(player + 0x88) as u32;
        match s.zoom { Some(target) => zoom::approach(c, target), None => { self.run(game::ZOOM, &[(EAX, active)], None)?; } }
        self.between(&s.before, part);
        let c = &mut self.c;
        if s.zoom.is_some() || width > zoom::NARROW { let scale = c.rd16(game::SCALE) as u32; zoom::cover(c, scale, width); }
        if factor > 1 {
            let scale = c.rd16(game::SCALE);
            c.wr16(game::SCALE, scale * factor as u16);
            for at in [game::WSCREEN, game::WINDOW_AT, game::VECTOR_SCREEN, game::SMOOTH_SCREEN] { c.wr32(at, screen); }
            for at in [game::PHYSICAL, game::SCREEN, game::WINDOW_SIZE, game::VECTOR_SIZE] { c.wr32(at, width * factor as u32); c.wr32(at + 4, 480 * factor as u32); }
            c.wr32(game::VECTOR_LINE, width * factor as u32);
        }
        self.run(game::VIEWPOINT, &[], None)?;
        if let Some(r) = &mut record { r.space.beacons = beacon::all(&self.c, part); }
        // Bei einer Kamerafahrt kommt keine Anzeige, dann läuft es bis zum Ende
        self.run(game::DRAW, &[], record.as_deref_mut())?;
        if record.is_none() { beacon::paint(&mut self.c, &s.palette, part); }
        for &id in &s.picked {
            let (colour, regs) = crowd::ring(&mut self.c, id);
            self.c.push(colour);
            self.run(game::CIRCLE, &regs, record.as_deref_mut())?;
        }
        Some(())
    }

    fn between(&mut self, before: &Poses, part: f32) {
        let c = &mut self.c;
        let after = Poses::read(c);
        let mix = |a: i32, b: i32| a.wrapping_add(((b.wrapping_sub(a)) as f64 * part as f64).round() as i32);
        let turn = int(c, game::TURNING);
        for (i, at) in game::CAMERA.into_iter().enumerate() {
            // Die Drehung zählt das Spiel erst beim Malen dazu
            let (own, limit) = if i == 3 { (turn, 1 << 14) } else if i == 2 { (0, 512) } else { (0, FAR >> 8) };
            let (a, b) = (before.camera[i], after.camera[i].wrapping_add(own));
            let v = if b.wrapping_sub(a).unsigned_abs() > limit { b } else { mix(a, b) };
            c.wr32(at, v.wrapping_sub(own) as u32);
        }
        if after.eye.wrapping_sub(before.eye).unsigned_abs() < 512 { c.wr32(game::EYE_HEIGHT, mix(before.eye, after.eye) as u32); }
        c.wr16(game::SCALE, mix(before.scale, after.scale) as u16);
        let (things, small) = (c.peek(game::THINGS), c.peek(game::SMALL_THINGS));
        for (i, (a, b)) in before.things.iter().zip(&after.things).enumerate() {
            if a == b || a.kind != b.kind || a.at.iter().zip(&b.at).any(|(a, b)| b.wrapping_sub(*a).unsigned_abs() > FAR) { continue; }
            let i = i as u32;
            let t = if i < game::THING_COUNT { things + i * game::THING_SIZE } else { small.wrapping_sub((i - game::THING_COUNT + 1) * game::SMALL_THING_SIZE) };
            for k in 0..3 { c.wr32(t + 0x18 + 4 * k as u32, mix(a.at[k], b.at[k]) as u32); }
        }
        for (i, (a, b)) in before.matrices.chunks(9).zip(after.matrices.chunks(9)).enumerate() {
            // 0x4000 ist eins; größere Sprünge sind keine Drehung, sondern ein anderes Fahrzeug
            if a == b || a.iter().zip(b).any(|(a, b)| b.wrapping_sub(*a).unsigned_abs() > 0x2000) { continue; }
            for k in 0..9 { c.wr32(game::MATRICES + (i * 9 + k) as u32 * 4, mix(a[k], b[k]) as u32); }
        }
    }

    /// Nummern und Zeichen über den Figuren malt das Spiel immer Punkt für Punkt; im großen Bild müssen sie mitwachsen.
    fn enlarge(c: &mut Cpu) -> bool {
        let sprite = c.r[EBX];
        let (width, height) = (c.rd8(sprite + 4) as u32, c.rd8(sprite + 5) as u32);
        if c.rd32(game::SCREEN) == 640 || width == 0 || height == 0 { return false; }
        let (r, sp) = (c.r, c.r[ESP]);
        for i in [EAX, ECX, EDX, EBX, ESP, EBP, ESI, EDI] { c.push(if i == ESP { sp } else { r[i] }); }
        c.push(height * 2);
        c.push(width * 2);
        (c.r[ESI], c.r[EBX], c.r[ECX], c.eip) = (sprite, width, height, STUB);
        true
    }
    /// So viele Zeilen von 320 mal 200 ist ein Tropfen lang; nahe sind es mehr.
    fn rain(c: &Cpu) -> u32 { 1 + [0xfa0, 0xbb8].iter().filter(|&&d| (c.r[EBX] as i32) < d).count() as u32 }
    /// Der Regen schreibt fest in Zeilen zu 640 Punkten. Spalte in ECX, Zeile in EAX, je zwei Punkte breit.
    fn raindrop(c: &mut Cpu) {
        let width = c.rd32(game::SCREEN);
        let (screen, k) = (c.rd32(game::WSCREEN), width / 320);
        let fade = 0x566280 + (c.r[EDX] & 0xff) * 256;
        let long = Self::rain(c);
        for y in 0..long * k {
            for x in 0..2 {
                let at = screen + (c.r[EAX] * k + y) * width + c.r[ECX] * k + x;
                let v = c.rd8(at) as u32;
                let v = c.rd8(fade + v);
                c.wr8(at, v);
            }
        }
        c.eip = game::RAINDROP_DONE;
    }

    /// `Some(true)`: lief bis zur Rückkehr, `Some(false)`: bis die Szene fertig war und die Anzeige käme.
    fn run(&mut self, at: u32, regs: &[(usize, u32)], mut record: Option<&mut Record>) -> Option<bool> {
        let c = &mut self.c;
        c.push(BACK);
        for &(i, v) in regs { c.r[i] = v; }
        for s in [DS, ES] { c.load_seg(s, FLAT_DS as u32); }
        c.load_seg(CS, FLAT_CS as u32);
        (c.if_, c.df, c.eip) = (false, false, at);
        let limit = c.count + 60_000_000;
        loop {
            match c.run(1_000_000) {
                Trap::Budget if c.count < limit => {}
                Trap::Hook(BACK_ID) => return Some(true),
                Trap::Hook(STOP) => return Some(false),
                Trap::Hook(MOVIE) => { c.eip = c.pop(); c.r[EAX] = 0; }
                Trap::Hook(GROUND) => quick::ground(c),
                Trap::Hook(ROW) => quick::row(c),
                Trap::Hook(THINGS) => if !quick::empty(c) { continue_with(c)? },
                Trap::Hook(HOUSE) => quick::house(c),
                Trap::Hook(id) if record.is_some() && id != STOP => {
                    let r = record.as_mut()?;
                    match id {
                        TRIANGLE => r.poly(c),
                        LINE => r.line(c),
                        ITEM => { r.space.item(c); continue_with(c)?; continue; }
                        SIZE => { r.size(c); continue_with(c)?; continue; }
                        SIZED => r.sized(c),
                        SPRITE | IMAGE => r.plain(c, 1.0),
                        IMAGE_DOUBLE => r.plain(c, 2.0),
                        RAIN => {
                            r.space.rain = true;
                            let long = Self::rain(c) as f32;
                            // Das Spiel verteilt den Regen auf 320 Spalten; daneben wiederholt er sich
                            for x in (c.r[ECX] * 8..c.rd32(game::SCREEN)).step_by(640 * FINE) { r.block([x as f32, (c.r[EAX] * 8) as f32, 4.0, long * 8.0], c.r[EDX] as u8, true); }
                            c.eip = game::RAINDROP_DONE;
                            continue;
                        }
                        _ => { Ail::silent(c); continue; }
                    }
                    c.eip = c.pop();
                }
                Trap::Hook(RAIN) => Self::raindrop(c),
                Trap::Hook(SPRITE) => if !Self::enlarge(c) { continue_with(c)? },
                Trap::Hook(_) => Ail::silent(c),
                Trap::Out { .. } => {}
                // Zielt der Spieler, tauscht das Spiel beim Malen den Mauszeiger im Bildspeicher; den zeigen wir nicht
                Trap::Int(0x10 | 0x33) => {}
                Trap::In { .. } => c.r[EAX] ^= 9,
                _ => return None,
            }
        }
    }
}

/// Führt den Befehl aus, an dessen Stelle unser Haltepunkt steht.
fn continue_with(c: &mut Cpu) -> Option<()> { matches!(c.pass(), Trap::Budget).then_some(()) }

/// Weiter bewegt sich nichts in einem Schritt, es wurde versetzt: drei Felder der Karte.
const FAR: u32 = 3 << 16;
