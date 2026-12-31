// SPDX-FileCopyrightText: 2026 Patrick Pohl
// SPDX-License-Identifier: GPL-3.0-only
//! Eigener Zoom im Einsatz. Das Original lässt je nach Waffe nur ein Stück weit hinaus und zeichnet immer 30 mal 30
//! Felder der Karte. Sobald der Spieler selbst zoomt, gilt sein Wert, und die gezeichnete Fläche wächst mit.

use crate::{cpu::Cpu, game};

/// Maßstab bei 640 mal 480: am nächsten wie im Original, am weitesten halb so groß wie dort.
const NEAR: f32 = 520.0;
const FAR: f32 = 127.0;
/// Bis zu diesem Maßstab reicht die Fläche des Originals.
const USUAL: u32 = 254;
const AREA: u32 = 30;
/// Um diesen Teil des Zuwachses an Breite muss die Fläche mindestens mitwachsen; wo Platz ist, wächst sie um den ganzen.
const GROWTH: f32 = 0.6;
/// Das Original zeigt 640 Punkte breit, ein breites Fenster mehr; darüber bleiben die Seiten schwarz.
pub const NARROW: u32 = 640;
pub const WIDEST: u32 = 1152;
/// Mehr passt nicht in die Tabelle der Lichter: Seite mal (Seite + 1) Einträge.
const MOST: u32 = 62;

/// Neues Ziel nach einer Drehung am Mausrad.
pub fn turn(c: &Cpu, target: Option<f32>, factor: f32, width: u32) -> f32 {
    (target.unwrap_or((c.peek(game::SCALE) & 0xffff) as f32) * factor).clamp(far(width), NEAR)
}

/// So viel größer wird die Fläche im breiten Bild.
fn more(width: u32, part: f32) -> f32 { 1.0 + part * (width.max(NARROW) - NARROW) as f32 / NARROW as f32 }
/// Der weiteste Maßstab: so weit, wie die größte Fläche das Bild noch füllt.
pub fn far(width: u32) -> f32 { FAR.max((AREA * USUAL) as f32 * more(width, GROWTH) / MOST as f32).ceil() }

/// Nähert den Maßstab dem Ziel um einen Spielschritt; ersetzt `game::ZOOM`.
pub fn approach(c: &mut Cpu, target: f32) {
    let (now, target) = (c.rd16(game::SCALE) as i32, target.round() as i32);
    let way = target - now;
    let scale = now + if way.abs() < 4 { way.signum() } else { way * 3 / 8 };
    c.wr16(game::SCALE, scale as u16);
}

/// Seite der Fläche, die bei diesem Maßstab das Bild füllt; immer gerade, sonst verschiebt sich der Boden.
fn side(scale: u32, width: u32) -> u32 { (((AREA * USUAL) as f32 * more(width, 1.0) / scale.max(1) as f32).ceil() as u32).next_multiple_of(2).clamp(AREA, MOST) }

/// Passt die gezeichnete Fläche an den Maßstab an. Die Lichter von Schüssen liegen schon in einer Tabelle nach
/// der alten Größe und ziehen mit um.
pub fn cover(c: &mut Cpu, scale: u32, width: u32) {
    let (old, new) = (c.rd16(game::AREA) as u32, side(scale, width));
    if old == new || old == 0 || old > MOST { return; }
    let lights = c.slice(game::LIGHTS, game::LIGHT_COUNT as usize * 2).to_vec();
    let mut moved = vec![0; lights.len()];
    let shift = (new as i32 - old as i32) / 2;
    for z in 0..=old as i32 {
        for x in 0..old as i32 {
            let (to_x, to_z) = (x + shift, z + shift);
            if !(0..new as i32).contains(&to_x) || !(0..=new as i32).contains(&to_z) { continue; }
            let (from, to) = ((z * old as i32 + x) as usize * 2, (to_z * new as i32 + to_x) as usize * 2);
            moved[to..to + 2].copy_from_slice(&lights[from..from + 2]);
        }
    }
    c.write(game::LIGHTS, &moved);
    for k in [0, 2] {
        let corner = c.rd16(game::LIGHT_CORNER + k);
        c.wr16(game::LIGHT_CORNER + k, corner.wrapping_sub((shift * 256) as u16));
        c.wr16(game::AREA + k, new as u16);
    }
}

/// Das Spiel verteilt seinen Speicher nach dieser Tabelle. Für die größere Fläche braucht es mehr Platz.
pub fn make_room(c: &mut Cpu) {
    for (at, count) in game::ROOM {
        // Vor der Anzahl steht die Größe eines Eintrags. Der Block muss mitwachsen, sonst laufen die Bereiche in die Texturen
        let (size, old) = (c.rd16(at - 2) as u32, c.rd32(at));
        if old >= count { continue; }
        c.wr32(at, count);
        let block = c.rd32(game::BLOCK);
        c.wr32(game::BLOCK, block + ((count - old) * size).next_multiple_of(4));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn area_fits_the_tables() {
        assert_eq!(side(520, NARROW), AREA);
        assert_eq!(side(USUAL, NARROW), AREA);
        assert_eq!(far(NARROW), FAR);
        for width in (NARROW..=WIDEST).step_by(64) {
            for scale in far(width) as u32..=NEAR as u32 {
                let n = side(scale, width);
                assert!(n % 2 == 0 && (n * scale) as f32 >= (AREA * USUAL) as f32 * more(width, GROWTH) && n * (n + 1) <= game::LIGHT_COUNT, "{width} {scale}: {n}");
            }
        }
    }

    #[test]
    fn lights_keep_their_place() {
        let mut c = Cpu::new(crate::machine::MEMORY);
        for k in [0, 2] { c.wr16(game::AREA + k, 30); }
        c.wr16(game::LIGHTS + (12 * 30 + 7) * 2, 99);
        cover(&mut c, FAR as u32, NARROW);
        let side = side(FAR as u32, NARROW);
        let shift = (side - 30) / 2;
        assert_eq!(c.rd16(game::LIGHTS + ((12 + shift) * side + 7 + shift) * 2), 99);
        cover(&mut c, 520, NARROW);
        assert_eq!((c.rd16(game::AREA), c.rd16(game::LIGHTS + (12 * 30 + 7) * 2)), (30, 99));
    }

    #[test]
    fn zoom_reaches_its_target() {
        let mut c = Cpu::new(crate::machine::MEMORY);
        c.wr16(game::SCALE, 520);
        for _ in 0..40 { approach(&mut c, FAR); }
        assert_eq!(c.rd16(game::SCALE), FAR as u16);
    }
}
