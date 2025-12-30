//! Debug - Complete debugging toolkit
//!
//! - Disassembler: Decode all 512 LR35902 instructions
//! - Memory viewer: Hex dump with ASCII
//! - VRAM viewer: Tile and sprite inspection
//! - CPU state inspector

use crate::cpu::Cpu;
use crate::mmu::Mmu;

/// Instruction disassembler for Sharp LR35902
pub struct Disassembler;

impl Disassembler {
    /// Disassemble an instruction at the given address
    /// Returns (mnemonic, length in bytes)
    pub fn disassemble(mmu: &Mmu, addr: u16) -> (String, u8) {
        let opcode = mmu.read(addr);
        
        if opcode == 0xCB {
            let cb_op = mmu.read(addr.wrapping_add(1));
            return Self::disassemble_cb(cb_op);
        }
        
        let (mnemonic, len) = match opcode {
            // NOP, STOP, HALT
            0x00 => ("NOP".to_string(), 1),
            0x10 => ("STOP".to_string(), 2),
            0x76 => ("HALT".to_string(), 1),
            
            // LD r16, nn
            0x01 => (format!("LD BC, ${:04X}", Self::read_word(mmu, addr + 1)), 3),
            0x11 => (format!("LD DE, ${:04X}", Self::read_word(mmu, addr + 1)), 3),
            0x21 => (format!("LD HL, ${:04X}", Self::read_word(mmu, addr + 1)), 3),
            0x31 => (format!("LD SP, ${:04X}", Self::read_word(mmu, addr + 1)), 3),
            
            // LD (r16), A
            0x02 => ("LD (BC), A".to_string(), 1),
            0x12 => ("LD (DE), A".to_string(), 1),
            0x22 => ("LD (HL+), A".to_string(), 1),
            0x32 => ("LD (HL-), A".to_string(), 1),
            
            // LD A, (r16)
            0x0A => ("LD A, (BC)".to_string(), 1),
            0x1A => ("LD A, (DE)".to_string(), 1),
            0x2A => ("LD A, (HL+)".to_string(), 1),
            0x3A => ("LD A, (HL-)".to_string(), 1),
            
            // LD (nn), SP
            0x08 => (format!("LD (${:04X}), SP", Self::read_word(mmu, addr + 1)), 3),
            
            // INC/DEC r16
            0x03 => ("INC BC".to_string(), 1),
            0x13 => ("INC DE".to_string(), 1),
            0x23 => ("INC HL".to_string(), 1),
            0x33 => ("INC SP".to_string(), 1),
            0x0B => ("DEC BC".to_string(), 1),
            0x1B => ("DEC DE".to_string(), 1),
            0x2B => ("DEC HL".to_string(), 1),
            0x3B => ("DEC SP".to_string(), 1),
            
            // INC r8
            0x04 => ("INC B".to_string(), 1),
            0x0C => ("INC C".to_string(), 1),
            0x14 => ("INC D".to_string(), 1),
            0x1C => ("INC E".to_string(), 1),
            0x24 => ("INC H".to_string(), 1),
            0x2C => ("INC L".to_string(), 1),
            0x34 => ("INC (HL)".to_string(), 1),
            0x3C => ("INC A".to_string(), 1),
            
            // DEC r8
            0x05 => ("DEC B".to_string(), 1),
            0x0D => ("DEC C".to_string(), 1),
            0x15 => ("DEC D".to_string(), 1),
            0x1D => ("DEC E".to_string(), 1),
            0x25 => ("DEC H".to_string(), 1),
            0x2D => ("DEC L".to_string(), 1),
            0x35 => ("DEC (HL)".to_string(), 1),
            0x3D => ("DEC A".to_string(), 1),
            
            // LD r8, n
            0x06 => (format!("LD B, ${:02X}", mmu.read(addr + 1)), 2),
            0x0E => (format!("LD C, ${:02X}", mmu.read(addr + 1)), 2),
            0x16 => (format!("LD D, ${:02X}", mmu.read(addr + 1)), 2),
            0x1E => (format!("LD E, ${:02X}", mmu.read(addr + 1)), 2),
            0x26 => (format!("LD H, ${:02X}", mmu.read(addr + 1)), 2),
            0x2E => (format!("LD L, ${:02X}", mmu.read(addr + 1)), 2),
            0x36 => (format!("LD (HL), ${:02X}", mmu.read(addr + 1)), 2),
            0x3E => (format!("LD A, ${:02X}", mmu.read(addr + 1)), 2),
            
            // Rotates A
            0x07 => ("RLCA".to_string(), 1),
            0x0F => ("RRCA".to_string(), 1),
            0x17 => ("RLA".to_string(), 1),
            0x1F => ("RRA".to_string(), 1),
            
            // ADD HL, r16
            0x09 => ("ADD HL, BC".to_string(), 1),
            0x19 => ("ADD HL, DE".to_string(), 1),
            0x29 => ("ADD HL, HL".to_string(), 1),
            0x39 => ("ADD HL, SP".to_string(), 1),
            
            // JR
            0x18 => (format!("JR ${:04X}", Self::relative_addr(addr, mmu.read(addr + 1))), 2),
            0x20 => (format!("JR NZ, ${:04X}", Self::relative_addr(addr, mmu.read(addr + 1))), 2),
            0x28 => (format!("JR Z, ${:04X}", Self::relative_addr(addr, mmu.read(addr + 1))), 2),
            0x30 => (format!("JR NC, ${:04X}", Self::relative_addr(addr, mmu.read(addr + 1))), 2),
            0x38 => (format!("JR C, ${:04X}", Self::relative_addr(addr, mmu.read(addr + 1))), 2),
            
            // Misc
            0x27 => ("DAA".to_string(), 1),
            0x2F => ("CPL".to_string(), 1),
            0x37 => ("SCF".to_string(), 1),
            0x3F => ("CCF".to_string(), 1),
            
            // LD r, r (0x40-0x7F)
            0x40..=0x7F if opcode != 0x76 => {
                let dst = Self::reg_name((opcode >> 3) & 7);
                let src = Self::reg_name(opcode & 7);
                (format!("LD {}, {}", dst, src), 1)
            }
            
            // ALU A, r (0x80-0xBF)
            0x80..=0x87 => (format!("ADD A, {}", Self::reg_name(opcode & 7)), 1),
            0x88..=0x8F => (format!("ADC A, {}", Self::reg_name(opcode & 7)), 1),
            0x90..=0x97 => (format!("SUB {}", Self::reg_name(opcode & 7)), 1),
            0x98..=0x9F => (format!("SBC A, {}", Self::reg_name(opcode & 7)), 1),
            0xA0..=0xA7 => (format!("AND {}", Self::reg_name(opcode & 7)), 1),
            0xA8..=0xAF => (format!("XOR {}", Self::reg_name(opcode & 7)), 1),
            0xB0..=0xB7 => (format!("OR {}", Self::reg_name(opcode & 7)), 1),
            0xB8..=0xBF => (format!("CP {}", Self::reg_name(opcode & 7)), 1),
            
            // RET cc
            0xC0 => ("RET NZ".to_string(), 1),
            0xC8 => ("RET Z".to_string(), 1),
            0xD0 => ("RET NC".to_string(), 1),
            0xD8 => ("RET C".to_string(), 1),
            
            // POP
            0xC1 => ("POP BC".to_string(), 1),
            0xD1 => ("POP DE".to_string(), 1),
            0xE1 => ("POP HL".to_string(), 1),
            0xF1 => ("POP AF".to_string(), 1),
            
            // JP cc
            0xC2 => (format!("JP NZ, ${:04X}", Self::read_word(mmu, addr + 1)), 3),
            0xCA => (format!("JP Z, ${:04X}", Self::read_word(mmu, addr + 1)), 3),
            0xD2 => (format!("JP NC, ${:04X}", Self::read_word(mmu, addr + 1)), 3),
            0xDA => (format!("JP C, ${:04X}", Self::read_word(mmu, addr + 1)), 3),
            
            // JP
            0xC3 => (format!("JP ${:04X}", Self::read_word(mmu, addr + 1)), 3),
            0xE9 => ("JP HL".to_string(), 1),
            
            // CALL cc
            0xC4 => (format!("CALL NZ, ${:04X}", Self::read_word(mmu, addr + 1)), 3),
            0xCC => (format!("CALL Z, ${:04X}", Self::read_word(mmu, addr + 1)), 3),
            0xD4 => (format!("CALL NC, ${:04X}", Self::read_word(mmu, addr + 1)), 3),
            0xDC => (format!("CALL C, ${:04X}", Self::read_word(mmu, addr + 1)), 3),
            0xCD => (format!("CALL ${:04X}", Self::read_word(mmu, addr + 1)), 3),
            
            // PUSH
            0xC5 => ("PUSH BC".to_string(), 1),
            0xD5 => ("PUSH DE".to_string(), 1),
            0xE5 => ("PUSH HL".to_string(), 1),
            0xF5 => ("PUSH AF".to_string(), 1),
            
            // ALU A, n
            0xC6 => (format!("ADD A, ${:02X}", mmu.read(addr + 1)), 2),
            0xCE => (format!("ADC A, ${:02X}", mmu.read(addr + 1)), 2),
            0xD6 => (format!("SUB ${:02X}", mmu.read(addr + 1)), 2),
            0xDE => (format!("SBC A, ${:02X}", mmu.read(addr + 1)), 2),
            0xE6 => (format!("AND ${:02X}", mmu.read(addr + 1)), 2),
            0xEE => (format!("XOR ${:02X}", mmu.read(addr + 1)), 2),
            0xF6 => (format!("OR ${:02X}", mmu.read(addr + 1)), 2),
            0xFE => (format!("CP ${:02X}", mmu.read(addr + 1)), 2),
            
            // RST
            0xC7 => ("RST $00".to_string(), 1),
            0xCF => ("RST $08".to_string(), 1),
            0xD7 => ("RST $10".to_string(), 1),
            0xDF => ("RST $18".to_string(), 1),
            0xE7 => ("RST $20".to_string(), 1),
            0xEF => ("RST $28".to_string(), 1),
            0xF7 => ("RST $30".to_string(), 1),
            0xFF => ("RST $38".to_string(), 1),
            
            // RET
            0xC9 => ("RET".to_string(), 1),
            0xD9 => ("RETI".to_string(), 1),
            
            // CB prefix
            0xCB => ("CB PREFIX".to_string(), 2),
            
            // LDH
            0xE0 => (format!("LDH (${:02X}), A", mmu.read(addr + 1)), 2),
            0xF0 => (format!("LDH A, (${:02X})", mmu.read(addr + 1)), 2),
            0xE2 => ("LD (C), A".to_string(), 1),
            0xF2 => ("LD A, (C)".to_string(), 1),
            
            // DI/EI
            0xF3 => ("DI".to_string(), 1),
            0xFB => ("EI".to_string(), 1),
            
            // LD (nn), A / LD A, (nn)
            0xEA => (format!("LD (${:04X}), A", Self::read_word(mmu, addr + 1)), 3),
            0xFA => (format!("LD A, (${:04X})", Self::read_word(mmu, addr + 1)), 3),
            
            // Stack operations
            0xE8 => (format!("ADD SP, ${:02X}", mmu.read(addr + 1)), 2),
            0xF8 => (format!("LD HL, SP+${:02X}", mmu.read(addr + 1)), 2),
            0xF9 => ("LD SP, HL".to_string(), 1),
            
            // Undefined
            _ => (format!("DB ${:02X}", opcode), 1),
        };
        
        (mnemonic, len)
    }
    
    fn disassemble_cb(opcode: u8) -> (String, u8) {
        let reg = Self::reg_name(opcode & 7);
        let bit = (opcode >> 3) & 7;
        
        let mnemonic = match opcode >> 6 {
            0 => match bit {
                0 => format!("RLC {}", reg),
                1 => format!("RRC {}", reg),
                2 => format!("RL {}", reg),
                3 => format!("RR {}", reg),
                4 => format!("SLA {}", reg),
                5 => format!("SRA {}", reg),
                6 => format!("SWAP {}", reg),
                7 => format!("SRL {}", reg),
                _ => unreachable!(),
            },
            1 => format!("BIT {}, {}", bit, reg),
            2 => format!("RES {}, {}", bit, reg),
            3 => format!("SET {}, {}", bit, reg),
            _ => unreachable!(),
        };
        
        (mnemonic, 2)
    }
    
    fn reg_name(r: u8) -> &'static str {
        match r {
            0 => "B",
            1 => "C",
            2 => "D",
            3 => "E",
            4 => "H",
            5 => "L",
            6 => "(HL)",
            7 => "A",
            _ => "?",
        }
    }
    
    fn read_word(mmu: &Mmu, addr: u16) -> u16 {
        let lo = mmu.read(addr) as u16;
        let hi = mmu.read(addr.wrapping_add(1)) as u16;
        (hi << 8) | lo
    }
    
    fn relative_addr(pc: u16, offset: u8) -> u16 {
        pc.wrapping_add(2).wrapping_add(offset as i8 as u16)
    }
    
    /// Disassemble a range of instructions
    pub fn disassemble_range(mmu: &Mmu, start: u16, count: usize) -> Vec<(u16, String, u8)> {
        let mut result = Vec::new();
        let mut addr = start;
        
        for _ in 0..count {
            let (mnemonic, len) = Self::disassemble(mmu, addr);
            result.push((addr, mnemonic, len));
            addr = addr.wrapping_add(len as u16);
        }
        
        result
    }
}

/// Memory viewer with hex dump and ASCII
pub struct MemoryViewer;

impl MemoryViewer {
    /// Generate a hex dump of memory
    pub fn hex_dump(mmu: &Mmu, start: u16, length: u16) -> String {
        let mut output = String::new();
        let mut addr = start;
        
        while addr < start.saturating_add(length) {
            // Address
            output.push_str(&format!("{:04X}:  ", addr));
            
            // Hex bytes (16 per line)
            let mut ascii = String::new();
            for i in 0..16 {
                let current = addr.wrapping_add(i);
                if current >= start.saturating_add(length) {
                    output.push_str("   ");
                    ascii.push(' ');
                } else {
                    let byte = mmu.read(current);
                    output.push_str(&format!("{:02X} ", byte));
                    
                    if byte >= 0x20 && byte < 0x7F {
                        ascii.push(byte as char);
                    } else {
                        ascii.push('.');
                    }
                }
                
                if i == 7 {
                    output.push(' ');
                }
            }
            
            output.push_str(&format!(" |{}|\n", ascii));
            addr = addr.wrapping_add(16);
        }
        
        output
    }
    
    /// Dump specific memory regions
    pub fn dump_region(mmu: &Mmu, region: &str) -> String {
        match region {
            "rom0" => Self::hex_dump(mmu, 0x0000, 0x100),
            "vram" => Self::hex_dump(mmu, 0x8000, 0x100),
            "oam" => Self::hex_dump(mmu, 0xFE00, 0xA0),
            "io" => Self::hex_dump(mmu, 0xFF00, 0x80),
            "hram" => Self::hex_dump(mmu, 0xFF80, 0x7F),
            "stack" => Self::hex_dump(mmu, 0xFFF0, 0x10),
            _ => format!("Unknown region: {}", region),
        }
    }
}

/// VRAM viewer for tiles and sprites
pub struct VramViewer;

impl VramViewer {
    /// Get tile data (8x8 pixels, 2 bits per pixel)
    pub fn get_tile(mmu: &Mmu, tile_num: u8, bank: u16) -> [[u8; 8]; 8] {
        let mut tile = [[0u8; 8]; 8];
        let base = bank + (tile_num as u16) * 16;
        
        for row in 0..8 {
            let lo = mmu.read(base + row * 2);
            let hi = mmu.read(base + row * 2 + 1);
            
            for col in 0..8 {
                let bit = 7 - col;
                let color = ((hi >> bit) & 1) << 1 | ((lo >> bit) & 1);
                tile[row as usize][col as usize] = color;
            }
        }
        
        tile
    }
    
    /// Dump tile as ASCII art
    pub fn tile_to_ascii(tile: &[[u8; 8]; 8]) -> String {
        let chars = [' ', '.', 'o', '#'];
        let mut output = String::new();
        
        for row in tile {
            for &pixel in row {
                output.push(chars[pixel as usize]);
            }
            output.push('\n');
        }
        
        output
    }
    
    /// Get OAM sprite info
    pub fn get_sprite_info(mmu: &Mmu, sprite_num: u8) -> SpriteInfo {
        let base = 0xFE00 + (sprite_num as u16) * 4;
        
        SpriteInfo {
            y: mmu.read(base),
            x: mmu.read(base + 1),
            tile: mmu.read(base + 2),
            flags: mmu.read(base + 3),
        }
    }
    
    /// Dump all sprites
    pub fn dump_sprites(mmu: &Mmu) -> String {
        let mut output = String::new();
        output.push_str("Sprite  Y    X   Tile  Flags\n");
        output.push_str("--------------------------------\n");
        
        for i in 0..40 {
            let info = Self::get_sprite_info(mmu, i);
            if info.y > 0 && info.y < 160 && info.x > 0 && info.x < 168 {
                output.push_str(&format!(
                    "  {:02}   {:3}  {:3}  ${:02X}   {:08b}\n",
                    i, info.y, info.x, info.tile, info.flags
                ));
            }
        }
        
        output
    }
    
    /// Get background map
    pub fn dump_bg_map(mmu: &Mmu, use_9c00: bool) -> String {
        let base = if use_9c00 { 0x9C00 } else { 0x9800 };
        let mut output = String::new();
        
        for row in 0..32 {
            for col in 0..32 {
                let tile = mmu.read(base + row * 32 + col);
                output.push_str(&format!("{:02X} ", tile));
            }
            output.push('\n');
        }
        
        output
    }
}

#[derive(Debug, Clone, Copy)]
pub struct SpriteInfo {
    pub y: u8,
    pub x: u8,
    pub tile: u8,
    pub flags: u8,
}

impl SpriteInfo {
    pub fn priority(&self) -> bool { self.flags & 0x80 != 0 }
    pub fn y_flip(&self) -> bool { self.flags & 0x40 != 0 }
    pub fn x_flip(&self) -> bool { self.flags & 0x20 != 0 }
    pub fn palette(&self) -> bool { self.flags & 0x10 != 0 }
}

/// CPU state inspector
pub struct CpuInspector;

impl CpuInspector {
    /// Get formatted CPU state
    pub fn dump_state(cpu: &Cpu, mmu: &Mmu) -> String {
        let mut output = String::new();
        
        output.push_str("┌─────────────────────────────────────┐\n");
        output.push_str("│          CPU State                  │\n");
        output.push_str("├─────────────────────────────────────┤\n");
        
        // Registers
        output.push_str(&format!("│ AF: {:02X}{:02X}    BC: {:04X}            │\n",
            cpu.a, cpu.f.to_u8(), cpu.bc()));
        output.push_str(&format!("│ DE: {:04X}    HL: {:04X}            │\n",
            cpu.de(), cpu.hl()));
        output.push_str(&format!("│ SP: {:04X}    PC: {:04X}            │\n",
            cpu.sp, cpu.pc));
        
        // Flags
        output.push_str("├─────────────────────────────────────┤\n");
        output.push_str(&format!("│ Flags: Z:{} N:{} H:{} C:{}            │\n",
            if cpu.f.z { "1" } else { "0" },
            if cpu.f.n { "1" } else { "0" },
            if cpu.f.h { "1" } else { "0" },
            if cpu.f.c { "1" } else { "0" }));
        
        // State
        output.push_str(&format!("│ IME: {}  HALT: {}                   │\n",
            if cpu.ime { "ON " } else { "OFF" },
            if cpu.halted { "YES" } else { "NO " }));
        
        // Current instruction
        output.push_str("├─────────────────────────────────────┤\n");
        let (mnemonic, _) = Disassembler::disassemble(mmu, cpu.pc);
        output.push_str(&format!("│ {:04X}: {:25} │\n", cpu.pc, mnemonic));
        
        output.push_str("└─────────────────────────────────────┘\n");
        
        // Interrupts
        let ie = mmu.read(0xFFFF);
        let if_reg = mmu.read(0xFF0F);
        output.push_str(&format!("\nInterrupts: IE={:02X} IF={:02X}\n", ie, if_reg));
        output.push_str(&format!("  VBlank:  E:{} F:{}\n", ie & 1, if_reg & 1));
        output.push_str(&format!("  STAT:    E:{} F:{}\n", (ie >> 1) & 1, (if_reg >> 1) & 1));
        output.push_str(&format!("  Timer:   E:{} F:{}\n", (ie >> 2) & 1, (if_reg >> 2) & 1));
        output.push_str(&format!("  Serial:  E:{} F:{}\n", (ie >> 3) & 1, (if_reg >> 3) & 1));
        output.push_str(&format!("  Joypad:  E:{} F:{}\n", (ie >> 4) & 1, (if_reg >> 4) & 1));
        
        output
    }
    
    /// Dump stack contents
    pub fn dump_stack(cpu: &Cpu, mmu: &Mmu, depth: u16) -> String {
        let mut output = String::new();
        output.push_str("Stack:\n");
        
        let mut addr = cpu.sp;
        for i in 0..depth {
            let val = (mmu.read(addr.wrapping_add(1)) as u16) << 8 | mmu.read(addr) as u16;
            output.push_str(&format!("  {:04X}: {:04X}\n", addr, val));
            addr = addr.wrapping_add(2);
            if i > 16 { break; }
        }
        
        output
    }
}

/// Breakpoint manager
#[derive(Default)]
pub struct Debugger {
    breakpoints: Vec<u16>,
    watchpoints: Vec<(u16, u8)>, // (address, old_value)
    trace_enabled: bool,
    step_mode: bool,
}

impl Debugger {
    pub fn new() -> Self {
        Self::default()
    }
    
    /// Add a breakpoint at address
    pub fn add_breakpoint(&mut self, addr: u16) {
        if !self.breakpoints.contains(&addr) {
            self.breakpoints.push(addr);
        }
    }
    
    /// Remove a breakpoint
    pub fn remove_breakpoint(&mut self, addr: u16) {
        self.breakpoints.retain(|&a| a != addr);
    }
    
    /// Check if we should break at this address
    pub fn should_break(&self, pc: u16) -> bool {
        self.step_mode || self.breakpoints.contains(&pc)
    }
    
    /// Add a watchpoint
    pub fn add_watchpoint(&mut self, addr: u16, mmu: &Mmu) {
        let val = mmu.read(addr);
        self.watchpoints.push((addr, val));
    }
    
    /// Check watchpoints for changes
    pub fn check_watchpoints(&mut self, mmu: &Mmu) -> Vec<(u16, u8, u8)> {
        let mut changes = Vec::new();
        
        for (addr, old_val) in &mut self.watchpoints {
            let new_val = mmu.read(*addr);
            if new_val != *old_val {
                changes.push((*addr, *old_val, new_val));
                *old_val = new_val;
            }
        }
        
        changes
    }
    
    /// List all breakpoints
    pub fn list_breakpoints(&self) -> &[u16] {
        &self.breakpoints
    }
    
    /// Enable/disable step mode
    pub fn set_step_mode(&mut self, enabled: bool) {
        self.step_mode = enabled;
    }
    
    /// Enable/disable instruction tracing
    pub fn set_trace(&mut self, enabled: bool) {
        self.trace_enabled = enabled;
    }
    
    pub fn is_tracing(&self) -> bool {
        self.trace_enabled
    }
}
