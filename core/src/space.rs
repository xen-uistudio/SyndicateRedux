// SPDX-FileCopyrightText: 2026 Patrick Pohl
// SPDX-License-Identifier: GPL-3.0-only
//! Der Raum hinter dem Bild: Das Spiel malt flach, kennt aber zu jeder Ecke die Tiefe. Hier steht, wie wir sie finden, wie die
//! Kamera steht und wie die Stadt als Körper aussieht, damit die Grafikkarte Schatten und Licht berechnen kann.

use crate::{beacon::Beacon, cpu::*, game};
use std::collections::HashMap;

/// Tiefe einer Ecke, von der wir sie nicht wissen.
pub const NOWHERE: i16 = i16::MIN;
/// Körper, die sich bewegen; sie stehen nicht im Modell der Stadt.
pub const MOVING: u8 = 1;
/// Feuer: Es leuchtet selbst und verdeckt nichts.
const FIRE: u8 = 2;
/// Häuser und was sonst fest in der Stadt steht: Davor wird es durchscheinend, wenn es einen Agenten verdeckt.
const HOUSE: u8 = 4;
/// Die Nummern über Agenten.
pub const LABEL: u8 = 5;
/// Wen die Häuser höchstens durchscheinen lassen.
pub const SEEN: usize = 12;
/// Lampen und Feuer, die ein Bild höchstens beleuchten.
const LIGHTS: usize = 24;
/// So viele Felder ist der Boden breit, und so viele Einheiten ein Feld.
const TILES: i32 = 128;
const TILE: i32 = 256;

/// Eine Lichtquelle: Ort auf der Karte, Reichweite, Farbe.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Light { pub at: [f32; 3], pub reach: f32, pub colour: [f32; 3] }

pub struct Camera { eye: [i32; 3], turn: [i32; 2], tilt: [i32; 2], middle: [i32; 2], scale: i32, deep: bool }

impl Camera {
    pub fn read(c: &Cpu) -> Camera {
        let v = |a: u32| c.peek(a) as i32;
        Camera { eye: [v(game::CAMERA[0]), v(game::EYE_HEIGHT) * 8, v(game::CAMERA[1])], turn: game::TURN_XZ.map(v), tilt: game::TILT_Y_XZ.map(v), middle: game::MIDDLE.map(v), scale: v(game::SCALE) as i16 as i32, deep: c.peek(game::VIEW_KIND) & 0xff == 5 }
    }
    /// Genau wie das Spiel, damit die Ecken dieselben ganzen Punkte treffen: Spalte, Zeile und Tiefe.
    pub fn project(&self, [x, y, z]: [i32; 3]) -> (i32, i32, i32) {
        let ([tx, tz], [ty, txz]) = (self.turn, self.tilt);
        let mul = |a: i32, b: i32| a.wrapping_mul(b);
        let (x, y, z) = (x - self.eye[0], y - self.eye[1], z - self.eye[2]);
        let a = mul(tz, x).wrapping_sub(mul(tx, z)) >> 16;
        let b = mul(tx, x).wrapping_add(mul(tz, z)) >> 16;
        let up = mul(txz, y).wrapping_sub(mul(ty, b)) >> 16;
        let deep = mul(ty, y).wrapping_add(mul(txz, b)) >> 16;
        let near = |v: i32| if self.deep { mul(v, 0x4000 - deep) >> 14 } else { v };
        (self.middle[0] + near(mul(a, self.scale) >> 11), self.middle[1] - near(mul(up, self.scale) >> 11), deep)
    }
    /// Kann man einen Ort in dieser Tiefe sehen? Hinter dem Fluchtpunkt spiegelt `project` ihn sonst zurück ins Bild.
    pub fn sees(&self, deep: i32) -> bool { !self.deep || deep < DEEPEST }
    /// So viele Punkte ist eine Einheit der Karte breit.
    pub fn unit(&self) -> f32 { self.scale as f32 / 2048.0 }
    /// Welche Stelle des Bodens unter einem Bildpunkt liegt. Das Original rechnet dafür ohne die Perspektive, mit der es malt;
    /// weit weg von der Mitte und weit herausgezoomt liegt es deshalb daneben.
    pub fn ground(&self, c: &Cpu, x: i32, y: i32) -> Option<[i32; 2]> {
        // Von vorn nach hinten: Die erste Stelle, an der der Blick unter den Boden kommt, ist zu sehen
        let look = |deep: f32| { let p = self.place(x as f32, y as f32, deep); (p, p[1] <= height(c, p[0] as i32, p[2] as i32) as f32) };
        const STEP: usize = 64;
        let mut front = -DEEPEST as f32;
        if look(front).1 { return None; }
        for deep in (-DEEPEST..=DEEPEST).step_by(STEP).skip(1) {
            let mut back = deep as f32;
            if !look(back).1 { front = back; continue; }
            while back - front > 0.5 { let middle = (front + back) / 2.0; if look(middle).1 { back = middle } else { front = middle } }
            let p = look(back).0;
            return Some([p[0].round() as i32, p[2].round() as i32]);
        }
        None
    }
    /// Der Ort auf der Karte zu einem Bildpunkt mit Tiefe.
    fn place(&self, x: f32, y: f32, deep: f32) -> [f32; 3] {
        let k = 2048.0 / self.scale as f32 / if self.deep { 1.0 - deep / 16384.0 } else { 1.0 };
        let (a, up) = ((x - self.middle[0] as f32) * k, (self.middle[1] as f32 - y) * k);
        let ([tx, tz], [ty, txz]) = (self.turn.map(|v| v as f32 / 65536.0), self.tilt.map(|v| v as f32 / 65536.0));
        let b = txz * deep - ty * up;
        [tz * a + tx * b + self.eye[0] as f32, txz * up + ty * deep + self.eye[1] as f32, tz * b - tx * a + self.eye[2] as f32]
    }
}

/// Weiter vor oder hinter der Mitte des Bilds liegt nichts, was zu sehen ist.
const DEEPEST: i32 = 14000;
/// Höhe des Bodens; jedes Feld besteht aus zwei Dreiecken. Außerhalb der Karte ist er eben.
pub fn height(c: &Cpu, x: i32, z: i32) -> i32 {
    let corner = |i: i32, j: i32| if (0..TILES).contains(&i) && (0..TILES).contains(&j) { short(c, c.peek(game::GROUND) + ((j * TILES + i) * 18) as u32 + 6) * 8 } else { 0 };
    let (i, j, u, v) = (x >> 8, z >> 8, x & 255, z & 255);
    let [a, b, d, e] = [corner(i, j), corner(i + 1, j), corner(i, j + 1), corner(i + 1, j + 1)];
    if u + v >= TILE { e + ((d - e) * (TILE - u) >> 8) + ((b - e) * (TILE - v) >> 8) } else { a + ((b - a) * u >> 8) + ((d - a) * v >> 8) }
}

/// Wie viel stärker Feuer und Schüsse leuchten als Lampen.
const FLARE: f32 = 3.0;

/// So viel zählt das Spiel zur Tiefe von Personen dazu.
const PERSON: i32 = 5000;
/// Bis hierher liegt etwas vor allem anderen statt in der Stadt.
const IN_FRONT: i16 = -4000;

fn short(c: &Cpu, a: u32) -> i32 { c.peek(a) as i16 as i32 }

/// Der Raum eines Bilds, während es aufgezeichnet wird.
#[derive(Default)]
pub struct Space { camera: Option<Camera>, ground: HashMap<(i32, i32), i16>, coarse: HashMap<(i32, i32), Vec<(i32, i32, i16)>>, own: Vec<(i32, i32, i16)>, floor: bool, pub special: bool, flat: i16, pub part: u8, pub house: u16, pub fire: bool, pub rain: bool, pub beacons: Vec<Beacon>, pub reached: Option<Beacon>, pub lights: Vec<Light> }

impl Space {
    /// Ein Eintrag der Zeichenliste ist an der Reihe; seine Adresse steht in EAX.
    pub fn item(&mut self, c: &Cpu) {
        if self.camera.is_none() { self.begin(c); }
        let at = c.r[EAX];
        let (kind, index) = (c.peek(at) as u8, c.peek(at + 1) & 0xffff);
        self.own.clear();
        self.special = kind == 0xc;
        (self.floor, self.flat, self.part, self.fire) = (matches!(kind, 4 | 6), NOWHERE, 0, matches!(kind, 0x15 | 0x19));
        if self.fire { self.part = FIRE; }
        let body = |table: u32, size: u32, count: u32, through: bool| {
            let (face, corners, points) = (c.peek(table) + index * size, c.peek(game::CORNERS), c.peek(game::SCREEN_POINTS));
            (0..count).map(move |i| {
                let n = c.peek(face + i * 2) & 0xffff;
                points + if through { c.peek(corners + n * 10) & 0xffff } else { n } * 8
            })
        };
        let points: Vec<u32> = match kind {
            1 | 7 | 10 | 0x11 | 0x18 => body(game::FACES3, 32, 3, true).collect(),
            9 | 0x10 | 0x12 | 0x17 => body(game::FACES4, 40, 4, true).collect(),
            0xe => body(game::FACES4, 40, 2, true).collect(),
            0xc => body(game::SPECIAL_FACES4, 40, 4, false).collect(),
            5 | 0x14 | 0x15 | 0x19 => {
                let [table, size, from, count] = match kind { 5 => game::DEBRIS, 0x14 => game::SPLINTERS, 0x15 => game::CLOUDS, _ => game::FLAMES };
                let first = c.peek(table + index * size + from) & 0xffff;
                (0..count).map(|i| c.peek(game::SCREEN_POINTS) + (first + i) * 8).collect()
            }
            _ => vec![],
        };
        self.own.extend(points.into_iter().map(|p| (short(c, p), short(c, p + 2), short(c, p + 4) as i16)));
        if matches!(kind, 7 | 0x10) { self.part = MOVING; } else if matches!(kind, 1 | 9 | 10 | 0x11 | 0x12 | 0x17 | 0x18) { self.part = HOUSE; }
        // Zu welchem Haus die Fläche gehört: Sie nennt ihren Teil, der Teil das Haus; einzelne Teile zählen für sich
        self.house = 0;
        if self.part == HOUSE {
            let object = if matches!(kind, 9 | 0x12 | 0x17) { c.peek(c.peek(game::FACES4) + index * 40 + 14) } else { c.peek(c.peek(game::FACES3) + index * 32 + 12) } & 0xffff;
            let thing = c.peek(c.peek(game::BODIES) + object * 36 + 10) & 0xffff;
            self.house = if (1..game::THING_COUNT).contains(&thing) { thing } else { 0x8000 | object } as u16;
        }
        // Stäbe haben nur zwei echte Ecken, Figuren stehen in einer einzigen Tiefe
        if kind == 0xe || self.fire { self.flat = self.own[0].2; self.own.truncate(self.fire as usize); }
        // Bei Personen steht eine feste Zahl mehr da, damit sie in der richtigen Reihenfolge an die Reihe kommen. Effekte
        // (0xf) sind Feuer und Funken; die Nummern über Agenten gehören auch dazu, liegen aber vor allem und haben keinen Ort.
        if kind == 0xf {
            let p = c.peek(game::SORTED) + index * 16;
            let deep = short(c, p + 4) as i16;
            if deep > IN_FRONT { (self.fire, self.part, self.flat) = (true, FIRE, deep); self.own.push((short(c, p), short(c, p + 2), deep)); } else { self.part = LABEL; }
        }
        // Scharfer Sprengstoff ist an der Reihe: Sein Eintrag nennt ihn
        if !self.beacons.is_empty() {
            let p = c.peek(game::SORTED) + index * 16;
            self.reached = self.beacons.iter().find(|b| kind == 3 && (6..=12).any(|o| c.peek(p + o) == b.thing)).copied();
        }
        if matches!(kind, 3 | 0xd) { self.flat = (short(c, c.peek(game::SORTED) + index * 16 + 4) - if kind == 0xd { PERSON } else { 0 }) as i16; }
    }

    pub fn camera(&self) -> Option<&Camera> { self.camera.as_ref() }
    fn begin(&mut self, c: &Cpu) {
        let camera = Camera::read(c);
        let (wide, long) = (short(c, game::AREA), short(c, game::AREA + 2));
        let (left, top, ground) = ((camera.eye[0] & 0xff00) - (wide << 7), ((camera.eye[2] & 0xff00) - (long << 7)).max(0), c.peek(game::GROUND));
        for j in 0..=long { for i in 0..=wide {
            let (x, z) = (left + i * TILE, (top + j * TILE).min(TILES * TILE - 1));
            if !(0..=TILES * TILE).contains(&x) { continue; }
            let y = if x / TILE < TILES { short(c, ground + ((z / TILE * TILES + x / TILE) * 18) as u32 + 6) * 8 } else { 0 };
            let (x, y, deep) = camera.project([x, y, z]);
            self.ground.insert((x, y), deep as i16);
            self.coarse.entry((x >> 6, y >> 6)).or_default().push((x, y, deep as i16));
        } }
        self.camera = Some(camera);
    }

    /// Die Tiefe einer Ecke der Fläche, die gerade gemalt wird.
    pub fn depth(&mut self, x: i32, y: i32) -> i16 {
        let near = |p: &(i32, i32, i16)| (p.0 - x).pow(2) + (p.1 - y).pow(2);
        let deep = if self.floor {
            // Wasser wogt: Dann gilt die nächste Ecke des ruhigen Bodens
            self.ground.get(&(x, y)).copied().or_else(|| {
                let cells = (-1..2).flat_map(|i| (-1..2).map(move |j| (i, j)));
                cells.filter_map(|(i, j)| self.coarse.get(&((x >> 6) + i, (y >> 6) + j))).flatten().min_by_key(|p| near(p)).map(|p| p.2)
            })
        } else if self.fire { None } else { self.own.iter().min_by_key(|p| near(p)).filter(|p| near(p) <= 8).map(|p| p.2) };
        deep.unwrap_or(self.flat)
    }
    pub fn flat(&self) -> i16 { self.flat }

    /// Eine leuchtende Figur: Mitte und Höhe im Bild, mittlere Farbe.
    pub fn glow(&mut self, x: f32, y: f32, height: f32, colour: [f32; 3]) {
        let Some(camera) = &self.camera else { return };
        if self.flat == NOWHERE || self.lights.len() >= 1024 { return; }
        let size = height * 2048.0 / camera.scale.max(1) as f32;
        // Eine Flamme brennt an ihrem Punkt auf der Karte, wo auch immer ihre Zeichnung hinragt; ihr Licht kommt aus der Mitte
        let (x, y) = self.own.first().filter(|_| self.fire).map_or((x, y), |p| (p.0 as f32, p.1 as f32));
        let mut at = camera.place(x, y, self.flat as f32);
        if self.fire { at[1] += (size * 0.5).clamp(60.0, 300.0); }
        self.shine(at, (size * 8.0).clamp(500.0, 2600.0), colour);
    }
    /// Ein Stück eines Strahls: leuchtet in der Farbe seiner Fläche.
    pub fn beam(&mut self, colour: [f32; 3]) {
        let Some(camera) = &self.camera else { return };
        if self.own.len() != 4 { return; }
        let mean = |f: fn(&(i32, i32, i16)) -> i32| self.own.iter().map(f).sum::<i32>() as f32 / 4.0;
        let at = camera.place(mean(|p| p.0), mean(|p| p.1), mean(|p| p.2 as i32));
        self.shine(at, 700.0, colour);
    }
    /// Viele Flammen nebeneinander sind ein Licht.
    fn shine(&mut self, at: [f32; 3], reach: f32, colour: [f32; 3]) {
        if self.lights.iter().any(|l| apart(l.at, at) < 200.0) { return; }
        // Die Lampen stecken schon in der Helligkeit, die das Spiel den Flächen gibt; Feuer nicht
        self.lights.push(Light { at, reach, colour: colour.map(|v| v * FLARE) });
    }

    /// Wen Häuser nicht verdecken sollen: die Agenten des Spielers, gewählte Überzeugte und wem die Kamera folgt. Je fünf
    /// Zahlen: Nummer, Mitte im Bild (Punkte von 640 mal 480), Tiefe und Höhe. Wer mitfährt, zählt als sein Fahrzeug.
    fn seen(&self, c: &Cpu, picked: &[u16], scale: f32) -> Vec<[f32; 5]> {
        let Some(camera) = &self.camera else { return vec![] };
        let (things, player) = (c.peek(game::THINGS), game::PLAYERS + (c.peek(game::LOCAL_PLAYER) & 0xff) * game::PLAYER_SIZE);
        let agents = (0..(c.peek(game::AGENTS) & 0xff).min(4)).filter_map(|i| {
            let t = c.peek(player + 0x9c + 4 * i).checked_sub(things)?;
            (t % game::THING_SIZE == 0).then_some(t / game::THING_SIZE)
        });
        let mut found: Vec<[f32; 5]> = vec![];
        for id in agents.chain(picked.iter().map(|&i| i as u32)).chain([c.peek(game::TRACKED) & 0xffff]) {
            if !(1..game::THING_COUNT).contains(&id) { continue; }
            let (mut id, mut t) = (id, things + id * game::THING_SIZE);
            let mut kind = c.peek(t + 9) as u8;
            if kind == 3 {
                // Tote bleiben, wo sie liegen
                if c.peek(t + 0xc) & 2 != 0 { continue; }
                let ride = c.peek(t + 0x5e) & 0xffff;
                if c.peek(t + 0xc) & (game::IN_VEHICLE | 0x4000) != 0 && (1..game::THING_COUNT).contains(&ride) && c.peek(things + ride * game::THING_SIZE + 9) as u8 == 2 { (id, t, kind) = (ride, things + ride * game::THING_SIZE, 2); }
            }
            let (up, high) = match kind { 2 => (0, 420.0), 3 => (90, 190.0), _ => continue };
            if found.len() == SEEN || found.iter().any(|f| f[0] == id as f32) { continue; }
            let at = [short(c, t + 0x19), (c.peek(t + 0x1c) as i32 >> 5) + up, short(c, t + 0x21)];
            let (x, y, deep) = camera.project(at);
            if !camera.sees(deep) { continue; }
            found.push([id as f32, x as f32 / scale, y as f32 / scale, deep as f32, high * camera.unit() / scale]);
        }
        found
    }

    /// Alles für die Grafikkarte, als Zahlen zu 4 Bytes: Kamera (Auge, Drehung, Neigung, Bildmitte und Maßstab in Punkten von
    /// 640 mal 480, Fluchtpunkt ja oder nein; zusammen 11 Zahlen), Wetter (1: Regen, 2: Wärmesicht), Zahl derer, die nichts
    /// verdecken soll, und je fünf Zahlen dazu wie in `seen`, dann je Licht Ort, Reichweite, Farbe und eine Null.
    pub fn pack(mut self, c: &Cpu, picked: &[u16], scale: f32) -> Vec<u8> {
        let seen = self.seen(c, picked, scale);
        let Some(k) = self.camera.take() else { return vec![] };
        let mut all: Vec<f32> = k.eye.iter().map(|&v| v as f32).chain(k.turn.iter().chain(&k.tilt).map(|&v| v as f32 / 65536.0)).chain(k.middle.iter().map(|&v| v as f32 / scale)).collect();
        all.extend([k.scale as f32 / scale / 2048.0, k.deep as u32 as f32, (self.rain as u32 | (c.peek(game::VIEW) & 0x80) >> 6) as f32, seen.len() as f32]);
        all.extend(seen.iter().flatten());
        let middle = k.place(k.middle[0] as f32, k.middle[1] as f32, 0.0);
        let far = |l: &Light| (l.at[0] - middle[0]).hypot(l.at[2] - middle[2]) - l.reach;
        self.lights.sort_by(|a, b| far(a).total_cmp(&far(b)));
        // Feuer und Schüsse zuerst, höchstens zwei Drittel, und über einen großen Brand verteilt; der Rest gehört den Lampen
        let mut chosen: Vec<Light> = vec![];
        for gap in [600.0, 300.0, 0.0] {
            let mut rest = vec![];
            for l in self.lights.drain(..) { if chosen.len() < LIGHTS * 2 / 3 && chosen.iter().all(|o| apart(o.at, l.at) >= gap) { chosen.push(l) } else { rest.push(l) } }
            self.lights = rest;
        }
        self.lights = chosen;
        let mut lamps = lamps(c);
        lamps.sort_by(|a, b| far(a).total_cmp(&far(b)));
        self.lights.extend(lamps.into_iter().take(LIGHTS - self.lights.len()));
        for l in &self.lights { all.extend(l.at); all.push(l.reach); all.extend(l.colour); all.push(0.0); }
        all.into_iter().flat_map(f32::to_le_bytes).collect()
    }
}

fn apart(a: [f32; 3], b: [f32; 3]) -> f32 { a.iter().zip(b).map(|(a, b)| (a - b).powi(2)).sum::<f32>().sqrt() }

/// Die Lampen der Stadt, die gerade brennen.
fn lamps(c: &Cpu) -> Vec<Light> {
    let table = c.peek(game::LAMPS);
    if table == 0 { return vec![]; }
    (1..game::LAMP_COUNT).filter_map(|i| {
        let t = table + i * 32;
        let (power, at) = (short(c, t), [8, 10, 12].map(|o| short(c, t + o) as f32));
        (power > 0 && at != [0.0; 3]).then(|| { let k = (power as f32 / 128.0).min(1.0); Light { at, reach: 1100.0, colour: [k, k * 0.8, k * 0.52] } })
    }).collect()
}

/// Die Häuser als Dreiecke auf der Karte, je Ecke drei Zahlen zu 2 Bytes. Zäune und Glas fehlen: Sie werfen keinen vollen Schatten.
pub fn city(c: &mut Cpu) -> Vec<u8> {
    let [corners, faces3, faces4, bodies, things] = [game::CORNERS, game::FACES3, game::FACES4, game::BODIES, game::THINGS].map(|a| c.peek(a));
    let mut all = vec![];
    if [corners, faces3, faces4, bodies, things].contains(&0) { return all; }
    let mut next = c.rd16(game::FIRST_THING) as i16;
    for _ in 0..game::THING_COUNT {
        if next <= 0 { break; }
        let t = things + next as u32 * game::THING_SIZE;
        next = c.rd16(t + 6) as i16;
        // Häuser; Rotoren und Geschütze drehen sich
        if c.rd8(t + 9) != 9 || matches!(c.rd8(t + 8), 0x20 | 0x36) { continue; }
        let first = c.rd16(t + 0x52) as u32;
        for body in first..first + c.rd8(t + 0x56) as u32 {
            let b = bodies + body * 36;
            let base = [short(c, b + 20), short(c, b + 14), short(c, b + 22)];
            for (table, size, from, count, order) in [(faces3, 32, 0, 2, &[0, 1, 2][..]), (faces4, 40, 6, 8, &[0, 1, 2, 2, 1, 3][..])] {
                let from = c.rd16(b + from) as u32;
                for face in from..from + c.rd16(b + count) as u32 {
                    let f = table + face * size;
                    let flags = if size == 32 { 8 } else { 10 };
                    // Stäbe, Durchsichtiges und Halbdurchsichtiges
                    if c.rd8(f + flags) & 8 != 0 || matches!(c.rd8(f + flags + 1), 3 | 6 | 8 | 9 | 10 | 14..=25) { continue; }
                    for &i in order {
                        let p = corners + c.rd16(f + i * 2) as u32 * 10;
                        for k in 0..3 { all.extend(((base[k] + short(c, p + 2 + k as u32 * 2)).clamp(-32768, 32767) as i16).to_le_bytes()); }
                    }
                }
            }
        }
    }
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pointer_hits_the_painted_ground() {
        let mut c = Cpu::new(crate::machine::MEMORY);
        c.wr32(game::GROUND, 0x600000);
        for i in 0..(TILES * TILES) as u32 { c.wr16(0x600000 + i * 18 + 6, (i % 7) as u16 * 4); }
        for deep in [false, true] { for scale in [127, 254, 520] {
            let camera = Camera { eye: [16000, 40, 15000], turn: [46341, 46341], tilt: [-32999, 56621], middle: [320, 240], scale, deep };
            for (x, y) in [(320, 240), (500, 330), (130, 380), (450, 150)] {
                let [mx, mz] = camera.ground(&c, x, y).unwrap();
                let (sx, sy, _) = camera.project([mx, height(&c, mx, mz), mz]);
                assert!((sx - x).abs() <= 2 && (sy - y).abs() <= 2, "{deep} {scale}: {x} {y} wird {sx} {sy}");
            }
        } }
    }

    #[test]
    fn a_projected_corner_comes_back() {
        let (turn, tilt) = (0.7f64, 0.6f64);
        let one = |v: f64| (v * 65536.0) as i32;
        for deep in [false, true] {
            let k = Camera { eye: [9000, 160, 12000], turn: [one(turn.sin()), one(turn.cos())], tilt: [one(tilt.sin()), one(tilt.cos())], middle: [1280, 960], scale: 1200, deep };
            for p in [[9000, 160, 12000], [9700, 900, 11200], [8000, 0, 13000]] {
                let (x, y, d) = k.project(p);
                let q = k.place(x as f32, y as f32, d as f32);
                assert!(p.iter().zip(q).all(|(&a, b)| (a as f32 - b).abs() < 6.0), "{p:?} {q:?}");
            }
        }
    }

    #[test]
    fn corners_take_their_own_depth() {
        let mut s = Space { own: vec![(10, 10, 5), (40, 10, 7)], flat: 3, ..Default::default() };
        assert_eq!((s.depth(10, 10), s.depth(41, 11), s.depth(25, 10)), (5, 7, 3));
    }
}
