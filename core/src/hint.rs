// SPDX-FileCopyrightText: 2026 Patrick Pohl
// SPDX-License-Identifier: GPL-3.0-only
//! Was mit wem zu tun ist: liest die offenen Ziele des Einsatzes aus dem Spiel und wo sie im Bild liegen, damit der Launcher
//! sie beschriften kann. Manche Ziele verschweigt das Original, obwohl es ohne sie nicht weitergeht. Gegner darunter zeigen wir;
//! der Rest sind Auslöser, für die der Spieler nichts tun muss. Dazu kommt, wer den Agenten feindlich gesinnt ist.

use crate::{cpu::*, game, goal, space::{height, Camera}};

/// Die Aufgaben; `ui/hints.js` kennt sie unter denselben Nummern.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Task { Eliminate = 1, Persuade, Either, Protect, Destroy, Collect, Rob, Escort, Carry, Drive, Use, Reach, Deliver, Attacker }

/// `id`: Nummer des Dings, negativ bei kleinen Dingen; bei einem Ort die des Ziels ab `PLACE`.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Hint { pub task: Task, pub id: i16, at: [i32; 3] }
const PLACE: i16 = 0x4000;

const PERSON: u8 = 3;
const VEHICLE: u8 = 2;
/// Kleine Dinge, die jemand bei sich trägt.
const CARRIED: u8 = 0x1a;
/// Im Haus oder nicht auf der Karte.
const HIDDEN: u32 = 0x2100_0002;
/// So weit über dem Boden sitzt der Hinweis bei Personen, Fahrzeugen, Gebäuden und Dingen.
const LIFT: [i32; 4] = [110, 60, 240, 20];

fn valid(id: i16) -> bool { (1..game::THING_COUNT as i16).contains(&id) }
fn small(c: &Cpu, id: i16) -> Option<u32> { (-(game::SMALL_THING_COUNT as i16) < id && id < 0).then(|| c.peek(game::SMALL_THINGS).wrapping_sub(id.unsigned_abs() as u32 * game::SMALL_THING_SIZE)) }
/// Die Agenten des Spielers, die mitspielen.
fn agents(c: &mut Cpu) -> Vec<u32> {
    let player = game::PLAYERS + c.rd8(game::LOCAL_PLAYER) as u32 * game::PLAYER_SIZE;
    (0..(c.rd8(game::AGENTS) as u32).min(4)).map(|i| c.rd32(player + 0x9c + 4 * i)).filter(|&t| t != 0).collect()
}
fn own(c: &mut Cpu, id: i16) -> bool { let t = goal::at(c, id as u16); agents(c).contains(&t) }
/// Weiter weg von allen Agenten ist ein Feind keinen Hinweis wert: zwanzig Felder der Karte, etwa ein Bild.
const NEAR: i64 = 20 * 256;
/// Bewaffnete, die auf einen nahen Agenten losgingen, sobald sie ihn sehen, oder es schon tun.
fn attackers(c: &mut Cpu) -> Vec<Hint> {
    let agents = agents(c);
    (1..game::THING_COUNT as i16).filter_map(|id| {
        let t = goal::at(c, id as u16);
        if c.rd8(t + 9) != PERSON || c.rd32(t + 0xa4) & crate::crowd::ARMED == 0 || agents.contains(&t) || goal::persuaded(c, id as u16) { return None; }
        let (spot, aims) = (|c: &mut Cpu, t: u32| [0x19, 0x21].map(|o| c.rd16(t + o) as i16 as i64), agents.contains(&c.rd32(t + 0x40)));
        let [x, z] = spot(c, t);
        let near = |c: &mut Cpu, a: u32| { let [ax, az] = spot(c, a); (x - ax).pow(2) + (z - az).pow(2) < NEAR * NEAR };
        if !aims && !agents.iter().any(|&a| near(c, a) && crate::hud::hostile(c, t, a)) { return None; }
        place(c, id).map(|at| Hint { task: Task::Attacker, id, at })
    }).collect()
}
fn spot(c: &mut Cpu, t: u32, lift: i32) -> [i32; 3] { [c.rd16(t + 0x19) as i16 as i32, (c.rd32(t + 0x1c) as i32 >> 5) + lift, c.rd16(t + 0x21) as i16 as i32] }

/// Wo ein Ding zu sehen ist. Tote und Zerstörtes haben keinen Platz mehr, auch nicht, wer in einem Haus ist.
fn place(c: &mut Cpu, id: i16) -> Option<[i32; 3]> {
    if !valid(id) { return None; }
    let mut t = goal::at(c, id as u16);
    let (flags, kind) = (c.rd32(t + 0xc), c.rd8(t + 9));
    if flags & 2 != 0 || kind == PERSON && (c.rd16(t + 0xa) == 0xd || c.rd32(t + 0x44) & HIDDEN != 0) { return None; }
    let mut lift = match kind { PERSON => LIFT[0], VEHICLE => LIFT[1], _ => LIFT[2] };
    if kind == PERSON && flags & (game::IN_VEHICLE | 0x4000) != 0 {
        let ride = c.rd16(t + 0x5e) as i16;
        if valid(ride) { (t, lift) = (goal::at(c, ride as u16), LIFT[1]); }
    }
    Some(spot(c, t, lift))
}

/// Alle Hinweise des laufenden Einsatzes, jeder nur einmal.
pub fn all(c: &mut Cpu) -> Vec<Hint> {
    let mut found: Vec<Hint> = vec![];
    if c.rd32(game::THINGS) == 0 || c.rd32(game::GOALS) == 0 { return found; }
    let (map, level) = (c.rd16(game::MISSION_MAP), (c.rd16(game::MISSION_LEVEL).max(1) - 1) % 15 + 1);
    for i in 1..50 {
        let mission = c.rd16(game::MISSIONS + 2 * i) as u32;
        if mission == 0 { break; }
        if c.rd16(game::MISSION_STATES + 2 * i) != 0 { continue; }
        let stage = c.rd8(game::GOAL_STAGE + 76 * mission);
        for goal in goal::all(c, mission) {
            let [done, kind, flags, target] = [4, 6, 8, 10].map(|o| c.rd16(goal + o));
            if done == 2 || flags & 1 != 0 && !matches!(kind, goal::DEAD..=3 | goal::HANDLED..=goal::GROUP_HANDLED) || c.rd8(goal + 0x14) != stage || c.rd8(goal + 2) as u16 != map || c.rd8(goal + 3) as u16 != level { continue; }
            for h in of(c, goal, kind, flags & 2 != 0, target as i16) { if !found.iter().any(|f| f.id == h.id) { found.push(h); } }
        }
    }
    for h in attackers(c) { if !found.iter().any(|f| f.id == h.id) { found.push(h); } }
    found
}

/// Die Hinweise zu einem Ziel. `kept`: Es gilt schon als erfüllt und soll nur so bleiben.
fn of(c: &mut Cpu, goal: u32, kind: u16, kept: bool, target: i16) -> Vec<Hint> {
    let mut list = vec![];
    let one = |c: &mut Cpu, task: Task, id: i16| place(c, id).map(|at| Hint { task, id, at });
    let task = match kind {
        goal::DEAD..=3 => Task::Eliminate,
        goal::PERSUADED..=11 => Task::Persuade,
        goal::HANDLED..=goal::GROUP_HANDLED => Task::Either,
        22 => Task::Protect,
        16 if kept => Task::Protect,
        16 => Task::Destroy,
        24 => Task::Use,
        13 => Task::Collect,
        6..=8 => Task::Reach,
        _ => return list,
    };
    match (task, kind) {
        (Task::Collect, _) => {
            let Some(t) = small(c, target) else { return list };
            if c.rd8(t + 9) != CARRIED { let at = spot(c, t, LIFT[3]); list.push(Hint { task, id: target, at }); return list; }
            // Jemand trägt es schon bei sich
            let holder = c.rd16(t + 0x32) as i16;
            if valid(holder) && !own(c, holder) && !goal::persuaded(c, holder as u16) { list.extend(one(c, Task::Rob, holder)); }
        }
        (Task::Reach, _) => {
            let [x, z] = [0xc, 0x10].map(|o| c.rd16(goal + o) as i16 as i32);
            let at = [x, height(c, x, z) + LIFT[3], z];
            // Wer oder was dorthin soll; sonst die Agenten selbst
            let mut task = Task::Reach;
            if kind == 6 {
                if let Some(t) = small(c, target) {
                    task = Task::Deliver;
                    if c.rd8(t + 9) != CARRIED { let at = spot(c, t, LIFT[3]); list.push(Hint { task: Task::Carry, id: target, at }); }
                } else if valid(target) && !own(c, target) {
                    task = Task::Deliver;
                    let t = goal::at(c, target as u16);
                    let what = if c.rd8(t + 9) == VEHICLE { Task::Drive } else { Task::Escort };
                    list.extend(one(c, what, target));
                }
            } else if !goal::members(c, target as u16).into_iter().any(|m| own(c, m as i16)) { task = Task::Deliver; }
            list.push(Hint { task, id: PLACE | ((goal - c.peek(game::GOALS)) / 32) as i16, at });
        }
        (_, goal::GROUP_DEAD | 3 | 10 | 11 | 18 | goal::GROUP_HANDLED | 22) => for m in goal::members(c, target as u16) {
            if task == Task::Protect || !goal::persuaded(c, m) { list.extend(one(c, task, m as i16)); }
        },
        _ if kind != 16 && kind != 24 && valid(target) && goal::persuaded(c, target as u16) => {}
        _ => list.extend(one(c, task, target)),
    }
    list
}

/// Die Hinweise, deren Ort im Bild liegt, für die Oberfläche: Anzahl (1 Byte), dann je Aufgabe (1 Byte), 0, Nummer (2 Bytes)
/// und Lage in Punkten eines Bilds mit 480 Zeilen (je 4 Bytes). `scale`: so viel größer malt das Spiel gerade.
pub fn pack(c: &mut Cpu, scale: f32, width: u32) -> Vec<u8> {
    let camera = Camera::read(c);
    let mut out = vec![0];
    for h in all(c) {
        let (x, y, deep) = camera.project(h.at);
        let (x, y) = (x as f32 / scale, y as f32 / scale);
        if !camera.sees(deep) || !(0.0..width as f32).contains(&x) || !(0.0..480.0).contains(&y) || out[0] == u8::MAX { continue; }
        out[0] += 1;
        out.extend([h.task as u8, 0]);
        out.extend(h.id.to_le_bytes());
        for v in [x, y] { out.extend(v.to_le_bytes()); }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Auftrag 4 auf Karte 22: erst Person 2 ausschalten und Gruppe 7 (3 und 4) schützen, dann mit Gruppe 5 (Agent 1) an einen Ort.
    fn mission() -> Cpu {
        let mut c = Cpu::new(crate::machine::MEMORY);
        for (at, v) in [(game::THINGS, 0x900000), (game::SMALL_THINGS, 0x960000), (game::GOALS, 0x990000), (game::GROUND, 0x9a0000), (game::PLAYERS + 0x9c, 0x900000 + game::THING_SIZE), (game::PLAYERS + 0x88, 1)] { c.wr32(at, v); }
        c.wr8(game::AGENTS, 1);
        for (thing, group, next) in [(1, 5, 0), (2, 6, 0), (3, 7, 4), (4, 7, 0)] {
            let t = goal::at(&c, thing);
            c.wr8(t + 9, PERSON);
            c.wr8(t + 0x50, group);
            c.wr16(t + 0x12, next);
            if next != 0 || group < 7 { c.wr16(game::GROUPS + 2 * group as u32, thing); }
        }
        (c.wr16(game::MISSION_MAP, 22), c.wr16(game::MISSION_LEVEL, 16), c.wr16(game::MISSIONS + 2, 4), c.wr16(game::FIRST_GOAL + 76 * 4, 1));
        for (n, next, kind, flags, target, stage) in [(1, 2, 8, 0, 5, 1), (2, 3, 6, 1, 3, 0), (3, 4, 22, 2, 7, 0), (4, 0, 2, 1, 6, 0)] {
            let g = 0x990000 + 32 * n;
            for (o, v) in [(0, next), (2, 22 | 1 << 8), (6, kind), (8, flags), (10, target), (12, 500), (16, 600), (0x14, stage)] { c.wr16(g + o, v); }
        }
        c
    }
    fn tasks(c: &mut Cpu) -> Vec<(Task, i16)> { all(c).iter().map(|h| (h.task, h.id)).collect() }

    #[test]
    fn only_what_is_open_now() {
        let mut c = mission();
        assert_eq!(tasks(&mut c), [(Task::Protect, 3), (Task::Protect, 4), (Task::Eliminate, 2)]);
        // Den verschwiegenen Gegner sieht man, den Auslöser nicht. Ist er tot, bleibt der Schutz; danach geht es zum Treffpunkt
        let t = goal::at(&c, 2);
        c.wr16(t + 0xa, 0xd);
        assert_eq!(tasks(&mut c), [(Task::Protect, 3), (Task::Protect, 4)]);
        c.wr8(game::GOAL_STAGE + 76 * 4, 1);
        assert_eq!(tasks(&mut c), [(Task::Reach, PLACE | 1)]);
        c.wr16(game::MISSION_STATES + 2, 1);
        assert_eq!(tasks(&mut c), []);
    }

    #[test]
    fn armed_people_who_hate_agents_are_attackers() {
        let mut c = mission();
        let agent = goal::at(&c, 1);
        // Die Nummer 6 ist ein Passant: Er trägt nur einen Schild
        for (id, armed) in [(5, 1), (6, 1 << 22), (2, 1)] {
            let t = goal::at(&c, id);
            (c.wr8(t + 9, PERSON), c.wr32(t + 0x40, agent), c.wr32(t + 0xa4, armed));
        }
        // Feinde von Haus aus, noch ohne jemanden im Visier; die zweite Bande duldet die Agenten, der Letzte ist zu weit weg
        for (id, gang, x) in [(7, 3, 5000), (8, 4, 0), (9, 3, 5200)] { let t = goal::at(&c, id); (c.wr8(t + 9, PERSON), c.wr16(t + 0x19, x), c.wr8(t + 0x51, gang), c.wr32(t + 0xa4, 1)); }
        c.wr32(game::ATTITUDES + 3 * 40, 1);
        // Wer ohnehin Ziel ist, bleibt es
        assert_eq!(tasks(&mut c), [(Task::Protect, 3), (Task::Protect, 4), (Task::Eliminate, 2), (Task::Attacker, 5), (Task::Attacker, 7)]);
    }

    #[test]
    fn far_away_targets_are_not_mirrored_into_the_picture() {
        let mut c = mission();
        for (at, v) in [(game::CAMERA[0], 0), (game::CAMERA[1], 0), (game::TURN_XZ[0], 0), (game::TURN_XZ[1], 65536), (game::TILT_Y_XZ[0], -32768i32 as u32), (game::TILT_Y_XZ[1], 56756), (game::MIDDLE[0], 320), (game::MIDDLE[1], 240), (game::SCALE, 200), (game::VIEW_KIND, 5)] { c.wr32(at, v); }
        let t = goal::at(&c, 2);
        let mut shown = |z: u16| { c.wr16(t + 0x21, z); pack(&mut c, 1.0, 640)[1..].chunks(12).any(|h| h[0] == Task::Eliminate as u8) };
        assert!(shown(500));
        assert!(!shown(21000));
    }

    #[test]
    fn things_lie_around_or_have_an_owner() {
        let mut c = mission();
        (c.wr16(0x990000 + 64 + 6, 13), c.wr16(0x990000 + 64 + 8, 0));
        c.wr16(0x990000 + 64 + 10, -9i16 as u16);
        let t = small(&c, -9).unwrap();
        c.wr8(t + 9, 0x19);
        assert_eq!(tasks(&mut c)[0], (Task::Collect, -9));
        (c.wr8(t + 9, CARRIED), c.wr16(t + 0x32, 2));
        assert_eq!(tasks(&mut c)[0], (Task::Rob, 2));
        c.wr16(t + 0x32, 1);
        assert_eq!(tasks(&mut c)[0].0, Task::Protect);
    }
}
