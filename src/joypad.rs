//! Joypad - Input handling

use crate::mmu::{Mmu, IF};
use sdl2::keyboard::Keycode;

pub struct Joypad;

impl Joypad {
    pub fn new() -> Self { Self }

    pub fn key_down(&mut self, mmu: &mut Mmu, key: Keycode) {
        let (dir, act) = self.key_to_bits(key);
        mmu.joypad_direction &= !dir;
        mmu.joypad_action &= !act;
        
        // Joypad interrupt
        if dir != 0 || act != 0 {
            let if_reg = mmu.read(IF);
            mmu.write(IF, if_reg | 0x10);
        }
    }

    pub fn key_up(&mut self, mmu: &mut Mmu, key: Keycode) {
        let (dir, act) = self.key_to_bits(key);
        mmu.joypad_direction |= dir;
        mmu.joypad_action |= act;
    }

    fn key_to_bits(&self, key: Keycode) -> (u8, u8) {
        // Returns (direction_bits, action_bits)
        // Bits are active-low (0 = pressed)
        match key {
            Keycode::Right | Keycode::D => (0x01, 0), // Right
            Keycode::Left | Keycode::A  => (0x02, 0), // Left
            Keycode::Up | Keycode::W    => (0x04, 0), // Up
            Keycode::Down | Keycode::S  => (0x08, 0), // Down
            Keycode::Z                  => (0, 0x01), // A
            Keycode::X                  => (0, 0x02), // B
            Keycode::RShift             => (0, 0x04), // Select
            Keycode::Return             => (0, 0x08), // Start
            _ => (0, 0),
        }
    }
}

impl Default for Joypad {
    fn default() -> Self { Self::new() }
}
