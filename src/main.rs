//! Game Boy (DMG) Emulator
//! 
//! A cycle-accurate emulator for the original Game Boy.

mod gameboy;
mod cpu;
mod mmu;
mod ppu;
mod apu;
mod timer;
mod joypad;
mod cartridge;
mod mbc;
mod debug;

use anyhow::Result;
use log::info;
use sdl2::event::Event;
use sdl2::keyboard::Keycode;
use sdl2::pixels::PixelFormatEnum;
use std::env;
use std::time::{Duration, Instant};

use gameboy::GameBoy;

// Game Boy screen dimensions
const SCREEN_WIDTH: u32 = 160;
const SCREEN_HEIGHT: u32 = 144;
const SCALE: u32 = 4;

// Target frame time (~59.7 FPS)
const FRAME_DURATION: Duration = Duration::from_nanos(16_742_706);

fn main() -> Result<()> {
    env_logger::init();
    
    let args: Vec<String> = env::args().collect();
    if args.len() < 2 {
        eprintln!("Usage: {} <rom_file>", args[0]);
        std::process::exit(1);
    }
    
    let rom_path = &args[1];
    info!("Loading ROM: {}", rom_path);
    
    // Initialize SDL2
    let sdl_context = sdl2::init().map_err(|e| anyhow::anyhow!(e))?;
    let video_subsystem = sdl_context.video().map_err(|e| anyhow::anyhow!(e))?;
    
    let window = video_subsystem
        .window(
            "Game Boy Emulator",
            SCREEN_WIDTH * SCALE,
            SCREEN_HEIGHT * SCALE,
        )
        .position_centered()
        .build()?;
    
    let mut canvas = window.into_canvas().accelerated().present_vsync().build()?;
    let texture_creator = canvas.texture_creator();
    let mut texture = texture_creator.create_texture_streaming(
        PixelFormatEnum::RGB24,
        SCREEN_WIDTH,
        SCREEN_HEIGHT,
    )?;
    
    // Initialize emulator
    let mut gameboy = GameBoy::new();
    gameboy.load_rom(rom_path)?;
    
    info!("ROM loaded: {}", gameboy.cartridge_title());
    
    let mut event_pump = sdl_context.event_pump().map_err(|e| anyhow::anyhow!(e))?;
    let mut frame_start = Instant::now();
    
    // Main loop
    'running: loop {
        // Handle events
        for event in event_pump.poll_iter() {
            match event {
                Event::Quit { .. }
                | Event::KeyDown {
                    keycode: Some(Keycode::Escape),
                    ..
                } => break 'running,
                
                // Joypad input
                Event::KeyDown { keycode: Some(key), .. } => {
                    gameboy.key_down(key);
                }
                Event::KeyUp { keycode: Some(key), .. } => {
                    gameboy.key_up(key);
                }
                _ => {}
            }
        }
        
        // Run one frame
        gameboy.run_frame();
        
        // Update texture with frame buffer
        texture.update(None, gameboy.frame_buffer(), SCREEN_WIDTH as usize * 3)?;
        
        // Render
        canvas.clear();
        canvas.copy(&texture, None, None).map_err(|e| anyhow::anyhow!(e))?;
        canvas.present();
        
        // Frame timing
        let elapsed = frame_start.elapsed();
        if elapsed < FRAME_DURATION {
            std::thread::sleep(FRAME_DURATION - elapsed);
        }
        frame_start = Instant::now();
    }
    
    Ok(())
}
