// SPDX-FileCopyrightText: 2026 Patrick Pohl
// SPDX-License-Identifier: GPL-3.0-only
//! Spielmusik: liest die XMIDI-Stücke des Spiels und spielt sie mit nachgebildeten FM-Stimmen (zwei
//! Operatoren wie auf der Sound Blaster Pro). Die Klangfarben stammen aus SOUND\SAMPLE.AD des Spiels.

use crate::ail::RATE;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

const VOICES: usize = 18;
/// Takt, mit dem Miles XMIDI abspielt; Tempoangaben im Stück sind darin schon verrechnet.
const TICKS: f64 = 120.0;
/// Kürzeste und längste Hüllkurvenzeiten des Chips bei Rate 4: Ausklingen über 96 dB und Anschlag.
const DECAY_MS: f64 = 39280.64;
const ATTACK_MS: f64 = 2826.24;

/// Klangfarbe: Transposition, dann Register des Modulators, Rückkopplung, Register des Trägers.
type Timbre = [u8; 12];

#[derive(Clone, Copy, PartialEq, Default)]
enum Stage { Attack, Decay, Sustain, Release, #[default] Off }

#[derive(Clone, Copy, Default)]
struct Operator {
    flags: u8, wave: u8, mult: f64, level: f64,
    attack: f64, decay: f64, sustain: f64, release: f64,
    stage: Stage, down: f64, phase: f64, last: [f64; 2],
}

impl Operator {
    /// r: Register in der Reihenfolge der Klangfarbe; key: Tonhöhenbereich des Chips.
    fn new(r: &[u8], hz: f64, key: u32) -> Operator {
        let offset = if r[0] & 0x10 != 0 { key } else { key >> 2 };
        // Schritte je Abtastwert; Rate 0 steht still
        let speed = |rate: u8, whole: f64| if rate == 0 { 0.0 } else {
            let n = (rate as u32 * 4 + offset).min(60);
            2f64.powi((n >> 2) as i32 - 1) * (4 + (n & 3)) as f64 / 4.0 / whole * 1000.0 / RATE as f64
        };
        let slope = [0.0, 3.0, 1.5, 6.0][r[1] as usize >> 6];
        Operator {
            flags: r[0], wave: r[4] & 3,
            mult: [0.5, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0, 10.0, 10.0, 12.0, 12.0, 15.0, 15.0][r[0] as usize & 15],
            level: slope * (hz / 45.5).log2().max(0.0),
            attack: if r[2] >> 4 == 15 { 1.0 } else { speed(r[2] >> 4, ATTACK_MS) * 6.24 },
            decay: speed(r[2] & 15, DECAY_MS) * 96.0,
            sustain: if r[3] >> 4 == 15 { 93.0 } else { (r[3] >> 4) as f64 * 3.0 },
            release: speed(r[3] & 15, DECAY_MS) * 96.0,
            stage: Stage::Attack, down: 96.0, ..Default::default()
        }
    }
    fn envelope(&mut self) {
        match self.stage {
            Stage::Attack => { self.down -= self.down * self.attack; if self.down < 0.19 { self.down = 0.0; self.stage = Stage::Decay } }
            Stage::Decay => { self.down += self.decay; if self.down >= self.sustain { self.stage = Stage::Sustain } }
            // Ohne Haltebit klingt der Ton gleich weiter aus
            Stage::Sustain => if self.flags & 0x20 == 0 { self.down += self.release },
            Stage::Release => self.down += self.release,
            Stage::Off => {}
        }
        if self.down >= 96.0 && self.stage != Stage::Attack { self.stage = Stage::Off }
    }
    /// Ein Abtastwert zwischen -1 und 1; shift verschiebt die Phase in ganzen Schwingungen.
    fn next(&mut self, step: f64, shift: f64, level: f64, tremolo: f64, vibrato: f64) -> f64 {
        self.envelope();
        self.phase = (self.phase + step * self.mult * if self.flags & 0x40 != 0 { vibrato } else { 1.0 }).fract();
        if self.stage == Stage::Off { self.last = [self.last[1], 0.0]; return 0.0; }
        let p = (self.phase + shift).rem_euclid(1.0);
        let s = (p * std::f64::consts::TAU).sin();
        let s = match self.wave { 0 => s, 1 => s.max(0.0), 2 => s.abs(), _ => if p % 0.5 < 0.25 { s.abs() } else { 0.0 } };
        let down = self.down + self.level + level + if self.flags & 0x80 != 0 { tremolo } else { 0.0 };
        let v = s * 10f64.powf(-down / 20.0);
        self.last = [self.last[1], v];
        v
    }
}

#[derive(Clone, Copy, Default)]
struct Voice {
    sequence: usize, channel: usize, velocity: u8, timbre: Timbre, ops: [Operator; 2],
    /// Halbtöne ohne Tonbeugung, verbleibende Takte bis zum Loslassen, Reihenfolge der Anschläge
    pitch: f64, left: u32, held: bool, down: bool, order: u64,
}
impl Voice { fn silent(&self) -> bool { self.ops[1].stage == Stage::Off && (self.timbre[6] & 1 == 0 || self.ops[0].stage == Stage::Off) } }

#[derive(Serialize, Deserialize, Clone, Copy)]
struct Channel { program: u8, bank: u8, volume: u8, expression: u8, pan: u8, bend: f64, pedal: bool }
impl Default for Channel { fn default() -> Self { Channel { program: 0, bank: 0, volume: 127, expression: 127, pan: 64, bend: 0.0, pedal: false } } }

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq)]
pub enum State { Done = 2, Playing = 4, Stopped = 8 }

#[derive(Serialize, Deserialize, Clone)]
pub struct Sequence {
    events: Vec<u8>, at: usize, wait: u32, loops: Vec<(usize, u8)>,
    channels: [Channel; 16],
    pub state: State, pub user: [u32; 8], pub trigger_call: u32, pub repeat: u32,
    pub volume: Slide, pub tempo: Slide, beat: f64,
}
impl Default for Sequence {
    fn default() -> Self { Sequence { events: vec![], at: 0, wait: 0, loops: vec![], channels: Default::default(), state: State::Done, user: [0; 8], trigger_call: 0, repeat: 1, volume: Slide::to(127.0), tempo: Slide::to(100.0), beat: 0.0 } }
}

/// Wert, der in einer vorgegebenen Zeit auf sein Ziel zuläuft.
#[derive(Serialize, Deserialize, Clone)]
pub struct Slide { pub now: f64, goal: f64, step: f64 }
impl Slide {
    fn to(v: f64) -> Slide { Slide { now: v, goal: v, step: 0.0 } }
    pub fn set(&mut self, goal: u32, ms: u32) {
        self.goal = goal as f64;
        if ms == 0 { self.now = self.goal } else { self.step = (self.goal - self.now).abs() * 1000.0 / ms as f64 / RATE as f64 }
    }
    fn next(&mut self) { if self.now != self.goal { self.now += (self.goal - self.now).clamp(-self.step, self.step) } }
}

#[derive(Serialize, Deserialize, Clone)]
pub struct Music {
    /// Die Klangfarben stehen in einer Datei des Spiels, und Töne klingen nach dem Laden eines Stands einfach neu an.
    #[serde(skip)]
    timbres: HashMap<(u8, u8), Timbre>,
    pub sequences: Vec<Sequence>,
    #[serde(skip)]
    voices: [Voice; VOICES],
    pub master: u32,
    /// Marken im Stück (Controller 119), die das Spiel erfahren will: Sequenz, Kanal, Wert
    pub triggers: Vec<(usize, u32, u32)>,
    order: u64,
    clock: f64,
}
impl Default for Music { fn default() -> Self { Music { timbres: HashMap::new(), sequences: vec![], voices: [Voice::default(); VOICES], master: 127, triggers: vec![], order: 0, clock: 0.0 } } }

impl Music {
    /// Klangfarben: Verzeichnis aus Nummer, Bank und Stelle (6 Bytes), beendet mit Bank 255.
    pub fn load(&mut self, d: &[u8]) {
        for e in d.chunks_exact(6).take_while(|e| e[1] != 0xff) {
            let at = u32::from_le_bytes(e[2..].try_into().unwrap()) as usize;
            if let Some(t) = d.get(at + 2..at + 14) { self.timbres.insert((e[1], e[0]), t.try_into().unwrap()); }
        }
    }
    pub fn known(&self, bank: u8, program: u8) -> bool { self.timbres.contains_key(&(bank, program)) }

    /// Legt das n-te Stück der Datei in die Sequenz.
    pub fn init(&mut self, i: usize, file: &[u8], n: u32) -> bool {
        self.quiet(i);
        let old = &self.sequences[i];
        let (user, trigger_call) = (old.user, old.trigger_call);
        let Some(events) = piece(file, n) else { return false };
        self.sequences[i] = Sequence { events, user, trigger_call, state: State::Stopped, ..Default::default() };
        true
    }
    pub fn start(&mut self, i: usize) {
        self.quiet(i);
        let s = &mut self.sequences[i];
        (s.at, s.wait, s.beat, s.channels, s.state) = (0, 0, 0.0, Default::default(), if s.events.is_empty() { State::Done } else { State::Playing });
        s.loops.clear();
    }
    pub fn stop(&mut self, i: usize, state: State) {
        if self.sequences[i].state == State::Playing || state == State::Done { self.sequences[i].state = state }
        self.quiet(i);
    }
    fn quiet(&mut self, i: usize) { for v in self.voices.iter_mut().filter(|v| v.sequence == i) { release(v) } }

    /// Ein Takt einer Sequenz: Noten loslassen, dann fällige Ereignisse.
    fn tick(&mut self, i: usize) {
        for v in self.voices.iter_mut().filter(|v| v.down && !v.held && v.sequence == i) {
            v.left = v.left.saturating_sub(1);
            if v.left == 0 { if self.sequences[i].channels[v.channel].pedal { v.held = true } else { release(v) } }
        }
        let s = &mut self.sequences[i];
        if s.wait > 0 { s.wait -= 1; if s.wait > 0 { return; } }
        // Die Grenze schützt vor Schleifen ohne Pause
        for _ in 0..4096 {
            let s = &mut self.sequences[i];
            if s.state != State::Playing || s.wait > 0 { return; }
            let mut next = || { let b = s.events.get(s.at).copied().unwrap_or(0xff); s.at += 1; b };
            let status = next();
            if status < 0x80 {
                let mut n = status as u32;
                while s.events.get(s.at).is_some_and(|&b| b < 0x80 && s.events[s.at - 1] == 0x7f) { n += s.events[s.at] as u32; s.at += 1 }
                s.wait = n;
                continue;
            }
            match status {
                0xff => {
                    let kind = next();
                    let n = number(&s.events, &mut s.at) as usize;
                    s.at += n;
                    if kind == 0x2f || s.at >= s.events.len() {
                        if s.repeat == 1 { s.state = State::Done; return; }
                        s.repeat = s.repeat.saturating_sub(1);
                        (s.at, s.wait) = (0, 1);
                        s.loops.clear();
                    }
                }
                0xf0 | 0xf7 => { let n = number(&s.events, &mut s.at) as usize; s.at += n }
                0xc0..=0xdf => { let a = next(); self.message(i, status, a, 0) }
                0x90..=0x9f => {
                    let (note, velocity) = (next(), next());
                    let left = number(&s.events, &mut s.at);
                    self.note(i, status as usize & 15, note, velocity, left);
                }
                _ => { let (a, b) = (next(), next()); self.message(i, status, a, b) }
            }
        }
    }

    pub fn message(&mut self, i: usize, status: u8, a: u8, b: u8) {
        let n = status as usize & 15;
        let Some(s) = self.sequences.get_mut(i) else { return };
        let c = &mut s.channels[n];
        match (status >> 4, a) {
            (0xc, _) => c.program = a,
            (0xe, _) => c.bend = ((b as i32 * 128 + a as i32) - 8192) as f64 / 4096.0,
            (0xb, 7) => c.volume = b,
            (0xb, 10) => c.pan = b,
            (0xb, 11) => c.expression = b,
            (0xb, 64) => {
                c.pedal = b >= 64;
                if b < 64 { for v in self.voices.iter_mut().filter(|v| v.sequence == i && v.channel == n && v.held) { release(v) } }
            }
            (0xb, 114) => c.bank = b,
            // Schleifen: 116 merkt den Anfang und die Zahl der Durchläufe (0 = endlos), 117 springt zurück
            (0xb, 116) => if s.loops.len() < 4 { s.loops.push((s.at, b)) },
            (0xb, 117) => {
                let Some(l) = s.loops.last_mut() else { return };
                if b < 64 || l.1 == 1 { s.loops.pop(); } else { l.1 = l.1.saturating_sub(1); s.at = l.0 }
            }
            (0xb, 119) => self.triggers.push((i, n as u32, b as u32)),
            (0xb, 121) => (c.expression, c.bend, c.pedal) = (127, 0.0, false),
            (0xb, 120 | 123) => for v in self.voices.iter_mut().filter(|v| v.sequence == i && v.channel == n) { release(v) },
            _ => {}
        }
    }

    fn note(&mut self, i: usize, channel: usize, note: u8, velocity: u8, left: u32) {
        let c = self.sequences[i].channels[channel];
        // Kanal 10 ist das Schlagzeug: jede Note hat ihre eigene Klangfarbe in Bank 127
        let drums = channel == 9;
        let key = if drums { (127, note) } else { (c.bank, c.program) };
        let Some(&timbre) = self.timbres.get(&key).or_else(|| self.timbres.get(&(0, key.1)).filter(|_| !drums)) else { return };
        if velocity == 0 { return; }
        let mut pitch = if drums { timbre[0] as i32 } else { note as i32 + timbre[0] as i8 as i32 };
        while pitch > 107 { pitch -= 12 }
        while pitch < 12 { pitch += 12 }
        let hz = hertz(pitch as f64);
        let block = (pitch / 12 - 1).clamp(0, 7) as u32;
        let high = hz / 49716.0 * (1u32 << (20 - block)) as f64 >= 512.0;
        let range = block * 2 + high as u32;
        self.order += 1;
        // Freie Stimme, sonst die am längsten losgelassene, sonst die älteste
        let v = self.voices.iter_mut().min_by_key(|v| (!v.silent(), v.down, v.order)).unwrap();
        *v = Voice {
            sequence: i, channel, velocity, timbre, pitch: pitch as f64, left: left.max(1), held: false, down: true, order: self.order,
            ops: [Operator::new(&timbre[1..6], hz, range), Operator::new(&timbre[7..12], hz, range)],
        };
    }

    pub fn mix(&mut self, out: &mut [i32]) {
        if self.sequences.iter().all(|s| s.state != State::Playing) && self.voices.iter().all(Voice::silent) { return; }
        for f in out.chunks_mut(2) {
            for i in 0..self.sequences.len() {
                let s = &mut self.sequences[i];
                if s.state != State::Playing { continue; }
                s.volume.next();
                s.tempo.next();
                s.beat += TICKS / RATE as f64 * s.tempo.now / 100.0;
                if s.beat >= 1.0 { s.beat -= 1.0; self.tick(i) }
            }
            self.clock += 1.0 / RATE as f64;
            let wobble = |hz: f64| { let p = (self.clock * hz).fract(); if p < 0.5 { 2.0 * p } else { 2.0 - 2.0 * p } };
            let (tremolo, vibrato) = (4.8 * wobble(3.7), 1.0 + 0.0081 * (2.0 * wobble(6.07) - 1.0));
            for v in self.voices.iter_mut().filter(|v| !v.silent()) {
                let s = &self.sequences[v.sequence];
                let c = &s.channels[v.channel];
                // Wie im Treiber von Miles wirkt die Lautstärke auf den Pegel des Chips, nicht auf das Signal
                let loud = c.volume as f64 * c.expression as f64 / 127.0 * s.volume.now / 127.0 * self.master as f64 / 127.0 * (82 + (v.velocity >> 3) as u32 * 3) as f64 / 127.0;
                if loud < 0.5 { continue; }
                let quiet = |r: u8, scaled: bool| { let l = 63.0 - (r & 63) as f64; (63.0 - if scaled { l * (loud / 127.0).min(1.0) } else { l }) * 0.75 };
                let step = hertz(v.pitch + c.bend) / RATE as f64;
                let (feedback, both) = (v.timbre[6] >> 1 & 7, v.timbre[6] & 1 != 0);
                let [m, t] = &mut v.ops;
                let back = if feedback == 0 { 0.0 } else { (m.last[0] + m.last[1]) / 2.0 * 2f64.powi(feedback as i32 - 6) };
                let a = m.next(step, back, quiet(v.timbre[2], both), tremolo, vibrato);
                let b = t.next(step, if both { 0.0 } else { a * 4.0 }, quiet(v.timbre[8], true), tremolo, vibrato);
                let x = (b + if both { a } else { 0.0 }) * 6000.0;
                let pan = c.pan as f64;
                f[0] += (x * (127.0 - pan).min(64.0) / 64.0) as i32;
                f[1] += (x * pan.min(64.0) / 64.0) as i32;
            }
        }
    }
}

fn release(v: &mut Voice) {
    if !v.down { return; }
    (v.down, v.held) = (false, false);
    for o in &mut v.ops { if o.stage != Stage::Off { o.stage = Stage::Release } }
}
fn hertz(note: f64) -> f64 { 440.0 * 2f64.powf((note - 69.0) / 12.0) }
/// Zahl in Siebenergruppen, höchste zuerst.
fn number(d: &[u8], at: &mut usize) -> u32 {
    let mut n = 0;
    while let Some(&b) = d.get(*at) { *at += 1; n = n << 7 | b as u32 & 127; if b < 0x80 { break; } }
    n
}

/// Ereignisse des n-ten FORM XMID.
fn piece(d: &[u8], n: u32) -> Option<Vec<u8>> {
    let size = |at: usize| d.get(at + 4..at + 8).map(|b| u32::from_be_bytes(b.try_into().unwrap()) as usize);
    let (mut at, mut left) = (0, n);
    while at + 12 <= d.len() {
        match (&d[at..at + 4], &d[at + 8..at + 12]) {
            (b"FORM", b"XMID") => {
                let end = at + 8 + size(at)?;
                if left > 0 { left -= 1; at = end + (end & 1); continue; }
                at += 12;
                while at + 8 <= end {
                    let len = size(at)?;
                    if &d[at..at + 4] == b"EVNT" { return d.get(at + 8..at + 8 + len).map(<[u8]>::to_vec) }
                    at += 8 + len + (len & 1);
                }
                return None;
            }
            (b"CAT ", b"XMID") => at += 12,
            (b"FORM", _) => { let l = size(at)?; at += 8 + l + (l & 1) }
            _ => return None,
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn song(events: &[u8]) -> Vec<u8> {
        let mut e = b"EVNT".to_vec();
        e.extend((events.len() as u32).to_be_bytes());
        e.extend(events);
        if events.len() & 1 == 1 { e.push(0) }
        let mut f = b"FORM".to_vec();
        f.extend((e.len() as u32 + 4).to_be_bytes());
        f.extend(b"XMID");
        f.extend(e);
        f
    }
    /// Reiner Sinus: Modulator stumm, Träger ohne Abklingen.
    fn music(events: &[u8]) -> Music {
        let mut m = Music::default();
        let mut d = vec![0, 0, 12, 0, 0, 0, 0, 255, 0, 0, 0, 0];
        d.extend([14, 0, 0, 0x21, 63, 0xf0, 0x0f, 0, 0, 0x21, 0, 0xf0, 0x0f, 0]);
        m.load(&d);
        m.sequences.push(Sequence::default());
        assert!(m.init(0, &song(events), 0));
        m.start(0);
        m
    }

    #[test]
    fn pitch_length_and_end() {
        // Kammerton a, 120 Takte lang, danach noch 60 Takte Stille
        let mut m = music(&[0x90, 69, 127, 120, 127, 53, 0xff, 0x2f, 0]);
        let mut out = vec![0; RATE as usize * 2];
        m.mix(&mut out);
        let left: Vec<i32> = out.iter().step_by(2).copied().collect();
        let rises = left.windows(2).filter(|w| w[0] < 0 && w[1] >= 0).count();
        assert!((436..=441).contains(&rises), "{rises}");
        assert!(left.iter().max().unwrap() > &4000);
        assert!(m.sequences[0].state == State::Playing);
        out.fill(0);
        m.mix(&mut out);
        assert!(m.sequences[0].state == State::Done);
        assert!(out[RATE as usize..].iter().all(|&v| v == 0));
    }
    #[test]
    fn loops_and_volume() {
        // Schleife mit zwei Durchläufen zu je 12 Takten, dann Ende
        let mut m = music(&[0xb0, 116, 2, 0x90, 69, 127, 6, 12, 0xb0, 117, 127, 0xff, 0x2f, 0]);
        let mut out = vec![0; RATE as usize * 2 * 15 / 100];
        m.mix(&mut out);
        assert!(m.sequences[0].state == State::Playing);
        m.mix(&mut out);
        assert!(m.sequences[0].state == State::Done);
        let mut m = music(&[0xb0, 11, 0, 0x90, 69, 127, 120, 120, 0xff, 0x2f, 0]);
        let mut silent = vec![0; 2000];
        m.mix(&mut silent);
        assert!(silent.iter().all(|&v| v == 0));
    }
}
