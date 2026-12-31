// SPDX-FileCopyrightText: 2026 Patrick Pohl
// SPDX-License-Identifier: GPL-3.0-only
//! Vergleicht unsere CPU mit der echten: zufällige Befehle laufen beide Male mit denselben Werten.
//! Nur als 32-Bit-Programm: cargo test --target i686-pc-windows-msvc
#![cfg(all(windows, target_arch = "x86"))]

use std::arch::global_asm;
use swcore::cpu::{Cpu, Trap, DS, ES, SS};

#[link(name = "kernel32")]
extern "system" { fn VirtualAlloc(at: usize, size: usize, kind: u32, access: u32) -> *mut u8; }
extern "C" { fn native_run(state: *mut u32, code: *const u8); }

// state: 8 Register (esp ungenutzt), Merker. Der Code endet mit ret.
global_asm!(".globl _native_run", "_native_run:",
    "pushad", "mov ebp, [esp+36]", "mov eax, [esp+40]", "push ebp", "push eax",
    "push dword ptr [ebp+32]", "popfd",
    "mov eax, [ebp]", "mov ecx, [ebp+4]", "mov edx, [ebp+8]", "mov ebx, [ebp+12]", "mov esi, [ebp+24]", "mov edi, [ebp+28]", "mov ebp, [ebp+20]",
    "call dword ptr [esp]",
    "pushfd", "push ebp", "mov ebp, [esp+12]",
    "mov [ebp], eax", "mov [ebp+4], ecx", "mov [ebp+8], edx", "mov [ebp+12], ebx", "mov [ebp+24], esi", "mov [ebp+28], edi",
    "pop dword ptr [ebp+20]", "pop dword ptr [ebp+32]", "cld",
    "add esp, 8", "popad", "ret");

struct Rng(u64);
impl Rng {
    fn n(&mut self) -> u32 { self.0 ^= self.0 << 13; self.0 ^= self.0 >> 7; self.0 ^= self.0 << 17; (self.0 >> 16) as u32 }
    fn below(&mut self, n: u32) -> u32 { self.n() % n }
    /// Gern Randwerte.
    fn value(&mut self) -> u32 { match self.below(4) { 0 => [0, 1, 0x7f, 0x80, 0xff, 0x7fff, 0x8000, 0xffff, 0x7fffffff, 0x80000000, !0][self.below(11) as usize], 1 => self.below(300), _ => self.n() } }
}

const DATA: usize = 0x2000;

fn check(name: &str, rounds: u32, mut make: impl FnMut(&mut Rng, &mut Vec<u8>, u32) -> u32) {
    // SAFETY: eigener Speicher, in dem nur der hier erzeugte Code läuft
    let page = unsafe { VirtualAlloc(0, 0x4000, 0x3000, 0x40) };
    assert!(!page.is_null());
    let buffer = page as u32 + DATA as u32;
    let mut rng = Rng(0x1234_5678_9abc_def1);
    let mut c = Cpu::new(0x10000);
    for round in 0..rounds {
        let mut code = vec![];
        let ignore = make(&mut rng, &mut code, buffer);
        code.push(0xc3);
        let mut state = [0u32; 9];
        for v in &mut state { *v = rng.value() }
        state[8] = rng.n() & 0x8d5 | 0x202;
        // Null heißt immer auch gerade Bitzahl
        if state[8] & 0x40 != 0 { state[8] |= 4 }
        let before = state;
        let data: Vec<u8> = (0..256).flat_map(|_| rng.value().to_le_bytes()).collect();

        c.mem[DATA..DATA + 1024].copy_from_slice(&data);
        c.write(0x1000, &code);
        for i in 0..8 { c.r[i] = state[i] }
        c.r[4] = 0x8000;
        c.set_flags(state[8]);
        for s in [DS, ES] { c.base[s] = (DATA as u32).wrapping_sub(buffer) }
        c.base[SS] = 0;
        c.push(0x500);
        c.eip = 0x1000;
        let mut t = Trap::Budget;
        for _ in 0..200 { if c.eip == 0x500 { break; } t = c.run(1); if t != Trap::Budget { break; } }
        if t == Trap::Divide { continue; }
        assert_eq!(t, Trap::Budget, "{name} {code:02x?}");
        assert_eq!(c.eip, 0x500, "{name} {code:02x?}");

        // SAFETY: page ist groß genug und ausführbar; der Code benutzt nur buffer und die Register
        let after = unsafe {
            std::ptr::copy_nonoverlapping(code.as_ptr(), page.add(0x1000), code.len());
            std::ptr::copy_nonoverlapping(data.as_ptr(), page.add(DATA), 1024);
            native_run(state.as_mut_ptr(), page.add(0x1000));
            std::slice::from_raw_parts(page.add(DATA), 1024)
        };
        let mask = 0x8d5 & !ignore;
        for i in [0, 1, 2, 3, 5, 6, 7] { assert_eq!(c.r[i], state[i], "{name} Runde {round} {code:02x?} Register {i}\nvorher {before:08x?}\necht   {state:08x?}\nwir    {:08x?} {:x}", c.r, c.flags()) }
        assert_eq!(c.flags() & mask, state[8] & mask, "{name} Runde {round} {code:02x?} Merker, vorher {before:08x?}");
        let ours = &c.mem[DATA..DATA + 1024];
        if let Some(i) = (0..1024).find(|&i| after[i] != ours[i]) { panic!("{name} Runde {round} {code:02x?} Speicher ab {i}: echt {:02x?}, wir {:02x?}, vorher {before:08x?}", &after[i & !7..(i & !7) + 16], &ours[i & !7..(i & !7) + 16]) }
    }
}

const O16: u8 = 0x66;
const AF: u32 = 0x10;
const OF: u32 = 0x800;

/// ModR/M: Register oder eine feste Adresse in den Daten.
fn modrm(r: &mut Rng, out: &mut Vec<u8>, buffer: u32, reg: Option<u8>, wide_reg: bool, wide_rm: bool) {
    let mut any = |wide: bool| loop { let v = r.below(8) as u8; if !wide || v != 4 { break v; } };
    let g = reg.unwrap_or_else(|| any(wide_reg));
    let m = any(wide_rm);
    if r.below(2) == 0 { out.push(0xc0 | g << 3 | m) } else { out.push(g << 3 | 5); out.extend((buffer + 512 + r.below(64)).to_le_bytes()) }
}
fn maybe16(r: &mut Rng, out: &mut Vec<u8>) -> bool { let s = r.below(3) == 0; if s { out.push(O16) } s }

#[test]
fn arithmetic() {
    check("Rechnen", 200_000, |r, o, b| {
        maybe16(r, o);
        let k = r.below(8) as u8;
        let op = k << 3 | r.below(4) as u8;
        o.push(op);
        modrm(r, o, b, None, op & 1 != 0, op & 1 != 0);
        if matches!(k, 1 | 4 | 6) { AF } else { 0 }
    });
    check("mit Konstante", 100_000, |r, o, b| {
        let s = maybe16(r, o);
        let (k, op) = (r.below(8) as u8, [0x80, 0x81, 0x83][r.below(3) as usize]);
        o.push(op);
        modrm(r, o, b, Some(k), true, op & 1 != 0);
        let v = r.value().to_le_bytes();
        o.extend(&v[..if op != 0x81 { 1 } else if s { 2 } else { 4 }]);
        if matches!(k, 1 | 4 | 6) { AF } else { 0 }
    });
    check("eine Zahl", 100_000, |r, o, b| {
        maybe16(r, o);
        let w = r.below(2) as u8;
        let (op, k) = [(0xf6, 2), (0xf6, 3), (0xfe, 0), (0xfe, 1)][r.below(4) as usize];
        o.push(op | w);
        modrm(r, o, b, Some(k), true, w != 0);
        0
    });
}

#[test]
fn shifts() {
    check("Schieben", 300_000, |r, o, b| {
        let s = maybe16(r, o);
        let (w, k, n) = (r.below(2) as u8, r.below(8) as u8, r.below(34) as u8);
        let kind = r.below(3);
        o.push([0xc0, 0xd0, 0xd2][kind as usize] | w);
        modrm(r, o, b, Some(k), true, w != 0);
        if kind == 0 { o.push(n) }
        let bits = if w == 0 { 8 } else if s { 16 } else { 32 };
        // OF gilt nur beim Schieben um 1, CF nicht beim Schieben über die Breite hinaus
        AF | if kind == 1 { 0 } else { OF } | if bits < 32 && kind != 1 && k > 3 { 1 } else { 0 }
    });
    check("doppelt", 100_000, |r, o, b| {
        o.extend([0x0f, [0xa4, 0xa5, 0xac, 0xad][r.below(4) as usize]]);
        let op = o[1];
        modrm(r, o, b, None, true, true);
        if op & 1 == 0 { o.push(r.below(32) as u8) }
        AF | OF
    });
}

#[test]
fn multiply() {
    check("Mal und Geteilt", 300_000, |r, o, b| {
        maybe16(r, o);
        let (w, k) = (r.below(2) as u8, 4 + r.below(4) as u8);
        o.push(0xf6 | w);
        modrm(r, o, b, Some(k), true, w != 0);
        if k > 5 { 0x8d5 } else { 0xd4 }
    });
    check("imul", 100_000, |r, o, b| {
        let s = maybe16(r, o);
        let kind = r.below(3);
        o.extend([&[0x0f, 0xaf][..], &[0x69], &[0x6b]][kind as usize]);
        modrm(r, o, b, None, true, true);
        let v = r.value().to_le_bytes();
        o.extend(&v[..match kind { 0 => 0, 1 => if s { 2 } else { 4 }, _ => 1 }]);
        0xd4
    });
}

#[test]
fn moves() {
    check("Laden, Tauschen, Bits", 300_000, |r, o, b| {
        let list: [(&[u8], bool, bool, u32); 18] = [
            (&[0x88], false, false, 0), (&[0x89], true, true, 0), (&[0x8a], false, false, 0), (&[0x8b], true, true, 0), (&[0x86], false, false, 0), (&[0x87], true, true, 0),
            (&[0x84], false, false, AF), (&[0x85], true, true, AF), (&[0x0f, 0xb6], true, false, 0), (&[0x0f, 0xbe], true, false, 0),
            (&[0x0f, 0xc0], false, false, 0), (&[0x0f, 0xc1], true, true, 0), (&[0x0f, 0xb0], false, false, 0), (&[0x0f, 0xb1], true, true, 0),
            (&[0x0f, 0xa3], true, true, 0x8d4), (&[0x0f, 0xab], true, true, 0x8d4), (&[0x0f, 0xb3], true, true, 0x8d4), (&[0x0f, 0xbb], true, true, 0x8d4),
        ];
        maybe16(r, o);
        let (op, g, m, ignore) = list[r.below(18) as usize];
        o.extend(op);
        // Bitbefehle mit Speicher greifen weit daneben, deshalb nur mit Registern
        if op.len() == 2 && op[1] & 7 == 3 { let (x, y) = ([0, 1, 2, 3, 5, 6, 7][r.below(7) as usize], [0, 1, 2, 3, 5, 6, 7][r.below(7) as usize]); o.push(0xc0 | x << 3 | y) } else { modrm(r, o, b, None, g, m) }
        ignore
    });
    check("Adressen", 100_000, |r, o, _| {
        o.push(0x8d);
        let g = [0, 1, 2, 3, 5, 6, 7][r.below(7) as usize];
        let md = r.below(3) as u8;
        o.push(md << 6 | g << 3 | 4);
        let base = loop { let v = r.below(8) as u8; if v != 4 { break v; } };
        o.push((r.n() as u8 & 0xf8) | base);
        let v = r.n().to_le_bytes();
        o.extend(&v[..match md { 0 if base == 5 => 4, 0 => 0, 1 => 1, _ => 4 }]);
        0
    });
    check("setcc und Sprung", 100_000, |r, o, _| {
        let k = r.below(16) as u8;
        o.extend([0x0f, 0x90 | k, 0xc0 | r.below(8) as u8, 0x70 | r.below(16) as u8, 1, 0x40]);
        AF
    });
    check("Einzelne", 100_000, |r, o, _| {
        let list: [(&[u8], u32); 14] = [(&[0x98], 0), (&[0x99], 0), (&[0x66, 0x98], 0), (&[0x66, 0x99], 0), (&[0x9e], 4), (&[0x9f], 0), (&[0x0f, 0xc8], 0), (&[0x27], OF), (&[0x2f], OF), (&[0x37], 0x8c4), (&[0x3f], 0x8c4), (&[0xd4, 10], 0x811), (&[0xd5, 10], 0x811), (&[0xf5], 0)];
        let (op, ignore) = list[r.below(14) as usize];
        o.extend(op);
        ignore
    });
}

#[test]
fn strings() {
    check("Zeichenketten", 100_000, |r, o, b| {
        o.push(0xbe); o.extend((b + 100 + r.below(400)).to_le_bytes());
        o.push(0xbf); o.extend((b + 100 + r.below(400)).to_le_bytes());
        o.push(0xb9); o.extend(r.below(20).to_le_bytes());
        if r.below(3) == 0 { o.push(0xfd) }
        maybe16(r, o);
        let op = [0xa4, 0xa5, 0xa6, 0xa7, 0xaa, 0xab, 0xac, 0xad, 0xae, 0xaf][r.below(10) as usize];
        o.push(if op & 6 == 6 && r.below(2) == 0 { 0xf2 } else { 0xf3 });
        o.push(op);
        o.push(0xfc);
        0
    });
}

#[test]
fn floating_point() {
    check("Kommazahlen", 200_000, |r, o, b| {
        o.extend([0xdb, 0xe3]);
        // doppelte Genauigkeit, damit beide gleich runden
        o.extend([0xd9, 0x2d]); let at = o.len(); o.extend([0; 4]);
        let put = |o: &mut Vec<u8>, op: u8, k: u8, off: u32| { o.extend([op, k << 3 | 5]); o.extend((b + off).to_le_bytes()) };
        let turn = r.below(4) as usize;
        let mode = [0x27fu32, 0x67f, 0xa7f, 0xe7f][turn];
        // das Steuerwort steht im Code selbst
        let start = b - DATA as u32 + 0x1000;
        put(o, 0xdb, 0, 0);
        put(o, 0xdf, 0, 8);
        // andere Rundungsarten bilden wir nur beim Umwandeln in ganze Zahlen nach
        if turn != 0 { put(o, 0xd9, 0, 16) } else {
        put(o, 0xda, r.below(2) as u8, 16);
        let k = [0, 1, 4, 5, 6, 7][r.below(6) as usize];
        match r.below(4) {
            0 => o.extend([0xd8, 0xc1 | k << 3]),
            1 => o.extend([0xdc, 0xc1 | k << 3]),
            2 => o.extend([0xd9, [0xe0, 0xe1, 0xc9, 0xfc, 0xc1][r.below(5) as usize]]),
            _ => put(o, 0xde, k, 24),
        }
        }
        put(o, 0xdd, 2, 32);
        put(o, 0xd9, 2, 40);
        put(o, 0xdb, 2, 44);
        o.extend([0xd8, 0xd1, 0xdf, 0xe0]); // vergleichen, Status nach AX
        o.extend([0x66, 0x25, 0x00, 0x45]);
        put(o, 0xdb, 7, 48);
        put(o, 0xdd, 3, 64);
        let word = o.len() as u32 + 1;
        o[at..at + 4].copy_from_slice(&(start + word).to_le_bytes());
        o.push(0xc3);
        o.extend((mode as u16).to_le_bytes());
        0x8d5
    });
}
