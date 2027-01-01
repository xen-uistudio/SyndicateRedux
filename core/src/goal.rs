// SPDX-FileCopyrightText: 2026 Patrick Pohl
// SPDX-License-Identifier: GPL-3.0-only
//! Auftragsziele: Wer eliminiert werden soll, gilt auch als erledigt, wenn der Spieler ihn überzeugt hat. Das Original kennt
//! solche Ziele („neutralisieren“), benutzt sie aber nur in wenigen Missionen; in den anderen ließ sich der Einsatz dann nicht
//! mehr beenden. Stirbt jemand, der leben soll, bleibt es beim Original. Bei der Kirche ließ es den Einsatz scheitern, wenn man
//! den Saboteur überzeugte statt tötete, und stürzte dabei ab: Die Meldung dazu hat eine Nummer, die es nicht gibt.

use crate::{cpu::*, game};

/// Arten von Zielen: eine Person oder eine ganze Gruppe tot, dazu die mit „oder überzeugt“.
pub const DEAD: u16 = 1;
pub const GROUP_DEAD: u16 = 2;
pub const HANDLED: u16 = 17;
pub const GROUP_HANDLED: u16 = 19;
pub const PERSUADED: u16 = 9;
/// Ein Treffen; das prüft das Original nie, es bleibt also offen.
const NEVER: u16 = 4;

/// Bevor das Spiel ein Ziel prüft: Ziel in ESI, seine Art in AX.
pub fn check(c: &mut Cpu) {
    let target = c.rd16(c.r[ESI] + 10);
    let from = c.peek(c.r[ESP] + 24);
    if from == game::GOAL_FAILURE && c.r[EAX] as u16 == PERSUADED {
        // Wer sterben soll, darf auch überzeugt werden
        let mission = c.rd16(c.r[ESP] + 28 + 0x10) as u32;
        if all(c, mission).into_iter().any(|g| c.rd16(g + 6) == DEAD && c.rd16(g + 10) == target) { c.r[EAX] = c.r[EAX] & !0xffff | NEVER as u32; }
        return;
    }
    if from != game::GOAL_SUCCESS { return; }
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

/// Die Ziele eines Auftrags, die zum Erfolg führen.
pub fn all(c: &mut Cpu, mission: u32) -> Vec<u32> {
    let goals = c.rd32(game::GOALS);
    let mut next = c.rd16(game::FIRST_GOAL + 76 * mission) as u32;
    let mut found = vec![];
    while next != 0 && found.len() < 100 {
        let goal = goals + 32 * next;
        found.push(goal);
        next = c.rd16(goal) as u32;
    }
    found
}

pub fn at(c: &Cpu, thing: u16) -> u32 { c.peek(game::THINGS) + thing as u32 * game::THING_SIZE }

/// Alle, die von Anfang an zu einer Gruppe gehören, auch Tote und Überzeugte.
pub fn members(c: &mut Cpu, group: u16) -> Vec<u16> {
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
pub fn persuaded(c: &mut Cpu, thing: u16) -> bool {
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
    fn who_should_die_may_be_persuaded() {
        let fails = |target: u16| {
            let mut c = mission(PERSUADED, target, game::GOAL_FAILURE);
            c.wr32(game::GOALS, 0x990000);
            c.wr16(0x970000 + 44, 11);
            c.wr16(game::FIRST_GOAL + 76 * 11, 5);
            for (n, next, what, whom) in [(5, 6, 8, 0), (6, 0, DEAD, 2)] {
                let goal = 0x990000 + 32 * n;
                c.wr16(goal, next);
                c.wr16(goal + 6, what);
                c.wr16(goal + 10, whom);
            }
            kind(&mut c) == PERSUADED as u32
        };
        assert!(!fails(2));
        assert!(fails(3));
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
