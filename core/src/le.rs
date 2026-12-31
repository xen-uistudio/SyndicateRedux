// SPDX-FileCopyrightText: 2026 Patrick Pohl
// SPDX-License-Identifier: GPL-3.0-only
//! Lädt ein DOS4GW-Programm (Format LE) in den Speicher und trägt die verschobenen Adressen ein.

pub struct Loaded { pub entry: u32, pub stack: u32, pub objects: Vec<Object> }
pub struct Object { pub base: u32, pub size: u32, pub flags: u32 }

/// `shift` verschiebt alle Teile, damit das erste Megabyte für DOS und den Bildspeicher frei bleibt.
pub fn load(file: &[u8], mem: &mut [u8], shift: u32) -> Result<Loaded, String> {
    let broken = || "Die MAIN.EXE ist beschädigt oder kein DOS4GW-Programm.".to_string();
    let d32 = |o: usize| file.get(o..o + 4).map(|b| u32::from_le_bytes(b.try_into().unwrap())).ok_or_else(broken);
    let d16 = |o: usize| file.get(o..o + 2).map(|b| u16::from_le_bytes(b.try_into().unwrap())).ok_or_else(broken);
    let d8 = |o: usize| file.get(o).copied().ok_or_else(broken);
    if file.get(..2) != Some(b"MZ") { return Err(broken()); }
    let h = d32(0x3c)? as usize;
    if file.get(h..h + 2) != Some(b"LE") { return Err(broken()); }
    let word = |o: usize| d32(h + o);
    let (pages, page, last) = (word(0x14)?, word(0x28)?, word(0x2c)?);
    let (table, count) = (h + word(0x40)? as usize, word(0x44)?);
    let (fix_pages, fix_records) = (h + word(0x68)? as usize, h + word(0x6c)? as usize);
    let data = word(0x80)? as usize;
    if page != 4096 { return Err(broken()); }

    let mut objects = vec![];
    let mut first = vec![];
    for i in 0..count as usize {
        let o = table + 24 * i;
        let (size, base, flags, index, n) = (d32(o)?, d32(o + 4)?.wrapping_add(shift), d32(o + 8)?, d32(o + 12)?, d32(o + 16)?);
        if base as usize + size as usize + 4096 > mem.len() { return Err(broken()); }
        for p in 0..n {
            let number = index + p; // ab 1
            let from = data + (number as usize - 1) * 4096;
            let len = if number == pages { last } else { 4096 } as usize;
            let to = (base + p * 4096) as usize;
            mem[to..to + len].copy_from_slice(file.get(from..from + len).ok_or_else(broken)?);
        }
        first.push((index, n));
        objects.push(Object { base, size, flags });
    }
    for (o, &(index, n)) in objects.iter().zip(&first) {
        for p in 0..n {
            let number = (index + p - 1) as usize;
            let (mut at, end) = (fix_records + d32(fix_pages + 4 * number)? as usize, fix_records + d32(fix_pages + 4 * number + 4)? as usize);
            while at < end {
                let (kind, flags, off) = (d8(at)?, d8(at + 1)?, d16(at + 2)? as i16 as i32);
                at += 4;
                if flags & 3 != 0 || kind & 0x20 != 0 { return Err(broken()); }
                let target = if flags & 0x40 != 0 { at += 2; d16(at - 2)? as usize } else { at += 1; d8(at - 1)? as usize };
                let base = objects.get(target.wrapping_sub(1)).ok_or_else(broken)?.base;
                let offset = match kind & 15 { 2 => 0, _ if flags & 0x10 != 0 => { at += 4; d32(at - 4)? } _ => { at += 2; d16(at - 2)? as u32 } };
                let to = (o.base as i32 + p as i32 * 4096 + off) as usize;
                let v = base + offset;
                match kind & 15 {
                    7 => mem[to..to + 4].copy_from_slice(&v.to_le_bytes()),
                    8 => mem[to..to + 4].copy_from_slice(&v.wrapping_sub(to as u32 + 4).to_le_bytes()),
                    // Selektoren: bei uns ist alles flach
                    2 => mem[to..to + 2].copy_from_slice(&crate::machine::FLAT_DS.to_le_bytes()),
                    5 => mem[to..to + 2].copy_from_slice(&(v as u16).to_le_bytes()),
                    3 => { mem[to..to + 2].copy_from_slice(&(v as u16).to_le_bytes()); mem[to + 2..to + 4].copy_from_slice(&crate::machine::FLAT_CS.to_le_bytes()); }
                    6 => { mem[to..to + 4].copy_from_slice(&v.to_le_bytes()); mem[to + 4..to + 6].copy_from_slice(&crate::machine::FLAT_CS.to_le_bytes()); }
                    k => return Err(format!("Unbekannte Adressart {k} in der MAIN.EXE.")),
                }
            }
        }
    }
    let at = |obj: u32, off: u32| objects.get(obj as usize - 1).map(|o| o.base + off).ok_or_else(broken);
    Ok(Loaded { entry: at(word(0x18)?, word(0x1c)?)?, stack: at(word(0x20)?, word(0x24)?)?, objects })
}
