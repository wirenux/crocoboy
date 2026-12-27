use crate::bus::Bus;
use crate::state::Reader;

const FLAG_Z: u8 = 1 << 7;
const FLAG_N: u8 = 1 << 6;
const FLAG_H: u8 = 1 << 5;
const FLAG_C: u8 = 1 << 4;

#[derive(Clone, Debug)]
pub struct Cpu {
    pub(crate) a: u8,
    pub(crate) f: u8,
    pub(crate) b: u8,
    pub(crate) c: u8,
    pub(crate) d: u8,
    pub(crate) e: u8,
    pub(crate) h: u8,
    pub(crate) l: u8,
    pub(crate) pc: u16,
    pub(crate) sp: u16,
    pub(crate) ime: bool,
    pub(crate) ime_pending: bool,
    pub(crate) halted: bool,
}

impl Cpu {
    pub fn new() -> Cpu {
        Cpu {
            a: 0x01,
            b: 0x00,
            c: 0x13,
            d: 0x00,
            e: 0xD8,
            f: 0xB0,
            h: 0x01,
            l: 0x4D,
            pc: 0x0100,
            sp: 0xFFFE,
            ime: false,
            ime_pending: false,
            halted: false,
        }
    }

    pub fn af(&self) -> u16 {
        ((self.a as u16) << 8) | ((self.f & 0xF0) as u16)
    }

    pub fn set_af(&mut self, val: u16) {
        self.a = (val >> 8) as u8;
        self.f = (val & 0x00F0) as u8;
    }

    pub fn bc(&self) -> u16 {
        ((self.b as u16) << 8) | (self.c as u16)
    }

    pub fn set_bc(&mut self, val: u16) {
        self.b = (val >> 8) as u8;
        self.c = val as u8;
    }

    pub fn de(&self) -> u16 {
        ((self.d as u16) << 8) | (self.e as u16)
    }

    pub fn set_de(&mut self, val: u16) {
        self.d = (val >> 8) as u8;
        self.e = val as u8;
    }

    pub fn hl(&self) -> u16 {
        ((self.h as u16) << 8) | (self.l as u16)
    }

    pub fn set_hl(&mut self, val: u16) {
        self.h = (val >> 8) as u8;
        self.l = val as u8;
    }

    pub fn flag_z(&self) -> bool {
        (self.f & FLAG_Z) != 0
    }

    pub fn set_flag_z(&mut self, set: bool) {
        if set {
            self.f |= FLAG_Z;
        } else {
            self.f &= !FLAG_Z;
        }
    }

    pub fn flag_n(&self) -> bool {
        (self.f & FLAG_N) != 0
    }

    pub fn set_flag_n(&mut self, set: bool) {
        if set {
            self.f |= FLAG_N;
        } else {
            self.f &= !FLAG_N;
        }
    }

    pub fn flag_h(&self) -> bool {
        (self.f & FLAG_H) != 0
    }

    pub fn set_flag_h(&mut self, set: bool) {
        if set {
            self.f |= FLAG_H;
        } else {
            self.f &= !FLAG_H;
        }
    }

    pub fn flag_c(&self) -> bool {
        (self.f & FLAG_C) != 0
    }

    pub fn set_flag_c(&mut self, set: bool) {
        if set {
            self.f |= FLAG_C;
        } else {
            self.f &= !FLAG_C;
        }
    }

    pub fn fetch_bytes(&mut self, bus: &mut Bus) -> u8 {
        let byte = bus.read(self.pc);
        self.pc = self.pc.wrapping_add(1);
        byte
    }

    pub fn fetch_word(&mut self, bus: &mut Bus) -> u16 {
        let lo = self.fetch_bytes(bus) as u16;
        let hi = self.fetch_bytes(bus) as u16;

        (hi << 8) | lo
    }

    pub fn push(&mut self, bus: &mut Bus, val: u16) {
        self.push_at(bus, val, 4);
    }

    pub fn push_at(&mut self, bus: &mut Bus, val: u16, base: u32) {
        bus.notify_oam_inc_dec_at(self.sp, base);
        self.sp = self.sp.wrapping_sub(1);

        // high byte write
        bus.notify_oam_access_at(self.sp, true, base + 4);
        bus.write(self.sp, (val >> 8) as u8);
        self.sp = self.sp.wrapping_sub(1);

        // low byte write
        bus.notify_oam_access_at(self.sp, true, base + 8);
        bus.write(self.sp, val as u8);
    }

    pub fn pop(&mut self, bus: &mut Bus) -> u16 {
        self.pop_at(bus, 4)
    }

    pub fn pop_at(&mut self, bus: &mut Bus, base: u32) -> u16 {
        let addr_lo = self.sp;
        bus.notify_oam_read_inc_at(addr_lo, base);
        let lo = bus.read(addr_lo) as u16;
        self.sp = self.sp.wrapping_add(1);

        let addr_hi = self.sp;
        bus.notify_oam_access_at(addr_hi, false, base + 4);
        let hi = bus.read(addr_hi) as u16;
        self.sp = self.sp.wrapping_add(1);

        (hi << 8) | lo
    }

    pub fn cp(&mut self, value: u8) {
        let a = self.a;
        self.set_flag_z(a == value);
        self.set_flag_n(true);
        self.set_flag_h((a & 0x0F) < (value & 0x0F));
        self.set_flag_c(a < value);
    }

    pub fn and(&mut self, value: u8) {
        self.a &= value;
        self.set_flag_z(self.a == 0);
        self.set_flag_n(false);
        self.set_flag_h(true);
        self.set_flag_c(false);
    }

    pub fn add(&mut self, value: u8) {
        let a = self.a;
        let (result, carry) = a.overflowing_add(value);
        self.set_flag_z(result == 0);
        self.set_flag_n(false);
        self.set_flag_h((a & 0x0F) + (value & 0x0F) > 0x0F);
        self.set_flag_c(carry);
        self.a = result;
    }

    pub fn adc(&mut self, value: u8) {
        let a = self.a;
        let c = self.flag_c() as u8;
        let result = a.wrapping_add(value).wrapping_add(c);
        self.set_flag_z(result == 0);
        self.set_flag_n(false);
        self.set_flag_h((a & 0x0F) + (value & 0x0F) + c > 0x0F);
        self.set_flag_c(a as u16 + value as u16 + c as u16 > 0xFF);
        self.a = result;
    }

    pub fn sub(&mut self, value: u8) {
        self.cp(value);
        self.a = self.a.wrapping_sub(value);
    }

    pub fn read_r8(&mut self, bus: &mut Bus, idx: u8) -> u8 {
        match idx {
            0 => self.b,
            1 => self.c,
            2 => self.d,
            3 => self.e,
            4 => self.h,
            5 => self.l,
            6 => bus.read(self.hl()),
            7 => self.a,
            _ => unreachable!(),
        }
    }

    pub fn write_r8(&mut self, bus: &mut Bus, idx: u8, value: u8) {
        match idx {
            0 => self.b = value,
            1 => self.c = value,
            2 => self.d = value,
            3 => self.e = value,
            4 => self.h = value,
            5 => self.l = value,
            6 => bus.write(self.hl(), value),
            7 => self.a = value,
            _ => unreachable!(),
        }
    }

    pub fn shift_flags(&mut self, result: u8, carry: bool) -> u8 {
        self.set_flag_z(result == 0);
        self.set_flag_n(false);
        self.set_flag_h(false);
        self.set_flag_c(carry);
        result
    }

    pub fn rlc(&mut self, v: u8) -> u8 {
        self.shift_flags(v.rotate_left(1), v & 0x80 != 0)
    }

    pub fn rrc(&mut self, v: u8) -> u8 {
        self.shift_flags(v.rotate_right(1), v & 0x01 != 0)
    }

    pub fn rl(&mut self, v: u8) -> u8 {
        let r = (v << 1) | self.flag_c() as u8;
        self.shift_flags(r, v & 0x80 != 0)
    }

    pub fn rr(&mut self, v: u8) -> u8 {
        let r = (v >> 1) | ((self.flag_c() as u8) << 7);
        self.shift_flags(r, v & 0x01 != 0)
    }

    pub fn sla(&mut self, v: u8) -> u8 {
        self.shift_flags(v << 1, v & 0x80 != 0)
    }

    pub fn sra(&mut self, v: u8) -> u8 {
        self.shift_flags((v >> 1) | (v & 0x80), v & 0x01 != 0)
    }

    pub fn swap(&mut self, v: u8) -> u8 {
        self.shift_flags(v.rotate_left(4), false)
    }

    pub fn srl(&mut self, v: u8) -> u8 {
        self.shift_flags(v >> 1, v & 0x01 != 0)
    }

    pub fn or(&mut self, value: u8) {
        self.a |= value;
        self.set_flag_z(self.a == 0);
        self.set_flag_n(false);
        self.set_flag_h(false);
        self.set_flag_c(false);
    }

    pub fn inc8(&mut self, v: u8) -> u8 {
        let result = v.wrapping_add(1);
        self.set_flag_z(result == 0);
        self.set_flag_n(false);
        self.set_flag_h(v & 0x0F == 0x0F);
        result
    }

    pub fn dec8(&mut self, v: u8) -> u8 {
        let result = v.wrapping_sub(1);
        self.set_flag_z(result == 0);
        self.set_flag_n(true);
        self.set_flag_h(v & 0x0F == 0x00);
        result
    }

    pub fn add_hl(&mut self, value: u16) {
        let hl = self.hl();
        let result = hl.wrapping_add(value);
        self.set_flag_n(false);
        self.set_flag_h((hl & 0x0FFF) + (value & 0x0FFF) > 0x0FFF);
        self.set_flag_c((hl as u32 + value as u32) > 0xFFFF);
        self.set_hl(result);
    }

    pub fn add_sp_signed(&mut self, off: i8) -> u16 {
        let sp = self.sp;
        let off_u = off as u8 as u16;
        self.set_flag_z(false);
        self.set_flag_n(false);
        self.set_flag_h((sp & 0x000F) + (off_u & 0x000F) > 0x000F);
        self.set_flag_c((sp & 0x00FF) + (off_u & 0x00FF) > 0x00FF);
        sp.wrapping_add_signed(off as i16)
    }

    pub fn sbc(&mut self, value: u8) {
        let a = self.a;
        let c = self.flag_c() as u8;
        let result = a.wrapping_sub(value).wrapping_sub(c);
        self.set_flag_z(result == 0);
        self.set_flag_n(true);
        self.set_flag_h((a & 0x0F) < (value & 0x0F) + c);
        self.set_flag_c((a as u16) < value as u16 + c as u16);
        self.a = result;
    }

    pub fn save_state(&self, out: &mut Vec<u8>) {
        out.extend_from_slice(&[
            self.a, self.f, self.b, self.c, self.d, self.e, self.h, self.l,
        ]);
        out.extend_from_slice(&self.pc.to_le_bytes());
        out.extend_from_slice(&self.sp.to_le_bytes());
        out.extend_from_slice(&[self.ime as u8, self.ime_pending as u8, self.halted as u8]);
    }

    pub fn load_state(&mut self, r: &mut Reader) {
        self.a = r.u8();
        self.f = r.u8();
        self.b = r.u8();
        self.c = r.u8();
        self.d = r.u8();
        self.e = r.u8();
        self.h = r.u8();
        self.l = r.u8();
        self.pc = r.u16();
        self.sp = r.u16();
        self.ime = r.bool();
        self.ime_pending = r.bool();
        self.halted = r.bool();
    }

    pub fn set_pc(&mut self, addr: u16) {
        self.pc = addr;
    }

    pub fn pc(&self) -> u16 {
        self.pc
    }
}

impl Default for Cpu {
    fn default() -> Self {
        Self::new()
    }
}
