// SPDX-FileCopyrightText: 2026 Patrick Pohl
// SPDX-License-Identifier: GPL-3.0-only
//! Abkürzungen beim Malen: Das Spiel rechnet jede Ecke des Bodens und der Häuser einzeln auf den Bildschirm um. Weit weg
//! gezoomt und im breiten Bild ist das der größte Teil der Arbeit; hier geschieht dasselbe mit denselben ganzen Zahlen
//! ohne den nachgebildeten Prozessor.

use crate::{cpu::*, game};

/// Ergebnis für eine Ecke: Spalte, Zeile, Tiefe und an welchen Rändern sie draußen liegt.
struct Corner { x: i32, y: i32, deep: i32, out: u8 }

/// Ort relativ zur Kamera, ohne deren Höhe; `limit` ist die Stelle im Code, an der die kleinste erlaubte Zahl steht.
fn project(c: &Cpu, [x, y, z]: [i32; 3], limit: u32) -> Corner {
    let v = |a: u32| c.peek(a) as i32;
    let mul = |a: i32, b: i32| a.wrapping_mul(b);
    let ([tx, tz], [ty, txz]) = (game::TURN_XZ.map(v), game::TILT_Y_XZ.map(v));
    let y = y.wrapping_sub(v(game::EYE_HEIGHT) << 3);
    let a = mul(x, tz).wrapping_sub(mul(z, tx)) >> 16;
    let b = mul(x, tx).wrapping_add(mul(z, tz)) >> 16;
    let up = mul(y, txz).wrapping_sub(mul(ty, b)) >> 16;
    let deep = mul(b, txz).wrapping_add(mul(y, ty)) >> 16;
    let scale = v(game::SCALE) as i16 as i32;
    let far = c.peek(game::VIEW_KIND) as u8 == 5;
    let near = |v: i32| { let v = mul(v, scale) >> 11; if far { mul(v, 0x4000 - deep) >> 14 } else { v } };
    let least = v(limit);
    let mut out = 0x40;
    let mut clip = |at: i32, size: i32, low: u8, high: u8| if at < 0 { out |= low; at.max(least) } else if at >= size { out |= high; at.min(-least) } else { at };
    let x = clip(v(game::MIDDLE[0]).wrapping_add(near(a)), v(game::VECTOR_SIZE), 1, 2);
    let y = clip(v(game::MIDDLE[1]).wrapping_sub(near(up)), v(game::VECTOR_SIZE + 4), 4, 8);
    Corner { x, y, deep, out }
}

/// Eine Ecke des Bodens, vor `game::GROUND_CORNER`: Ihr Platz in der Reihe steht in EBX, ihr Feld in ESI.
pub fn ground(c: &mut Cpu) {
    let (sp, to) = (c.r[ESP], c.r[EBX]);
    let z = c.peek(sp + 0xe1c).wrapping_sub(c.peek(game::CAMERA[1]));
    let k = project(c, [c.peek(sp + 0xde4) as i32, c.peek(sp + 0xde8) as i32, z as i32], game::GROUND_CORNER_LEAST);
    c.wr8(to + 8, k.out);
    c.wr16(to, k.x as u16);
    c.wr16(to + 2, k.y as u16);
    c.wr32(to + 4, k.deep as u32);
    // noch keine Helligkeit
    c.wr16(to + 0xb, 0xffff);
    let x = c.peek(sp + 0xe18).wrapping_add(0x100);
    c.wr32(sp + 0xe18, x);
    c.r[EBX] = to + 0x1a;
    c.r[ESI] = c.r[ESI].wrapping_add(0x12);
    c.r[EBP] = c.r[EBP].wrapping_add(1);
    c.eip = game::GROUND_CORNER_DONE;
}

/// Eine Ecke eines Hauses, vor `game::HOUSE_CORNER`.
pub fn house(c: &mut Cpu) {
    let sp = c.r[ESP];
    let k = project(c, [0x3c, 0x40, 0x44].map(|o| c.peek(sp + o) as i32), game::HOUSE_CORNER_LEAST);
    for (o, v) in [(0x28, k.x), (0x2c, k.y), (0x44, k.deep)] { c.wr32(sp + o, v as u32); }
    c.wr8(sp + 0x4e, k.out);
    c.eip = game::HOUSE_CORNER_DONE;
}

/// Reicht nach so vielen Lampen je Ecke.
const LAMPS: usize = 100;
/// Die hellste Ecke, die das Spiel rechnet, und was es darüber nimmt.
const BRIGHT: (i32, u16) = (0x7e00, 0x7f00);

/// Helligkeit einer Bodenecke: Grundlicht des Felds, Licht von Schüssen (an `shots`), Wellen und alle Lampen, die hierher reichen.
fn light(c: &mut Cpu, tile: u32, shots: u32, wave: u32, limit: usize) -> u16 {
    let mut sum = ((c.rd16(shots) as i16 as i32) << 8) + c.rd16(wave) as i16 as i32 + 0x100 + ((c.rd16(tile + 0xc) as i32) << 7);
    let (links, lamps) = (c.rd32(game::LIGHT_LINKS), c.rd32(game::LAMPS));
    let mut next = c.rd16(tile + 2) as u32;
    for _ in 0..limit {
        if next == 0 { break; }
        let link = links + next * 6;
        let lamp = lamps + c.rd16(link + 2) as u32 * 32;
        sum = sum.wrapping_add(c.rd16(lamp) as i16 as i32 * c.rd16(link) as i32);
        next = c.rd16(link + 4) as u32;
    }
    if sum > BRIGHT.0 { BRIGHT.1 } else { sum as u16 }
}

/// Eine Reihe Bodenfelder, vor `game::GROUND_ROW`: Aus den umgerechneten Ecken zweier Reihen werden Einträge der Zeichenliste.
/// EDI zeigt auf den nächsten freien.
pub fn row(c: &mut Cpu) {
    let sp = c.r[ESP];
    let [column, mut shots, mut near, mut far, mut x, line] = [0xdf8, 0xe04, 0xe08, 0xe44, 0xe18, 0xe48].map(|o| c.rd32(sp + o));
    let (z, wide, all, kind) = (c.rd32(sp + 0xe1c) as i32, c.rd16(game::AREA) as u32, c.rd32(game::GROUND), c.rd8(game::VIEW_KIND));
    let mut to = c.r[EDI];
    for _ in column..wide {
        let number = c.rd16(game::GROUND_NEXT);
        if number > game::GROUND_MOST { break; }
        let tile = all.wrapping_add((((x as i32) >> 8) as u32).wrapping_add(line).wrapping_mul(18));
        let out = [near + 8, near + 0x22, far + 8, far + 0x22].map(|a| c.rd8(a));
        let inside = |v: i32| v > 0 && v < 0x8000;
        let seen = out.iter().all(|o| o & 0x20 == 0) && out.iter().fold(15, |a, o| a & o) == 0 && inside(x as i32) && inside(z);
        if seen && (kind == 2 || c.rd8(tile + 5) & 0x80 == 0) {
            let mut deep = i32::MIN;
            // Reihum: jede Ecke mit ihrem Feld, ihrem Licht von Schüssen und der Stelle, von der das Spiel die Wellen nimmt
            let corners = [(near, tile, shots, near), (near + 0x1a, tile + 18, shots + 2, near + 0x1a), (far + 0x1a, tile + 0x912, shots + 2 + wide * 2, near + 0x1a), (far, tile + 0x900, shots + wide * 2, near + 0x1a)];
            for (i, (corner, below, shots, wave)) in corners.into_iter().enumerate() {
                let i = i as u32;
                for k in 0..2 { let v = c.rd16(corner + k * 2); c.wr16(to + k * 8 + i * 2, v); }
                deep = deep.max(c.rd32(corner + 4) as i32);
                let mut bright = c.rd16(corner + 0xb);
                if (bright as i16) < 0 {
                    bright = light(c, below, shots, wave + 9, if i == 1 { usize::MAX } else { LAMPS });
                    c.wr16(corner + 0xb, bright);
                }
                c.wr16(to + 0x18 + i * 2, bright);
                c.wr8(below + 4, ((bright as i16) >> 9) as u8);
            }
            let (texture, flags) = (c.rd16(tile), c.rd8(tile + 5));
            let mut further = 0;
            if texture == 0 {
                let colour = c.rd8(game::GROUND_COLOUR);
                c.wr8(to + 0x20, colour);
                c.wr8(to + 0x21, 4);
            } else {
                if texture & 0x8000 != 0 {
                    let high = c.rd16(tile + 6) as i16 > 0;
                    let scale = c.rd16(game::SCALE) as i16 as i32;
                    further = match (c.rd8(game::GROUND_LARGE) != 0, high) { (false, true) => 0x9c4, (false, false) => 0xdac, (true, true) => scale * 0x1f4 >> 8, (true, false) => scale * 0x3a98 >> 8 };
                }
                let at = c.rd32(game::GROUND_TEXTURES) + (texture & 0x3fff) as u32 * 18;
                c.wr32(to + 0x10, at);
                c.wr8(to + 0x21, if flags & 0x20 != 0 { 0x15 } else { 5 });
            }
            if flags & 1 != 0 { for i in 0..4 { c.wr16(to + 0x18 + i * 2, 0x3f00); } }
            c.wr8(to + 0x22, flags);
            c.wr16(to + 0x25, (tile.wrapping_sub(all) / 18) as u16);
            let v = c.rd8(tile + 0xf);
            c.wr8(to + 0x23, v);
            let v = c.rd16(tile + 0x10) >> 12;
            c.wr8(to + 0x24, v as u8);
            // In die Liste nach Tiefe: Art, Nummer, dann der bisherige erste Eintrag dieser Tiefe
            let deep = match deep.wrapping_add(further + 0xc8 + 0x1388).max(1) { d if d >= 0x2710 => 0x270d, d => d };
            let (entry, bucket) = (c.rd32(game::LIST_END_AT), game::DEPTHS + deep as u32 * 2);
            c.wr8(entry, if c.peek(tile + 1) & 0x40 != 0 { 6 } else { 4 });
            c.wr16(entry + 1, number);
            let (first, own) = (c.rd16(bucket), c.rd16(game::LIST_NUMBER));
            c.wr16(entry + 3, first);
            c.wr32(game::LIST_END_AT, entry + 5);
            c.wr16(bucket, own);
            c.wr16(game::LIST_NUMBER, own.wrapping_add(1));
            c.wr16(game::GROUND_NEXT, number.wrapping_add(1));
            to += 0x27;
        }
        (shots, near, far, x) = (shots + 2, near + 0x1a, far + 0x1a, x.wrapping_add(0x100));
    }
    for (o, v) in [(0xe04, shots), (0xe08, near), (0xe44, far), (0xe18, x)] { c.wr32(sp + o, v); }
    c.r[EDI] = to;
    c.eip = game::GROUND_ROW_DONE;
}

/// Sucht die Dinge auf den Feldern einer Reihe, vor `game::THINGS_ROW`: überspringt alle Felder, auf denen nichts steht. Die
/// Nummer des Felds steht in ECX, ihre Anzahl in ESI. `false`: Hier steht etwas, das Spiel soll nachsehen.
pub fn empty(c: &mut Cpu) -> bool {
    let sp = c.r[ESP];
    let [x, mut z, step] = [0xe18, 0xe1c, 0xe5c].map(|o| c.rd32(sp + o));
    let ground = c.rd32(game::GROUND);
    while (c.r[ECX] as i32) < c.r[ESI] as i32 {
        let inside = |v: u32| (1..0x8000).contains(&(v as i32));
        if inside(x) && inside(z) {
            let tile = ground + ((z >> 8) * 128 + (x >> 8)) * 18;
            if c.rd16(tile + 8) != 0 || c.rd16(tile + 0xa) != 0 { break; }
        }
        z = z.wrapping_add(step);
        c.r[ECX] += 1;
    }
    c.wr32(sp + 0xe1c, z);
    if c.r[ECX] as i32 >= c.r[ESI] as i32 { c.eip = game::THINGS_ROW_DONE; return true; }
    false
}
