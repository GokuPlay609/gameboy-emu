//! GameBoy - Main emulator orchestration
//! 
//! Coordinates all subsystems (CPU, PPU, APU, Timer) and runs the emulation loop.

use anyhow::Result;
use sdl2::keyboard::Keycode;

use crate::cpu::Cpu;
use crate::mmu::Mmu;
use crate::ppu::Ppu;
use crate::apu::Apu;
use crate::timer::Timer;
use crate::joypad::Joypad;
use crate::cartridge::Cartridge;
use crate::debug::{Debugger, Disassembler, CpuInspector};

/// Cycles per frame (70224 T-cycles at 4.194304 MHz ≈ 59.7 FPS)
const CYCLES_PER_FRAME: u32 = 70224;

/// Main Game Boy emulator state
pub struct GameBoy {
    pub cpu: Cpu,
    pub mmu: Mmu,
    pub ppu: Ppu,
    pub apu: Apu,
    pub timer: Timer,
    pub joypad: Joypad,
    pub debugger: Debugger,
    
    /// RGB24 frame buffer (160 * 144 * 3 bytes)
    frame_buffer: Vec<u8>,
    
    /// Total cycles executed
    total_cycles: u64,
}

impl GameBoy {
    pub fn new() -> Self {
        Self {
            cpu: Cpu::new(),
            mmu: Mmu::new(),
            ppu: Ppu::new(),
            apu: Apu::new(),
            timer: Timer::new(),
            joypad: Joypad::new(),
            debugger: Debugger::new(),
            frame_buffer: vec![0u8; 160 * 144 * 3],
            total_cycles: 0,
        }
    }
    
    /// Load a ROM file into the emulator
    pub fn load_rom(&mut self, path: &str) -> Result<()> {
        let cartridge = Cartridge::from_file(path)?;
        self.mmu.load_cartridge(cartridge);
        
        // Initialize CPU to post-boot state
        self.cpu.init_post_boot();
        
        // Initialize APU registers
        self.init_apu_registers();
        
        Ok(())
    }
    
    /// Initialize APU to post-boot state
    fn init_apu_registers(&mut self) {
        // Post-boot APU register values
        self.apu.write(0xFF10, 0x80);
        self.apu.write(0xFF11, 0xBF);
        self.apu.write(0xFF12, 0xF3);
        self.apu.write(0xFF14, 0xBF);
        self.apu.write(0xFF16, 0x3F);
        self.apu.write(0xFF17, 0x00);
        self.apu.write(0xFF19, 0xBF);
        self.apu.write(0xFF1A, 0x7F);
        self.apu.write(0xFF1B, 0xFF);
        self.apu.write(0xFF1C, 0x9F);
        self.apu.write(0xFF1E, 0xBF);
        self.apu.write(0xFF20, 0xFF);
        self.apu.write(0xFF21, 0x00);
        self.apu.write(0xFF22, 0x00);
        self.apu.write(0xFF23, 0xBF);
        self.apu.write(0xFF24, 0x77);
        self.apu.write(0xFF25, 0xF3);
        self.apu.write(0xFF26, 0xF1);
    }
    
    /// Get the cartridge title
    pub fn cartridge_title(&self) -> &str {
        self.mmu.cartridge_title()
    }
    
    /// Run emulation for one frame
    pub fn run_frame(&mut self) {
        let mut cycles_this_frame: u32 = 0;
        
        while cycles_this_frame < CYCLES_PER_FRAME {
            // Check debugger breakpoints
            if self.debugger.should_break(self.cpu.pc) {
                // In a real implementation, this would pause and wait for user input
                // For now, we just continue but could log
                if self.debugger.is_tracing() {
                    log::trace!("{}", CpuInspector::dump_state(&self.cpu, &self.mmu));
                }
            }
            
            // Execute one CPU instruction
            let cycles = self.step();
            cycles_this_frame += cycles as u32;
        }
        
        // Copy PPU buffer to frame buffer
        self.ppu.copy_to_buffer(&mut self.frame_buffer);
    }
    
    /// Execute a single CPU step with all subsystem updates
    pub fn step(&mut self) -> u8 {
        // Execute one CPU instruction
        let cycles = self.cpu.step(&mut self.mmu);
        
        // Update other subsystems
        self.timer.update(&mut self.mmu, cycles);
        self.ppu.update(&mut self.mmu, cycles);
        self.apu.update(cycles);
        
        // Handle interrupts
        self.cpu.handle_interrupts(&mut self.mmu);
        
        self.total_cycles += cycles as u64;
        
        cycles
    }
    
    /// Read memory (routes APU registers through APU)
    pub fn read(&self, addr: u16) -> u8 {
        match addr {
            0xFF10..=0xFF3F => self.apu.read(addr),
            _ => self.mmu.read(addr),
        }
    }
    
    /// Write memory (routes APU registers through APU)
    pub fn write(&mut self, addr: u16, val: u8) {
        match addr {
            0xFF10..=0xFF3F => self.apu.write(addr, val),
            _ => self.mmu.write(addr, val),
        }
    }
    
    /// Get the frame buffer for rendering
    pub fn frame_buffer(&self) -> &[u8] {
        &self.frame_buffer
    }
    
    /// Handle key down event
    pub fn key_down(&mut self, keycode: Keycode) {
        self.joypad.key_down(&mut self.mmu, keycode);
    }
    
    /// Handle key up event
    pub fn key_up(&mut self, keycode: Keycode) {
        self.joypad.key_up(&mut self.mmu, keycode);
    }
    
    /// Get total cycles executed
    pub fn total_cycles(&self) -> u64 {
        self.total_cycles
    }
    
    /// Disassemble current instruction
    pub fn disassemble_current(&self) -> String {
        let (mnemonic, _) = Disassembler::disassemble(&self.mmu, self.cpu.pc);
        format!("{:04X}: {}", self.cpu.pc, mnemonic)
    }
    
    /// Get CPU state dump
    pub fn cpu_state(&self) -> String {
        CpuInspector::dump_state(&self.cpu, &self.mmu)
    }
}

impl Default for GameBoy {
    fn default() -> Self {
        Self::new()
    }
}
