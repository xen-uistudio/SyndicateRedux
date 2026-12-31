// SPDX-FileCopyrightText: 2026 Patrick Pohl
// SPDX-License-Identifier: GPL-3.0-only
//! Auftragsziele: Wer eliminiert werden soll, gilt auch als erledigt, wenn der Spieler ihn überzeugt hat. Das Original kennt
//! solche Ziele („neutralisieren“), benutzt sie aber nur in wenigen Missionen; in den anderen ließ sich der Einsatz dann nicht
//! mehr beenden. Geändert wird nur, was zum Erfolg führt: Stirbt jemand, der leben soll, bleibt es beim Original.

use crate::{cpu::*, game};

/// Arten von Zielen: eine Person oder eine ganze Gruppe tot, dazu die mit „oder überzeugt“.
const DEAD: u16 = 1;
const GROUP_DEAD: u16 = 2;
const HANDLED: u16 = 17;
const GROUP_HANDLED: u16 = 19;

/// Bevor das Spiel ein Ziel prüft: Ziel in ESI, seine Art in AX.
pub fn check(c: &mut Cpu) {
    if c.peek(c.r[ESP] + 24) != game::GOAL_SUCCESS { return; }
    let target = c.rd16(c.r[ESI] + 10);
    let handled = match c.r[EAX] as u16 {
        DEAD if persuaded(c, target) => HANDLED,
        GROUP_DEAD if members(c, target).into_iter().any(|t| persuaded(c, t)) => GROUP_HANDLED,
        _ => return,
    };
    c.r[EAX] = c.r[EAX] & !0xffff | handled as u32;
}

/// Bevor das Spiel das nächste Mitglied der Gruppe in EDI für den Sucher heraussucht: Mit 1 in EBX übergeht es Überzeugte.
pub fn nearest(c: &mut Cpu) {
    if ![GROUP_DEAD, GROUP_HANDLED].contains(&c.rd16(c.r[ESI] + 6)) { return; }
    let group = c.r[EDI] as u16;
    if members(c, group).into_iter().any(|t| persuaded(c, t)) { c.r[EBX] = 1; }
}

fn at(c: &Cpu, thing: u16) -> u32 { c.peek(game::THINGS) + thing as u32 * game::THING_SIZE }

/// Alle, die von Anfang an zu einer Gruppe gehören, auch Tote und Überzeugte.
fn members(c: &mut Cpu, group: u16) -> Vec<u16> {
    let mut all = vec![];
    if group > 255 { return all; }
    let mut next = c.rd16(game::GROUPS + group as u32 * 2);
    while (1..0x8000).contains(&next) && all.len() < game::THING_COUNT as usize {
        all.push(next);
        next = c.rd16(at(c, next) + 0x12);
    }
    all
}

/// Vom Spieler überzeugt, nicht von einem anderen.
fn persuaded(c: &mut Cpu, thing: u16) -> bool {
    if !(1..0x8000).contains(&thing) { return false; }
    let t = at(c, thing);
    if c.rd32(t + 0xc) & 0x80000 == 0 { return false; }
    let me = c.rd8(game::LOCAL_PLAYER) as u32;
    let (owner, agent) = (c.rd16(t + 0x3c), c.rd32(game::PLAYERS + me * game::PLAYER_SIZE + 0x88) as u16);
    c.rd8(at(c, owner) + 0x50) == c.rd8(at(c, agent) + 0x50)
}

#[cfg(test)]
mod tests {
    use super::*;

    const GOAL_AT: u32 = 0x980000;
    /// Agent 1 in Gruppe 5; Gruppe 7 besteht aus 2 und 3. Das Ziel hat die Art `kind` und meint `target`.
    fn mission(kind: u16, target: u16, from: u32) -> Cpu {
        let mut c = Cpu::new(crate::machine::MEMORY);
        c.wr32(game::THINGS, 0x900000);
        c.wr32(game::PLAYERS + 0x88, 1);
        for (thing, group) in [(1, 5), (2, 7), (3, 7), (4, 9)] { let t = at(&c, thing); c.wr8(t + 0x50, group); }
        c.wr16(game::GROUPS + 14, 2);
        let t = at(&c, 2);
        c.wr16(t + 0x12, 3);
        c.wr16(GOAL_AT + 6, kind);
        c.wr16(GOAL_AT + 10, target);
        (c.r[ESI], c.r[EAX], c.r[ESP]) = (GOAL_AT, kind as u32, 0x970000);
        c.wr32(0x970000 + 24, from);
        c
    }
    fn persuade(c: &mut Cpu, thing: u16, by: u16) { let t = at(c, thing); c.wr32(t + 0xc, 0x80000); c.wr16(t + 0x3c, by); }
    fn kind(c: &mut Cpu) -> u32 { check(c); c.r[EAX] }

    #[test]
    fn persuading_counts_for_success() {
        let mut c = mission(GROUP_DEAD, 7, game::GOAL_SUCCESS);
        assert_eq!(kind(&mut c), GROUP_DEAD as u32);
        persuade(&mut c, 3, 1);
        assert_eq!(kind(&mut c), GROUP_HANDLED as u32);
        let mut c = mission(DEAD, 2, game::GOAL_SUCCESS);
        persuade(&mut c, 2, 1);
        assert_eq!(kind(&mut c), HANDLED as u32);
    }

    #[test]
    fn failure_and_rivals_stay_as_they_were() {
        let mut c = mission(GROUP_DEAD, 7, 0x4a8e3c);
        persuade(&mut c, 2, 1);
        assert_eq!(kind(&mut c), GROUP_DEAD as u32);
        let mut c = mission(GROUP_DEAD, 7, game::GOAL_SUCCESS);
        persuade(&mut c, 2, 4);
        assert_eq!(kind(&mut c), GROUP_DEAD as u32);
    }
}
