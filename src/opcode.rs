use crate::{bus::Bus, cpu::Cpu};

impl Cpu {
    pub fn step(&mut self, bus: &mut Bus) {
        macro_rules! ld_r_r {
            ($dst:ident, $src:ident) => {{
                self.$dst = self.$src;
                // TODO: add cycle here too
            }};
        }

        macro_rules! ld_r_d8 {
            ($dst:ident) => {{
                self.$dst = self.fetch_bytes(bus);
                // TODO: add cycle here too
            }};
        }

        macro_rules! ld_rr_d16 {
            (sp) => {{
                self.sp = self.fetch_word(bus);
                // TODO: add cycle here too
            }};
            ($setter:ident) => {{
                let value = self.fetch_word(bus);
                self.$setter(value);
                // TODO: add cycle here too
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
                // TODO: add cycle here too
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
                // TODO: add cycle here too
            }};
        }

        macro_rules! inc_rr {
            ($getter:ident, $setter:ident) => {{
                let value = self.$getter().wrapping_add(1);
                self.$setter(value);
                // TODO: add cycle here too (8 cycles / 2 M-cycles)
            }};
        }

        macro_rules! dec_rr {
            ($getter:ident, $setter:ident) => {{
                let value = self.$getter().wrapping_sub(1);
                self.$setter(value);
                // TODO: add cycle here too
            }};
        }

        macro_rules! jr_cc {
            ($self:ident, $cond:expr) => {{
                let off = $self.fetch_bytes(bus) as i8 as i16;
                if $cond {
                    $self.pc = $self.pc.wrapping_add_signed(off);
                }
                // TODO: add cycle here too
            }};
        }

        macro_rules! rst {
            ($addr:literal) => {{
                self.push(bus, self.pc);
                self.pc = $addr;
                // TODO: add cycle here too
            }};
        }

        macro_rules! push_rr {
            ($getter:ident) => {{
                let value = self.$getter();
                self.push(bus, value);
                // TODO: add cycle here too (16 cycles / 4 M-cycles)
            }};
        }

        macro_rules! pop_rr {
            ($setter:ident) => {{
                let value = self.pop(bus);
                self.$setter(value);
                // TODO: add cycle here too (12 cycles / 3 M-cycles)
            }};
        }

        macro_rules! or_r {
            ($src:ident) => {{
                self.a |= self.$src;
                self.set_flag_z(self.a == 0);
                self.set_flag_n(false);
                self.set_flag_h(false);
                self.set_flag_c(false);
                // TODO: add cycle here too (12 cycles / 3 M-cycles)
            }};
        }

        macro_rules! cp_r {
            ($src:ident) => {{
                self.cp(self.$src);
                // TODO: add cycle here too (12 cycles / 3 M-cycles)
            }};
        }

        macro_rules! and_r {
            ($src:ident) => {{
                self.and(self.$src);
                // TODO: add cycle here too (12 cycles / 3 M-cycles)
            }};
        }

        macro_rules! call_cc {
            ($self:ident, $cond:expr) => {{
                let addr = $self.fetch_word(bus);
                if $cond {
                    $self.push(bus, $self.pc);
                    $self.pc = addr;
                    // TODO: add cycle here too
                }
                // TODO: add cycle here too
            }};
        }

        let opcode = self.fetch_bytes(bus);
        // eprintln!("Next opcode: {:02X}", opcode);

        let enable_ime_after = self.ime_pending;

        match opcode {
            // TODO: add cycle to every opcode
            0x00 => {}
            0x01 => ld_rr_d16!(set_bc),
            0x03 => inc_rr!(bc, set_bc),
            0x06 => ld_r_d8!(b),
            0x0B => dec_rr!(bc, set_bc),
            0x0D => dec_r!(c),
            0x0E => ld_r_d8!(c),
            0x11 => ld_rr_d16!(set_de),
            0x12 => {
                bus.write(self.de(), self.a);
            }
            0x13 => inc_rr!(de, set_de),
            0x14 => inc_r!(d),
            0x18 => jr_cc!(self, true),
            0x1B => dec_rr!(de, set_de),
            0x1C => inc_r!(e),
            0x20 => jr_cc!(self, !self.flag_z()),
            0x21 => ld_rr_d16!(set_hl),
            0x23 => inc_rr!(hl, set_hl),
            0x28 => jr_cc!(self, self.flag_z()),
            0x2A => {
                self.a = bus.read(self.hl());
                self.set_hl(self.hl().wrapping_add(1));
            }
            0x2B => dec_rr!(hl, set_hl),
            0x30 => jr_cc!(self, !self.flag_c()),
            0x31 => ld_rr_d16!(sp),
            0x33 => self.sp = self.sp.wrapping_add(1),
            0x38 => jr_cc!(self, !self.flag_c()),
            0x3B => self.sp = self.sp.wrapping_sub(1),
            0x3E => ld_r_d8!(a),
            0x47 => ld_r_r!(b, a),
            0x78 => ld_r_r!(a, b),
            0x79 => ld_r_r!(a, c),
            0x7A => ld_r_r!(a, d),
            0x7B => ld_r_r!(a, e),
            0x7C => ld_r_r!(a, h),
            0x7D => ld_r_r!(a, l),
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
            0xB0 => or_r!(b),
            0xB1 => or_r!(c),
            0xB2 => or_r!(d),
            0xB3 => or_r!(e),
            0xB4 => or_r!(h),
            0xB5 => or_r!(l),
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
                    self.pc = self.pop(bus);
                }
            }
            0xC1 => pop_rr!(set_bc),
            0xC3 => {
                let addr = self.fetch_word(bus);
                self.pc = addr;
            }
            0xC4 => call_cc!(self, !self.flag_z()),
            0xC5 => push_rr!(bc),
            0xC8 => {
                if self.flag_z() {
                    self.pc = self.pop(bus);
                }
            }
            0xC9 => {
                self.pc = self.pop(bus);
            }
            0xCC => call_cc!(self, self.flag_z()),
            0xCD => {
                let addr = self.fetch_word(bus);
                self.push(bus, self.pc);
                self.pc = addr;
            }
            0xD0 => {
                if !self.flag_c() {
                    self.pc = self.pop(bus);
                }
            }
            0xD1 => pop_rr!(set_de),
            0xD4 => call_cc!(self, !self.flag_c()),
            0xD5 => push_rr!(de),
            0xD8 => {
                if self.flag_c() {
                    self.pc = self.pop(bus);
                }
            }
            0xD9 => {
                self.pc = self.pop(bus);
                self.ime = true;
            }
            0xDC => call_cc!(self, self.flag_c()),
            0xE0 => {
                let offset = self.fetch_bytes(bus) as u16;
                bus.write(0xFF00 | offset, self.a);
            }
            0xE1 => pop_rr!(set_hl),
            0xE5 => push_rr!(hl),
            0xE6 => {
                let value = self.fetch_bytes(bus);
                self.and(value);
            }
            0xEA => {
                let addr = self.fetch_word(bus);
                bus.write(addr, self.a);
            }
            0xF0 => {
                let offset = self.fetch_bytes(bus) as u16;
                self.a = bus.read(0xFF00 | offset);
            }
            0xF1 => pop_rr!(set_af),
            0xF3 => {
                self.ime = false;
                self.ime_pending = false;
            }
            0xF5 => push_rr!(af),
            0xFA => {
                let addr = self.fetch_word(bus);
                self.a = bus.read(addr);
            }
            0xFB => {
                self.ime = true;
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
    }
}
