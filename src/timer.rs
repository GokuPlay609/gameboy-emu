//! Timer - DIV, TIMA, TMA, TAC registers

use crate::mmu::{Mmu, DIV, TIMA, TMA, TAC, IF};

pub struct Timer {
    div_counter: u16,  // Internal 16-bit counter
    tima_cycles: u32,
}

impl Timer {
    pub fn new() -> Self {
        Self { div_counter: 0xABCC, tima_cycles: 0 }
    }

    pub fn update(&mut self, mmu: &mut Mmu, cycles: u8) {
        // DIV is upper 8 bits of internal 16-bit counter
        // Counter increments every T-cycle
        for _ in 0..cycles {
            let old = self.div_counter;
            self.div_counter = self.div_counter.wrapping_add(1);
            
            // Update DIV register (upper 8 bits visible)
            mmu.set_div((self.div_counter >> 8) as u8);
            
            // Check TIMA increment based on TAC
            let tac = mmu.read(TAC);
            if tac & 0x04 != 0 {
                let bit = match tac & 0x03 {
                    0 => 9,  // 4096 Hz
                    1 => 3,  // 262144 Hz
                    2 => 5,  // 65536 Hz
                    3 => 7,  // 16384 Hz
                    _ => unreachable!(),
                };
                
                // Falling edge detection
                if (old >> bit) & 1 == 1 && (self.div_counter >> bit) & 1 == 0 {
                    let tima = mmu.read(TIMA);
                    if tima == 0xFF {
                        mmu.write(TIMA, mmu.read(TMA));
                        let if_reg = mmu.read(IF);
                        mmu.write(IF, if_reg | 0x04);
                    } else {
                        mmu.write(TIMA, tima + 1);
                    }
                }
            }
        }
    }
    
    pub fn reset_div(&mut self) {
        self.div_counter = 0;
    }
}

impl Default for Timer {
    fn default() -> Self { Self::new() }
}
