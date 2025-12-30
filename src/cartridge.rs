//! Cartridge - ROM loading and header parsing

use anyhow::{Result, anyhow};
use std::fs;
use crate::mbc::{Mbc, NoMbc, Mbc1, Mbc3, Mbc5};

pub struct Cartridge {
    title: String,
    mbc: Box<dyn Mbc>,
}

impl Cartridge {
    pub fn from_file(path: &str) -> Result<Self> {
        let rom = fs::read(path)?;
        if rom.len() < 0x150 {
            return Err(anyhow!("ROM too small"));
        }

        // Parse title (0x134-0x143)
        let title: String = rom[0x134..=0x143]
            .iter()
            .take_while(|&&b| b != 0)
            .map(|&b| b as char)
            .collect();

        // Cartridge type (0x147)
        let cart_type = rom[0x147];
        let ram_size = match rom[0x149] {
            0 => 0,
            2 => 8 * 1024,
            3 => 32 * 1024,
            4 => 128 * 1024,
            5 => 64 * 1024,
            _ => 0,
        };

        log::info!("Cartridge: {} (type: 0x{:02X}, RAM: {}KB)", title, cart_type, ram_size / 1024);

        let mbc: Box<dyn Mbc> = match cart_type {
            0x00 => Box::new(NoMbc::new(rom)),
            0x01..=0x03 => Box::new(Mbc1::new(rom, ram_size)),
            0x0F..=0x13 => Box::new(Mbc3::new(rom, ram_size)),
            0x19..=0x1E => Box::new(Mbc5::new(rom, ram_size)),
            _ => {
                log::warn!("Unsupported MBC type 0x{:02X}, using NoMbc", cart_type);
                Box::new(NoMbc::new(rom))
            }
        };

        Ok(Self { title, mbc })
    }

    pub fn title(&self) -> &str {
        &self.title
    }

    pub fn read(&self, addr: u16) -> u8 {
        self.mbc.read(addr)
    }

    pub fn write(&mut self, addr: u16, val: u8) {
        self.mbc.write(addr, val);
    }
}
