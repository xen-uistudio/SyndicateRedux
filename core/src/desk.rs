// SPDX-FileCopyrightText: 2026 Patrick Pohl
// SPDX-License-Identifier: GPL-3.0-only
//! Der Schreibtisch: alles vor und zwischen den Einsätzen. Der Launcher zeichnet diese Menüs selbst; hier liest er dafür die
//! Werte des Spiels und lässt dessen eigene Funktionen ausführen, was der Spieler wählt. So bleiben Preise, Forschung und
//! Spielstände die des Originals. Seine Menüs laufen ungesehen weiter.

use crate::{cpu::*, game, hud::text, machine::Machine, menu::{Menu, Shape}};
use serde::{Deserialize, Serialize};

const BRIEF: u8 = 1;
const NETWORK: u8 = 2;
const MAP: u8 = 3;
const LOGIN: u8 = 10;
const MAIN: u8 = 6;
const HOME: u8 = 99;
const SYSTEM: u8 = 7;
const DEBRIEF: u8 = 9;
const NETWORK_DEBRIEF: u8 = 11;
const ALERT: u8 = 12;
const ALL: u8 = 4;
const WEAPONS: usize = 30;
const PARTS: usize = 16;
const CARRIED: u32 = 6;
const PACK: u8 = 4;
/// Waffen im Viererpack (Nummer ab 1) und ihr Platz in den Vorräten.
const PACKS: [(u8, u32); 5] = [(0xc, 0), (0xd, 1), (0x6, 2), (0xa, 3), (0xb, 4)];
/// Mehr Plätze bieten wir zum Speichern nicht an.
const SAVES: u16 = 40;
const SAVE_NAME: usize = 23;

/// Was der Spieler in unseren Menüs tut. Waffen, Körperteile und Städte zählen ab 0. Beim Handeln sind Agent 4 alle,
/// die mitgehen; die Agenten in den Kammern folgen ab 5.
#[derive(Deserialize, Clone, PartialEq, Debug)]
#[serde(rename_all = "lowercase")]
pub enum Action {
    /// Öffnet ein Menü: 1 System, 3 Weltkarte, 4 Kältekammern, 5 Ausrüstung, 6 Forschung, 7 Auftrag.
    Open(u8),
    Home,
    Login,
    Abort,
    /// Name und Kampagne.
    Enter(String, u8),
    Logout,
    Quit,
    Saves,
    Save(u16, String),
    Load(u16),
    Mortal,
    Ok,
    Buy(u8, u8),
    Sell(u8, u8),
    Part(u8, u8),
    /// Von, an, Waffe.
    Give(u8, u8, u8),
    /// Tauscht einen Agenten im Trupp gegen einen anderen aus der Kältekammer.
    Swap(u8, u8),
    /// Geht dieser Agent mit?
    Team(u8),
    /// 0 Waffe, 1 Körperteil; was, oder nichts mehr.
    Research(u8, Option<u8>),
    Fund(u8, i32),
    Auto(bool),
    /// Aufträge zählen ab 1, Nachrichten ab -1 abwärts.
    Read(i16),
    /// Die nächste neue Nachricht.
    Next,
    Accept,
    Scan,
    /// Der Einsatz in dieser Stadt beginnt.
    Start(u8),
    /// 0 Effekte, 1 Musik; 0 bis 1. Gilt auch im Pausenmenü.
    Volume(u8, f32),
    /// Der Mauszeiger steht auf einem anderen Knopf.
    Hover,
    /// Geräusch des Körpers in der Kältekammer: 0 umbauen, 1 fertig, 2 einatmen, 3 ausatmen.
    Body(u8),
}

#[derive(Serialize, Clone, Default, PartialEq, Debug)]
pub struct Member {
    pub name: String,
    pub female: bool,
    /// Waffe ab 0 und wie viele davon.
    pub weapons: Vec<(u8, u8)>,
    /// Stufe von Beinen, Armen, Körper, Hirn und Haut.
    pub parts: [u8; 5],
}

#[derive(Serialize, Clone, Default, PartialEq, Debug)]
pub struct Research {
    pub now: [Option<u8>; 2],
    pub funding: [i32; 2],
    pub scientists: i32,
    pub auto: bool,
    /// Was zur Wahl steht: Nummer, Prozent.
    pub open: [Vec<(u8, u32)>; 2],
    /// Verlauf der laufenden Forschung in Prozent, je Tag ein Wert.
    pub days: [Vec<u32>; 2],
}

#[derive(Serialize, Clone, Default, PartialEq, Debug)]
pub struct Letter { pub id: i16, pub city: Option<u8> }

#[derive(Serialize, Clone, Default, PartialEq, Debug)]
pub struct Brief {
    pub open: i16,
    /// `\u{e}` und eine Ziffer wechseln die Farbe.
    pub text: String,
    pub city: Option<u8>,
    pub scans: Vec<String>,
    /// Was die nächste Aufklärung kostet.
    pub cost: Option<u32>,
}

/// Alles, was sich ändern kann.
#[derive(Serialize, Clone, Default, PartialEq, Debug)]
pub struct Desk {
    pub screen: u8,
    /// Wächst, sobald `Catalog` neu zu holen ist.
    pub catalog: u32,
    /// Das Spiel lädt gerade einen Einsatz.
    pub busy: bool,
    pub alert: String,
    pub name: String,
    pub church: bool,
    pub mortal: bool,
    pub credits: i32,
    /// Minute, Stunde, Tag, Monat, Jahr.
    pub date: [u8; 5],
    pub mail: u8,
    pub labs: bool,
    /// Die ersten vier gehen in den Einsatz, wenn ihr Bit in `team` gesetzt ist.
    pub agents: Vec<Member>,
    pub team: u8,
    /// Was es zu kaufen gibt.
    pub weapons: u32,
    pub parts: u32,
    pub research: Research,
    /// Je Stadt: 0 nichts, 1 Einsatz möglich.
    pub cities: Vec<u8>,
    pub city: Option<u8>,
    pub letters: Vec<Letter>,
    pub brief: Option<Brief>,
    pub saves: Vec<(u16, String)>,
    pub restoring: bool,
    /// Abschlussbesprechung: Beschriftung und Wert.
    pub report: Vec<(String, String)>,
    pub volumes: [f32; 2],
}

#[derive(Serialize, Clone, Default)]
pub struct Good {
    pub name: String,
    pub kind: String,
    pub about: String,
    pub cost: u32,
    /// Forschung je Tag.
    pub funding: u32,
    /// Waffen: Wirkung, Reichweite, Verbrauch von 0 bis 8. Körperteile: Bereich (wie in `Member::parts`) und Stufe.
    pub power: Vec<u8>,
    pub width: usize,
    pub height: usize,
    pub lines: Vec<u8>,
}
#[derive(Serialize, Clone, Default)]
pub struct City { pub x: u16, pub y: u16, pub facts: Vec<(String, String)> }
/// Was während einer Kampagne gleich bleibt.
#[derive(Serialize, Clone, Default)]
pub struct Catalog { pub weapons: Vec<Good>, pub parts: Vec<Good>, pub cities: Vec<City>, pub coasts: Vec<Vec<i16>>, pub borders: Vec<i16>, pub campaigns: Vec<String> }

#[derive(Default)]
pub struct State { pub actions: Vec<Action>, last: Option<Desk>, key: u32, version: u32, saves: Vec<(u16, String)>, listed: bool, music: Option<u16>, skipping: bool }

const PART: [(u32, u16); 5] = [(0, 7), (3, 7), (6, 7), (9, 7), (12, 7)];
fn part(kind: usize) -> (usize, u8) { if kind < 12 { (kind / 3, (kind % 3) as u8 + 1) } else { (4, (kind - 11) as u8) } }
fn small(c: &mut Cpu, at: u32) -> Option<u8> { Some(c.rd8(at)).filter(|&v| v < 0x80) }
fn word(c: &mut Cpu, i: usize) -> String { let at = c.rd32(game::WORDS + i as u32 * 4); text(c, at, 60) }
fn player(c: &mut Cpu) -> u32 { game::PLAYERS + c.rd8(game::LOCAL_PLAYER) as u32 * game::PLAYER_SIZE }
fn city_of(c: &mut Cpu, mission: u8) -> Option<u8> {
    let map = c.rd8(game::MISSION_MAPS + mission as u32 * 76);
    (0..c.rd8(game::CITY_COUNT)).find(|&i| c.rd8(game::CITIES + i as u32 * 40 + 4) == map)
}
/// Text eines Auftrags ohne die Füllzeichen, mit denen das Spiel Platz für Farben lässt.
fn prose(c: &Cpu, at: u32) -> String {
    let (raw, mut out) = (text(c, at, 6000), String::new());
    let mut letters = raw.chars();
    while let Some(l) = letters.next() {
        match l {
            '\u{e}' => { let k = letters.next().map_or(0, |k| k as u32) % 10; out.push(l); out.push(char::from_digit(k, 10).unwrap()); }
            '\n' => out.push(l),
            l if l < ' ' => {}
            l => out.push(l),
        }
    }
    out.trim_end().into()
}

fn member(c: &mut Cpu, i: u32) -> Member {
    let (carried, body, name) = (c.rd32(game::CRYO + i * 4), c.rd16(game::CRYO_BODY + i * 2), c.rd8(game::CRYO_NAME + i));
    let weapons = (0..WEAPONS as u8).filter(|w| carried >> w & 1 != 0).map(|w| (w, PACKS.iter().find(|p| p.0 == w + 1).map_or(1, |p| c.rd8(game::CRYO_PACKS + i * 5 + p.1)))).collect();
    Member { name: word(c, 77 + name as usize), female: c.rd32(game::CRYO_SEX) >> i & 1 != 0, weapons, parts: PART.map(|(at, bits)| (body >> at & bits) as u8) }
}

fn research(c: &mut Cpu) -> Research {
    let mut r = Research { scientists: c.rd8(game::SCIENTISTS) as i8 as i32, auto: c.rd8(game::RESEARCH_AUTO) != 0, ..Default::default() };
    for k in 0..2u32 {
        let (table, days) = (game::RESEARCH + k * 640, game::RESEARCH_DAYS + k * 32);
        let part = |c: &mut Cpu, i: u32, day: u32| (c.rd16(table + i * 20 + day.min(9) * 2) as u32 * 100 / 0x6400).min(100);
        r.funding[k as usize] = c.rd32(game::FUNDING + k * 4) as i32;
        r.now[k as usize] = small(c, game::RESEARCH_NOW + k);
        let open = c.rd32(game::RESEARCH_OPEN + k * 4);
        r.open[k as usize] = (0..[WEAPONS, PARTS][k as usize] as u32).filter(|i| open >> i & 1 != 0).map(|i| { let day = c.rd8(days + i) as u32; (i as u8, part(c, i, day)) }).collect();
        if let Some(i) = r.now[k as usize] { let i = i as u32; let n = c.rd8(days + i) as u32; r.days[k as usize] = (0..=n.min(9)).map(|d| part(c, i, d)).collect(); }
    }
    r
}

fn letters(c: &mut Cpu) -> Vec<Letter> {
    let mut all = vec![];
    for (store, count, sign) in [(game::BRIEF_STORE, game::BRIEFS, 1), (game::MAIL_STORE, game::MAILS, -1)] {
        for i in 0..c.rd16(count).min(20) as u32 {
            let mission = c.rd8(store + i * 5);
            all.push(Letter { id: (i as i16 + 1) * sign, city: if sign > 0 { city_of(c, mission) } else { None } });
        }
    }
    all
}

fn brief(c: &mut Cpu) -> Option<Brief> {
    let open = c.rd16(game::BRIEF_OPEN) as i16;
    if open == 0 { return None; }
    let at = c.rd32(game::BRIEF_TEXT);
    let mut b = Brief { open, text: prose(c, at), ..Default::default() };
    if open < 0 { return Some(b); }
    let mission = c.rd8(game::BRIEF_STORE + (open as u32 - 1) * 5);
    b.city = small(c, game::BRIEF_CITY).or_else(|| city_of(c, mission));
    let Some(city) = b.city else { return Some(b) };
    let (known, count, texts) = (c.rd8(game::CITIES + city as u32 * 40 + 7), c.rd8(game::SCAN_COUNT), c.rd32(game::SCAN_TEXTS));
    b.scans = (0..known.min(count) as u32).map(|i| { let at = texts + c.rd16(game::SCANS + i * 20 + 2) as u32; text(c, at, 400) }).collect();
    if known < count { b.cost = Some(c.rd16(game::SCANS + known as u32 * 20) as u32 * 100); }
    Some(b)
}

/// Die Tabelle der Abschlussbesprechung, wie das Spiel sie gerade aufschreibt: links die Beschriftung, rechts der Wert.
/// Daneben steht ab 534 die Stadt.
fn report(menu: &Menu) -> Vec<(String, String)> {
    let mut rows: Vec<(i32, i32, String)> = menu.items.iter().filter_map(|i| match &i.shape { Shape::Text { runs, .. } => Some(runs), _ => None }).flatten()
        .filter(|r| r.y > 72 && r.x < 525 && !r.text.trim().is_empty()).map(|r| (r.y, r.x, r.text.trim().to_string())).collect();
    rows.sort();
    let mut out: Vec<(i32, i32, String, String)> = vec![];
    for (y, x, t) in rows {
        match out.last_mut() {
            Some(l) if (l.0 - y).abs() <= 3 && x > l.1 => { if x < 270 { l.2 += " "; l.2 += &t; } else { if !l.3.is_empty() { l.3 += " "; } l.3 += &t; } }
            // Eine zweite Zeile zum selben Wert
            Some(l) if x >= 270 => { l.3 += " "; l.3 += &t; }
            _ => out.push((y, x, t, String::new())),
        }
    }
    out.into_iter().filter(|r| r.1 < 270 && !r.3.is_empty()).map(|r| (r.2, r.3)).collect()
}

pub fn volumes(c: &mut Cpu) -> [f32; 2] { [game::VOLUMES[0], game::VOLUMES[2]].map(|v| (c.rd16(v) as f32 / game::VOLUME_MOST as f32).min(1.0)) }
fn set_volume(m: &mut Machine, kind: usize, v: u16) {
    m.c.wr16(game::VOLUMES[kind], v);
    let part = 127 * v as u32 / game::VOLUME_MOST as u32;
    m.call(game::SET_VOLUME[kind], false, &[], &[(EAX, if kind == 2 { part * 70 / 100 } else { part })]);
}
/// Das Spiel führt Gefahrenmusik und CD getrennt; bei uns ist beides „Musik“. Was sich ändert, zieht das andere nach.
pub fn one_music(m: &mut Machine) {
    let (danger, disc) = (m.c.rd16(game::VOLUMES[1]), m.c.rd16(game::VOLUMES[2]));
    let old = m.desk.music.unwrap_or(disc);
    if danger != disc { let v = if disc != old { disc } else if danger != old { danger } else { disc }; for k in [1, 2] { set_volume(m, k, v); } }
    m.desk.music = Some(m.c.rd16(game::VOLUMES[2]));
}

/// Plätze und Namen der Spielstände; 0 ist das Spiel mit nur einem Leben.
fn saves(m: &Machine) -> Vec<(u16, String)> {
    (0..=SAVES).filter_map(|i| {
        let name = if i == 0 { "qdata/savegame/synwarsm.sav".into() } else { format!("qdata/savegame/synwars{}.sav", i - 1) };
        let mut title = [0; 25];
        let n = m.drives.open(&name, false).ok()?.read(&mut title).ok()?;
        (n == 25).then(|| (i, title.iter().take_while(|&&b| b != 0).map(|&b| crate::view::letter(b)).collect()))
    }).collect()
}

/// Liest das Menü, das gerade offen ist; `None`: Dieses zeichnen wir nicht selbst. `loop_`: Das Bild kommt aus der
/// Hauptschleife und nicht aus dem Übergang zu einem Einsatz.
pub fn read(m: &mut Machine, loop_: bool) -> Option<Desk> {
    let c = &mut m.c;
    let mut d = Desk { screen: c.rd8(game::SCREEN_NOW), ..Default::default() };
    if !loop_ || c.rd8(game::STARTING) != 0 { return m.desk.last.clone().map(|l| Desk { busy: true, ..l }); }
    if d.screen == ALERT { d.screen = c.rd8(game::ALERT_OVER); d.alert = text(c, game::ALERT_TEXT, 200); }
    if matches!(d.screen, NETWORK | NETWORK_DEBRIEF) || d.screen == SYSTEM && c.rd8(game::PAGE_NOW) == 1 { m.desk.last = None; return None; }
    d.church = c.rd8(game::CAMPAIGN) == 1;
    d.name = text(c, game::LOGIN_NAME, 16);
    d.credits = c.rd32(game::CREDITS) as i32;
    d.date = [0, 1, 2, 3, 4].map(|k| c.rd8(game::DATE + k));
    d.restoring = c.rd8(game::RESTORING) != 0;
    d.mortal = c.rd8(game::GAME_FLAGS) & 0x10 != 0;
    d.volumes = volumes(c);
    let inside = !matches!(d.screen, MAIN | LOGIN) && !d.restoring;
    if inside {
        d.mail = c.rd8(game::MAIL_NEW);
        d.labs = c.rd8(game::LABS) != 0;
        let n = c.rd8(game::CRYO_COUNT).min(32) as u32;
        d.agents = (0..n).map(|i| member(c, i)).collect();
        d.team = { let p = player(c); c.rd8(p + 0xbb) & 15 };
        d.weapons = c.rd32(game::RESEARCH_DONE) & ((1 << WEAPONS) - 1);
        d.parts = c.rd32(game::RESEARCH_DONE + 4) & ((1 << PARTS) - 1);
        d.research = research(c);
        d.cities = (0..c.rd8(game::CITY_COUNT) as u32).map(|i| (c.rd8(game::CITIES + i * 40 + 6) & 0x11 != 0) as u8).collect();
        d.city = small(c, game::CHOSEN_CITY);
        d.letters = letters(c);
        if matches!(d.screen, BRIEF | MAP) { d.brief = brief(c); }
        let key = [game::ABOUT, game::CITY_TEXTS].map(|p| { let at = c.rd32(p); c.rd32(at) });
        let key = (key[0].rotate_left(5) ^ key[1]).wrapping_add(c.rd8(game::CITY_COUNT) as u32 * 2 + d.church as u32) | 1;
        if key != m.desk.key { m.desk.key = key; m.desk.version += 1; let all = catalog(&mut m.c); m.host.catalog(all); }
    } else if m.desk.version == 0 { m.desk.version = 1; let campaigns = campaigns(&mut m.c); m.host.catalog(Catalog { campaigns, ..Default::default() }); }
    d.catalog = m.desk.version;
    if d.screen == SYSTEM {
        if !std::mem::replace(&mut m.desk.listed, true) { m.desk.saves = saves(m); }
        d.saves = m.desk.saves.clone();
    } else { m.desk.listed = false; }
    if d.screen == DEBRIEF { d.report = m.menu.drawn.as_ref().map(report).unwrap_or_default(); }
    // Seine Laser sieht niemand; mit der Leertaste lässt das Spiel sie weg
    m.desk.skipping = m.c.rd8(game::EDITING) == 0;
    if m.desk.skipping { m.c.wr8(game::KEY_SKIP, 1); }
    m.desk.last = Some(d.clone());
    Some(d)
}
impl State { /// Eines unserer Menüs ist zu sehen.
    pub fn open(&self) -> bool { self.last.is_some() }
    /// Ein anderer Stand wurde geladen. `version` zählt weiter: Finge sie neu an, hielte die Oberfläche die nächste Liste für
    /// eine, die sie schon hat, und die Waffenkammer bliebe leer.
    pub fn forget(&mut self) { *self = State { version: self.version, ..Default::default() }; }
}
/// Im Einsatz oder Film ist kein Menü mehr offen.
pub fn close(m: &mut Machine) {
    m.desk.last = None;
    m.desk.actions.retain(|a| matches!(a, Action::Volume(..)));
    if std::mem::take(&mut m.desk.skipping) { m.c.wr8(game::KEY_SKIP, 0); }
}

fn campaigns(c: &mut Cpu) -> Vec<String> { [642, 643].map(|i| word(c, i).trim_start_matches(|l: char| l.is_ascii_digit() || l == '.').trim().to_string()).to_vec() }
fn catalog(c: &mut Cpu) -> Catalog {
    let church = c.rd8(game::CAMPAIGN) == 1;
    let (about, cities) = (c.rd32(game::ABOUT), c.rd32(game::CITY_TEXTS));
    let icons = crate::hud::weapons(c, &[]);
    let weapons = icons.into_iter().enumerate().map(|(i, icon)| {
        let (n, at) = (i as u32, game::WEAPON_TABLE + (i as u32 + 1) * 25);
        let (kind, words) = (c.rd8(at + 0x13) as usize, about + c.rd16(game::ABOUT_WEAPON + n * 2) as u32);
        Good { name: word(c, if church { 30 + i } else { i }), kind: if (1..=10).contains(&kind) { word(c, 59 + kind) } else { String::new() }, about: prose(c, words), cost: c.rd16(at + 0x14) as u32 * 100, funding: c.rd16(at + 0x16) as u32 * 100, power: game::POWERS.map(|p| c.rd8(p + n)).to_vec(), width: icon.width, height: icon.height, lines: icon.lines }
    }).collect();
    let parts = (0..PARTS).map(|i| {
        let (n, at, (group, level)) = (i as u32, game::BODY_TABLE + (i as u32 + 1) * 24, part(i));
        let words = about + c.rd16(game::ABOUT_BODY + n * 2) as u32;
        let name = format!("{} {level}", word(c, [74, 71, 72, 70, 73][group]));
        Good { name, kind: if group == 4 { word(c, 645 + level as usize) } else { String::new() }, about: prose(c, words), cost: c.rd16(at + 0x14) as u32 * 10, funding: c.rd16(game::RESEARCH_COSTS[1] + (n + 1) * 24) as u32 * 100, power: vec![group as u8, level], ..Default::default() }
    }).collect();
    let cities = (0..c.rd8(game::CITY_COUNT) as u32).map(|i| {
        let at = game::CITIES + i * 40;
        let facts = [404, 490, 491, 492, 493, 494].into_iter().enumerate().map(|(k, label)| { let t = cities + c.rd16(at + 8 + k as u32 * 2) as u32; (word(c, label).trim_end_matches(':').to_string(), text(c, t, 60)) }).collect();
        City { x: c.rd16(at), y: c.rd16(at + 2), facts }
    }).collect();
    let points = |c: &mut Cpu, at: u32, n: u32| if at == 0 { vec![] } else { (0..n).map(|k| c.rd16(at + k * 2) as i16).collect::<Vec<_>>() };
    let coasts = (0..6).map(|i| { let (at, n) = (c.rd32(game::COASTS + i * 4), c.rd16(game::COAST_SIZES + i * 2) as u32); points(c, at, n) }).collect();
    let borders = { let at = c.rd32(game::BORDERS); points(c, at, 420) };
    Catalog { weapons, parts, cities, coasts, borders, campaigns: campaigns(c) }
}

/// Spiegelt die Ausrüstung eines Agenten aus der Kältekammer in den Trupp.
fn mirror(c: &mut Cpu, i: u32) {
    if i >= 4 { return; }
    let p = player(c);
    let (weapons, body) = (c.rd32(game::CRYO + i * 4), c.rd16(game::CRYO_BODY + i * 2));
    c.wr32(p + 0xd0 + i * 4, weapons);
    c.wr16(p + 0xe0 + i * 2, body);
    for k in 0..5 { let n = c.rd8(game::CRYO_PACKS + i * 5 + k); c.wr8(p + 0x106 + k * 4 + i, n); }
}
fn swap(c: &mut Cpu, a: u32, b: u32) -> bool {
    let n = c.rd8(game::CRYO_COUNT) as u32;
    if a == b || a >= n || b >= n { return false; }
    for (table, size) in [(game::CRYO, 4), (game::CRYO_BODY, 2), (game::CRYO_NAME, 1), (game::CRYO_PACKS, 5)] {
        for k in 0..size { let (x, y) = (table + a * size + k, table + b * size + k); let (v, w) = (c.rd8(x), c.rd8(y)); c.wr8(x, w); c.wr8(y, v); }
    }
    let sex = c.rd32(game::CRYO_SEX);
    if (sex >> a ^ sex >> b) & 1 != 0 { c.wr32(game::CRYO_SEX, sex ^ (1 << a | 1 << b)); }
    for i in [a, b] { mirror(c, i); }
    true
}
fn give(c: &mut Cpu, from: u32, to: u32, w: u8) -> bool {
    let n = c.rd8(game::CRYO_COUNT) as u32;
    if from == to || from >= n || to >= n || w >= WEAPONS as u8 { return false; }
    let (bit, theirs, mine) = (1 << w, c.rd32(game::CRYO + from * 4), c.rd32(game::CRYO + to * 4));
    if theirs & bit == 0 { return false; }
    if mine & bit == 0 && mine.count_ones() >= CARRIED { return false; }
    let mut last = true;
    if let Some(&(_, k)) = PACKS.iter().find(|p| p.0 == w + 1) {
        let (out, into) = (game::CRYO_PACKS + from * 5 + k, game::CRYO_PACKS + to * 5 + k);
        let (have, got) = (c.rd8(out), if mine & bit == 0 { 0 } else { c.rd8(into) });
        if got >= PACK { return false; }
        c.wr8(into, got + 1);
        c.wr8(out, have.saturating_sub(1));
        last = have <= 1;
    } else if mine & bit != 0 { return false; }
    if last { c.wr32(game::CRYO + from * 4, theirs & !bit); }
    c.wr32(game::CRYO + to * 4, mine | bit);
    for i in [from, to] { mirror(c, i); }
    true
}
/// Wie viele Agenten gehen mit? Im Original sind es immer die ersten Plätze.
fn going(c: &mut Cpu) -> u32 { let at = player(c) + 0xbb; (c.rd8(at) & 15).trailing_ones() }
/// Nimmt einen Agenten in den Einsatz mit oder lässt ihn hier. Er rückt dafür ans Ende derer, die mitgehen, oder gleich
/// dahinter; alle anderen behalten ihre Reihenfolge. Einer geht immer mit, mehr als vier nie.
fn enlist(c: &mut Cpu, i: u32) -> bool {
    let n = going(c);
    if i >= c.rd8(game::CRYO_COUNT) as u32 || (if i < n { n == 1 } else { n == 4 }) { return false; }
    let now = if i < n { for k in i..n - 1 { swap(c, k, k + 1); } n - 1 } else { for k in (n..i).rev() { swap(c, k, k + 1); } n + 1 };
    let at = player(c) + 0xbb;
    let old = c.rd8(at);
    c.wr8(at, old & !15 | (1 << now) - 1);
    true
}

fn press(m: &mut Machine, at: u32) { m.call(at, false, &[], &[(EAX, 0)]); }
/// Das Original sucht die Städte mit Einsatz erst, wenn es die Weltkarte öffnet; unsere Übersicht nennt sie schon vorher.
pub fn missions(m: &mut Machine) { if m.c.rd8(game::SCREEN_NOW) == HOME { m.call(game::FIND_MISSIONS, false, &[], &[(EAX, 0)]); } }
const BODY_SOUNDS: [u32; 4] = [132, 134, 126, 127];
fn chime(m: &mut Machine, sample: u32) { m.call(game::SOUND, false, &[100, 0, 2], &[(EAX, 0), (EDX, sample), (EBX, 0x7f), (ECX, 0x40)]); }
fn write(c: &mut Cpu, at: u32, t: &str, most: usize) {
    let mut bytes: Vec<u8> = t.chars().map(|l| match l as u32 { v @ 32..=255 => v as u8, _ => b'?' }).take(most).collect();
    bytes.push(0);
    c.write(at, &bytes);
}
/// Kauft oder verkauft mit der Funktion des Spiels; die richtet sich nach dem offenen Menü und der Auswahl.
fn trade(m: &mut Machine, at: u32, screen: u8, agent: u8, chosen: u32, what: u8) -> bool {
    let c = &mut m.c;
    let old = [game::SCREEN_NOW, game::CHOSEN_AGENT, chosen].map(|a| (a, c.rd8(a)));
    let before = c.rd32(game::CREDITS);
    for (a, v) in [(game::SCREEN_NOW, screen), (game::CHOSEN_AGENT, agent), (chosen, what)] { c.wr8(a, v); }
    press(m, at);
    for (a, v) in old { m.c.wr8(a, v); }
    m.c.rd32(game::CREDITS) != before
}

/// Wie `trade`, aber für jeden Agenten: 4 sind alle, die mitgehen, darüber zählen die Kältekammern weiter, 5 ist also der fünfte Agent.
/// Das Original handelt nur mit dem Trupp, darum steht der Agent aus der Kammer dafür kurz auf dem ersten Platz.
fn deal(m: &mut Machine, at: u32, screen: u8, agent: u8, chosen: u32, what: u8) -> bool {
    if agent == ALL {
        let mut done = false;
        for i in 0..going(&mut m.c) {
            // Niemand verliert dabei eine höhere Stufe
            let (area, level) = part(what as usize);
            if chosen == game::CHOSEN_BODY && area != 4 && member(&mut m.c, i).parts[area] >= level { continue; }
            done |= trade(m, at, screen, i as u8, chosen, what);
        }
        return done;
    }
    if agent < ALL { return trade(m, at, screen, agent, chosen, what); }
    let i = agent as u32 - 1;
    if !swap(&mut m.c, 0, i) { return false; }
    let done = trade(m, at, screen, 0, chosen, what);
    swap(&mut m.c, 0, i);
    done
}

/// Führt aus, was der Spieler gewählt hat. `open`: Eines unserer Menüs ist offen und das Spiel zwischen zwei Bildern.
pub fn run(m: &mut Machine, open: bool) {
    for a in std::mem::take(&mut m.desk.actions) {
        if let Action::Volume(kind, part) = a {
            let v = (part.clamp(0.0, 1.0) * game::VOLUME_MOST as f32).round() as u16;
            if kind == 0 { set_volume(m, 0, v) } else { for k in [1, 2] { set_volume(m, k, v); } }
            continue;
        }
        if !open { continue; }
        if a == Action::Hover { chime(m, 123); continue; }
        if let Action::Body(i) = a { if let Some(&sample) = BODY_SOUNDS.get(i as usize) { chime(m, sample); } continue; }
        let alert = m.c.rd8(game::SCREEN_NOW) == ALERT;
        if alert != (a == Action::Ok) { continue; }
        let done = act(m, a);
        chime(m, if done { 111 } else { 129 });
    }
}
fn act(m: &mut Machine, a: Action) -> bool {
    let c = &mut m.c;
    match a {
        Action::Open(n) => {
            if !matches!(n, 1 | 3..=7) { return false; }
            // Ohne Auftrag zeigt das Spiel hier ein leeres Blatt
            if n == 7 && c.rd16(game::BRIEF_OPEN) == 0 { let newest = c.rd16(game::BRIEFS); c.wr16(game::BRIEF_OPEN, newest); }
            c.wr8(game::PAGE_NOW, 0);
            c.wr8(game::SCREEN_NEXT, n);
        }
        Action::Home => press(m, game::DO_HOME),
        Action::Login => press(m, game::DO_LOGIN),
        Action::Abort => { c.wr8(game::RESTORING, 0); press(m, game::DO_ABORT) }
        Action::Enter(name, campaign) => {
            if name.trim().is_empty() || campaign > 1 { return false; }
            write(c, game::LOGIN_NAME, name.trim(), 15);
            c.wr8(game::CAMPAIGN, campaign);
            press(m, game::DO_ENTER);
        }
        Action::Logout => press(m, game::DO_ABORT),
        Action::Quit => press(m, game::DO_QUIT),
        Action::Saves => press(m, game::DO_SAVES),
        Action::Save(slot, name) => {
            if !(1..=SAVES).contains(&slot) || name.trim().is_empty() { return false; }
            choose(c, slot);
            write(c, game::SAVE_NAMES, name.trim(), SAVE_NAME);
            press(m, game::DO_SAVE);
            m.desk.listed = false;
        }
        Action::Load(slot) => { if !m.desk.saves.iter().any(|s| s.0 == slot) { return false; } choose(c, slot); press(m, game::DO_LOAD) }
        Action::Mortal => { press(m, game::DO_MORTAL); m.desk.listed = false; }
        Action::Ok => press(m, game::DO_OK),
        Action::Buy(agent, w) => return (w as usize) < WEAPONS && deal(m, game::DO_BUY, 5, agent, game::CHOSEN_WEAPON, w),
        Action::Sell(agent, w) => return (w as usize) < WEAPONS && deal(m, game::DO_SELL, 5, agent, game::CHOSEN_WEAPON, w),
        Action::Part(agent, p) => return (p as usize) < PARTS && deal(m, game::DO_BUY, 4, agent, game::CHOSEN_BODY, p),
        Action::Give(from, to, w) => return give(c, from as u32, to as u32, w),
        Action::Swap(a, b) => return swap(c, a as u32, b as u32),
        Action::Team(i) => return enlist(c, i as u32),
        Action::Research(kind, what) => {
            if kind > 1 || c.rd8(game::LABS) == 0 { return false; }
            c.wr8(game::CHOSEN_KIND, 1 - kind);
            let Some(i) = what else { press(m, game::DO_SUSPEND); return true };
            if i >= 32 || c.rd32(game::RESEARCH_OPEN + kind as u32 * 4) >> i & 1 == 0 { return false; }
            c.wr8(game::CHOSEN_RESEARCH + kind as u32, i);
            press(m, game::DO_RESEARCH);
        }
        Action::Fund(kind, more) => { if kind > 1 { return false; } let at = game::FUNDING + kind as u32 * 4; let now = c.rd32(at) as i32; c.wr32(at, now.saturating_add(more).clamp(0, 1_000_000) as u32); }
        Action::Auto(on) => c.wr8(game::RESEARCH_AUTO, on as u8),
        Action::Read(id) => {
            let count = c.rd16(if id > 0 { game::BRIEFS } else { game::MAILS });
            if id == 0 || id.unsigned_abs() > count { return false; }
            c.wr16(game::BRIEF_OPEN, id as u16);
            c.wr8(game::SCREEN_NEXT, 7);
        }
        Action::Next => {
            if c.rd8(game::MAIL_NEW) == 0 { return false; }
            let before = c.rd16(game::BRIEFS);
            m.call(game::MAIL_NEXT, false, &[], &[]);
            let c = &mut m.c;
            let (briefs, mails) = (c.rd16(game::BRIEFS), c.rd16(game::MAILS));
            let (first, n, open, most) = if briefs != before { (game::BRIEF_FIRST, briefs, briefs, 5) } else { (game::MAIL_FIRST, mails, mails.wrapping_neg(), 4) };
            c.wr16(first, n.saturating_sub(most));
            c.wr16(game::BRIEF_OPEN, open);
            c.wr8(game::SCREEN_NEXT, 7);
        }
        Action::Accept => { if c.rd16(game::BRIEF_OPEN) as i16 <= 0 { return false; } press(m, game::DO_ACCEPT) }
        Action::Scan => { if small(c, game::BRIEF_CITY).is_none() { return false; } let before = c.rd32(game::CREDITS); press(m, game::DO_SCAN); return m.c.rd32(game::CREDITS) != before; }
        Action::Start(city) => {
            if c.rd8(game::SCREEN_NOW) != MAP || city >= c.rd8(game::CITY_COUNT) || c.rd8(game::CITIES + city as u32 * 40 + 6) & 0x11 == 0 { return false; }
            c.wr8(game::CHOSEN_CITY, city);
            press(m, game::DO_START);
        }
        Action::Volume(..) | Action::Hover | Action::Body(_) => {}
    }
    true
}
/// Wählt einen Platz zum Speichern oder Laden; er steht dann als erster in der Liste des Spiels.
fn choose(c: &mut Cpu, slot: u16) {
    c.wr16(game::SAVE_SLOT, slot);
    c.wr32(game::SAVE_FIRST, slot.saturating_sub(1) as u32);
    c.wr8(game::EDITING, 0);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chamber() -> Cpu {
        let mut c = Cpu::new(crate::machine::MEMORY);
        c.wr8(game::CRYO_COUNT, 6);
        // Agent 1 trägt eine MP und zwei Granaten, Agent 5 nichts außer Beinen
        c.wr32(game::CRYO, 1 | 1 << 5);
        c.wr8(game::CRYO_PACKS + 2, 2);
        c.wr16(game::CRYO_BODY + 8, 3);
        c.wr32(game::CRYO_SEX, 1 << 4);
        c
    }

    #[test]
    fn loading_asks_for_a_new_catalog() {
        let mut s = State { version: 1, key: 7, listed: true, ..Default::default() };
        s.forget();
        assert_eq!((s.version, s.key, s.listed), (1, 0, false));
    }

    #[test]
    fn weapons_move_one_by_one() {
        let mut c = chamber();
        assert!(give(&mut c, 0, 1, 5));
        assert_eq!((member(&mut c, 0).weapons, member(&mut c, 1).weapons), (vec![(0, 1), (5, 1)], vec![(5, 1)]));
        assert!(give(&mut c, 0, 1, 5) && !give(&mut c, 0, 1, 5));
        assert_eq!((member(&mut c, 0).weapons, member(&mut c, 1).weapons), (vec![(0, 1)], vec![(5, 2)]));
        // und stehen genauso im Trupp
        assert_eq!((c.rd32(game::PLAYERS + 0xd4), c.rd8(game::PLAYERS + 0x106 + 8 + 1)), (1 << 5, 2));
        c.wr32(game::CRYO + 4, 0x3f00);
        assert!(!give(&mut c, 0, 1, 0), "sechs sind genug");
    }

    #[test]
    fn agents_change_places_with_everything() {
        let mut c = chamber();
        let (a, b) = (member(&mut c, 0), member(&mut c, 4));
        assert!(swap(&mut c, 0, 4) && !swap(&mut c, 0, 6));
        assert_eq!((member(&mut c, 0), member(&mut c, 4)), (b, a));
        assert_eq!(c.rd16(game::PLAYERS + 0xe0), 3);
    }

    #[test]
    fn anyone_may_go() {
        let mut c = chamber();
        let names = |c: &mut Cpu| (0..6).map(|i| c.rd8(game::CRYO_NAME + i)).collect::<Vec<_>>();
        for i in 0..6 { c.wr8(game::CRYO_NAME + i, i as u8); }
        c.wr8(game::PLAYERS + 0xbb, 0x30 | 3);
        assert!(enlist(&mut c, 4) && enlist(&mut c, 0));
        assert_eq!((names(&mut c), c.rd8(game::PLAYERS + 0xbb)), (vec![1, 4, 0, 2, 3, 5], 0x33));
        assert!(enlist(&mut c, 0) && !enlist(&mut c, 0), "einer geht immer");
        assert!(enlist(&mut c, 5) && enlist(&mut c, 3) && enlist(&mut c, 3) && !enlist(&mut c, 4), "mehr als vier nie");
    }

    #[test]
    fn briefs_keep_colours_and_lose_filling() {
        let mut c = chamber();
        c.write(0x900000, b"\x0e\x03\x1f\x0c\x1fArt\n\x1f\x1f\x0e\x02\x1f\xdcber\n\x1f\x1f\0");
        assert_eq!(prose(&c, 0x900000), "\u{e}3Art\n\u{e}2Über");
    }
}
