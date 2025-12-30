//! CPU - Sharp LR35902 (Z80-like) processor
//!
//! The Game Boy CPU runs at 4.194304 MHz. This module contains
//! the register file, flags, and instruction execution.

use crate::mmu::Mmu;

/// CPU Flags (F register)
#[derive(Debug, Clone, Copy, Default)]
pub struct Flags {
    pub z: bool, // Zero
    pub n: bool, // Subtract
    pub h: bool, // Half Carry
    pub c: bool, // Carry
}

impl Flags {
    pub fn to_u8(&self) -> u8 {
        (if self.z { 0x80 } else { 0 })
            | (if self.n { 0x40 } else { 0 })
            | (if self.h { 0x20 } else { 0 })
            | (if self.c { 0x10 } else { 0 })
    }

    pub fn from_u8(&mut self, v: u8) {
        self.z = v & 0x80 != 0;
        self.n = v & 0x40 != 0;
        self.h = v & 0x20 != 0;
        self.c = v & 0x10 != 0;
    }
}

/// Sharp LR35902 CPU
pub struct Cpu {
    pub a: u8, pub b: u8, pub c: u8, pub d: u8,
    pub e: u8, pub h: u8, pub l: u8,
    pub f: Flags,
    pub sp: u16,
    pub pc: u16,
    pub ime: bool,
    pub ime_scheduled: bool,
    pub halted: bool,
    pub halt_bug: bool,
}

impl Cpu {
    pub fn new() -> Self {
        Self {
            a: 0, b: 0, c: 0, d: 0, e: 0, h: 0, l: 0,
            f: Flags::default(),
            sp: 0, pc: 0,
            ime: false, ime_scheduled: false,
            halted: false, halt_bug: false,
        }
    }

    pub fn init_post_boot(&mut self) {
        self.a = 0x01; self.f.from_u8(0xB0);
        self.b = 0x00; self.c = 0x13;
        self.d = 0x00; self.e = 0xD8;
        self.h = 0x01; self.l = 0x4D;
        self.sp = 0xFFFE; self.pc = 0x0100;
        self.ime = true;
    }

    // 16-bit register pairs
    pub fn af(&self) -> u16 { ((self.a as u16) << 8) | (self.f.to_u8() as u16) }
    pub fn bc(&self) -> u16 { ((self.b as u16) << 8) | (self.c as u16) }
    pub fn de(&self) -> u16 { ((self.d as u16) << 8) | (self.e as u16) }
    pub fn hl(&self) -> u16 { ((self.h as u16) << 8) | (self.l as u16) }

    pub fn set_af(&mut self, v: u16) { self.a = (v >> 8) as u8; self.f.from_u8((v & 0xF0) as u8); }
    pub fn set_bc(&mut self, v: u16) { self.b = (v >> 8) as u8; self.c = v as u8; }
    pub fn set_de(&mut self, v: u16) { self.d = (v >> 8) as u8; self.e = v as u8; }
    pub fn set_hl(&mut self, v: u16) { self.h = (v >> 8) as u8; self.l = v as u8; }

    // Memory helpers
    fn fetch_byte(&mut self, mmu: &Mmu) -> u8 {
        let b = mmu.read(self.pc);
        self.pc = self.pc.wrapping_add(1);
        b
    }

    fn fetch_word(&mut self, mmu: &Mmu) -> u16 {
        let lo = self.fetch_byte(mmu) as u16;
        let hi = self.fetch_byte(mmu) as u16;
        (hi << 8) | lo
    }

    fn push(&mut self, mmu: &mut Mmu, v: u16) {
        self.sp = self.sp.wrapping_sub(1);
        mmu.write(self.sp, (v >> 8) as u8);
        self.sp = self.sp.wrapping_sub(1);
        mmu.write(self.sp, v as u8);
    }

    fn pop(&mut self, mmu: &Mmu) -> u16 {
        let lo = mmu.read(self.sp) as u16;
        self.sp = self.sp.wrapping_add(1);
        let hi = mmu.read(self.sp) as u16;
        self.sp = self.sp.wrapping_add(1);
        (hi << 8) | lo
    }

    pub fn step(&mut self, mmu: &mut Mmu) -> u8 {
        if self.ime_scheduled { self.ime = true; self.ime_scheduled = false; }
        if self.halted { return 4; }

        let opcode = if self.halt_bug {
            self.halt_bug = false;
            mmu.read(self.pc)
        } else {
            self.fetch_byte(mmu)
        };

        self.execute(opcode, mmu)
    }

    pub fn handle_interrupts(&mut self, mmu: &mut Mmu) {
        let if_reg = mmu.read(0xFF0F);
        let ie_reg = mmu.read(0xFFFF);
        let pending = if_reg & ie_reg & 0x1F;

        if pending != 0 {
            self.halted = false;
            if self.ime {
                for bit in 0..5 {
                    if pending & (1 << bit) != 0 {
                        self.ime = false;
                        mmu.write(0xFF0F, if_reg & !(1 << bit));
                        self.push(mmu, self.pc);
                        self.pc = 0x0040 + (bit as u16 * 8);
                        break;
                    }
                }
            }
        }
    }
}

// Instruction execution in separate impl block
include!("cpu_ops.rs");

impl Default for Cpu {
    fn default() -> Self { Self::new() }
}
