//! MBC - Memory Bank Controllers

pub trait Mbc: Send {
    fn read(&self, addr: u16) -> u8;
    fn write(&mut self, addr: u16, val: u8);
}

/// No MBC - Simple 32KB ROMs
pub struct NoMbc {
    rom: Vec<u8>,
}

impl NoMbc {
    pub fn new(rom: Vec<u8>) -> Self { Self { rom } }
}

impl Mbc for NoMbc {
    fn read(&self, addr: u16) -> u8 {
        self.rom.get(addr as usize).copied().unwrap_or(0xFF)
    }
    fn write(&mut self, _addr: u16, _val: u8) {}
}

/// MBC1 - Up to 2MB ROM / 32KB RAM
pub struct Mbc1 {
    rom: Vec<u8>,
    ram: Vec<u8>,
    rom_bank: usize,
    ram_bank: usize,
    ram_enabled: bool,
    mode: bool, // false = ROM mode, true = RAM mode
}

impl Mbc1 {
    pub fn new(rom: Vec<u8>, ram_size: usize) -> Self {
        Self {
            rom,
            ram: vec![0; ram_size.max(0x2000)],
            rom_bank: 1,
            ram_bank: 0,
            ram_enabled: false,
            mode: false,
        }
    }
}

impl Mbc for Mbc1 {
    fn read(&self, addr: u16) -> u8 {
        match addr {
            0x0000..=0x3FFF => {
                let bank = if self.mode { (self.ram_bank << 5) } else { 0 };
                self.rom.get(bank * 0x4000 + addr as usize).copied().unwrap_or(0xFF)
            }
            0x4000..=0x7FFF => {
                let bank = (self.ram_bank << 5) | self.rom_bank;
                let addr = bank * 0x4000 + (addr as usize - 0x4000);
                self.rom.get(addr).copied().unwrap_or(0xFF)
            }
            0xA000..=0xBFFF => {
                if !self.ram_enabled { return 0xFF; }
                let bank = if self.mode { self.ram_bank } else { 0 };
                self.ram.get(bank * 0x2000 + (addr as usize - 0xA000)).copied().unwrap_or(0xFF)
            }
            _ => 0xFF,
        }
    }

    fn write(&mut self, addr: u16, val: u8) {
        match addr {
            0x0000..=0x1FFF => self.ram_enabled = (val & 0x0F) == 0x0A,
            0x2000..=0x3FFF => {
                let bank = (val & 0x1F) as usize;
                self.rom_bank = if bank == 0 { 1 } else { bank };
            }
            0x4000..=0x5FFF => self.ram_bank = (val & 0x03) as usize,
            0x6000..=0x7FFF => self.mode = (val & 0x01) != 0,
            0xA000..=0xBFFF => {
                if !self.ram_enabled { return; }
                let bank = if self.mode { self.ram_bank } else { 0 };
                let idx = bank * 0x2000 + (addr as usize - 0xA000);
                if idx < self.ram.len() { self.ram[idx] = val; }
            }
            _ => {}
        }
    }
}

/// MBC3 - Up to 2MB ROM / 32KB RAM + RTC
pub struct Mbc3 {
    rom: Vec<u8>,
    ram: Vec<u8>,
    rom_bank: usize,
    ram_bank: usize,
    ram_rtc_enabled: bool,
}

impl Mbc3 {
    pub fn new(rom: Vec<u8>, ram_size: usize) -> Self {
        Self {
            rom,
            ram: vec![0; ram_size.max(0x2000)],
            rom_bank: 1,
            ram_bank: 0,
            ram_rtc_enabled: false,
        }
    }
}

impl Mbc for Mbc3 {
    fn read(&self, addr: u16) -> u8 {
        match addr {
            0x0000..=0x3FFF => self.rom.get(addr as usize).copied().unwrap_or(0xFF),
            0x4000..=0x7FFF => {
                let addr = self.rom_bank * 0x4000 + (addr as usize - 0x4000);
                self.rom.get(addr).copied().unwrap_or(0xFF)
            }
            0xA000..=0xBFFF => {
                if !self.ram_rtc_enabled || self.ram_bank > 3 { return 0xFF; }
                let idx = self.ram_bank * 0x2000 + (addr as usize - 0xA000);
                self.ram.get(idx).copied().unwrap_or(0xFF)
            }
            _ => 0xFF,
        }
    }

    fn write(&mut self, addr: u16, val: u8) {
        match addr {
            0x0000..=0x1FFF => self.ram_rtc_enabled = (val & 0x0F) == 0x0A,
            0x2000..=0x3FFF => {
                let bank = (val & 0x7F) as usize;
                self.rom_bank = if bank == 0 { 1 } else { bank };
            }
            0x4000..=0x5FFF => self.ram_bank = (val & 0x0F) as usize,
            0x6000..=0x7FFF => {} // RTC latch (not implemented)
            0xA000..=0xBFFF => {
                if !self.ram_rtc_enabled || self.ram_bank > 3 { return; }
                let idx = self.ram_bank * 0x2000 + (addr as usize - 0xA000);
                if idx < self.ram.len() { self.ram[idx] = val; }
            }
            _ => {}
        }
    }
}

/// MBC5 - Up to 8MB ROM / 128KB RAM
pub struct Mbc5 {
    rom: Vec<u8>,
    ram: Vec<u8>,
    rom_bank: usize,
    ram_bank: usize,
    ram_enabled: bool,
}

impl Mbc5 {
    pub fn new(rom: Vec<u8>, ram_size: usize) -> Self {
        Self {
            rom,
            ram: vec![0; ram_size.max(0x2000)],
            rom_bank: 1,
            ram_bank: 0,
            ram_enabled: false,
        }
    }
}

impl Mbc for Mbc5 {
    fn read(&self, addr: u16) -> u8 {
        match addr {
            0x0000..=0x3FFF => self.rom.get(addr as usize).copied().unwrap_or(0xFF),
            0x4000..=0x7FFF => {
                let addr = self.rom_bank * 0x4000 + (addr as usize - 0x4000);
                self.rom.get(addr).copied().unwrap_or(0xFF)
            }
            0xA000..=0xBFFF => {
                if !self.ram_enabled { return 0xFF; }
                let idx = self.ram_bank * 0x2000 + (addr as usize - 0xA000);
                self.ram.get(idx).copied().unwrap_or(0xFF)
            }
            _ => 0xFF,
        }
    }

    fn write(&mut self, addr: u16, val: u8) {
        match addr {
            0x0000..=0x1FFF => self.ram_enabled = (val & 0x0F) == 0x0A,
            0x2000..=0x2FFF => self.rom_bank = (self.rom_bank & 0x100) | (val as usize),
            0x3000..=0x3FFF => self.rom_bank = (self.rom_bank & 0xFF) | (((val & 0x01) as usize) << 8),
            0x4000..=0x5FFF => self.ram_bank = (val & 0x0F) as usize,
            0xA000..=0xBFFF => {
                if !self.ram_enabled { return; }
                let idx = self.ram_bank * 0x2000 + (addr as usize - 0xA000);
                if idx < self.ram.len() { self.ram[idx] = val; }
            }
            _ => {}
        }
    }
}
