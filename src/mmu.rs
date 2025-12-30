//! MMU - Memory Management Unit
//!
//! Handles the 64KB address space with memory mapping.

use crate::cartridge::Cartridge;

/// I/O Register addresses
pub const P1: u16 = 0xFF00;      // Joypad
pub const DIV: u16 = 0xFF04;     // Divider
pub const TIMA: u16 = 0xFF05;    // Timer counter
pub const TMA: u16 = 0xFF06;     // Timer modulo
pub const TAC: u16 = 0xFF07;     // Timer control
pub const IF: u16 = 0xFF0F;      // Interrupt flag
pub const LCDC: u16 = 0xFF40;    // LCD control
pub const STAT: u16 = 0xFF41;    // LCD status
pub const SCY: u16 = 0xFF42;     // Scroll Y
pub const SCX: u16 = 0xFF43;     // Scroll X
pub const LY: u16 = 0xFF44;      // Current scanline
pub const LYC: u16 = 0xFF45;     // LY compare
pub const DMA: u16 = 0xFF46;     // OAM DMA
pub const BGP: u16 = 0xFF47;     // BG palette
pub const OBP0: u16 = 0xFF48;    // Object palette 0
pub const OBP1: u16 = 0xFF49;    // Object palette 1
pub const WY: u16 = 0xFF4A;      // Window Y
pub const WX: u16 = 0xFF4B;      // Window X
pub const IE: u16 = 0xFFFF;      // Interrupt enable

pub struct Mmu {
    cartridge: Option<Cartridge>,
    vram: [u8; 0x2000],      // 8KB Video RAM
    wram: [u8; 0x2000],      // 8KB Work RAM
    oam: [u8; 0xA0],         // 160B Sprite Attribute Table
    io: [u8; 0x80],          // I/O registers
    hram: [u8; 0x7F],        // High RAM
    ie: u8,                  // Interrupt Enable
    
    // Joypad state (directly accessed by Joypad module)
    pub joypad_action: u8,   // A, B, Select, Start
    pub joypad_direction: u8,// Right, Left, Up, Down
}

impl Mmu {
    pub fn new() -> Self {
        let mut mmu = Self {
            cartridge: None,
            vram: [0; 0x2000],
            wram: [0; 0x2000],
            oam: [0; 0xA0],
            io: [0; 0x80],
            hram: [0; 0x7F],
            ie: 0,
            joypad_action: 0x0F,
            joypad_direction: 0x0F,
        };
        mmu.init_io();
        mmu
    }

    fn init_io(&mut self) {
        // Post-boot register values
        self.io[0x00] = 0xCF; // P1
        self.io[0x04] = 0xAB; // DIV
        self.io[0x05] = 0x00; // TIMA
        self.io[0x06] = 0x00; // TMA
        self.io[0x07] = 0xF8; // TAC
        self.io[0x0F] = 0xE1; // IF
        self.io[0x40] = 0x91; // LCDC
        self.io[0x41] = 0x85; // STAT
        self.io[0x47] = 0xFC; // BGP
    }

    pub fn load_cartridge(&mut self, cart: Cartridge) {
        self.cartridge = Some(cart);
    }

    pub fn cartridge_title(&self) -> &str {
        self.cartridge.as_ref().map(|c| c.title()).unwrap_or("Unknown")
    }

    pub fn read(&self, addr: u16) -> u8 {
        match addr {
            // ROM
            0x0000..=0x7FFF => self.cartridge.as_ref().map(|c| c.read(addr)).unwrap_or(0xFF),
            // VRAM
            0x8000..=0x9FFF => self.vram[(addr - 0x8000) as usize],
            // External RAM
            0xA000..=0xBFFF => self.cartridge.as_ref().map(|c| c.read(addr)).unwrap_or(0xFF),
            // Work RAM
            0xC000..=0xDFFF => self.wram[(addr - 0xC000) as usize],
            // Echo RAM
            0xE000..=0xFDFF => self.wram[(addr - 0xE000) as usize],
            // OAM
            0xFE00..=0xFE9F => self.oam[(addr - 0xFE00) as usize],
            // Unusable
            0xFEA0..=0xFEFF => 0xFF,
            // I/O
            0xFF00..=0xFF7F => self.read_io(addr),
            // HRAM
            0xFF80..=0xFFFE => self.hram[(addr - 0xFF80) as usize],
            // IE
            0xFFFF => self.ie,
        }
    }

    pub fn write(&mut self, addr: u16, val: u8) {
        match addr {
            0x0000..=0x7FFF => {
                if let Some(ref mut c) = self.cartridge { c.write(addr, val); }
            }
            0x8000..=0x9FFF => self.vram[(addr - 0x8000) as usize] = val,
            0xA000..=0xBFFF => {
                if let Some(ref mut c) = self.cartridge { c.write(addr, val); }
            }
            0xC000..=0xDFFF => self.wram[(addr - 0xC000) as usize] = val,
            0xE000..=0xFDFF => self.wram[(addr - 0xE000) as usize] = val,
            0xFE00..=0xFE9F => self.oam[(addr - 0xFE00) as usize] = val,
            0xFEA0..=0xFEFF => {} // Unusable
            0xFF00..=0xFF7F => self.write_io(addr, val),
            0xFF80..=0xFFFE => self.hram[(addr - 0xFF80) as usize] = val,
            0xFFFF => self.ie = val,
        }
    }

    fn read_io(&self, addr: u16) -> u8 {
        match addr {
            P1 => {
                let p1 = self.io[0];
                if p1 & 0x20 == 0 { return (p1 & 0xF0) | self.joypad_action; }
                if p1 & 0x10 == 0 { return (p1 & 0xF0) | self.joypad_direction; }
                (p1 & 0xF0) | 0x0F
            }
            0xFF00..=0xFF7F => self.io[(addr - 0xFF00) as usize],
            _ => 0xFF,
        }
    }

    fn write_io(&mut self, addr: u16, val: u8) {
        match addr {
            P1 => self.io[0] = (val & 0x30) | (self.io[0] & 0xCF),
            DIV => self.io[0x04] = 0, // Writing resets DIV
            DMA => self.dma_transfer(val),
            0xFF00..=0xFF7F => self.io[(addr - 0xFF00) as usize] = val,
            _ => {}
        }
    }

    fn dma_transfer(&mut self, val: u8) {
        let src = (val as u16) << 8;
        for i in 0..0xA0 {
            self.oam[i] = self.read(src + i as u16);
        }
    }

    // Direct access for subsystems
    pub fn vram(&self) -> &[u8] { &self.vram }
    pub fn oam(&self) -> &[u8] { &self.oam }
    
    /// Set DIV directly (used by timer)
    pub fn set_div(&mut self, val: u8) {
        self.io[0x04] = val;
    }
}

impl Default for Mmu {
    fn default() -> Self { Self::new() }
}
