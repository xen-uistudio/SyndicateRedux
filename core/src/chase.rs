// SPDX-FileCopyrightText: 2026 Patrick Pohl
// SPDX-License-Identifier: GPL-3.0-only
//! Kamerafahrten, die einem Fahrzeug folgen. Das Original rückt die Kamera je Schritt um ein Achtel des Wegs nach und zielt
//! auf den Boden unter dem Fahrzeug. Ein schnelles bleibt so acht Schritte voraus, ein hohes steht weit über der Mitte, und
//! beides zusammen trägt es aus dem Bild. Hier fährt die Kamera dessen Weg mit und rechnet die Höhe ein. Fahrzeuge steigen und
//! wenden aber ruckartig; damit nicht das ganze Bild mitruckt, nimmt die Kamera Tempo und Höhe nur nach und nach an. Ihre eigene
//! Höhe zöge das Original in groben Stufen nach, auch das ruckt: Solange sie mitfährt, bleibt sie gleich hoch.

use crate::{cpu::Cpu, game};

/// Ab dieser Entfernung fährt die Kamera allmählich mit, ab der zweiten ganz. Vorher fliegt sie hin wie im Original.
const FROM: f32 = 2048.0;
const WHOLE: f32 = 1024.0;
/// Weiter bewegt sich das Ziel nicht in einem Schritt, es wurde versetzt.
const JUMP: f32 = 768.0;
/// Weiter rückt auch das Original in einem Schritt nicht nach.
const FASTEST: f32 = 512.0;
/// So weit neben das Fahrzeug zielt die Kamera höchstens, um dessen Höhe auszugleichen.
const ASIDE: f32 = 2500.0;
/// In so vielen Schritten nimmt die Kamera das Tempo des Fahrzeugs an und, zweimal hintereinander, dessen Höhe.
const EASE_SPEED: f32 = 3.0;
const EASE_HEIGHT: f32 = 4.0;

/// Wem die Kamera zuletzt folgte, wohin sie dabei zielte, wo sie stand und wie schnell sie mitfuhr.
#[derive(Clone, Copy)]
struct Ride { id: u16, aim: [f32; 2], at: [f32; 2], speed: [f32; 2], height: [f32; 2], eye: u32 }

#[derive(Default)]
pub struct Chase { last: Option<Ride>, before: [i32; 2] }

impl Chase {
    /// Nach dem Schritt des Originals, vor dem Malen.
    pub fn step(&mut self, c: &mut Cpu) {
        let now = [game::CAMERA[0], game::CAMERA[1]].map(|a| c.rd32(a) as i32);
        let before = std::mem::replace(&mut self.before, now);
        let id = c.rd16(game::TRACKED);
        // Bei negativen Nummern folgt das Spiel einem kleinen Ding, nie einem Fahrzeug
        if id == 0 || id as u32 >= game::THING_COUNT { self.last = None; return; }
        let thing = c.rd32(game::THINGS) + id as u32 * game::THING_SIZE;
        let riding = match c.rd8(thing + 9) { 2 => true, 3 => c.rd32(thing + 0xc) & game::IN_VEHICLE != 0, _ => false };
        if !riding { self.last = None; return; }
        let last = self.last.filter(|l| l.id == id);
        let eye = last.map_or(c.rd32(game::EYE_HEIGHT), |l| l.eye);
        c.wr32(game::EYE_HEIGHT, eye);
        let up = c.peek(thing + 0x1c) as i32 as f32 / 32.0 - eye as i32 as f32 * 8.0;
        let mut height = last.map_or([up; 2], |l| l.height);
        height[0] += (up - height[0]) / EASE_HEIGHT;
        height[1] += (height[0] - height[1]) / EASE_HEIGHT;
        let aim = Self::aim(c, thing, height[1]);
        // Beim ersten Mal steht sie, wo das Original sie vor diesem Schritt hatte
        let Ride { aim: old, at: from, mut speed, .. } = last.unwrap_or(Ride { id, aim, at: before.map(|v| v as f32), speed: [0.0; 2], height, eye });
        let far = |a: [f32; 2], b: [f32; 2]| (a[0] - b[0]).hypot(a[1] - b[1]);
        let way = far(aim, old);
        if way <= JUMP { for i in 0..2 { speed[i] += (aim[i] - old[i] - speed[i]) / EASE_SPEED; } }
        let part = if way > JUMP { 0.0 } else { ((FROM - far(aim, from)) / (FROM - WHOLE)).clamp(0.0, 1.0) };
        let mut at = [0, 1].map(|i| from[i] + speed[i] * part);
        let rest = far(aim, at);
        if rest > 1.0 { let step = (rest / 8.0).min(FASTEST) / rest; for i in 0..2 { at[i] += (aim[i] - at[i]) * step; } }
        self.last = Some(Ride { id, aim, at, speed, height, eye });
        self.before = at.map(|v| v.round() as i32);
        for i in 0..2 { c.wr32(game::CAMERA[i], self.before[i] as u32); }
    }

    /// Die Stelle, auf der die Kamera stehen muss, damit das Ding in der Mitte des Bilds liegt; siehe `Camera::project`.
    fn aim(c: &Cpu, thing: u32, up: f32) -> [f32; 2] {
        let v = |a: u32| c.peek(a) as i32 as f32;
        let ([tx, tz], [ty, txz]) = (game::TURN_XZ.map(|a| v(a) / 65536.0), game::TILT_Y_XZ.map(|a| v(a) / 65536.0));
        // Fast waagrecht lässt sich die Höhe so nicht ausgleichen
        let along = if ty.abs() < 0.2 { 0.0 } else { (up * txz / ty).clamp(-ASIDE, ASIDE) };
        [v(thing + 0x18) / 256.0 - along * tx, v(thing + 0x20) / 256.0 - along * tz]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::space::Camera;

    /// Fährt mit 125 je Schritt in dieser Höhe; die Kamera rückt wie im Original nach. Liefert den Ort im Bild am Ende.
    fn drive(flag: u32, ours: bool, high: i32) -> (i32, i32) {
        let mut c = Cpu::new(crate::machine::MEMORY);
        let things = 0x700000;
        c.wr32(game::THINGS, things);
        c.wr16(game::TRACKED, 5);
        for (a, v) in [(game::TURN_XZ[0], 46341), (game::TURN_XZ[1], 46341), (game::TILT_Y_XZ[0], -32768), (game::TILT_Y_XZ[1], 56756)] { c.wr32(a, v as u32); }
        c.wr16(game::SCALE, 254);
        let thing = things + 5 * game::THING_SIZE;
        c.wr8(thing + 9, 3);
        c.wr32(thing + 0xc, flag);
        c.wr32(game::CAMERA[0], 5000);
        c.wr32(game::CAMERA[1], 9000);
        c.wr32(thing + 0x1c, (high << 5) as u32);
        c.wr32(thing + 0x20, 9000 << 8);
        let mut chase = Chase::default();
        for i in 0..100 {
            let x = 5000 + i * 125;
            c.wr32(thing + 0x18, (x << 8) as u32);
            for (a, to) in [(game::CAMERA[0], x), (game::CAMERA[1], 9000)] { let v = c.rd32(a) as i32; c.wr32(a, (v + (to - v) / 8) as u32); }
            if ours { chase.step(&mut c); }
        }
        let (x, y, _) = Camera::read(&c).project([5000 + 99 * 125, high, 9000]);
        (x, y)
    }

    #[test]
    fn camera_keeps_vehicles_in_the_middle() {
        let near = |(x, y): (i32, i32)| x.abs() < 6 && y.abs() < 6;
        for high in [0, 800] {
            assert!(!near(drive(game::IN_VEHICLE, false, high)));
            assert!(near(drive(game::IN_VEHICLE, true, high)));
        }
    }
    /// Ein Fahrzeug, das auf einmal steigt und wendet, reißt die Kamera nicht mit und bleibt trotzdem im Bild.
    #[test]
    fn camera_moves_gently() {
        let mut c = Cpu::new(crate::machine::MEMORY);
        let thing = 0x700000 + 5 * game::THING_SIZE;
        c.wr32(game::THINGS, 0x700000);
        c.wr16(game::TRACKED, 5);
        for (a, v) in [(game::TURN_XZ[0], 46341), (game::TURN_XZ[1], 46341), (game::TILT_Y_XZ[0], -32768), (game::TILT_Y_XZ[1], 56756)] { c.wr32(a, v as u32); }
        c.wr16(game::SCALE, 520);
        (c.wr8(thing + 9, 3), c.wr32(thing + 0xc, game::IN_VEHICLE));
        for a in [0, 1] { c.wr32(game::CAMERA[a], 9000); }
        let (mut chase, mut at, mut before, mut last) = (Chase::default(), [9000, 400, 9000], [9000; 2], [0; 2]);
        for i in 0..120 {
            let turned = i >= 60;
            at = [at[0] + if turned { 0 } else { 100 }, at[1] + if (60..66).contains(&i) { 56 } else { 0 }, at[2] + if turned { 100 } else { 0 }];
            for (o, v) in [(0x18, at[0] << 8), (0x1c, at[1] << 5), (0x20, at[2] << 8)] { c.wr32(thing + o, v as u32); }
            chase.step(&mut c);
            let now = [0, 1].map(|a| c.rd32(game::CAMERA[a]) as i32);
            let speed = [now[0] - before[0], now[1] - before[1]];
            if i > 40 {
                assert!((speed[0] - last[0]).abs().max((speed[1] - last[1]).abs()) < 55, "{i}: {last:?} {speed:?}");
                let (x, y, _) = Camera::read(&c).project(at);
                assert!(x.abs() < 160 && y.abs() < 120, "{i}: {x} {y}");
            }
            (before, last) = (now, speed);
        }
    }
    #[test]
    fn people_are_followed_as_ever() { assert_eq!(drive(0, true, 0), drive(0, false, 0)); }
}
