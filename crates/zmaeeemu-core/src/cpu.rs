//! CPU execution loop.
//!
//! Drives the pure-Rust ARMv4T interpreter and completes the ARMv5TE
//! instructions ZMAEE applets use, including interworking `BLX`, doubleword
//! transfers and DSP multiplies. Service calls trap before the first instruction
//! of a shim address is executed; the caller checks [`ArmCpu::pc`] first.

use armv4t_emu::{reg, Cpu, Memory};
use log::debug;

use crate::consts::STOP_ADDRESS;
use crate::mem::{GuestMem, MemError};

struct MemAdapter<'a> {
    mem: &'a mut GuestMem,
    read_faults: u64,
    write_faults: u64,
}

impl<'a> MemAdapter<'a> {
    fn new(mem: &'a mut GuestMem) -> Self {
        Self {
            mem,
            read_faults: 0,
            write_faults: 0,
        }
    }
}

impl Memory for MemAdapter<'_> {
    fn r8(&mut self, addr: u32) -> u8 {
        self.mem.read_u8(addr).unwrap_or_else(|e| {
            self.read_faults += 1;
            debug!("cpu read fault @ {addr:#010x}: {e}");
            0
        })
    }
    fn r16(&mut self, addr: u32) -> u16 {
        self.mem.read_u16(addr).unwrap_or_else(|e| {
            self.read_faults += 1;
            debug!("cpu read fault @ {addr:#010x}: {e}");
            0
        })
    }
    fn r32(&mut self, addr: u32) -> u32 {
        self.mem.read_u32(addr).unwrap_or_else(|e| {
            self.read_faults += 1;
            debug!("cpu read fault @ {addr:#010x}: {e}");
            0
        })
    }
    fn w8(&mut self, addr: u32, val: u8) {
        if let Err(MemError::Unmapped(a)) = self.mem.write_u8(addr, val) {
            self.write_faults += 1;
            debug!("cpu write fault @ {a:#010x}");
        }
    }
    fn w16(&mut self, addr: u32, val: u16) {
        if let Err(MemError::Unmapped(a)) = self.mem.write_u16(addr, val) {
            self.write_faults += 1;
            debug!("cpu write fault @ {a:#010x}");
        }
    }
    fn w32(&mut self, addr: u32, val: u32) {
        if let Err(MemError::Unmapped(a)) = self.mem.write_u32(addr, val) {
            self.write_faults += 1;
            debug!("cpu write fault @ {a:#010x}");
        }
    }
}

fn arm_condition_met(condition: u8, cpsr: u32) -> bool {
    let n = cpsr & (1 << 31) != 0;
    let z = cpsr & (1 << 30) != 0;
    let c = cpsr & (1 << 29) != 0;
    let v = cpsr & (1 << 28) != 0;
    match condition {
        0 => z,
        1 => !z,
        2 => c,
        3 => !c,
        4 => n,
        5 => !n,
        6 => v,
        7 => !v,
        8 => c && !z,
        9 => !c || z,
        10 => n == v,
        11 => n != v,
        12 => !z && n == v,
        13 => z || n != v,
        _ => true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::consts::APPLET_ENTRY_OFF;

    #[test]
    fn clz_counts_zero_and_nonzero_values_and_preserves_flags() {
        let mut cpu = ArmCpu::new();
        let mut mem = GuestMem::new(&[], &[], 0);
        for (condition, input, expected) in [
            (0xe, 0, 32),
            (0xe, 0x10000, 15),
            (0xe, 0x80000000, 0),
            (0, 1, 99),
        ] {
            cpu.set_pc(APPLET_ENTRY_OFF);
            cpu.reg_set(2, input);
            cpu.reg_set(3, 99);
            let status = cpu.reg_get(reg::CPSR) & !(1 << 30);
            cpu.reg_set(reg::CPSR, status);
            mem.write_u32(APPLET_ENTRY_OFF, (condition << 28) | 0x016f_3f12)
                .unwrap();
            assert_eq!(cpu.step_once(&mut mem), StepOutcome::Running);
            assert_eq!(cpu.reg_get(3), expected);
            assert_eq!(cpu.reg_get(reg::CPSR), status);
            assert_eq!(cpu.pc(), APPLET_ENTRY_OFF + 4);
        }
    }

    #[test]
    fn doubleword_transfers_store_and_reload_a_register_pair() {
        let mut program = Vec::new();
        program.extend_from_slice(&0xe1e0_20f8u32.to_le_bytes()); // strd r2, r3, [r0, #8]!
        program.extend_from_slice(&0xe000_40d1u32.to_le_bytes()); // ldrd r4, r5, [r0], -r1
        let mut mem = GuestMem::new(&[], &program, 0);
        let mut cpu = ArmCpu::new();
        cpu.set_pc(APPLET_ENTRY_OFF);
        cpu.reg_set(0, 0x400);
        cpu.reg_set(1, 8);
        cpu.reg_set(2, 0x1234_5678);
        cpu.reg_set(3, 0x9abc_def0);

        assert_eq!(cpu.step_once(&mut mem), StepOutcome::Running);
        assert_eq!(cpu.reg_get(0), 0x408);
        assert_eq!(mem.read_u32(0x408), Ok(0x1234_5678));
        assert_eq!(mem.read_u32(0x40c), Ok(0x9abc_def0));
        assert_eq!(cpu.run(&mut mem, 1), (1, StepOutcome::Running));
        assert_eq!(cpu.reg_get(0), 0x400);
        assert_eq!(cpu.reg_get(4), 0x1234_5678);
        assert_eq!(cpu.reg_get(5), 0x9abc_def0);
    }

    #[test]
    fn conditional_doubleword_store_only_faults_when_executed() {
        let instruction = 0x01c0_30f0u32; // strdeq with an invalid odd register pair.
        let mut mem = GuestMem::new(&[], &instruction.to_le_bytes(), 0);
        let mut cpu = ArmCpu::new();
        cpu.set_pc(APPLET_ENTRY_OFF);
        cpu.reg_set(0, 0x400);
        assert_eq!(cpu.step_once(&mut mem), StepOutcome::Running);
        assert_eq!(cpu.pc(), APPLET_ENTRY_OFF + 4);

        cpu.set_pc(APPLET_ENTRY_OFF);
        cpu.reg_set(reg::CPSR, cpu.reg_get(reg::CPSR) | (1 << 30));
        assert_eq!(
            cpu.step_once(&mut mem),
            StepOutcome::Faulted(APPLET_ENTRY_OFF)
        );
        assert_eq!(cpu.pc(), APPLET_ENTRY_OFF);
        assert_eq!(mem.read_u32(0x400), Ok(0));
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StepOutcome {
    Running,
    Returned,
    /// The interpreter rejected an instruction (undefined / unmapped fetch).
    Faulted(u32),
}

#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub struct ArmCpu {
    cpu: Cpu,
    read_faults: u64,
    write_faults: u64,
}

impl ArmCpu {
    pub fn new() -> Self {
        Self {
            cpu: Cpu::new(),
            read_faults: 0,
            write_faults: 0,
        }
    }

    /// Reads a register. R13/R14 are banked per processor mode, so the access
    /// must go through the mode the guest is actually running in — the core
    /// starts in Supervisor, and writing R14 through the User bank silently
    /// loses the return address.
    pub fn reg_get(&self, r: u8) -> u32 {
        self.cpu.reg_get(self.cpu.mode(), r)
    }

    pub fn reg_set(&mut self, r: u8, v: u32) {
        let mode = self.cpu.mode();
        self.cpu.reg_set(mode, r, v);
    }

    pub fn pc(&self) -> u32 {
        self.reg_get(reg::PC)
    }

    pub fn set_pc(&mut self, v: u32) {
        self.reg_set(reg::PC, v);
    }

    pub fn thumb_mode(&self) -> bool {
        self.cpu.thumb_mode()
    }

    pub fn sp(&self) -> u32 {
        self.reg_get(reg::SP)
    }

    pub fn lr(&self) -> u32 {
        self.reg_get(reg::LR)
    }

    pub fn faults(&self) -> (u64, u64) {
        (self.read_faults, self.write_faults)
    }

    /// Executes a single instruction. `pc` must already be aligned; the
    /// caller is responsible for trap checks and the stop sentinel.
    pub fn step_once(&mut self, mem: &mut GuestMem) -> StepOutcome {
        let pc = self.pc();
        let aligned = if self.thumb_mode() { pc & !1 } else { pc & !3 };
        if aligned != pc {
            self.reg_set(reg::PC, aligned);
        }
        let mut adapter = MemAdapter::new(mem);
        let ok = self.execute(&mut adapter, aligned);
        self.read_faults += adapter.read_faults;
        self.write_faults += adapter.write_faults;
        if ok {
            StepOutcome::Running
        } else {
            StepOutcome::Faulted(aligned)
        }
    }

    /// Runs until the stop sentinel, a fault, or the budget is exhausted.
    pub fn run(&mut self, mem: &mut GuestMem, budget: u64) -> (u64, StepOutcome) {
        let mut adapter = MemAdapter::new(mem);
        let mut executed = 0u64;
        let outcome = loop {
            if executed >= budget {
                break StepOutcome::Running;
            }
            let pc = self.pc();
            let aligned = if self.thumb_mode() { pc & !1 } else { pc & !3 };
            if aligned != pc {
                self.reg_set(reg::PC, aligned);
            }
            if aligned == STOP_ADDRESS {
                break StepOutcome::Returned;
            }
            if self.execute(&mut adapter, aligned) {
                executed += 1;
            } else {
                break StepOutcome::Faulted(aligned);
            }
        };
        self.read_faults += adapter.read_faults;
        self.write_faults += adapter.write_faults;
        (executed, outcome)
    }

    fn execute(&mut self, mem: &mut MemAdapter<'_>, pc: u32) -> bool {
        self.step_predecoded(mem, pc)
            .unwrap_or_else(|| self.cpu.step(mem))
    }

    fn step_predecoded(&mut self, mem: &mut MemAdapter<'_>, pc: u32) -> Option<bool> {
        if self.thumb_mode() {
            let insn = mem.r16(pc);
            if insn & 0xFF87 == 0x4780 {
                let rm = ((insn >> 3) & 0x0F) as u8;
                let target = self.reg_get(rm);
                self.reg_set(reg::LR, pc.wrapping_add(3));
                self.set_interworked_target(target);
                return Some(true);
            }
            let prefix = insn;
            if prefix & 0xF800 == 0xF000 {
                let suffix = mem.r16(pc + 2);
                if suffix & 0xF800 == 0xE800 {
                    let raw = (((prefix & 0x07FF) as u32) << 12) | ((suffix & 0x07FF) as u32) << 1;
                    let offset = ((raw << 9) as i32 >> 9) as u32;
                    let target = pc.wrapping_add(4).wrapping_add(offset) & !3;
                    self.reg_set(reg::LR, pc.wrapping_add(5));
                    self.reg_set(reg::PC, target);
                    let cpsr = self.reg_get(reg::CPSR) & !(1 << 5);
                    self.reg_set(reg::CPSR, cpsr);
                    return Some(true);
                }
            }
            return None;
        }
        let insn = mem.r32(pc);
        // ARMv5 CLZ overlaps the ARMv4 register-shift encoding with Rs=PC.
        if insn & 0x0fff_0ff0 == 0x016f_0f10 {
            if arm_condition_met((insn >> 28) as u8, self.reg_get(reg::CPSR)) {
                let src = (insn & 15) as u8;
                let dst = ((insn >> 12) & 15) as u8;
                if src == reg::PC || dst == reg::PC {
                    log::warn!("invalid CLZ {insn:#010x} at {pc:#x}");
                    return Some(false);
                }
                self.reg_set(dst, self.reg_get(src).leading_zeros());
            }
            self.set_pc(pc.wrapping_add(4));
            return Some(true);
        }
        // SWP/SWPB. The interpreter's `HwSgnXferR` pattern (mask 0x0e400f90)
        // also matches SWP because bit22 is masked out and S/H are unchecked;
        // its store path then trips `debug_assert!(s == 0 && h == 1)`. Handle
        // the exchange here so applets using SWP run at all.
        if insn & 0x0FB0_0FF0 == 0x0100_0090 {
            if arm_condition_met(((insn >> 28) & 0xF) as u8, self.reg_get(reg::CPSR)) {
                let byte = insn & (1 << 22) != 0;
                let rn = ((insn >> 16) & 0xF) as u8;
                let rd = ((insn >> 12) & 0xF) as u8;
                let rm = (insn & 0xF) as u8;
                let addr = self.reg_get(rn);
                let new_val = self.reg_get(rm);
                if byte {
                    let old = mem.r8(addr);
                    mem.w8(addr, new_val as u8);
                    self.reg_set(rd, old as u32);
                } else {
                    let old = mem.r32(addr & !3);
                    mem.w32(addr & !3, new_val);
                    self.reg_set(rd, old);
                }
            }
            self.reg_set(reg::PC, pc.wrapping_add(4));
            return Some(true);
        }
        if insn & 0x0FFF_FFF0 == 0x012F_FF30 {
            let rm = (insn & 0x0F) as u8;
            let target = self.reg_get(rm);
            if arm_condition_met(((insn >> 28) & 0xF) as u8, self.reg_get(reg::CPSR)) {
                self.reg_set(reg::LR, pc.wrapping_add(4));
                self.set_interworked_target(target);
            } else {
                self.reg_set(reg::PC, pc.wrapping_add(4));
            }
            return Some(true);
        }
        if insn & 0xFE00_0000 == 0xFA00_0000 {
            let imm24 = insn & 0x00FF_FFFF;
            let offset = (((imm24 << 8) as i32 >> 8) as u32) << 2;
            let h = (insn >> 24) & 1;
            let target = pc.wrapping_add(8).wrapping_add(offset).wrapping_add(h << 1);
            self.reg_set(reg::LR, pc.wrapping_add(4));
            self.reg_set(reg::PC, target & !1);
            let cpsr = self.reg_get(reg::CPSR) | (1 << 5);
            self.reg_set(reg::CPSR, cpsr);
            return Some(true);
        }
        // ARMv4T decodes these ARMv5TE opcodes as signed halfword stores.
        if insn & 0x0e50_0fd0 == 0x0000_00d0 || insn & 0x0e50_00d0 == 0x0040_00d0 {
            return Some(self.step_doubleword(mem, pc, insn));
        }
        self.step_dsp_multiply(pc, insn).then_some(true)
    }

    fn step_doubleword(&mut self, mem: &mut MemAdapter<'_>, pc: u32, insn: u32) -> bool {
        let condition = (insn >> 28) as u8;
        let next_pc = pc.wrapping_add(4);
        if !arm_condition_met(condition, self.reg_get(reg::CPSR)) {
            self.set_pc(next_pc);
            return true;
        }

        let pre_index = insn & (1 << 24) != 0;
        let add = insn & (1 << 23) != 0;
        let immediate = insn & (1 << 22) != 0;
        let writeback_bit = insn & (1 << 21) != 0;
        let writeback = !pre_index || writeback_bit;
        let is_load = insn & (1 << 5) == 0;
        let base = ((insn >> 16) & 15) as u8;
        let first = ((insn >> 12) & 15) as u8;
        let offset_reg = (insn & 15) as u8;
        if condition == 15
            || !first.is_multiple_of(2)
            || first >= reg::LR
            || (!pre_index && writeback_bit)
            || (writeback && (base == reg::PC || base == first || base == first + 1))
            || (!immediate && (offset_reg == reg::PC || (writeback && offset_reg == base)))
        {
            log::warn!("invalid ARM doubleword instruction {insn:#010x} at {pc:#x}");
            return false;
        }

        let base_addr = if base == reg::PC {
            pc.wrapping_add(8)
        } else {
            self.reg_get(base)
        };
        let offset = if immediate {
            ((insn >> 4) & 0xf0) | (insn & 15)
        } else {
            self.reg_get(offset_reg)
        };
        let indexed = if add {
            base_addr.wrapping_add(offset)
        } else {
            base_addr.wrapping_sub(offset)
        };
        let addr = if pre_index { indexed } else { base_addr };
        if addr & 7 != 0 || !mem.mem.contains(addr, 8) {
            log::warn!(
                "ARM doubleword instruction {insn:#010x} at {pc:#x} cannot access {addr:#x}"
            );
            return false;
        }

        if is_load {
            self.reg_set(first, mem.r32(addr));
            self.reg_set(first + 1, mem.r32(addr + 4));
        } else {
            mem.w32(addr, self.reg_get(first));
            mem.w32(addr + 4, self.reg_get(first + 1));
        }
        if writeback {
            self.reg_set(base, indexed);
        }
        self.set_pc(next_pc);
        true
    }

    pub(crate) fn set_interworked_target(&mut self, target: u32) {
        self.reg_set(reg::PC, target & !1);
        let mut cpsr = self.reg_get(reg::CPSR);
        if target & 1 != 0 {
            cpsr |= 1 << 5;
        } else {
            cpsr &= !(1 << 5);
        }
        self.reg_set(reg::CPSR, cpsr);
    }

    fn half(&self, r: u8, high: bool) -> u32 {
        let v = self.reg_get(r);
        if high {
            v >> 16
        } else {
            v & 0xFFFF
        }
    }

    fn step_dsp_multiply(&mut self, pc: u32, insn: u32) -> bool {
        let ins = unarm::parse_arm(insn, pc, &unarm::Options::default());
        let handled = matches!(
            ins,
            unarm::Ins::Smla { .. }
                | unarm::Ins::Smul { .. }
                | unarm::Ins::Smlaw { .. }
                | unarm::Ins::Smulw { .. }
                | unarm::Ins::SmlalHalf { .. }
        );
        if !handled {
            return false;
        }
        if !arm_condition_met(((insn >> 28) & 0xF) as u8, self.reg_get(reg::CPSR)) {
            self.reg_set(reg::PC, pc.wrapping_add(4));
            return true;
        }
        let (rd, value) = match ins {
            unarm::Ins::Smla {
                rd,
                rn,
                rn_side,
                rm,
                rm_side,
                ra,
                ..
            } => {
                let prod = self.half(rn as u8, matches!(rn_side, unarm::RegSide::Top)) as i64
                    * self.half(rm as u8, matches!(rm_side, unarm::RegSide::Top)) as i64;
                (rd as u8, (prod + self.reg_get(ra as u8) as i64) as u32)
            }
            unarm::Ins::Smul {
                rd,
                rn,
                rn_side,
                rm,
                rm_side,
                ..
            } => {
                let prod = self.half(rn as u8, matches!(rn_side, unarm::RegSide::Top)) as i64
                    * self.half(rm as u8, matches!(rm_side, unarm::RegSide::Top)) as i64;
                (rd as u8, prod as u32)
            }
            unarm::Ins::Smlaw {
                rd,
                rn,
                rm,
                rm_side,
                ra,
                ..
            } => {
                let shifted = (self.reg_get(rn as u8) as i32 as i64
                    * self.half(rm as u8, matches!(rm_side, unarm::RegSide::Top)) as i64)
                    >> 16;
                (rd as u8, (self.reg_get(ra as u8) as i64 + shifted) as u32)
            }
            unarm::Ins::Smulw {
                rd,
                rn,
                rm,
                rm_side,
                ..
            } => {
                let shifted = (self.reg_get(rn as u8) as i32 as i64
                    * self.half(rm as u8, matches!(rm_side, unarm::RegSide::Top)) as i64)
                    >> 16;
                (rd as u8, shifted as u32)
            }
            unarm::Ins::SmlalHalf {
                rd_lo,
                rd_hi,
                rn,
                rn_side,
                rm,
                rm_side,
                ..
            } => {
                let acc =
                    ((self.reg_get(rd_hi as u8) as u64) << 32) | self.reg_get(rd_lo as u8) as u64;
                let prod = self.half(rn as u8, matches!(rn_side, unarm::RegSide::Top)) as i64
                    * self.half(rm as u8, matches!(rm_side, unarm::RegSide::Top)) as i64;
                let sum = acc.wrapping_add(prod as u64);
                self.reg_set(rd_hi as u8, (sum >> 32) as u32);
                (rd_lo as u8, sum as u32)
            }
            _ => unreachable!(),
        };
        self.reg_set(rd, value);
        self.reg_set(reg::PC, pc.wrapping_add(4));
        true
    }
}

impl Default for ArmCpu {
    fn default() -> Self {
        Self::new()
    }
}
