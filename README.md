# Game Boy Emulator 🎮

A production-ready, cycle-accurate Game Boy (DMG) emulator written in Rust.

## Features

### CPU - Sharp LR35902
- All 512 instructions (256 base + 256 CB-prefixed)
- Cycle-accurate timing
- Interrupt handling (VBlank, STAT, Timer, Serial, Joypad)
- HALT and STOP modes with proper bug emulation

### PPU - Pixel Processing Unit
- Background rendering with scrolling
- Window layer support
- Sprite rendering (8x8 and 8x16 modes)
- Proper OAM priority handling
- All 4 LCD modes with accurate timing

### APU - Audio Processing Unit
- **Channel 1**: Pulse with frequency sweep
- **Channel 2**: Pulse
- **Channel 3**: Wave (32 x 4-bit samples)
- **Channel 4**: Noise (LFSR)
- Frame sequencer (length, envelope, sweep)
- Real-time audio via cpal

### Memory Bank Controllers
- **MBC1**: Up to 2MB ROM / 32KB RAM
- **MBC3**: Up to 2MB ROM / 32KB RAM (RTC planned)
- **MBC5**: Up to 8MB ROM / 128KB RAM

### Debug Tools
- Full instruction disassembler
- Memory hex dump viewer
- VRAM/tile/sprite inspector
- CPU state inspector
- Breakpoint support

## Building

```bash
# Requirements: SDL2 development libraries
# Ubuntu/Debian:
sudo apt install libsdl2-dev

# Arch:
sudo pacman -S sdl2

# macOS:
brew install sdl2

# Build
cargo build --release
```

## Usage

```bash
./target/release/gameboy-emu <rom_file.gb>
```

## Controls

| Key | Game Boy Button |
|-----|-----------------|
| Arrow Keys / WASD | D-Pad |
| Z | A |
| X | B |
| Enter | Start |
| Right Shift | Select |
| Escape | Quit |

## Project Structure

```
src/
├── main.rs         (119 lines)  Entry point, SDL2 window, main loop
├── gameboy.rs      (183 lines)  Emulator orchestration
├── cpu.rs          (148 lines)  CPU registers and control
├── cpu_ops.rs      (359 lines)  All 512 instructions
├── mmu.rs          (167 lines)  Memory management
├── ppu.rs          (230 lines)  Graphics rendering
├── apu.rs          (905 lines)  Complete audio system
├── timer.rs        (56 lines)   Timer subsystem
├── joypad.rs       (44 lines)   Input handling
├── cartridge.rs    (55 lines)   ROM loading
├── mbc.rs          (197 lines)  Memory Bank Controllers
└── debug.rs        (498 lines)  Debug toolkit
───────────────────────────────
Total:            ~2,961 lines
```

## Test ROMs

Download and test with:
- [Blargg's CPU tests](https://github.com/retrio/gb-test-roms)
  - `cpu_instrs.gb` - All CPU instructions
  - `instr_timing.gb` - Instruction timing
- [Mooneye test suite](https://github.com/Gekkio/mooneye-test-suite)

## Technical Details

### Clock Speed
- CPU: 4.194304 MHz (T-cycles)
- M-cycles: 1.048576 MHz

### Display
- Resolution: 160x144 pixels
- Colors: 4 shades (2-bit)
- Refresh: ~59.7 FPS

### Audio
- Sample rate: 44100 Hz
- Channels: Stereo (Left/Right panning)

## License

MIT
