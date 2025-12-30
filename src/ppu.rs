//! PPU - Pixel Processing Unit
//!
//! Renders background, window, and sprites to a 160x144 framebuffer.

use crate::mmu::{Mmu, LCDC, STAT, SCY, SCX, LY, LYC, BGP, OBP0, OBP1, WY, WX, IF};

const SCREEN_W: usize = 160;
const SCREEN_H: usize = 144;

/// PPU modes (stored in STAT bits 0-1)
#[derive(Clone, Copy, PartialEq)]
enum Mode { HBlank = 0, VBlank = 1, OamSearch = 2, PixelTransfer = 3 }

pub struct Ppu {
    buffer: [u8; SCREEN_W * SCREEN_H], // Grayscale buffer (0-3)
    mode: Mode,
    cycles: u32,
    window_line: u8,
}

impl Ppu {
    pub fn new() -> Self {
        Self {
            buffer: [0; SCREEN_W * SCREEN_H],
            mode: Mode::OamSearch,
            cycles: 0,
            window_line: 0,
        }
    }

    pub fn update(&mut self, mmu: &mut Mmu, cycles: u8) {
        let lcdc = mmu.read(LCDC);
        if lcdc & 0x80 == 0 {
            // LCD off
            self.cycles = 0;
            self.mode = Mode::OamSearch;
            mmu.write(LY, 0);
            return;
        }

        self.cycles += cycles as u32;
        let ly = mmu.read(LY);

        match self.mode {
            Mode::OamSearch => {
                if self.cycles >= 80 {
                    self.cycles -= 80;
                    self.mode = Mode::PixelTransfer;
                }
            }
            Mode::PixelTransfer => {
                if self.cycles >= 172 {
                    self.cycles -= 172;
                    self.mode = Mode::HBlank;
                    self.render_scanline(mmu, ly);
                    self.check_stat_interrupt(mmu, ly);
                }
            }
            Mode::HBlank => {
                if self.cycles >= 204 {
                    self.cycles -= 204;
                    let new_ly = ly.wrapping_add(1);
                    mmu.write(LY, new_ly);

                    if new_ly >= 144 {
                        self.mode = Mode::VBlank;
                        self.window_line = 0;
                        // VBlank interrupt
                        let if_reg = mmu.read(IF);
                        mmu.write(IF, if_reg | 0x01);
                    } else {
                        self.mode = Mode::OamSearch;
                    }
                    self.check_lyc(mmu, new_ly);
                }
            }
            Mode::VBlank => {
                if self.cycles >= 456 {
                    self.cycles -= 456;
                    let new_ly = ly.wrapping_add(1);
                    
                    if new_ly > 153 {
                        mmu.write(LY, 0);
                        self.mode = Mode::OamSearch;
                    } else {
                        mmu.write(LY, new_ly);
                    }
                    self.check_lyc(mmu, mmu.read(LY));
                }
            }
        }

        self.update_stat(mmu);
    }

    fn update_stat(&self, mmu: &mut Mmu) {
        let stat = mmu.read(STAT);
        mmu.write(STAT, (stat & 0xFC) | (self.mode as u8));
    }

    fn check_lyc(&self, mmu: &mut Mmu, ly: u8) {
        let lyc = mmu.read(LYC);
        let mut stat = mmu.read(STAT);
        
        if ly == lyc {
            stat |= 0x04; // Set coincidence flag
            if stat & 0x40 != 0 {
                let if_reg = mmu.read(IF);
                mmu.write(IF, if_reg | 0x02); // STAT interrupt
            }
        } else {
            stat &= !0x04;
        }
        mmu.write(STAT, stat);
    }

    fn check_stat_interrupt(&self, mmu: &mut Mmu, _ly: u8) {
        let stat = mmu.read(STAT);
        let trigger = match self.mode {
            Mode::HBlank => stat & 0x08 != 0,
            Mode::VBlank => stat & 0x10 != 0,
            Mode::OamSearch => stat & 0x20 != 0,
            _ => false,
        };
        if trigger {
            let if_reg = mmu.read(IF);
            mmu.write(IF, if_reg | 0x02);
        }
    }

    fn render_scanline(&mut self, mmu: &Mmu, ly: u8) {
        let lcdc = mmu.read(LCDC);
        
        // Background
        if lcdc & 0x01 != 0 {
            self.render_bg(mmu, ly, lcdc);
        }
        
        // Window
        if lcdc & 0x20 != 0 {
            self.render_window(mmu, ly, lcdc);
        }
        
        // Sprites
        if lcdc & 0x02 != 0 {
            self.render_sprites(mmu, ly, lcdc);
        }
    }

    fn render_bg(&mut self, mmu: &Mmu, ly: u8, lcdc: u8) {
        let scy = mmu.read(SCY);
        let scx = mmu.read(SCX);
        let bgp = mmu.read(BGP);
        
        let tile_data: u16 = if lcdc & 0x10 != 0 { 0x8000 } else { 0x8800 };
        let tile_map: u16 = if lcdc & 0x08 != 0 { 0x9C00 } else { 0x9800 };
        
        let y = ly.wrapping_add(scy);
        let tile_row = (y / 8) as u16;
        let pixel_row = (y % 8) as u16;

        for x in 0..SCREEN_W as u8 {
            let px = x.wrapping_add(scx);
            let tile_col = (px / 8) as u16;
            let pixel_col = 7 - (px % 8);

            let tile_addr = tile_map + tile_row * 32 + tile_col;
            let tile_num = mmu.read(tile_addr);

            let tile_loc = if lcdc & 0x10 != 0 {
                tile_data + (tile_num as u16) * 16
            } else {
                tile_data.wrapping_add(((tile_num as i8 as i16 + 128) as u16) * 16)
            };

            let lo = mmu.read(tile_loc + pixel_row * 2);
            let hi = mmu.read(tile_loc + pixel_row * 2 + 1);
            
            let color_bit = ((hi >> pixel_col) & 1) << 1 | ((lo >> pixel_col) & 1);
            let color = (bgp >> (color_bit * 2)) & 0x03;
            
            self.buffer[ly as usize * SCREEN_W + x as usize] = color;
        }
    }

    fn render_window(&mut self, mmu: &Mmu, ly: u8, lcdc: u8) {
        let wy = mmu.read(WY);
        let wx = mmu.read(WX).wrapping_sub(7);
        
        if ly < wy { return; }
        
        let bgp = mmu.read(BGP);
        let tile_data: u16 = if lcdc & 0x10 != 0 { 0x8000 } else { 0x8800 };
        let tile_map: u16 = if lcdc & 0x40 != 0 { 0x9C00 } else { 0x9800 };
        
        let y = self.window_line;
        let tile_row = (y / 8) as u16;
        let pixel_row = (y % 8) as u16;
        
        let mut rendered = false;

        for x in 0..SCREEN_W as u8 {
            if x < wx { continue; }
            rendered = true;
            
            let win_x = x - wx;
            let tile_col = (win_x / 8) as u16;
            let pixel_col = 7 - (win_x % 8);

            let tile_addr = tile_map + tile_row * 32 + tile_col;
            let tile_num = mmu.read(tile_addr);

            let tile_loc = if lcdc & 0x10 != 0 {
                tile_data + (tile_num as u16) * 16
            } else {
                tile_data.wrapping_add(((tile_num as i8 as i16 + 128) as u16) * 16)
            };

            let lo = mmu.read(tile_loc + pixel_row * 2);
            let hi = mmu.read(tile_loc + pixel_row * 2 + 1);
            
            let color_bit = ((hi >> pixel_col) & 1) << 1 | ((lo >> pixel_col) & 1);
            let color = (bgp >> (color_bit * 2)) & 0x03;
            
            self.buffer[ly as usize * SCREEN_W + x as usize] = color;
        }
        
        if rendered {
            self.window_line += 1;
        }
    }

    fn render_sprites(&mut self, mmu: &Mmu, ly: u8, lcdc: u8) {
        let sprite_height = if lcdc & 0x04 != 0 { 16 } else { 8 };
        let oam = mmu.oam();

        // Collect visible sprites (max 10 per line)
        let mut sprites: Vec<(u8, u8, u8, u8)> = Vec::with_capacity(10);
        
        for i in 0..40 {
            let y = oam[i * 4].wrapping_sub(16);
            let x = oam[i * 4 + 1].wrapping_sub(8);
            
            if ly >= y && ly < y.wrapping_add(sprite_height) {
                sprites.push((x, y, oam[i * 4 + 2], oam[i * 4 + 3]));
                if sprites.len() >= 10 { break; }
            }
        }

        // Sort by X coordinate (lower X = higher priority)
        sprites.sort_by(|a, b| a.0.cmp(&b.0));
        sprites.reverse(); // Draw back to front

        for (x, y, tile, flags) in sprites {
            let palette = if flags & 0x10 != 0 { mmu.read(OBP1) } else { mmu.read(OBP0) };
            let flip_x = flags & 0x20 != 0;
            let flip_y = flags & 0x40 != 0;
            let behind_bg = flags & 0x80 != 0;

            let mut row = ly.wrapping_sub(y);
            if flip_y { row = sprite_height - 1 - row; }

            let tile_num = if sprite_height == 16 { tile & 0xFE } else { tile };
            let tile_addr = 0x8000 + (tile_num as u16) * 16 + (row as u16) * 2;
            
            let lo = mmu.read(tile_addr);
            let hi = mmu.read(tile_addr + 1);

            for col in 0..8u8 {
                let screen_x = x.wrapping_add(col);
                if screen_x >= SCREEN_W as u8 { continue; }

                let bit = if flip_x { col } else { 7 - col };
                let color_bit = ((hi >> bit) & 1) << 1 | ((lo >> bit) & 1);
                
                if color_bit == 0 { continue; } // Transparent

                let idx = ly as usize * SCREEN_W + screen_x as usize;
                if behind_bg && self.buffer[idx] != 0 { continue; }

                self.buffer[idx] = (palette >> (color_bit * 2)) & 0x03;
            }
        }
    }

    /// Copy grayscale buffer to RGB24 framebuffer
    pub fn copy_to_buffer(&self, out: &mut [u8]) {
        const PALETTE: [u8; 4] = [255, 170, 85, 0]; // Classic green shades (light to dark)
        
        for (i, &pixel) in self.buffer.iter().enumerate() {
            let shade = PALETTE[pixel as usize];
            out[i * 3] = shade;     // R (green-ish)
            out[i * 3 + 1] = shade; // G
            out[i * 3 + 2] = shade; // B
        }
    }
}

impl Default for Ppu {
    fn default() -> Self { Self::new() }
}
