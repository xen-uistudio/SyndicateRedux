// SPDX-FileCopyrightText: 2026 Patrick Pohl
// SPDX-License-Identifier: GPL-3.0-only
//! Der Sucher: liest Karte, Kamera, Figuren und Ziele aus dem Spiel, damit der Launcher ihn selbst zeichnen kann.
//! Eingezeichnet ist genau das, was auch das Original zeigt. Alle Stellen sind in Kästchen der Karte, 256 mal 256.

use crate::{cpu::*, game, hud::Patch};
use serde::Serialize;

pub const SIZE: usize = 256;
/// Unter dieser Nummer geht die Karte zwischen den Symbolen an die Oberfläche.
pub const MAP: u32 = u32::MAX;

/// Was ein Punkt ist: Nummer der Art, eigene Agenten ab `OWN`.
const CIVILIAN: u8 = 0;
const PERSUADED: u8 = 7;
const VEHICLE: u8 = 8;
const MINE: u8 = 9;
const WEAPON: u8 = 10;
const OWN: u8 = 20;
/// Art je Unterart der Personen: Agent 1, Kirche 2, Punk 3, Söldner 4, Polizei 5, Forscher 6.
const PEOPLE: [u8; 16] = [0, 1, 2, 3, 0, 0, 4, 2, 5, 3, 6, 0, 2, 0, 0, 0];

pub fn person(sub: u8) -> u8 { PEOPLE.get(sub as usize).copied().unwrap_or(CIVILIAN) }

/// Ziel eines Auftrags: 1 ausschalten, 2 schützen oder erreichen, 3 holen.
#[derive(Serialize, Clone, Default, PartialEq, Debug)]
pub struct Signal { pub x: f32, pub z: f32, pub aim: u8 }

#[derive(Serialize, Clone, Default, PartialEq, Debug)]
pub struct Radar {
    /// Ecken im Bild des Spiels: links, oben, rechts, unten.
    pub place: [i32; 4],
    pub x: f32,
    pub z: f32,
    /// Drehung in Teilen einer Umdrehung.
    pub angle: f32,
    /// Kästchen je Bildpunkt des Spiels.
    pub zoom: f32,
    /// Nummer des Dings, Art, X, Z, Ziel wie bei `Signal`.
    pub dots: Vec<(i32, u8, f32, f32, u8)>,
    pub signals: Vec<Signal>,
    /// Wege, die der Auftrag vorgibt: von (X, Z) nach (X, Z).
    pub ways: Vec<[f32; 4]>,
}

/// Merkt sich, wo Gebäude stehen: Das Spiel höhlt sie gleich nach dem Eintragen aus und lässt nur den Rand übrig.
#[derive(Default)]
pub struct Map { pub houses: Vec<u8>, told: Vec<u8> }

impl Map {
    /// Bevor das Spiel die Gebäude aushöhlt.
    pub fn outline(&mut self, c: &Cpu) {
        let house = c.slice(game::MAP_COLOURS, 5)[3];
        self.houses = c.slice(game::MAP, SIZE * SIZE).iter().map(|&p| (p == house) as u8).collect();
        self.told.clear();
    }
    /// Ein Gebäude ist eingestürzt; das Spiel malt hier wieder Boden.
    pub fn clear(&mut self, x1: i32, z1: i32, x2: i32, z2: i32) {
        if self.houses.is_empty() { return; }
        for a in x1.max(0)..=x2.min(255) { for b in z1.max(0)..=z2.min(255) { self.houses[a as usize * SIZE + b as usize] = 0; } }
    }
    /// Die Karte, wenn sie sich geändert hat: Bodenart (0 frei, 1 Straße, 2 Wasser) mal 64 plus Helligkeit, die Maske zeigt Gebäude.
    pub fn news(&mut self, c: &Cpu) -> Option<Patch> {
        let data = c.slice(game::MAP, SIZE * SIZE);
        if data == self.told { return None; }
        self.told = data.to_vec();
        let kinds = kinds(c.slice(game::SHADES, 64 * 256), c.slice(game::MAP_COLOURS, 5));
        let pixels: Vec<u8> = data.iter().map(|&p| kinds[p as usize]).collect();
        let mask = (0..data.len()).map(|i| (self.houses.get(i) == Some(&1) && pixels[i] >> 6 != 1) as u8).collect();
        Some(Patch { x: 0, y: 0, width: SIZE, height: SIZE, pixels, mask })
    }
}

/// Zu jeder Farbe die Bodenart und ihre Helligkeit. Liegen mehrere auf derselben Farbe, gilt die am wenigsten veränderte.
fn kinds(shades: &[u8], colours: &[u8]) -> [u8; 256] {
    let mut found = [None; 256];
    for away in 0..=32i32 {
        for shade in [32 - away, 32 + away] {
            if shade > 63 { continue; }
            for kind in 0..3 { found[shades[shade as usize * 256 + colours[kind] as usize] as usize].get_or_insert((kind as u8) << 6 | shade as u8); }
        }
    }
    found.map(|f| f.unwrap_or(32))
}

/// Kästchen zu einer Lage im Spiel.
fn place(c: &mut Cpu, at: u32) -> f32 { c.rd32(at) as i32 as f32 / 32768.0 }

pub fn read(c: &mut Cpu, own: &[(u32, u8)]) -> Radar {
    let place4 = [0, 4, 8, 12].map(|i| c.rd32(game::RADAR + i) as i32);
    let mut r = Radar {
        place: place4,
        x: c.rd32(game::CAMERA[0]) as i32 as f32 / 128.0,
        z: c.rd32(game::CAMERA[1]) as i32 as f32 / 128.0,
        angle: (1.0 - (c.rd32(game::CAMERA[3]) & 0xffff) as f32 / 65536.0).fract(),
        zoom: c.rd32(game::RADAR + 24) as i32 as f32 / 256.0,
        ..Default::default()
    };
    let lookup: Vec<u8> = c.slice(game::COLOURS, 4).to_vec();
    let aim = |colour: u8| if colour == lookup[2] { 1 } else if colour == lookup[3] { 3 } else { 2 };
    let groups: Vec<(u8, u8)> = (0..(c.rd8(game::RADAR_GROUPS + 12) as u32).min(6)).map(|i| (c.rd8(game::RADAR_GROUPS + i), aim(c.rd8(game::RADAR_GROUPS + 6 + i)))).collect();
    // Weiter weg als eine halbe Diagonale ist nichts zu sehen
    let reach = 100.0 * r.zoom;
    let near = |x: f32, z: f32| (x - r.x).abs() < reach && (z - r.z).abs() < reach;
    let things = c.rd32(game::THINGS);
    let mut next = c.rd16(game::FIRST_THING) as i16;
    for _ in 0..game::THING_COUNT {
        if next <= 0 { break; }
        let (id, t) = (next, things + next as u32 * game::THING_SIZE);
        next = c.rd16(t + 6) as i16;
        let (kind, sub, flags) = (c.rd8(t + 9), c.rd8(t + 8), c.rd32(t + 0xc));
        // Zerstört, im Haus oder nicht auf der Karte
        if flags & 2 != 0 || c.rd32(t + 0x44) & 0x2100_0002 != 0 { continue; }
        let mut at = t;
        let dot = match kind {
            2 => VEHICLE,
            3 => {
                if flags & 0x4000 != 0 { at = things + c.rd16(t + 0x5e) as u32 * game::THING_SIZE; }
                if let Some(o) = own.iter().find(|o| o.0 == t) { OWN + o.1 } else if flags & 0x80000 != 0 { PERSUADED } else { person(sub) }
            }
            15 if sub == 48 => MINE,
            _ => continue,
        };
        let (x, z) = (place(c, at + 0x18), place(c, at + 0x20));
        if !near(x, z) { continue; }
        let group = c.rd8(t + 0x51);
        r.dots.push((id as i32, dot, x, z, groups.iter().find(|g| g.0 == group).map_or(0, |g| g.1)));
    }
    let small = c.rd32(game::SMALL_THINGS);
    let mut next = c.rd16(game::FIRST_SMALL_THING) as i16;
    for _ in 0..game::SMALL_THING_COUNT {
        if next >= 0 { break; }
        let (id, t) = (next, small.wrapping_sub(-(next as i32) as u32 * game::SMALL_THING_SIZE));
        next = c.rd16(t + 6) as i16;
        if c.rd8(t + 9) != 0x19 { continue; }
        let (x, z) = (place(c, t + 0x18), place(c, t + 0x20));
        if near(x, z) { r.dots.push((id as i32, WEAPON, x, z, 0)); }
    }
    for i in 0..16 {
        let at = game::RADAR_SIGNALS + i * 12;
        if c.rd8(at + 9) != 0 { r.signals.push(Signal { x: place(c, at), z: place(c, at + 4), aim: aim(c.rd8(at + 8)) }); }
    }
    for i in 0..4 {
        // Hier steht Z vor X
        let at = game::RADAR_WAYS + i * 20;
        if c.rd8(at + 17) != 0 || c.rd8(at + 19) != 0 { r.ways.push([place(c, at + 4), place(c, at), place(c, at + 12), place(c, at + 8)]); }
    }
    r
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ground_is_recognised_in_every_brightness() {
        // Zeile 32 ändert nichts, sonst rutscht die Farbe je Stufe um eins
        let shades: Vec<u8> = (0..64 * 256).map(|i| (i % 256 + i / 256 + 256 - 32) as u8).collect();
        let k = kinds(&shades, &[40, 120, 200, 7, 9]);
        assert_eq!([k[40], k[120], k[200]], [32, 1 << 6 | 32, 2 << 6 | 32]);
        assert_eq!([k[45], k[110]], [37, 1 << 6 | 22]);
        // Unbekannte Farben gelten als freier Boden
        assert_eq!(k[8], 32 - 32);
        assert_eq!(k[7], 32);
    }

    #[test]
    fn collapsed_houses_leave_the_map() {
        let mut m = Map { houses: vec![1; SIZE * SIZE], told: vec![] };
        m.clear(-3, 250, 1, 400);
        assert_eq!(m.houses.iter().filter(|&&h| h == 0).count(), 2 * 6);
        assert_eq!((m.houses[SIZE + 255], m.houses[SIZE + 249], m.houses[2 * SIZE + 255]), (0, 1, 1));
    }
}
