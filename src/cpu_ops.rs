// CPU instruction execution (separate impl block for include!)

impl Cpu {
fn execute(&mut self, op: u8, mmu: &mut Mmu) -> u8 {
    match op {
        0x00 => 4, // NOP

        // LD rr, nn
        0x01 => { let v = self.fetch_word(mmu); self.set_bc(v); 12 }
        0x11 => { let v = self.fetch_word(mmu); self.set_de(v); 12 }
        0x21 => { let v = self.fetch_word(mmu); self.set_hl(v); 12 }
        0x31 => { self.sp = self.fetch_word(mmu); 12 }

        // LD (rr), A
        0x02 => { mmu.write(self.bc(), self.a); 8 }
        0x12 => { mmu.write(self.de(), self.a); 8 }
        0x22 => { mmu.write(self.hl(), self.a); self.set_hl(self.hl().wrapping_add(1)); 8 }
        0x32 => { mmu.write(self.hl(), self.a); self.set_hl(self.hl().wrapping_sub(1)); 8 }

        // INC rr
        0x03 => { self.set_bc(self.bc().wrapping_add(1)); 8 }
        0x13 => { self.set_de(self.de().wrapping_add(1)); 8 }
        0x23 => { self.set_hl(self.hl().wrapping_add(1)); 8 }
        0x33 => { self.sp = self.sp.wrapping_add(1); 8 }

        // INC r
        0x04 => { self.b = self.inc(self.b); 4 }
        0x0C => { self.c = self.inc(self.c); 4 }
        0x14 => { self.d = self.inc(self.d); 4 }
        0x1C => { self.e = self.inc(self.e); 4 }
        0x24 => { self.h = self.inc(self.h); 4 }
        0x2C => { self.l = self.inc(self.l); 4 }
        0x34 => { let v = self.inc(mmu.read(self.hl())); mmu.write(self.hl(), v); 12 }
        0x3C => { self.a = self.inc(self.a); 4 }

        // DEC r
        0x05 => { self.b = self.dec(self.b); 4 }
        0x0D => { self.c = self.dec(self.c); 4 }
        0x15 => { self.d = self.dec(self.d); 4 }
        0x1D => { self.e = self.dec(self.e); 4 }
        0x25 => { self.h = self.dec(self.h); 4 }
        0x2D => { self.l = self.dec(self.l); 4 }
        0x35 => { let v = self.dec(mmu.read(self.hl())); mmu.write(self.hl(), v); 12 }
        0x3D => { self.a = self.dec(self.a); 4 }

        // LD r, n
        0x06 => { self.b = self.fetch_byte(mmu); 8 }
        0x0E => { self.c = self.fetch_byte(mmu); 8 }
        0x16 => { self.d = self.fetch_byte(mmu); 8 }
        0x1E => { self.e = self.fetch_byte(mmu); 8 }
        0x26 => { self.h = self.fetch_byte(mmu); 8 }
        0x2E => { self.l = self.fetch_byte(mmu); 8 }
        0x36 => { let v = self.fetch_byte(mmu); mmu.write(self.hl(), v); 12 }
        0x3E => { self.a = self.fetch_byte(mmu); 8 }

        // Rotates A
        0x07 => { self.a = self.rlca(); 4 }
        0x0F => { self.a = self.rrca(); 4 }
        0x17 => { self.a = self.rla(); 4 }
        0x1F => { self.a = self.rra(); 4 }

        // LD (nn), SP
        0x08 => { let a = self.fetch_word(mmu); mmu.write(a, self.sp as u8); mmu.write(a+1, (self.sp>>8) as u8); 20 }

        // ADD HL, rr
        0x09 => { self.add_hl(self.bc()); 8 }
        0x19 => { self.add_hl(self.de()); 8 }
        0x29 => { self.add_hl(self.hl()); 8 }
        0x39 => { self.add_hl(self.sp); 8 }

        // LD A, (rr)
        0x0A => { self.a = mmu.read(self.bc()); 8 }
        0x1A => { self.a = mmu.read(self.de()); 8 }
        0x2A => { self.a = mmu.read(self.hl()); self.set_hl(self.hl().wrapping_add(1)); 8 }
        0x3A => { self.a = mmu.read(self.hl()); self.set_hl(self.hl().wrapping_sub(1)); 8 }

        // DEC rr
        0x0B => { self.set_bc(self.bc().wrapping_sub(1)); 8 }
        0x1B => { self.set_de(self.de().wrapping_sub(1)); 8 }
        0x2B => { self.set_hl(self.hl().wrapping_sub(1)); 8 }
        0x3B => { self.sp = self.sp.wrapping_sub(1); 8 }

        // JR
        0x18 => { let o = self.fetch_byte(mmu) as i8; self.pc = self.pc.wrapping_add(o as u16); 12 }
        0x20 => self.jr_cc(!self.f.z, mmu),
        0x28 => self.jr_cc(self.f.z, mmu),
        0x30 => self.jr_cc(!self.f.c, mmu),
        0x38 => self.jr_cc(self.f.c, mmu),

        // DAA, CPL, SCF, CCF
        0x27 => { self.daa(); 4 }
        0x2F => { self.a = !self.a; self.f.n = true; self.f.h = true; 4 }
        0x37 => { self.f.n = false; self.f.h = false; self.f.c = true; 4 }
        0x3F => { self.f.n = false; self.f.h = false; self.f.c = !self.f.c; 4 }

        // LD r, r (0x40-0x7F except HALT)
        0x40..=0x75 | 0x77..=0x7F => self.ld_r_r(op, mmu),
        0x76 => { self.halt(mmu); 4 } // HALT

        // ALU A, r
        0x80..=0xBF => self.alu_r(op, mmu),

        // Misc control
        0xC0 => if !self.f.z { self.pc = self.pop(mmu); 20 } else { 8 }
        0xC8 => if self.f.z { self.pc = self.pop(mmu); 20 } else { 8 }
        0xD0 => if !self.f.c { self.pc = self.pop(mmu); 20 } else { 8 }
        0xD8 => if self.f.c { self.pc = self.pop(mmu); 20 } else { 8 }

        // POP
        0xC1 => { let v = self.pop(mmu); self.set_bc(v); 12 }
        0xD1 => { let v = self.pop(mmu); self.set_de(v); 12 }
        0xE1 => { let v = self.pop(mmu); self.set_hl(v); 12 }
        0xF1 => { let v = self.pop(mmu); self.set_af(v); 12 }

        // JP cc
        0xC2 => { let a = self.fetch_word(mmu); if !self.f.z { self.pc = a; 16 } else { 12 } }
        0xCA => { let a = self.fetch_word(mmu); if self.f.z { self.pc = a; 16 } else { 12 } }
        0xD2 => { let a = self.fetch_word(mmu); if !self.f.c { self.pc = a; 16 } else { 12 } }
        0xDA => { let a = self.fetch_word(mmu); if self.f.c { self.pc = a; 16 } else { 12 } }
        0xC3 => { self.pc = self.fetch_word(mmu); 16 }

        // CALL cc
        0xC4 => { let a = self.fetch_word(mmu); if !self.f.z { self.push(mmu, self.pc); self.pc = a; 24 } else { 12 } }
        0xCC => { let a = self.fetch_word(mmu); if self.f.z { self.push(mmu, self.pc); self.pc = a; 24 } else { 12 } }
        0xD4 => { let a = self.fetch_word(mmu); if !self.f.c { self.push(mmu, self.pc); self.pc = a; 24 } else { 12 } }
        0xDC => { let a = self.fetch_word(mmu); if self.f.c { self.push(mmu, self.pc); self.pc = a; 24 } else { 12 } }
        0xCD => { let a = self.fetch_word(mmu); self.push(mmu, self.pc); self.pc = a; 24 }

        // PUSH
        0xC5 => { self.push(mmu, self.bc()); 16 }
        0xD5 => { self.push(mmu, self.de()); 16 }
        0xE5 => { self.push(mmu, self.hl()); 16 }
        0xF5 => { self.push(mmu, self.af()); 16 }

        // ALU A, n
        0xC6 => { let n = self.fetch_byte(mmu); self.add_a(n, false); 8 }
        0xCE => { let n = self.fetch_byte(mmu); self.add_a(n, true); 8 }
        0xD6 => { let n = self.fetch_byte(mmu); self.sub_a(n, false); 8 }
        0xDE => { let n = self.fetch_byte(mmu); self.sub_a(n, true); 8 }
        0xE6 => { let n = self.fetch_byte(mmu); self.and_a(n); 8 }
        0xEE => { let n = self.fetch_byte(mmu); self.xor_a(n); 8 }
        0xF6 => { let n = self.fetch_byte(mmu); self.or_a(n); 8 }
        0xFE => { let n = self.fetch_byte(mmu); self.cp_a(n); 8 }

        // RST
        0xC7 => { self.push(mmu, self.pc); self.pc = 0x00; 16 }
        0xCF => { self.push(mmu, self.pc); self.pc = 0x08; 16 }
        0xD7 => { self.push(mmu, self.pc); self.pc = 0x10; 16 }
        0xDF => { self.push(mmu, self.pc); self.pc = 0x18; 16 }
        0xE7 => { self.push(mmu, self.pc); self.pc = 0x20; 16 }
        0xEF => { self.push(mmu, self.pc); self.pc = 0x28; 16 }
        0xF7 => { self.push(mmu, self.pc); self.pc = 0x30; 16 }
        0xFF => { self.push(mmu, self.pc); self.pc = 0x38; 16 }

        // RET
        0xC9 => { self.pc = self.pop(mmu); 16 }
        0xD9 => { self.pc = self.pop(mmu); self.ime = true; 16 }

        // CB prefix
        0xCB => self.execute_cb(mmu),

        // LDH
        0xE0 => { let n = self.fetch_byte(mmu); mmu.write(0xFF00 + n as u16, self.a); 12 }
        0xF0 => { let n = self.fetch_byte(mmu); self.a = mmu.read(0xFF00 + n as u16); 12 }
        0xE2 => { mmu.write(0xFF00 + self.c as u16, self.a); 8 }
        0xF2 => { self.a = mmu.read(0xFF00 + self.c as u16); 8 }

        // DI/EI
        0xF3 => { self.ime = false; 4 }
        0xFB => { self.ime_scheduled = true; 4 }

        // LD (nn), A / LD A, (nn)
        0xEA => { let a = self.fetch_word(mmu); mmu.write(a, self.a); 16 }
        0xFA => { let a = self.fetch_word(mmu); self.a = mmu.read(a); 16 }

        // JP HL
        0xE9 => { self.pc = self.hl(); 4 }

        // LD SP, HL
        0xF9 => { self.sp = self.hl(); 8 }

        // ADD SP, n / LD HL, SP+n
        0xE8 => { let n = self.fetch_byte(mmu) as i8 as u16; self.add_sp(n); 16 }
        0xF8 => { let n = self.fetch_byte(mmu) as i8 as u16; self.ld_hl_sp_n(n); 12 }

        _ => { log::warn!("Unknown opcode: 0x{:02X}", op); 4 }
    }
}

fn execute_cb(&mut self, mmu: &mut Mmu) -> u8 {
    let op = self.fetch_byte(mmu);
    let r = op & 0x07;
    let val = self.get_r(r, mmu);
    let cycles_base = if r == 6 { 16 } else { 8 };

    let result = match op >> 3 {
        0 => self.rlc(val),
        1 => self.rrc(val),
        2 => self.rl(val),
        3 => self.rr(val),
        4 => self.sla(val),
        5 => self.sra(val),
        6 => self.swap(val),
        7 => self.srl(val),
        8..=15 => { self.bit(val, (op >> 3) - 8); return if r == 6 { 12 } else { 8 }; }
        16..=23 => val & !(1 << ((op >> 3) - 16)),
        24..=31 => val | (1 << ((op >> 3) - 24)),
        _ => val,
    };

    self.set_r(r, result, mmu);
    cycles_base
}

// Register accessors for CB ops
fn get_r(&self, r: u8, mmu: &Mmu) -> u8 {
    match r {
        0 => self.b, 1 => self.c, 2 => self.d, 3 => self.e,
        4 => self.h, 5 => self.l, 6 => mmu.read(self.hl()), 7 => self.a,
        _ => 0,
    }
}

fn set_r(&mut self, r: u8, v: u8, mmu: &mut Mmu) {
    match r {
        0 => self.b = v, 1 => self.c = v, 2 => self.d = v, 3 => self.e = v,
        4 => self.h = v, 5 => self.l = v, 6 => mmu.write(self.hl(), v), 7 => self.a = v,
        _ => {}
    }
}

// LD r, r helper
fn ld_r_r(&mut self, op: u8, mmu: &mut Mmu) -> u8 {
    let src = self.get_r(op & 0x07, mmu);
    self.set_r((op >> 3) & 0x07, src, mmu);
    if (op & 0x07) == 6 || ((op >> 3) & 0x07) == 6 { 8 } else { 4 }
}

// ALU operations on register
fn alu_r(&mut self, op: u8, mmu: &Mmu) -> u8 {
    let v = self.get_r(op & 0x07, mmu);
    match (op >> 3) & 0x07 {
        0 => self.add_a(v, false),
        1 => self.add_a(v, true),
        2 => self.sub_a(v, false),
        3 => self.sub_a(v, true),
        4 => self.and_a(v),
        5 => self.xor_a(v),
        6 => self.or_a(v),
        7 => self.cp_a(v),
        _ => {}
    }
    if (op & 0x07) == 6 { 8 } else { 4 }
}

fn halt(&mut self, mmu: &Mmu) {
    self.halted = true;
    if !self.ime && (mmu.read(0xFFFF) & mmu.read(0xFF0F) & 0x1F) != 0 {
        self.halted = false;
        self.halt_bug = true;
    }
}

fn jr_cc(&mut self, cond: bool, mmu: &Mmu) -> u8 {
    let o = self.fetch_byte(mmu) as i8;
    if cond { self.pc = self.pc.wrapping_add(o as u16); 12 } else { 8 }
}

// ALU helpers
fn inc(&mut self, v: u8) -> u8 {
    let r = v.wrapping_add(1);
    self.f.z = r == 0; self.f.n = false; self.f.h = (v & 0x0F) == 0x0F;
    r
}

fn dec(&mut self, v: u8) -> u8 {
    let r = v.wrapping_sub(1);
    self.f.z = r == 0; self.f.n = true; self.f.h = (v & 0x0F) == 0;
    r
}

fn add_a(&mut self, v: u8, carry: bool) {
    let c = if carry && self.f.c { 1 } else { 0 };
    let r = self.a.wrapping_add(v).wrapping_add(c);
    self.f.z = r == 0; self.f.n = false;
    self.f.h = (self.a & 0xF) + (v & 0xF) + c > 0xF;
    self.f.c = (self.a as u16) + (v as u16) + (c as u16) > 0xFF;
    self.a = r;
}

fn sub_a(&mut self, v: u8, carry: bool) {
    let c = if carry && self.f.c { 1 } else { 0 };
    let r = self.a.wrapping_sub(v).wrapping_sub(c);
    self.f.z = r == 0; self.f.n = true;
    self.f.h = (self.a & 0xF) < (v & 0xF) + c;
    self.f.c = (self.a as u16) < (v as u16) + (c as u16);
    self.a = r;
}

fn and_a(&mut self, v: u8) { self.a &= v; self.f.z = self.a == 0; self.f.n = false; self.f.h = true; self.f.c = false; }
fn xor_a(&mut self, v: u8) { self.a ^= v; self.f.z = self.a == 0; self.f.n = false; self.f.h = false; self.f.c = false; }
fn or_a(&mut self, v: u8) { self.a |= v; self.f.z = self.a == 0; self.f.n = false; self.f.h = false; self.f.c = false; }
fn cp_a(&mut self, v: u8) { self.f.z = self.a == v; self.f.n = true; self.f.h = (self.a & 0xF) < (v & 0xF); self.f.c = self.a < v; }

fn add_hl(&mut self, v: u16) {
    let hl = self.hl();
    self.f.n = false;
    self.f.h = (hl & 0xFFF) + (v & 0xFFF) > 0xFFF;
    self.f.c = hl > 0xFFFF - v;
    self.set_hl(hl.wrapping_add(v));
}

fn add_sp(&mut self, n: u16) {
    self.f.z = false; self.f.n = false;
    self.f.h = (self.sp & 0xF) + (n & 0xF) > 0xF;
    self.f.c = (self.sp & 0xFF) + (n & 0xFF) > 0xFF;
    self.sp = self.sp.wrapping_add(n);
}

fn ld_hl_sp_n(&mut self, n: u16) {
    self.f.z = false; self.f.n = false;
    self.f.h = (self.sp & 0xF) + (n & 0xF) > 0xF;
    self.f.c = (self.sp & 0xFF) + (n & 0xFF) > 0xFF;
    self.set_hl(self.sp.wrapping_add(n));
}

fn daa(&mut self) {
    let mut adj = 0;
    let mut c = false;
    if !self.f.n {
        if self.f.c || self.a > 0x99 { adj |= 0x60; c = true; }
        if self.f.h || (self.a & 0xF) > 0x09 { adj |= 0x06; }
        self.a = self.a.wrapping_add(adj);
    } else {
        if self.f.c { adj |= 0x60; c = true; }
        if self.f.h { adj |= 0x06; }
        self.a = self.a.wrapping_sub(adj);
    }
    self.f.z = self.a == 0; self.f.h = false; self.f.c = c;
}

// Rotates
fn rlca(&mut self) -> u8 { let c = self.a >> 7; let r = (self.a << 1) | c; self.f = Flags { z: false, n: false, h: false, c: c != 0 }; r }
fn rrca(&mut self) -> u8 { let c = self.a & 1; let r = (self.a >> 1) | (c << 7); self.f = Flags { z: false, n: false, h: false, c: c != 0 }; r }
fn rla(&mut self) -> u8 { let oc = if self.f.c { 1 } else { 0 }; let nc = self.a >> 7; let r = (self.a << 1) | oc; self.f = Flags { z: false, n: false, h: false, c: nc != 0 }; r }
fn rra(&mut self) -> u8 { let oc = if self.f.c { 0x80 } else { 0 }; let nc = self.a & 1; let r = (self.a >> 1) | oc; self.f = Flags { z: false, n: false, h: false, c: nc != 0 }; r }

// CB rotates/shifts
fn rlc(&mut self, v: u8) -> u8 { let c = v >> 7; let r = (v << 1) | c; self.f = Flags { z: r == 0, n: false, h: false, c: c != 0 }; r }
fn rrc(&mut self, v: u8) -> u8 { let c = v & 1; let r = (v >> 1) | (c << 7); self.f = Flags { z: r == 0, n: false, h: false, c: c != 0 }; r }
fn rl(&mut self, v: u8) -> u8 { let oc = if self.f.c { 1 } else { 0 }; let nc = v >> 7; let r = (v << 1) | oc; self.f = Flags { z: r == 0, n: false, h: false, c: nc != 0 }; r }
fn rr(&mut self, v: u8) -> u8 { let oc = if self.f.c { 0x80 } else { 0 }; let nc = v & 1; let r = (v >> 1) | oc; self.f = Flags { z: r == 0, n: false, h: false, c: nc != 0 }; r }
fn sla(&mut self, v: u8) -> u8 { let c = v >> 7; let r = v << 1; self.f = Flags { z: r == 0, n: false, h: false, c: c != 0 }; r }
fn sra(&mut self, v: u8) -> u8 { let c = v & 1; let r = (v >> 1) | (v & 0x80); self.f = Flags { z: r == 0, n: false, h: false, c: c != 0 }; r }
fn srl(&mut self, v: u8) -> u8 { let c = v & 1; let r = v >> 1; self.f = Flags { z: r == 0, n: false, h: false, c: c != 0 }; r }
fn swap(&mut self, v: u8) -> u8 { let r = (v >> 4) | (v << 4); self.f = Flags { z: r == 0, n: false, h: false, c: false }; r }
fn bit(&mut self, v: u8, b: u8) { self.f.z = (v & (1 << b)) == 0; self.f.n = false; self.f.h = true; }
}
