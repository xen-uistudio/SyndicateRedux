// SPDX-FileCopyrightText: 2026 Patrick Pohl
// SPDX-License-Identifier: GPL-3.0-only
//! Der Rechner um die CPU herum: DOS, DPMI, BIOS, VESA, Tastatur, Maus, Uhr und CD. Alles, was das
//! Spiel davon benutzt, und nicht mehr.

use crate::{ail::Ail, beacon, chase, cheat, cpu::*, crowd, desk, files::*, game, goal, hud, le, menu, paint::{Poses, Scene}, radar, space::Camera, view::{self, View}, zoom};
use std::{collections::{BTreeMap, HashSet, VecDeque}, io::SeekFrom, path::Path};

mod snapshot;
pub use snapshot::{Outcome, Quick};

pub const FLAT_CS: u16 = 0x08;
pub const FLAT_DS: u16 = 0x10;
const PSP: u16 = 0x18;
const ENV: u16 = 0x20;
/// Erster freier Selektor für das Spiel.
const FIRST_SELECTOR: u32 = 0x100;

pub const MEMORY: usize = 64 << 20;
const SHIFT: u32 = 0x400000;
const STUBS: u32 = 0x1000; // je Interrupt 8 Byte, dahinter die Rückkehrstelle
pub const BACK: u32 = STUBS + 0x800;
const PSP_AT: u32 = 0x2000;
const ENV_AT: u32 = 0x2200;
/// Bereich am Ende des Speichers für Strukturen, die wir dem Spiel geben
const OWN: u32 = 0x100000;
const DOS_AT: u32 = 0x10000; // Speicher unter 640 KB, den das Spiel über DPMI holt
const DOS_END: u32 = 0x9f000;
const HEAP: u32 = 0x800000;
const WINDOW: u32 = 0xa0000;

const HOOK_INT: u16 = 0x100;
const HOOK_BACK: u16 = 0xffff;
pub const HOOK_AIL: u16 = 0x200;
const HOOK_GAME: u16 = 0x400;
/// Das Spiel zeigt ein fertiges Bild, im Menü oder im Einsatz.
const SWAP: u16 = 0x80;
const REPORT: u16 = 0x81;
const PANEL: u16 = 0x82;
const PANEL_END: u16 = 0x83;
const LIST: u16 = 0x84;
const LIST_ITEM: u16 = 0x85;
const LIST_PAINTED: u16 = 0x86;
const LIST_END: u16 = 0x87;
const SPRITE: u16 = 0x88;
const SPRITE_COLOUR: u16 = 0x89;
const PAUSE: u16 = 0x8a;
const PAUSE_END: u16 = 0x8b;
const RESULT: u16 = 0x8c;
const PAGE: u16 = 0x9a;
const SOUND: u16 = 0x9b;
const POINTED: u16 = 0x9f;
const PERSUADED: u16 = 0x9c;
const UNDER_POINTER: u16 = 0x9d;
const COPIES: u16 = 0x9e;
const COMMANDS: u16 = 0x8d;
const MOVIE: u16 = 0x8e;
const POINTER: u16 = 0x8f;
const ZOOM: u16 = 0x90;
const SIZES: u16 = 0x91;
const VIDEO: u16 = 0x92;
const PERSUADE: u16 = 0x93;
const MAP_OUTLINE: u16 = 0x94;
const MAP_REPAIR: u16 = 0x95;
const GOAL: u16 = 0x96;
const GOAL_NEAREST: u16 = 0x97;
const SCENE: u16 = 0x98;
const SCENE_END: u16 = 0xa0;
const BLANK: u16 = 0x99;
/// Was nur Bildpunkte setzt. Zeichnet die Grafikkarte, kann sich das Spiel das sparen.
const PAINTERS: [u32; 7] = [game::TRIANGLE, game::TRIANGLE_SMOOTH, game::LINE, game::SPRITE_SIZED, game::FIGURE_SIZED, game::IMAGE, game::IMAGE_DOUBLE];
/// Tasten, mit denen das Spiel näher und weiter weg geht (Ende, Pos1), und wie weit je Spielschritt.
const ZOOM_KEYS: [(u32, f32); 2] = [(0x14f, 1.06), (0x147, 1.0 / 1.06)];
/// Unsere Menüs laufen mit 60 Bildern je Sekunde; solange die Laser zeichnen, rechnet das Spiel dafür je zwei Schritte.
const MENU_FPS: f64 = 60.0;
/// Befehle je Millisekunde des PCs, für den die Zeitgeber gelten.
const USUAL: u64 = 150_000;

/// Was für ein breiteres Bild umzustellen ist: vier Zeiger auf den Bildpuffer, dann fünfmal die Breite.
const SIZES_IN_USE: [u32; 9] = [game::WSCREEN, game::WINDOW_AT, game::VECTOR_SCREEN, game::SMOOTH_SCREEN, game::PHYSICAL, game::SCREEN, game::WINDOW_SIZE, game::VECTOR_SIZE, game::VECTOR_LINE];

pub enum Input {
    /// Tastencode der PC-Tastatur (Satz 1), bei erweiterten Tasten mit 0x100.
    Key { code: u16, down: bool },
    /// Bewegung in Bildpunkten des Spielbilds.
    Move { dx: f32, dy: f32 },
    /// Lage als Anteil des Bilds mit 640 mal 480; im breiten Bild auch links und rechts davon.
    Place { x: f32, y: f32 },
    Button { button: u8, down: bool },
    /// Mausrad: so viel mal größer wird das Bild im Einsatz.
    Zoom(f32),
    /// Knopf unserer Anzeige.
    Command(hud::Command),
    Cheat(cheat::Cheat),
    Desk(desk::Action),
    /// Den laufenden Einsatz schnell speichern, oder den zuletzt so gespeicherten laden.
    Quick { save: bool },
}

/// Film oder Start des Spiels, Menüs, laufender Einsatz oder einer, dessen Ausgang feststeht.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Place { Film, Menu, Mission, Decided }

pub trait Host {
    fn frame(&mut self, width: usize, height: usize, pixels: &[u8], palette: &[u8; 768]);
    /// Was zum folgenden Bild zu zeichnen ist, und Symbole, die in Menüs zum ersten Mal vorkommen.
    fn view(&mut self, _view: Option<&View>, _sprites: Vec<(u32, hud::Patch)>) {}
    /// Namen und Symbole der Waffen, einmal vor der ersten Anzeige.
    fn weapons(&mut self, _all: Vec<hud::Weapon>) {}
    /// Was in unseren Menüs während einer Kampagne gleich bleibt.
    fn catalog(&mut self, _c: desk::Catalog) {}
    /// 44100 Hz, stereo.
    fn audio(&mut self, samples: &[i16]);
    fn input(&mut self) -> Vec<Input>;
    /// Nach jeder Millisekunde der Spielzeit; hier bremst der Launcher auf echte Zeit. `false` beendet das Spiel.
    fn tick(&mut self, ms: u64) -> bool;
    /// Spielzeit ist abgelaufen, obwohl das Spiel noch rechnet; dann geht die Uhr weiter und der Ton reißt nicht ab.
    fn late(&mut self, _ms: u64) -> bool { false }
    /// Wo das Spiel gerade ist, vor jedem Bild.
    fn place(&mut self, _p: Place) {}
    /// Ein Spielschritt im Einsatz, für Zwischenbilder; das Bild des Spiels dazu folgt gleich danach mit `frame`.
    fn scene(&mut self, _s: Scene) {}
    /// Zeichnet die Grafikkarte den Einsatz: wie breit das Bild bei 480 Zeilen sein darf. Das Spiel selbst malt dann nicht.
    fn width(&mut self) -> Option<u32> { None }
    /// Im Menü wurde SYSTEM, VIDEO gewählt.
    fn graphics(&mut self) {}
    /// Was aus `Input::Quick` wurde.
    fn quick(&mut self, _o: Outcome) {}
    fn log(&mut self, text: &str);
}

#[derive(Clone, Copy, PartialEq)]
enum Mode { Text, Vga, Vesa(u16) }

#[derive(Default)]
struct Mouse { x: f32, y: f32, dx: f32, dy: f32, buttons: u16, range: [i32; 4], mask: u16, handler: (u32, u32), pending: u16, counts: [[u16; 3]; 2] }

/// Abspielen einer Tonspur der CD.
#[derive(Default)]
pub struct Music { pub file: Option<std::fs::File>, pub at: u32, pub end: u32, pub start: u32, pub playing: bool, pub paused: bool, pub volume: u8, left: Vec<i16> }

pub struct Machine {
    pub c: Cpu,
    pub host: Box<dyn Host>,
    pub drives: Drives,
    pub ail: Ail,
    pub cd: Music,
    /// Befehle je Millisekunde.
    pub speed: u32,
    /// Spielzeit in Millisekunden.
    pub ms: u64,
    pub exit: Option<Result<u8, String>>,
    pub trace: bool,
    handles: BTreeMap<u16, Handle>,
    /// Name der offenen Dateien, und ob zum Schreiben.
    opened: BTreeMap<u16, (String, bool)>,
    pub quick: Quick,
    vectors: Vec<(u16, u32)>,
    next_selector: u32,
    limits: BTreeMap<u32, u32>,
    /// Belegte Stücke unter 640 KB: Anfang -> (Größe, Selektor)
    dos_blocks: BTreeMap<u32, (u32, u32)>,
    /// Das Spiel nimmt sich beim Start alles; erst danach geben wir die ersten 32 KB her, die es für die CD braucht.
    dos_freed: bool,
    own: u32,
    blocks: BTreeMap<u32, u32>,
    dta: u32,
    found: VecDeque<Found>,
    mode: Mode,
    video: Vec<u8>,
    bank: u32,
    line: usize,
    start: usize,
    palette: [u8; 768],
    dac: usize,
    dac_read: usize,
    keys: VecDeque<u8>,
    typed: VecDeque<u16>,
    shift: u8,
    scan: u8,
    extended: bool,
    mouse: Mouse,
    pit: u32,
    pit_low: Option<u8>,
    pit_left: f64,
    depth: u32,
    seen: HashSet<String>,
    irq_in_service: bool,
    /// Uhrzeit beim Start; danach zählt die Spielzeit, damit sich jeder Lauf gleich verhält.
    pub started: u64,
    /// Bilder und zugleich Spielschritte je Sekunde.
    pub fps: u32,
    next_frame: f64,
    /// Meldet dem Launcher jeden Schritt im Einsatz, damit er Zwischenbilder malen kann.
    pub scenes: bool,
    decided: bool,
    /// Gedrückte Tasten und Knöpfe.
    held: HashSet<u32>,
    /// Im Pausenmenü; es zeigt seine Bilder auf dem Weg der Menüs.
    pausing: bool,
    /// Wo im letzten Bild alles stand.
    shown: Option<Poses>,
    /// Maßstab, den der Spieler gewählt hat; vorher richtet sich das Spiel nach der Waffe.
    zoom: Option<f32>,
    /// Breite des Bilds, in dem Maus und Szene gerade liegen; der Bildpuffer dafür; was beim Malen zurückzulegen ist.
    width: u32,
    canvas: u32,
    narrow: Option<[u32; 9]>,
    place: Option<(f32, f32)>,
    /// Menüs: wann der nächste Schritt nach der alten Uhr fällig ist, ob gerade einer ist und ob ein Laserschritt ungezeigt bleibt.
    menu_turn: f64,
    menu_due: bool,
    odd: bool,
    /// Anzeige im Einsatz: `Some`, wenn der Launcher sie selbst zeichnet.
    pub hud: Option<hud::State>,
    /// Menüs: Wir lesen sie immer mit; bei `own_menus` zeichnet der Launcher sie selbst.
    pub menu: menu::State,
    pub own_menus: bool,
    commands: VecDeque<hud::Command>,
    pub crowd: crowd::State,
    pub cheats: cheat::State,
    pub desk: desk::State,
    /// Platz des Befehls, den wir dem Spiel zuletzt gegeben haben.
    pub sent: Option<u32>,
    scratch: u32,
    /// Im Pausenmenü: das Bild darunter und die letzte Anzeige des Einsatzes.
    paused: Option<Vec<u8>>,
    last_hud: Option<hud::Hud>,
    shown_desk: Option<desk::Desk>,
    own_picture: bool,
    /// Das Spiel malt gerade eine Szene und war noch nicht bei der Anzeige.
    open_scene: bool,
    chase: chase::Chase,
    /// Die Kamerafahrt zum nächsten Bild ist schon gerechnet.
    chased: bool,
    /// Eine Szene ohne Anzeige liegt fertig in diesem Puffer.
    bare: Option<u32>,
    pub hits: BTreeMap<(u16, u32), u32>,
}

impl Machine {
    pub fn new(base: &Path, over: &Path, disc: Option<Disc>, args: &str, mut host: Box<dyn Host>) -> Result<Machine, String> {
        let drives = Drives::new(base, over, disc);
        let mut exe = vec![];
        let mut f = drives.open("C:\\SWARS\\MAIN.EXE", false).map_err(|_| "MAIN.EXE fehlt.".to_string())?;
        if let Handle::Disk(f) = &mut f { std::io::Read::read_to_end(f, &mut exe).map_err(|e| e.to_string())?; }
        let mut c = Cpu::new(MEMORY);
        let program = le::load(&exe, &mut c.mem, SHIFT)?;

        for (i, base) in [(PSP, PSP_AT), (ENV, ENV_AT)] { c.desc[i as usize >> 3] = base; }
        for n in 0..=255u32 { c.write(STUBS + n * 8, &[0x0f, 0x3f, n as u8, (HOOK_INT >> 8) as u8, 0xcf]); }
        c.write(BACK, &[0x0f, 0x3f, 0xff, 0xff]);
        c.write(PSP_AT, &[0xcd, 0x20]);
        c.wr16(PSP_AT + 0x2c, ENV);
        c.wr32(PSP_AT + 0x5c, HEAP);
        c.wr8(PSP_AT + 0x80, args.len() as u8 + 1);
        c.write(PSP_AT + 0x81, format!(" {args}\r").as_bytes());
        // damit wählt das Spiel ohne weitere Suche die Treiber, die ail.rs ersetzt
        c.write(ENV_AT, b"PATH=C:\\\0BLASTER=A220 I5 D1 H5 T6\0MDSOUND=SB16.DIG 220 5 1 5\0MDMUSIC=SBPRO2.MDI 220 0 0 0\0\0\x01\0C:\\SWARS\\MAIN.EXE\0");
        c.wr32(0x46c, 0x100000);
        c.fpu.reset();
        for s in 0..6 { c.load_seg(s, FLAT_DS as u32); }
        c.load_seg(CS, FLAT_CS as u32);
        c.load_seg(ES, PSP as u32);
        c.load_seg(FS, 0);
        c.load_seg(GS, 0);
        c.eip = program.entry;
        c.r[ESP] = program.stack;

        let code = &program.objects[0];
        for (i, w) in std::env::var("BREAKS").unwrap_or_default().split_whitespace().enumerate() { c.stop_at(u32::from_str_radix(w, 16).unwrap(), HOOK_GAME + i as u16); }
        c.stop_at(game::SWAP, HOOK_GAME + SWAP);
        c.stop_at(game::SWAP_MISSION, HOOK_GAME + SWAP);
        c.stop_at(game::SOUND, HOOK_GAME + SOUND);
        c.stop_at(game::PERSUADED, HOOK_GAME + PERSUADED);
        c.stop_at(game::COPIES, HOOK_GAME + COPIES);
        c.stop_at(game::UNDER_POINTER, HOOK_GAME + UNDER_POINTER);
        c.stop_at(game::REPORT, HOOK_GAME + REPORT);
        c.stop_at(game::PANEL, HOOK_GAME + PANEL);
        c.stop_at(game::PANEL_END, HOOK_GAME + PANEL_END);
        for (at, id) in [(game::LIST, LIST), (game::LIST_ITEM, LIST_ITEM), (game::LIST_PAINTED, LIST_PAINTED), (game::LIST_END, LIST_END), (game::SPRITE, SPRITE), (game::SPRITE_COLOUR, SPRITE_COLOUR), (game::PAUSE, PAUSE), (game::SCENE_END, SCENE_END), (game::PAUSE_END, PAUSE_END), (game::RESULT, RESULT), (game::COMMANDS, COMMANDS), (game::MOVIE, MOVIE), (game::POINTER_ON, POINTER), (game::POINTER_OFF, POINTER), (game::ZOOM, ZOOM), (game::SIZES_KNOWN, SIZES), (game::VIDEO, VIDEO), (game::PERSUADE, PERSUADE), (game::MAP_OUTLINE, MAP_OUTLINE), (game::MAP_REPAIR, MAP_REPAIR), (game::GOAL, GOAL), (game::GOAL_NEAREST, GOAL_NEAREST), (game::SCENE, SCENE), (game::POINTED, POINTED), (game::SYSTEM_PAGE, PAGE)] { c.stop_at(at, HOOK_GAME + id); }
        // Der zweite Zeichner braucht auch alles, was hier schon stand
        for i in 0..c.mem.len() >> 12 { if c.mem[i << 12..(i + 1) << 12].iter().any(|&b| b != 0) { c.dirty[i] = 1; } }
        let ail = Ail::attach(&mut c, code.base, code.size);
        host.log(&format!("MAIN.EXE geladen, Start {:x}, {} Funktionen der Tonbibliothek ersetzt", program.entry, ail.count()));
        let mut handles = BTreeMap::new();
        for h in 0..5 { handles.insert(h, Handle::Console); }
        Ok(Machine {
            c, host, drives, ail, handles, opened: BTreeMap::new(), quick: Quick::default(), cd: Music { volume: 255, ..Default::default() }, speed: 150_000, ms: 0, exit: None, trace: false,
            vectors: (0..256).map(|n| (FLAT_CS, STUBS + n * 8)).collect(), next_selector: FIRST_SELECTOR, limits: BTreeMap::new(),
            dos_blocks: BTreeMap::new(), dos_freed: false, own: 0, blocks: BTreeMap::new(), dta: PSP_AT + 0x80, found: VecDeque::new(),
            mode: Mode::Text, video: vec![0; 1 << 20], bank: 0, line: 320, start: 0, palette: [0; 768], dac: 0, dac_read: 0,
            keys: VecDeque::new(), typed: VecDeque::new(), shift: 0, scan: 0, extended: false,
            mouse: Mouse { range: [0, 639, 0, 199], x: 320.0, y: 100.0, ..Default::default() },
            pit: 65536, pit_low: None, pit_left: 0.0, depth: 0, seen: HashSet::new(), irq_in_service: false, started: seconds(), fps: 16, next_frame: 0.0, scenes: false, decided: false, held: HashSet::new(), pausing: false, shown: None, zoom: None, width: zoom::NARROW, canvas: 0, narrow: None, place: None, menu_turn: 0.0, menu_due: true, odd: false, hud: None, menu: Default::default(), own_menus: false, commands: VecDeque::new(), crowd: Default::default(), cheats: Default::default(), desk: Default::default(), sent: None, scratch: 0, paused: None, last_hud: None, shown_desk: None, own_picture: false, open_scene: false, chase: Default::default(), chased: false, bare: None, hits: BTreeMap::new(),
        })
    }

    pub fn note(&mut self, text: String) { if self.seen.insert(text.clone()) { self.host.log(&text); } }
    fn say(&mut self, text: impl FnOnce(&Machine) -> String) { if self.trace { let t = text(self); self.host.log(&t); } }

    /// Läuft bis zum Ende des Spiels.
    pub fn run(&mut self) -> Result<u8, String> {
        while self.exit.is_none() { self.millisecond(); }
        self.exit.clone().unwrap()
    }

    fn millisecond(&mut self) {
        if self.quick.load { self.quickload(); }
        let end = self.c.count + self.speed as u64;
        while self.c.count < end && self.exit.is_none() {
            let left = end.saturating_sub(self.c.count).min(50_000) as u32;
            let t = self.c.run(left);
            self.handle(t);
            if self.host.late(self.ms + 1) { break; }
        }
        self.ms += 1;
        self.events();
    }

    /// Ruft Code des Spiels wie aus einem Interrupt heraus; alle Register bleiben erhalten.
    pub fn call(&mut self, at: u32, far: bool, args: &[u32], regs: &[(usize, u32)]) {
        if self.depth > 3 || self.exit.is_some() { return; }
        let c = &mut self.c;
        let (r, eip, flags, sel, base, fpu) = (c.r, c.eip, c.flags(), c.sel, c.base, c.fpu.clone());
        for &a in args.iter().rev() { c.push(a); }
        if far { c.push(FLAT_CS as u32); }
        c.push(BACK);
        for &(i, v) in regs { c.r[i] = v; }
        for s in [DS, ES] { c.load_seg(s, FLAT_DS as u32); }
        c.load_seg(CS, FLAT_CS as u32);
        c.if_ = false;
        c.df = false;
        c.eip = at;
        self.depth += 1;
        let limit = self.c.count + 200_000_000;
        loop {
            let t = self.c.run(1_000_000);
            if t == Trap::Hook(HOOK_BACK) || self.exit.is_some() { break; }
            self.handle(t);
            if self.c.count > limit { self.fail(format!("Eine Unterbrechung bei {at:x} endet nicht")); }
        }
        self.depth -= 1;
        let c = &mut self.c;
        (c.r, c.eip, c.sel, c.base, c.fpu) = (r, eip, sel, base, fpu);
        c.set_flags(flags);
    }

    pub fn fail(&mut self, text: String) {
        let c = &mut self.c;
        let r = c.r;
        let stack: Vec<String> = (0..160).map(|i| c.rd32(r[ESP].wrapping_add(4 * i))).filter(|v| (0x410000..0x53d030).contains(v)).map(|v| format!("{v:x}")).collect();
        c.trap = None;
        self.exit = Some(Err(format!("{text}\nEIP {:x} EAX {:x} EBX {:x} ECX {:x} EDX {:x} ESI {:x} EDI {:x} EBP {:x} ESP {:x}\nStapel: {}", self.c.eip, r[EAX], r[EBX], r[ECX], r[EDX], r[ESI], r[EDI], r[EBP], r[ESP], stack.join(" "))));
    }

    fn handle(&mut self, t: Trap) {
        match t {
            Trap::Budget => {}
            Trap::Int(n) => self.interrupt(n),
            Trap::Hook(h) if h >> 8 == HOOK_INT >> 8 => self.service(h as u8),
            Trap::Hook(h) if h >= HOOK_GAME && h != HOOK_BACK => { let at = self.c.eip; self.stopped(h - HOOK_GAME); if self.c.eip == at { let t = self.c.pass(); self.handle(t) } }
            Trap::Hook(h) if h >= HOOK_AIL && h != HOOK_BACK => Ail::exec(self, h - HOOK_AIL),
            Trap::In { port, size } => { let v = self.port_in(port, size); let c = &mut self.c; match size { 1 => c.r[EAX] = c.r[EAX] & !0xff | v & 0xff, 2 => c.r[EAX] = c.r[EAX] & !0xffff | v & 0xffff, _ => c.r[EAX] = v } }
            Trap::Out { port, size, value } => self.port_out(port, size, value),
            Trap::Halt => self.c.count += 10_000,
            Trap::Divide if self.vectors[0].1 != STUBS => self.jump_vector(0),
            Trap::Hook(h) => self.fail(format!("Unbekannte Stelle {h:x}")),
            t => self.fail(format!("Das Spiel ist abgestürzt: {t:x?}")),
        }
    }

    fn stopped(&mut self, id: u16) {
        if id == SWAP { self.swap(); return; }
        // Filme in den Menüs behalten ihr Tempo: dazwischen steht das Bild
        if id == MOVIE { if !self.menu_due { self.leave(0); } return; }
        if id == VIDEO {
            // Ab hier gilt wieder der Bildspeicher; Anzeige und Menü verschwinden, bis das Spiel sie neu zeichnet
            (self.own_picture, self.last_hud, self.menu.drawn, self.shown, self.bare) = (false, None, None, None, None);
            if let Some(h) = &mut self.hud { h.drawn = None; }
            self.host.place(Place::Film);
            self.host.view(None, vec![]);
            return;
        }
        if id == SIZES { zoom::make_room(&mut self.c); if self.own_menus { view::no_detail(&mut self.c); } return; }
        if id == ZOOM {
            // Nur in hoher Auflösung; in der niedrigen bleibt alles beim Alten
            if self.c.rd32(game::SCREEN) != 640 { return; }
            for (code, factor) in ZOOM_KEYS { if self.held.contains(&code) { self.zoom = Some(zoom::turn(&self.c, self.zoom, factor, self.width)); } }
            let Some(target) = self.zoom else { return };
            zoom::approach(&mut self.c, target);
            let scale = self.c.rd16(game::SCALE) as u32;
            zoom::cover(&mut self.c, scale, self.width);
            self.leave(0);
            return;
        }
        if id == BLANK { self.leave(0); return; }
        if id == SCENE_END {
            // Bei einer Kamerafahrt zeichnet das Spiel keine Anzeige; fertig ist die Szene trotzdem
            if std::mem::take(&mut self.open_scene) && self.hud.is_some() { self.painted(); self.bare = hud::screen(&mut self.c).map(|s| s.0); }
            return;
        }
        if id == SCENE {
            if self.hud.is_some() && !std::mem::take(&mut self.chased) { self.chase.step(&mut self.c); }
            self.widen();
            self.open_scene = true;
            // Ist das Spiel beschäftigt, merkt es sich eine Bewegung für später; kommt gleich die nächste, schießt der Zeiger
            // über das Ziel hinaus. Darum rücken wir ihn vor jedem Bild zurecht
            self.point();
            return;
        }
        if id == POINTED {
            // Während das Spiel ins breite Bild malt, steht dort dessen Breite
            if self.narrow.is_none() && self.c.rd32(game::SCREEN) != 640 { return; }
            let [x, y] = [0, 4].map(|k| self.c.rd32(game::MOUSE + k) as i32);
            if let Some(at) = Camera::read(&self.c).ground(&self.c, x, y) { for (a, v) in game::POINTED_AT.into_iter().zip(at) { self.c.wr32(a, v as u32); } }
            return;
        }
        if id == POINTER { if self.own_picture { self.leave(1); } return; }
        if id == SOUND {
            // Unter unseren Menüs laufen die des Originals ungesehen weiter; was deren Laser, Zeiger und Knöpfe dazu an Tönen
            // spielen, passt zu nichts. Allein die Weltkarte klickt in jedem Bild
            let r = self.c.r;
            let from = self.c.rd32(r[ESP]);
            if self.own_menus && self.desk.open() && from != BACK && matches!(r[EDX] as u16, 110..=112 | 114 | 123..=134) { self.c.r[ESP] += 16; self.c.eip = from; }
            return;
        }
        if id == PERSUADED { if self.hud.is_some() && crowd::turn(self) { self.c.eip = game::PERSUADED + 5; } return; }
        if id == COPIES { if self.hud.is_some() && crowd::keeps(self) { self.c.eip = game::COPIES + 5; } return; }
        if id == UNDER_POINTER {
            // Wer schießt, soll seine eigenen Leute nicht als Ziel haben
            if self.hud.is_some() && self.crowd.open && !self.held.contains(&0x1001) && crowd::clickable(&mut self.c) { self.c.eip = game::UNDER_POINTER + 6; }
            return;
        }
        if id == PERSUADE { if self.cheats.persuade { cheat::persuade(&mut self.c); } return; }
        if id == PAGE { if self.c.r[EBX] & 0xff == game::SYSTEM_VIDEO { self.host.graphics(); } return; }
        if id == GOAL { goal::check(&mut self.c); return; }
        if id == GOAL_NEAREST { goal::nearest(&mut self.c); return; }
        if id == MAP_OUTLINE { if let Some(h) = &mut self.hud { h.map.outline(&self.c); } return; }
        if id == MAP_REPAIR { let r = self.c.r; if let Some(h) = &mut self.hud { h.map.clear(r[EAX] as i32, r[EDX] as i32, r[EBX] as i32, r[ECX] as i32); } return; }
        if id == PANEL { self.open_scene = false; self.painted(); if let Some(h) = &mut self.hud { h.begin(&mut self.c) } return; }
        if id == PANEL_END {
            let Some(h) = &mut self.hud else { return };
            h.end(&mut self.c);
            if let Some(d) = &mut h.drawn { d.crowd = self.crowd.read(&mut self.c); d.crowd_open = self.crowd.open; }
            if let Some(map) = h.map.news(&self.c) { self.menu.sprites.push((radar::MAP, map)); }
            if !std::mem::replace(&mut h.told, true) {
                let mut texts = vec![0; 4096];
                let n = self.drives.open("data/text.dat", false).ok().and_then(|mut f| f.read(&mut texts).ok()).unwrap_or(0);
                self.host.weapons(hud::weapons(&mut self.c, &texts[..n]));
            }
            return;
        }
        if (LIST..=SPRITE_COLOUR).contains(&id) {
            let (m, c) = (&mut self.menu, &mut self.c);
            match id {
                LIST => m.begin(c),
                LIST_ITEM => { let at = c.r[EBP]; if self.own_menus && view::is_detail(c, at, &mut m.detail) { c.eip = game::LIST_NEXT; return; } m.item(c, at); if self.own_menus && c.rd8(at + 0x17) == 6 { c.eip = game::LIST_NEXT; } } // Laser malen wir selbst
                LIST_PAINTED => m.painted(c),
                LIST_END => m.end(c),
                _ => m.glyph(c, id == SPRITE_COLOUR),
            }
            return;
        }
        if id == RESULT { self.decided = true; if let Some(h) = &mut self.hud { h.result(&mut self.c) } return; }
        if id == COMMANDS {
            self.cheats.before(&mut self.c);
            // Strg rechts löst im Original die Kamera von den Agenten. Das merkt sich das Spiel bis in den Spielstand, und in jedem
            // weiteren Einsatz bleibt sie am Anfang irgendwo stehen. Mit unserer Anzeige wählt Strg Überzeugte aus
            if self.hud.is_some() || self.c.rd32(game::TURN) <= 2 {
                let player = game::PLAYERS + self.c.rd8(game::LOCAL_PLAYER) as u32 * game::PLAYER_SIZE;
                for a in game::FREE_CAMERA { self.c.wr32(player + a, 0); }
            }
            // Nach dem Medipack räumt das Spiel den Platz nicht selbst frei und nähme im nächsten Bild gleich noch eines
            // Auch die Nummer der Person muss weg: Das Spiel lässt sonst jeden Zug ihren Abzug los
            if let Some(at) = self.sent.take() { self.c.wr32(at, 0); }
            if self.hud.is_some() { let more = [0x1d, 0x11d].iter().any(|k| self.held.contains(k)); crowd::redirect(self, more); }
            if let Some(&command) = self.commands.front() { if hud::command(self, command) { self.commands.pop_front(); } }
            return;
        }
        if id == PAUSE {
            self.pausing = true;
            self.resize(zoom::NARROW);
            let c = &mut self.c;
            if self.own_menus && c.rd32(game::SCREEN) == 640 && c.rd32(game::SCREEN + 4) == 480 { let at = c.rd32(game::WSCREEN); self.paused = Some(c.slice(at, 640 * 480).to_vec()); }
            return;
        }
        if id == PAUSE_END { self.pausing = false; self.paused = None; return; }
        if id == REPORT { let t = self.c.text(self.c.r[EAX]); self.note(format!("Ton: {t}")); return; }
        let ret = self.c.rd32(self.c.r[ESP]);
        *self.hits.entry((id, ret)).or_insert(0u32) += 1;
    }

    /// Was wir selbst zeichnen, geht getrennt an die Oberfläche; das Bild kommt dann aus dem Puffer des Spiels,
    /// bevor Zeiger, Anzeige oder Menü darin sind.
    fn present(&mut self) {
        let (menu, hud) = (self.menu.drawn.take().filter(|_| self.own_menus), self.hud.as_mut().and_then(|h| { let result = std::mem::take(&mut h.result); h.drawn.take().map(|d| hud::Hud { result, ..d }) }));
        let bare = self.bare.take();
        let desk = if menu.is_some() { self.shown_desk.take() } else { None };
        let c = &mut self.c;
        let mut view = View { pointer: view::pointer(c), stock: cheat::stock(c), ..Default::default() };
        let pixels: &[u8] = if let Some(p) = &self.paused {
            view.pause = Some(view::pause(c));
            view.hud = self.last_hud.clone();
            p
        } else if desk.is_some() { view.desk = desk; &self.menu.base }
        else if menu.is_some() { view.menu = menu; &self.menu.base }
        else if let Some(h) = hud { let at = h.at; self.last_hud = Some(h.clone()); view.hud = Some(h); c.slice(at, 640 * 480) }
        else if let Some(at) = bare { self.last_hud = None; c.slice(at, 640 * 480) }
        else {
            self.last_hud = None;
            if std::mem::take(&mut self.own_picture) { self.host.view(None, vec![]); }
            return;
        };
        self.own_picture = true;
        self.host.view(Some(&view), std::mem::take(&mut self.menu.sprites));
        self.host.frame(640, 480, pixels, &self.palette);
    }

    /// Das Spiel ist mit einem Bild fertig.
    fn swap(&mut self) {
        let mission = self.c.eip == game::SWAP_MISSION;
        let decided = (mission || self.pausing) && std::mem::take(&mut self.decided);
        // Im Pausenmenü gilt es, sobald der Einsatz weiterläuft
        if self.quick.save && !mission && !self.pausing { self.quicksave(true); }
        if !mission { self.resize(zoom::NARROW); }
        self.host.place(if !mission && !self.pausing { Place::Menu } else if decided { Place::Decided } else { Place::Mission });
        if !self.cheats.once.is_empty() { let running = mission || self.pausing; cheat::run(self, running); }
        let menu = !mission && self.own_menus && self.menu.drawn.is_some();
        // Unsere Menüs: ausführen, was gewählt wurde, dann den neuen Stand lesen
        let open = menu && !self.pausing;
        if self.own_menus {
            let loop_ = self.c.rd32(self.c.r[ESP]) == game::MENU_SHOWN;
            desk::run(self, open && loop_);
            desk::one_music(self);
            if open && loop_ { desk::missions(self); }
            if open { self.shown_desk = desk::read(self, loop_); } else { desk::close(self); }
        }
        let step = 1000.0 / self.fps as f64;
        self.menu_due = true;
        let building = std::mem::take(&mut self.menu.building);
        if menu {
            self.odd = building && !self.odd;
            // Blinken und Filme hängen am Zähler der Schritte; der läuft weiter wie im Original
            if self.c.rd32(self.c.r[ESP]) == game::MENU_SHOWN {
                self.menu_due = self.ms as f64 >= self.menu_turn;
                if self.menu_due { self.menu_turn = (self.menu_turn + step).max(self.ms as f64); }
                else { let turn = self.c.rd32(game::TURN); self.c.wr32(game::TURN, turn.wrapping_sub(1)); }
            }
            if self.odd { self.menu.drawn = None; self.leave(1); return; }
        }
        let shown = self.shown.take();
        if let (true, true, Some(before)) = (mission && self.own_picture, self.paused.is_none(), shown) {
            // Das Spiel hat seinen nächsten Schritt schon getan. Zwischenbilder führen dorthin, also muss auch die Kamera dort
            // stehen, wo das nächste Bild sie zeigt
            if self.hud.is_some() && !std::mem::replace(&mut self.chased, true) { self.chase.step(&mut self.c); }
            let picked = crowd::chosen(self);
            let mut s = Scene::take(&mut self.c, before, picked, self.zoom, self.width, self.palette, self.next_frame.max(self.ms as f64), step);
            s.fresh = std::mem::take(&mut self.quick.fresh);
            self.host.scene(s);
        }
        self.present();
        // Solange etwas gedrückt ist, blättern Listen je Bild eine Zeile weiter; das soll nicht schneller werden
        let quick = menu || building;
        if quick && !building && !self.held.is_empty() {
            let end = self.ms as f64 + step;
            while (self.ms as f64) < end && !self.held.is_empty() && self.exit.is_none() { self.idle(); }
            self.next_frame = self.ms as f64;
        } else { self.pace(if quick { 1000.0 / MENU_FPS } else { step }); }
        // Was wir zeigen, braucht das Spiel nicht mehr in den Bildspeicher zu kopieren
        if self.own_picture {
            if mission { let (at, n) = (self.c.rd32(game::WSCREEN), self.c.rd32(game::SCREEN) * self.c.rd32(game::SCREEN + 4)); self.c.write(at, &vec![0; n as usize]); }
            self.leave(1);
        }
        if mission { self.quicksave(decided); }
    }
    /// Kehrt gleich aus der Funktion zurück, vor der wir stehen.
    fn leave(&mut self, result: u32) { let c = &mut self.c; c.eip = c.pop(); c.r[EAX] = result; }

    /// Lässt eine Millisekunde vergehen, ohne dass das Spiel rechnet.
    fn idle(&mut self) { self.ms += 1; self.c.count += USUAL; self.events(); }

    /// Das Original rechnet ein Bild nach dem anderen, so schnell der PC kann. Hier wartet es auf den
    /// nächsten Bildtakt; Ton, Uhr und Eingaben laufen dabei weiter.
    fn pace(&mut self, step: f64) {
        while (self.ms as f64) < self.next_frame && self.exit.is_none() { self.idle(); }
        self.next_frame = if self.ms as f64 > self.next_frame + step { self.ms as f64 + step } else { self.next_frame + step };
    }

    fn jump_vector(&mut self, n: u8) {
        let (sel, at) = self.vectors[n as usize];
        let c = &mut self.c;
        let (f, cs, ip) = (c.flags(), c.sel[CS] as u32, c.eip);
        c.push(f);
        c.push(cs);
        c.push(ip);
        c.load_seg(CS, sel as u32);
        c.eip = at;
        c.if_ = false;
    }
    fn interrupt(&mut self, n: u8) { if self.vectors[n as usize].1 != STUBS + n as u32 * 8 { self.jump_vector(n) } else { self.service(n) } }
    fn hooked(&self, n: u8) -> bool { self.vectors[n as usize].1 != STUBS + n as u32 * 8 }

    // ---- Zeitgeber, Eingaben, Bild und Ton ----

    fn events(&mut self) {
        // BIOS-Uhr mit 18,2 Hz und der eigene Zeitgeber des Spiels
        self.pit_left += 1193.182;
        while self.pit_left >= self.pit as f64 {
            self.pit_left -= self.pit as f64;
            if self.hooked(8) && self.c.if_ && !self.irq_in_service { self.irq(8) } else if self.pit == 65536 { self.clock() }
        }
        if self.pit != 65536 && self.ms % 55 == 0 && !self.hooked(8) { self.clock() }
        self.inputs();
        Ail::timers(self);
        if self.ms % 10 == 0 {
            let mut mix = [0i32; 882];
            self.ail.mix(&mut self.c, &mut mix);
            self.music(&mut mix);
            let out: Vec<i16> = mix.iter().map(|&v| v.clamp(-32768, 32767) as i16).collect();
            self.host.audio(&out);
            Ail::callbacks(self);
        }
        if self.ms % 16 == 0 && !self.own_picture { self.show(); }
        if !self.host.tick(self.ms) && self.exit.is_none() { self.exit = Some(Ok(0)); }
    }
    fn clock(&mut self) { let t = self.c.rd32(0x46c); self.c.wr32(0x46c, t.wrapping_add(1)); }
    fn irq(&mut self, n: u8) {
        self.irq_in_service = true;
        let (_, at) = self.vectors[n as usize];
        // wie ein echter Interrupt: Merker, CS und Rückkehr auf dem Stapel, Ende mit iretd
        let f = self.c.flags();
        self.call(at, true, &[f], &[]);
        self.irq_in_service = false;
    }

    fn hold(&mut self, what: u32, down: bool) { if down { self.held.insert(what); } else { self.held.remove(&what); } }
    fn inputs(&mut self) {
        for i in self.host.input() {
            match i {
                Input::Key { code, down } => {
                    self.hold(code as u32, down);
                    if code & 0x100 != 0 { self.keys.push_back(0xe0); }
                    self.keys.push_back(code as u8 | if down { 0 } else { 0x80 });
                }
                Input::Move { dx, dy } => { self.place = None; self.mouse.dx += dx; self.mouse.dy += dy; self.move_mouse(dx, dy); self.mouse.pending |= 1; }
                Input::Place { x, y } => { self.place = Some((x, y)); self.point(); }
                Input::Button { button, down } => {
                    self.hold(0x1000 + button as u32, down);
                    let b = button.min(2) as u16;
                    if down { self.mouse.buttons |= 1 << b } else { self.mouse.buttons &= !(1 << b) }
                    self.mouse.counts[!down as usize][b as usize] += 1;
                    self.mouse.pending |= 2 << (2 * b + !down as u16);
                    self.mouse_event(); // jeder Klick einzeln
                }
                Input::Zoom(factor) => if !self.pausing { self.zoom = Some(zoom::turn(&self.c, self.zoom, factor, self.width)); },
                Input::Command(c) => self.commands.push_back(c),
                Input::Cheat(c) => self.cheats.set(c),
                Input::Desk(a) => self.desk.actions.push(a),
                Input::Quick { save } => if save { self.quick.save = true } else { self.quick.load = true },
            }
        }
        if self.c.if_ && !self.irq_in_service {
            if let Some(k) = self.keys.pop_front() {
                self.scan = k;
                if self.hooked(9) { self.irq(9) } else { self.service(9) }
            }
        }
        self.mouse_event();
    }
    /// Bringt den Zeiger des Spiels an die Stelle, die `Input::Place` zuletzt genannt hat.
    fn point(&mut self) {
        let Some((x, y)) = self.place else { return };
        let old = (self.mouse.dx, self.mouse.dy);
        // Das Spiel zählt nur Bewegungen: genau so weit schieben, dass sein Zeiger dort ankommt.
        for (k, part) in [x, y].into_iter().enumerate() {
            let at = k as u32 * 4;
            let (now, size, ratio) = (self.c.rd32(game::MOUSE + at) as i32, self.c.rd32(game::SCREEN + at), self.c.rd32(game::MOUSE_RATIO + at));
            // Während das Spiel ins breite Bild malt, steht dort dessen Breite
            let size = if k == 0 && self.narrow.is_some() { zoom::NARROW } else { size };
            let (size, room) = (size.saturating_sub(1) as f32, if k == 0 { (self.width - zoom::NARROW) as f32 } else { 0.0 });
            let way = ((part * size + room / 2.0).clamp(0.0, size + room).round() as i32 - now) * ratio.clamp(1, 64) as i32;
            if k == 0 { self.mouse.dx += way as f32 } else { self.mouse.dy += way as f32 }
        }
        if old != (self.mouse.dx, self.mouse.dy) { self.mouse.pending |= 1; self.mouse_event(); }
    }
    /// Ab jetzt ist das Bild so breit; auch die Maus bewegt sich darin.
    fn resize(&mut self, width: u32) {
        if width == self.width { return; }
        self.width = width;
        self.c.wr32(game::MOUSE_WIDTH, width);
        self.c.wr32(game::EDGE, width - 4);
        self.point();
    }
    /// Vor dem Malen im Einsatz: Das Spiel malt in einen breiteren Puffer. Dabei stellt es auch fest, was unter der Maus liegt.
    fn widen(&mut self) {
        let wide = self.scenes && self.hud.is_some() && self.c.rd32(game::SCREEN) == zoom::NARROW && self.c.rd32(game::SCREEN + 4) == 480;
        let Some(width) = self.host.width().filter(|_| wide) else { self.resize(zoom::NARROW); return };
        let width = width.clamp(zoom::NARROW, zoom::WIDEST) & !1;
        self.resize(width);
        if self.canvas == 0 { self.canvas = self.allocate_zeroed(zoom::WIDEST * 480); }
        let c = &mut self.c;
        if let Some(target) = self.zoom { self.zoom = Some(target.max(zoom::far(width))); }
        let scale = c.rd16(game::SCALE) as u32;
        if width > zoom::NARROW { zoom::cover(c, scale, width); }
        for at in PAINTERS { c.stop_at(at, HOOK_GAME + BLANK); }
        self.narrow = Some(SIZES_IN_USE.map(|a| c.rd32(a)));
        for a in &SIZES_IN_USE[..4] { c.wr32(*a, self.canvas); }
        for a in &SIZES_IN_USE[4..9] { c.wr32(*a, width); }
    }
    /// Die Szene ist gemalt, die Anzeige noch nicht.
    fn painted(&mut self) {
        if self.hud.is_some() { crowd::rings(self); beacon::paint(&mut self.c, &self.palette, 0.0); }
        self.narrow();
        self.cheats.after(&mut self.c);
        if self.scenes { self.shown = Some(Poses::read(&self.c)); }
    }
    /// Danach gilt wieder das Bild des Spiels; es bekommt die Mitte.
    fn narrow(&mut self) {
        let Some(old) = self.narrow.take() else { return };
        for (a, v) in SIZES_IN_USE.into_iter().zip(old) { self.c.wr32(a, v); }
        for at in PAINTERS { self.c.go_on(at); }
        let left = (self.width - zoom::NARROW) / 2;
        for y in 0..480 {
            let row = self.c.slice(self.canvas + y * self.width + left, zoom::NARROW as usize).to_vec();
            self.c.write(old[0] + y * zoom::NARROW, &row);
        }
        let all = self.canvas as usize..(self.canvas + zoom::WIDEST * 480) as usize;
        self.c.mem[all.clone()].fill(0);
        // Die Zeichner brauchen diesen Puffer nicht
        self.c.dirty[all.start.div_ceil(4096)..all.end >> 12].fill(0);
    }
    fn move_mouse(&mut self, dx: f32, dy: f32) {
        let r = self.mouse.range;
        self.mouse.x = (self.mouse.x + dx).clamp(r[0] as f32, r[1].max(r[0]) as f32);
        self.mouse.y = (self.mouse.y + dy).clamp(r[2] as f32, r[3].max(r[2]) as f32);
    }
    fn mouse_event(&mut self) {
        let m = &mut self.mouse;
        let event = std::mem::take(&mut m.pending) & m.mask;
        if event == 0 || m.handler.1 == 0 { return; }
        let regs = [(EAX, event as u32), (EBX, m.buttons as u32), (ECX, m.x as u32), (EDX, m.y as u32), (ESI, m.dx as i32 as u32), (EDI, m.dy as i32 as u32)];
        let at = m.handler.1;
        self.call(at, true, &[], &regs);
    }

    fn size(&self) -> (usize, usize) { match self.mode { Mode::Text => (0, 0), Mode::Vga => (320, 200), Mode::Vesa(m) => vesa_size(m) } }
    fn show(&mut self) {
        let (w, h) = self.size();
        if w == 0 { return; }
        if self.mode == Mode::Vga { self.host.frame(w, h, &self.c.mem[WINDOW as usize..WINDOW as usize + w * h], &self.palette); return; }
        self.store_bank();
        let mut out = Vec::with_capacity(w * h);
        for y in 0..h { let a = (self.start + y * self.line).min(self.video.len() - w); out.extend_from_slice(&self.video[a..a + w]); }
        self.host.frame(w, h, &out, &self.palette);
    }
    fn store_bank(&mut self) {
        let b = self.bank as usize * 65536;
        if b + 65536 <= self.video.len() { self.video[b..b + 65536].copy_from_slice(&self.c.mem[WINDOW as usize..WINDOW as usize + 65536]); }
    }
    fn set_bank(&mut self, bank: u32) {
        if bank == self.bank { return; }
        self.store_bank();
        self.bank = bank;
        let b = bank as usize * 65536;
        if b + 65536 <= self.video.len() { let part = self.video[b..b + 65536].to_vec(); self.c.write(WINDOW, &part); }
    }
    fn set_mode(&mut self, m: Mode, clear: bool) {
        self.store_bank();
        self.mode = m;
        self.bank = 0;
        self.start = 0;
        self.line = self.size().0;
        if clear { self.video.fill(0); self.c.write(WINDOW, &[0; 65536]); }
        let (w, h) = self.size();
        self.host.log(&format!("Bild {w}x{h}"));
    }

    fn music(&mut self, mix: &mut [i32]) {
        use std::io::{Read, Seek};
        let cd = &mut self.cd;
        if !cd.playing || cd.paused { return; }
        while cd.left.len() < mix.len() && cd.at < cd.end {
            let mut s = [0u8; 2352];
            let Some(f) = &mut cd.file else { break };
            if f.seek(SeekFrom::Start(cd.at as u64 * 2352)).and_then(|_| f.read_exact(&mut s)).is_err() { cd.at = cd.end; break; }
            cd.left.extend(s.chunks(2).map(|b| i16::from_le_bytes([b[0], b[1]])));
            cd.at += 1;
        }
        let n = cd.left.len().min(mix.len());
        for (m, s) in mix.iter_mut().zip(cd.left.drain(..n)) { *m += s as i32 * cd.volume as i32 / 255 }
        if cd.at >= cd.end && cd.left.is_empty() { cd.playing = false; }
    }

    // ---- Anschlüsse ----

    fn port_in(&mut self, port: u16, _size: u8) -> u32 {
        match port {
            0x60 => self.scan as u32,
            0x61 => 0,
            0x64 => 0x14 | !self.keys.is_empty() as u32,
            0x40 => { let v = (self.c.count / 126) as u32; !v & 0xff }
            0x20 | 0x21 | 0xa0 | 0xa1 => 0,
            0x3c9 => { let v = self.palette[self.dac_read] >> 2; self.dac_read = (self.dac_read + 1) % 768; v as u32 }
            // Bildrücklauf 60-mal in der Sekunde
            0x3da => { let t = self.c.count * 1000 / USUAL % 16667; (if t < 1200 { 9 } else { (t % 32 < 6) as u32 }) as u32 }
            0x3c0..=0x3d5 => 0,
            _ => { self.note(format!("Anschluss {port:x} gelesen")); !0 }
        }
    }
    fn port_out(&mut self, port: u16, _size: u8, v: u32) {
        match port {
            0x20 | 0x21 | 0xa0 | 0xa1 | 0x61 | 0x42 => {}
            0x43 => self.pit_low = None,
            0x40 => match self.pit_low.take() {
                None => self.pit_low = Some(v as u8),
                Some(low) => { let n = low as u32 | (v & 0xff) << 8; self.pit = if n == 0 { 65536 } else { n }; let hz = 1193182 / self.pit; self.note(format!("Zeitgeber {hz} Hz")); }
            },
            0x3c7 => self.dac_read = (v as usize & 0xff) * 3,
            0x3c8 => self.dac = (v as usize & 0xff) * 3,
            0x3c9 => { let v = v as u8 & 63; self.palette[self.dac] = v << 2 | v >> 4; self.dac = (self.dac + 1) % 768; }
            0x3c0..=0x3d5 => {}
            _ => self.note(format!("Anschluss {port:x} geschrieben")),
        }
    }

    // ---- Dienste ----

    fn ax(&mut self, v: u16) { self.c.r[EAX] = self.c.r[EAX] & !0xffff | v as u32 }
    fn low(&mut self, reg: usize, v: u32) { self.c.r[reg] = self.c.r[reg] & !0xffff | v & 0xffff }

    fn service(&mut self, n: u8) {
        match n {
            0x08 => self.clock(),
            0x09 => self.bios_key(),
            0x10 => self.video_service(),
            0x16 => match self.c.r[EAX] >> 8 & 0xff {
                0 | 0x10 => match self.typed.pop_front() { Some(k) => self.ax(k), None => { self.c.eip -= 2; self.c.count += 1000; } },
                1 | 0x11 => match self.typed.front().copied() { Some(k) => { self.ax(k); self.zero(false) } None => self.zero(true) },
                2 | 0x12 => { let s = self.shift as u32; self.c.r[EAX] = self.c.r[EAX] & !0xff | s }
                _ => {}
            },
            0x1a => { let t = self.c.rd32(0x46c); self.low(ECX, t >> 16); self.low(EDX, t); }
            0x21 => self.dos(),
            0x2f => self.multiplex(),
            0x31 => self.dpmi(),
            0x33 => self.mouse_service(),
            0x11 => self.c.r[EAX] = 0x4021,
            0x12 => self.c.r[EAX] = 640,
            0x15 => self.c.cf = true,
            0x1b | 0x1c | 0x23 | 0x24 | 0x28 => {}
            _ => self.note(format!("Interrupt {n:x} mit AX {:x}", self.c.r[EAX])),
        }
    }
    fn zero(&mut self, z: bool) { let f = self.c.flags(); self.c.set_flags(if z { f | 0x44 } else { f & !0x40 }) }

    /// Tasten für Programme, die das BIOS fragen.
    fn bios_key(&mut self) {
        const PLAIN: &[u8] = b"\0\x1b1234567890-=\x08\tqwertyuiop[]\r\0asdfghjkl;'`\0\\zxcvbnm,./\0*\0 ";
        const SHIFT: &[u8] = b"\0\x1b!@#$%^&*()_+\x08\tQWERTYUIOP{}\r\0ASDFGHJKL:\"~\0|ZXCVBNM<>?\0*\0 ";
        let k = self.scan;
        if k == 0xe0 { self.extended = true; return; }
        let bit = match k & 0x7f { 0x36 => 1, 0x2a => 2, 0x1d => 4, 0x38 => 8, _ => 0 };
        if bit != 0 { if k & 0x80 == 0 { self.shift |= bit } else { self.shift &= !bit } } else if k & 0x80 == 0 {
            let table = if self.shift & 3 != 0 { SHIFT } else { PLAIN };
            let ch = if self.extended { 0 } else { table.get(k as usize).copied().unwrap_or(0) };
            if self.typed.len() < 16 { self.typed.push_back((k as u16) << 8 | ch as u16); }
        }
        self.extended = false;
    }

    fn video_service(&mut self) {
        let (ax, bx, cx, dx) = (self.c.r[EAX] as u16, self.c.r[EBX], self.c.r[ECX], self.c.r[EDX]);
        match ax {
            0x0013 | 0x0093 => self.set_mode(Mode::Vga, ax & 0x80 == 0),
            0x0000..=0x00ff => self.set_mode(Mode::Text, true),
            0x4f00 => {
                let a = self.c.base[ES].wrapping_add(self.c.r[EDI]);
                self.vesa_info(a, 0);
            }
            0x4f01 => { let a = self.c.base[ES].wrapping_add(self.c.r[EDI]); self.vesa_mode_info(cx as u16, a); }
            0x4f02 => {
                let m = bx as u16 & 0x1ff;
                if m < 0x100 { self.set_mode(if m == 0x13 { Mode::Vga } else { Mode::Text }, bx & 0x8000 == 0); self.ax(0x4f) }
                else if vesa_size(m).0 == 0 { self.ax(0x14f) } else { self.set_mode(Mode::Vesa(m), bx & 0x8000 == 0); self.ax(0x4f) }
            }
            0x4f03 => { let m = match self.mode { Mode::Vesa(m) => m, Mode::Vga => 0x13, _ => 3 }; self.low(EBX, m as u32); self.ax(0x4f) }
            0x4f05 => { if bx >> 8 & 0xff == 0 { self.set_bank(dx & 0xffff) } else { let b = self.bank; self.low(EDX, b) } self.ax(0x4f) }
            0x4f06 => { if bx as u8 == 0 { self.line = (cx as u16 as usize).max(8) } let l = self.line as u32; self.low(EBX, l); self.low(ECX, l); self.low(EDX, (1 << 20) / l.max(1)); self.ax(0x4f) }
            0x4f07 => { if bx as u8 & 0x7f == 0 { self.start = (dx as u16 as usize) * self.line + cx as u16 as usize } self.ax(0x4f) }
            0x0f00..=0x0fff => { self.ax(0x5003); self.c.r[EBX] &= !0xff00 }
            0x0100..=0x0eff | 0x1000..=0x1fff => {}
            _ => { self.note(format!("Bilddienst {ax:x}")); }
        }
    }
    fn vesa_info(&mut self, a: u32, seg: u16) {
        self.c.write(a, &[0; 256]);
        self.c.write(a, b"VESA");
        self.c.wr16(a + 4, 0x102);
        // Name und Liste der Auflösungen als Real-Mode-Zeiger in denselben Puffer
        let seg = if seg != 0 { seg as u32 } else { a >> 4 };
        let off = a.wrapping_sub(seg << 4);
        self.c.wr32(a + 6, seg << 16 | off + 0x60);
        self.c.write(a + 0x60, b"Syndicate Wars\0");
        self.c.wr32(a + 14, seg << 16 | off + 0x80);
        self.c.wr16(a + 18, 16);
        for (i, m) in MODES.iter().map(|m| m.0).chain([0xffff]).enumerate() { self.c.wr16(a + 0x80 + 2 * i as u32, m); }
        self.ax(0x4f);
    }
    fn vesa_mode_info(&mut self, mode: u16, a: u32) {
        let (w, h) = vesa_size(mode & 0x1ff);
        if w == 0 { self.ax(0x14f); return; }
        self.c.write(a, &[0; 256]);
        for (o, v) in [(0, 0x1b), (2, 7), (4, 64), (6, 64), (8, 0xa000), (16, w as u16), (18, w as u16), (20, h as u16), (22, 0x1008)] { self.c.wr16(a + o, v); }
        self.c.write(a + 24, &[1, 8, 1, 4, 64, 0, 1]);
        self.ax(0x4f);
    }

    fn mouse_service(&mut self) {
        let (ax, cx, dx) = (self.c.r[EAX] as u16, self.c.r[ECX], self.c.r[EDX]);
        let b = self.c.r[EBX] as usize & 3;
        match ax {
            0 | 0x21 => { self.ax(0xffff); self.low(EBX, 3); self.mouse.range = [0, 639, 0, 199]; self.mouse.mask = 0; self.mouse.handler = (0, 0); }
            1 | 2 | 0x10 | 0x13 | 0x1a | 0x1c | 9 | 0xa => {}
            3 => { let (b, x, y) = (self.mouse.buttons as u32, self.mouse.x as u32, self.mouse.y as u32); self.low(EBX, b); self.low(ECX, x); self.low(EDX, y); }
            4 => { let (x, y) = (cx as i16 as f32, dx as i16 as f32); (self.mouse.x, self.mouse.y) = (x, y); self.move_mouse(0.0, 0.0); }
            5 | 6 => {
                let n = std::mem::take(&mut self.mouse.counts[ax as usize - 5][b.min(2)]);
                let (s, x, y) = (self.mouse.buttons, self.mouse.x as u32, self.mouse.y as u32);
                self.ax(s); self.low(EBX, n as u32); self.low(ECX, x); self.low(EDX, y);
            }
            7 | 8 => { let i = (ax as usize - 7) * 2; let (a, b) = (cx as i16 as i32, dx as i16 as i32); self.mouse.range[i] = a.min(b); self.mouse.range[i + 1] = a.max(b); self.move_mouse(0.0, 0.0); }
            0xb => { let (x, y) = (self.mouse.dx.trunc(), self.mouse.dy.trunc()); self.mouse.dx -= x; self.mouse.dy -= y; self.low(ECX, x as i32 as u32); self.low(EDX, y as i32 as u32); }
            0xc | 0x14 => { self.mouse.mask = cx as u16; self.mouse.handler = (self.c.sel[ES] as u32, dx); }
            0x1b => { self.low(EBX, 8); self.low(ECX, 8); self.low(EDX, 50) }
            0x24 => { self.low(EBX, 0x800); self.low(ECX, 0x400) }
            _ => self.note(format!("Mausdienst {ax:x}")),
        }
    }

    // ---- DOS ----

    fn at(&self, seg: usize, reg: usize) -> u32 { self.c.base[seg].wrapping_add(self.c.r[reg]) }
    /// Setzt Ergebnis oder Fehler, wie DOS es über das Übertragsbit meldet.
    fn done(&mut self, r: Result<u32, u16>) { match r { Ok(v) => { self.c.r[EAX] = v; self.c.cf = false } Err(e) => { self.c.r[EAX] = e as u32; self.c.cf = true } } }

    fn dos(&mut self) {
        let (ax, bx, cx) = (self.c.r[EAX], self.c.r[EBX], self.c.r[ECX]);
        let handle = bx as u16;
        let dx = self.at(DS, EDX);
        match ax >> 8 & 0xff {
            0x02 | 0x06 => {}
            0x09 => {}
            0x0b => self.c.r[EAX] &= !0xff,
            0x0e => { let d = self.c.r[EDX] as u8; if matches!(d, 2 | 3) { self.drives.drive = d } self.c.r[EAX] = ax & !0xff | 5 }
            0x19 => self.c.r[EAX] = ax & !0xff | self.drives.drive as u32,
            0x1a => self.dta = dx,
            0x25 => { let (s, a) = (self.c.sel[DS], self.c.r[EDX]); self.vectors[ax as usize & 0xff] = (s, a); self.say(|_| format!("Vektor {:x} auf {a:x}", ax & 0xff)); }
            0x2a => { let (y, m, d, w) = date(self.started + self.ms / 1000); self.low(ECX, y); self.low(EDX, m << 8 | d); self.c.r[EAX] = ax & !0xff | w }
            0x2c => { let s = (self.started + self.ms / 1000) % 86400; self.low(ECX, (s / 3600 << 8 | s / 60 % 60) as u32); let h = self.ms / 10 % 100; self.low(EDX, (s % 60 << 8 | h) as u32) }
            0x2f => { let d = self.dta; self.c.r[EBX] = d; self.c.load_seg(ES, FLAT_DS as u32) }
            0x30 => { self.c.r[EAX] = 5; self.c.r[EBX] = 0; self.c.r[ECX] = 0 }
            0x33 => self.c.r[EDX] &= !0xff,
            0x35 => { let (s, a) = self.vectors[ax as usize & 0xff]; self.c.r[EBX] = a; self.c.load_seg(ES, s as u32) }
            0x36 => { self.ax(64); self.low(EBX, 20000); self.low(ECX, 512); self.low(EDX, 40000) }
            0x39 => { let n = self.c.text(dx); let r = self.drives.make_folder(&n).map(|_| 0); self.done(r) }
            0x3b => { let n = self.c.text(dx); let ok = self.drives.change(&n); self.done(if ok { Ok(0) } else { Err(3) }) }
            0x3c | 0x3d | 0x5b => {
                let n = self.c.text(dx);
                let r = if ax >> 8 & 0xff == 0x3d { self.drives.open(&n, ax & 3 != 0) } else { self.drives.create(&n) };
                self.say(|_| format!("Datei {n} {}", if r.is_ok() { "offen" } else { "fehlt" }));
                let r = r.map(|h| { let id = (5..).find(|i| !self.handles.contains_key(i)).unwrap(); self.handles.insert(id, h); let (drive, path) = self.drives.full(&n); self.opened.insert(id, (format!("{}:{path}", (b'A' + drive) as char), ax >> 8 & 0xff != 0x3d || ax & 3 != 0)); id as u32 });
                self.done(r)
            }
            0x3e => { self.opened.remove(&handle); let r = self.handles.remove(&handle).map(|_| 0).ok_or(6); self.done(r) }
            0x3f => {
                if dx as usize + cx as usize > self.c.mem.len() - 16 { self.done(Err(5)); return; }
                let mut buffer = vec![0; cx as usize];
                let r = match self.handles.get_mut(&handle) { Some(h) => h.read(&mut buffer).map_err(|_| 5), None => Err(6) };
                if let Ok(n) = r { self.c.write(dx, &buffer[..n]); }
                self.done(r.map(|n| n as u32))
            }
            0x40 => {
                let data = self.c.slice(dx, cx as usize).to_vec();
                let r = match self.handles.get_mut(&handle) {
                    Some(Handle::Console) => { let t = String::from_utf8_lossy(&data).trim().to_string(); if !t.is_empty() { self.host.log(&format!("Spiel: {t}")); } Ok(cx) }
                    Some(h) => h.write(&data).map(|_| cx).map_err(|_| 5),
                    None => Err(6),
                };
                self.done(r)
            }
            0x41 => { let n = self.c.text(dx); let r = self.drives.delete(&n).map(|_| 0); self.done(r) }
            0x42 => {
                let off = (cx << 16 | self.c.r[EDX] & 0xffff) as i32 as i64;
                let to = match ax & 0xff { 0 => SeekFrom::Start(off as u32 as u64), 1 => SeekFrom::Current(off), _ => SeekFrom::End(off) };
                let r = match self.handles.get_mut(&handle) { Some(h) => h.seek(to).map_err(|_| 25), None => Err(6) };
                if let Ok(p) = r { self.low(EDX, p >> 16) }
                self.done(r.map(|p| p & 0xffff))
            }
            0x43 => {
                let n = self.c.text(dx);
                match self.drives.stat(&n) { Some(f) => { if ax & 0xff == 0 { self.low(ECX, if f.folder { 0x10 } else { 0x20 }) } self.done(Ok(0)) } None => self.done(Err(2)) }
            }
            0x44 => match ax & 0xff {
                0 => match self.handles.get(&handle) { Some(Handle::Console) => { self.low(EDX, 0x80d3); self.done(Ok(0x80d3)) } Some(Handle::Disc(_)) => { self.low(EDX, 3); self.done(Ok(3)) } Some(_) => { self.low(EDX, 2); self.done(Ok(2)) } None => self.done(Err(6)) },
                8 => { let d = if bx as u8 == 0 { self.drives.drive } else { bx as u8 - 1 }; self.done(Ok((d != 3) as u32 | (d == 3) as u32)) }
                _ => self.done(Ok(0)),
            },
            0x47 => {
                let d = match self.c.r[EDX] as u8 { 0 => self.drives.drive, d => d - 1 };
                let f = self.drives.folder[(d == 3) as usize].trim_start_matches('\\').to_string() + "\0";
                let a = self.at(DS, ESI);
                self.c.write(a, f.as_bytes());
                self.done(Ok(0))
            }
            0x48 => { let r = self.allocate(bx << 4).ok_or(8); self.done(r) }
            0x49 | 0x4a => self.done(if ax >> 8 & 0xff == 0x49 { Ok(0) } else { Err(8) }),
            0x4c | 0x00 => self.exit = Some(Ok(ax as u8)),
            0x4e => { let n = self.c.text(dx); self.found = self.drives.search(&n).into_iter().filter(|f| !f.folder || cx & 0x10 != 0).collect(); self.next_found() }
            0x4f => self.next_found(),
            0x56 => { let (a, b) = (self.c.text(dx), self.c.text(self.at(ES, EDI))); let r = self.drives.rename(&a, &b).map(|_| 0); self.done(r) }
            0x57 => { self.low(ECX, 0); self.low(EDX, 0x2121); self.done(Ok(0)) }
            0x62 => self.low(EBX, PSP as u32),
            0xff => { if ax as u16 == 0xff00 { self.c.r[EAX] = 0x4734ffff } }
            f => { self.note(format!("DOS-Dienst {f:x}")); self.done(Err(1)) }
        }
    }
    fn next_found(&mut self) {
        let Some(f) = self.found.pop_front() else { self.done(Err(18)); return };
        let d = self.dta;
        self.c.wr8(d + 0x15, if f.folder { 0x10 } else { 0x20 });
        self.c.wr32(d + 0x16, 0x21210000);
        self.c.wr32(d + 0x1a, f.size);
        let mut name = [0u8; 13];
        for (a, b) in name.iter_mut().zip(f.name.bytes().take(12)) { *a = b }
        self.c.write(d + 0x1e, &name);
        self.done(Ok(0));
    }

    /// Größter Speicher, den wir dem Spiel nennen; der Rest bleibt Reserve gegen Zerstückelung.
    fn allocate(&mut self, size: u32) -> Option<u32> {
        let size = (size.max(1) + 4095) & !4095;
        let mut at = HEAP;
        for (&a, &s) in &self.blocks { if a - at >= size { break; } at = a + s; }
        if at as usize + size as usize > MEMORY - 65536 - OWN as usize { return None; }
        self.blocks.insert(at, size);
        Some(at)
    }
    /// Ein kleiner Speicher für Texte, die wir Funktionen des Spiels mitgeben.
    pub fn scratch(&mut self) -> u32 {
        if self.scratch == 0 { self.scratch = self.allocate_zeroed(256); }
        self.scratch
    }
    /// Speicher für unsere eigenen Strukturen, getrennt vom Rest: Das Spiel belegt beim Start alles, was es bekommt.
    pub fn allocate_zeroed(&mut self, size: u32) -> u32 {
        self.own += size;
        assert!(self.own <= OWN);
        MEMORY as u32 - 65536 - self.own
    }
    fn free_memory(&self) -> u32 { (MEMORY as u32 - 65536 - OWN - HEAP).saturating_sub(self.blocks.values().sum()).min(40 << 20) }

    fn dpmi(&mut self) {
        let (a, b) = (self.c.r[EAX], self.c.r[EBX]);
        self.dpmi_call();
        self.say(|m| format!("DPMI {a:x} {b:x} -> {:x} {:x} {}", m.c.r[EAX], m.c.r[EDX], m.c.cf));
    }
    fn dpmi_call(&mut self) {
        let (ax, bx, cx, dx) = (self.c.r[EAX] as u16, self.c.r[EBX] & 0xffff, self.c.r[ECX] & 0xffff, self.c.r[EDX] & 0xffff);
        let i = bx as usize >> 3;
        self.c.cf = false;
        match ax {
            0x0000 => { let s = self.next_selector; self.next_selector += cx * 8; if self.next_selector > 0xff00 { self.next_selector = s; self.c.cf = true } else { self.ax(s as u16) } }
            0x0001 | 0x0009 | 0x0600 | 0x0601 | 0x0004 | 0x0005 | 0x0702 | 0x0703 => {}
            0x0002 => { let s = self.new_selector(bx << 4, 0xffff); self.ax(s) }
            0x0003 => self.ax(8),
            0x0006 => { let b = self.c.desc[i]; self.low(ECX, b >> 16); self.low(EDX, b) }
            0x0007 => { self.c.desc[i] = cx << 16 | dx; for s in 0..6 { if self.c.sel[s] as usize >> 3 == i { self.c.base[s] = self.c.desc[i] } } }
            0x0008 => { self.limits.insert(bx, cx << 16 | dx); }
            0x000a => { let b = self.c.desc[i]; let s = self.new_selector(b, !0); self.ax(s) }
            0x000b => {
                let (a, b, l) = (self.at(ES, EDI), self.c.desc[i], self.limits.get(&bx).copied().unwrap_or(!0));
                let (l, g) = if l > 0xfffff { (l >> 12, 0xc0) } else { (l, 0x40) };
                self.c.wr32(a, b << 16 | l & 0xffff);
                self.c.wr32(a + 4, b & 0xff000000 | (g | l >> 16 & 15) << 16 | 0xf200 | b >> 16 & 0xff);
            }
            0x000c => { let a = self.at(ES, EDI); let (l, h) = (self.c.rd32(a), self.c.rd32(a + 4)); self.c.desc[i] = l >> 16 | (h & 0xff) << 16 | h & 0xff000000 }
            0x0100 => {
                let size = bx * 16;
                let (mut place, mut at, mut largest) = (None, DOS_AT + if self.dos_freed { 0 } else { 0x8000 }, 0);
                for (a, n) in self.dos_blocks.iter().map(|(&a, b)| (a, b.0)).chain([(DOS_END, 0)]) {
                    if place.is_none() && a - at >= size { place = Some(at) }
                    largest = largest.max(a - at);
                    at = a + n;
                }
                let Some(a) = place else { self.ax(8); self.low(EBX, largest / 16); self.c.cf = true; return };
                let s = self.new_selector(a, size.max(1) - 1);
                self.dos_blocks.insert(a, (size.max(16), s as u32));
                self.ax((a >> 4) as u16);
                self.low(EDX, s as u32);
            }
            0x0101 => { self.dos_blocks.retain(|_, b| b.1 != dx); self.dos_freed = true }
            0x0200 => { let v = self.c.rd32(bx as u8 as u32 * 4); self.low(ECX, v >> 16); self.low(EDX, v) }
            0x0201 => self.c.wr32(bx as u8 as u32 * 4, cx << 16 | dx),
            0x0202 | 0x0203 => {}
            0x0204 => { let (s, a) = self.vectors[bx as usize & 0xff]; self.low(ECX, s as u32); self.c.r[EDX] = a }
            0x0205 => { let a = self.c.r[EDX]; self.vectors[bx as usize & 0xff] = (cx as u16, a); self.say(|_| format!("Vektor {bx:x} auf {a:x}")) }
            0x0300 => self.real_interrupt(bx as u8),
            0x0400 => { self.ax(0x5a); self.low(EBX, 5); self.c.r[ECX] = self.c.r[ECX] & !0xff | 4; self.low(EDX, 0x0870) }
            0x0500 => {
                let a = self.at(ES, EDI);
                let free = self.free_memory();
                self.c.write(a, &[0xff; 48]);
                self.c.wr32(a, free);
                for o in [4, 8, 16, 20, 24] { self.c.wr32(a + o, free >> 12) }
                self.c.wr32(a + 12, MEMORY as u32 >> 12);
            }
            0x0501 => {
                let size = bx << 16 | cx;
                match self.allocate(size).filter(|_| size <= 40 << 20) {
                    Some(a) => { self.low(EBX, a >> 16); self.low(ECX, a); self.low(ESI, a >> 16); self.low(EDI, a); }
                    None => { self.ax(0x8012); self.c.cf = true }
                }
            }
            0x0502 => { let a = (self.c.r[ESI] & 0xffff) << 16 | self.c.r[EDI] & 0xffff; self.blocks.remove(&a); }
            0x0800 => { self.low(EBX, bx); self.low(ECX, cx) }
            0x0900 => { let i = self.c.if_ as u16; self.c.if_ = false; self.ax(0x900 | i) }
            0x0901 => { let i = self.c.if_ as u16; self.c.if_ = true; self.ax(0x900 | i) }
            0x0902 => { let i = self.c.if_ as u16; self.ax(0x900 | i) }
            _ => { self.note(format!("DPMI-Dienst {ax:x}")); self.c.cf = true; self.ax(0x8001) }
        }
    }
    fn new_selector(&mut self, base: u32, limit: u32) -> u16 {
        let s = self.next_selector;
        self.next_selector += 8;
        self.c.desc[s as usize >> 3] = base;
        self.limits.insert(s, limit);
        s as u16
    }

    /// Interrupt im Real Mode mit einer Registertabelle: VESA, CD und Maus laufen darüber.
    fn real_interrupt(&mut self, n: u8) {
        const PLACE: [(u32, usize); 7] = [(0, EDI), (4, ESI), (8, EBP), (16, EBX), (20, EDX), (24, ECX), (28, EAX)];
        let t = self.at(ES, EDI);
        let (r, base, sel, flags) = (self.c.r, self.c.base, self.c.sel, self.c.flags());
        for (o, i) in PLACE { self.c.r[i] = self.c.rd32(t + o); }
        for (o, s) in [(34, ES), (36, DS)] { let v = self.c.rd16(t + o); self.c.sel[s] = v; self.c.base[s] = (v as u32) << 4; }
        for i in [EDI, ESI, EDX, EBX] { self.c.r[i] &= 0xffff }
        self.c.cf = false;
        let ax = self.c.r[EAX] as u16;
        match (n, ax) {
            (0x10, 0x4f00) => { let (s, a) = (self.c.sel[ES], self.at(ES, EDI)); self.vesa_info(a, s) }
            // Unterbrechungen der Maus gehen nur an Code im Protected Mode
            (0x33, 0xc | 0x14) => self.note("Maushandler im Real Mode".into()),
            (0x21, _) if ax >> 8 == 0x35 => { let v = self.c.rd32((ax as u32 & 0xff) * 4); self.c.r[EBX] = v & 0xffff }
            _ => self.service(n),
        }
        self.say(|m| format!("Real Mode int {n:x} AX {ax:x} -> {:x}", m.c.r[EAX]));
        for (o, i) in PLACE { let v = self.c.r[i]; self.c.wr32(t + o, v) }
        let f = self.c.flags() as u16;
        self.c.wr16(t + 32, f);
        (self.c.r, self.c.base, self.c.sel) = (r, base, sel);
        self.c.set_flags(flags & !1);
    }

    // ---- CD ----

    fn multiplex(&mut self) {
        let ax = self.c.r[EAX] as u16;
        match ax {
            0x1500 => { self.low(EBX, 1); self.low(ECX, 3) }
            0x150b => { let ok = self.c.r[ECX] as u16 == 3; self.low(EBX, 0xadad); self.ax(ok as u16) }
            0x150c => self.low(EBX, 0x217),
            0x150d => { let a = self.at(ES, EBX); self.c.wr8(a, 3) }
            0x1510 => { let a = self.at(ES, EBX); self.cd_request(a) }
            0x1686 => self.ax(0),
            _ => {}
        }
    }
    fn cd_request(&mut self, a: u32) {
        let command = self.c.rd8(a + 2);
        let mut status = 0x100;
        let far = |v: u32| (v >> 16 << 4) + (v & 0xffff);
        let red = |lba: u32| { let v = lba + 150; v % 75 | v / 75 % 60 << 8 | v / 75 / 60 << 16 };
        match command {
            3 => {
                let b = self.c.rd32(a + 14);
                let b = far(b);
                let sub = self.c.rd8(b);
                let tracks = self.drives.disc.as_ref().map(|d| d.tracks.clone()).unwrap_or_default();
                match sub {
                    0 => self.c.wr32(b + 1, 0),
                    1 => { let at = red(self.cd.at); self.c.wr32(b + 2, at) }
                    4 => { let v = self.cd.volume; self.c.write(b + 1, &[0, v, 1, v, 2, v, 3, v]) }
                    6 => self.c.wr32(b + 1, 0x210),
                    8 => { let n = tracks.last().map_or(0, |t| t.end); self.c.wr32(b + 1, n) }
                    9 => self.c.wr8(b + 1, 1),
                    10 => { let (n, end) = (tracks.len() as u8, tracks.last().map_or(0, |t| t.end)); self.c.write(b + 1, &[1, n]); self.c.wr32(b + 3, red(end)) }
                    11 => { let n = self.c.rd8(b + 1); match tracks.iter().find(|t| t.number == n) { Some(t) => { self.c.wr32(b + 2, red(t.start)); self.c.wr8(b + 6, if t.audio { 0 } else { 0x40 }) } None => status = 0x8108 } }
                    12 => {
                        let at = self.cd.at;
                        let t = tracks.iter().rev().find(|t| t.start <= at).copied().unwrap_or(Track { number: 1, start: 0, end: 0, audio: false });
                        let (r, d) = (at - t.start, at + 150);
                        self.c.write(b + 1, &[if t.audio { 0 } else { 0x40 }, t.number, 1, (r / 4500) as u8, (r / 75 % 60) as u8, (r % 75) as u8, 0, (d / 4500) as u8, (d / 75 % 60) as u8, (d % 75) as u8]);
                    }
                    15 => { let (p, s, e) = (self.cd.paused, self.cd.start, self.cd.end); self.c.wr16(b + 1, p as u16); self.c.wr32(b + 3, red(s)); self.c.wr32(b + 7, red(e)) }
                    _ => { self.note(format!("CD-Abfrage {sub}")); status = 0x8103 }
                }
            }
            12 => { let b = self.c.rd32(a + 14); let b = far(b); if self.c.rd8(b) == 3 { self.cd.volume = self.c.rd8(b + 2) } }
            132 => {
                let (mode, at, n) = (self.c.rd8(a + 13), self.c.rd32(a + 14), self.c.rd32(a + 18));
                let lba = if mode == 1 { ((at >> 16 & 0xff) * 60 + (at >> 8 & 0xff)) * 75 + (at & 0xff) } else { at + 150 }.saturating_sub(150);
                self.cd.file = self.drives.disc.as_ref().and_then(|d| d.audio().ok());
                (self.cd.at, self.cd.start, self.cd.end, self.cd.playing, self.cd.paused) = (lba, lba, lba.saturating_add(n), true, false);
                self.cd.left.clear();
                self.host.log(&format!("CD-Musik ab Sektor {lba}, {n} Sektoren"));
            }
            133 => { if self.cd.playing && !self.cd.paused { self.cd.paused = true } else { self.cd.playing = false; self.cd.paused = false } }
            136 => self.cd.paused = false,
            _ => self.note(format!("CD-Befehl {command}")),
        }
        if self.cd.playing && !self.cd.paused { status |= 0x200; }
        self.c.wr16(a + 3, status);
    }
}

const MODES: [(u16, usize, usize); 4] = [(0x100, 640, 400), (0x101, 640, 480), (0x103, 800, 600), (0x105, 1024, 768)];
fn vesa_size(m: u16) -> (usize, usize) { MODES.iter().find(|v| v.0 == m).map_or((0, 0), |v| (v.1, v.2)) }

fn seconds() -> u64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs()) }
/// Jahr, Monat, Tag, Wochentag.
fn date(seconds: u64) -> (u32, u32, u32, u32) {
    let days = (seconds / 86400) as i64;
    let z = days + 719468;
    let era = z / 146097;
    let doe = z % 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    ((yoe + era * 400 + (m <= 2) as i64) as u32, m as u32, (doy - (153 * mp + 2) / 5 + 1) as u32, ((days + 4) % 7) as u32)
}
