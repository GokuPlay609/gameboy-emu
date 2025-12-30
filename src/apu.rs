//! APU - Audio Processing Unit
//!
//! Complete Game Boy audio implementation with 4 channels:
//! - Channel 1: Pulse with sweep
//! - Channel 2: Pulse
//! - Channel 3: Wave
//! - Channel 4: Noise
//!
//! Uses cpal for cross-platform audio output.

use std::sync::{Arc, Mutex};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};

/// Sample rate for audio output
const SAMPLE_RATE: u32 = 44100;

/// CPU clock frequency
const CPU_CLOCK: u32 = 4_194_304;

/// Frame sequencer frequency (512 Hz)
const FRAME_SEQ_RATE: u32 = 512;

/// Duty cycle patterns for pulse channels
const DUTY_CYCLES: [[u8; 8]; 4] = [
    [0, 0, 0, 0, 0, 0, 0, 1], // 12.5%
    [1, 0, 0, 0, 0, 0, 0, 1], // 25%
    [1, 0, 0, 0, 0, 1, 1, 1], // 50%
    [0, 1, 1, 1, 1, 1, 1, 0], // 75%
];

/// Divisor codes for noise channel
const NOISE_DIVISORS: [u8; 8] = [8, 16, 32, 48, 64, 80, 96, 112];

/// Channel 1: Pulse with frequency sweep
#[derive(Clone)]
pub struct Channel1 {
    enabled: bool,
    dac_enabled: bool,
    
    // Sweep
    sweep_period: u8,
    sweep_negate: bool,
    sweep_shift: u8,
    sweep_timer: u8,
    sweep_enabled: bool,
    shadow_freq: u16,
    
    // Duty
    duty: u8,
    duty_pos: u8,
    
    // Length
    length_counter: u8,
    length_enabled: bool,
    
    // Envelope
    env_initial: u8,
    env_add: bool,
    env_period: u8,
    env_timer: u8,
    current_volume: u8,
    
    // Frequency
    frequency: u16,
    freq_timer: u16,
    
    // Output
    output: u8,
}

impl Channel1 {
    pub fn new() -> Self {
        Self {
            enabled: false,
            dac_enabled: false,
            sweep_period: 0,
            sweep_negate: false,
            sweep_shift: 0,
            sweep_timer: 0,
            sweep_enabled: false,
            shadow_freq: 0,
            duty: 0,
            duty_pos: 0,
            length_counter: 0,
            length_enabled: false,
            env_initial: 0,
            env_add: false,
            env_period: 0,
            env_timer: 0,
            current_volume: 0,
            frequency: 0,
            freq_timer: 0,
            output: 0,
        }
    }
    
    pub fn read(&self, addr: u16) -> u8 {
        match addr {
            0xFF10 => {
                0x80 | (self.sweep_period << 4) 
                    | (if self.sweep_negate { 0x08 } else { 0 })
                    | self.sweep_shift
            }
            0xFF11 => (self.duty << 6) | 0x3F,
            0xFF12 => {
                (self.env_initial << 4)
                    | (if self.env_add { 0x08 } else { 0 })
                    | self.env_period
            }
            0xFF13 => 0xFF, // Write-only
            0xFF14 => (if self.length_enabled { 0x40 } else { 0 }) | 0xBF,
            _ => 0xFF,
        }
    }
    
    pub fn write(&mut self, addr: u16, val: u8, frame_seq_bit: bool) {
        match addr {
            0xFF10 => {
                self.sweep_period = (val >> 4) & 0x07;
                self.sweep_negate = val & 0x08 != 0;
                self.sweep_shift = val & 0x07;
            }
            0xFF11 => {
                self.duty = (val >> 6) & 0x03;
                self.length_counter = 64 - (val & 0x3F);
            }
            0xFF12 => {
                self.env_initial = (val >> 4) & 0x0F;
                self.env_add = val & 0x08 != 0;
                self.env_period = val & 0x07;
                self.dac_enabled = val & 0xF8 != 0;
                if !self.dac_enabled {
                    self.enabled = false;
                }
            }
            0xFF13 => {
                self.frequency = (self.frequency & 0x700) | (val as u16);
            }
            0xFF14 => {
                self.frequency = (self.frequency & 0xFF) | (((val & 0x07) as u16) << 8);
                let prev_length_enabled = self.length_enabled;
                self.length_enabled = val & 0x40 != 0;
                
                // Extra length clocking
                if !prev_length_enabled && self.length_enabled && !frame_seq_bit {
                    if self.length_counter > 0 {
                        self.length_counter -= 1;
                        if self.length_counter == 0 {
                            self.enabled = false;
                        }
                    }
                }
                
                if val & 0x80 != 0 {
                    self.trigger(frame_seq_bit);
                }
            }
            _ => {}
        }
    }
    
    fn trigger(&mut self, frame_seq_bit: bool) {
        self.enabled = self.dac_enabled;
        
        if self.length_counter == 0 {
            self.length_counter = 64;
            if self.length_enabled && !frame_seq_bit {
                self.length_counter -= 1;
            }
        }
        
        self.freq_timer = (2048 - self.frequency) * 4;
        self.current_volume = self.env_initial;
        self.env_timer = self.env_period;
        
        // Sweep
        self.shadow_freq = self.frequency;
        self.sweep_timer = if self.sweep_period > 0 { self.sweep_period } else { 8 };
        self.sweep_enabled = self.sweep_period > 0 || self.sweep_shift > 0;
        
        if self.sweep_shift > 0 {
            self.calculate_sweep();
        }
    }
    
    fn calculate_sweep(&mut self) -> u16 {
        let mut new_freq = self.shadow_freq >> self.sweep_shift;
        if self.sweep_negate {
            new_freq = self.shadow_freq.wrapping_sub(new_freq);
        } else {
            new_freq = self.shadow_freq.wrapping_add(new_freq);
        }
        
        if new_freq > 2047 {
            self.enabled = false;
        }
        
        new_freq
    }
    
    pub fn tick_sweep(&mut self) {
        if self.sweep_timer > 0 {
            self.sweep_timer -= 1;
        }
        
        if self.sweep_timer == 0 {
            self.sweep_timer = if self.sweep_period > 0 { self.sweep_period } else { 8 };
            
            if self.sweep_enabled && self.sweep_period > 0 {
                let new_freq = self.calculate_sweep();
                
                if new_freq <= 2047 && self.sweep_shift > 0 {
                    self.frequency = new_freq;
                    self.shadow_freq = new_freq;
                    self.calculate_sweep();
                }
            }
        }
    }
    
    pub fn tick_length(&mut self) {
        if self.length_enabled && self.length_counter > 0 {
            self.length_counter -= 1;
            if self.length_counter == 0 {
                self.enabled = false;
            }
        }
    }
    
    pub fn tick_envelope(&mut self) {
        if self.env_period > 0 {
            if self.env_timer > 0 {
                self.env_timer -= 1;
            }
            
            if self.env_timer == 0 {
                self.env_timer = self.env_period;
                
                if self.env_add && self.current_volume < 15 {
                    self.current_volume += 1;
                } else if !self.env_add && self.current_volume > 0 {
                    self.current_volume -= 1;
                }
            }
        }
    }
    
    pub fn step(&mut self) {
        if self.freq_timer > 0 {
            self.freq_timer -= 1;
        }
        
        if self.freq_timer == 0 {
            self.freq_timer = (2048 - self.frequency) * 4;
            self.duty_pos = (self.duty_pos + 1) & 7;
        }
        
        if self.enabled && self.dac_enabled {
            self.output = if DUTY_CYCLES[self.duty as usize][self.duty_pos as usize] != 0 {
                self.current_volume
            } else {
                0
            };
        } else {
            self.output = 0;
        }
    }
    
    pub fn output(&self) -> u8 {
        self.output
    }
    
    pub fn is_enabled(&self) -> bool {
        self.enabled
    }
}

/// Channel 2: Pulse (no sweep)
#[derive(Clone)]
pub struct Channel2 {
    enabled: bool,
    dac_enabled: bool,
    duty: u8,
    duty_pos: u8,
    length_counter: u8,
    length_enabled: bool,
    env_initial: u8,
    env_add: bool,
    env_period: u8,
    env_timer: u8,
    current_volume: u8,
    frequency: u16,
    freq_timer: u16,
    output: u8,
}

impl Channel2 {
    pub fn new() -> Self {
        Self {
            enabled: false,
            dac_enabled: false,
            duty: 0,
            duty_pos: 0,
            length_counter: 0,
            length_enabled: false,
            env_initial: 0,
            env_add: false,
            env_period: 0,
            env_timer: 0,
            current_volume: 0,
            frequency: 0,
            freq_timer: 0,
            output: 0,
        }
    }
    
    pub fn read(&self, addr: u16) -> u8 {
        match addr {
            0xFF16 => (self.duty << 6) | 0x3F,
            0xFF17 => {
                (self.env_initial << 4)
                    | (if self.env_add { 0x08 } else { 0 })
                    | self.env_period
            }
            0xFF18 => 0xFF,
            0xFF19 => (if self.length_enabled { 0x40 } else { 0 }) | 0xBF,
            _ => 0xFF,
        }
    }
    
    pub fn write(&mut self, addr: u16, val: u8, frame_seq_bit: bool) {
        match addr {
            0xFF16 => {
                self.duty = (val >> 6) & 0x03;
                self.length_counter = 64 - (val & 0x3F);
            }
            0xFF17 => {
                self.env_initial = (val >> 4) & 0x0F;
                self.env_add = val & 0x08 != 0;
                self.env_period = val & 0x07;
                self.dac_enabled = val & 0xF8 != 0;
                if !self.dac_enabled {
                    self.enabled = false;
                }
            }
            0xFF18 => {
                self.frequency = (self.frequency & 0x700) | (val as u16);
            }
            0xFF19 => {
                self.frequency = (self.frequency & 0xFF) | (((val & 0x07) as u16) << 8);
                let prev = self.length_enabled;
                self.length_enabled = val & 0x40 != 0;
                
                if !prev && self.length_enabled && !frame_seq_bit && self.length_counter > 0 {
                    self.length_counter -= 1;
                    if self.length_counter == 0 {
                        self.enabled = false;
                    }
                }
                
                if val & 0x80 != 0 {
                    self.trigger(frame_seq_bit);
                }
            }
            _ => {}
        }
    }
    
    fn trigger(&mut self, frame_seq_bit: bool) {
        self.enabled = self.dac_enabled;
        if self.length_counter == 0 {
            self.length_counter = 64;
            if self.length_enabled && !frame_seq_bit {
                self.length_counter -= 1;
            }
        }
        self.freq_timer = (2048 - self.frequency) * 4;
        self.current_volume = self.env_initial;
        self.env_timer = self.env_period;
    }
    
    pub fn tick_length(&mut self) {
        if self.length_enabled && self.length_counter > 0 {
            self.length_counter -= 1;
            if self.length_counter == 0 {
                self.enabled = false;
            }
        }
    }
    
    pub fn tick_envelope(&mut self) {
        if self.env_period > 0 {
            if self.env_timer > 0 {
                self.env_timer -= 1;
            }
            if self.env_timer == 0 {
                self.env_timer = self.env_period;
                if self.env_add && self.current_volume < 15 {
                    self.current_volume += 1;
                } else if !self.env_add && self.current_volume > 0 {
                    self.current_volume -= 1;
                }
            }
        }
    }
    
    pub fn step(&mut self) {
        if self.freq_timer > 0 {
            self.freq_timer -= 1;
        }
        if self.freq_timer == 0 {
            self.freq_timer = (2048 - self.frequency) * 4;
            self.duty_pos = (self.duty_pos + 1) & 7;
        }
        
        if self.enabled && self.dac_enabled {
            self.output = if DUTY_CYCLES[self.duty as usize][self.duty_pos as usize] != 0 {
                self.current_volume
            } else {
                0
            };
        } else {
            self.output = 0;
        }
    }
    
    pub fn output(&self) -> u8 { self.output }
    pub fn is_enabled(&self) -> bool { self.enabled }
}

/// Channel 3: Wave
#[derive(Clone)]
pub struct Channel3 {
    enabled: bool,
    dac_enabled: bool,
    length_counter: u16,
    length_enabled: bool,
    volume_code: u8,
    frequency: u16,
    freq_timer: u16,
    wave_pos: u8,
    wave_ram: [u8; 16],
    sample_buffer: u8,
    output: u8,
}

impl Channel3 {
    pub fn new() -> Self {
        Self {
            enabled: false,
            dac_enabled: false,
            length_counter: 0,
            length_enabled: false,
            volume_code: 0,
            frequency: 0,
            freq_timer: 0,
            wave_pos: 0,
            wave_ram: [0; 16],
            sample_buffer: 0,
            output: 0,
        }
    }
    
    pub fn read(&self, addr: u16) -> u8 {
        match addr {
            0xFF1A => (if self.dac_enabled { 0x80 } else { 0 }) | 0x7F,
            0xFF1B => 0xFF,
            0xFF1C => (self.volume_code << 5) | 0x9F,
            0xFF1D => 0xFF,
            0xFF1E => (if self.length_enabled { 0x40 } else { 0 }) | 0xBF,
            0xFF30..=0xFF3F => {
                if self.enabled {
                    self.wave_ram[(self.wave_pos / 2) as usize]
                } else {
                    self.wave_ram[(addr - 0xFF30) as usize]
                }
            }
            _ => 0xFF,
        }
    }
    
    pub fn write(&mut self, addr: u16, val: u8, frame_seq_bit: bool) {
        match addr {
            0xFF1A => {
                self.dac_enabled = val & 0x80 != 0;
                if !self.dac_enabled {
                    self.enabled = false;
                }
            }
            0xFF1B => {
                self.length_counter = 256 - (val as u16);
            }
            0xFF1C => {
                self.volume_code = (val >> 5) & 0x03;
            }
            0xFF1D => {
                self.frequency = (self.frequency & 0x700) | (val as u16);
            }
            0xFF1E => {
                self.frequency = (self.frequency & 0xFF) | (((val & 0x07) as u16) << 8);
                let prev = self.length_enabled;
                self.length_enabled = val & 0x40 != 0;
                
                if !prev && self.length_enabled && !frame_seq_bit && self.length_counter > 0 {
                    self.length_counter -= 1;
                    if self.length_counter == 0 {
                        self.enabled = false;
                    }
                }
                
                if val & 0x80 != 0 {
                    self.trigger(frame_seq_bit);
                }
            }
            0xFF30..=0xFF3F => {
                if !self.enabled {
                    self.wave_ram[(addr - 0xFF30) as usize] = val;
                }
            }
            _ => {}
        }
    }
    
    fn trigger(&mut self, frame_seq_bit: bool) {
        self.enabled = self.dac_enabled;
        if self.length_counter == 0 {
            self.length_counter = 256;
            if self.length_enabled && !frame_seq_bit {
                self.length_counter -= 1;
            }
        }
        self.freq_timer = (2048 - self.frequency) * 2;
        self.wave_pos = 0;
    }
    
    pub fn tick_length(&mut self) {
        if self.length_enabled && self.length_counter > 0 {
            self.length_counter -= 1;
            if self.length_counter == 0 {
                self.enabled = false;
            }
        }
    }
    
    pub fn step(&mut self) {
        if self.freq_timer > 0 {
            self.freq_timer -= 1;
        }
        if self.freq_timer == 0 {
            self.freq_timer = (2048 - self.frequency) * 2;
            self.wave_pos = (self.wave_pos + 1) & 31;
            
            let byte = self.wave_ram[(self.wave_pos / 2) as usize];
            self.sample_buffer = if self.wave_pos & 1 == 0 {
                (byte >> 4) & 0x0F
            } else {
                byte & 0x0F
            };
        }
        
        if self.enabled && self.dac_enabled {
            let shift = match self.volume_code {
                0 => 4, // Mute
                1 => 0, // 100%
                2 => 1, // 50%
                3 => 2, // 25%
                _ => 4,
            };
            self.output = self.sample_buffer >> shift;
        } else {
            self.output = 0;
        }
    }
    
    pub fn output(&self) -> u8 { self.output }
    pub fn is_enabled(&self) -> bool { self.enabled }
}

/// Channel 4: Noise
#[derive(Clone)]
pub struct Channel4 {
    enabled: bool,
    dac_enabled: bool,
    length_counter: u8,
    length_enabled: bool,
    env_initial: u8,
    env_add: bool,
    env_period: u8,
    env_timer: u8,
    current_volume: u8,
    clock_shift: u8,
    width_mode: bool,
    divisor_code: u8,
    freq_timer: u16,
    lfsr: u16,
    output: u8,
}

impl Channel4 {
    pub fn new() -> Self {
        Self {
            enabled: false,
            dac_enabled: false,
            length_counter: 0,
            length_enabled: false,
            env_initial: 0,
            env_add: false,
            env_period: 0,
            env_timer: 0,
            current_volume: 0,
            clock_shift: 0,
            width_mode: false,
            divisor_code: 0,
            freq_timer: 0,
            lfsr: 0x7FFF,
            output: 0,
        }
    }
    
    pub fn read(&self, addr: u16) -> u8 {
        match addr {
            0xFF20 => 0xFF,
            0xFF21 => {
                (self.env_initial << 4)
                    | (if self.env_add { 0x08 } else { 0 })
                    | self.env_period
            }
            0xFF22 => {
                (self.clock_shift << 4)
                    | (if self.width_mode { 0x08 } else { 0 })
                    | self.divisor_code
            }
            0xFF23 => (if self.length_enabled { 0x40 } else { 0 }) | 0xBF,
            _ => 0xFF,
        }
    }
    
    pub fn write(&mut self, addr: u16, val: u8, frame_seq_bit: bool) {
        match addr {
            0xFF20 => {
                self.length_counter = 64 - (val & 0x3F);
            }
            0xFF21 => {
                self.env_initial = (val >> 4) & 0x0F;
                self.env_add = val & 0x08 != 0;
                self.env_period = val & 0x07;
                self.dac_enabled = val & 0xF8 != 0;
                if !self.dac_enabled {
                    self.enabled = false;
                }
            }
            0xFF22 => {
                self.clock_shift = (val >> 4) & 0x0F;
                self.width_mode = val & 0x08 != 0;
                self.divisor_code = val & 0x07;
            }
            0xFF23 => {
                let prev = self.length_enabled;
                self.length_enabled = val & 0x40 != 0;
                
                if !prev && self.length_enabled && !frame_seq_bit && self.length_counter > 0 {
                    self.length_counter -= 1;
                    if self.length_counter == 0 {
                        self.enabled = false;
                    }
                }
                
                if val & 0x80 != 0 {
                    self.trigger(frame_seq_bit);
                }
            }
            _ => {}
        }
    }
    
    fn trigger(&mut self, frame_seq_bit: bool) {
        self.enabled = self.dac_enabled;
        if self.length_counter == 0 {
            self.length_counter = 64;
            if self.length_enabled && !frame_seq_bit {
                self.length_counter -= 1;
            }
        }
        self.freq_timer = (NOISE_DIVISORS[self.divisor_code as usize] as u16) << self.clock_shift;
        self.current_volume = self.env_initial;
        self.env_timer = self.env_period;
        self.lfsr = 0x7FFF;
    }
    
    pub fn tick_length(&mut self) {
        if self.length_enabled && self.length_counter > 0 {
            self.length_counter -= 1;
            if self.length_counter == 0 {
                self.enabled = false;
            }
        }
    }
    
    pub fn tick_envelope(&mut self) {
        if self.env_period > 0 {
            if self.env_timer > 0 {
                self.env_timer -= 1;
            }
            if self.env_timer == 0 {
                self.env_timer = self.env_period;
                if self.env_add && self.current_volume < 15 {
                    self.current_volume += 1;
                } else if !self.env_add && self.current_volume > 0 {
                    self.current_volume -= 1;
                }
            }
        }
    }
    
    pub fn step(&mut self) {
        if self.freq_timer > 0 {
            self.freq_timer -= 1;
        }
        if self.freq_timer == 0 {
            self.freq_timer = (NOISE_DIVISORS[self.divisor_code as usize] as u16) << self.clock_shift;
            
            let xor_result = (self.lfsr & 0x01) ^ ((self.lfsr >> 1) & 0x01);
            self.lfsr = (self.lfsr >> 1) | (xor_result << 14);
            
            if self.width_mode {
                self.lfsr = (self.lfsr & !0x40) | (xor_result << 6);
            }
        }
        
        if self.enabled && self.dac_enabled {
            self.output = if self.lfsr & 0x01 == 0 {
                self.current_volume
            } else {
                0
            };
        } else {
            self.output = 0;
        }
    }
    
    pub fn output(&self) -> u8 { self.output }
    pub fn is_enabled(&self) -> bool { self.enabled }
}

/// Shared APU state for audio callback
#[derive(Clone)]
pub struct ApuState {
    pub ch1: Channel1,
    pub ch2: Channel2,
    pub ch3: Channel3,
    pub ch4: Channel4,
    
    // Master control
    pub enabled: bool,
    pub left_volume: u8,
    pub right_volume: u8,
    pub left_enables: u8,
    pub right_enables: u8,
    
    // Frame sequencer
    pub frame_seq_step: u8,
    pub frame_seq_cycles: u32,
    
    // Sample buffer
    pub sample_cycles: f64,
    pub sample_buffer: Vec<f32>,
}

impl ApuState {
    pub fn new() -> Self {
        Self {
            ch1: Channel1::new(),
            ch2: Channel2::new(),
            ch3: Channel3::new(),
            ch4: Channel4::new(),
            enabled: false,
            left_volume: 0,
            right_volume: 0,
            left_enables: 0,
            right_enables: 0,
            frame_seq_step: 0,
            frame_seq_cycles: 0,
            sample_cycles: 0.0,
            sample_buffer: Vec::with_capacity(SAMPLE_RATE as usize / 60 * 2),
        }
    }
}

/// Main APU controller
pub struct Apu {
    state: Arc<Mutex<ApuState>>,
    _stream: Option<cpal::Stream>,
}

impl Apu {
    pub fn new() -> Self {
        let state = Arc::new(Mutex::new(ApuState::new()));
        let stream = Self::init_audio(state.clone());
        
        Self {
            state,
            _stream: stream,
        }
    }
    
    fn init_audio(state: Arc<Mutex<ApuState>>) -> Option<cpal::Stream> {
        let host = cpal::default_host();
        let device = host.default_output_device()?;
        
        let config = cpal::StreamConfig {
            channels: 2,
            sample_rate: cpal::SampleRate(SAMPLE_RATE),
            buffer_size: cpal::BufferSize::Fixed(1024),
        };
        
        let state_clone = state.clone();
        
        let stream = device.build_output_stream(
            &config,
            move |data: &mut [f32], _: &cpal::OutputCallbackInfo| {
                let mut state = state_clone.lock().unwrap();
                let len = state.sample_buffer.len().min(data.len());
                
                for (i, sample) in state.sample_buffer.drain(..len).enumerate() {
                    data[i] = sample;
                }
                
                // Fill remaining with silence
                for sample in data.iter_mut().skip(len) {
                    *sample = 0.0;
                }
            },
            move |err| {
                log::error!("Audio stream error: {}", err);
            },
            None,
        ).ok()?;
        
        stream.play().ok()?;
        Some(stream)
    }
    
    pub fn read(&self, addr: u16) -> u8 {
        let state = self.state.lock().unwrap();
        
        match addr {
            0xFF10..=0xFF14 => state.ch1.read(addr),
            0xFF16..=0xFF19 => state.ch2.read(addr),
            0xFF1A..=0xFF1E => state.ch3.read(addr),
            0xFF20..=0xFF23 => state.ch4.read(addr),
            0xFF24 => {
                (state.left_volume << 4) | state.right_volume | 0x88
            }
            0xFF25 => {
                (state.left_enables << 4) | state.right_enables
            }
            0xFF26 => {
                let mut val = if state.enabled { 0x80 } else { 0 };
                if state.ch1.is_enabled() { val |= 0x01; }
                if state.ch2.is_enabled() { val |= 0x02; }
                if state.ch3.is_enabled() { val |= 0x04; }
                if state.ch4.is_enabled() { val |= 0x08; }
                val | 0x70
            }
            0xFF30..=0xFF3F => state.ch3.read(addr),
            _ => 0xFF,
        }
    }
    
    pub fn write(&mut self, addr: u16, val: u8) {
        let mut state = self.state.lock().unwrap();
        let frame_seq_bit = state.frame_seq_step & 1 == 0;
        
        // If APU is disabled, only allow writes to NR52 and wave RAM
        if !state.enabled && addr != 0xFF26 && !(0xFF30..=0xFF3F).contains(&addr) {
            return;
        }
        
        match addr {
            0xFF10..=0xFF14 => state.ch1.write(addr, val, frame_seq_bit),
            0xFF16..=0xFF19 => state.ch2.write(addr, val, frame_seq_bit),
            0xFF1A..=0xFF1E => state.ch3.write(addr, val, frame_seq_bit),
            0xFF20..=0xFF23 => state.ch4.write(addr, val, frame_seq_bit),
            0xFF24 => {
                state.left_volume = (val >> 4) & 0x07;
                state.right_volume = val & 0x07;
            }
            0xFF25 => {
                state.left_enables = (val >> 4) & 0x0F;
                state.right_enables = val & 0x0F;
            }
            0xFF26 => {
                let was_enabled = state.enabled;
                state.enabled = val & 0x80 != 0;
                
                if was_enabled && !state.enabled {
                    // Reset all channels
                    state.ch1 = Channel1::new();
                    state.ch2 = Channel2::new();
                    state.ch3 = Channel3::new();
                    state.ch4 = Channel4::new();
                    state.left_volume = 0;
                    state.right_volume = 0;
                    state.left_enables = 0;
                    state.right_enables = 0;
                }
            }
            0xFF30..=0xFF3F => state.ch3.write(addr, val, frame_seq_bit),
            _ => {}
        }
    }
    
    pub fn update(&mut self, cycles: u8) {
        let mut state = self.state.lock().unwrap();
        
        if !state.enabled {
            return;
        }
        
        for _ in 0..cycles {
            // Step each channel
            state.ch1.step();
            state.ch2.step();
            state.ch3.step();
            state.ch4.step();
            
            // Frame sequencer (512 Hz)
            state.frame_seq_cycles += 1;
            if state.frame_seq_cycles >= CPU_CLOCK / FRAME_SEQ_RATE {
                state.frame_seq_cycles = 0;
                
                match state.frame_seq_step {
                    0 => {
                        state.ch1.tick_length();
                        state.ch2.tick_length();
                        state.ch3.tick_length();
                        state.ch4.tick_length();
                    }
                    2 => {
                        state.ch1.tick_length();
                        state.ch2.tick_length();
                        state.ch3.tick_length();
                        state.ch4.tick_length();
                        state.ch1.tick_sweep();
                    }
                    4 => {
                        state.ch1.tick_length();
                        state.ch2.tick_length();
                        state.ch3.tick_length();
                        state.ch4.tick_length();
                    }
                    6 => {
                        state.ch1.tick_length();
                        state.ch2.tick_length();
                        state.ch3.tick_length();
                        state.ch4.tick_length();
                        state.ch1.tick_sweep();
                    }
                    7 => {
                        state.ch1.tick_envelope();
                        state.ch2.tick_envelope();
                        state.ch4.tick_envelope();
                    }
                    _ => {}
                }
                
                state.frame_seq_step = (state.frame_seq_step + 1) & 7;
            }
            
            // Generate samples at output rate
            state.sample_cycles += SAMPLE_RATE as f64 / CPU_CLOCK as f64;
            
            if state.sample_cycles >= 1.0 {
                state.sample_cycles -= 1.0;
                
                // Mix channels
                let mut left: i16 = 0;
                let mut right: i16 = 0;
                
                let ch1_out = state.ch1.output() as i16;
                let ch2_out = state.ch2.output() as i16;
                let ch3_out = state.ch3.output() as i16;
                let ch4_out = state.ch4.output() as i16;
                
                if state.left_enables & 0x01 != 0 { left += ch1_out; }
                if state.left_enables & 0x02 != 0 { left += ch2_out; }
                if state.left_enables & 0x04 != 0 { left += ch3_out; }
                if state.left_enables & 0x08 != 0 { left += ch4_out; }
                
                if state.right_enables & 0x01 != 0 { right += ch1_out; }
                if state.right_enables & 0x02 != 0 { right += ch2_out; }
                if state.right_enables & 0x04 != 0 { right += ch3_out; }
                if state.right_enables & 0x08 != 0 { right += ch4_out; }
                
                // Apply master volume and normalize
                left = left * (state.left_volume as i16 + 1);
                right = right * (state.right_volume as i16 + 1);
                
                // Convert to float (-1.0 to 1.0)
                let left_f = left as f32 / (15.0 * 4.0 * 8.0);
                let right_f = right as f32 / (15.0 * 4.0 * 8.0);
                
                // Add to buffer (limit size)
                if state.sample_buffer.len() < SAMPLE_RATE as usize {
                    state.sample_buffer.push(left_f);
                    state.sample_buffer.push(right_f);
                }
            }
        }
    }
}

impl Default for Apu {
    fn default() -> Self { Self::new() }
}
