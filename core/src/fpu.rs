// SPDX-FileCopyrightText: 2026 Patrick Pohl
// SPDX-License-Identifier: GPL-3.0-only
//! Der x87. Gerechnet wird mit 64 statt 80 Bit; ganze 64-Bit-Zahlen gehen trotzdem unverändert
//! durch (`whole`), weil manche Programme damit nur Speicher kopieren.

use crate::cpu::{Cpu, Trap};
use std::f64::consts;

#[derive(Default, Clone)]
pub struct Fpu { r: [f64; 8], whole: [Option<i64>; 8], top: usize, sw: u16, cw: u16, used: u8 }

/// Der Zustand zum Speichern; Zahlen als Bits, denn auch unendliche und ungültige kommen vor.
pub type Kept = ([u64; 8], [Option<i64>; 8], usize, u16, u16, u8);

impl Fpu {
    pub fn keep(&self) -> Kept { (self.r.map(f64::to_bits), self.whole, self.top, self.sw, self.cw, self.used) }
    pub fn restore(&mut self, k: Kept) { *self = Fpu { r: k.0.map(f64::from_bits), whole: k.1, top: k.2 & 7, sw: k.3, cw: k.4, used: k.5 } }
    fn i(&self, n: u8) -> usize { (self.top + n as usize) & 7 }
    pub fn st(&self, n: u8) -> f64 { self.r[self.i(n)] }
    fn put(&mut self, n: u8, v: f64) { let i = self.i(n); self.r[i] = v; self.whole[i] = None; self.used |= 1 << i }
    fn push(&mut self, v: f64) { self.top = (self.top + 7) & 7; self.put(0, v) }
    fn pop(&mut self) -> f64 { let v = self.st(0); self.used &= !(1 << self.top); self.top = (self.top + 1) & 7; v }
    fn status(&self) -> u16 { self.sw & !0x3800 | (self.top as u16) << 11 }
    pub fn reset(&mut self) { *self = Fpu { cw: 0x37f, ..Default::default() } }
    fn compare(&mut self, a: f64, b: f64) {
        self.sw &= !0x4500;
        self.sw |= if a.is_nan() || b.is_nan() { 0x4500 } else if a < b { 0x100 } else if a == b { 0x4000 } else { 0 };
    }
    fn round(&self, v: f64) -> f64 { match self.cw >> 10 & 3 { 0 => v.round_ties_even(), 1 => v.floor(), 2 => v.ceil(), _ => v.trunc() } }
    fn precise(&self, v: f64) -> f64 { if self.cw & 0x300 == 0 { v as f32 as f64 } else { v } }
}

fn arith(k: u8, a: f64, b: f64) -> f64 { match k { 0 => a + b, 1 => a * b, 4 => a - b, 5 => b - a, 6 => a / b, _ => b / a } }

fn from80(m: u64, se: u16) -> f64 {
    let e = (se & 0x7fff) as i32;
    let v = if m == 0 { 0.0 } else if e == 0x7fff { if m << 1 == 0 { f64::INFINITY } else { f64::NAN } } else {
        let e = e - 16383 - 63;
        // in zwei Schritten, damit auch sehr kleine Zahlen nicht vorzeitig 0 werden
        m as f64 * 2f64.powi(e / 2) * 2f64.powi(e - e / 2)
    };
    if se & 0x8000 != 0 { -v } else { v }
}
fn to80(v: f64) -> (u64, u16) {
    let b = v.to_bits();
    let s = (b >> 48) as u16 & 0x8000;
    let (e, m) = ((b >> 52) as i32 & 0x7ff, b & ((1 << 52) - 1));
    match e {
        0 if m == 0 => (0, s),
        0 => { let n = m.leading_zeros(); (m << n, s | (16383 - 1022 + 11 - n as i32) as u16) }
        0x7ff => (1 << 63 | m << 11, s | 0x7fff),
        _ => (1 << 63 | m << 11, s | (e - 1023 + 16383) as u16),
    }
}

fn load_int(c: &mut Cpu, v: i64) { c.fpu.push(v as f64); let t = c.fpu.top; c.fpu.whole[t] = Some(v) }
fn to_int(c: &Cpu, lo: f64, hi: f64) -> Option<i64> {
    if let Some(v) = c.fpu.whole[c.fpu.top] { if v as f64 >= lo && v as f64 <= hi { return Some(v); } }
    let v = c.fpu.round(c.fpu.st(0));
    if v >= lo && v <= hi { Some(v as i64) } else { None }
}
fn rd64(c: &mut Cpu, a: u32) -> u64 { c.rd32(a) as u64 | (c.rd32(a.wrapping_add(4)) as u64) << 32 }
fn wr64(c: &mut Cpu, a: u32, v: u64) { c.wr32(a, v as u32); c.wr32(a.wrapping_add(4), (v >> 32) as u32) }

/// `esc` sind die unteren drei Bit des Befehls (D8 bis DF), `m` ist das ganze ModR/M-Byte.
pub fn exec(c: &mut Cpu, esc: u8, m: u8, mem: bool, a: u32) {
    let (k, i) = (m >> 3 & 7, m & 7);
    if mem {
        match (esc, k) {
            (0 | 2 | 4 | 6, _) => {
                let b = match esc { 0 => f32::from_bits(c.rd32(a)) as f64, 2 => c.rd32(a) as i32 as f64, 4 => f64::from_bits(rd64(c, a)), _ => c.rd16(a) as i16 as f64 };
                let v = c.fpu.st(0);
                if k == 2 || k == 3 { c.fpu.compare(v, b); if k == 3 { c.fpu.pop(); } } else { let r = c.fpu.precise(arith(k, v, b)); c.fpu.put(0, r) }
            }
            (1, 0) => { let v = f32::from_bits(c.rd32(a)) as f64; c.fpu.push(v) }
            (1, 2 | 3) => { let v = (c.fpu.st(0) as f32).to_bits(); c.wr32(a, v); if k == 3 { c.fpu.pop(); } }
            (1, 4) => { // FLDENV
                c.fpu.cw = c.rd16(a);
                let sw = c.rd16(a + 4);
                c.fpu.sw = sw;
                c.fpu.top = (sw >> 11 & 7) as usize;
            }
            (1, 5) => c.fpu.cw = c.rd16(a),
            (1, 6) => env(c, a),
            (1, 7) => { let v = c.fpu.cw; c.wr16(a, v) }
            (3, 0) => { let v = c.rd32(a) as i32 as i64; load_int(c, v) }
            (3, 2 | 3) => { let v = to_int(c, i32::MIN as f64, i32::MAX as f64).unwrap_or(i32::MIN as i64); c.wr32(a, v as u32); if k == 3 { c.fpu.pop(); } }
            (7, 0) => { let v = c.rd16(a) as i16 as i64; load_int(c, v) }
            (7, 2 | 3) => { let v = to_int(c, i16::MIN as f64, i16::MAX as f64).unwrap_or(i16::MIN as i64); c.wr16(a, v as u16); if k == 3 { c.fpu.pop(); } }
            (7, 5) => { let v = rd64(c, a) as i64; load_int(c, v) }
            (7, 7) => { let v = to_int(c, -9223372036854775808.0, 9223372036854774784.0).unwrap_or(i64::MIN); wr64(c, a, v as u64); c.fpu.pop(); }
            (3, 5) => { let v = rd64(c, a); let se = c.rd16(a + 8); c.fpu.push(from80(v, se)) }
            (3, 7) => { let (m, se) = to80(c.fpu.st(0)); wr64(c, a, m); c.wr16(a + 8, se); c.fpu.pop(); }
            (5, 0) => { let v = f64::from_bits(rd64(c, a)); c.fpu.push(v) }
            (5, 2 | 3) => { let v = c.fpu.st(0).to_bits(); wr64(c, a, v); if k == 3 { c.fpu.pop(); } }
            (5, 4) => { // FRSTOR
                exec(c, 1, 0x20, true, a);
                for n in 0..8 { let p = a + 28 + n as u32 * 10; let v = rd64(c, p); let se = c.rd16(p + 8); c.fpu.put(n, from80(v, se)); }
            }
            (5, 6) => { // FNSAVE
                env(c, a);
                for n in 0..8 { let (m, se) = to80(c.fpu.st(n)); let p = a + 28 + n as u32 * 10; wr64(c, p, m); c.wr16(p + 8, se); }
                c.fpu.reset();
            }
            (5, 7) => { let v = c.fpu.status(); c.wr16(a, v) }
            _ => c.trap = Some(Trap::BadOpcode(c.eip)),
        }
        return;
    }
    let (t, x) = (c.fpu.st(0), c.fpu.st(i));
    match (esc, k) {
        (0, 2) => c.fpu.compare(t, x),
        (0, 3) => { c.fpu.compare(t, x); c.fpu.pop(); }
        (0, _) => { let r = c.fpu.precise(arith(k, t, x)); c.fpu.put(0, r) }
        (1, 0) => { let w = c.fpu.whole[c.fpu.i(i)]; c.fpu.push(x); let t = c.fpu.top; c.fpu.whole[t] = w; }
        (1, 1) => { let (p, q) = (c.fpu.i(0), c.fpu.i(i)); c.fpu.r.swap(p, q); c.fpu.whole.swap(p, q); }
        (1, 2) => {}
        (1, 4) => match i {
            0 => c.fpu.put(0, -t),
            1 => c.fpu.put(0, t.abs()),
            4 => c.fpu.compare(t, 0.0),
            5 => {
                let empty = c.fpu.used & 1 << c.fpu.top == 0;
                c.fpu.sw &= !0x4700;
                c.fpu.sw |= (t.is_sign_negative() as u16) << 9 | if empty { 0x4100 } else if t.is_nan() { 0x100 } else if t.is_infinite() { 0x500 } else if t == 0.0 { 0x4000 } else { 0x400 };
            }
            _ => c.trap = Some(Trap::BadOpcode(c.eip)),
        },
        (1, 5) => { let v = [1.0, consts::LOG2_10, consts::LOG2_E, consts::PI, consts::LOG10_2, consts::LN_2, 0.0, 0.0][i as usize]; c.fpu.push(v) }
        (1, 6) => match i {
            0 => c.fpu.put(0, t.exp2() - 1.0),
            1 => { let y = c.fpu.st(1); c.fpu.pop(); c.fpu.put(0, y * t.log2()) }
            2 => { c.fpu.put(0, t.tan()); c.fpu.push(1.0); c.fpu.sw &= !0x400 }
            3 => { let y = c.fpu.st(1); c.fpu.pop(); c.fpu.put(0, y.atan2(t)) }
            4 => { let (m, e) = split(t); c.fpu.put(0, e); c.fpu.push(m) }
            5 => remainder(c, true),
            6 => c.fpu.top = (c.fpu.top + 7) & 7,
            _ => c.fpu.top = (c.fpu.top + 1) & 7,
        },
        (1, 7) => match i {
            0 => remainder(c, false),
            1 => { let y = c.fpu.st(1); c.fpu.pop(); c.fpu.put(0, y * (t + 1.0).log2()) }
            2 => { let r = c.fpu.precise(t.sqrt()); c.fpu.put(0, r) }
            3 => { c.fpu.put(0, t.sin()); c.fpu.push(t.cos()); c.fpu.sw &= !0x400 }
            4 => { let r = c.fpu.round(t); c.fpu.put(0, r) }
            5 => { let r = t * 2f64.powi(c.fpu.st(1).trunc().clamp(-3000.0, 3000.0) as i32); c.fpu.put(0, r) }
            6 => { c.fpu.put(0, t.sin()); c.fpu.sw &= !0x400 }
            _ => { c.fpu.put(0, t.cos()); c.fpu.sw &= !0x400 }
        },
        (2, 5) if i == 1 => { let x = c.fpu.st(1); c.fpu.compare(t, x); c.fpu.pop(); c.fpu.pop(); }
        (3, 4) => match i { 2 => c.fpu.sw &= 0x7f00, 3 => c.fpu.reset(), _ => {} },
        (4 | 6, 0 | 1 | 4..=7) => { let r = c.fpu.precise(arith(k, t, x)); c.fpu.put(i, r); if esc == 6 { c.fpu.pop(); } }
        (4, 2) | (5, 4) => c.fpu.compare(t, x),
        (4, 3) | (5, 5) => { c.fpu.compare(t, x); c.fpu.pop(); }
        (6, 3) => { let x = c.fpu.st(1); c.fpu.compare(t, x); c.fpu.pop(); c.fpu.pop(); }
        (5, 0) => { let n = c.fpu.i(i); c.fpu.used &= !(1 << n) }
        (5, 2 | 3) => { let w = c.fpu.whole[c.fpu.top]; c.fpu.put(i, t); let n = c.fpu.i(i); c.fpu.whole[n] = w; if k == 3 { c.fpu.pop(); } }
        (7, 4) if i == 0 => { let v = c.fpu.status() as u32; c.r[0] = c.r[0] & !0xffff | v }
        _ => c.trap = Some(Trap::BadOpcode(c.eip)),
    }
}

fn env(c: &mut Cpu, a: u32) {
    let (cw, sw) = (c.fpu.cw as u32, c.fpu.status() as u32);
    let mut tags = 0;
    for i in 0..8 { if c.fpu.used & 1 << i == 0 { tags |= 3 << (2 * i) } }
    for (i, v) in [cw | 0xffff0000, sw | 0xffff0000, tags | 0xffff0000, 0, 0, 0, 0].into_iter().enumerate() { c.wr32(a + 4 * i as u32, v) }
}
fn split(v: f64) -> (f64, f64) {
    if v == 0.0 || !v.is_finite() { return (v, if v == 0.0 { f64::NEG_INFINITY } else { f64::INFINITY }); }
    let e = v.abs().log2().floor() as i32;
    let m = v * 2f64.powi(-e);
    if m.abs() >= 2.0 { (m / 2.0, (e + 1) as f64) } else if m.abs() < 1.0 { (m * 2.0, (e - 1) as f64) } else { (m, e as f64) }
}
fn remainder(c: &mut Cpu, nearest: bool) {
    let (a, b) = (c.fpu.st(0), c.fpu.st(1));
    let q = if nearest { (a / b).round_ties_even() } else { (a / b).trunc() };
    c.fpu.put(0, if nearest { a - q * b } else { a % b });
    let n = q.abs() as u64;
    c.fpu.sw &= !0x4700;
    c.fpu.sw |= ((n >> 2 & 1) << 8 | (n >> 1 & 1) << 14 | (n & 1) << 9) as u16;
}
