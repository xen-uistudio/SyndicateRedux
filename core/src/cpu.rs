// SPDX-FileCopyrightText: 2026 Patrick Pohl
// SPDX-License-Identifier: GPL-3.0-only
//! Ein 32-Bit-x86 (486 ohne Seitenverwaltung) als Interpreter. Jeder Befehl wird einmal zerlegt und
//! im Zwischenspeicher gehalten; Schreibzugriffe auf bereits zerlegten Code werfen ihn dort hinaus.

use std::cell::Cell;

pub const EAX: usize = 0;
pub const ECX: usize = 1;
pub const EDX: usize = 2;
pub const EBX: usize = 3;
pub const ESP: usize = 4;
pub const EBP: usize = 5;
pub const ESI: usize = 6;
pub const EDI: usize = 7;
pub const ES: usize = 0;
pub const CS: usize = 1;
pub const SS: usize = 2;
pub const DS: usize = 3;
pub const FS: usize = 4;
pub const GS: usize = 5;

/// Warum der Prozessor angehalten hat.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Trap {
    /// Die Zahl der Befehle ist verbraucht.
    Budget,
    Int(u8),
    /// Unser eigener Befehl `0F 3F nn nn`.
    Hook(u16),
    In { port: u16, size: u8 },
    Out { port: u16, size: u8, value: u32 },
    /// Selektor laden: Segment, Selektor.
    Halt,
    BadAddress(u32),
    BadOpcode(u32),
    Divide,
}

type Exec = fn(&mut Cpu, &Op);

#[derive(Clone)]
pub struct Op {
    f: Exec,
    at: Cell<u32>,
    next: u32,
    disp: u32,
    imm: u32,
    base: u8,
    index: u8,
    scale: u8,
    seg: u8,
    /// Register als Byte-Abstand in `r`.
    reg: u8,
    rm: u8,
    mem: bool,
    rep: u8,
    x: u8,
    a16: bool,
}

pub struct Cpu {
    /// 8 Register; der neunte Platz ist immer 0 und steht für „kein Register“.
    pub r: [u32; 9],
    pub eip: u32,
    pub cf: bool,
    pub of: bool,
    pub af: bool,
    pub df: bool,
    pub if_: bool,
    z: u32,
    s: u32,
    pub sel: [u16; 6],
    pub base: [u32; 6],
    /// Basen aller Selektoren, nach Nummer (Selektor >> 3).
    pub desc: Vec<u32>,
    pub fpu: crate::fpu::Fpu,
    pub mem: Vec<u8>,
    limit: u32,
    lines: Vec<u8>,
    /// Je 4 KB: hier wurde geschrieben, seit zuletzt jemand nachsah. Ein Zugriff über die Grenze zählt nur beim Anfang.
    pub dirty: Vec<u8>,
    cache: Vec<Op>,
    pub trap: Option<Trap>,
    pub count: u64,
    /// Befehle, die eine Abkürzung zusätzlich erledigt hat.
    extra: u64,
    /// Benutzt die Abkürzung `span`; nur zum Vergleichen abschaltbar.
    pub shortcuts: bool,
    /// Stellen im Spiel, vor denen wir eingreifen.
    breaks: std::collections::HashMap<u32, u16>,
}

const CACHE: usize = 1 << 16;
const NONE: u8 = 8;

pub trait W: Copy {
    const BITS: u32;
    const MASK: u32;
    const SIGN: u32;
    fn sx(v: u32) -> u32;
}
impl W for u8 { const BITS: u32 = 8; const MASK: u32 = 0xff; const SIGN: u32 = 0x80; #[inline(always)] fn sx(v: u32) -> u32 { v as i8 as u32 } }
impl W for u16 { const BITS: u32 = 16; const MASK: u32 = 0xffff; const SIGN: u32 = 0x8000; #[inline(always)] fn sx(v: u32) -> u32 { v as i16 as u32 } }
impl W for u32 { const BITS: u32 = 32; const MASK: u32 = !0; const SIGN: u32 = 1 << 31; #[inline(always)] fn sx(v: u32) -> u32 { v } }

impl Cpu {
    pub fn new(size: usize) -> Cpu {
        let empty = Op { f: bad, at: Cell::new(!0), next: 0, disp: 0, imm: 0, base: NONE, index: NONE, scale: 0, seg: DS as u8, reg: 0, rm: 0, mem: false, rep: 0, x: 0, a16: false };
        Cpu {
            r: [0; 9], eip: 0, cf: false, of: false, af: false, df: false, if_: true, z: 1, s: 0,
            sel: [0; 6], base: [0; 6], desc: vec![0; 8192], fpu: Default::default(),
            mem: vec![0; size + 16], limit: size as u32 - 8, lines: vec![0; (size >> 6) + 2], dirty: vec![0; (size >> 12) + 1],
            cache: vec![empty; CACHE], trap: None, count: 0, extra: 0, shortcuts: true, breaks: Default::default(),
        }
    }

    // ---- Speicher ----

    #[inline(always)]
    pub fn rd<T: W>(&mut self, a: u32) -> u32 {
        if a > self.limit { return self.fault(a); }
        // SAFETY: a + 4 liegt innerhalb von mem (limit ist die Größe weniger 8)
        unsafe {
            let p = self.mem.as_ptr().add(a as usize);
            match T::BITS { 8 => *p as u32, 16 => (p as *const u16).read_unaligned() as u32, _ => (p as *const u32).read_unaligned() }
        }
    }
    #[inline(always)]
    pub fn wr<T: W>(&mut self, a: u32, v: u32) {
        if a > self.limit { self.fault(a); return; }
        // SAFETY: wie in rd; lines hat zwei Einträge mehr als Zeilen
        unsafe {
            let p = self.mem.as_mut_ptr().add(a as usize);
            match T::BITS { 8 => *p = v as u8, 16 => (p as *mut u16).write_unaligned(v as u16), _ => (p as *mut u32).write_unaligned(v) }
            *self.dirty.as_mut_ptr().add(a as usize >> 12) = 1;
            if (self.lines.as_ptr().add(a as usize >> 6) as *const u16).read_unaligned() != 0 { self.changed(a, 4); }
        }
    }
    #[cold]
    #[inline(never)]
    fn fault(&mut self, a: u32) -> u32 {
        if self.trap.is_none() { self.trap = Some(Trap::BadAddress(a)); }
        0
    }
    #[cold]
    #[inline(never)]
    pub fn changed(&mut self, a: u32, len: u32) {
        if len > 4096 {
            for op in &self.cache { op.at.set(!0); }
            return;
        }
        for e in a.saturating_sub(15)..a + len {
            let at = &self.cache[e as usize & (CACHE - 1)].at;
            if at.get() == e { at.set(!0); }
        }
    }
    pub fn rd8(&mut self, a: u32) -> u8 { self.rd::<u8>(a) as u8 }
    pub fn rd16(&mut self, a: u32) -> u16 { self.rd::<u16>(a) as u16 }
    pub fn rd32(&mut self, a: u32) -> u32 { self.rd::<u32>(a) }
    pub fn wr8(&mut self, a: u32, v: u8) { self.wr::<u8>(a, v as u32) }
    pub fn wr16(&mut self, a: u32, v: u16) { self.wr::<u16>(a, v as u32) }
    pub fn wr32(&mut self, a: u32, v: u32) { self.wr::<u32>(a, v) }
    /// Liest, ohne den Prozessor bei falscher Adresse anzuhalten.
    pub fn peek(&self, a: u32) -> u32 { self.slice(a, 4).try_into().map_or(0, u32::from_le_bytes) }
    /// Schreibt am Stück, etwa beim Laden von Dateien.
    pub fn write(&mut self, a: u32, data: &[u8]) {
        if a as usize + data.len() > self.limit as usize { self.fault(a); return; }
        self.mem[a as usize..a as usize + data.len()].copy_from_slice(data);
        self.dirty[a as usize >> 12..(a as usize + data.len() + 4095) >> 12].fill(1);
        self.changed(a, data.len() as u32);
    }
    /// Legt eine Speicherseite zurück, ohne sie als geändert zu melden; zerlegter Code bleibt, solange er derselbe ist.
    pub fn put(&mut self, a: u32, data: &[u8]) {
        let range = a as usize..a as usize + data.len();
        let code = self.lines[range.start >> 6..=range.end >> 6].iter().any(|&l| l != 0) && self.mem[range.clone()] != *data;
        self.mem[range].copy_from_slice(data);
        if code { self.changed(a, data.len() as u32); }
    }
    pub fn slice(&self, a: u32, len: usize) -> &[u8] {
        let a = (a as usize).min(self.limit as usize);
        &self.mem[a..(a + len).min(self.limit as usize)]
    }
    /// Text bis zum Nullbyte.
    pub fn text(&self, a: u32) -> String {
        self.slice(a, 512).iter().take_while(|&&b| b != 0).map(|&b| b as char).collect()
    }

    // ---- Register ----

    #[inline(always)]
    fn reg<T: W>(&self, off: u8) -> u32 {
        // SAFETY: off kommt aus dem Zerleger und liegt mit seiner Breite in den 36 Byte von r
        unsafe {
            let p = (self.r.as_ptr() as *const u8).add(off as usize);
            match T::BITS { 8 => *p as u32, 16 => *(p as *const u16) as u32, _ => *(p as *const u32) }
        }
    }
    #[inline(always)]
    fn set<T: W>(&mut self, off: u8, v: u32) {
        // SAFETY: wie in reg
        unsafe {
            let p = (self.r.as_mut_ptr() as *mut u8).add(off as usize);
            match T::BITS { 8 => *p = v as u8, 16 => *(p as *mut u16) = v as u16, _ => *(p as *mut u32) = v }
        }
    }
    #[inline(always)]
    fn offset(&self, o: &Op) -> u32 {
        // SAFETY: base und index sind höchstens 8
        let v = unsafe { self.r.get_unchecked(o.base as usize).wrapping_add(self.r.get_unchecked(o.index as usize) << o.scale) }.wrapping_add(o.disp);
        if o.a16 { v & 0xffff } else { v }
    }
    #[inline(always)]
    pub(crate) fn ea(&self, o: &Op) -> u32 {
        // SAFETY: seg ist höchstens 5
        self.offset(o).wrapping_add(unsafe { *self.base.get_unchecked(o.seg as usize) })
    }
    #[inline(always)]
    fn rm<T: W>(&mut self, o: &Op) -> u32 { if o.mem { let a = self.ea(o); self.rd::<T>(a) } else { self.reg::<T>(o.rm) } }
    #[inline(always)]
    fn set_rm<T: W>(&mut self, o: &Op, v: u32) { if o.mem { let a = self.ea(o); self.wr::<T>(a, v) } else { self.set::<T>(o.rm, v) } }

    #[inline(always)]
    pub fn push(&mut self, v: u32) {
        let sp = self.r[ESP].wrapping_sub(4);
        self.wr::<u32>(sp.wrapping_add(self.base[SS]), v);
        self.r[ESP] = sp;
    }
    #[inline(always)]
    pub fn pop(&mut self) -> u32 {
        let sp = self.r[ESP];
        let v = self.rd::<u32>(sp.wrapping_add(self.base[SS]));
        self.r[ESP] = sp.wrapping_add(4);
        v
    }
    fn pushw(&mut self, v: u32) {
        let sp = self.r[ESP].wrapping_sub(2);
        self.wr::<u16>(sp.wrapping_add(self.base[SS]), v);
        self.r[ESP] = sp;
    }
    fn popw(&mut self) -> u32 {
        let sp = self.r[ESP];
        let v = self.rd::<u16>(sp.wrapping_add(self.base[SS]));
        self.r[ESP] = sp.wrapping_add(2);
        v
    }
    pub fn load_seg(&mut self, seg: usize, sel: u32) {
        self.sel[seg] = sel as u16;
        self.base[seg] = self.desc[(sel as usize & 0xffff) >> 3];
    }

    // ---- Merker ----

    #[inline(always)]
    fn zf(&self) -> bool { self.z == 0 }
    #[inline(always)]
    fn sf(&self) -> bool { (self.s as i32) < 0 }
    #[inline(always)]
    fn pf(&self) -> bool { (self.z as u8).count_ones() & 1 == 0 }
    #[inline(always)]
    fn result<T: W>(&mut self, v: u32) { self.z = T::sx(v); self.s = self.z; }
    pub fn flags(&self) -> u32 {
        self.cf as u32 | 2 | (self.pf() as u32) << 2 | (self.af as u32) << 4 | (self.zf() as u32) << 6 | (self.sf() as u32) << 7
            | (self.if_ as u32) << 9 | (self.df as u32) << 10 | (self.of as u32) << 11
    }
    pub fn set_flags(&mut self, f: u32) {
        self.cf = f & 1 != 0;
        self.af = f & 0x10 != 0;
        self.z = if f & 0x40 != 0 { 0 } else if f & 4 != 0 { 0x100 } else { 1 };
        self.s = (f & 0x80) << 24;
        self.if_ = f & 0x200 != 0;
        self.df = f & 0x400 != 0;
        self.of = f & 0x800 != 0;
    }
    #[inline(always)]
    fn cond(&self, c: u8) -> bool {
        let v = match c >> 1 {
            0 => self.of,
            1 => self.cf,
            2 => self.zf(),
            3 => self.cf || self.zf(),
            4 => self.sf(),
            5 => self.pf(),
            6 => self.sf() != self.of,
            _ => self.zf() || self.sf() != self.of,
        };
        v != (c & 1 != 0)
    }

    #[inline(always)]
    fn alu<T: W>(&mut self, k: u8, a: u32, b: u32) -> u32 {
        match k {
            0 | 2 => {
                let c = (k == 2 && self.cf) as u64;
                let w = a as u64 + b as u64 + c;
                let v = w as u32 & T::MASK;
                self.cf = w >> T::BITS != 0;
                self.of = (a ^ v) & (b ^ v) & T::SIGN != 0;
                self.af = (a ^ b ^ v) & 0x10 != 0;
                self.result::<T>(v);
                v
            }
            1 | 4 | 6 => {
                let v = match k { 1 => a | b, 4 => a & b, _ => a ^ b };
                self.cf = false;
                self.of = false;
                self.af = false;
                self.result::<T>(v);
                v
            }
            _ => {
                let c = (k == 3 && self.cf) as u64;
                let w = (a as u64).wrapping_sub(b as u64).wrapping_sub(c);
                let v = w as u32 & T::MASK;
                self.cf = w >> 63 != 0;
                self.of = (a ^ b) & (a ^ v) & T::SIGN != 0;
                self.af = (a ^ b ^ v) & 0x10 != 0;
                self.result::<T>(v);
                v
            }
        }
    }
    fn shift<T: W>(&mut self, k: u8, a: u32, n: u32) -> u32 {
        let n = n & 31;
        if n == 0 { return a; }
        let bits = T::BITS;
        let top = |v: u32| v & T::SIGN != 0;
        match k {
            0 | 1 => {
                let m = n % bits;
                let v = if m == 0 { a } else if k == 0 { (a << m | a >> (bits - m)) & T::MASK } else { (a >> m | a << (bits - m)) & T::MASK };
                if k == 0 { self.cf = v & 1 != 0; self.of = top(v) != self.cf; } else { self.cf = top(v); self.of = top(v) != (v & T::SIGN >> 1 != 0); }
                v
            }
            2 | 3 => {
                let mut v = a;
                for _ in 0..n % (bits + 1) {
                    let c = self.cf as u32;
                    if k == 2 { self.cf = top(v); v = (v << 1 | c) & T::MASK; } else { self.cf = v & 1 != 0; v = v >> 1 | c << (bits - 1); }
                }
                self.of = if k == 2 { top(v) != self.cf } else { top(v) != (v & T::SIGN >> 1 != 0) };
                v
            }
            4 | 6 => {
                let w = (a as u64) << n;
                let v = w as u32 & T::MASK;
                self.cf = w >> bits & 1 != 0;
                self.of = top(v) != self.cf;
                self.result::<T>(v);
                v
            }
            5 => {
                let v = if n >= bits { 0 } else { a >> n };
                self.cf = n <= bits && (a as u64) >> (n - 1) & 1 != 0;
                self.of = top(a);
                self.result::<T>(v);
                v
            }
            _ => {
                let w = T::sx(a) as i32 as i64;
                let v = (w >> n) as u32 & T::MASK;
                self.cf = w >> (n - 1) & 1 != 0;
                self.of = false;
                self.result::<T>(v);
                v
            }
        }
    }

    // ---- Ausführung ----

    /// Führt höchstens `n` Befehle aus. `eip` steht danach hinter dem Befehl, der angehalten hat.
    pub fn run(&mut self, n: u32) -> Trap {
        for i in 0..n {
            let e = self.eip;
            // SAFETY: der Platz liegt in cache, dessen Speicher nie neu angelegt wird; die Befehle ändern
            // darin nur `at`, eine Cell
            let op = unsafe { &*self.cache.as_ptr().add(e as usize & (CACHE - 1)) };
            if op.at.get() != e { self.decode(e); }
            self.eip = op.next;
            (op.f)(self, op);
            if self.trap.is_some() {
                self.count += i as u64 + 1 + std::mem::take(&mut self.extra);
                let t = self.trap.take().unwrap();
                if matches!(t, Trap::BadAddress(_) | Trap::Divide) { self.eip = e; }
                return t;
            }
        }
        self.count += n as u64 + std::mem::take(&mut self.extra);
        Trap::Budget
    }

    /// Hält vor dem Befehl an `at` mit `Trap::Hook(id)` an; weiter geht es mit `pass`.
    pub fn stop_at(&mut self, at: u32, id: u16) { self.breaks.insert(at, id); self.changed(at, 1); }
    /// Nimmt den Haltepunkt an `at` wieder weg.
    pub fn go_on(&mut self, at: u32) { self.breaks.remove(&at); self.changed(at, 1); }
    /// Führt den Befehl aus, vor dem `stop_at` angehalten hat.
    pub fn pass(&mut self) -> Trap {
        let at = self.eip;
        if at >= self.limit - 16 { return Trap::BadAddress(at); }
        let op = Decoder { mem: &self.mem, pos: at as usize }.op(at);
        self.eip = op.next;
        (op.f)(self, &op);
        self.count += 1 + std::mem::take(&mut self.extra);
        let Some(t) = self.trap.take() else { return Trap::Budget };
        if matches!(t, Trap::BadAddress(_) | Trap::Divide) { self.eip = at; }
        t
    }

    fn decode(&mut self, at: u32) {
        if at >= self.limit - 16 {
            self.trap = Some(Trap::BadAddress(at));
            self.cache[at as usize & (CACHE - 1)] = Op { f: |_, _| {}, at: Cell::new(!0), next: at, ..self.cache[0].clone() };
            return;
        }
        let mut op = Decoder { mem: &self.mem, pos: at as usize }.op(at);
        if let Some(&id) = self.breaks.get(&at) { op.imm = id as u32; op.next = at; op.f = |c, o| c.trap = Some(Trap::Hook(o.imm as u16)); self.lines[at as usize >> 6] = 1; self.cache[at as usize & (CACHE - 1)] = op; return; }
        for l in at >> 6..=(op.next - 1) >> 6 { self.lines[l as usize] = 1; }
        if let Some(fast) = self.shortcuts.then(|| span(&self.mem, at)).flatten() { op = Op { at: op.at, ..fast }; for l in at >> 6..=(op.next - 1) >> 6 { self.lines[l as usize] = 1; } }
        self.cache[at as usize & (CACHE - 1)] = op;
    }
}

// ---- Abkürzung für die Texturen ----

/// Die ausgerollte Schleife, mit der das Spiel seine Texturen malt: 16-mal ein Bildpunkt aus acht Befehlen. Mehr als die
/// Hälfte der ganzen Rechenzeit steckt darin, darum läuft sie hier am Stück, mit genau demselben Ergebnis in Registern,
/// Merkern und Speicher. Der Einstieg geht bei jedem der 16 Punkte. Liefert `None`, wenn an `at` etwas anderes steht.
fn span(mem: &[u8], at: u32) -> Option<Op> {
    // mov bl,dl; mov ah,ch; add ecx,ebp; mov al,[ebx]; adc edx,esi; mov al,[eax+Tabelle]; adc bh,[esp+Schritt]; mov [edi+n],al
    const HEAD: [u8; 12] = [0x8a, 0xda, 0x8a, 0xe5, 0x03, 0xcd, 0x8a, 0x03, 0x13, 0xd6, 0x8a, 0x80];
    let m = |a: usize, n: usize| mem.get(a..a + n);
    let word = |a: usize| m(a, 4).map(|b| u32::from_le_bytes(b.try_into().unwrap()));
    let mut p = at as usize;
    if m(p, 12)? != HEAD { return None; }
    let (table, step) = (word(p + 12)?, word(p + 19)?);
    let mut first = None;
    loop {
        if m(p, 12)? != HEAD || word(p + 12)? != table || m(p + 16, 3)? != [0x12, 0xbc, 0x24] || word(p + 19)? != step || mem[p + 23] != 0x88 { return None; }
        let n = match mem[p + 24] { 0x07 => { p += 25; 0 } 0x47 => { p += 26; mem[p - 1] } _ => return None };
        let start = *first.get_or_insert(n);
        if n > 15 || p > at as usize + 26 * 16 { return None; }
        if n == 15 {
            // add edi,16; sub [esp+Rest],16; jg Anfang
            if m(p, 6)? != [0x83, 0xc7, 0x10, 0x83, 0xac, 0x24] || mem[p + 10] != 0x10 || m(p + 11, 2)? != [0x0f, 0x8f] { return None; }
            let (left, back) = (word(p + 6)?, word(p + 13)?);
            let next = p as u32 + 17;
            // die Schleife muss beim Punkt 0 beginnen
            if m(next.wrapping_add(back) as usize, 12)? != HEAD || next.wrapping_add(back) + 25 + 26 * 15 != p as u32 { return None; }
            return Some(Op { f: draw_span, at: Cell::new(at), next, disp: step, imm: table, base: NONE, index: NONE, scale: 0, seg: SS as u8, reg: 0, rm: 0, mem: false, rep: 0, x: start, a16: false }).map(|o| Op { base: ESP as u8, disp: o.disp | left << 16, ..o }).filter(|_| step < 1 << 16 && left < 1 << 16);
        }
    }
}
fn draw_span(c: &mut Cpu, o: &Op) {
    let (data, stack) = (c.base[DS], c.base[SS].wrapping_add(c.r[ESP]));
    let (step, left) = (stack.wrapping_add(o.disp & 0xffff), stack.wrapping_add(o.disp >> 16));
    let (mut eax, mut ebx, mut ecx, mut edx, mut edi) = (c.r[EAX], c.r[EBX], c.r[ECX], c.r[EDX], c.r[EDI]);
    let (ebp, esi, add) = (c.r[EBP], c.r[ESI], c.rd::<u8>(step));
    let table = data.wrapping_add(o.imm);
    let mut n = o.x as u32;
    loop {
        for i in n..16 {
            eax = eax & 0xffff_0000 | ecx & 0xff00;
            ebx = ebx & !0xff | edx & 0xff;
            let (v, k) = ecx.overflowing_add(ebp);
            ecx = v;
            eax |= c.rd::<u8>(data.wrapping_add(ebx));
            let sum = edx as u64 + esi as u64 + k as u64;
            edx = sum as u32;
            let texel = c.rd::<u8>(table.wrapping_add(eax));
            eax = eax & !0xff | texel;
            ebx = ebx & 0xffff_00ff | ((ebx >> 8) + add + (sum >> 32) as u32 & 0xff) << 8;
            c.wr::<u8>(data.wrapping_add(edi).wrapping_add(i), texel);
        }
        edi = edi.wrapping_add(16);
        let rest = c.rd::<u32>(left);
        c.extra += (16 - n as u64) * 8 + 3;
        let rest = c.alu::<u32>(5, rest, 16);
        c.wr::<u32>(left, rest);
        n = 0;
        if c.cond(14) || c.trap.is_some() { break; }
    }
    (c.r[EAX], c.r[EBX], c.r[ECX], c.r[EDX], c.r[EDI]) = (eax, ebx, ecx, edx, edi);
    c.extra -= 1; // den einen zählt `run`
}

// ---- Zerlegen ----

struct Decoder<'a> { mem: &'a [u8], pos: usize }

/// Wählt die Fassung eines Befehls nach der Breite: Byte, 16 oder 32 Bit.
macro_rules! sized {
    ($wide:expr, $o16:expr, $f:ident) => { if !$wide { $f::<u8> as Exec } else if $o16 { $f::<u16> as Exec } else { $f::<u32> as Exec } };
}
macro_rules! alus {
    ($k:expr, $f:ident, $t:ty) => { match $k { 0 => $f::<$t, 0> as Exec, 1 => $f::<$t, 1>, 2 => $f::<$t, 2>, 3 => $f::<$t, 3>, 4 => $f::<$t, 4>, 5 => $f::<$t, 5>, 6 => $f::<$t, 6>, _ => $f::<$t, 7> } };
}
macro_rules! alu_sized {
    ($k:expr, $wide:expr, $o16:expr, $f:ident) => { if !$wide { alus!($k, $f, u8) } else if $o16 { alus!($k, $f, u16) } else { alus!($k, $f, u32) } };
}
macro_rules! conds {
    ($c:expr, $f:ident) => { match $c & 15 { 0 => $f::<0> as Exec, 1 => $f::<1>, 2 => $f::<2>, 3 => $f::<3>, 4 => $f::<4>, 5 => $f::<5>, 6 => $f::<6>, 7 => $f::<7>, 8 => $f::<8>, 9 => $f::<9>, 10 => $f::<10>, 11 => $f::<11>, 12 => $f::<12>, 13 => $f::<13>, 14 => $f::<14>, _ => $f::<15> } };
}

fn place(i: u8, wide: bool) -> u8 { if wide { i * 4 } else { (i & 3) * 4 + (i >> 2) } }

impl Decoder<'_> {
    fn b(&mut self) -> u8 { self.pos += 1; self.mem[self.pos - 1] }
    fn w(&mut self) -> u32 { self.b() as u32 | (self.b() as u32) << 8 }
    fn d(&mut self) -> u32 { self.w() | self.w() << 16 }
    fn sb(&mut self) -> u32 { self.b() as i8 as u32 }
    fn z(&mut self, o16: bool) -> u32 { if o16 { self.w() } else { self.d() } }

    /// ModR/M mit SIB und Abstand; liefert die Zahl im mittleren Feld.
    fn modrm(&mut self, o: &mut Op, seg: Option<u8>, reg_wide: bool, rm_wide: bool) -> u8 {
        let m = self.b();
        let (md, reg, rm) = (m >> 6, m >> 3 & 7, m & 7);
        o.reg = place(reg, reg_wide);
        if md == 3 { o.rm = place(rm, rm_wide); return reg; }
        o.mem = true;
        let mut stack = false;
        if o.a16 {
            (o.base, o.index) = [(3, 6), (3, 7), (5, 6), (5, 7), (6, NONE), (7, NONE), (5, NONE), (3, NONE)][rm as usize];
            stack = matches!(rm, 2 | 3 | 6);
            if md == 0 && rm == 6 { o.base = NONE; o.disp = self.w(); stack = false; }
        } else {
            o.base = rm;
            if rm == 4 {
                let s = self.b();
                o.scale = s >> 6;
                o.index = if s >> 3 & 7 == 4 { NONE } else { s >> 3 & 7 };
                o.base = s & 7;
            }
            if o.base == 5 && md == 0 { o.base = NONE; o.disp = self.d(); }
            stack |= o.base == 4 || o.base == 5;
        }
        match md { 1 => o.disp = self.sb(), 2 => o.disp = self.z(o.a16), _ => {} }
        o.seg = seg.unwrap_or(if stack { SS } else { DS } as u8);
        reg
    }

    fn op(mut self, at: u32) -> Op {
        let mut o = Op { f: bad, at: Cell::new(at), next: 0, disp: 0, imm: 0, base: NONE, index: NONE, scale: 0, seg: DS as u8, reg: 0, rm: 0, mem: false, rep: 0, x: 0, a16: false };
        let (mut seg, mut o16) = (None, false);
        let c = loop {
            match self.b() {
                0x26 => seg = Some(ES as u8), 0x2e => seg = Some(CS as u8), 0x36 => seg = Some(SS as u8), 0x3e => seg = Some(DS as u8),
                0x64 => seg = Some(FS as u8), 0x65 => seg = Some(GS as u8),
                0x66 => o16 = true, 0x67 => o.a16 = true, 0xf0 => {}, c @ (0xf2 | 0xf3) => o.rep = c,
                c => break c,
            }
            if self.pos as u32 > at + 14 { break 0xd6; }
        };
        if let Some(s) = seg { o.seg = s; }
        let wide = c & 1 != 0;
        o.x = c;
        match c {
            0x00..=0x3f if c & 7 < 6 => {
                let k = c >> 3;
                match c & 7 {
                    0 | 1 => { self.modrm(&mut o, seg, wide, wide); o.f = if o.mem { alu_sized!(k, wide, o16, alu_mr) } else { alu_sized!(k, wide, o16, alu_rr) }; }
                    2 | 3 => { self.modrm(&mut o, seg, wide, wide); o.f = alu_sized!(k, wide, o16, alu_rm); }
                    _ => { o.imm = if wide { self.z(o16) } else { self.b() as u32 }; o.f = alu_sized!(k, wide, o16, alu_ri); }
                }
            }
            0x06 | 0x0e | 0x16 | 0x1e => { o.x = c >> 3; o.f = if o16 { push_seg16 } else { push_seg }; }
            0x07 | 0x17 | 0x1f => { o.x = c >> 3; o.f = if o16 { pop_seg16 } else { pop_seg }; }
            0x27 | 0x2f | 0x37 | 0x3f => o.f = decimal,
            0x0f => self.two(&mut o, seg, o16),
            0x40..=0x4f => { o.rm = (c & 7) * 4; o.x = (c >= 0x48) as u8; o.f = if o16 { inc_dec::<u16> } else if c < 0x48 { inc_r } else { dec_r }; }
            0x50..=0x57 => { o.reg = c & 7; o.f = if o16 { push_r16 } else { push_r }; }
            0x58..=0x5f => { o.reg = c & 7; o.f = if o16 { pop_r16 } else { pop_r }; }
            0x60 => o.f = pusha,
            0x61 => o.f = popa,
            0x68 => { o.imm = self.z(o16); o.f = if o16 { push_i16 } else { push_i }; }
            0x6a => { o.imm = self.sb(); o.f = if o16 { push_i16 } else { push_i }; }
            0x69 | 0x6b => {
                self.modrm(&mut o, seg, true, true);
                o.imm = if c == 0x6b { self.sb() } else { self.z(o16) };
                o.f = if o16 { imul3::<u16> } else { imul3::<u32> };
            }
            0x70..=0x7f => { o.imm = self.sb(); o.f = conds!(c, jcc); }
            0x80..=0x83 => {
                let k = self.modrm(&mut o, seg, wide, wide);
                o.imm = if c == 0x81 { self.z(o16) } else { self.sb() };
                o.f = alu_sized!(k, wide, o16, alu_mi);
            }
            0x84 | 0x85 => { self.modrm(&mut o, seg, wide, wide); o.f = sized!(wide, o16, test_rm); }
            0x86 | 0x87 => { self.modrm(&mut o, seg, wide, wide); o.f = sized!(wide, o16, xchg); }
            0x88 | 0x89 => { self.modrm(&mut o, seg, wide, wide); o.f = if o.mem { sized!(wide, o16, mov_mr) } else { sized!(wide, o16, mov_rmr) }; }
            0x8a | 0x8b => { self.modrm(&mut o, seg, wide, wide); o.f = if o.mem { sized!(wide, o16, mov_rm) } else { sized!(wide, o16, mov_rr) }; }
            0x8c => { o.x = self.modrm(&mut o, seg, true, true); o.f = mov_from_seg; }
            0x8e => { o.x = self.modrm(&mut o, seg, true, true); o.f = mov_to_seg; }
            0x8d => { self.modrm(&mut o, seg, true, true); o.f = if o16 { lea::<u16> } else { lea::<u32> }; }
            0x8f => { self.modrm(&mut o, seg, true, true); o.f = if o16 { bad } else { pop_rm }; }
            0x90 => o.f = |_, _| {},
            0x91..=0x97 => { o.rm = (c & 7) * 4; o.f = if o16 { xchg::<u16> } else { xchg::<u32> }; }
            0x98 => o.f = if o16 { |c, _| c.set::<u16>(0, c.r[EAX] as i8 as u32) } else { |c, _| c.r[EAX] = c.r[EAX] as i16 as u32 },
            0x99 => o.f = if o16 { |c, _| c.set::<u16>(8, (c.r[EAX] as i16 >> 15) as u32) } else { |c, _| c.r[EDX] = (c.r[EAX] as i32 >> 31) as u32 },
            0x9a | 0xea => { o.disp = self.z(o16); o.imm = self.w(); o.f = far_direct; }
            0x9b => o.f = |_, _| {},
            0x9c => o.f = if o16 { |c, _| { let f = c.flags(); c.pushw(f) } } else { |c, _| { let f = c.flags(); c.push(f) } },
            0x9d => o.f = if o16 { |c, _| { let f = c.popw(); c.set_flags(f) } } else { |c, _| { let f = c.pop(); c.set_flags(f) } },
            0x9e => o.f = |c, _| { let f = c.flags() & !0xff | c.r[EAX] >> 8 & 0xff; c.set_flags(f) },
            0x9f => o.f = |c, _| { let f = c.flags(); c.set::<u8>(1, f) },
            0xa0..=0xa3 => {
                o.disp = self.z(o.a16);
                o.mem = true;
                o.f = if c < 0xa2 { sized!(wide, o16, mov_rm) } else { sized!(wide, o16, mov_mr) };
            }
            0xa4 | 0xa5 => o.f = sized!(wide, o16, movs),
            0xa6 | 0xa7 => o.f = sized!(wide, o16, cmps),
            0xaa | 0xab => o.f = sized!(wide, o16, stos),
            0xac | 0xad => o.f = sized!(wide, o16, lods),
            0xae | 0xaf => o.f = sized!(wide, o16, scas),
            0xa8 | 0xa9 => { o.imm = if wide { self.z(o16) } else { self.b() as u32 }; o.f = sized!(wide, o16, test_mi); }
            0xb0..=0xb7 => { o.imm = self.b() as u32; o.rm = place(c & 7, false); o.f = mov_ri::<u8>; }
            0xb8..=0xbf => { o.imm = self.z(o16); o.rm = (c & 7) * 4; o.f = if o16 { mov_ri::<u16> } else { mov_ri::<u32> }; }
            0xc0 | 0xc1 | 0xd0..=0xd3 => {
                o.x = self.modrm(&mut o, seg, wide, wide);
                if c < 0xd2 { o.imm = if c < 0xc2 { self.b() as u32 } else { 1 }; o.f = sized!(wide, o16, shift_i); } else { o.f = sized!(wide, o16, shift_cl); }
            }
            0xc2 => { o.imm = self.w(); o.f = ret; }
            0xc3 => o.f = ret,
            0xc4 | 0xc5 => { self.modrm(&mut o, seg, true, true); o.x = if c == 0xc4 { ES } else { DS } as u8; o.f = if o16 { load_far16 } else { load_far }; }
            0xc6 | 0xc7 => { self.modrm(&mut o, seg, wide, wide); o.imm = if wide { self.z(o16) } else { self.b() as u32 }; o.f = sized!(wide, o16, mov_mi); }
            0xc8 => { o.imm = self.w(); o.x = self.b(); o.f = enter; }
            0xc9 => o.f = |c, _| { c.r[ESP] = c.r[EBP]; c.r[EBP] = c.pop(); },
            0xca | 0xcb => { if c == 0xca { o.imm = self.w(); } o.f = retf; }
            0xcc => { o.x = 3; o.f = int; }
            0xcd => { o.x = self.b(); o.f = int; }
            0xce => o.f = |_, _| {},
            0xcf => o.f = |c, _| {
                c.eip = c.pop();
                let s = c.pop();
                c.load_seg(CS, s);
                let f = c.pop();
                c.set_flags(f);
            },
            0xd4 => { o.imm = self.b() as u32; o.f = |c, o| {
                if o.imm == 0 { c.trap = Some(Trap::Divide); return; }
                let a = c.r[EAX] & 0xff;
                c.set::<u16>(0, a / o.imm << 8 | a % o.imm);
                c.result::<u8>(a % o.imm);
            }; }
            0xd5 => { o.imm = self.b() as u32; o.f = |c, o| {
                let v = c.r[EAX].wrapping_add((c.r[EAX] >> 8 & 0xff) * o.imm) & 0xff;
                c.set::<u16>(0, v);
                c.result::<u8>(v);
            }; }
            0xd7 => { o.base = EBX as u8; o.f = |c, o| { let a = c.ea(o).wrapping_add(c.r[EAX] & 0xff); let v = c.rd::<u8>(a); c.set::<u8>(0, v) }; }
            0xd8..=0xdf => { let m = self.mem[self.pos]; self.modrm(&mut o, seg, true, true); o.reg = m; o.f = |c, o| { let a = if o.mem { c.ea(o) } else { 0 }; crate::fpu::exec(c, o.x & 7, o.reg, o.mem, a) }; }
            0xe0..=0xe3 => { o.imm = self.sb(); o.f = loops; }
            0xe4 | 0xe5 => { o.imm = self.b() as u32; o.scale = if !wide { 1 } else if o16 { 2 } else { 4 }; o.f = |c, o| c.trap = Some(Trap::In { port: o.imm as u16, size: o.scale }); }
            0xe6 | 0xe7 => { o.imm = self.b() as u32; o.scale = if !wide { 1 } else if o16 { 2 } else { 4 }; o.f = |c, o| c.trap = Some(Trap::Out { port: o.imm as u16, size: o.scale, value: c.r[EAX] }); }
            0xec | 0xed => { o.scale = if !wide { 1 } else if o16 { 2 } else { 4 }; o.f = |c, o| c.trap = Some(Trap::In { port: c.r[EDX] as u16, size: o.scale }); }
            0xee | 0xef => { o.scale = if !wide { 1 } else if o16 { 2 } else { 4 }; o.f = |c, o| c.trap = Some(Trap::Out { port: c.r[EDX] as u16, size: o.scale, value: c.r[EAX] }); }
            0x6e => o.f = outsb,
            0xe8 => { o.imm = self.d(); o.f = call; }
            0xe9 => { o.imm = self.z(o16); if o16 { o.imm = o.imm as i16 as u32; } o.f = jmp; }
            0xeb => { o.imm = self.sb(); o.f = jmp; }
            0xf4 => o.f = |c, _| c.trap = Some(Trap::Halt),
            0xf5 => o.f = |c, _| c.cf = !c.cf,
            0xf6 | 0xf7 => {
                match self.modrm(&mut o, seg, wide, wide) {
                    0 | 1 => { o.imm = if wide { self.z(o16) } else { self.b() as u32 }; o.f = sized!(wide, o16, test_mi); }
                    2 => o.f = sized!(wide, o16, not),
                    3 => o.f = sized!(wide, o16, neg),
                    4 => o.f = sized!(wide, o16, mul),
                    5 => o.f = sized!(wide, o16, imul),
                    6 => o.f = sized!(wide, o16, div),
                    _ => o.f = sized!(wide, o16, idiv),
                }
            }
            0xf8 => o.f = |c, _| c.cf = false,
            0xf9 => o.f = |c, _| c.cf = true,
            0xfa => o.f = |c, _| c.if_ = false,
            0xfb => o.f = |c, _| c.if_ = true,
            0xfc => o.f = |c, _| c.df = false,
            0xfd => o.f = |c, _| c.df = true,
            0xfe | 0xff => {
                o.x = self.modrm(&mut o, seg, wide, wide);
                o.f = match o.x { 0 | 1 => sized!(wide, o16, inc_dec), 2 if !o16 => call_rm, 3 | 5 => far_rm, 4 if !o16 => jmp_rm, 6 if o16 => |c, o| { let v = c.rm::<u16>(o); c.pushw(v) }, 6 => push_rm, _ => bad };
            }
            _ => {}
        }
        o.next = self.pos as u32;
        o
    }

    fn two(&mut self, o: &mut Op, seg: Option<u8>, o16: bool) {
        let c = self.b();
        let wide = c & 1 != 0;
        o.x = c;
        match c {
            0x3f => { o.imm = self.w(); o.f = |c, o| c.trap = Some(Trap::Hook(o.imm as u16)); }
            0x31 => o.f = |c, _| { let t = c.count; c.r[EAX] = t as u32; c.r[EDX] = (t >> 32) as u32; },
            0x80..=0x8f => { o.imm = self.z(o16); if o16 { o.imm = o.imm as i16 as u32; } o.f = conds!(c, jcc); }
            0x90..=0x9f => { self.modrm(o, seg, false, false); o.f = conds!(c, setcc); }
            0xa0 | 0xa8 => { o.x = if c == 0xa0 { FS } else { GS } as u8; o.f = if o16 { push_seg16 } else { push_seg }; }
            0xa1 | 0xa9 => { o.x = if c == 0xa1 { FS } else { GS } as u8; o.f = if o16 { pop_seg16 } else { pop_seg }; }
            0xa2 => o.f = |c, _| { c.r[EAX] = 0x480; c.r[EBX] = 0; c.r[ECX] = 0; c.r[EDX] = 1; },
            0xa3 | 0xab | 0xb3 | 0xbb => { self.modrm(o, seg, true, true); o.x = c >> 3 & 3; o.f = if o16 { bit_r::<u16> } else { bit_r::<u32> }; }
            0xba => { let k = self.modrm(o, seg, true, true); o.x = k & 3; o.imm = self.b() as u32; o.f = if k < 4 { bad } else if o16 { bit_i::<u16> } else { bit_i::<u32> }; }
            0xa4 | 0xa5 | 0xac | 0xad => {
                self.modrm(o, seg, true, true);
                if !wide { o.imm = self.b() as u32; }
                o.f = if o16 { shift_double::<u16> } else { shift_double::<u32> };
            }
            0xaf => { self.modrm(o, seg, true, true); o.f = if o16 { imul2::<u16> } else { imul2::<u32> }; }
            0xb0 | 0xb1 => { self.modrm(o, seg, wide, wide); o.f = sized!(wide, o16, cmpxchg); }
            0xb2 | 0xb4 | 0xb5 => { self.modrm(o, seg, true, true); o.x = match c { 0xb2 => SS, 0xb4 => FS, _ => GS } as u8; o.f = if o16 { load_far16 } else { load_far }; }
            0xb6 | 0xbe => { self.modrm(o, seg, true, false); o.f = match (c, o16) { (0xb6, false) => movzx::<u32, u8>, (0xb6, true) => movzx::<u16, u8>, (_, false) => movsx::<u32, u8>, _ => movsx::<u16, u8> }; }
            0xb7 => { self.modrm(o, seg, true, true); o.f = movzx::<u32, u16>; }
            0xbf => { self.modrm(o, seg, true, true); o.f = movsx::<u32, u16>; }
            0xbc | 0xbd => { self.modrm(o, seg, true, true); o.f = if o16 { bit_scan::<u16> } else { bit_scan::<u32> }; }
            0xc0 | 0xc1 => { self.modrm(o, seg, wide, wide); o.f = sized!(wide, o16, xadd); }
            0xc8..=0xcf => { o.reg = c & 7; o.f = |c, o| c.r[o.reg as usize] = c.r[o.reg as usize].swap_bytes(); }
            _ => {}
        }
    }
}

// ---- Befehle ----

fn bad(c: &mut Cpu, o: &Op) { c.eip = o.at.get(); c.trap = Some(Trap::BadOpcode(o.at.get())); }

fn alu_mr<T: W, const K: u8>(c: &mut Cpu, o: &Op) { let a = c.ea(o); let v = c.rd::<T>(a); let b = c.reg::<T>(o.reg); if c.trap.is_some() { return; } let v = c.alu::<T>(K, v, b); if K != 7 { c.wr::<T>(a, v) } }
fn alu_rr<T: W, const K: u8>(c: &mut Cpu, o: &Op) { let v = c.alu::<T>(K, c.reg::<T>(o.rm), c.reg::<T>(o.reg)); if K != 7 { c.set::<T>(o.rm, v) } }
fn alu_rm<T: W, const K: u8>(c: &mut Cpu, o: &Op) { let b = c.rm::<T>(o); if c.trap.is_some() { return; } let v = c.alu::<T>(K, c.reg::<T>(o.reg), b); if K != 7 { c.set::<T>(o.reg, v) } }
fn alu_ri<T: W, const K: u8>(c: &mut Cpu, o: &Op) { let v = c.alu::<T>(K, c.reg::<T>(0), o.imm & T::MASK); if K != 7 { c.set::<T>(0, v) } }
fn alu_mi<T: W, const K: u8>(c: &mut Cpu, o: &Op) { let a = c.rm::<T>(o); if c.trap.is_some() { return; } let v = c.alu::<T>(K, a, o.imm & T::MASK); if K != 7 { c.set_rm::<T>(o, v) } }
fn test_rm<T: W>(c: &mut Cpu, o: &Op) { let a = c.rm::<T>(o); let b = c.reg::<T>(o.reg); c.alu::<T>(4, a, b); }
fn test_mi<T: W>(c: &mut Cpu, o: &Op) { let a = c.rm::<T>(o); c.alu::<T>(4, a, o.imm & T::MASK); }
fn xchg<T: W>(c: &mut Cpu, o: &Op) { let a = c.rm::<T>(o); let b = c.reg::<T>(o.reg); c.set_rm::<T>(o, b); if c.trap.is_none() { c.set::<T>(o.reg, a) } }
fn mov_mr<T: W>(c: &mut Cpu, o: &Op) { let a = c.ea(o); let v = c.reg::<T>(o.reg); c.wr::<T>(a, v) }
fn mov_rmr<T: W>(c: &mut Cpu, o: &Op) { let v = c.reg::<T>(o.reg); c.set::<T>(o.rm, v) }
fn mov_rm<T: W>(c: &mut Cpu, o: &Op) { let a = c.ea(o); let v = c.rd::<T>(a); if c.trap.is_none() { c.set::<T>(o.reg, v) } }
fn mov_rr<T: W>(c: &mut Cpu, o: &Op) { let v = c.reg::<T>(o.rm); c.set::<T>(o.reg, v) }
fn mov_ri<T: W>(c: &mut Cpu, o: &Op) { c.set::<T>(o.rm, o.imm) }
fn mov_mi<T: W>(c: &mut Cpu, o: &Op) { c.set_rm::<T>(o, o.imm) }
fn movzx<D: W, S: W>(c: &mut Cpu, o: &Op) { let v = c.rm::<S>(o); c.set::<D>(o.reg, v) }
fn movsx<D: W, S: W>(c: &mut Cpu, o: &Op) { let v = S::sx(c.rm::<S>(o)); c.set::<D>(o.reg, v) }
fn lea<T: W>(c: &mut Cpu, o: &Op) { let v = c.offset(o); c.set::<T>(o.reg, v) }

fn inc_r(c: &mut Cpu, o: &Op) { let k = c.cf; let v = c.alu::<u32>(0, c.reg::<u32>(o.rm), 1); c.cf = k; c.set::<u32>(o.rm, v) }
fn dec_r(c: &mut Cpu, o: &Op) { let k = c.cf; let v = c.alu::<u32>(5, c.reg::<u32>(o.rm), 1); c.cf = k; c.set::<u32>(o.rm, v) }
fn inc_dec<T: W>(c: &mut Cpu, o: &Op) { let k = c.cf; let a = c.rm::<T>(o); let v = c.alu::<T>(if o.x & 1 == 0 { 0 } else { 5 }, a, 1); c.cf = k; c.set_rm::<T>(o, v) }
fn not<T: W>(c: &mut Cpu, o: &Op) { let a = c.rm::<T>(o); c.set_rm::<T>(o, !a) }
fn neg<T: W>(c: &mut Cpu, o: &Op) { let a = c.rm::<T>(o); let v = c.alu::<T>(5, 0, a); c.set_rm::<T>(o, v) }

fn shift_i<T: W>(c: &mut Cpu, o: &Op) { let a = c.rm::<T>(o); let v = c.shift::<T>(o.x, a, o.imm); c.set_rm::<T>(o, v) }
fn shift_cl<T: W>(c: &mut Cpu, o: &Op) { let a = c.rm::<T>(o); let v = c.shift::<T>(o.x, a, c.r[ECX] & 0xff); c.set_rm::<T>(o, v) }
fn shift_double<T: W>(c: &mut Cpu, o: &Op) {
    let n = if o.x & 1 == 0 { o.imm } else { c.r[ECX] } & 31;
    if n == 0 { return; }
    let (a, b) = (c.rm::<T>(o), c.reg::<T>(o.reg));
    let v = if o.x < 0xa8 {
        let w = (a as u64) << T::BITS | b as u64;
        c.cf = w >> (2 * T::BITS - n) & 1 != 0;
        (w << n >> T::BITS) as u32 & T::MASK
    } else {
        let w = (b as u64) << T::BITS | a as u64;
        c.cf = w >> (n - 1) & 1 != 0;
        (w >> n) as u32 & T::MASK
    };
    c.of = (a ^ v) & T::SIGN != 0;
    c.result::<T>(v);
    c.set_rm::<T>(o, v)
}

/// Schreibt ein Ergebnis doppelter Breite nach AX, DX:AX oder EDX:EAX.
fn wide_result<T: W>(c: &mut Cpu, v: u64) {
    if T::BITS == 8 { c.set::<u16>(0, v as u32) } else { c.set::<T>(0, v as u32); c.set::<T>(8, (v >> T::BITS) as u32) }
}
fn mul<T: W>(c: &mut Cpu, o: &Op) {
    let v = c.rm::<T>(o) as u64 * c.reg::<T>(0) as u64;
    wide_result::<T>(c, v);
    c.cf = v >> T::BITS != 0;
    c.of = c.cf;
    c.result::<T>(v as u32);
}
fn times<T: W>(c: &mut Cpu, a: u32, b: u32) -> i64 {
    let v = T::sx(a) as i32 as i64 * T::sx(b) as i32 as i64;
    c.cf = v != T::sx(v as u32) as i32 as i64;
    c.of = c.cf;
    c.result::<T>(v as u32);
    v
}
fn imul<T: W>(c: &mut Cpu, o: &Op) { let a = c.rm::<T>(o); let v = times::<T>(c, a, c.reg::<T>(0)); wide_result::<T>(c, v as u64) }
fn imul2<T: W>(c: &mut Cpu, o: &Op) { let a = c.rm::<T>(o); let v = times::<T>(c, a, c.reg::<T>(o.reg)); c.set::<T>(o.reg, v as u32) }
fn imul3<T: W>(c: &mut Cpu, o: &Op) { let a = c.rm::<T>(o); let v = times::<T>(c, a, o.imm); c.set::<T>(o.reg, v as u32) }
fn dividend<T: W>(c: &Cpu) -> u64 { if T::BITS == 8 { c.reg::<u16>(0) as u64 } else { (c.reg::<T>(8) as u64) << T::BITS | c.reg::<T>(0) as u64 } }
fn quotient<T: W>(c: &mut Cpu, q: u32, r: u32) { c.set::<T>(0, q); c.set::<T>(if T::BITS == 8 { 1 } else { 8 }, r) }
fn div<T: W>(c: &mut Cpu, o: &Op) {
    let (d, n) = (c.rm::<T>(o) as u64, dividend::<T>(c));
    if d == 0 || n / d > T::MASK as u64 { c.trap = Some(Trap::Divide); return; }
    quotient::<T>(c, (n / d) as u32, (n % d) as u32)
}
fn idiv<T: W>(c: &mut Cpu, o: &Op) {
    let d = T::sx(c.rm::<T>(o)) as i32 as i64;
    let shift = 64 - 2 * T::BITS;
    let n = (dividend::<T>(c) << shift) as i64 >> shift;
    if d == 0 { c.trap = Some(Trap::Divide); return; }
    let q = n.wrapping_div(d);
    if q != T::sx(q as u32) as i32 as i64 { c.trap = Some(Trap::Divide); return; }
    quotient::<T>(c, q as u32, n.wrapping_rem(d) as u32)
}

fn bit_op<T: W>(c: &mut Cpu, k: u8, v: u32, n: u32) -> u32 {
    let m = 1 << n;
    c.cf = v & m != 0;
    match k { 0 => v, 1 => v | m, 2 => v & !m, _ => v ^ m }
}
fn bit_i<T: W>(c: &mut Cpu, o: &Op) { let a = c.rm::<T>(o); let v = bit_op::<T>(c, o.x, a, o.imm & (T::BITS - 1)); if o.x != 0 { c.set_rm::<T>(o, v) } }
fn bit_r<T: W>(c: &mut Cpu, o: &Op) {
    let n = c.reg::<T>(o.reg);
    if !o.mem { let v = bit_op::<T>(c, o.x, c.reg::<T>(o.rm), n & (T::BITS - 1)); if o.x != 0 { c.set::<T>(o.rm, v) } return; }
    let a = c.ea(o).wrapping_add(((T::sx(n) as i32 >> T::BITS.trailing_zeros()) * (T::BITS as i32 / 8)) as u32);
    let v = c.rd::<T>(a);
    let v = bit_op::<T>(c, o.x, v, n & (T::BITS - 1));
    if o.x != 0 { c.wr::<T>(a, v) }
}
fn bit_scan<T: W>(c: &mut Cpu, o: &Op) {
    let a = c.rm::<T>(o);
    c.z = a;
    if a != 0 { c.set::<T>(o.reg, if o.x & 1 == 0 { a.trailing_zeros() } else { 31 - a.leading_zeros() }) }
}
fn cmpxchg<T: W>(c: &mut Cpu, o: &Op) {
    let a = c.rm::<T>(o);
    c.alu::<T>(7, c.reg::<T>(0), a);
    if c.zf() { let v = c.reg::<T>(o.reg); c.set_rm::<T>(o, v) } else { c.set::<T>(0, a) }
}
fn xadd<T: W>(c: &mut Cpu, o: &Op) { let a = c.rm::<T>(o); let v = c.alu::<T>(0, a, c.reg::<T>(o.reg)); c.set::<T>(o.reg, a); c.set_rm::<T>(o, v) }
fn decimal(c: &mut Cpu, o: &Op) {
    let (al, old) = (c.r[EAX] & 0xff, c.cf);
    let low = al & 15 > 9 || c.af;
    if o.x < 0x30 {
        let (mut v, mut cf) = (al, false);
        let sub = o.x == 0x2f;
        if low { v = if sub { v.wrapping_sub(6) } else { v + 6 }; cf = old || (sub && al < 6) || (!sub && al > 0xf9); }
        if al > 0x99 || old { v = if sub { v.wrapping_sub(0x60) } else { v + 0x60 }; cf = true; }
        c.cf = cf;
        c.set::<u8>(0, v);
        c.result::<u8>(v & 0xff);
    } else {
        if low { let v = c.r[EAX]; c.set::<u16>(0, if o.x == 0x37 { v.wrapping_add(0x106) } else { v.wrapping_sub(0x106) }); }
        c.cf = low;
        let v = c.r[EAX] & 15;
        c.set::<u8>(0, v);
    }
    c.af = low;
}

fn push_r(c: &mut Cpu, o: &Op) { let v = c.r[o.reg as usize & 7]; c.push(v) }
fn pop_r(c: &mut Cpu, o: &Op) { let v = c.pop(); c.r[o.reg as usize & 7] = v }
fn push_r16(c: &mut Cpu, o: &Op) { let v = c.r[o.reg as usize & 7]; c.pushw(v) }
fn pop_r16(c: &mut Cpu, o: &Op) { let v = c.popw(); c.set::<u16>(o.reg * 4, v) }
fn push_i(c: &mut Cpu, o: &Op) { c.push(o.imm) }
fn push_i16(c: &mut Cpu, o: &Op) { c.pushw(o.imm) }
fn push_rm(c: &mut Cpu, o: &Op) { let v = c.rm::<u32>(o); c.push(v) }
fn pop_rm(c: &mut Cpu, o: &Op) { let v = c.pop(); c.set_rm::<u32>(o, v) }
fn push_seg(c: &mut Cpu, o: &Op) { let v = c.sel[o.x as usize] as u32; c.push(v) }
fn push_seg16(c: &mut Cpu, o: &Op) { let v = c.sel[o.x as usize] as u32; c.pushw(v) }
fn pop_seg(c: &mut Cpu, o: &Op) { let v = c.pop(); c.load_seg(o.x as usize, v) }
fn pop_seg16(c: &mut Cpu, o: &Op) { let v = c.popw(); c.load_seg(o.x as usize, v) }
fn mov_from_seg(c: &mut Cpu, o: &Op) { let v = c.sel[o.x as usize % 6] as u32; if o.mem { c.set_rm::<u16>(o, v) } else { c.set::<u32>(o.rm, v) } }
fn mov_to_seg(c: &mut Cpu, o: &Op) { let v = c.rm::<u16>(o); c.load_seg(o.x as usize % 6, v) }
fn load_far(c: &mut Cpu, o: &Op) { let a = c.ea(o); let v = c.rd::<u32>(a); let s = c.rd::<u16>(a + 4); c.load_seg(o.x as usize, s); c.set::<u32>(o.reg, v) }
fn load_far16(c: &mut Cpu, o: &Op) { let a = c.ea(o); let v = c.rd::<u16>(a); let s = c.rd::<u16>(a + 2); c.load_seg(o.x as usize, s); c.set::<u16>(o.reg, v) }
fn pusha(c: &mut Cpu, _: &Op) { let sp = c.r[ESP]; for i in 0..8 { let v = if i == ESP { sp } else { c.r[i] }; c.push(v) } }
fn popa(c: &mut Cpu, _: &Op) { for i in (0..8).rev() { let v = c.pop(); if i != ESP { c.r[i] = v } } }
fn enter(c: &mut Cpu, o: &Op) {
    let bp = c.r[EBP];
    c.push(bp);
    let frame = c.r[ESP];
    for i in 1..=(o.x & 31) as u32 {
        let v = if i == (o.x & 31) as u32 { frame } else { let a = bp.wrapping_sub(4 * i).wrapping_add(c.base[SS]); c.rd::<u32>(a) };
        c.push(v);
    }
    c.r[EBP] = frame;
    c.r[ESP] = c.r[ESP].wrapping_sub(o.imm);
}

fn jcc<const C: u8>(c: &mut Cpu, o: &Op) { if c.cond(C) { c.eip = o.next.wrapping_add(o.imm) } }
fn setcc<const C: u8>(c: &mut Cpu, o: &Op) { let v = c.cond(C) as u32; c.set_rm::<u8>(o, v) }
fn jmp(c: &mut Cpu, o: &Op) { c.eip = o.next.wrapping_add(o.imm) }
fn call(c: &mut Cpu, o: &Op) { c.push(o.next); c.eip = o.next.wrapping_add(o.imm) }
fn jmp_rm(c: &mut Cpu, o: &Op) { let v = c.rm::<u32>(o); if c.trap.is_none() { c.eip = v } }
fn call_rm(c: &mut Cpu, o: &Op) { let v = c.rm::<u32>(o); if c.trap.is_none() { c.push(o.next); c.eip = v } }
fn ret(c: &mut Cpu, o: &Op) { c.eip = c.pop(); c.r[ESP] = c.r[ESP].wrapping_add(o.imm) }
fn retf(c: &mut Cpu, o: &Op) { c.eip = c.pop(); let s = c.pop(); c.load_seg(CS, s); c.r[ESP] = c.r[ESP].wrapping_add(o.imm) }
fn far(c: &mut Cpu, call: bool, at: u32, sel: u32, next: u32) {
    if call { let s = c.sel[CS] as u32; c.push(s); c.push(next) }
    c.load_seg(CS, sel);
    c.eip = at;
}
fn far_direct(c: &mut Cpu, o: &Op) { far(c, o.x == 0x9a, o.disp, o.imm, o.next) }
fn far_rm(c: &mut Cpu, o: &Op) { let a = c.ea(o); let v = c.rd::<u32>(a); let s = c.rd::<u16>(a + 4); far(c, o.x == 3, v, s, o.next) }
fn int(c: &mut Cpu, o: &Op) { c.trap = Some(Trap::Int(o.x)) }
fn loops(c: &mut Cpu, o: &Op) {
    let n = if o.a16 { let n = c.r[ECX].wrapping_sub(1) & 0xffff; if o.x != 0xe3 { c.set::<u16>(4, n) } n } else { let n = c.r[ECX].wrapping_sub(1); if o.x != 0xe3 { c.r[ECX] = n } n };
    let take = match o.x { 0xe0 => n != 0 && !c.zf(), 0xe1 => n != 0 && c.zf(), 0xe2 => n != 0, _ => n == if o.a16 { 0xffff } else { !0 } };
    if take { c.eip = o.next.wrapping_add(o.imm) }
}
/// Ein Byte je Aufruf; bei REP bleibt der Befehl stehen, bis ECX leer ist.
fn outsb(c: &mut Cpu, o: &Op) {
    if o.rep != 0 {
        if c.r[ECX] == 0 { return; }
        c.r[ECX] -= 1;
        c.eip = o.at.get();
    }
    let a = c.r[ESI].wrapping_add(c.base[o.seg as usize]);
    let v = c.rd::<u8>(a);
    c.r[ESI] = c.r[ESI].wrapping_add(if c.df { !0 } else { 1 });
    c.trap = Some(Trap::Out { port: c.r[EDX] as u16, size: 1, value: v });
}

fn step<T: W>(c: &Cpu) -> u32 { if c.df { (T::BITS / 8).wrapping_neg() } else { T::BITS / 8 } }
fn times_rep(c: &mut Cpu, o: &Op) -> u32 { if o.rep == 0 { 1 } else { c.r[ECX] } }
fn movs<T: W>(c: &mut Cpu, o: &Op) {
    let (n, st, size) = (times_rep(c, o), step::<T>(c), T::BITS / 8);
    let (sb, db) = (c.base[o.seg as usize], c.base[ES]);
    let (s, d) = (c.r[ESI].wrapping_add(sb), c.r[EDI].wrapping_add(db));
    let len = n as u64 * size as u64;
    // ohne Überlappung in einem Zug
    if n > 4 && !c.df && (s as u64 + len) < c.limit as u64 && (d as u64 + len) < c.limit as u64 && (d >= s + len as u32 || s >= d + len as u32) {
        c.mem.copy_within(s as usize..s as usize + len as usize, d as usize);
        c.dirty[d as usize >> 12..=(d as usize + len as usize - 1) >> 12].fill(1);
        if c.lines[d as usize >> 6..=(d as usize + len as usize) >> 6].iter().any(|&l| l != 0) { c.changed(d, len as u32); }
    } else {
        for i in 0..n {
            let v = c.rd::<T>(s.wrapping_add(st.wrapping_mul(i)));
            c.wr::<T>(d.wrapping_add(st.wrapping_mul(i)), v);
            if c.trap.is_some() { return; }
        }
    }
    c.r[ESI] = c.r[ESI].wrapping_add(st.wrapping_mul(n));
    c.r[EDI] = c.r[EDI].wrapping_add(st.wrapping_mul(n));
    if o.rep != 0 { c.r[ECX] = 0 }
}
fn stos<T: W>(c: &mut Cpu, o: &Op) {
    let (n, st, v) = (times_rep(c, o), step::<T>(c), c.reg::<T>(0));
    for _ in 0..n {
        let d = c.r[EDI].wrapping_add(c.base[ES]);
        c.wr::<T>(d, v);
        if c.trap.is_some() { return; }
        c.r[EDI] = c.r[EDI].wrapping_add(st);
    }
    if o.rep != 0 { c.r[ECX] = 0 }
}
fn lods<T: W>(c: &mut Cpu, o: &Op) {
    let st = step::<T>(c);
    for _ in 0..times_rep(c, o) {
        let a = c.r[ESI].wrapping_add(c.base[o.seg as usize]);
        let v = c.rd::<T>(a);
        c.set::<T>(0, v);
        c.r[ESI] = c.r[ESI].wrapping_add(st);
        if o.rep != 0 { c.r[ECX] -= 1 }
        if c.trap.is_some() { return; }
    }
}
fn compare<T: W>(c: &mut Cpu, o: &Op, from_si: bool) {
    let st = step::<T>(c);
    for _ in 0..times_rep(c, o) {
        let a = if from_si { let a = c.r[ESI].wrapping_add(c.base[o.seg as usize]); c.rd::<T>(a) } else { c.reg::<T>(0) };
        let d = c.r[EDI].wrapping_add(c.base[ES]);
        let b = c.rd::<T>(d);
        if c.trap.is_some() { return; }
        c.alu::<T>(7, a, b);
        if from_si { c.r[ESI] = c.r[ESI].wrapping_add(st) }
        c.r[EDI] = c.r[EDI].wrapping_add(st);
        if o.rep != 0 { c.r[ECX] -= 1; if c.zf() != (o.rep == 0xf3) { return; } }
    }
}
fn cmps<T: W>(c: &mut Cpu, o: &Op) { compare::<T>(c, o, true) }
fn scas<T: W>(c: &mut Cpu, o: &Op) { compare::<T>(c, o, false) }

#[cfg(test)]
mod tests {
    use super::*;
    /// Die Abkürzung für Texturen muss genau dasselbe tun wie die einzelnen Befehle.
    #[test]
    fn spans_match_single_steps() {
        const CODE: u32 = 0x1000;
        let mut code = vec![];
        for i in 0..16u8 {
            code.extend([0x8a, 0xda, 0x8a, 0xe5, 0x03, 0xcd, 0x8a, 0x03, 0x13, 0xd6, 0x8a, 0x80, 0, 0, 2, 0, 0x12, 0xbc, 0x24, 0xfc, 0, 0, 0, 0x88]);
            if i == 0 { code.push(7) } else { code.extend([0x47, i]) }
        }
        code.extend([0x83, 0xc7, 0x10, 0x83, 0xac, 0x24, 0xdc, 0, 0, 0, 0x10, 0x0f, 0x8f]);
        code.extend((-(code.len() as i32 + 4)).to_le_bytes());
        code.push(0xf4);
        let mut seed = 0x9e37_79b9_7f4a_7c15u64;
        let mut random = || { seed ^= seed << 13; seed ^= seed >> 7; seed ^= seed << 17; (seed >> 16) as u32 };
        for round in 0..400 {
            let start = round % 16;
            let data: Vec<u8> = (0..0x20000).map(|_| random() as u8).collect();
            let r = [random() & 0xffff, random(), random(), 0x30000 | random() & 0xffff, 0x9000, random(), random(), 0x60000 + random() % 999, 0];
            let (step, left) = (random(), (random() % 700).max(1));
            let run = |shortcuts: bool| {
                let mut c = Cpu::new(0x80000);
                c.shortcuts = shortcuts;
                c.write(CODE, &code);
                c.write(0x20000, &data);
                c.wr32(0x90fc, step);
                c.wr32(0x90dc, left);
                c.r = r;
                c.eip = CODE + if start == 0 { 0 } else { 25 + 26 * (start as u32 - 1) };
                let entry = c.eip;
                assert_eq!(span(&c.mem, entry).is_some(), true);
                assert!(c.run(1_000_000) == Trap::Halt);
                (c.r, c.flags(), c.count, c.mem, c.eip, c.dirty)
            };
            assert!(run(true) == run(false), "Runde {round}");
        }
    }
}
