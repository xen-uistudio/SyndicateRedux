// SPDX-FileCopyrightText: 2026 Patrick Pohl
// SPDX-License-Identifier: GPL-3.0-only
//! Spielt ohne Fenster: headless <SWARS-Ordner> <Ausgabeordner> <Sekunden> [Eingaben] [trace]
//! Eingaben: "2000:k1c 3000:p0.5,0.5 3100:b0" (Zeit in ms, Taste, Lage der Maus, Klick), "z0.5" zoomt, "w0,1,1" nimmt Waffe 1 (Agent, Waffe, ganze Gruppe), "g0" gruppiert, "qs" und "ql" speichern und laden schnell (Datei: STAND), "chealth" schaltet einen Cheat ein,
//! o{"pick":[5,false]} ist ein Befehl der Anzeige (swcore::hud::Command),
//! a{"buy":[0,1]} wählt etwas in unseren Menüs (swcore::desk::Action, ohne Leerzeichen)
use std::{cell::RefCell, path::Path, rc::Rc, time::Instant};
use swcore::{cheat::Cheat, files::Disc, machine::*, paint::{Painter, Scene}, record::Store};

struct Test { out: String, end: u64, now: u64, told: u64, lasers: Option<(u64, u32)>, script: Vec<(u64, Input)>, last: Rc<RefCell<(usize, usize, Vec<u8>, Vec<u8>)>>, every: u64, sound: Vec<u8>, paint: Option<(Painter, u32, [Option<Vec<u8>>; 2], [f64; 5], Store)>, news: (u32, Vec<u8>), houses: Vec<u8> }
impl Host for Test {
    /// Mit PAINT: malt Zwischenbilder. Das bei 1 muss das nächste Bild des Spiels sein.
    fn scene(&mut self, s: Scene) {
        let last = self.last.borrow();
        let Some((p, n, next, sum, store)) = &mut self.paint else { return };
        *n += 1;
        next.swap(0, 1);
        if let Some(next) = next[0].take() { let k = next.iter().zip(&last.2).filter(|(a, b)| a != b).count(); if k > 0 || *n % 40 == 0 { println!("SZENE {n}: {k} Punkte anders als im Spiel"); } }
        let t = Instant::now();
        p.follow(&s);
        sum[0] += t.elapsed().as_secs_f64() * 1e3;
        for (i, (part, large)) in [(0.5, false), (0.5, true), (1.0, false)].into_iter().enumerate() {
            let t = Instant::now();
            let Some(pixels) = p.paint(&s, part, large) else { println!("SZENE {n}: nicht gemalt"); continue };
            sum[i + 1] += t.elapsed().as_secs_f64() * 1e3;
            if *n % 60 == 0 {
                let mut d = format!("P6 {} 255\n", if large { "1280 960" } else { "640 480" }).into_bytes();
                for &p in &pixels { d.extend(&s.palette[p as usize * 3..][..3]) }
                std::fs::write(format!("{}/z{n:04}-{i}.ppm", self.out), d).unwrap();
            }
            if i == 2 { next[0] = Some(pixels); }
        }
        let t = Instant::now();
        let record = p.record(&s, 0.5, store);
        if std::env::var_os("MESSEN").is_some() {
            let mut times: Vec<f64> = (0..20).map(|_| { let t = Instant::now(); p.record(&s, 0.5, store); t.elapsed().as_secs_f64() * 1e3 }).collect();
            times.sort_by(f64::total_cmp);
            println!("MESSEN {n}: schnellstes {:.2} ms, mittleres {:.2} ms", times[0], times[10]);
        }
        let drawing = record.as_ref().map_or(0, |d| d.0.len() / 72);
        if let (Some((vertices, space)), 0) = (&record, *n % std::env::var("BILDER").ok().and_then(|v| v.parse().ok()).unwrap_or(60)) {
            let numbers: Vec<f32> = space.chunks(4).map(|b| f32::from_le_bytes(b.try_into().unwrap())).collect();
            let mut houses: Vec<_> = vertices.chunks(72).filter(|t| t[13] == 4).map(|t| u16::from_le_bytes([t[20], t[21]])).collect();
            houses.sort_unstable();
            println!("Häuser: {:?}", houses.chunk_by(|a, b| a == b).map(|h| (h[0], h.len())).collect::<Vec<_>>());
            println!("RAUM {n}: {} Dreiecke ohne Tiefe; Kamera {:?}", vertices.chunks(72).filter(|t| t[18..20] == [0, 128]).count(), &numbers[..numbers.len().min(12)]);
            let seen = numbers.get(12).map_or(0, |&n| n as usize);
            for s in numbers.get(13..13 + seen * 5).unwrap_or(&[]).chunks(5) { println!("   Sichtbar {s:?}"); }
            for l in numbers.get(13 + seen * 5..).unwrap_or(&[]).chunks(8) { println!("   Licht {l:?}"); }
            if let Some(houses) = store.houses() { println!("   Häuser: {} Dreiecke", houses.len() / 18); self.houses = houses; }
            // Wie die Nachricht an die Oberfläche, mit allen Seiten seit dem Anfang: zum Ansehen in ui/engine.js
            for u in store.news() { self.news.0 += 1; self.news.1.extend([u.page, u.x, u.y, 0]); for v in [u.width, u.height] { self.news.1.extend(v.to_le_bytes()); } self.news.1.extend(&u.pixels); }
            let mut all = vec![0; 4];
            all.extend((s.width as u16).to_le_bytes());
            all.extend([0, 0]);
            all.extend(s.palette);
            all.extend(&s.glowing);
            all.extend(self.news.0.to_le_bytes());
            all.extend(&self.news.1);
            for part in [vertices, space, &self.houses] { all.extend((part.len() as u32).to_le_bytes()); all.extend(part); }
            std::fs::write(format!("{}/bild{n:04}.bin", self.out), all).unwrap();
        }
        sum[4] += t.elapsed().as_secs_f64() * 1e3;
        let new = store.news();
        for u in &new { self.news.0 += 1; self.news.1.extend([u.page, u.x, u.y, 0]); for v in [u.width, u.height] { self.news.1.extend(v.to_le_bytes()); } self.news.1.extend(&u.pixels); }
        let new = new.len();
        if *n % 40 == 0 { println!("SZENE {n}: {drawing} Dreiecke, zuletzt {new} neue Stücke, aufgeschrieben in {:.1} ms", sum[4] / 40.0); }
        if *n % 40 == 0 { println!("SZENE {n}: {} Seiten; Übernehmen {:.1} ms, Bild {:.1} ms, doppelt {:.1} ms", s.pages.len(), sum[0] / 40.0, sum[1] / 40.0, sum[2] / 40.0); *sum = [0.0; 5]; }
    }
    fn frame(&mut self, w: usize, h: usize, p: &[u8], pal: &[u8; 768]) { *self.last.borrow_mut() = (w, h, p.to_vec(), pal.to_vec()); }
    fn audio(&mut self, s: &[i16]) { self.sound.extend(s.iter().flat_map(|v| v.to_le_bytes())) }
    fn input(&mut self) -> Vec<Input> { let n = self.now; let k = self.script.iter().take_while(|s| s.0 <= n).count(); self.script.drain(..k).map(|s| s.1).collect() }
    fn tick(&mut self, ms: u64) -> bool {
        self.now = ms;
        if ms % self.every == 0 { self.save(&format!("{:06}", ms)); }
        ms < self.end
    }
    fn view(&mut self, v: Option<&swcore::view::View>, new: Vec<(u32, swcore::hud::Patch)>) {
        for (id, p) in &new { if *id == swcore::radar::MAP {
            let d: Vec<u8> = p.pixels.iter().zip(&p.mask).map(|(&k, &m)| if m != 0 { 255 } else { (k >> 6) * 60 + (k & 63) }).collect();
            println!("[{}] Karte", self.now);
            std::fs::write(format!("{}/karte{}.pgm", self.out, self.now), [b"P5 256 256 255\n".as_slice(), &d].concat()).unwrap();
        } }
        let Some(v) = v else { println!("[{}] Anzeige aus", self.now); return };
        let lasers = v.menu.as_ref().is_some_and(|m| m.items.iter().any(|i| matches!(i.shape, swcore::menu::Shape::Ray { .. })));
        if lasers { let (_, n) = *self.lasers.get_or_insert((self.now, 0)); self.lasers.as_mut().unwrap().1 = n + 1; }
        else if let Some((from, n)) = self.lasers.take() { println!("LASER {n} Bilder in {} ms ab {from}", self.now - from); }
        if self.now / 500 == self.told { return; }
        self.told = self.now / 500;
        if let Some(h) = &v.hud { println!("[{}] {h:?}", self.now); }
        if let Some(p) = &v.pause { println!("[{}] {p:?}", self.now); }
        if let Some(d) = &v.desk { println!("[{}] {}", self.now, serde_json::to_string(d).unwrap()); }
        if let Some(m) = &v.menu {
            println!("[{}] Menü {} Einträge, {} Bilder, {} neue Symbole", self.now, m.items.len(), m.pictures.len(), new.len());
            for i in &m.items { println!("   {i:?}"); }
            for p in &m.pictures { println!("   Bild {} {} {}x{}", p.x, p.y, p.width, p.height); }
        }
    }
    fn width(&mut self) -> Option<u32> { std::env::var("BREITE").ok()?.parse().ok() }
    fn weapons(&mut self, all: Vec<swcore::hud::Weapon>) {
        for (i, w) in all.iter().enumerate() { println!("Waffe {} {} / {}  {}x{} {}", i + 1, w.name, w.church, w.width, w.height, w.lines.iter().filter(|&&l| l != 0).count()); }
    }
    fn catalog(&mut self, c: swcore::desk::Catalog) { println!("[{}] Katalog", self.now); std::fs::write(format!("{}/katalog.json", self.out), serde_json::to_vec(&c).unwrap()).unwrap(); }
    fn graphics(&mut self) { println!("[{}] Seite VIDEO", self.now) }
    fn quick(&mut self, o: Outcome) { println!("[{}] Schnellstand: {o:?}", self.now) }
    fn log(&mut self, t: &str) { println!("[{}] {t}", self.now) }
}
impl Test {
    fn save(&self, name: &str) {
        let f = self.last.borrow();
        if f.0 == 0 { return; }
        let mut d = format!("P6 {} {} 255\n", f.0, f.1).into_bytes();
        for &p in &f.2 { d.extend(&f.3[p as usize * 3..][..3]) }
        std::fs::write(format!("{}/{name}.ppm", self.out), d).unwrap();
    }
}
impl Drop for Test { fn drop(&mut self) { let _ = std::fs::write(format!("{}/sound.raw", self.out), &self.sound); } }

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let base = Path::new(&a[1]);
    let mut script = vec![];
    for s in a.get(4).map(String::as_str).unwrap_or("").split_whitespace() {
        let (t, w) = s.split_once(':').unwrap();
        let t: u64 = t.parse().unwrap();
        match w.split_at(1) {
            ("k", c) => { let code = u16::from_str_radix(c, 16).unwrap(); script.push((t, Input::Key { code, down: true })); script.push((t + 120, Input::Key { code, down: false })); }
            ("p", c) => { let (x, y) = c.split_once(',').unwrap(); script.push((t, Input::Place { x: x.parse().unwrap(), y: y.parse().unwrap() })); }
            ("d", c) => { let button = c.parse().unwrap(); script.push((t, Input::Button { button, down: true })); }
            ("u", c) => { let button = c.parse().unwrap(); script.push((t, Input::Button { button, down: false })); }
            ("b", c) => { let button = c.parse().unwrap(); script.push((t, Input::Button { button, down: true })); script.push((t + 120, Input::Button { button, down: false })); }
            ("c", c) => script.push((t, Input::Cheat(match c { "money" => Cheat::Money, "scientists" => Cheat::Scientists, "day" => Cheat::Day, "revive" => Cheat::Revive, "win" => Cheat::Win, "restart" => Cheat::Restart, "energy" => Cheat::Energy(true), "weapons" => Cheat::Weapons(true), "health" => Cheat::Health(true), "stamina" => Cheat::Stamina(true), "persuade" => Cheat::Persuade(true), _ => panic!("{s}") }))),
            ("w", c) => { let n: Vec<u8> = c.split(',').map(|v| v.parse().unwrap()).collect(); script.push((t, Input::Command(swcore::hud::Command::Weapon(n[0], n[1], n[2] != 0)))); }
            ("g", c) => script.push((t, Input::Command(swcore::hud::Command::Group(c.parse().unwrap())))),
            ("a", c) => script.push((t, Input::Desk(serde_json::from_str(c).unwrap_or_else(|e| panic!("{s}: {e}"))))),
            ("o", c) => script.push((t, Input::Command(serde_json::from_str(c).unwrap_or_else(|e| panic!("{s}: {e}"))))),
            ("q", c) => script.push((t, Input::Quick { save: c == "s" })),
            ("z", c) => script.push((t, Input::Zoom(c.parse().unwrap()))),
            _ => panic!("{s}"),
        }
    }
    script.sort_by_key(|s| s.0);
    std::fs::create_dir_all(format!("{}/over", a[2])).unwrap();
    let end = a[3].parse::<u64>().unwrap() * 1000;
    let host = Test { out: a[2].clone(), end, now: 0, told: 0, lasers: None, script, last: Default::default(), every: std::env::var("EVERY").ok().and_then(|v| v.parse().ok()).unwrap_or(2000), sound: vec![], paint: std::env::var_os("PAINT").map(|_| (Painter::new(), 0, [None, None], [0.0; 5], Store::default())), news: (0, vec![]), houses: vec![] };
    let disc = Disc::open(&base.join("game.gog")).ok();
    let args = std::env::var("ARGS").unwrap_or("/w /g".into());
    let mut m = Machine::new(base, Path::new(&format!("{}/over", a[2])), disc, &args, Box::new(host)).unwrap();
    m.drives.language = std::env::var("SPRACHE").unwrap_or_default();
    if std::env::var("HUD").is_ok() { m.hud = Some(Default::default()); }
    m.scenes = std::env::var("PAINT").is_ok();
    if std::env::var("MENU").is_ok() { m.own_menus = true; }
    m.quick.file = Some(std::env::var_os("STAND").map_or_else(|| Path::new(&a[2]).join("schnell.bin"), Into::into));
    m.trace = a.get(5).is_some();
    let t = Instant::now();
    let r = m.run();
    println!("Ende nach {} ms: {r:?}", m.ms);
    for ((i, r), n) in &m.hits { println!("Stelle {i} von {r:x}: {n}"); }
    if let Err(e) = &r { println!("{e}"); }
    let s = t.elapsed().as_secs_f64();
    println!("{:.1} s, {:.0} Mio. Befehle je Sekunde", s, m.c.count as f64 / s / 1e6);
}
