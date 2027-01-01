// SPDX-FileCopyrightText: 2026 Patrick Pohl
// SPDX-License-Identifier: GPL-3.0-only
//! Die Anzeige im Einsatz: liest die Werte der Agenten aus dem laufenden Spiel, damit der Launcher sie
//! selbst zeichnen kann. Die Funktion des Spiels läuft weiter, denn sie wertet auch die Maus aus; nur was sie
//! ins Bild malt, nehmen wir wieder heraus.

use crate::{cpu::*, crowd, game, machine::Machine, radar::{self, Radar}, view::letter};
use serde::{Deserialize, Serialize};

#[derive(Serialize, Clone, Default, PartialEq, Debug)]
pub struct Agent {
    /// Nummer im Trupp, 0 bis 3.
    pub id: u8,
    pub alive: bool,
    /// Wird gerade gesteuert.
    pub active: bool,
    /// Folgt dem gesteuerten Agenten.
    pub follows: bool,
    /// Führt einen festen Befehl aus und gehorcht nicht.
    pub busy: bool,
    pub health: i32,
    pub max_health: i32,
    pub shield: i32,
    pub energy: i32,
    pub max_energy: i32,
    /// Stimmung durch Drogen, -100 bis 100 (minus: ruhig, plus: aggressiv).
    pub mood: i32,
    /// Waffe in der Hand; 0: keine.
    pub weapon: u8,
    /// Die zuletzt benutzte, solange keine gezogen ist.
    pub holstered: u8,
    pub loading: bool,
    pub weapons: Vec<u8>,
    /// Überzeugungskraft: was die Überzeugten zusammen zählen, ein Zivilist 1, ein Polizist 2, ein Agent 5.
    pub persuaded: i32,
    pub medikit: bool,
    /// Das Energieschild ist eingeschaltet.
    pub guarded: bool,
    /// Anspannung: 0 ruhig, 1 Gegner in der Nähe, 2 im Gefecht.
    pub stress: u8,
}

/// Befehl aus unserer Anzeige; der Agent ist seine Nummer im Trupp.
#[derive(Deserialize, Clone, Copy, PartialEq, Debug)]
#[serde(rename_all = "lowercase")]
pub enum Command {
    Select(u8),
    /// In die Gruppe des gesteuerten Agenten oder heraus; bei ihm selbst alle oder keiner.
    Group(u8),
    Shield(u8),
    Medikit(u8),
    /// Waffe ziehen oder wegstecken; mit `true` die ganze Gruppe.
    Weapon(u8, u8, bool),
    Drop(u8, u8),
    Thermal,
    /// Stimmung, -88 bis 88.
    Mood(u8, i8),
    /// Überzeugte auswählen: einen, alle einer Art oder alle; mit `true` dazu oder wieder weg.
    Pick(u16, bool),
    Kind(u8, bool),
    Crowd,
    /// Die ausgewählten Überzeugten folgen wieder ihrem Agenten oder bleiben stehen.
    Follow,
    Stay,
    /// Die ausgewählten Überzeugten, die diese Waffe haben, ziehen sie oder stecken sie weg; sie legen sie ab.
    Arm(u8),
    Lay(u8),
    /// Lässt die ausgewählten Überzeugten gehen.
    Free,
}

/// Ein Stück Bild in den Farben des Spiels; 0 in `mask` ist durchsichtig.
#[derive(Serialize, Clone, Default, PartialEq, Debug)]
pub struct Patch { pub x: i32, pub y: i32, pub width: usize, pub height: usize, #[serde(skip)] pub pixels: Vec<u8>, #[serde(skip)] pub mask: Vec<u8> }

#[derive(Serialize, Clone, Default, PartialEq, Debug)]
pub struct Hud {
    pub agents: Vec<Agent>,
    /// Waffe, die unter dem Mauszeiger am Boden liegt.
    pub ground: u8,
    pub crowd: Vec<crowd::Follower>,
    pub crowd_open: bool,
    /// Wärmesicht ist an.
    pub thermal: bool,
    /// Der Trupp gehört zur Kirche; manche Waffen heißen dort anders.
    pub church: bool,
    pub text: String,
    /// Ausgang des Einsatzes, solange das Spiel auf Enter wartet.
    pub result: String,
    /// Bildpuffer, zu dem die Werte gehören.
    #[serde(skip)]
    pub at: u32,
    pub radar: Radar,
}

/// Name und Symbol einer Waffe; in `lines` ist 1, wo eine Linie verläuft.
#[derive(Serialize, Clone, Default)]
pub struct Weapon { pub name: String, pub church: String, pub width: usize, pub height: usize, pub lines: Vec<u8> }

/// Nummer eines Koffers in `Hud::ground`; keine Waffe des Spiels hat sie.
pub const CASE: u8 = 31;
/// Alle Waffen, Nummer 1 zuerst, und als letztes der Koffer. `texts` ist die TEXT.DAT: Dort stehen die Namen am Anfang, erst für das Syndikat,
/// dann für die Kirche.
pub fn weapons(c: &mut Cpu, texts: &[u8]) -> Vec<Weapon> {
    let names: Vec<String> = texts.split(|&b| b == 0).take(60).map(|t| t.iter().map(|&b| b as char).collect()).collect();
    let name = |i: usize| names.get(i).cloned().unwrap_or_default();
    let table = c.rd32(game::PANEL_SPRITES);
    let mut all: Vec<Weapon> = (0..30).map(|i| {
        let number = c.rd8(game::WEAPON_SPRITE + (i as u32 + 1) * 25) as u32;
        let p = if number == 0 { Patch::default() } else { sprite(c, table + number * 6) };
        Weapon { name: name(i), church: name(i + 30), width: p.width, height: p.height, lines: p.pixels.iter().map(|&p| (p == game::WEAPON_LINE) as u8).collect() }
    }).collect();
    let p = sprite(c, table + game::CASE_SPRITE * 6);
    all.push(Weapon { name: "KOFFER".into(), church: "KOFFER".into(), width: p.width, height: p.height, lines: p.pixels.iter().map(|&p| (p == game::WEAPON_LINE) as u8).collect() });
    all
}

/// Gesundheit und Schild vom letzten Bild und wie viele Bilder ein Treffer noch nachwirkt.
#[derive(Default, Clone, Copy)]
struct Hurt { health: i32, shield: i32, left: u8 }
const AFTERSHOCK: u8 = 40;
/// So nah gilt ein Gegner als Bedrohung: zwölf Felder der Karte.
const NEAR: i64 = 12 * 256;

#[derive(Default)]
pub struct State { before: Vec<u8>, hurt: [Hurt; 4], pub told: bool, pub result: String, pub drawn: Option<Hud>, pub map: radar::Map }

pub fn screen(c: &mut Cpu) -> Option<(u32, usize)> {
    let (at, w, h) = (c.rd32(game::WSCREEN), c.rd32(game::SCREEN), c.rd32(game::SCREEN + 4));
    (at != 0 && w == 640 && h == 480).then_some((at, 640 * 480))
}
fn short(c: &mut Cpu, a: u32) -> i32 { c.rd16(a) as i16 as i32 }
pub fn text(c: &Cpu, a: u32, len: usize) -> String { c.slice(a, len).iter().take_while(|&&b| b != 0).map(|&b| letter(b)).collect() }

/// Entpackt ein Bild aus einer Tabelle des Spiels (Zeiger, Breite, Höhe).
pub fn sprite(c: &mut Cpu, entry: u32) -> Patch {
    let (mut at, w, h) = (c.rd32(entry), c.rd8(entry + 4) as usize, c.rd8(entry + 5) as usize);
    let mut p = Patch { width: w, height: h, pixels: vec![0; w * h], mask: vec![0; w * h], ..Default::default() };
    for y in 0..h {
        let mut x = 0;
        loop {
            let n = c.rd8(at) as i8;
            at += 1;
            if n == 0 { break; }
            if n < 0 { x += -(n as i32) as usize; continue; }
            for _ in 0..n { if x < w { p.pixels[y * w + x] = c.rd8(at); p.mask[y * w + x] = 1; } at += 1; x += 1; }
        }
    }
    p
}

impl State {
    /// Vor dem Zeichnen der alten Anzeige.
    pub fn begin(&mut self, c: &mut Cpu) {
        self.before.clear();
        for i in 0..game::PANEL_COUNT { c.wr8(game::PANELS + i * 16 + 14, if i < 16 { i as u8 & 3 } else { 0 }); }
        if let Some((at, n)) = screen(c) { self.before.extend_from_slice(c.slice(at, n)); }
    }
    /// Der Einsatz ist entschieden: den Text merken und das Original nichts zeichnen lassen.
    pub fn result(&mut self, c: &mut Cpu) {
        self.result = text(c, c.peek(game::RESULT_TEXT), 400).trim().into();
        c.r[EDX] &= !0xff00;
    }
    /// Danach: Werte lesen, Bild zurücklegen.
    pub fn end(&mut self, c: &mut Cpu) {
        let Some((at, _)) = screen(c).filter(|s| s.1 == self.before.len()) else { return };
        // Die alten Klickfelder sind unsichtbar; außerhalb des Zeichnens gehören sie einem Agenten, den es nicht gibt
        for i in 0..game::PANEL_COUNT { c.wr8(game::PANELS + i * 16 + 14, 0xff); }
        let mut hud = read(c);
        for a in &mut hud.agents {
            let h = &mut self.hurt[a.id as usize & 3];
            let hit = a.health < h.health || a.shield < h.shield;
            h.left = if a.stress == 2 || hit { AFTERSHOCK } else { h.left.saturating_sub(1) };
            (h.health, h.shield) = (a.health, a.shield);
            if h.left > 0 { a.stress = 2; }
        }
        hud.at = at;
        let before = std::mem::take(&mut self.before);
        c.write(at, &before);
        self.before = before;
        self.drawn = Some(hud);
    }
}

/// Schaltet die Wärmesicht um. Dafür hat das Spiel keinen Befehl, es tut es gleich beim Klick auf sein altes Feld.
fn thermal(m: &mut Machine, active: u32) {
    let view = m.c.rd8(game::VIEW);
    if view & 0x80 != 0 {
        m.c.wr8(game::VIEW, view & 0x7f);
        m.call(game::THERMAL_OFF, false, &[], &[(EAX, 0)]);
    } else if short(&mut m.c, active + 0x96) > 100 {
        m.c.wr8(game::VIEW, view | 0x80);
        let (name, format, palette) = (m.scratch(), m.c.rd32(game::PALETTE_NAME), m.c.rd32(game::PALETTE));
        m.call(game::FORMAT, false, &[name, format, 3], &[]);
        m.call(game::SOUND, false, &[100, 0, 1], &[(EAX, 0), (EDX, 0x23), (EBX, 0x7f), (ECX, 0x40)]);
        m.call(game::LOAD, false, &[], &[(EAX, name), (EDX, palette)]);
    }
}

/// Vor dem Befehl an die ganze Gruppe, Waffe `w` zu nehmen: Das Spiel zieht oder steckt weg, je nachdem, was der Agent
/// gerade tut, dem der Klick galt. Weggesteckt werden soll aber erst, wenn alle bewaffnet sind, die es sein können.
fn ready(c: &mut Cpu, player: u32, things: u32, agent: u32, w: u8) {
    /// Waffen, mit denen das Spiel jemanden von selbst ausstattet; ohne Medipack, Schild und Ähnliches.
    const FIT: u32 = 0xf29d_799f;
    let leader = |c: &mut Cpu, t: u32| if c.rd16(t + 0xa) == 0x2b { things + c.rd16(t + 0x3c) as u32 * game::THING_SIZE } else { t };
    let mine = leader(c, agent);
    let mut waiting = false;
    for i in 0..(c.rd8(game::AGENTS) as u32).min(4) {
        let t = c.rd32(player + 0x9c + 4 * i);
        if t == agent || t < things || (t - things) % game::THING_SIZE != 0 || c.rd8(t + 0xc) & 2 != 0 || leader(c, t) != mine { continue; }
        let (carried, held, last) = (c.rd32(t + 0xa4), c.rd8(t + 0x99), c.rd16(t + 0x9e) as u32);
        let has = |w: u32| (1..32).contains(&w) && carried >> (w - 1) & 1 != 0;
        waiting |= if has(w as u32) { held != w } else { held == 0 && carried & FIT != 0 };
        // Wer die Waffe nicht hat, nimmt seine letzte. Hat er auch die nicht mehr oder war es ein Medipack, sucht das Spiel ihm die beste
        if !has(last) || matches!(last, 27 | 28) { c.wr16(t + 0x9e, 0); }
    }
    if waiting && c.rd8(agent + 0x99) == w { c.wr8(agent + 0x99, 0); }
}

/// Führt einen Befehl der Anzeige aus. `false`: Sein Platz ist noch belegt, also im nächsten Bild wieder.
pub fn command(m: &mut Machine, command: Command) -> bool {
    if m.c.rd32(game::THINGS) != 0 && crowd::command(m, command) { return true; }
    let c = &mut m.c;
    let me = c.rd8(game::LOCAL_PLAYER) as u32;
    let (player, things) = (game::PLAYERS + me * game::PLAYER_SIZE, c.rd32(game::THINGS));
    let active = things + c.rd32(player + 0x88) * game::THING_SIZE;
    let id = match command { Command::Select(a) | Command::Group(a) | Command::Shield(a) | Command::Medikit(a) | Command::Weapon(a, ..) | Command::Drop(a, _) | Command::Mood(a, _) => a as u32, _ => 0 };
    if things == 0 || id >= c.rd8(game::AGENTS) as u32 { return true; }
    let agent = if command == Command::Thermal { active } else { c.rd32(player + 0x9c + 4 * id) };
    if agent < things || (agent - things) % game::THING_SIZE != 0 || c.rd8(agent + 0xc) & 2 != 0 { return true; }
    let mut number = c.rd16(agent + 0x16);
    let (action, x) = match command {
        Command::Select(_) => (0x17, std::mem::replace(&mut number, c.rd16(active + 0x16))),
        Command::Group(_) if agent == active => (0x1d, 0),
        Command::Group(_) => {
            // Dafür hat das Spiel keinen Befehl, nur die Funktionen; im Netzwerk müssten alle davon wissen
            if c.rd8(game::NETWORK) != 0 { return true; }
            if c.rd16(agent + 0xa) == 0x2b { m.call(game::LEAVE, false, &[], &[(EAX, agent), (EDX, me), (EBX, 2)]) } else { m.call(game::JOIN, false, &[], &[(EAX, active), (EDX, agent)]) }
            return true;
        }
        Command::Shield(_) => (0x2d, 0),
        Command::Medikit(_) => (0x32, 0),
        Command::Weapon(_, w, all) => (if all { 0x31 } else { 0x21 }, w as u16),
        Command::Drop(_, w) => (0x22, w as u16),
        Command::Mood(_, v) => (0x23, v.clamp(-88, 88) as i16 as u16),
        Command::Thermal => { thermal(m, active); return true; }
        _ => return true, // schon erledigt
    };
    let first = game::PACKETS + me * 48;
    // Im Netzwerk gilt nur der erste Platz
    let at = if c.rd8(game::NETWORK) != 0 { first } else { first + 30 };
    if c.rd16(at) & 0x7fff != 0 { return false; }
    if let Command::Weapon(_, w, true) = command { if c.rd8(game::NETWORK) == 0 { ready(c, player, things, agent, w); } }
    // Wer gerade schießt, schießt weiter
    let firing = if c.rd16(first + 2) == number { c.rd16(first) & 0x8000 } else { 0 };
    for (i, v) in [action | firing, number, x, 0, 0].into_iter().enumerate() { c.wr16(at + 2 * i as u32, v); }
    if at != first { m.sent = Some(at); }
    true
}

/// Ginge die Person an `t` auf den Agenten an `agent` los? Manche stört erst eine Waffe oder dass sie gezogen ist.
pub fn hostile(c: &mut Cpu, t: u32, agent: u32) -> bool {
    let (group, other) = (c.rd8(agent + 0x51) & 31, c.rd8(t + 0x51) & 31);
    if other == group { return false; }
    let (drawn, armed) = (c.rd8(agent + 0x99) != 0, c.rd32(agent + 0xa4) != 0);
    let attitude = game::ATTITUDES + other as u32 * 40;
    let holds = |c: &mut Cpu, field: u32| c.rd32(attitude + field * 4) >> group & 1 != 0;
    !holds(c, 3) && (holds(c, 0) || drawn && holds(c, 1) || armed && holds(c, 2))
}

/// Wie angespannt der Agent an `agent` gerade sein muss.
fn stress(c: &mut Cpu, things: u32, agent: u32) -> u8 {
    // Abzug gedrückt, Waffe lädt auf, von einem Treffer zurückgestoßen oder gerade geschossen (Wartezeit bis zum nächsten Schuss)
    let firing = |c: &mut Cpu, t: u32| c.rd32(t + 0xc) & 0x10c00 != 0 || c.rd16(t + 0x58) != 0;
    if firing(c, agent) { return 2; }
    let place = |c: &mut Cpu, t: u32| (c.rd32(t + 0x18) as i32 as i64 >> 8, c.rd32(t + 0x20) as i32 as i64 >> 8);
    let (x, z) = place(c, agent);
    let mut worst = 0;
    for i in 1..game::THING_COUNT {
        let t = things + i * game::THING_SIZE;
        // nur lebende, bewaffnete Personen
        if c.rd8(t + 9) != 3 || t == agent || c.rd32(t + 0xc) & 2 != 0 || c.rd32(t + 0xa4) & crate::crowd::ARMED == 0 { continue; }
        let aims = c.rd32(t + 0x40) == agent;
        if aims && firing(c, t) { return 2; }
        if worst > 0 { continue; }
        let (a, b) = place(c, t);
        if hostile(c, t, agent) && (aims || (a - x).pow(2) + (b - z).pow(2) < NEAR * NEAR) { worst = 1; }
    }
    worst
}

fn read(c: &mut Cpu) -> Hud {
    let me = c.rd8(game::LOCAL_PLAYER) as u32;
    let player = game::PLAYERS + me * game::PLAYER_SIZE;
    let things = c.rd32(game::THINGS);
    let active = c.rd32(player + 0x88);
    let mut hud = Hud::default();
    let mut own = vec![];
    for i in 0..(c.rd8(game::AGENTS) as u32).min(4) {
        let t = c.rd32(player + 0x9c + 4 * i);
        if t < things || (t - things) % game::THING_SIZE != 0 { continue; }
        own.push((t, i as u8));
        let flags = c.rd32(t + 0xc);
        let state = c.rd16(t + 0xa);
        let weapon = c.rd8(t + 0x99);
        let holstered = c.rd8(player + 0xac + i);
        let carried = c.rd32(t + 0xa4);
        let held = if weapon != 0 { weapon } else { holstered };
        hud.agents.push(Agent {
            id: i as u8, alive: flags & 2 == 0, active: (t - things) / game::THING_SIZE == active, follows: state == 0x2b, busy: c.rd8(t + 0x47) & 0x10 != 0,
            health: short(c, t + 0x3a), max_health: short(c, t + 0x7e), shield: short(c, t + 0x82), max_energy: short(c, t + 0x94), energy: short(c, t + 0x96),
            mood: short(c, t + 0x72), weapon, holstered,
            loading: held != 0 && c.rd8(player + 0x11a + i * 32 + held as u32 % 32) != 0,
            weapons: (0..31).filter(|b| carried >> b & 1 != 0).map(|b| b as u8 + 1).collect(), persuaded: short(c, t + 0x92), medikit: carried >> 26 & 3 != 0, guarded: flags & 0x100 != 0,
            stress: if flags & 2 == 0 { stress(c, things, t) } else { 0 },
        });
    }
    // Abgelegte Waffen zählt das Spiel rückwärts
    let ground = short(c, player + 0x100);
    if c.rd16(player + 0x104) == 5 && ground < 0 {
        let at = c.rd32(game::SMALL_THINGS).wrapping_sub(-ground as u32 * game::SMALL_THING_SIZE);
        hud.ground = match c.rd8(at + 44) { 0 if c.rd8(at + 9) == 0x19 => CASE, w => w };
    }
    hud.thermal = c.rd8(game::VIEW) & 0x80 != 0;
    hud.church = c.rd8(things + active * game::THING_SIZE + 8) == game::ZEALOT;
    hud.text = text(c, c.peek(game::SCROLL), 400);
    hud.radar = radar::read(c, &own);
    hud
}
