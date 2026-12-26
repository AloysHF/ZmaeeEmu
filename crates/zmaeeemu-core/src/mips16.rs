//! Little-endian MIPS16 execution for position-independent applets.
//! The compact register bank contains s0, s1, v0, v1, a0..a3.
use crate::consts::{APPLET_ENTRY_OFF, ROOT_TABLE_ADDR};
use crate::cpu::StepOutcome;
use crate::mem::{GuestMem, MemError};
use crate::plat;

const T: usize = 24;
const SP: usize = 29;
const RA: usize = 31;
const BANK: [usize; 8] = [16, 17, 2, 3, 4, 5, 6, 7];

#[derive(Default)]
pub(crate) struct Mips16 {
    pc: u32,
    regs: [u32; 32],
    pending: Option<u32>,
    hi: u32,
    lo: u32,
}

fn signed(v: u32, bits: u32) -> u32 {
    (((v << (32 - bits)) as i32) >> (32 - bits)) as u32
}

impl Mips16 {
    pub fn set_pc(&mut self, pc: u32) {
        self.pc = pc & !1;
        self.pending = None;
    }

    pub fn set_result(&mut self, lo: u32, hi: Option<u32>) {
        self.regs[2] = lo;
        if let Some(hi) = hi {
            self.regs[3] = hi;
        }
    }

    // The service dispatcher addresses arguments by their ARM ABI positions.
    fn abi_index(r: u8) -> usize {
        match r {
            0..=3 => r as usize + 4,
            armv4t_emu::reg::SP => SP,
            armv4t_emu::reg::LR => RA,
            _ => unreachable!("unsupported ABI register {r}"),
        }
    }

    pub fn get(&self, r: u8) -> u32 {
        match r {
            armv4t_emu::reg::PC => self.pc,
            armv4t_emu::reg::CPSR => 0,
            _ => self.regs[Self::abi_index(r)],
        }
    }

    pub fn set(&mut self, r: u8, v: u32) {
        match r {
            armv4t_emu::reg::PC => self.set_pc(v),
            armv4t_emu::reg::CPSR => {}
            _ => self.regs[Self::abi_index(r)] = v,
        }
    }

    pub fn step(&mut self, mem: &mut GuestMem) -> StepOutcome {
        let pc = self.pc;
        match self.execute(mem) {
            Ok(true) => StepOutcome::Running,
            Ok(false) => {
                log::warn!(
                    "unsupported MIPS16 instruction at {pc:#x}: {:#010x}",
                    mem.read_u32(pc).unwrap_or_default()
                );
                StepOutcome::Faulted(pc)
            }
            Err(e) => {
                log::debug!("MIPS16 memory fault at {pc:#x}: {e}");
                StepOutcome::Faulted(pc)
            }
        }
    }

    fn execute(&mut self, mem: &mut GuestMem) -> Result<bool, MemError> {
        let pc = self.pc;
        let first = mem.read_u16(pc)? as u32;
        let ext = first >> 11 == 30;
        let op = if ext {
            mem.read_u16(pc + 2)? as u32
        } else {
            first
        };
        let next = pc + if ext { 4 } else { 2 };
        // JR/JALR execute one delay slot. Compact jumps transfer immediately.
        let delayed = self.pending.take();
        self.pc = delayed.unwrap_or(next);
        let base_pc = if delayed.is_some() {
            pc.wrapping_sub(2)
        } else {
            pc
        } & !3;
        let major = op >> 11;
        let rx = BANK[(op >> 8 & 7) as usize];
        let ry = BANK[(op >> 5 & 7) as usize];
        let rz = BANK[(op >> 2 & 7) as usize];
        let r = &mut self.regs;
        let (x, y) = (r[rx], r[ry]);
        // EXTEND supplies the upper 11 bits in two discontiguous fields.
        let imm = ((first & 31) << 11) | (first & 0x7e0) | (op & 31);
        let u8imm = if ext { imm } else { op & 255 };
        let s8imm = if ext { signed(imm, 16) } else { signed(op, 8) };
        let offset = |scale| {
            if ext {
                signed(imm, 16)
            } else {
                (op & 31) << scale
            }
        };
        let word = if ext { signed(imm, 16) } else { (op & 255) * 4 };
        let limit = if ext { s8imm } else { u8imm };
        let stack = r[SP].wrapping_add(word);
        let branch = next.wrapping_add(s8imm << 1);
        match major {
            0 => r[rx] = stack,
            1 => r[rx] = base_pc.wrapping_add(word),
            2 => self.pc = next.wrapping_add(if ext { s8imm } else { signed(op, 11) } << 1),
            4 | 5 => {
                if (x == 0) == (major == 4) {
                    self.pc = branch
                }
            }
            6 => {
                let shift = if ext {
                    (first >> 6) & 31
                } else {
                    ((op >> 2).wrapping_sub(1) & 7) + 1
                };
                r[rx] = match op & 3 {
                    0 => y << shift,
                    2 => y >> shift,
                    3 => ((y as i32) >> shift) as u32,
                    _ => return Ok(false),
                };
            }
            // ADDIU with a separate destination uses a 4- or 15-bit immediate.
            8 if op & 16 == 0 => {
                let delta = if ext {
                    signed(((first & 15) << 11) | (first & 0x7f0) | (op & 15), 15)
                } else {
                    signed(op, 4)
                };
                r[ry] = x.wrapping_add(delta);
            }
            9 => r[rx] = x.wrapping_add(s8imm),
            10 => r[T] = u32::from((x as i32) < (limit as i32)),
            11 => r[T] = u32::from(x < limit),
            // I8 group: conditional branches, stack operations and register moves.
            12 => match op >> 8 & 7 {
                cond @ (0 | 1) => {
                    if (r[T] == 0) == (cond == 0) {
                        self.pc = branch
                    }
                }
                2 => mem.write_u32(stack, r[RA])?,
                3 => r[SP] = r[SP].wrapping_add(if ext { s8imm } else { s8imm << 3 }),
                5 if !ext => {
                    let to = ((op & 24) | ((op >> 5) & 7)) as usize;
                    if to != 0 {
                        r[to] = r[BANK[(op & 7) as usize]];
                    }
                }
                7 if !ext => r[ry] = r[(op & 31) as usize],
                _ => return Ok(false),
            },
            13 => r[rx] = u8imm,
            14 => r[T] = x ^ u8imm,
            16 => r[ry] = signed(mem.read_u8(x.wrapping_add(offset(0)))? as u32, 8),
            17 => r[ry] = signed(mem.read_u16(x.wrapping_add(offset(1)))? as u32, 16),
            18 => r[rx] = mem.read_u32(stack)?,
            19 => r[ry] = mem.read_u32(x.wrapping_add(offset(2)))?,
            20 => r[ry] = mem.read_u8(x.wrapping_add(offset(0)))? as u32,
            21 => r[ry] = mem.read_u16(x.wrapping_add(offset(1)))? as u32,
            22 => r[rx] = mem.read_u32(base_pc.wrapping_add(word))?,
            24 => mem.write_u8(x.wrapping_add(offset(0)), y as u8)?,
            25 => mem.write_u16(x.wrapping_add(offset(1)), y as u16)?,
            26 => mem.write_u32(stack, x)?,
            27 => mem.write_u32(x.wrapping_add(offset(2)), y)?,
            28 if !ext => {
                r[rz] = match op & 3 {
                    1 => x.wrapping_add(y),
                    3 => x.wrapping_sub(y),
                    _ => return Ok(false),
                }
            }
            // RR group: register jumps, arithmetic and HI/LO operations.
            29 if !ext => match op & 31 {
                0 => {
                    let mode = (op >> 5) & 7;
                    if mode & 3 == 3 || delayed.is_some() {
                        return Ok(false);
                    }
                    let target = if mode & 1 != 0 { r[RA] } else { x };
                    let compact = mode & 4 != 0;
                    if mode & 2 != 0 {
                        r[RA] = (next + if compact { 0 } else { 2 }) | 1;
                    }
                    if compact {
                        self.pc = target & !1
                    } else {
                        self.pending = Some(target & !1)
                    }
                }
                2 => r[T] = u32::from((x as i32) < (y as i32)),
                3 => r[T] = u32::from(x < y),
                4 => r[ry] = y.wrapping_shl(x),
                6 => r[ry] = y.wrapping_shr(x),
                7 => r[ry] = (y as i32).wrapping_shr(x) as u32,
                10 => r[T] = x ^ y,
                11 => r[rx] = y.wrapping_neg(),
                12 => r[rx] = x & y,
                13 => r[rx] = x | y,
                14 => r[rx] = x ^ y,
                15 => r[rx] = !y,
                16 => r[rx] = self.hi,
                17 => {
                    r[rx] = match op >> 5 & 7 {
                        0 => x & 255,
                        1 => x & 65535,
                        4 => signed(x, 8),
                        5 => signed(x, 16),
                        _ => return Ok(false),
                    }
                }
                18 => r[rx] = self.lo,
                24 | 25 => {
                    let prod = if op & 1 == 0 {
                        (x as i32 as i64 * y as i32 as i64) as u64
                    } else {
                        x as u64 * y as u64
                    };
                    self.hi = (prod >> 32) as u32;
                    self.lo = prod as u32;
                }
                26 if y != 0 => {
                    self.lo = (x as i32).wrapping_div(y as i32) as u32;
                    self.hi = (x as i32).wrapping_rem(y as i32) as u32;
                }
                27 if y != 0 => {
                    self.lo = x / y;
                    self.hi = x % y;
                }
                _ => return Ok(false),
            },
            _ => return Ok(false),
        }
        Ok(true)
    }
}

/// The GOT starts with two reserved words. Local page references include
/// zero (the first page), while external references encode root slot indices.
pub(crate) fn relocate(
    payload: &[u8],
    got: usize,
    base: u32,
    mem: &mut GuestMem,
) -> Option<Mips16> {
    if got < 4
        || !got.is_multiple_of(4)
        || payload.len() > (crate::consts::BLOB_SIZE - APPLET_ENTRY_OFF) as usize
    {
        return None;
    }
    let table = payload.get(got..)?;
    if !table.starts_with(&[0, 0, 0, 0, 0, 0, 0, 128]) {
        return None;
    }
    let count = u32::from_le_bytes(*table.last_chunk::<4>()?) as usize;
    let split = table
        .len()
        .checked_sub(count.checked_mul(8)?.checked_add(4)?)?;
    if split < 8 || !split.is_multiple_of(4) {
        return None;
    }
    // Validate every range before modifying the mapped image.
    let mut remaining = got;
    let ranges = table[split..table.len() - 4]
        .as_chunks::<8>()
        .0
        .iter()
        .map(|d| {
            let start = u32::from_le_bytes(d[..4].try_into().unwrap()) as usize;
            let len = u32::from_le_bytes(d[4..].try_into().unwrap()) as usize;
            (start, len)
        });
    for (start, len) in ranges.clone() {
        if !start.is_multiple_of(4) || !len.is_multiple_of(4) || start.checked_add(len)? > got {
            return None;
        }
        remaining = remaining.checked_sub(len)?;
    }
    // A zero in the page prefix denotes the load base. After the first
    // non-page symbol it marks the end of the populated table.
    let mut local = true;
    for (i, entry) in table[8..split].as_chunks::<4>().0.iter().enumerate() {
        let v = u32::from_le_bytes(*entry);
        if v & 0xffff != 0 {
            local = false
        }
        if v == 0 && !local {
            break;
        }
        let addr =
            if (plat::MIPS_IMPORT..plat::MIPS_IMPORT + plat::ROOT_TABLE_SIZE / 4).contains(&v) {
                let off = match v - plat::MIPS_IMPORT {
                    plat::MIPS_MEMSET => plat::root::MEMSET,
                    plat::MIPS_MEMCPY => plat::root::MEMCPY,
                    index => index * 4,
                };
                plat::trap(ROOT_TABLE_ADDR + off)
            } else {
                base.wrapping_add(v)
            };
        mem.write_u32(base + got as u32 + 8 + i as u32 * 4, addr)
            .ok()?;
    }
    for (start, len) in ranges {
        let pointers = &payload[start..start + len];
        for (i, entry) in pointers.as_chunks::<4>().0.iter().enumerate() {
            let v = u32::from_le_bytes(*entry);
            if v != 0 {
                mem.write_u32(base + start as u32 + i as u32 * 4, base.wrapping_add(v))
                    .ok()?;
            }
        }
    }
    Some(Mips16::default())
}

/// A library entry only registers its object size and vtable. Give it a fresh
/// register bank and a bounded instruction budget, without nested host calls.
pub(crate) fn register_library(
    app: &crate::format::AppPackage,
    blob: u32,
    size: u32,
    sp: u32,
    mem: &mut GuestMem,
) -> Option<u32> {
    let base = blob + APPLET_ENTRY_OFF;
    let out = base + app.payload_size;
    mem.write(blob, &app.header).ok()?;
    mem.write_u32(blob + crate::consts::ROOT_SLOT_OFF, ROOT_TABLE_ADDR)
        .ok()?;
    mem.write(base, &app.payload).ok()?;
    let mut cpu = relocate(&app.payload, app.got_offset(), base, mem)?;
    cpu.regs[4] = out;
    cpu.regs[5] = out + 4;
    cpu.regs[SP] = sp.checked_sub(16)?;
    cpu.regs[RA] = crate::consts::STOP_ADDRESS;
    cpu.set_pc(base);
    for _ in 0..4096 {
        if cpu.pc == crate::consts::STOP_ADDRESS {
            let bytes = mem.read_u32(out).ok()?;
            if !(4..=crate::consts::BLOB_SIZE).contains(&bytes) {
                return None;
            }
            for offset in (0..size).step_by(4) {
                let method = mem.read_u32(out + 4 + offset).ok()?;
                if !(base..out).contains(&(method & !1)) {
                    return None;
                }
            }
            return Some(bytes);
        }
        if !(base..out).contains(&cpu.pc) || !matches!(cpu.step(mem), StepOutcome::Running) {
            return None;
        }
    }
    log::warn!(
        "MIPS16 library registration budget exhausted at {:#x}",
        cpu.pc
    );
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mips_relocation_validates_all_ranges_before_writing() {
        let base = APPLET_ENTRY_OFF;
        let mut image: Vec<u8> = [
            9u32,
            0,
            0,
            0x8000_0000,
            0,
            5,
            0xf000_0002,
            0xf000_0416,
            0xf000_0417,
            0,
            12,
            1,
        ]
        .into_iter()
        .flat_map(u32::to_le_bytes)
        .collect();
        let mut mem = GuestMem::new(&[], &image, 16);
        assert!(relocate(&image, 8, base, &mut mem).is_none());
        assert_eq!(mem.read_u32(base + 20), Ok(5));
        image[40] = 8;
        relocate(&image, 8, base, &mut mem).unwrap();
        assert_eq!(mem.read_u32(base), Ok(base + 9));
        assert_eq!(mem.read_u32(base + 4), Ok(0));
        assert_eq!(mem.read_u32(base + 16), Ok(base));
        assert_eq!(mem.read_u32(base + 20), Ok(base + 5));
        for (offset, slot) in [
            (24, plat::root::MALLOC),
            (28, plat::root::MEMSET),
            (32, plat::root::MEMCPY),
        ] {
            assert_eq!(
                mem.read_u32(base + offset),
                Ok(plat::trap(ROOT_TABLE_ADDR + slot))
            );
        }
    }

    #[test]
    fn mips_immediates_and_unknown_instructions() {
        let mut mem = GuestMem::new(&[], &[], 16);
        let mut cpu = Mips16::default();
        cpu.set_pc(APPLET_ENTRY_OFF);
        for op in [0x6ac8, 0x52ff, 0x5aff] {
            mem.write_u16(cpu.pc, op).unwrap();
            assert!(matches!(cpu.step(&mut mem), StepOutcome::Running));
            if op == 0x52ff {
                assert_eq!(cpu.regs[T], 1);
            }
        }
        assert_eq!(cpu.regs[T], 1);
        mem.write_u16(cpu.pc, 0xffff).unwrap();
        assert!(matches!(cpu.step(&mut mem), StepOutcome::Faulted(_)));
    }
}
