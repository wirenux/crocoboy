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

        let opcode = self.fetch_bytes(bus);
        // eprintln!("Next opcode: {:02X}", opcode);

        let enable_ime_after = self.ime_pending;

        match opcode {
            // TODO: add cycle to every opcode
            0x00 => {}
            0x0D => dec_r!(c),
            0x0E => ld_r_d8!(c),
            0x11 => {
                let value = self.fetch_word(bus);
                self.set_de(value);
            }
            0x12 => {
                bus.write(self.de(), self.a);
            }
            0x14 => inc_r!(d),
            0x1C => inc_r!(e),
            0x20 => jr_cc!(self, !self.flag_z()),
            0x21 => {
                let value = self.fetch_word(bus);
                self.set_hl(value);
            }
            0x2A => {
                self.a = bus.read(self.hl());
                self.set_hl(self.hl().wrapping_add(1));
            }
            0x31 => ld_rr_d16!(sp),
            0x3E => ld_r_d8!(a),
            0x47 => ld_r_r!(b, a),
            0x78 => ld_r_r!(a, b),
            0xC3 => {
                let addr = self.fetch_word(bus);
                self.pc = addr;
            }
            0xE0 => {
                let offset = self.fetch_bytes(bus) as u16;
                bus.write(0xFF00 | offset, self.a);
            }
            0xEA => {
                let addr = self.fetch_word(bus);
                bus.write(addr, self.a);
            }
            0xF0 => {
                let offset = self.fetch_bytes(bus) as u16;
                self.a = bus.read(0xFF00 | offset);
            }
            0xF3 => {
                self.ime = false;
                self.ime_pending = false;
            }
            0xFB => {
                self.ime = true;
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
