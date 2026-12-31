// SPDX-FileCopyrightText: 2026 Patrick Pohl
// SPDX-License-Identifier: GPL-3.0-only
//! Alles, was der Launcher zu einem Bild selbst zeichnet.

use crate::{cheat::Stock, desk::{self, Desk}, cpu::*, game, hud::{sprite, text, Hud, Patch}, menu::Menu};
use serde::Serialize;

#[derive(Serialize, Clone, Default)]
pub struct View {
    pub hud: Option<Hud>,
    pub menu: Option<Menu>,
    /// Statt des Menüs: eines, das der Launcher ganz selbst baut.
    pub desk: Option<Desk>,
    pub pause: Option<Pause>,
    pub pointer: Patch,
    pub stock: Stock,
}

impl View {
    /// Alle Bildstücke, in der Reihenfolge, in der die Oberfläche sie erwartet.
    pub fn patches(&self) -> impl Iterator<Item = &Patch> {
        self.menu.iter().flat_map(|m| &m.pictures).chain([&self.pointer])
    }
}

/// Mauszeiger des Spiels; X und Y sind der Abstand zur Spitze.
pub fn pointer(c: &mut Cpu) -> Patch {
    let shape = c.rd32(game::POINTER);
    if shape == 0 { return Patch::default(); }
    Patch { x: c.rd32(game::POINTER_SPOT) as i32, y: c.rd32(game::POINTER_SPOT + 4) as i32, ..sprite(c, shape) }
}

/// Knopf im Pausenmenü: Klickfläche in Bildpunkten.
#[derive(Serialize, Clone, Default, PartialEq, Debug)]
pub struct Button { pub text: String, pub x: i32, pub y: i32, pub width: i32, pub height: i32, pub on: bool }

/// Das Pausenmenü; die Plätze stehen im Original fest im Code.
#[derive(Serialize, Clone, Default, PartialEq, Debug)]
pub struct Pause {
    pub title: String,
    pub mission: String,
    /// Effekte und Musik: Beschriftung und Stand von 0 bis 1. Danach regelt der Launcher sie selbst, siehe `desk::Action::Volume`.
    pub volumes: Vec<(String, f32)>,
    /// Weiter, Ende. Die Detailstufe des Spiels gibt es nicht mehr, siehe `no_detail`.
    pub buttons: Vec<Button>,
}

pub fn pause(c: &mut Cpu) -> Pause {
    let named = |c: &mut Cpu, at: u32| { let a = c.rd32(at); text(c, a, 60) };
    let parts = desk::volumes(c);
    let volumes = vec![(named(c, 0x5a5f14), parts[0]), (named(c, 0x5a5f18), parts[1])];
    let font = c.rd32(game::FONT);
    let buttons = [(0x5a5fa4, 140), (0x5a5f7c, 197)].map(|(t, x)| {
        let text = named(c, t);
        let width = text.chars().map(|l| c.rd8(font + (upper(u8::try_from(l as u32).unwrap_or(b'A')) as u32 - 31) * 6 + 4) as i32).sum::<i32>() + 4;
        Button { x: (x - width / 2) * 2, y: 268, width: width * 2, height: 18, on: false, text }
    }).to_vec();
    Pause { title: named(c, 0x5a6200), mission: text(c, game::MISSION, 60), volumes, buttons }
}

/// Statt der Detailstufe des Spiels gibt es unsere Grafikqualität: Es malt immer mit der hohen, und seine Knöpfe dafür sind weg.
pub fn no_detail(c: &mut Cpu) {
    for at in game::DETAIL_READ { c.write(at, &[0xb0, 1, 0x90, 0x90, 0x90]); } // mov al, 1
    let (from, to) = game::DETAIL_BUTTONS;
    c.write(from, &[0xe9]);
    c.write(from + 1, &to.wrapping_sub(from + 5).to_le_bytes());
}
/// Gehört dieser Eintrag eines Menüs zur Detailstufe? `seen`: Ihre Beschriftung kam in dieser Liste schon vor.
pub fn is_detail(c: &mut Cpu, at: u32, seen: &mut bool) -> bool {
    match c.rd8(at + 0x17) {
        2 => { let text = c.rd32(at + 0xc); let found = game::DETAIL_TEXTS.iter().any(|&t| c.rd32(t) == text); *seen |= found; found }
        // Die Kästen um ihre beiden Knöpfe
        1 => *seen && matches!((c.rd16(at), c.rd16(at + 2)), (455 | 543, 129) | (456 | 544, 130)),
        _ => false,
    }
}

/// Buchstabe zu einem Byte: Das Spiel mischt Texte aus DOS (Codepage 437) und Windows, und seine Schriften kennen beides.
pub fn letter(b: u8) -> char {
    const DOS: [char; 38] = ['Ç', 'ü', 'é', 'â', 'ä', 'à', 'å', 'ç', 'ê', 'ë', 'è', 'ï', 'î', 'ì', 'Ä', 'Å', 'É', 'æ', 'Æ', 'ô', 'ö', 'ò', 'û', 'ù', 'ÿ', 'Ö', 'Ü', '¢', '£', '¥', '₧', 'ƒ', 'á', 'í', 'ó', 'ú', 'ñ', 'Ñ'];
    DOS.get((b as usize).wrapping_sub(0x80)).copied().unwrap_or(b as char)
}
/// Großbuchstabe in der Zeichentabelle des Spiels.
pub fn upper(b: u8) -> u8 { match b { 0x81 => 0x9a, 0x82 => 0x90, 0x84 => 0x8e, 0x94 => 0x99, 0xa4 => 0xa5, b'a'..=b'z' | 0xe0..=0xf6 | 0xf8..=0xfe => b - 32, b => b } }
