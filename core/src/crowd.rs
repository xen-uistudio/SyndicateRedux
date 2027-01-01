// SPDX-FileCopyrightText: 2026 Patrick Pohl
// SPDX-License-Identifier: GPL-3.0-only
//! Überzeugte steuern. Im Original laufen sie nur hinter ihrem Agenten her; hier kann der Spieler sie auswählen und ihnen
//! Befehle geben. Wer keinen hat, für den bleibt alles beim Original. Laufen, Schießen und Aufheben erledigen auch mit
//! Befehl die Funktionen des Spiels. Im Netzwerk gibt es das nicht, die anderen Rechner wüssten nichts davon.

use crate::{cpu::*, game, hud::Command, machine::Machine};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Serialize, Clone, Default, PartialEq, Debug)]
pub struct Follower {
    pub id: u16,
    /// Art wie bei den Punkten des Suchers: 0 Zivilist, 1 Agent, 2 Kirche, 3 Punk, 4 Söldner, 5 Polizei, 6 Forscher.
    pub kind: u8,
    pub armed: bool,
    pub picked: bool,
    /// 0 folgt, 1 unterwegs, 2 hält die Stellung, 3 greift an, 4 holt etwas.
    pub doing: u8,
    pub weapons: Vec<u8>,
    /// Waffe in der Hand, 0 für keine.
    pub held: u8,
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Debug)]
enum Order {
    /// Wie nah er schon war und wie viele Spielschritte er seither nicht näher kam.
    Go(i64, u8),
    Hold,
    Attack(u16),
    Fetch,
}

#[derive(Serialize, Deserialize, Clone, Default)]
pub struct State {
    /// Ist das Menü offen? Nur dann sind sie im Bild anklickbar, sonst träfe man sie aus Versehen.
    pub open: bool,
    picked: BTreeSet<u16>,
    orders: BTreeMap<u16, Order>,
    /// Welche Waffe der Spieler jemandem in die Hand gegeben hat, 0 für keine. Wer hier fehlt, macht es seinem Agenten nach.
    arms: BTreeMap<u16, u8>,
    mission: u32,
}

/// Waffen, mit denen man jemanden angreift; ohne Überzeugungsstrahler, Medipack, Schild und Ähnliches.
const FIGHT: u32 = 0xf29d_799f & !(1 << 6 | 1 << 20 | 1 << 8);
/// Wer davon etwas trägt, ist gefährlich; dazu zählt der Elektroschocker. Passanten haben nur einen Schild.
pub const ARMED: u32 = FIGHT | 1 << 10;
/// Was der Spieler ihnen nicht in die Hand geben kann: Schild, Medipacks und den Elektroschocker (9). Der befreit im Original
/// jeden Überzeugten in der Nähe, und das Spiel lässt ihn Überzeugte selbst nicht nehmen.
const BARRED: u32 = 1 << 8 | 1 << 22 | 1 << 26 | 1 << 27;
/// Abstand in einer Gruppe, die auf denselben Punkt geschickt wird; 256 sind ein Feld.
const APART: f32 = 150.0;
const FULL_MAP: i32 = 0x7fff;
/// So nah gehen sie an ein Ziel heran, bevor sie schießen: sechs Felder.
const CLOSE: i64 = 6 * 256;
/// Kommt jemand so viele Spielschritte nicht näher ans Ziel, bleibt er stehen; Umwege dürfen dauern.
const LATE: u8 = 120;

fn at(c: &Cpu, id: u16) -> u32 { c.peek(game::THINGS) + id as u32 * game::THING_SIZE }
fn valid(c: &mut Cpu, id: u16) -> bool { (1..game::THING_COUNT as u16).contains(&id) && { let t = at(c, id); c.rd8(t + 9) == 3 && c.rd32(t + 0xc) & 2 == 0 } }
fn player(c: &mut Cpu) -> u32 { game::PLAYERS + c.rd8(game::LOCAL_PLAYER) as u32 * game::PLAYER_SIZE }
/// Lebt und ist von einem Agenten des Spielers überzeugt.
fn mine(c: &mut Cpu, id: u16) -> bool {
    if !valid(c, id) { return false; }
    let t = at(c, id);
    if c.rd32(t + 0xc) & 0x80000 == 0 { return false; }
    let owner = c.rd16(t + 0x3c);
    valid(c, owner) && agent(c, owner)
}
fn agent(c: &mut Cpu, id: u16) -> bool {
    let (p, t) = (player(c), at(c, id));
    (0..(c.rd8(game::AGENTS) as u32).min(4)).any(|i| c.rd32(p + 0x9c + 4 * i) == t)
}
fn kind(c: &mut Cpu, id: u16) -> u8 { let sub = c.rd8(at(c, id) + 8); crate::radar::person(sub) }
/// Darf die Person in ESI angeklickt werden, obwohl sie zur eigenen Gruppe gehört?
pub fn clickable(c: &mut Cpu) -> bool { let id = c.rd16(c.r[ESI] + 0x16); c.rd8(game::NETWORK) == 0 && mine(c, id) }
/// Alle Überzeugten des Spielers, in fester Reihenfolge.
fn all(c: &mut Cpu) -> Vec<u16> {
    let mut found = vec![];
    if c.rd32(game::THINGS) == 0 || c.rd8(game::NETWORK) != 0 { return found; }
    for id in 1..game::THING_COUNT as u16 { if mine(c, id) { found.push(id); } }
    found
}
/// Der wievielte Platz einer Gruppe liegt wo? Der erste in der Mitte, die anderen in Ringen darum.
fn spot(n: usize) -> (i32, i32) {
    let (mut ring, mut left) = (0, n);
    while left >= (6 * ring).max(1) { left -= (6 * ring).max(1); ring += 1; }
    let turn = left as f32 / (6 * ring).max(1) as f32 * std::f32::consts::TAU;
    ((turn.cos() * ring as f32 * APART).round() as i32, (turn.sin() * ring as f32 * APART).round() as i32)
}

impl State {
    /// Was die Anzeige davon zeigt; räumt auf, wer tot ist oder nicht mehr dazugehört.
    pub fn read(&mut self, c: &mut Cpu) -> Vec<Follower> {
        // Ein neuer Einsatz: Der Spielschritt beginnt von vorn
        let turn = c.rd32(game::TURN);
        if turn < self.mission { *self = State::default(); }
        self.mission = turn;
        let ids = all(c);
        self.picked.retain(|i| ids.contains(i));
        self.open &= !ids.is_empty();
        self.orders.retain(|i, _| ids.contains(i));
        self.arms.retain(|i, _| ids.contains(i));
        ids.into_iter().map(|id| {
            let t = at(c, id);
            let carried = c.rd32(t + 0xa4);
            Follower { id, kind: kind(c, id), armed: carried & FIGHT != 0, weapons: (0..31).filter(|b| (carried & !BARRED) >> b & 1 != 0).map(|b| b as u8 + 1).collect(), held: c.rd8(t + 0x99), picked: self.picked.contains(&id), doing: match self.orders.get(&id) { None => 0, Some(Order::Go(..)) => 1, Some(Order::Hold) => 2, Some(Order::Attack(_)) => 3, Some(Order::Fetch) => 4 } }
        }).collect()
    }
    fn close(&mut self) { self.open = false; self.picked.clear(); }
    fn pick(&mut self, ids: &[u16], more: bool) {
        if !more { self.picked = ids.iter().copied().collect(); return; }
        // Mit Strg: dazu, oder wieder weg, wenn alle schon gewählt sind
        if ids.iter().all(|i| self.picked.contains(i)) { for i in ids { self.picked.remove(i); } } else { self.picked.extend(ids); }
    }
}

/// Befehle der Anzeige. `false`: nicht für uns.
pub fn command(m: &mut Machine, command: Command) -> bool {
    match command {
        Command::Pick(id, more) => { if mine(&mut m.c, id) { m.crowd.pick(&[id], more); } }
        Command::Kind(k, more) => { let ids: Vec<u16> = all(&mut m.c).into_iter().filter(|&i| kind(&mut m.c, i) == k).collect(); m.crowd.pick(&ids, more); }
        // Öffnet das Menü mit allen oder schließt es; danach gilt die Maus wieder den Agenten
        Command::Crowd => if m.crowd.open { m.crowd.close(); } else { let ids = all(&mut m.c); m.crowd.open = !ids.is_empty(); m.crowd.pick(&ids, false); },
        Command::Follow => follow(m),
        Command::Stay => for id in chosen(m) { stop(m, id); m.crowd.orders.insert(id, Order::Hold); },
        Command::Arm(w) => {
            let ids = carriers(m, w);
            let away = ids.iter().all(|&i| { let t = at(&m.c, i); m.c.rd8(t + 0x99) == w });
            for id in ids { m.crowd.arms.insert(id, if away { 0 } else { w }); take(m, id); }
        }
        Command::Lay(w) => for id in carriers(m, w) {
            let p = at(&m.c, id);
            if m.c.rd16(p + 0xa) == LAYING { continue; }
            if m.c.rd8(p + 0x99) == w { m.crowd.arms.insert(id, 0); take(m, id); }
            let order = m.crowd.orders.get(&id).copied();
            stop(m, id);
            // Wer geschickt wurde, bleibt danach stehen, wo er abgelegt hat
            if let Some(o) = order { m.crowd.orders.insert(id, if matches!(o, Order::Attack(_)) { o } else { Order::Hold }); }
            m.call(game::LAY_DOWN, false, &[], &[(EAX, p), (EDX, w as u32)]);
        },
        Command::Free => for id in chosen(m) {
            stop(m, id);
            let p = at(&m.c, id);
            m.call(game::SET_FREE, false, &[], &[(EAX, p)]);
            m.crowd.picked.remove(&id);
            m.crowd.orders.remove(&id);
            m.crowd.arms.remove(&id);
        },
        // Wer wieder einen Agenten nimmt, steuert den
        Command::Select(_) => { m.crowd.close(); return false; }
        _ => return false,
    }
    true
}
pub fn chosen(m: &mut Machine) -> Vec<u16> { let ids: Vec<u16> = m.crowd.picked.iter().copied().collect(); ids.into_iter().filter(|&i| mine(&mut m.c, i)).collect() }
/// Bricht ab, was jemand gerade tut.
fn stop(m: &mut Machine, id: u16) {
    let c = &mut m.c;
    let t = at(c, id);
    let flags = c.rd32(t + 0xc);
    c.wr32(t + 0xc, flags & !0x800); // Abzug
    c.wr32(t + 0x40, 0);
    let path = c.rd8(t + 0x47);
    c.wr8(t + 0x47, path & !8);
    // Nicht mitten im Bücken
    if !matches!(c.rd16(t + 0xa), 7 | 8) { c.wr16(t + 0xa, 5); }
    c.wr16(t + 0x66, 0xffff);
    m.call(game::REMOVE_PATH, false, &[], &[(EAX, t)]);
}
/// Wieder ganz wie im Original: hinter dem Agenten her und mit derselben Waffe wie er.
fn follow(m: &mut Machine) { for id in chosen(m) { stop(m, id); m.crowd.orders.remove(&id); m.crowd.arms.remove(&id); } }
/// Die Gewählten, die Waffe `w` tragen.
fn carriers(m: &mut Machine, w: u8) -> Vec<u16> {
    if !(1..32).contains(&w) || BARRED >> (w - 1) & 1 != 0 { return vec![]; }
    chosen(m).into_iter().filter(|&i| { let t = at(&m.c, i); m.c.rd32(t + 0xa4) >> (w - 1) & 1 != 0 }).collect()
}
/// Nimmt in die Hand, was der Spieler bestimmt hat.
fn take(m: &mut Machine, id: u16) {
    let Some(&w) = m.crowd.arms.get(&id) else { return };
    let p = at(&m.c, id);
    if m.c.rd8(p + 0x99) == w { return; }
    let flags = m.c.rd32(p + 0xc);
    m.c.wr32(p + 0xc, flags & !0x800);
    draw(m, p, false);
    if w != 0 && m.c.rd32(p + 0xa4) >> (w - 1) & 1 != 0 {
        // Das Spiel zieht die Waffe, die jemand zuletzt hatte
        m.c.wr16(p + 0x9e, w as u16);
        draw(m, p, true);
    }
}
/// Das Spiel will den Überzeugten in EAX die Waffe seines Agenten nachmachen lassen. `true`: Er behält seine.
pub fn keeps(m: &mut Machine) -> bool {
    let p = m.c.r[EAX];
    let id = m.c.rd16(p + 0x16);
    if !m.crowd.arms.contains_key(&id) { return false; }
    take(m, id);
    true
}

/// Bevor das Spiel die Befehle ausführt: Was der Spieler mit der Maus anordnet, gilt den ausgewählten Überzeugten statt dem
/// gesteuerten Agenten. Bei offenem Menü wählt ein Klick auf einen Überzeugten ihn aus.
pub fn redirect(m: &mut Machine, more: bool) {
    let c = &mut m.c;
    if c.rd8(game::NETWORK) != 0 || c.rd32(game::THINGS) == 0 { return; }
    let packet = game::PACKETS + c.rd8(game::LOCAL_PLAYER) as u32 * 48;
    let (action, x, y, z) = (c.rd16(packet) & 0x7fff, c.rd16(packet + 4), c.rd16(packet + 6), c.rd16(packet + 8));
    if m.crowd.open && action == FOLLOW_PERSON && mine(c, x) { m.crowd.pick(&[x], more); clear(m, packet); return; }
    // Der Zeiger stand beim Drücken der rechten Taste noch auf einem von ihnen
    if action == SHOOT && mine(c, x) { clear(m, packet); return; }
    if action == SELECT_AGENT { m.crowd.close(); return; }
    if m.crowd.picked.is_empty() { return; }
    let ids = chosen(m);
    if ids.is_empty() { return; }
    let (gx, gz) = (x as i16 as i32, z as i16 as i32);
    match action {
        0xb | 0x28 | 0x27 | 0x2a => {
            let face = matches!(action, 0x27 | 0x2a).then_some(y);
            go(m, &ids, gx, y, gz, face, matches!(action, 0x28 | 0x2a));
            m.call(game::GOTO_MARK, false, &[], &[(EAX, 1)]);
        }
        // Ein Klick auf einen eigenen Agenten: wieder folgen; auf jemand anderen oder ein Fahrzeug: dorthin
        FOLLOW_PERSON if valid(&mut m.c, x) && agent(&mut m.c, x) => follow(m),
        FOLLOW_PERSON | 0x24 | 0x2b if (1..game::THING_COUNT as u16).contains(&x) => {
            let t = at(&m.c, x);
            let place = [0x18, 0x1c, 0x20].map(|k| m.c.rd32(t + k) as i32 >> 8);
            go(m, &ids, place[0], place[1] as u16, place[2], None, action == 0x2b);
        }
        // Einer holt es, der nächste
        0x1f | 0x2c => {
            let t = m.c.rd32(game::SMALL_THINGS).wrapping_sub((x as i16 as i32).unsigned_abs() * game::SMALL_THING_SIZE);
            let place = |c: &mut Cpu, t: u32| (c.rd32(t + 0x18) as i32 as i64 >> 8, c.rd32(t + 0x20) as i32 as i64 >> 8);
            let there = place(&mut m.c, t);
            let nearest = ids.iter().copied().min_by_key(|&i| { let p = at(&m.c, i); let (a, b) = place(&mut m.c, p); (a - there.0).pow(2) + (b - there.1).pow(2) }).unwrap();
            stop(m, nearest);
            let (p, me) = (at(&m.c, nearest), m.c.rd8(game::LOCAL_PLAYER) as u32);
            m.call(game::GET_ITEM, false, &[], &[(EAX, p), (EDX, x as i16 as i32 as u32), (EBX, me)]);
            let v = m.c.rd8(p + 0x47);
            m.c.wr8(p + 0x47, v | 8);
            m.crowd.orders.insert(nearest, Order::Fetch);
        }
        SHOOT if (1..game::THING_COUNT as u16).contains(&x) => {
            // Nicht auf die eigenen Leute; die Maustaste bleibt gedrückt, der Befehl kommt also immer wieder
            let friend = mine(&mut m.c, x) || valid(&mut m.c, x) && agent(&mut m.c, x);
            if !friend { for id in ids {
                let p = at(&m.c, id);
                if m.c.rd32(p + 0xa4) & FIGHT != 0 && m.crowd.orders.get(&id) != Some(&Order::Attack(x)) { stop(m, id); m.crowd.orders.insert(id, Order::Attack(x)); }
            } }
        }
        // Auf den Boden schießen, Minen legen: Das können nur Agenten, aber der Agent soll es jetzt auch nicht
        0x1a | 0x2f | 0x38 | 0x39 | 0x20 | 0x2e | 0x3a | 0x3b => {}
        _ => return,
    }
    clear(m, packet);
}
const FOLLOW_PERSON: u16 = 0x25;
/// Zustand: legt gerade etwas ab.
const LAYING: u16 = 8;
const SELECT_AGENT: u16 = 0x17;
const SHOOT: u16 = 0x1e;
/// Auch die Nummer der Person muss weg, siehe `Machine::sent`.
fn clear(m: &mut Machine, packet: u32) { m.c.wr32(packet, 0); }

fn go(m: &mut Machine, ids: &[u16], x: i32, y: u16, z: i32, face: Option<u16>, run: bool) {
    for (n, &id) in ids.iter().enumerate() {
        stop(m, id);
        let p = at(&m.c, id);
        // Auf Brücken und Dächern alle auf denselben Fleck, daneben ginge es hinunter
        let (dx, dz) = if face.is_some() { (0, 0) } else { spot(n) };
        let (x, z) = ((x + dx).clamp(1, FULL_MAP), (z + dz).clamp(1, FULL_MAP));
        let more = m.c.rd8(p + 0x46);
        m.c.wr8(p + 0x46, if run { more | 8 } else { more & !8 });
        let flags = m.c.rd8(p + 0x80);
        m.c.wr8(p + 0x80, flags & !4);
        let short = |v: u16| v as i16 as i32 as u32;
        match face {
            Some(f) => m.call(game::GOTO_FACE, false, &[], &[(EAX, p), (EDX, x as u32), (EBX, z as u32), (ECX, short(f))]),
            None => m.call(game::GOTO_POINT, false, &[], &[(EAX, p), (EDX, x as u32), (EBX, short(y)), (ECX, z as u32)]),
        }
        if run { m.call(game::RUN, false, &[], &[(EAX, p), (EDX, 0)]); }
        m.crowd.orders.insert(id, Order::Go(i64::MAX, 0));
    }
}

/// Statt der Funktion des Spiels, die einen Überzeugten (in EAX) hinter seinem Agenten herlaufen lässt. `false`: Er hat keinen
/// Befehl, also wie im Original.
pub fn turn(m: &mut Machine) -> bool {
    let p = m.c.r[EAX];
    let id = m.c.rd16(p + 0x16);
    // Überzeugte legen im Original nie etwas ab, darum kommt das dort nicht vor
    if m.c.rd16(p + 0xa) == LAYING && mine(&mut m.c, id) {
        m.call(game::LAYING, false, &[], &[(EAX, p)]);
        // Danach geht es weiter wie nach jedem anderen Befehl
        if m.c.rd16(p + 0xa) == 0 { m.c.wr16(p + 0xa, 5); }
        return true;
    }
    let Some(&order) = m.crowd.orders.get(&id) else { return false };
    let c = &mut m.c;
    if !mine(c, id) { m.crowd.orders.remove(&id); return false; }
    // Sitzt er in einem Fahrzeug, kümmert sich das Spiel darum
    if c.rd32(p + 0xc) & 0x1000_0000 != 0 { return false; }
    match order {
        Order::Fetch => {
            if c.rd8(p + 0x47) & 8 != 0 { return false; }
            hold(m, id);
        }
        Order::Hold => m.call(game::WAIT, false, &[], &[(EAX, p)]),
        Order::Go(best, late) => {
            let away = [(0x18, 0x9a), (0x20, 0x9c)].map(|(is, to)| ((c.rd32(p + is) as i32 >> 8) - c.rd16(p + to) as i16 as i32) as i64);
            let away = away[0].pow(2) + away[1].pow(2);
            let late = if away < best { 0 } else { late + 1 };
            // Angekommen, oder sein Platz liegt hinter einem Hindernis
            if c.rd16(p + 0xa) != 1 || late > LATE { hold(m, id); return true; }
            m.crowd.orders.insert(id, Order::Go(away.min(best), late));
            m.call(game::GO, false, &[], &[(EAX, p)]);
        }
        Order::Attack(target) => {
            let t = at(c, target);
            if target == 0 || c.rd32(t + 0xc) & 2 != 0 || c.rd32(t + 0xc) & 0x80000 != 0 && mine(c, target) { rest(m, id); return true; }
            match m.crowd.arms.get(&id) { Some(&w) if w != 0 && FIGHT >> (w - 1) & 1 != 0 => take(m, id), _ => draw(m, p, true) }
            let c = &mut m.c;
            // Von Weitem ginge vieles daneben. Wer schon lädt oder schießt, bleibt dabei
            let away = [0x18, 0x20].map(|k| (c.rd32(p + k) as i32 as i64 - c.rd32(t + k) as i32 as i64) >> 8);
            let firing = c.rd32(p + 0xc) & 0x400 != 0 || c.rd16(p + 0x58) != 0;
            if !firing && away[0].pow(2) + away[1].pow(2) > CLOSE * CLOSE {
                c.wr32(p + 0x40, 0);
                near(m, p, target);
                return true;
            }
            c.wr32(p + 0x40, t);
            m.call(game::TRY_KILL, false, &[], &[(EAX, p)]);
            let c = &mut m.c;
            if c.rd32(p + 0x40) == 0 { rest(m, id); return true; }
            // Etwas im Weg: näher heran
            if c.rd32(p + 0xc) & 0x800 == 0 && c.rd16(p + 0x58) == 0 { near(m, p, target); }
        }
    }
    true
}
/// Ein Schritt auf jemanden zu.
fn near(m: &mut Machine, p: u32, target: u16) {
    m.c.wr16(p + 0x48, target);
    m.c.wr8(p + 0x5b, 2);
    m.call(game::GO_PERSON, false, &[], &[(EAX, p)]);
}
/// Nach dem Angriff: stehen bleiben und die Waffe wieder so halten wie vorher.
fn rest(m: &mut Machine, id: u16) {
    let p = at(&m.c, id);
    if m.crowd.arms.contains_key(&id) { take(m, id); } else { draw(m, p, false); }
    hold(m, id);
}
fn hold(m: &mut Machine, id: u16) { stop(m, id); m.crowd.orders.insert(id, Order::Hold); }
/// Zieht die Waffe oder steckt sie weg. Das Spiel macht dabei seinem Agenten nach, was der in der Hand hat; hier steht dafür
/// eine leere Person, von der es nur die Waffe liest.
fn draw(m: &mut Machine, p: u32, out: bool) {
    let model = m.scratch();
    m.c.wr8(model + 0x99, out as u8);
    m.call(game::COPY_WEAPON, false, &[], &[(EAX, p), (EDX, model)]);
}
/// Kreise um alle Gewählten, wenn die Szene gemalt ist.
pub fn rings(m: &mut Machine) {
    for id in chosen(m) { let (colour, regs) = ring(&mut m.c, id); m.call(game::CIRCLE, false, &[colour], &regs); }
}
/// Der Kreis am Boden, mit dem das Spiel auch sonst Personen kennzeichnet: Farbe und Register für `game::CIRCLE`.
pub fn ring(c: &mut Cpu, id: u16) -> (u32, [(usize, u32); 4]) {
    let p = at(c, id);
    let [x, y, z] = [0x18, 0x1c, 0x20].map(|k| (c.rd32(p + k) as i32 >> 8) as u32);
    // Die Szene rechnet Höhen achtfach; der Kreis tut das nicht und zieht die Höhe der Kamera einmal zu viel ab
    let y = y.wrapping_mul(8).wrapping_add(c.rd32(game::EYE_HEIGHT));
    (c.rd8(game::COLOURS + 3) as u32, [(EAX, x), (EDX, y), (EBX, z), (ECX, 120)])
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Agent 1 des Spielers und drei Überzeugte: 2 und 3 von ihm, 4 von jemand anderem.
    fn street() -> Cpu {
        let mut c = Cpu::new(crate::machine::MEMORY);
        c.wr32(game::THINGS, 0x900000);
        c.wr8(game::AGENTS, 4);
        let first = at(&c, 1);
        c.wr32(game::PLAYERS + 0x9c, first);
        for (id, owner) in [(1, 0), (2, 1), (3, 1), (4, 5), (5, 0)] {
            let t = at(&c, id);
            c.wr8(t + 9, 3);
            c.wr16(t + 0x3c, owner);
            if owner != 0 { c.wr32(t + 0xc, 0x80000); }
        }
        c
    }

    #[test]
    fn only_the_own_crowd_counts() {
        let mut c = street();
        assert_eq!(all(&mut c), [2, 3]);
        let t = at(&c, 3);
        c.wr32(t + 0xc, 0x80002);
        assert_eq!(all(&mut c), [2], "Tote gehören nicht mehr dazu");
        c.wr8(game::NETWORK, 1);
        assert!(all(&mut c).is_empty());
    }

    #[test]
    fn the_dead_lose_their_orders() {
        let (mut c, mut s) = (street(), State::default());
        s.pick(&[2, 3], false);
        s.orders.insert(3, Order::Hold);
        assert_eq!(s.read(&mut c).iter().map(|f| (f.id, f.picked, f.doing)).collect::<Vec<_>>(), [(2, true, 0), (3, true, 2)]);
        let t = at(&c, 3);
        c.wr32(t + 0xc, 0x80002);
        s.read(&mut c);
        assert!(s.orders.is_empty() && s.picked.len() == 1);
    }

    #[test]
    fn the_menu_closes_when_nobody_is_left() {
        let (mut c, mut s) = (street(), State { open: true, ..Default::default() });
        s.read(&mut c);
        assert!(s.open);
        for id in [2, 3] { let t = at(&c, id); c.wr32(t + 0xc, 0); }
        s.read(&mut c);
        assert!(!s.open);
    }

    #[test]
    fn control_adds_and_removes() {
        let mut s = State::default();
        s.pick(&[2], false);
        s.pick(&[3, 4], true);
        assert_eq!(s.picked.len(), 3);
        s.pick(&[3], true);
        assert_eq!(s.picked.iter().copied().collect::<Vec<_>>(), [2, 4]);
    }

    #[test]
    fn weapons_the_player_may_not_hand_out_stay_hidden() {
        let (mut c, mut s) = (street(), State::default());
        let t = at(&c, 2);
        // Maschinenkanone 2, Elektroschocker 9, Schild 23, Medipack 27
        c.wr32(t + 0xa4, 1 << 1 | 1 << 8 | 1 << 22 | 1 << 26);
        c.wr8(t + 0x99, 2);
        let f = s.read(&mut c);
        assert_eq!((f[0].weapons.clone(), f[0].held, f[0].armed), (vec![2], 2, true));
        assert!(f[1].weapons.is_empty());
    }

    #[test]
    fn a_chosen_weapon_is_forgotten_with_its_owner() {
        let (mut c, mut s) = (street(), State::default());
        s.arms.extend([(2, 5), (3, 0)]);
        let t = at(&c, 2);
        c.wr32(t + 0xc, 0);
        s.read(&mut c);
        assert_eq!(s.arms.into_iter().collect::<Vec<_>>(), [(3, 0)]);
    }

    #[test]
    fn everyone_gets_an_own_spot() {
        let spots: Vec<_> = (0..20).map(spot).collect();
        assert_eq!(spots[0], (0, 0));
        for (i, a) in spots.iter().enumerate() { for b in &spots[i + 1..] { assert!((a.0 - b.0).pow(2) + (a.1 - b.1).pow(2) > 140 * 140, "{a:?} {b:?}"); } }
    }
}
