// SPDX-FileCopyrightText: 2026 Patrick Pohl
// SPDX-License-Identifier: GPL-3.0-only
//! Cheats: ändern Werte im laufenden Spiel. Einmalige wirken, sobald das Spiel sein nächstes Bild zeigt, die Schalter in
//! jedem Spielschritt neu, solange sie an sind. Alle gelten nur für die eigenen Agenten.

use crate::{cpu::*, game, machine::Machine};
use serde::{Deserialize, Serialize};

#[derive(Deserialize, Clone, Copy, PartialEq, Debug)]
#[serde(rename_all = "lowercase")]
pub enum Cheat {
    Money,
    Scientists,
    /// Ein Forschungstag vergeht, voll bezahlt und ohne Kosten.
    Day,
    /// Tote Agenten stehen dort wieder auf, wo sie liegen.
    Revive,
    /// Der Einsatz gilt als gewonnen; das Spiel zeigt es an und wartet auf Enter.
    Win,
    /// Der Einsatz beginnt von vorn.
    Restart,
    Energy(bool),
    /// Kein Nachladen; Granaten und Minen gehen nicht aus.
    Weapons(bool),
    Health(bool),
    Stamina(bool),
    /// Der Überzeugungsstrahler wirkt auf jeden, ohne dass vorher andere überzeugt sein müssen.
    Persuade(bool),
}

const MONEY: u32 = 100_000;
const SCIENTISTS: i32 = 10;
/// Das Spiel zählt die Forscher in einem Byte mit Vorzeichen.
const MOST_SCIENTISTS: i32 = 100;
const MOST_CREDITS: u32 = 999_999_999;
/// Gesundheit, während das Spiel einen Schritt rechnet: Mehr zieht kein Treffer ab.
const UNBREAKABLE: u16 = 32000;
/// Waffe, die es im Viererpack gibt, und ihr Platz in der Tabelle der Vorräte.
const PACKS: [(u32, u32); 5] = [(0xc, 0), (0xd, 1), (0x6, 2), (0xa, 3), (0xb, 4)];
const FULL_PACK: u8 = 4;

#[derive(Default)]
pub struct State { pub once: Vec<Cheat>, energy: bool, weapons: bool, health: bool, stamina: bool, pub persuade: bool }

/// Geld und Forschung für die Anzeige.
#[derive(Serialize, Clone, Default, PartialEq, Debug)]
pub struct Stock {
    pub credits: i32,
    pub scientists: i32,
    /// Fortschritt der Forschung an Waffe und Körperteil in Prozent; `None`: Nichts ist ausgewählt.
    pub weapon: Option<u32>,
    pub body: Option<u32>,
}

impl State {
    pub fn set(&mut self, cheat: Cheat) {
        match cheat {
            Cheat::Energy(on) => self.energy = on,
            Cheat::Weapons(on) => self.weapons = on,
            Cheat::Health(on) => self.health = on,
            Cheat::Stamina(on) => self.stamina = on,
            Cheat::Persuade(on) => self.persuade = on,
            once => self.once.push(once),
        }
    }
    /// Vor einem Spielschritt.
    pub fn before(&self, c: &mut Cpu) {
        if !(self.energy || self.weapons || self.health || self.stamina) { return; }
        for (i, t) in agents(c) {
            if self.energy { let most = c.rd16(t + 0x94); c.wr16(t + 0x96, most); }
            if self.stamina { let most = c.rd16(t + 0xa2); c.wr16(t + 0xa0, most); }
            if self.health { c.wr16(t + 0x3a, UNBREAKABLE); }
            if self.weapons {
                let (player, carried) = (player(c), c.rd32(t + 0xa4));
                c.write(player + 0x11a + i * 32, &[0; 32]);
                for (weapon, place) in PACKS { if carried >> (weapon - 1) & 1 != 0 { c.wr8(player + 0x106 + place * 4 + i, FULL_PACK); } }
            }
        }
    }
    /// Danach, bevor jemand die Werte anzeigt.
    pub fn after(&self, c: &mut Cpu) {
        if !self.health { return; }
        for (_, t) in agents(c) { let most = c.rd16(t + 0x7e); c.wr16(t + 0x3a, most); }
    }
}

fn player(c: &mut Cpu) -> u32 { game::PLAYERS + c.rd8(game::LOCAL_PLAYER) as u32 * game::PLAYER_SIZE }
/// Die eigenen Agenten, die noch leben: Nummer im Trupp und Adresse.
fn agents(c: &mut Cpu) -> Vec<(u32, u32)> { squad(c).into_iter().filter(|&(_, t)| c.peek(t + 0xc) & 2 == 0).collect() }
/// Alle eigenen Agenten, auch die toten.
fn squad(c: &mut Cpu) -> Vec<(u32, u32)> {
    let (player, things) = (player(c), c.rd32(game::THINGS));
    let count = (c.rd8(game::AGENTS) as u32).min(4);
    (0..count).map(|i| (i, c.peek(player + 0x9c + 4 * i))).filter(|&(_, t)| things != 0 && t >= things && (t - things) % game::THING_SIZE == 0).collect()
}
/// Vor dem Vergleich, ob die Überzeugungskraft reicht: Angreifer in ECX, nötige Kraft in ESI.
pub fn persuade(c: &mut Cpu) {
    if c.rd8(c.r[ECX] + 0xd) & 0x20 == 0 { return; } // nicht vom Spieler gesteuert
    c.r[ESI] = 0;
    // Manche hören sonst nur auf den stärkeren Strahler
    let sp = c.r[ESP];
    c.wr32(sp + 0x28, 0);
}

/// Weckt alle toten Agenten auf; `false`: Es gab keine.
fn revive(c: &mut Cpu) -> bool {
    const DYING: u16 = 0xc;
    const DEAD: u16 = 0xd;
    const WAITING: u16 = 5;
    let mut any = false;
    for (_, t) in squad(c) {
        let (flags, state) = (c.rd32(t + 0xc), c.rd16(t + 0xa));
        if c.rd8(t + 9) != 3 || flags & 2 == 0 || !matches!(state, DYING | DEAD) { continue; }
        any = true;
        c.wr32(t + 0xc, flags & !0x5200_0002); // tot, im Fahrzeug, unsichtbar, brennt
        c.wr16(t + 0xa, WAITING);
        for (most, now) in [(0x7e, 0x3a), (0x94, 0x96), (0xa2, 0xa0)] { let v = c.rd16(t + most); c.wr16(t + now, v); }
        // Er steht ohne gezogene Waffe da; das Bild dazu wie in den Funktionen des Spiels
        for at in [0x6c, 0x6d, 0x99] { c.wr8(t + at, 0); }
        let (kind, angle) = (c.rd8(t + 8) as u32, c.rd8(t + 0x57) as u32);
        let (first, starts) = (c.rd16(game::MOVES + kind * 44), c.rd32(game::MOVE_STARTS));
        let picture = c.rd16(starts + (first as u32 + angle) * 2);
        c.wr16(t + 0x24, picture);
        c.wr16(t + 0x26, first.wrapping_sub(1));
        // Was das Spiel beim Tod gezählt hat
        let less = |c: &mut Cpu, at: u32| { let n = c.rd16(at); c.wr16(at, n.saturating_sub(1)); };
        if state == DEAD {
            let group = game::LOSSES + c.rd8(t + 0x50) as u32 * 16;
            less(c, group);
            let alive = c.rd16(group + 2);
            c.wr16(group + 2, alive.wrapping_add(1));
        }
        let lost = game::AGENTS_LOST + c.rd16(game::MISSION_PLACE) as u32 * 40;
        let n = c.rd8(lost);
        c.wr8(lost, n.saturating_sub(1));
    }
    any
}
/// Ist der laufende Einsatz schon gescheitert, prüft das Spiel seine Ziele nicht mehr. Danach wieder.
fn reopen(c: &mut Cpu) {
    let now = c.rd16(game::MISSION_NOW);
    for i in 1..50 { if c.rd16(game::MISSIONS + i * 2) == now && c.rd16(game::MISSION_STATES + i * 2) == 0xffff { c.wr16(game::MISSION_STATES + i * 2, 0); } }
}

pub fn stock(c: &mut Cpu) -> Stock {
    let progress = |c: &mut Cpu, now: u32, table: u32, days: u32| {
        let i = c.rd8(now) as i8;
        (0..32).contains(&i).then(|| { let i = i as u32; let day = c.rd8(days + i).min(9) as u32; c.rd16(table + i * 20 + day * 2) as u32 * 100 / 0x6400 })
    };
    Stock {
        credits: c.rd32(game::CREDITS) as i32, scientists: c.rd8(game::SCIENTISTS) as i8 as i32,
        weapon: progress(c, game::RESEARCH_NOW, game::RESEARCH, game::RESEARCH_DAYS), body: progress(c, game::RESEARCH_NOW + 1, game::RESEARCH + 640, game::RESEARCH_DAYS + 32),
    }
}

/// Führt die einmaligen Cheats aus. `mission`: Es läuft ein Einsatz.
pub fn run(m: &mut Machine, mission: bool) {
    for cheat in std::mem::take(&mut m.cheats.once) {
        match cheat {
            Cheat::Money => { let c = &mut m.c; let now = c.rd32(game::CREDITS); c.wr32(game::CREDITS, now.saturating_add(MONEY).min(MOST_CREDITS)); }
            Cheat::Scientists => {
                let c = &mut m.c;
                let now = c.rd8(game::SCIENTISTS) as i8 as i32;
                c.wr8(game::SCIENTISTS, (now.max(0) + SCIENTISTS).min(MOST_SCIENTISTS).max(now) as u8);
                // Ohne Labor zeigt das Spiel die Forschung nicht einmal an
                if c.rd8(game::LABS) == 0 { c.wr8(game::LABS, 1); }
            }
            Cheat::Day => {
                // Geld, Ausgaben und Unfälle im Labor gehören zu echten Tagen
                let (scientists, credits, spent) = (m.c.rd8(game::SCIENTISTS), m.c.rd32(game::CREDITS), m.c.rd32(game::SPENT));
                for kind in 0..2 {
                    let now = m.c.rd8(game::RESEARCH_NOW + kind);
                    if now >= 32 { continue; }
                    let (costs, at) = (m.c.rd16(game::RESEARCH_COSTS[kind as usize] + (now as u32 + 1) * [25, 24][kind as usize]) as u32 * 100, game::FUNDING + kind * 4);
                    let funding = m.c.rd32(at);
                    m.c.wr32(at, funding.max(costs));
                    m.c.wr32(game::CREDITS, MOST_CREDITS);
                    m.call(game::RESEARCH_DAY, false, &[], &[(EAX, kind)]);
                    m.c.wr32(at, funding);
                    // Wie nach einem Einsatz: Was fertig ist, meldet das Spiel und bietet es an
                    if m.c.rd8(game::RESEARCH_NOW + kind) != now { let at = game::RESEARCH_NEWS + kind * 4; let news = m.c.rd32(at); m.c.wr32(at, news | 1 << now); }
                }
                m.call(game::RESEARCH_OFFER, false, &[], &[]);
                m.c.wr8(game::SCIENTISTS, scientists);
                m.c.wr32(game::CREDITS, credits);
                m.c.wr32(game::SPENT, spent);
            }
            Cheat::Revive if mission => if revive(&mut m.c) { reopen(&mut m.c) },
            Cheat::Win if mission => { reopen(&mut m.c); m.c.wr8(game::OUTCOME, 1); }
            Cheat::Restart if mission => m.c.wr8(game::KEY_RESTART, 1),
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Ein Agent mit halb leeren Werten und einer Granate.
    fn mission() -> (Cpu, u32) {
        let mut c = Cpu::new(crate::machine::MEMORY);
        let (things, t) = (0x900000, 0x900000 + game::THING_SIZE);
        c.wr32(game::THINGS, things);
        c.wr8(game::AGENTS, 1);
        c.wr32(game::PLAYERS + 0x9c, t);
        for (at, v) in [(0x94, 1000), (0x96, 5), (0xa2, 900), (0xa0, 6), (0x7e, 800), (0x3a, 7)] { c.wr16(t + at, v); }
        c.wr32(t + 0xa4, 1 << 5);
        c.wr8(game::PLAYERS + 0x106 + 8, 1);
        c.wr8(game::PLAYERS + 0x11a + 6, 30);
        (c, t)
    }

    #[test]
    fn switches_change_only_their_value() {
        let values = |c: &mut Cpu, t: u32| [0x96, 0xa0, 0x3a].map(|at| c.rd16(t + at));
        for (cheat, step, end) in [(Cheat::Energy(true), [1000, 6, 7], [1000, 6, 7]), (Cheat::Stamina(true), [5, 900, 7], [5, 900, 7]), (Cheat::Health(true), [5, 6, UNBREAKABLE], [5, 6, 800])] {
            let ((mut c, t), mut s) = (mission(), State::default());
            s.set(cheat);
            s.before(&mut c);
            assert_eq!(values(&mut c, t), step);
            s.after(&mut c);
            assert_eq!(values(&mut c, t), end);
        }
    }

    #[test]
    fn packs_fill_up_only_when_carried() {
        let ((mut c, _), mut s) = (mission(), State::default());
        s.set(Cheat::Weapons(true));
        s.before(&mut c);
        assert_eq!((c.rd8(game::PLAYERS + 0x106 + 8), c.rd8(game::PLAYERS + 0x11a + 6), c.rd8(game::PLAYERS + 0x106)), (FULL_PACK, 0, 0));
    }

    #[test]
    fn the_dead_rise_and_the_mission_goes_on() {
        let (mut c, t) = mission();
        assert!(!revive(&mut c));
        for (at, v) in [(0xc, 0x4000_2002), (0x18, 77)] { c.wr32(t + at, v); }
        c.wr16(t + 0xa, 0xd);
        for (at, v) in [(9, 3), (0x50, 2), (0x57, 1), (0x99, 6)] { c.wr8(t + at, v); }
        c.wr16(game::MOVES, 10);
        c.wr32(game::MOVE_STARTS, 0x980000);
        c.wr16(0x980000 + 22, 123);
        for (at, v) in [(game::LOSSES + 32, 1), (game::LOSSES + 34, 3), (game::MISSION_NOW, 9), (game::MISSIONS + 4, 9), (game::MISSION_STATES + 4, 0xffff)] { c.wr16(at, v); }
        c.wr8(game::AGENTS_LOST, 1);
        assert!(revive(&mut c));
        reopen(&mut c);
        assert_eq!((c.rd32(t + 0xc), c.rd16(t + 0xa), c.rd16(t + 0x3a), c.rd8(t + 0x99), c.rd16(t + 0x24), c.rd16(t + 0x26), c.rd32(t + 0x18)), (0x2000, 5, 800, 0, 123, 9, 77));
        assert_eq!((c.rd16(game::LOSSES + 32), c.rd16(game::LOSSES + 34), c.rd8(game::AGENTS_LOST), c.rd16(game::MISSION_STATES + 4)), (0, 4, 0, 0));
    }

    #[test]
    fn the_dead_stay_dead() {
        let ((mut c, t), mut s) = (mission(), State::default());
        c.wr32(t + 0xc, 2);
        s.set(Cheat::Health(true));
        s.before(&mut c);
        s.after(&mut c);
        assert_eq!(c.rd16(t + 0x3a), 7);
    }
}
