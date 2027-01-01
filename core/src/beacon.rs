// SPDX-FileCopyrightText: 2026 Patrick Pohl
// SPDX-License-Identifier: GPL-3.0-only
//! Scharfer Sprengstoff blinkt rot und blau wie ein Streifenwagen. Im Original sieht er genauso aus wie eine Mine, die nur
//! am Boden liegt; hören kann man ihn erst in den letzten Sekunden.

use crate::{cpu::*, game, space::{Camera, Light}};

/// So stark leuchtet die Lampe, die gerade nicht an der Reihe ist.
const DIM: f32 = 0.12;
/// Spielschritte für einmal Rot und einmal Blau; kurz vor der Explosion geht es schneller.
const ROUND: f32 = 12.0;
const HURRY: (i32, f32) = (48, 8.0);
/// Auf der Karte: Abstand der Lampen von der Mitte, Höhe über dem Boden, Größe einer Lampe mit Schein und ohne.
const APART: f32 = 20.0;
const LIFT: i32 = 12;
const HALO: f32 = 95.0;
const CORE: f32 = 13.0;

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Beacon {
    /// Adresse im Spiel.
    pub thing: u32,
    at: [i32; 3],
    /// Wie hell Rot und Blau gerade sind, 0 bis 1.
    pub bright: [f32; 2],
}

/// Rot in der ersten Hälfte einer Runde, Blau in der zweiten, mit kurzen Übergängen.
fn bright(time: f32, round: f32) -> [f32; 2] {
    let p = time.rem_euclid(round) / round;
    [p, (p + 0.5).fract()].map(|p| if p < 0.5 { (p.min(0.5 - p) * 12.0).clamp(DIM, 1.0) } else { DIM })
}

/// Der ganze scharfe Sprengstoff. `part`: wie weit das Bild zwischen zwei Spielschritten liegt.
pub fn all(c: &Cpu, part: f32) -> Vec<Beacon> {
    let table = c.peek(game::SMALL_THINGS);
    if table == 0 { return vec![]; }
    let time = (c.peek(game::TURN) % 9600) as f32 + part;
    (1..game::SMALL_THING_COUNT).filter_map(|i| {
        let t = table.wrapping_sub(i * game::SMALL_THING_SIZE);
        // Elektro- oder Splittermine am Boden; ohne Zünder steht die Uhr auf 999
        let (what, left) = (c.peek(t + 8) & 0xffff, c.peek(t + 0x28) as i16 as i32);
        if !matches!(what, 0x190c | 0x190d) || !(1..999).contains(&left) { return None; }
        let [x, y, z] = [0x18, 0x1c, 0x20].map(|k| c.peek(t + k) as i32 >> 8);
        Some(Beacon { thing: t, at: [x, y * 8 + LIFT, z], bright: bright(time, if left < HURRY.0 { HURRY.1 } else { ROUND }) })
    }).collect()
}

impl Beacon {
    /// Mitte der roten und der blauen Lampe im Bild, halbe Breite des Scheins und der Lampe selbst.
    pub fn place(&self, camera: &Camera) -> ([[f32; 2]; 2], f32, f32) {
        let ((x, y, _), k) = (camera.project(self.at), camera.unit());
        ([-1.0, 1.0].map(|side| [x as f32 + side * APART * k, y as f32]), HALO * k, (CORE * k).max(1.5))
    }
    /// Das Licht, das auf die Straße fällt.
    pub fn light(&self) -> Light {
        let [red, blue] = self.bright;
        Light { at: self.at.map(|v| v as f32), reach: 800.0, colour: [red * 2.6, 0.1, blue * 3.0] }
    }
}

/// Malt die Lampen ohne die neue Engine, Punkt für Punkt in das Bild des Spiels.
pub fn paint(c: &mut Cpu, palette: &[u8; 768], part: f32) {
    let all = all(c, part);
    let (screen, width, height) = (c.peek(game::WSCREEN), c.peek(game::SCREEN) as i32, c.peek(game::SCREEN + 4) as i32);
    if all.is_empty() || screen == 0 { return; }
    let camera = Camera::read(c);
    let near = |want: [i32; 3]| (0..=255u8).min_by_key(|&i| (0..3).map(|k| (palette[i as usize * 3 + k] as i32 - want[k]).pow(2)).sum::<i32>()).unwrap_or(0);
    let colours = [[near([255, 90, 80]), near([230, 0, 0])], [near([130, 170, 255]), near([20, 50, 255])]];
    for b in all.into_iter().filter(|b| camera.sees(camera.project(b.at).2)) {
        let (lamps, _, core) = b.place(&camera);
        for ((at, bright), [middle, rim]) in lamps.into_iter().zip(b.bright).zip(colours) {
            if bright < 0.5 { continue; }
            let far = core * 3.0;
            for y in (at[1] - far) as i32..=(at[1] + far) as i32 { for x in (at[0] - far) as i32..=(at[0] + far) as i32 {
                if !(0..width).contains(&x) || !(0..height).contains(&y) { continue; }
                let d = (x as f32 - at[0]).hypot(y as f32 - at[1]) / core;
                // Nach außen hin löst sich der Schein in ein Raster auf
                let seen = d < 1.4 || d < 2.2 && (x + y) % 2 == 0 || d < 3.0 && x % 2 == 0 && y % 2 == 0;
                if seen { c.wr8(screen + (y * width + x) as u32, if d < 0.9 { middle } else { rim }); }
            } }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_armed_explosives_blink() {
        let mut c = Cpu::new(crate::machine::MEMORY);
        let table = 0x900000;
        c.wr32(game::SMALL_THINGS, table);
        // scharf, nur abgelegt, eine Waffe, getragen
        for (i, (sub, kind, left)) in [(13, 0x19, 140), (13, 0x19, 999), (5, 0x19, 140), (12, 0x1a, 140), (12, 0x19, 20)].into_iter().enumerate() {
            let t = table - (i as u32 + 1) * game::SMALL_THING_SIZE;
            c.wr8(t + 8, sub);
            c.wr8(t + 9, kind);
            c.wr16(t + 0x28, left);
        }
        assert_eq!(all(&c, 0.0).iter().map(|b| (table - b.thing) / game::SMALL_THING_SIZE).collect::<Vec<_>>(), [1, 5]);
    }

    #[test]
    fn red_and_blue_take_turns() {
        assert_eq!(bright(3.0, 12.0), [1.0, DIM]);
        assert_eq!(bright(9.0, 12.0), [DIM, 1.0]);
    }
}
