// SPDX-FileCopyrightText: 2026 Patrick Pohl
// SPDX-License-Identifier: GPL-3.0-only
//! Zerlegt Stellen der MAIN.EXE: dis <MAIN.EXE> <Adresse> <Zahl> | dis <MAIN.EXE> all (alles, mit Texten)
use iced_x86::*;
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let mut mem = vec![0u8; 0x800000];
    let l = swcore::le::load(&std::fs::read(&a[1]).unwrap(), &mut mem, 0x400000).unwrap();
    let mut f = IntelFormatter::new();
    f.options_mut().set_hex_prefix("0x");
    f.options_mut().set_hex_suffix("");
    let show = |i: &Instruction, f: &mut IntelFormatter| {
        let mut s = String::new();
        f.format(i, &mut s);
        for v in [i.immediate32(), i.memory_displacement32()] {
            if (0x550000..0x5f0000).contains(&v) && i.op_count() > 0 {
                let t: String = mem[v as usize..].iter().take(60).take_while(|b| (32..127).contains(*b)).map(|&b| b as char).collect();
                if t.len() > 3 { s += &format!("   ; \"{t}\""); break; }
            }
        }
        println!("{:06x} {s}", i.ip32());
    };
    if a[2] == "all" {
        eprintln!("entry {:x} stack {:x}", l.entry, l.stack);
        let o = &l.objects[0];
        let d = Decoder::with_ip(32, &mem[o.base as usize..(o.base + o.size) as usize], o.base as u64, 0);
        for i in d { show(&i, &mut f); }
    } else {
        let at = u32::from_str_radix(&a[2], 16).unwrap();
        for i in Decoder::with_ip(32, &mem[at as usize..], at as u64, 0).iter().take(a[3].parse().unwrap()) { show(&i, &mut f); }
    }
}
