// SPDX-FileCopyrightText: 2026 Patrick Pohl
// SPDX-License-Identifier: GPL-3.0-only
//! Das laufende Spiel: Der nachgebildete PC rechnet in einem eigenen Thread. Die Oberfläche holt sich
//! seine Bilder ab und schickt Tasten und Maus.

use crate::{find, lang::{self, tr}, settings::Settings, sound::Sound, stage::{Stage, Style}};
use serde::Deserialize;
use std::{fs::File, io::Write, path::Path, sync::{atomic::{AtomicBool, AtomicU32, AtomicU8, Ordering::Relaxed}, Arc, Condvar, Mutex}, time::{Duration, Instant}};
use swcore::{cheat::Cheat, desk::{Action, Catalog}, files::Disc, hud::{Command, Patch, Weapon}, machine::{Host, Input, Machine, Outcome, Place}, paint::Scene, record::Store, view::View};

/// Eingaben der Oberfläche.
#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Event {
    /// Tastencode wie in `Input::Key`.
    Key(u16, bool),
    /// Lage wie in `Input::Place`.
    Place(f32, f32),
    Button(u8, bool),
    /// Mausrad: so viel mal größer wird das Bild.
    Zoom(f32),
    /// Knopf unserer Anzeige.
    Command(Command),
    Cheat(Cheat),
    /// Wahl in unseren Menüs.
    Desk(Action),
    /// `true`: schnell speichern, sonst laden.
    Quick(bool),
}

/// Der Schnellspielstand, neben dem Ordner mit den Spielständen des Spiels.
pub const QUICK: &str = "schnellspielstand.bin";
pub const SAVES: &str = "spielstand";
pub const LOG: &str = "syndicateredux.log";

/// Ein fertiges Bild mit dem, was wir darüber zeichnen.
#[derive(Clone, Default)]
pub struct Shot { pub width: u16, pub height: u16, pub palette: Vec<u8>, pub pixels: Vec<u8>, pub view: Arc<Vec<u8>>, pub drawing: Option<Arc<Drawing>>, /** Aus `swcore::hint::pack`. */ pub hints: Vec<u8> }

/// Dasselbe Bild als Zeichnung für die Grafikkarte; siehe `swcore::record`.
pub struct Drawing { pub vertices: Vec<u8>, pub space: Vec<u8>, pub glowing: Vec<u8>, pub store: Arc<Store> }

#[derive(Default)]
struct Picture { number: u32, shot: Shot, seen: Option<Arc<Vec<u8>>>, sprites: Vec<(u32, Patch)>, over: bool }

pub struct Shared {
    picture: Mutex<Picture>,
    ready: Condvar,
    weapons: Mutex<Vec<Weapon>>,
    catalog: Mutex<Catalog>,
    inputs: Mutex<Vec<Input>>,
    running: AtomicBool,
    stop: AtomicBool,
    paused: AtomicBool,
    volume: Arc<AtomicU32>,
    rate: AtomicU32,
    large: AtomicBool,
    engine: AtomicBool,
    hints: AtomicBool,
    place: AtomicU8,
    /// Das Spiel hat seine Seite VIDEO geöffnet; dann zeigen wir unsere Grafikeinstellungen.
    graphics: AtomicBool,
    /// Ausgang des letzten Schnellspeicherns oder Schnellladens wie in `Outcome`; 0: nichts Neues.
    quick: AtomicU8,
    /// Breite des Bilds im Einsatz bei 480 Zeilen, passend zum Fenster.
    width: AtomicU32,
}

impl Shared {
    pub fn new(volume: u32) -> Shared {
        Shared { picture: Mutex::default(), ready: Condvar::new(), weapons: Mutex::default(), catalog: Mutex::default(), inputs: Mutex::default(), running: AtomicBool::new(false), stop: AtomicBool::new(false), paused: AtomicBool::new(false), volume: Arc::new(AtomicU32::new(volume)), rate: AtomicU32::new(60), large: AtomicBool::new(false), engine: AtomicBool::new(false), hints: AtomicBool::new(false), place: AtomicU8::new(0), graphics: AtomicBool::new(false), quick: AtomicU8::new(0), width: AtomicU32::new(640) }
    }
    pub fn volume(&self, v: u32) { self.volume.store(v, Relaxed) }
    /// Bildrate, Auflösung und Grafik-Engine; gilt sofort, auch im laufenden Einsatz.
    pub fn quality(&self, s: &Settings) { self.rate.store(s.frames, Relaxed); self.large.store(s.double, Relaxed); self.engine.store(s.engine, Relaxed); self.hints.store(s.hints, Relaxed) }
    fn style(&self) -> Style { if self.engine.load(Relaxed) { Style::Engine } else if self.large.load(Relaxed) { Style::Double } else { Style::Usual } }
    pub fn show(&self, shot: Shot) {
        let mut p = self.picture.lock().unwrap();
        p.number = p.number.wrapping_add(1).max(1);
        p.shot = shot;
        self.ready.notify_all();
    }
    pub fn pause(&self, on: bool) { self.paused.store(on, Relaxed) }
    pub fn stop(&self) { self.stop.store(true, Relaxed) }
    pub fn input(&self, events: Vec<Event>) {
        if !self.running.load(Relaxed) { return; }
        self.inputs.lock().unwrap().extend(events.into_iter().map(|e| match e {
            Event::Key(code, down) => Input::Key { code, down },
            Event::Place(x, y) => Input::Place { x, y },
            Event::Button(button, down) => Input::Button { button, down },
            Event::Zoom(factor) => Input::Zoom(factor),
            Event::Command(c) => Input::Command(c),
            Event::Cheat(c) => Input::Cheat(c),
            Event::Desk(a) => Input::Desk(a),
            Event::Quick(save) => Input::Quick { save },
        }));
    }
    pub fn playing(&self) -> bool { self.running.load(Relaxed) }
    pub fn weapons(&self) -> Vec<Weapon> { self.weapons.lock().unwrap().clone() }
    pub fn catalog(&self) -> Catalog { self.catalog.lock().unwrap().clone() }
    /// Wartet kurz auf ein Bild nach `after`; im Einsatz soll es `width` breit sein. Antwort: Nummer (4 Bytes), Breite und Höhe (je 2), Palette
    /// (256 mal RGB), Bildpunkte oder bei Höhe 0 eine Zeichnung (256 leuchtende Farben; Anzahl neuer Stücke, je Seite, X, Y, 0, Breite und Höhe zu 2 Bytes, Punkte; Länge und Ecken), die Hinweise aus `hint::pack`, ein Byte (1: es folgt eine neue Anzeige; 2: im Einsatz, 4: sein Ausgang steht fest, 8: in den Menüs, 16: Grafikeinstellungen zeigen, darüber mal 32: `Outcome`), dann neue Symbole für die Menüs (Anzahl, je Kennung, Breite und Höhe zu 4 Bytes,
    /// Farben, Maske) und, wenn wir etwas selbst zeichnen, `pack`; leer, wenn nichts Neues kam.
    pub fn frame(&self, after: u32, width: u32) -> Vec<u8> {
        self.width.store(width, Relaxed);
        let p = self.picture.lock().unwrap();
        let (mut p, _) = self.ready.wait_timeout_while(p, Duration::from_millis(500), |p| (p.number == after || p.shot.width == 0) && !p.over).unwrap();
        if p.number == after || p.shot.width == 0 { return vec![]; }
        let mut out = Vec::with_capacity(8 + 768 + p.shot.pixels.len() + p.shot.view.len());
        out.extend(p.number.to_le_bytes());
        out.extend(p.shot.width.to_le_bytes());
        // Höhe 0: Statt der Bildpunkte kommt eine Zeichnung
        out.extend(if p.shot.drawing.is_some() { 0 } else { p.shot.height }.to_le_bytes());
        out.extend(&p.shot.palette);
        out.extend(&p.shot.pixels);
        if let Some(d) = &p.shot.drawing {
            out.extend(&d.glowing);
            let news = d.store.news();
            out.extend((news.len() as u32).to_le_bytes());
            for n in &news {
                out.extend([n.page, n.x, n.y, 0]);
                for v in [n.width, n.height] { out.extend(v.to_le_bytes()); }
                out.extend(&n.pixels);
            }
            out.extend((d.vertices.len() as u32).to_le_bytes());
            out.extend(&d.vertices);
            // Der Raum dazu und, wenn sie neu sind, die Häuser
            let houses = d.store.houses();
            for part in [Some(&d.space), houses.as_ref()] {
                out.extend(part.map_or(u32::MAX, |p| p.len() as u32).to_le_bytes());
                if let Some(p) = part { out.extend(p); }
            }
        }
        out.extend(&p.shot.hints);
        // Zwischenbilder teilen sich die Anzeige; sie zu wiederholen kostet nur Zeit
        let fresh = !p.seen.as_ref().is_some_and(|s| Arc::ptr_eq(s, &p.shot.view));
        p.seen = Some(p.shot.view.clone());
        out.push(fresh as u8 | self.place.load(Relaxed) | if self.graphics.swap(false, Relaxed) { 16 } else { 0 } | self.quick.swap(0, Relaxed) << 5);
        let sprites = std::mem::take(&mut p.sprites);
        out.extend((sprites.len() as u32).to_le_bytes());
        for (id, s) in &sprites {
            for v in [*id, s.width as u32, s.height as u32] { out.extend(v.to_le_bytes()); }
            out.extend(&s.pixels);
            out.extend(&s.mask);
        }
        if fresh { out.extend(&*p.shot.view); }
        out
    }
}

/// Länge (4 Bytes) und JSON, dann Farben und Maske aller Bildstücke.
fn pack(h: &View) -> Vec<u8> {
    let json = serde_json::to_vec(h).unwrap_or_default();
    let mut out = (json.len() as u32).to_le_bytes().to_vec();
    out.extend(json);
    for p in h.patches() { out.extend(&p.pixels); out.extend(&p.mask); }
    out
}

struct Window { shared: Arc<Shared>, view: Arc<Vec<u8>>, stage: Option<Stage>, scene: Option<Scene>, paused: bool, sound: Sound, log: Option<File>, start: Instant }

impl Host for Window {
    fn frame(&mut self, width: usize, height: usize, pixels: &[u8], palette: &[u8; 768]) {
        let shot = Shot { width: width as u16, height: height as u16, pixels: pixels.to_vec(), palette: palette.to_vec(), view: self.view.clone(), drawing: None, hints: vec![0] };
        match (&mut self.stage, self.scene.take()) {
            (Some(stage), Some(scene)) => {
                let from = self.start + Duration::from_secs_f64(scene.from / 1000.0);
                if stage.play(scene, shot.clone(), from, self.shared.rate.load(Relaxed), self.shared.style(), self.shared.hints.load(Relaxed)) { return; }
            }
            (Some(stage), None) => {
                stage.clear();
                // Hinter dem Pausenmenü bleibt das letzte gemalte Bild stehen, auch in doppelter Auflösung
                let last = self.paused.then(|| self.shared.picture.lock().unwrap().shot.clone()).filter(|l| l.width > 0);
                if let Some(last) = last { return self.shared.show(Shot { view: shot.view, ..last }); }
            }
            _ => {}
        }
        self.shared.show(shot);
    }
    fn place(&mut self, p: Place) { self.shared.place.store(match p { Place::Film => 0, Place::Menu => 8, Place::Mission => 2, Place::Decided => 6 }, Relaxed) }
    fn graphics(&mut self) { self.shared.graphics.store(true, Relaxed) }
    fn quick(&mut self, o: Outcome) { self.shared.quick.store(o as u8, Relaxed) }
    fn scene(&mut self, s: Scene) { self.scene = Some(s) }
    fn width(&mut self) -> Option<u32> { self.shared.engine.load(Relaxed).then(|| self.shared.width.load(Relaxed)) }
    fn late(&mut self, ms: u64) -> bool { self.start.elapsed().as_millis() as u64 >= ms }
    fn view(&mut self, v: Option<&View>, sprites: Vec<(u32, Patch)>) {
        self.paused = v.is_some_and(|v| v.pause.is_some());
        self.view = Arc::new(v.map(pack).unwrap_or_default());
        self.shared.picture.lock().unwrap().sprites.extend(sprites);
    }
    fn weapons(&mut self, all: Vec<Weapon>) { *self.shared.weapons.lock().unwrap() = all }
    fn catalog(&mut self, c: Catalog) { *self.shared.catalog.lock().unwrap() = c }
    fn audio(&mut self, samples: &[i16]) { self.sound.push(samples) }
    fn input(&mut self) -> Vec<Input> { std::mem::take(&mut self.shared.inputs.lock().unwrap()) }
    fn tick(&mut self, ms: u64) -> bool {
        while self.shared.paused.load(Relaxed) && !self.shared.stop.load(Relaxed) { std::thread::sleep(Duration::from_millis(20)) }
        let (due, now) = (Duration::from_millis(ms), self.start.elapsed());
        if due > now + Duration::from_millis(2) { std::thread::sleep(due - now) }
        // Nach einer Pause oder auf einem zu langsamen Rechner nicht aufholen, sondern weitermachen
        else if now > due + Duration::from_millis(100) { self.start += now - due }
        !self.shared.stop.load(Relaxed)
    }
    fn log(&mut self, text: &str) { if let Some(f) = &mut self.log { let _ = writeln!(f, "{}", text.trim_end()); } }
}

pub fn play(settings: &Settings, data: &Path, shared: Arc<Shared>) -> Result<(), String> {
    if shared.running.swap(true, Relaxed) { return Err(tr("Das Spiel läuft schon.").into()); }
    *shared.picture.lock().unwrap() = Picture::default();
    shared.weapons.lock().unwrap().clear();
    shared.inputs.lock().unwrap().clear();
    shared.paused.store(false, Relaxed);
    shared.stop.store(false, Relaxed);
    shared.place.store(0, Relaxed);
    shared.graphics.store(false, Relaxed);
    shared.quick.store(0, Relaxed);
    shared.quality(settings);
    let s = (settings.clone(), data.to_path_buf(), shared.clone());
    let end = std::thread::Builder::new().name("Spiel".into()).stack_size(8 << 20).spawn(move || run(&s.0, &s.1, s.2)).map_err(|e| e.to_string())?.join();
    shared.picture.lock().unwrap().over = true;
    shared.ready.notify_all();
    shared.running.store(false, Relaxed);
    end.unwrap_or_else(|_| Err(tr("Das Spiel wurde unerwartet beendet. Näheres steht in").into()))
}

fn run(settings: &Settings, data: &Path, shared: Arc<Shared>) -> Result<(), String> {
    let folder = Path::new(&settings.folder);
    let over = data.join(SAVES);
    std::fs::create_dir_all(&over).map_err(|e| e.to_string())?;
    let journal = data.join(LOG);
    let host = Window { sound: Sound::open(shared.volume.clone()), log: File::create(&journal).ok(), start: Instant::now(), view: Arc::default(), scene: None, paused: false, stage: settings.modern_hud.then(|| Stage::new(shared.clone())), shared };
    let disc = find::disc(folder).and_then(|p| Disc::open(&p).ok());
    let mut m = Machine::new(folder, &over, disc, "/w /g", Box::new(host))?;
    m.fps = settings.fps;
    m.scenes = settings.modern_hud;
    // Der nachgebildete PC darf rechnen, so schnell es geht; an der Uhr hält ihn `late`
    m.speed = 2_000_000;
    m.hud = settings.modern_hud.then(Default::default);
    m.own_menus = settings.modern_menus;
    m.quick.file = Some(data.join(QUICK));
    m.drives.language = match settings.game_language.as_str() { "" => if lang::code() == "de" { "GER" } else { "ENG" }.into(), l => l.into() };
    if !m.drives.languages().contains(&m.drives.language.as_str()) { m.drives.language.clear() }
    match m.run() {
        Ok(_) => Ok(()),
        Err(e) => { m.host.log(&e); Err(format!("{} {}", tr("Das Spiel wurde unerwartet beendet. Näheres steht in"), journal.display())) }
    }
}
