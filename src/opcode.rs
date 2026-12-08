use crate::{bus::Bus, cpu::Cpu};

const CYCLE: [u8; 256] = [
    //0 1  2  3  4  5  6  7   8  9  A  B  C  D  E  F
    4, 12, 8, 8, 4, 4, 8, 4, 20, 8, 8, 8, 4, 4, 8, 4, // 0x00
    4, 12, 8, 8, 4, 4, 8, 4, 8, 8, 8, 8, 4, 4, 8, 4, // 0x10
    8, 12, 8, 8, 4, 4, 8, 4, 8, 8, 8, 8, 4, 4, 8, 4, // 0x20
    8, 12, 8, 8, 12, 12, 12, 4, 8, 8, 8, 8, 4, 4, 8, 4, // 0x30
    4, 4, 4, 4, 4, 4, 8, 4, 4, 4, 4, 4, 4, 4, 8, 4, // 0x40
    4, 4, 4, 4, 4, 4, 8, 4, 4, 4, 4, 4, 4, 4, 8, 4, // 0x50
    4, 4, 4, 4, 4, 4, 8, 4, 4, 4, 4, 4, 4, 4, 8, 4, // 0x60
    8, 8, 8, 8, 8, 8, 4, 8, 4, 4, 4, 4, 4, 4, 8, 4, // 0x70
    4, 4, 4, 4, 4, 4, 8, 4, 4, 4, 4, 4, 4, 4, 8, 4, // 0x80
    4, 4, 4, 4, 4, 4, 8, 4, 4, 4, 4, 4, 4, 4, 8, 4, // 0x90
    4, 4, 4, 4, 4, 4, 8, 4, 4, 4, 4, 4, 4, 4, 8, 4, // 0xA0
    4, 4, 4, 4, 4, 4, 8, 4, 4, 4, 4, 4, 4, 4, 8, 4, // 0xB0
    8, 12, 12, 16, 12, 16, 8, 16, 8, 16, 12, 0, 12, 24, 8, 16, // 0xC0
    8, 12, 12, 0, 12, 16, 8, 16, 8, 16, 12, 0, 12, 0, 8, 16, // 0xD0
    12, 12, 8, 0, 0, 16, 8, 16, 16, 4, 16, 0, 0, 0, 8, 16, // 0xE0
    12, 12, 8, 4, 0, 16, 8, 16, 12, 8, 16, 4, 0, 0, 8, 16, // 0xF0
];

impl Cpu {
    pub fn step(&mut self, bus: &mut Bus) -> u32 {
        let mut extra: u32 = 0;

        macro_rules! ld_r_r {
            ($dst:ident, $src:ident) => {{
                self.$dst = self.$src;
            }};
        }

        macro_rules! ld_hl_r {
            ($src:ident) => {{ bus.write(self.hl(), self.$src) }};
        }

        macro_rules! ld_r_hl {
            ($dst:ident) => {{
                self.$dst = bus.read(self.hl());
            }};
        }

        macro_rules! ld_r_d8 {
            ($dst:ident) => {{
                self.$dst = self.fetch_bytes(bus);
            }};
        }

        macro_rules! ld_rr_d16 {
            (sp) => {{
                self.sp = self.fetch_word(bus);
            }};
            ($setter:ident) => {{
                let value = self.fetch_word(bus);
                self.$setter(value);
            }};
        }

        macro_rules! inc_r {
            ($reg:ident) => {{
                let v = self.$reg;
                let result = v.wrapping_add(1);
                self.set_flag_z(result == 0);
                self.set_flag_n(false);
                self.set_flag_h(v & 0x0F == 0x0F);
                self.$reg = result;
            }};
        }

        macro_rules! dec_r {
            ($reg:ident) => {{
                let v = self.$reg;
                let result = v.wrapping_sub(1);
                self.set_flag_z(result == 0);
                self.set_flag_n(true);
                self.set_flag_h(v & 0x0F == 0x00);
                self.$reg = result;
            }};
        }

        macro_rules! inc_rr {
            ($getter:ident, $setter:ident) => {{
                let old = self.$getter();
                let value = old.wrapping_add(1);
                self.$setter(value);
                bus.notify_oam_inc_dec_at(old, 4);
            }};
        }

        macro_rules! dec_rr {
            ($getter:ident, $setter:ident) => {{
                let old = self.$getter();
                let value = old.wrapping_sub(1);
                self.$setter(value);
                bus.notify_oam_inc_dec_at(old, 4);
            }};
        }

        macro_rules! jr_cc {
            ($self:ident, $cond:expr) => {{
                let off = $self.fetch_bytes(bus) as i8 as i16;
                if $cond {
                    $self.pc = $self.pc.wrapping_add_signed(off);
                    extra += 4;
                }
            }};
        }

        macro_rules! rst {
            ($addr:literal) => {{
                self.push(bus, self.pc);
                self.pc = $addr;
            }};
        }

        macro_rules! push_rr {
            ($getter:ident) => {{
                let value = self.$getter();
                self.push(bus, value);
            }};
        }

        macro_rules! pop_rr {
            ($setter:ident) => {{
                let value = self.pop(bus);
                self.$setter(value);
            }};
        }

        macro_rules! or_r {
            ($src:ident) => {{
                self.a |= self.$src;
                self.set_flag_z(self.a == 0);
                self.set_flag_n(false);
                self.set_flag_h(false);
                self.set_flag_c(false);
            }};
        }

        macro_rules! cp_r {
            ($src:ident) => {{
                self.cp(self.$src);
            }};
        }

        macro_rules! and_r {
            ($src:ident) => {{
                self.and(self.$src);
            }};
        }

        macro_rules! call_cc {
            ($self:ident, $cond:expr) => {{
                let addr = $self.fetch_word(bus);
                if $cond {
                    $self.push_at(bus, $self.pc, 12);
                    $self.pc = addr;
                    extra += 12;
                }
            }};
        }

        macro_rules! xor_r {
            ($src:ident) => {{
                self.a ^= self.$src;
                self.set_flag_z(self.a == 0);
                self.set_flag_n(false);
                self.set_flag_h(false);
                self.set_flag_c(false);
            }};
        }

        macro_rules! ld_hl_inc_dec {
            (store, $op:ident) => {{
                let hl = self.hl();
                bus.notify_oam_access_at(hl, true, 4);
                bus.write(hl, self.a);
                self.set_hl(hl.$op(1));
            }};
            (load, $op:ident) => {{
                let hl = self.hl();
                bus.notify_oam_read_inc_at(hl, 4);
                self.a = bus.read(hl);
                self.set_hl(hl.$op(1));
            }};
        }

        macro_rules! add_r {
            ($src:ident) => {{
                self.add(self.$src);
            }};
        }

        macro_rules! sub_r {
            ($src:ident) => {{
                self.sub(self.$src);
            }};
        }

        macro_rules! jp_cc {
            ($self:ident, $cond:expr) => {{
                let addr = $self.fetch_word(bus);
                if $cond {
                    $self.pc = addr;
                    extra += 4
                }
            }};
        }

        if self.halted {
            if bus.pending_interrupts() != 0 {
                self.halted = false
            } else {
                return 4;
            }
        }

        let pending = bus.pending_interrupts();
        if self.ime && pending != 0 {
            let bit = pending.trailing_zeros() as u8;
            self.ime = false;
            bus.clear_interrupt(bit);
            self.push_at(bus, self.pc, 8);
            self.pc = 0x0040 + 8 * bit as u16;
            return 20;
        }

        let opcode = self.fetch_bytes(bus);
        // TODO : REMOVE THIS BEFORE RELEASE
        // eprintln!("Next opcode: {:02X}", opcode);

        let enable_ime_after = self.ime_pending;

        match opcode {
            // TODO: add cycle to every opcode
            0x00 => {}
            0x01 => ld_rr_d16!(set_bc),
            0x02 => bus.write(self.bc(), self.a),
            0x03 => inc_rr!(bc, set_bc),
            0x04 => inc_r!(b),
            0x05 => dec_r!(b),
            0x06 => ld_r_d8!(b),
            0x07 => {
                self.a = self.rlc(self.a);
                self.set_flag_z(false);
            }
            0x08 => {
                let addr = self.fetch_word(bus);
                bus.write(addr, self.sp as u8);
                bus.write(addr.wrapping_add(1), (self.sp >> 8) as u8);
            }
            0x09 => self.add_hl(self.bc()),
            0x0A => self.a = bus.read(self.bc()),
            0x0B => dec_rr!(bc, set_bc),
            0x0C => inc_r!(c),
            0x0D => dec_r!(c),
            0x0E => ld_r_d8!(c),
            0x0F => {
                self.a = self.rrc(self.a);
                self.set_flag_z(false);
            }
            0x10 => {
                let _ = self.fetch_bytes(bus);
            }
            0x11 => ld_rr_d16!(set_de),
            0x12 => {
                bus.write(self.de(), self.a);
            }
            0x13 => inc_rr!(de, set_de),
            0x14 => inc_r!(d),
            0x15 => dec_r!(d),
            0x16 => ld_r_d8!(d),
            0x17 => {
                self.a = self.rl(self.a);
                self.set_flag_z(false);
            }
            0x18 => jr_cc!(self, true),
            0x19 => self.add_hl(self.de()),
            0x1A => self.a = bus.read(self.de()),
            0x1B => dec_rr!(de, set_de),
            0x1C => inc_r!(e),
            0x1D => dec_r!(e),
            0x1E => ld_r_d8!(e),
            0x1F => {
                self.a = self.rr(self.a);
                self.set_flag_z(false);
            }
            0x20 => jr_cc!(self, !self.flag_z()),
            0x21 => ld_rr_d16!(set_hl),
            0x22 => ld_hl_inc_dec!(store, wrapping_add),
            0x23 => inc_rr!(hl, set_hl),
            0x24 => inc_r!(h),
            0x25 => dec_r!(h),
            0x26 => ld_r_d8!(h),
            0x27 => {
                let mut a = self.a;
                let mut adjust: u8 = 0;
                let mut carry = self.flag_c();

                if self.flag_n() {
                    // after a subtraction: only adjust, never set carry
                    if self.flag_h() {
                        adjust |= 0x06;
                    }
                    if carry {
                        adjust |= 0x60;
                    }
                    a = a.wrapping_sub(adjust);
                } else {
                    // after an addition
                    if self.flag_h() || (a & 0x0F) > 0x09 {
                        adjust |= 0x06;
                    }
                    if carry || a > 0x99 {
                        adjust |= 0x60;
                        carry = true;
                    }
                    a = a.wrapping_add(adjust);
                }

                self.a = a;
                self.set_flag_z(a == 0);
                self.set_flag_h(false);
                self.set_flag_c(carry);
            }
            0x28 => jr_cc!(self, self.flag_z()),
            0x29 => self.add_hl(self.hl()),
            0x2A => ld_hl_inc_dec!(load, wrapping_add),
            0x2B => dec_rr!(hl, set_hl),
            0x2C => inc_r!(l),
            0x2D => dec_r!(l),
            0x2E => ld_r_d8!(l),
            0x2F => {
                self.a = !self.a;
                self.set_flag_n(true);
                self.set_flag_h(true);
            }
            0x30 => jr_cc!(self, !self.flag_c()),
            0x31 => ld_rr_d16!(sp),
            0x32 => ld_hl_inc_dec!(store, wrapping_sub),
            0x33 => {
                let old = self.sp;
                self.sp = old.wrapping_add(1);
                bus.notify_oam_inc_dec_at(old, 4);
            }
            0x34 => {
                let v = bus.read(self.hl());
                let r = self.inc8(v);
                bus.write(self.hl(), r);
            }
            0x35 => {
                let v = bus.read(self.hl());
                let r = self.dec8(v);
                bus.write(self.hl(), r);
            }
            0x36 => {
                let value = self.fetch_bytes(bus);
                bus.write(self.hl(), value);
            }
            0x37 => {
                self.set_flag_n(false);
                self.set_flag_h(false);
                self.set_flag_c(true);
            }
            0x38 => jr_cc!(self, self.flag_c()),
            0x39 => self.add_hl(self.sp),
            0x3A => ld_hl_inc_dec!(load, wrapping_sub),
            0x3B => {
                let old = self.sp;
                self.sp = old.wrapping_sub(1);
                bus.notify_oam_inc_dec_at(old, 4);
            }
            0x3C => inc_r!(a),
            0x3D => dec_r!(a),
            0x3E => ld_r_d8!(a),
            0x3F => {
                self.set_flag_n(false);
                self.set_flag_h(false);
                self.set_flag_c(!self.flag_c());
            }
            0x40 => ld_r_r!(b, b),
            0x41 => ld_r_r!(b, c),
            0x42 => ld_r_r!(b, d),
            0x43 => ld_r_r!(b, e),
            0x44 => ld_r_r!(b, h),
            0x45 => ld_r_r!(b, l),
            0x46 => ld_r_hl!(b),
            0x47 => ld_r_r!(b, a),
            0x48 => ld_r_r!(c, b),
            0x49 => ld_r_r!(c, c),
            0x4A => ld_r_r!(c, d),
            0x4B => ld_r_r!(c, e),
            0x4C => ld_r_r!(c, h),
            0x4D => ld_r_r!(c, l),
            0x4E => ld_r_hl!(c),
            0x4F => ld_r_r!(c, a),
            0x50 => ld_r_r!(d, b),
            0x51 => ld_r_r!(d, c),
            0x52 => ld_r_r!(d, d),
            0x53 => ld_r_r!(d, e),
            0x54 => ld_r_r!(d, h),
            0x55 => ld_r_r!(d, l),
            0x56 => ld_r_hl!(d),
            0x57 => ld_r_r!(d, a),
            0x58 => ld_r_r!(e, b),
            0x59 => ld_r_r!(e, c),
            0x5A => ld_r_r!(e, d),
            0x5B => ld_r_r!(e, e),
            0x5C => ld_r_r!(e, h),
            0x5D => ld_r_r!(e, l),
            0x5E => ld_r_hl!(e),
            0x5F => ld_r_r!(e, a),
            0x60 => ld_r_r!(h, b),
            0x61 => ld_r_r!(h, c),
            0x62 => ld_r_r!(h, d),
            0x63 => ld_r_r!(h, e),
            0x64 => ld_r_r!(h, h),
            0x65 => ld_r_r!(h, l),
            0x66 => ld_r_hl!(h),
            0x67 => ld_r_r!(h, a),
            0x68 => ld_r_r!(l, b),
            0x69 => ld_r_r!(l, c),
            0x6A => ld_r_r!(l, d),
            0x6B => ld_r_r!(l, e),
            0x6C => ld_r_r!(l, h),
            0x6D => ld_r_r!(l, l),
            0x6E => ld_r_hl!(l),
            0x6F => ld_r_r!(l, a),
            0x70 => ld_hl_r!(b),
            0x71 => ld_hl_r!(c),
            0x72 => ld_hl_r!(d),
            0x73 => ld_hl_r!(e),
            0x74 => ld_hl_r!(h),
            0x75 => ld_hl_r!(l),
            0x76 => self.halted = true,
            0x77 => ld_hl_r!(a),
            0x78 => ld_r_r!(a, b),
            0x79 => ld_r_r!(a, c),
            0x7A => ld_r_r!(a, d),
            0x7B => ld_r_r!(a, e),
            0x7C => ld_r_r!(a, h),
            0x7D => ld_r_r!(a, l),
            0x7E => ld_r_hl!(a),
            0x7F => ld_r_r!(a, a),
            0x80 => add_r!(b),
            0x81 => add_r!(c),
            0x82 => add_r!(d),
            0x83 => add_r!(e),
            0x84 => add_r!(h),
            0x85 => add_r!(l),
            0x86 => {
                let value = bus.read(self.hl());
                self.add(value);
            }
            0x87 => add_r!(a),
            0x88 => self.adc(self.b),
            0x89 => self.adc(self.c),
            0x8A => self.adc(self.d),
            0x8B => self.adc(self.e),
            0x8C => self.adc(self.h),
            0x8D => self.adc(self.l),
            0x8E => {
                let value = bus.read(self.hl());
                self.adc(value);
            }
            0x8F => self.adc(self.a),
            0x90 => sub_r!(b),
            0x91 => sub_r!(c),
            0x92 => sub_r!(d),
            0x93 => sub_r!(e),
            0x94 => sub_r!(h),
            0x95 => sub_r!(l),
            0x96 => {
                let value = bus.read(self.hl());
                self.sub(value);
            }
            0x97 => sub_r!(a),
            0x98 => self.sbc(self.b),
            0x99 => self.sbc(self.c),
            0x9A => self.sbc(self.d),
            0x9B => self.sbc(self.e),
            0x9C => self.sbc(self.h),
            0x9D => self.sbc(self.l),
            0x9E => {
                let value = bus.read(self.hl());
                self.sbc(value);
            }
            0x9F => self.sbc(self.a),
            0xA0 => and_r!(b),
            0xA1 => and_r!(c),
            0xA2 => and_r!(d),
            0xA3 => and_r!(e),
            0xA4 => and_r!(h),
            0xA5 => and_r!(l),
            0xA6 => {
                let value = bus.read(self.hl());
                self.and(value);
            }
            0xA7 => and_r!(a),
            0xA8 => xor_r!(b),
            0xA9 => xor_r!(c),
            0xAA => xor_r!(d),
            0xAB => xor_r!(e),
            0xAC => xor_r!(h),
            0xAD => xor_r!(l),
            0xAE => {
                self.a ^= bus.read(self.hl());
                self.set_flag_z(self.a == 0);
                self.set_flag_n(false);
                self.set_flag_h(false);
                self.set_flag_c(false);
            }
            0xAF => xor_r!(a),
            0xB0 => or_r!(b),
            0xB1 => or_r!(c),
            0xB2 => or_r!(d),
            0xB3 => or_r!(e),
            0xB4 => or_r!(h),
            0xB5 => or_r!(l),
            0xB6 => {
                let value = bus.read(self.hl());
                self.or(value);
            }
            0xB7 => or_r!(a),
            0xB8 => cp_r!(b),
            0xB9 => cp_r!(c),
            0xBA => cp_r!(d),
            0xBB => cp_r!(e),
            0xBC => cp_r!(h),
            0xBD => cp_r!(l),
            0xBE => {
                let value = bus.read(self.hl());
                self.cp(value);
            }
            0xBF => cp_r!(a),
            0xC0 => {
                if !self.flag_z() {
                    self.pc = self.pop_at(bus, 8);
                    extra += 12;
                }
            }
            0xC1 => pop_rr!(set_bc),
            0xC2 => jp_cc!(self, !self.flag_z()),
            0xC3 => {
                let addr = self.fetch_word(bus);
                self.pc = addr;
            }
            0xC4 => call_cc!(self, !self.flag_z()),
            0xC5 => push_rr!(bc),
            0xC6 => {
                let value = self.fetch_bytes(bus);
                self.add(value);
            }
            0xC7 => rst!(0x0000),
            0xC8 => {
                if self.flag_z() {
                    self.pc = self.pop_at(bus, 8);
                    extra += 12;
                }
            }
            0xC9 => {
                self.pc = self.pop(bus);
            }
            0xCA => jp_cc!(self, self.flag_z()),
            0xCB => {
                let cb_opcode = self.fetch_bytes(bus);
                extra += self.step_cb(bus, cb_opcode);
            }
            0xCC => call_cc!(self, self.flag_z()),
            0xCD => {
                let addr = self.fetch_word(bus);
                self.push_at(bus, self.pc, 12);
                self.pc = addr;
            }
            0xCE => {
                let value = self.fetch_bytes(bus);
                self.adc(value);
            }
            0xCF => rst!(0x0008),
            0xD0 => {
                if !self.flag_c() {
                    self.pc = self.pop_at(bus, 8);
                    extra += 12;
                }
            }
            0xD1 => pop_rr!(set_de),
            0xD2 => jp_cc!(self, !self.flag_c()),
            0xD4 => call_cc!(self, !self.flag_c()),
            0xD5 => push_rr!(de),
            0xD6 => {
                let value = self.fetch_bytes(bus);
                self.sub(value);
            }
            0xD7 => rst!(0x0010),
            0xD8 => {
                if self.flag_c() {
                    self.pc = self.pop_at(bus, 8);
                    extra += 12;
                }
            }
            0xD9 => {
                self.pc = self.pop(bus);
                self.ime = true;
            }
            0xDA => jp_cc!(self, self.flag_c()),
            0xDC => call_cc!(self, self.flag_c()),
            0xDE => {
                let value = self.fetch_bytes(bus);
                self.sbc(value);
            }
            0xDF => rst!(0x0018),
            0xE0 => {
                let offset = self.fetch_bytes(bus) as u16;
                bus.write(0xFF00 | offset, self.a);
            }
            0xE1 => pop_rr!(set_hl),
            0xE2 => bus.write(0xFF00 | self.c as u16, self.a),
            0xE5 => push_rr!(hl),
            0xE6 => {
                let value = self.fetch_bytes(bus);
                self.and(value);
            }
            0xE7 => rst!(0x0020),
            0xE8 => {
                let off = self.fetch_bytes(bus) as i8;
                self.sp = self.add_sp_signed(off);
            }
            0xE9 => self.pc = self.hl(),
            0xEA => {
                let addr = self.fetch_word(bus);
                bus.write(addr, self.a);
            }
            0xEE => {
                self.a ^= self.fetch_bytes(bus);
                self.set_flag_z(self.a == 0);
                self.set_flag_n(false);
                self.set_flag_h(false);
                self.set_flag_c(false);
            }
            0xEF => rst!(0x0028),
            0xF0 => {
                let offset = self.fetch_bytes(bus) as u16;
                self.a = bus.read(0xFF00 | offset);
            }
            0xF1 => pop_rr!(set_af),
            0xF2 => self.a = bus.read(0xFF00 | self.c as u16),
            0xF3 => {
                self.ime = false;
                self.ime_pending = false;
            }
            0xF5 => push_rr!(af),
            0xF6 => {
                let value = self.fetch_bytes(bus);
                self.or(value);
            }
            0xF7 => rst!(0x0030),
            0xF8 => {
                let off = self.fetch_bytes(bus) as i8;
                let result = self.add_sp_signed(off);
                self.set_hl(result);
            }
            0xF9 => self.sp = self.hl(),
            0xFA => {
                let addr = self.fetch_word(bus);
                self.a = bus.read(addr);
            }
            0xFB => {
                self.ime_pending = true;
            }
            0xFE => {
                let value = self.fetch_bytes(bus);
                self.cp(value);
            }
            0xFF => rst!(0x0038),
            _ => panic!("Unimplemented opcode: {:02X}", opcode),
        }

        if enable_ime_after {
            self.ime = true;
            self.ime_pending = false;
        }

        CYCLE[opcode as usize] as u32 + extra
    }

    pub fn step_cb(&mut self, bus: &mut Bus, op: u8) -> u32 {
        let target = op & 0x07;
        let bit = (op >> 3) & 0x07;
        let value = self.read_r8(bus, target);

        match op >> 6 {
            0b00 => {
                let result = match bit {
                    0 => self.rlc(value),
                    1 => self.rrc(value),
                    2 => self.rl(value),
                    3 => self.rr(value),
                    4 => self.sla(value),
                    5 => self.sra(value),
                    6 => self.swap(value),
                    7 => self.srl(value),
                    _ => unreachable!(),
                };
                self.write_r8(bus, target, result);
            }
            0b01 => {
                self.set_flag_z(value & (1 << bit) == 0);
                self.set_flag_n(false);
                self.set_flag_h(true);
            }
            0b10 => self.write_r8(bus, target, value & !(1 << bit)), // RES
            0b11 => self.write_r8(bus, target, value | (1 << bit)),  // SET
            _ => unreachable!(),
        }

        if op & 0x07 == 6 {
            if op >> 6 == 0b01 { 12 } else { 16 }
        } else {
            8
        }
    }
}

// ALL TEST ARE AI MADE

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cartridge::Cartridge;

    /// Builds a CPU and a bus with `program` placed at 0x0100 (the CPU's start address).
    fn setup(program: &[u8]) -> (Cpu, Bus) {
        let mut rom = vec![0; 0x8000];
        rom[0x0100..0x0100 + program.len()].copy_from_slice(program);
        let bus = Bus::new(Cartridge::new(rom).unwrap());
        let cpu = Cpu::new();
        (cpu, bus)
    }

    // ---------- interrupts and HALT ----------

    #[test]
    fn vblank_interrupt_dispatch() {
        let (mut cpu, mut bus) = setup(&[]);

        bus.write(0xFFFF, 0x01); // IE: VBlank allowed
        bus.write(0xFF0F, 0x01); // IF: VBlank requested
        cpu.ime = true;
        let old_pc = cpu.pc;

        let cycles = cpu.step(&mut bus);

        assert_eq!(cycles, 20);
        assert_eq!(cpu.pc, 0x0040);
        assert!(!cpu.ime);
        assert_eq!(bus.read(0xFF0F) & 0x01, 0); // IF bit cleared
        assert_eq!(cpu.pop(&mut bus), old_pc); // return address on the stack
    }

    #[test]
    fn interrupt_priority_lowest_bit_wins() {
        let (mut cpu, mut bus) = setup(&[]);

        bus.write(0xFFFF, 0x1F);
        bus.write(0xFF0F, 0b0000_0110); // STAT (bit 1) and Timer (bit 2)
        cpu.ime = true;

        cpu.step(&mut bus);

        assert_eq!(cpu.pc, 0x0048); // STAT wins
        assert_eq!(bus.read(0xFF0F) & 0x1F, 0b0000_0100); // timer still pending
    }

    #[test]
    fn halt_waits_for_interrupt() {
        let (mut cpu, mut bus) = setup(&[0x76]); // HALT

        assert_eq!(cpu.step(&mut bus), 4); // executes HALT
        let pc_after_halt = cpu.pc;

        assert_eq!(cpu.step(&mut bus), 4); // idle, nothing pending
        assert_eq!(cpu.pc, pc_after_halt);
        assert!(cpu.halted);

        bus.write(0xFFFF, 0x01);
        bus.write(0xFF0F, 0x01);
        cpu.step(&mut bus); // wakes up (IME is off, so no dispatch)
        assert!(!cpu.halted);
    }

    #[test]
    fn ei_enables_ime_after_next_instruction() {
        let (mut cpu, mut bus) = setup(&[0xFB, 0x00, 0x00]); // EI, NOP, NOP

        cpu.step(&mut bus); // EI
        assert!(!cpu.ime);

        cpu.step(&mut bus); // NOP: IME turns on after it
        assert!(cpu.ime);
    }

    #[test]
    fn di_disables_ime() {
        let (mut cpu, mut bus) = setup(&[0xF3]); // DI
        cpu.ime = true;

        cpu.step(&mut bus);

        assert!(!cpu.ime);
    }

    // ---------- base cycle counts ----------

    #[test]
    fn cycle_counts_basic() {
        let (mut cpu, mut bus) = setup(&[
            0x00, // NOP: 4
            0x3E, 0x01, // LD A, d8: 8
            0xC5, // PUSH BC: 16
            0xC1, // POP BC: 12
            0xCD, 0x00, 0x02, // CALL a16: 24
        ]);

        assert_eq!(cpu.step(&mut bus), 4);
        assert_eq!(cpu.step(&mut bus), 8);
        assert_eq!(cpu.step(&mut bus), 16);
        assert_eq!(cpu.step(&mut bus), 12);
        assert_eq!(cpu.step(&mut bus), 24);
        assert_eq!(cpu.pc, 0x0200);
    }

    #[test]
    fn cycle_count_inc_hl_memory() {
        let (mut cpu, mut bus) = setup(&[0x34]); // INC (HL): 12
        cpu.set_hl(0xC000);

        assert_eq!(cpu.step(&mut bus), 12);
    }

    // ---------- conditional branches ----------

    #[test]
    fn jr_unconditional_cycles() {
        let (mut cpu, mut bus) = setup(&[0x18, 0x00]); // JR +0: 12

        assert_eq!(cpu.step(&mut bus), 12);
    }

    #[test]
    fn jr_nz_cycles() {
        let (mut cpu, mut bus) = setup(&[0x20, 0x00]); // JR NZ, +0
        cpu.set_flag_z(true);
        assert_eq!(cpu.step(&mut bus), 8); // not taken

        let (mut cpu, mut bus) = setup(&[0x20, 0x00]);
        cpu.set_flag_z(false);
        assert_eq!(cpu.step(&mut bus), 12); // taken
    }

    #[test]
    fn jr_c_cycles() {
        // 0x38 is JR C: catches the inverted condition bug
        let (mut cpu, mut bus) = setup(&[0x38, 0x00]);
        cpu.set_flag_c(true);
        assert_eq!(cpu.step(&mut bus), 12); // taken

        let (mut cpu, mut bus) = setup(&[0x38, 0x00]);
        cpu.set_flag_c(false);
        assert_eq!(cpu.step(&mut bus), 8); // not taken
    }

    #[test]
    fn jr_moves_pc_by_signed_offset() {
        let (mut cpu, mut bus) = setup(&[0x18, 0xFE]); // JR -2: jumps to itself

        cpu.step(&mut bus);

        assert_eq!(cpu.pc, 0x0100);
    }

    #[test]
    fn jp_nz_cycles() {
        let (mut cpu, mut bus) = setup(&[0xC2, 0x00, 0x02]); // JP NZ, 0x0200
        cpu.set_flag_z(true);
        assert_eq!(cpu.step(&mut bus), 12); // not taken
        assert_eq!(cpu.pc, 0x0103); // operand still consumed

        let (mut cpu, mut bus) = setup(&[0xC2, 0x00, 0x02]);
        cpu.set_flag_z(false);
        assert_eq!(cpu.step(&mut bus), 16); // taken
        assert_eq!(cpu.pc, 0x0200);
    }

    #[test]
    fn call_nz_cycles() {
        let (mut cpu, mut bus) = setup(&[0xC4, 0x00, 0x02]); // CALL NZ, 0x0200
        cpu.set_flag_z(true);
        assert_eq!(cpu.step(&mut bus), 12); // not taken
        assert_eq!(cpu.pc, 0x0103);
        assert_eq!(cpu.sp, 0xFFFE); // nothing pushed

        let (mut cpu, mut bus) = setup(&[0xC4, 0x00, 0x02]);
        cpu.set_flag_z(false);
        assert_eq!(cpu.step(&mut bus), 24); // taken
        assert_eq!(cpu.pc, 0x0200);
        assert_eq!(cpu.pop(&mut bus), 0x0103); // return address
    }

    #[test]
    fn ret_nz_cycles() {
        let (mut cpu, mut bus) = setup(&[0xC0]); // RET NZ
        cpu.set_flag_z(true);
        assert_eq!(cpu.step(&mut bus), 8); // not taken
        assert_eq!(cpu.pc, 0x0101);

        let (mut cpu, mut bus) = setup(&[0xC0]);
        cpu.set_flag_z(false);
        assert_eq!(cpu.step(&mut bus), 20); // taken
    }

    #[test]
    fn call_then_ret_round_trip() {
        let mut program = vec![0u8; 0x101];
        program[0x000] = 0xCD; // CALL 0x0200 at 0x0100
        program[0x001] = 0x00;
        program[0x002] = 0x02;
        program[0x100] = 0xC9; // RET at 0x0200
        let (mut cpu, mut bus) = setup(&program);

        assert_eq!(cpu.step(&mut bus), 24);
        assert_eq!(cpu.pc, 0x0200);
        assert_eq!(cpu.step(&mut bus), 16);
        assert_eq!(cpu.pc, 0x0103);
        assert_eq!(cpu.sp, 0xFFFE);
    }

    // ---------- CB-prefixed instructions ----------

    #[test]
    fn cb_register_cycles() {
        let (mut cpu, mut bus) = setup(&[0xCB, 0x00]); // RLC B: 8

        assert_eq!(cpu.step(&mut bus), 8);
    }

    #[test]
    fn cb_hl_cycles() {
        let (mut cpu, mut bus) = setup(&[0xCB, 0x06]); // RLC (HL): 16
        cpu.set_hl(0xC000);
        assert_eq!(cpu.step(&mut bus), 16);

        let (mut cpu, mut bus) = setup(&[0xCB, 0x46]); // BIT 0, (HL): 12
        cpu.set_hl(0xC000);
        assert_eq!(cpu.step(&mut bus), 12);
    }

    #[test]
    fn cb_bit_sets_flags_without_writing() {
        let (mut cpu, mut bus) = setup(&[0xCB, 0x7C]); // BIT 7, H
        cpu.h = 0x80;
        cpu.set_flag_c(true);

        cpu.step(&mut bus);

        assert!(!cpu.flag_z()); // bit 7 is set
        assert!(!cpu.flag_n());
        assert!(cpu.flag_h());
        assert!(cpu.flag_c()); // carry untouched
        assert_eq!(cpu.h, 0x80); // register unchanged
    }

    // ---------- flag helpers ----------

    #[test]
    fn daa_after_addition() {
        let (mut cpu, mut bus) = setup(&[0x27]); // DAA
        cpu.a = 0x3C; // 0x15 + 0x27 in binary
        cpu.set_flag_n(false);
        cpu.set_flag_h(false);
        cpu.set_flag_c(false);

        cpu.step(&mut bus);

        assert_eq!(cpu.a, 0x42);
        assert!(!cpu.flag_c());
    }

    #[test]
    fn sbc_uses_carry_in() {
        let (mut cpu, mut bus) = setup(&[0xDE, 0xFF]); // SBC A, 0xFF
        cpu.a = 0x00;
        cpu.set_flag_c(true);

        cpu.step(&mut bus);

        assert_eq!(cpu.a, 0x00); // 0 - 0xFF - 1 wraps to 0
        assert!(cpu.flag_z());
        assert!(cpu.flag_c());
    }

    #[test]
    fn inc_dec_rp_all_corrupt_oam_in_mode2() {
        // (opcode, name)
        let ops: [(u8, &str); 8] = [
            (0x03, "INC BC"),
            (0x0B, "DEC BC"),
            (0x13, "INC DE"),
            (0x1B, "DEC DE"),
            (0x23, "INC HL"),
            (0x2B, "DEC HL"),
            (0x33, "INC SP"),
            (0x3B, "DEC SP"),
        ];

        for (op, name) in ops {
            let (mut cpu, mut bus) = setup(&[op]);

            // distinct bytes so every row differs
            for i in 0..0xA0 {
                bus.ppu.oam[i] = (i as u8).wrapping_mul(7).wrapping_add(3);
            }
            bus.ppu.tick(40); // somewhere in the middle of mode 2 on line 0
            let before = bus.ppu.oam;

            cpu.set_bc(0xFE80);
            cpu.set_de(0xFE80);
            cpu.set_hl(0xFE80);
            cpu.sp = 0xFE80;

            cpu.step(&mut bus);

            assert_ne!(bus.ppu.oam, before, "{name} did not corrupt OAM");
        }
    }
}
