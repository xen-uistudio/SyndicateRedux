// SPDX-FileCopyrightText: 2026 Patrick Pohl
// SPDX-License-Identifier: GPL-3.0-only
//! Ersatz für die Tonbibliothek des Spiels (Miles AIL 3). Ihre Funktionen melden sich in der EXE selbst
//! mit Namen („AIL_start_sample(0x%X)“); darüber finden wir sie und lenken sie hierher um.

use crate::{cpu::{Cpu, EAX, ESP}, machine::{Machine, HOOK_AIL}};
use crate::fm::{Music, Sequence, State};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const RATE: u32 = 44100;

#[derive(Serialize, Deserialize, Default, Clone)]
struct Timer { used: bool, on: bool, callback: u32, user: u32, period: f64, left: f64 }

#[derive(Serialize, Deserialize, Default, Clone)]
struct Sample {
    used: bool, playing: bool, paused: bool, done: bool,
    rate: u32, bits16: bool, stereo: bool, signed: bool,
    volume: i32, pan: i32, loops: u32,
    at: u32, len: u32, pos: f64,
    /// Zwei Puffer für laufenden Ton (Filme): Adresse und Länge.
    queue: [Option<(u32, u32)>; 2], current: usize, streaming: bool, next: usize,
    end_call: u32, user: [u32; 8], finished: bool,
}

#[derive(Serialize, Deserialize, Default, Clone)]
pub struct Ail {
    #[serde(skip)]
    names: Vec<String>,
    timers: Vec<Timer>,
    samples: Vec<Sample>,
    music: Music,
    /// Adresse, unter der das Spiel einen Kanal kennt.
    places: BTreeMap<u32, usize>,
    driver: u32,
    prefs: [u32; 32],
    master: i32,
}

/// Anfang des gemeinsamen Bereichs, in dem die Bibliothek liegt, ist der erste gefundene Name.
impl Ail {
    pub fn attach(c: &mut Cpu, base: u32, size: u32) -> Ail {
        let mut a = Ail { master: 127, timers: (0..16).map(|_| Timer::default()).collect(), ..Default::default() };
        let end = base + size;
        // Alle Aufrufziele im Programm: nur dort beginnen Funktionen.
        let code = c.slice(base, size as usize).to_vec();
        let mut starts: Vec<u32> = code.windows(5).enumerate().filter(|(_, w)| w[0] == 0xe8)
            .map(|(i, w)| (base + i as u32 + 5).wrapping_add(u32::from_le_bytes(w[1..5].try_into().unwrap()))).filter(|t| (base..end).contains(t)).collect();
        starts.sort();
        let mut found = vec![];
        for (i, w) in code.windows(5).enumerate() {
            if w[0] != 0x68 { continue; }
            let text = u32::from_le_bytes(w[1..5].try_into().unwrap());
            if !(end..end + 0x100000).contains(&text) || c.slice(text, 4) != b"AIL_" { continue; }
            let name = c.text(text).split('(').next().unwrap().to_string();
            let at = base + i as u32;
            // Funktionen, die niemand direkt ruft, bleiben, wie sie sind
            if let Some(&s) = starts[..starts.partition_point(|&s| s <= at)].last().filter(|&&s| at - s < 0x100) { found.push((name, s)); }
        }
        found.dedup_by_key(|f| f.1);
        for (name, at) in found {
            let id = HOOK_AIL + a.names.len() as u16;
            c.write(at, &[0x0f, 0x3f, id as u8, (id >> 8) as u8, 0xc3]);
            a.names.push(name);
        }
        a
    }
    /// Übernimmt einen gespeicherten Stand; danach fehlen noch die Klangfarben.
    pub fn restore(&mut self, old: Ail) { let names = std::mem::take(&mut self.names); *self = Ail { names, ..old }; }
    pub fn timbres(m: &mut Machine) {
        let mut d = vec![];
        match m.drives.open("sound/sample.ad", false) { Ok(mut f) => { let mut b = [0; 4096]; while let Ok(n @ 1..) = f.read(&mut b) { d.extend(&b[..n]) } } Err(_) => m.note("Klangfarben fehlen".into()) }
        m.ail.music.load(&d);
    }
    pub fn count(&self) -> usize { self.names.len() }

    /// Für den zweiten Prozessor in `paint`: Alle Tonbefehle tun nichts.
    pub fn silent(c: &mut Cpu) { c.r[EAX] = 0; }

    pub fn exec(m: &mut Machine, id: u16) {
        let name = m.ail.names[id as usize].clone();
        let sp = m.c.r[ESP];
        let p: Vec<u32> = (1..6).map(|i| m.c.rd32(sp + 4 * i)).collect();
        if m.trace { m.host.log(&format!("{name} {:x} {:x} {:x} {:x}", p[0], p[1], p[2], p[3])); }
        let r = Self::call(m, &name["AIL_".len()..], &p);
        m.c.r[EAX] = r;
    }

    fn call(m: &mut Machine, name: &str, p: &[u32]) -> u32 {
        let slot = m.ail.places.get(&p[0]).copied();
        match name {
            "startup" | "shutdown" | "set_GTL_filename_prefix" | "restore_USE16_ISR" => 0,
            "set_preference" => { let i = p[0] as usize & 31; std::mem::replace(&mut m.ail.prefs[i], p[1]) }
            "delay" => 0,

            "register_timer" => match m.ail.timers.iter().position(|t| !t.used) {
                Some(i) => { m.ail.timers[i] = Timer { used: true, callback: p[0], period: 1e6 / 18.2, ..Default::default() }; i as u32 }
                None => !0,
            },
            "interrupt_divisor" => 1193182 / 200,
            "start_all_timers" => { for t in &mut m.ail.timers { t.on = t.used } 0 }
            "stop_all_timers" => { for t in &mut m.ail.timers { t.on = false } 0 }
            "release_all_timers" => { for t in &mut m.ail.timers { *t = Timer::default() } 0 }
            "set_timer_user" | "set_timer_period" | "set_timer_frequency" | "set_timer_divisor" | "start_timer" | "stop_timer" | "release_timer_handle" => {
                let Some(t) = m.ail.timers.get_mut(p[0] as usize) else { return 0 };
                match name {
                    "set_timer_user" => return std::mem::replace(&mut t.user, p[1]),
                    "set_timer_period" => t.period = p[1].max(100) as f64,
                    "set_timer_frequency" => t.period = 1e6 / p[1].max(1) as f64,
                    "set_timer_divisor" => t.period = p[1].max(1) as f64 / 1.193182,
                    "start_timer" => t.on = t.used,
                    "stop_timer" => t.on = false,
                    _ => *t = Timer::default(),
                }
                0
            }

            "install_DIG_INI" => 1,
            // Legt den Treiber an der übergebenen Stelle ab; 0 heißt gelungen
            "install_MDI_INI" => { let d = Self::call(m, "install_MDI_driver_file", &[0; 5]); m.c.wr32(p[0], d); 0 }
            "API_read_INI" => read_ini(m, p[0], p[1]) as u32,
            // Zwei-Operatoren-FM: dafür hat das Spiel eigene Fassungen seiner Musik
            "MDI_driver_type" => 1,
            "set_XMIDI_master_volume" => { m.ail.music.master = p[1].min(127); 0 }
            "XMIDI_master_volume" => m.ail.music.master,
            "timbre_status" => m.ail.music.known(p[1] as u8, p[2] as u8) as u32,
            "install_timbre" | "protect_timbre" | "unprotect_timbre" => 1,
            "active_sequence_count" => m.ail.music.sequences.iter().filter(|s| s.state == State::Playing).count() as u32,
            "send_channel_voice_message" => {
                if let Some(i) = m.ail.places.get(&p[1]).and_then(|i| i.checked_sub(0x100)) { m.ail.music.message(i, p[2] as u8, p[3] as u8, p[4] as u8) }
                0
            }
            "install_DIG_driver_file" | "install_MDI_driver_file" => {
                if name == "install_MDI_driver_file" { Self::timbres(m); }
                if m.ail.driver == 0 { m.ail.driver = m.allocate_zeroed(4096); }
                m.ail.driver
            }
            "allocate_sample_handle" => {
                let i = match m.ail.samples.iter().position(|s| !s.used) { Some(i) => i, None if m.ail.samples.len() < 32 => { m.ail.samples.push(Sample::default()); m.ail.samples.len() - 1 } None => return 0 };
                m.ail.samples[i] = fresh();
                let at = m.ail.places.iter().find(|(_, &v)| v == i).map(|(&a, _)| a).unwrap_or(0);
                if at != 0 { return at; }
                let at = m.allocate_zeroed(4096);
                m.ail.places.insert(at, i);
                at
            }
            "allocate_sequence_handle" => {
                let at = m.allocate_zeroed(4096);
                m.ail.music.sequences.push(Sequence::default());
                let i = 0x100 + m.ail.music.sequences.len() - 1;
                m.ail.places.insert(at, i);
                at
            }
            "set_digital_master_volume" => { m.ail.master = p[1] as i32; 0 }
            "digital_master_volume" => m.ail.master as u32,
            "minimum_sample_buffer_size" => 4096,
            "active_sample_count" => m.ail.samples.iter().filter(|s| s.playing).count() as u32,

            _ if slot.is_some_and(|i| i < 0x100) => Self::sample(m, name, slot.unwrap(), p),
            _ if slot.is_some_and(|i| i >= 0x100) => {
                let i = slot.unwrap() - 0x100;
                if name == "init_sequence" {
                    // Die Datei hat keine Längenangabe für alles; ein Stück ist nie größer als 256 KB
                    let file = m.c.slice(p[1], 0x40000).to_vec();
                    return m.ail.music.init(i, &file, p[2]) as u32;
                }
                let music = &mut m.ail.music;
                match name {
                    "start_sequence" => music.start(i),
                    "stop_sequence" => music.stop(i, State::Stopped),
                    "end_sequence" | "release_sequence_handle" => music.stop(i, State::Done),
                    "resume_sequence" => if music.sequences[i].state == State::Stopped { music.sequences[i].state = State::Playing },
                    _ => {
                        let s = &mut music.sequences[i];
                        match name {
                            "sequence_status" => return s.state as u32,
                            "set_sequence_volume" => s.volume.set(p[1].min(127), p[2]),
                            "sequence_volume" => return s.volume.now as u32,
                            "set_sequence_tempo" => s.tempo.set(p[1], p[2]),
                            "sequence_tempo" => return s.tempo.now as u32,
                            "set_sequence_loop_count" => s.repeat = p[1],
                            "sequence_loop_count" => return s.repeat,
                            "register_trigger_callback" => return std::mem::replace(&mut s.trigger_call, p[1]),
                            "set_sequence_user_data" => s.user[p[1] as usize & 7] = p[2],
                            "sequence_user_data" => return s.user[p[1] as usize & 7],
                            _ => m.note(format!("Tonfunktion {name}")),
                        }
                    }
                }
                0
            }
            // Kanäle, die es nicht gibt, gelten als frei
            "sample_status" | "sequence_status" => 2,
            "sample_buffer_ready" => !0,
            _ => { m.note(format!("Tonfunktion {name}")); 0 }
        }
    }

    fn sample(m: &mut Machine, name: &str, i: usize, p: &[u32]) -> u32 {
        if name == "set_sample_file" {
            let head = wave(&mut m.c, p[1]);
            let s = &mut m.ail.samples[i];
            let Some((at, len, rate, bits16, stereo, signed)) = head else { return 0 };
            (s.at, s.len, s.rate, s.bits16, s.stereo, s.signed, s.pos) = (at, len, rate, bits16, stereo, signed, 0.0);
            return 1;
        }
        let s = &mut m.ail.samples[i];
        match name {
            "init_sample" => { *s = Sample { end_call: s.end_call, user: s.user, ..fresh() } }
            "release_sample_handle" => *s = Sample::default(),
            "set_sample_address" => { (s.at, s.len, s.pos, s.streaming) = (p[1], p[2], 0.0, false) }
            "set_sample_type" => { s.bits16 = p[1] & 1 != 0; s.stereo = p[1] & 2 != 0; s.signed = p[2] & 1 != 0 }
            "start_sample" => { s.pos = 0.0; s.playing = s.len > 0; s.paused = false; s.done = !s.playing }
            "stop_sample" => s.paused = true,
            "resume_sample" => s.paused = false,
            "end_sample" => { s.playing = false; s.done = true; s.queue = [None; 2] }
            "set_sample_playback_rate" => s.rate = p[1],
            "sample_playback_rate" => return s.rate,
            "set_sample_volume" => s.volume = p[1] as i32,
            "sample_volume" => return s.volume as u32,
            "set_sample_pan" => s.pan = p[1] as i32,
            "sample_pan" => return s.pan as u32,
            "set_sample_loop_count" => s.loops = p[1],
            "sample_loop_count" => return s.loops,
            "sample_status" => return if !s.playing { 2 } else if s.paused { 8 } else { 4 },
            "set_sample_position" => s.pos = p[1] as f64 / s.frame() as f64,
            "sample_position" => return s.pos as u32 * s.frame(),
            "sample_buffer_ready" => return (0..2).map(|k| (s.next + k) & 1).find(|&k| s.queue[k].is_none()).map_or(!0, |k| k as u32),
            "load_sample_buffer" => {
                let k = p[1] as usize & 1;
                s.queue[k] = Some((p[2], p[3]));
                s.next = k ^ 1;
                if !s.streaming || !s.playing { s.streaming = true; s.playing = true; s.done = false; s.paused = false; s.current = k; s.pos = 0.0 }
            }
            "register_EOS_callback" => return std::mem::replace(&mut s.end_call, p[1]),
            "set_sample_user_data" => s.user[p[1] as usize & 7] = p[2],
            "sample_user_data" => return s.user[p[1] as usize & 7],
            _ => m.note(format!("Tonfunktion {name}")),
        }
        0
    }

    /// Ruft fällige Zeitgeber des Spiels, je Millisekunde einmal.
    pub fn timers(m: &mut Machine) {
        for i in 0..m.ail.timers.len() {
            let t = &mut m.ail.timers[i];
            if !t.on { continue; }
            t.left += 1000.0;
            let mut n = 0;
            while m.ail.timers[i].on && m.ail.timers[i].left >= m.ail.timers[i].period && n < 8 {
                let t = &mut m.ail.timers[i];
                t.left -= t.period;
                n += 1;
                let (at, user) = (t.callback, t.user);
                if m.c.if_ { m.call(at, false, &[user], &[]); }
            }
        }
    }
    /// Meldet dem Spiel, welche Klänge zu Ende sind und welche Marken die Musik erreicht hat.
    pub fn callbacks(m: &mut Machine) {
        for (i, channel, value) in std::mem::take(&mut m.ail.music.triggers) {
            let at = m.ail.music.sequences[i].trigger_call;
            let handle = m.ail.places.iter().find(|(_, &v)| v == 0x100 + i).map_or(0, |(&a, _)| a);
            if at != 0 { m.call(at, false, &[handle, channel, value], &[]) }
        }
        for i in 0..m.ail.samples.len() {
            let s = &mut m.ail.samples[i];
            if !std::mem::take(&mut s.finished) || s.end_call == 0 { continue; }
            let at = s.end_call;
            let handle = m.ail.places.iter().find(|(_, &v)| v == i).map_or(0, |(&a, _)| a);
            m.call(at, false, &[handle], &[]);
        }
    }

    pub fn mix(&mut self, c: &mut Cpu, out: &mut [i32]) {
        self.music.mix(out);
        let master = self.master;
        for s in self.samples.iter_mut().filter(|s| s.playing && !s.paused) {
            let step = s.rate as f64 / RATE as f64;
            let gain = s.volume * master;
            // Miles: 0 ist links, 64 die Mitte, 127 rechts
            let (l, r) = (gain * (127 - s.pan).min(64) / 64, gain * s.pan.min(64) / 64);
            for f in out.chunks_mut(2) {
                let (at, len) = if s.streaming { match s.queue[s.current] { Some(q) => q, None => { s.end(); break; } } } else { (s.at, s.len) };
                let n = len / s.frame();
                if s.pos as u32 >= n {
                    if s.streaming {
                        s.queue[s.current] = None;
                        s.current ^= 1;
                        s.pos = 0.0;
                        if s.queue[s.current].is_none() { s.end(); break; }
                        continue;
                    }
                    if n == 0 || s.loops == 1 { s.end(); break; }
                    if s.loops > 1 { s.loops -= 1 }
                    s.pos = 0.0;
                }
                let i = s.pos as u32;
                let t = s.pos.fract() as f32;
                let next = if i + 1 < n { i + 1 } else { i };
                let (a, b) = (s.read(c, at, i), s.read(c, at, next));
                let mixed = |a: i32, b: i32| a + ((b - a) as f32 * t) as i32;
                f[0] += (mixed(a.0, b.0) as i64 * l as i64 / 16129) as i32;
                f[1] += (mixed(a.1, b.1) as i64 * r as i64 / 16129) as i32;
                s.pos += step;
            }
        }
    }
}

fn fresh() -> Sample { Sample { used: true, rate: 11025, volume: 127, pan: 64, loops: 1, done: true, ..Default::default() } }

impl Sample {
    fn frame(&self) -> u32 { (1 + self.bits16 as u32) * (1 + self.stereo as u32) }
    fn end(&mut self) { self.playing = false; self.done = true; self.finished = true; }
    fn read(&self, c: &mut Cpu, at: u32, i: u32) -> (i32, i32) {
        let a = at + i * self.frame();
        let mut one = |k: u32| if self.bits16 { c.rd16(a + 2 * k) as i16 as i32 } else if self.signed { (c.rd8(a + k) as i8 as i32) << 8 } else { (c.rd8(a + k) as i32 - 128) << 8 };
        let l = one(0);
        (l, if self.stereo { one(1) } else { l })
    }
}

/// Füllt die Struktur, die Miles aus DIG.INI oder MDI.INI liest: Gerät und Treiber (je 128 Bytes), dann
/// Port, IRQ und DMA-Kanäle.
fn read_ini(m: &mut Machine, to: u32, name: u32) -> bool {
    let name = m.c.text(name);
    let Ok(mut f) = m.drives.open(&name, false) else { return false };
    let mut text = [0; 2048];
    let n = f.read(&mut text).unwrap_or(0);
    m.c.write(to, &[0; 280]);
    for line in String::from_utf8_lossy(&text[..n]).lines() {
        let Some((key, value)) = line.trim().split_once(char::is_whitespace) else { continue };
        let value = value.trim();
        let number = match value.strip_suffix(['h', 'H']) { Some(h) => i32::from_str_radix(h, 16).ok(), None => value.parse().ok() }.unwrap_or(-1) as u16;
        match key {
            "DEVICE" => m.c.write(to, &value.as_bytes()[..value.len().min(127)]),
            "DRIVER" => m.c.write(to + 128, &value.as_bytes()[..value.len().min(127)]),
            "IO_ADDR" => m.c.wr16(to + 256, number),
            "IRQ" => m.c.wr16(to + 258, number),
            "DMA_8_BIT" => m.c.wr16(to + 260, number),
            "DMA_16_BIT" => m.c.wr16(to + 262, number),
            _ => {}
        }
    }
    true
}

/// Liest WAV und VOC im Speicher: Daten, Länge, Rate, 16 Bit, stereo, mit Vorzeichen.
fn wave(c: &mut Cpu, at: u32) -> Option<(u32, u32, u32, bool, bool, bool)> {
    if c.slice(at, 4) == b"RIFF" {
        let end = at + 8 + c.rd32(at + 4);
        let (mut p, mut format) = (at + 12, (11025, false, false));
        while p + 8 <= end {
            let (id, len) = (c.rd32(p).to_le_bytes(), c.rd32(p + 4));
            match &id {
                b"fmt " => format = (c.rd32(p + 12), c.rd16(p + 22) == 16, c.rd16(p + 10) == 2),
                b"data" => return Some((p + 8, len, format.0, format.1, format.2, format.1)),
                _ => {}
            }
            p += 8 + len + (len & 1);
        }
    } else if c.slice(at, 8) == b"Creative" {
        let p = at + c.rd16(at + 20) as u32;
        let len = c.rd32(p + 1) & 0xffffff;
        let rate = 1_000_000 / (256 - c.rd8(p + 4) as u32);
        return Some((p + 6, len.saturating_sub(2), rate, false, false, false));
    }
    None
}
