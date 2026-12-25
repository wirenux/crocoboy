use crate::apu::Apu;
use crate::cartridge::Cartridge;
use crate::joypad::Joypad;
use crate::ppu::Ppu;
use crate::state::Reader;

#[derive(Clone, Debug)]
pub struct Bus {
    pub cartridge: Cartridge,
    eram: Vec<u8>,      // 0xA000..=0xBFFF (cartridge RAM)
    wram: [u8; 0x2000], // 0xC000..=0xDFFF
    io: [u8; 0x80],     // 0xFF00..=0xFF7F
    hram: [u8; 0x7F],   // 0xFF80..=0xFFFE
    ie: u8,             // 0xFFFF
    sb: u8,
    sc: u8,
    pub ppu: Ppu,
    pub joypad: Joypad,
    pub apu: Apu,
    rom_bank: u16,
    ram_bank: u8,
    bank2: u8,
    mode: u8,
    ram_enabled: bool,
    div_counter: u16,
    ticked: u32,
    accesses: u32,
    mbc2: bool,
    mbc3: bool,
    rtc: [u8; 5],
    rtc_latched: [u8; 5],
    rtc_latch: u8,
    rtc_cycles: u32,
    mbc5: bool,
    serial_out: Option<u8>,
    serial_waiting: bool,
}

impl Bus {
    pub fn new(cartridge: Cartridge) -> Self {
        let mbc2 = matches!(cartridge.cartridge_type(), 0x05 | 0x06);
        let mbc3 = matches!(cartridge.cartridge_type(), 0x0F..=0x13);
        let mbc5 = matches!(cartridge.cartridge_type(), 0x19..=0x1E);

        let ram_size = if mbc5 {
            match cartridge.rom[0x149] {
                0x03 => 0x8000,
                0x04 => 0x20000,
                0x05 => 0x10000,
                _ => 0x2000,
            }
        } else if mbc3 {
            0x8000
        } else {
            0x2000
        };

        Self {
            cartridge,
            eram: vec![0; ram_size],
            wram: [0; 0x2000],
            io: [0; 0x80],
            hram: [0; 0x7F],
            ie: 0,
            sb: 0x00,
            sc: 0x7E,
            ppu: Ppu::new(),
            joypad: Joypad::new(),
            apu: Apu::new(),
            rom_bank: 1,
            ram_bank: 0,
            bank2: 0,
            mode: 0,
            ram_enabled: false,
            div_counter: 0,
            ticked: 0,
            accesses: 0,
            mbc2,
            mbc3,
            rtc: [0; 5],
            rtc_latched: [0; 5],
            rtc_latch: 0xFF,
            rtc_cycles: 0,
            mbc5,
            serial_out: None,
            serial_waiting: false,
        }
    }

    fn read_raw(&mut self, address: u16) -> u8 {
        match address {
            0x0000..=0x3FFF if self.mbc2 => self.rom_bytes(address as usize),
            0x0000..=0x3FFF if self.mbc3 || self.mbc5 => self.rom_bytes(address as usize),
            0x0000..=0x3FFF => {
                let bank = if self.mode == 1 {
                    (self.bank2 as usize) << 5
                } else {
                    0
                };
                self.rom_bytes(bank * 0x4000 + address as usize)
            }
            0x4000..=0x7FFF if self.mbc2 => {
                self.rom_bytes(self.rom_bank as usize * 0x4000 + (address as usize - 0x4000))
            }
            0x4000..=0x7FFF if self.mbc3 || self.mbc5 => {
                self.rom_bytes(self.rom_bank as usize * 0x4000 + (address as usize - 0x4000))
            }

            0x4000..=0x7FFF => {
                let bank = ((self.bank2 as usize) << 5) | self.rom_bank as usize;
                self.rom_bytes(bank * 0x4000 + (address as usize - 0x4000))
            }
            0x8000..=0x9FFF => self.ppu.vram[(address - 0x8000) as usize],
            0xA000..=0xBFFF if self.mbc5 => {
                if self.ram_enabled {
                    self.eram[self.mbc5_ram_offset(address)]
                } else {
                    0xFF
                }
            }
            0xA000..=0xBFFF if self.mbc2 => {
                if self.ram_enabled {
                    0xF0 | (self.eram[(address & 0x1FF) as usize] & 0x0F)
                } else {
                    0xFF
                }
            }
            0xA000..=0xBFFF if self.mbc3 => {
                if !self.ram_enabled {
                    0xFF
                } else {
                    match self.ram_bank {
                        0..=3 => {
                            self.eram[self.ram_bank as usize * 0x2000 + (address as usize - 0xA000)]
                        }
                        0x08..=0x0C => self.rtc_latched[(self.ram_bank - 8) as usize],
                        _ => 0xFF,
                    }
                }
            }
            0xA000..=0xBFFF => self.eram[(address - 0xA000) as usize],
            0xC000..=0xDFFF => self.wram[(address - 0xC000) as usize],
            0xE000..=0xFDFF => self.wram[(address - 0xE000) as usize],
            0xFE00..=0xFE9F => {
                if matches!(self.ppu.mode(), 2 | 3) {
                    0xFF
                } else {
                    self.ppu.oam[(address - 0xFE00) as usize]
                }
            }
            0xFEA0..=0xFEFF => 0xFF, // unusable
            0xFF00 => self.joypad.read(),
            0xFF01 => self.sb,
            0xFF02 => self.sc,
            0xFF04 => (self.div_counter >> 8) as u8,
            0xFF0F => self.io[0x0F] | 0xE0, // IF: upper 3 bits read as 1
            0xFF10..=0xFF3F => self.apu.read(address),
            0xFF40 => self.ppu.lcdc,
            0xFF41 => self.ppu.read_stat(),
            0xFF42 => self.ppu.scy,
            0xFF43 => self.ppu.scx,
            0xFF44 => self.ppu.ly(),
            0xFF45 => self.ppu.lyc,
            0xFF46 => self.io[0x46],
            0xFF47 => self.ppu.bgp,
            0xFF48 => self.ppu.obp0,
            0xFF49 => self.ppu.obp1,
            0xFF4A => self.ppu.wy,
            0xFF4B => self.ppu.wx,
            0xFF03..=0xFF7F => self.io[(address - 0xFF00) as usize],
            0xFF80..=0xFFFE => self.hram[(address - 0xFF80) as usize],
            0xFFFF => self.ie,
        }
    }

    pub fn read(&mut self, address: u16) -> u8 {
        self.sync_access();
        self.read_raw(address)
    }

    fn write_raw(&mut self, address: u16, value: u8) {
        match address {
            0x0000..=0x3FFF if self.mbc2 => {
                if address & 0x0100 == 0 {
                    self.ram_enabled = value & 0x0F == 0x0A;
                } else {
                    let v = value & 0x0F;
                    self.rom_bank = u16::from(if v == 0 { 1 } else { v });
                }
            }

            0x2000..=0x2FFF if self.mbc5 => {
                self.rom_bank = (self.rom_bank & 0x100) | u16::from(value);
            }
            0x3000..=0x3FFF if self.mbc5 => {
                self.rom_bank = (self.rom_bank & 0x0FF) | (u16::from(value & 1) << 8);
            }
            0x4000..=0x5FFF if self.mbc5 => {
                let rumble = matches!(self.cartridge.cartridge_type(), 0x1C..=0x1E);
                self.ram_bank = value & if rumble { 0x07 } else { 0x0F };
            }
            0x6000..=0x7FFF if self.mbc5 => {}
            0xA000..=0xBFFF if self.mbc5 => {
                if self.ram_enabled {
                    let i = self.mbc5_ram_offset(address);
                    self.eram[i] = value;
                }
            }

            0x0000..=0x1FFF if self.mbc3 => self.ram_enabled = value & 0x0F == 0x0A,
            0x0000..=0x1FFF => self.ram_enabled = value & 0x0F == 0x0A,
            0x2000..=0x3FFF if self.mbc3 => {
                let v = value & 0x7F;
                self.rom_bank = u16::from(if v == 0 { 1 } else { v });
            }
            0x2000..=0x3FFF => {
                let v = value & 0x1F;
                self.rom_bank = if v == 0 { 1 } else { v.into() }; // bank 0 maps to 1
            }
            0x4000..=0x7FFF if self.mbc2 => {}
            0x4000..=0x5FFF if self.mbc3 => self.ram_bank = value & 0x0F,
            0x4000..=0x5FFF => self.bank2 = value & 0x03,
            0x6000..=0x7FFF if self.mbc3 => {
                if self.rtc_latch == 0x00 && value == 0x01 {
                    self.rtc_latched = self.rtc;
                }
                self.rtc_latch = value;
            }
            0x6000..=0x7FFF => self.mode = value & 0x01,
            0x8000..=0x9FFF => self.ppu.vram[(address - 0x8000) as usize] = value,
            0xA000..=0xBFFF if self.mbc2 => {
                if self.ram_enabled {
                    self.eram[(address & 0x1FF) as usize] = value & 0x0F;
                }
            }
            0xA000..=0xBFFF if self.mbc3 => {
                if self.ram_enabled {
                    match self.ram_bank {
                        0..=3 => {
                            self.eram
                                [self.ram_bank as usize * 0x2000 + (address as usize - 0xA000)] =
                                value
                        }
                        0x08..=0x0C => {
                            let i = (self.ram_bank - 8) as usize;
                            self.rtc[i] = match i {
                                0 | 1 => value & 0x3F,
                                2 => value & 0x1F,
                                3 => value,
                                _ => value & 0xC1,
                            };
                        }
                        _ => {}
                    }
                }
            }
            0xA000..=0xBFFF => self.eram[(address - 0xA000) as usize] = value,
            0xC000..=0xDFFF => self.wram[(address - 0xC000) as usize] = value,
            0xE000..=0xFDFF => self.wram[(address - 0xE000) as usize] = value,
            0xFE00..=0xFE9F => {
                if !matches!(self.ppu.mode(), 2 | 3) {
                    self.ppu.oam[(address - 0xFE00) as usize] = value
                }
            }
            0xFEA0..=0xFEFF => {} // unusable
            0xFF00 => self.joypad.write(value),
            0xFF01 => self.sb = value,
            0xFF02 => {
                self.sc = value | 0x7E;
                if value & 0x81 == 0x81 {
                    self.serial_out = Some(self.sb);
                    self.serial_waiting = true;
                }
            }
            0xFF04 => self.div_counter = 0,
            0xFF0F => self.io[0x0F] = value & 0x1F,
            0xFF10..=0xFF3F => self.apu.write(address, value),
            0xFF40 => self.ppu.write_lcdc(value),
            0xFF41 => self.ppu.write_stat(value),
            0xFF42 => self.ppu.scy = value,
            0xFF43 => self.ppu.scx = value,
            0xFF44 => {} // ly is read only
            0xFF45 => self.ppu.lyc = value,
            0xFF46 => {
                self.io[0x46] = value;
                let src_base = (value as u16) << 8;
                for i in 0..0xA0u16 {
                    let byte = self.read_raw(src_base + i);
                    self.ppu.oam[i as usize] = byte;
                }
            }
            0xFF47 => self.ppu.bgp = value,
            0xFF48 => self.ppu.obp0 = value,
            0xFF49 => self.ppu.obp1 = value,
            0xFF4A => self.ppu.wy = value,
            0xFF4B => self.ppu.wx = value,
            0xFF03..=0xFF7F => self.io[(address - 0xFF00) as usize] = value,
            0xFF80..=0xFFFE => self.hram[(address - 0xFF80) as usize] = value,
            0xFFFF => self.ie = value,
        }
    }

    pub fn write(&mut self, address: u16, value: u8) {
        self.sync_access();
        self.write_raw(address, value);
    }

    fn sync_access(&mut self) {
        let target = self.accesses * 4;
        if target > self.ticked {
            self.advance(target - self.ticked);
            self.ticked = target;
        }
        self.accesses += 1;
    }

    fn advance(&mut self, cycles: u32) {
        for _ in 0..cycles {
            self.apu.tick();

            let old = self.timer_signal();
            self.div_counter = self.div_counter.wrapping_add(1);
            let new = self.timer_signal();

            if old && !new {
                let tima = self.io[0x05];
                if tima == 0xFF {
                    self.io[0x05] = self.io[0x06];
                    self.io[0x0F] |= 1 << 2;
                } else {
                    self.io[0x05] = tima + 1;
                }
            }
        }
        self.io[0x0F] |= self.ppu.tick(cycles);
        if self.mbc3 {
            self.rtc_advance(cycles);
        }
    }

    fn rom_bytes(&self, offset: usize) -> u8 {
        self.cartridge.rom[offset % self.cartridge.rom.len()]
    }

    fn mbc5_ram_offset(&self, address: u16) -> usize {
        (self.ram_bank as usize * 0x2000 + (address as usize - 0xA000)) % self.eram.len()
    }

    pub fn pending_interrupts(&self) -> u8 {
        self.ie & self.io[0x0F] & 0x1F
    }

    pub fn clear_interrupt(&mut self, bit: u8) {
        self.io[0x0F] &= !(1 << bit);
    }

    pub fn request_interrupt(&mut self, bit: u8) {
        self.io[0x0F] |= 1 << bit;
    }

    pub fn tick(&mut self, cycles: u32) {
        let remaining = cycles.saturating_sub(self.ticked);
        self.advance(remaining);
        self.ticked = 0;
        self.accesses = 0;
    }

    fn timer_signal(&self) -> bool {
        let tac = self.io[0x07];
        let enabled = tac & 0x04 != 0;
        let bit = match tac & 0x03 {
            0 => 9,
            1 => 3,
            2 => 5,
            _ => 7,
        };
        enabled && (self.div_counter >> bit) & 1 == 1
    }

    pub fn notify_oam_inc_dec(&mut self, addr: u16) {
        self.ppu.on_oam_inc_dec(addr, -(self.ticked as i32));
    }

    pub fn notify_oam_inc_dec_at(&mut self, addr: u16, delay: u32) {
        self.ppu
            .on_oam_inc_dec(addr, delay as i32 - self.ticked as i32);
    }

    pub fn notify_oam_access(&mut self, addr: u16, is_write: bool) {
        self.ppu
            .on_oam_access(addr, is_write, -(self.ticked as i32));
    }

    pub fn notify_oam_access_at(&mut self, addr: u16, is_write: bool, delay: u32) {
        self.ppu
            .on_oam_access(addr, is_write, delay as i32 - self.ticked as i32);
    }

    pub fn notify_oam_read_inc_at(&mut self, addr: u16, delay: u32) {
        self.ppu
            .on_oam_read_inc_dec(addr, delay as i32 - self.ticked as i32);
    }

    pub fn save_state(&self, out: &mut Vec<u8>) {
        out.extend_from_slice(&self.eram);
        out.extend_from_slice(&self.wram);
        out.extend_from_slice(&self.io);
        out.extend_from_slice(&self.hram);
        out.extend_from_slice(&[self.ie, self.sb, self.sc]);
        out.extend_from_slice(&self.rom_bank.to_le_bytes());
        out.extend_from_slice(&[self.bank2, self.mode, self.ram_enabled as u8]);
        out.push(self.ram_bank);
        out.extend_from_slice(&self.rtc);
        out.extend_from_slice(&self.rtc_latched);
        out.push(self.rtc_latch);
        out.extend_from_slice(&self.rtc_cycles.to_le_bytes());
        out.extend_from_slice(&self.div_counter.to_le_bytes());
        out.extend_from_slice(&self.ticked.to_le_bytes());
        out.extend_from_slice(&self.accesses.to_le_bytes());
        self.ppu.save_state(out);
        self.joypad.save_state(out);
        self.apu.save_state(out);
    }

    pub fn load_state(&mut self, r: &mut Reader) {
        r.fill(&mut self.eram);
        r.fill(&mut self.wram);
        r.fill(&mut self.io);
        r.fill(&mut self.hram);
        self.ie = r.u8();
        self.sb = r.u8();
        self.sc = r.u8();
        self.rom_bank = r.u16();
        self.bank2 = r.u8();
        self.mode = r.u8();
        self.ram_enabled = r.bool();
        self.ram_bank = r.u8();
        r.fill(&mut self.rtc);
        r.fill(&mut self.rtc_latched);
        self.rtc_latch = r.u8();
        self.rtc_cycles = r.u32();
        self.div_counter = r.u16();
        self.ticked = r.u32();
        self.accesses = r.u32();
        self.ppu.load_state(r);
        self.joypad.load_state(r);
        self.apu.load_state(r);
    }

    fn rtc_advance(&mut self, cycles: u32) {
        if self.rtc[4] & 0x40 != 0 {
            return;
        }
        self.rtc_cycles += cycles;
        while self.rtc_cycles >= 4_194_304 {
            self.rtc_cycles -= 4_194_304;
            self.rtc_tick_second();
        }
    }

    fn rtc_tick_second(&mut self) {
        self.rtc[0] += 1;
        if self.rtc[0] < 60 {
            return;
        }
        self.rtc[0] = 0;

        self.rtc[1] += 1;
        if self.rtc[1] < 60 {
            return;
        }
        self.rtc[1] = 0;

        self.rtc[2] += 1;
        if self.rtc[2] < 24 {
            return;
        }
        self.rtc[2] = 0;

        let day = (((self.rtc[4] & 1) as u16) << 8 | self.rtc[3] as u16) + 1;
        self.rtc[3] = day as u8;
        self.rtc[4] = (self.rtc[4] & 0xC0) | ((day >> 8) & 1) as u8;
        if day > 0x1FF {
            self.rtc[4] |= 0x80; // day carry
        }
    }

    pub fn reset(&mut self) {
        let mut fresh = Bus::new(self.cartridge.clone());
        std::mem::swap(&mut fresh.eram, &mut self.eram);
        fresh.rtc = self.rtc;
        fresh.rtc_latched = self.rtc_latched;
        fresh.rtc_cycles = self.rtc_cycles;
        *self = fresh;
    }

    pub fn take_serial_out(&mut self) -> Option<u8> {
        self.serial_out.take()
    }

    pub fn serial_clocked_by_peer(&mut self, byte: u8) -> u8 {
        if self.sc & 0x81 == 0x80 {
            let reply = self.sb;
            self.sb = byte;
            self.sc &= !0x80;
            self.request_interrupt(3);
            reply
        } else {
            0xFF
        }
    }

    pub fn serial_reply(&mut self, byte: u8) {
        if self.serial_waiting {
            self.serial_waiting = false;
            self.sb = byte;
            self.sc &= !0x80;
            self.request_interrupt(3);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bus() -> Bus {
        Bus::new(Cartridge::new(vec![0; 0x8000]).unwrap())
    }

    #[test]
    fn div_increment_every_256_cycles() {
        let mut b = bus();
        b.tick(255);
        assert_eq!(b.read(0xFF04), 0);
        b.tick(1);
        assert_eq!(b.read(0xFF04), 1);
    }

    #[test]
    fn writing_div_reset_it() {
        let mut b = bus();
        b.tick(1000);
        b.write(0xFF04, 0x99);
        assert_eq!(b.read(0xFF04), 0);
    }

    #[test]
    fn tima_ticks_at_16_cycle_rate() {
        let mut b = bus();
        b.write(0xFF07, 0b101); // enabled, 16-cycle period
        b.tick(16);
        assert_eq!(b.read(0xFF05), 1);
        b.tick(16);
        assert_eq!(b.read(0xFF05), 2);
    }

    #[test]
    fn tima_disabled_does_not_tick() {
        let mut b = bus();
        b.write(0xFF07, 0b001); // disabled
        b.tick(1000);
        assert_eq!(b.read(0xFF05), 0);
    }

    #[test]
    fn tima_overflow_reloads_and_requests_interrupt() {
        let mut b = bus();
        b.write(0xFF06, 0xAB);
        b.write(0xFF05, 0xFF);
        b.write(0xFF07, 0b101);
        b.tick(16);
        assert_eq!(b.read(0xFF05), 0xAB);
        assert_eq!(b.read(0xFF0F) & 0x04, 0x04);
    }

    #[test]
    fn vram_writes_reach_the_renderer() {
        let mut b = bus();
        b.write(0x8000, 0b1111_0000); // tile 0, row 0, low bits
        b.write(0x8001, 0x00);
        b.write(0xFF47, 0b1110_0100); // BGP: identity palette
        b.tick(252); // renders line 0
        assert_eq!(b.ppu.framebuffer[0], 1);
        assert_eq!(b.ppu.framebuffer[4], 0);
    }

    #[test]
    fn stat_irq_sets_if_bit_1() {
        let mut b = bus();
        b.write(0xFF45, 2); // LYC = 2
        b.write(0xFF41, 0x40); // LYC interrupt enabled
        b.tick(456 * 2);
        assert_eq!(b.read(0xFF0F) & 0x02, 0x02);
    }

    fn mbc2_bus() -> Bus {
        let mut rom = vec![0u8; 16 * 0x4000];
        for bank in 0..16 {
            rom[bank * 0x4000] = bank as u8;
        }
        rom[0x147] = 0x06; // MBC2 + battery
        Bus::new(Cartridge::new(rom).unwrap())
    }

    #[test]
    fn mbc2_ram_disabled_reads_ff() {
        let mut b = mbc2_bus();
        b.write(0xA000, 0x05);
        assert_eq!(b.read(0xA000), 0xFF);
    }

    #[test]
    fn mbc2_ram_is_4_bit_and_upper_bits_read_1() {
        let mut b = mbc2_bus();
        b.write(0x0000, 0x0A);
        b.write(0xA000, 0xAB);
        assert_eq!(b.read(0xA000), 0xFB);
    }

    #[test]
    fn mbc2_ram_is_echoed_every_512_bytes() {
        let mut b = mbc2_bus();
        b.write(0x0000, 0x0A);
        b.write(0xA005, 0x07);
        assert_eq!(b.read(0xA205), 0xF7);
        assert_eq!(b.read(0xBE05), 0xF7);
    }

    #[test]
    fn mbc2_bit8_selects_register() {
        let mut b = mbc2_bus();
        b.write(0x2100, 0x03); // bit 8 set -> ROM bank
        assert_eq!(b.read(0x4000), 3);
        b.write(0x2000, 0x05); // bit 8 clear -> RAM enable (not 0x0A -> off)
        assert_eq!(b.read(0x4000), 3); // bank unchanged
        b.write(0x0100, 0x0A); // bit 8 set: must NOT enable RAM
        assert_eq!(b.read(0xA000), 0xFF);
    }

    #[test]
    fn mbc2_rom_bank_masks_to_4_bits_and_0_becomes_1() {
        let mut b = mbc2_bus();
        b.write(0x0100, 0x00);
        assert_eq!(b.read(0x4000), 1);
        b.write(0x0100, 0x1F); // 0x1F & 0x0F = 15
        assert_eq!(b.read(0x4000), 15);
    }

    #[test]
    fn mbc2_bank0_is_fixed() {
        let mut b = mbc2_bus();
        b.write(0x0100, 0x05);
        assert_eq!(b.read(0x0000), 0);
    }

    fn mbc3_bus() -> Bus {
        let mut rom = vec![0u8; 128 * 0x4000];
        for bank in 0..128 {
            rom[bank * 0x4000] = bank as u8;
        }
        rom[0x147] = 0x10; // MBC3 + timer + RAM + battery
        Bus::new(Cartridge::new(rom).unwrap())
    }

    fn latch(b: &mut Bus) {
        b.write(0x6000, 0x00);
        b.write(0x6000, 0x01);
    }

    fn rtc_write(b: &mut Bus, reg: u8, v: u8) {
        b.write(0x4000, reg);
        b.write(0xA000, v);
    }

    fn rtc_read(b: &mut Bus, reg: u8) -> u8 {
        b.write(0x4000, reg);
        b.read(0xA000)
    }

    #[test]
    fn mbc3_bank0_maps_to_1() {
        let mut b = mbc3_bus();
        b.write(0x2000, 0x00);
        assert_eq!(b.read(0x4000), 1);
    }

    #[test]
    fn mbc3_rom_bank_is_7_bits() {
        let mut b = mbc3_bus();
        b.write(0x2000, 0x45);
        assert_eq!(b.read(0x4000), 0x45);
        b.write(0x2000, 0x85); // bit 7 ignored
        assert_eq!(b.read(0x4000), 0x05);
        b.write(0x2000, 0x7F);
        assert_eq!(b.read(0x4000), 0x7F);
    }

    #[test]
    fn mbc3_bank0_area_is_fixed() {
        let mut b = mbc3_bus();
        b.write(0x2000, 0x10);
        assert_eq!(b.read(0x0000), 0);
    }

    #[test]
    fn mbc3_ram_disabled_reads_ff() {
        let mut b = mbc3_bus();
        b.write(0xA000, 0x42);
        assert_eq!(b.read(0xA000), 0xFF);
    }

    #[test]
    fn mbc3_ram_banks_are_independent() {
        let mut b = mbc3_bus();
        b.write(0x0000, 0x0A);
        for bank in 0..4u8 {
            b.write(0x4000, bank);
            b.write(0xA000, 0x10 + bank);
        }
        for bank in 0..4u8 {
            b.write(0x4000, bank);
            assert_eq!(b.read(0xA000), 0x10 + bank);
        }
    }

    #[test]
    fn mbc3_rtc_needs_enable() {
        let mut b = mbc3_bus();
        b.write(0x4000, 0x08);
        assert_eq!(b.read(0xA000), 0xFF); // disabled: no RTC access either
    }

    #[test]
    fn mbc3_rtc_reads_latched_value_only() {
        let mut b = mbc3_bus();
        b.write(0x0000, 0x0A);
        rtc_write(&mut b, 0x08, 30);
        assert_eq!(rtc_read(&mut b, 0x08), 0); // not latched yet
        latch(&mut b);
        assert_eq!(rtc_read(&mut b, 0x08), 30);
    }

    #[test]
    fn mbc3_latch_needs_0_then_1() {
        let mut b = mbc3_bus();
        b.write(0x0000, 0x0A);
        rtc_write(&mut b, 0x09, 7);
        b.write(0x6000, 0x01); // 1 without a preceding 0
        assert_eq!(rtc_read(&mut b, 0x09), 0);
    }

    #[test]
    fn mbc3_clock_ticks_once_per_second() {
        let mut b = mbc3_bus();
        b.write(0x0000, 0x0A);
        b.tick(4_194_304);
        latch(&mut b);
        assert_eq!(rtc_read(&mut b, 0x08), 1);
    }

    #[test]
    fn mbc3_seconds_roll_into_minutes() {
        let mut b = mbc3_bus();
        b.write(0x0000, 0x0A);
        rtc_write(&mut b, 0x08, 59);
        b.tick(4_194_304);
        latch(&mut b);
        assert_eq!(rtc_read(&mut b, 0x08), 0);
        assert_eq!(rtc_read(&mut b, 0x09), 1);
    }

    #[test]
    fn mbc3_halt_stops_the_clock() {
        let mut b = mbc3_bus();
        b.write(0x0000, 0x0A);
        rtc_write(&mut b, 0x0C, 0x40);
        b.tick(4_194_304 * 3);
        latch(&mut b);
        assert_eq!(rtc_read(&mut b, 0x08), 0);
    }

    #[test]
    fn mbc3_day_counter_overflow_sets_carry() {
        let mut b = mbc3_bus();
        b.write(0x0000, 0x0A);
        rtc_write(&mut b, 0x0C, 0x01); // day = 0x1FF
        rtc_write(&mut b, 0x0B, 0xFF);
        rtc_write(&mut b, 0x0A, 23);
        rtc_write(&mut b, 0x09, 59);
        rtc_write(&mut b, 0x08, 59);
        b.tick(4_194_304);
        latch(&mut b);
        assert_eq!(rtc_read(&mut b, 0x0B), 0);
        assert_eq!(rtc_read(&mut b, 0x0C), 0x80); // bit 8 cleared, carry set
    }

    #[test]
    fn mbc3_register_masks() {
        let mut b = mbc3_bus();
        b.write(0x0000, 0x0A);
        rtc_write(&mut b, 0x0A, 0xFF); // hours: 5 bits
        latch(&mut b);
        assert_eq!(rtc_read(&mut b, 0x0A), 0x1F);
    }

    #[test]
    fn reset_keeps_cart_ram_but_clears_the_rest() {
        let mut b = mbc3_bus();
        b.write(0x0000, 0x0A);
        b.write(0xA000, 0x42); // cart RAM
        b.write(0xC000, 0x99); // WRAM
        b.write(0x2000, 0x05); // ROM bank 5

        b.reset();

        assert_eq!(b.read(0xC000), 0);
        assert_eq!(b.read(0x4000), 1); // bank back to 1
        assert_eq!(b.read(0xA000), 0xFF); // RAM disabled again
        b.write(0x0000, 0x0A);
        assert_eq!(b.read(0xA000), 0x42); // save data survived
    }

    fn mbc5_bus(cart_type: u8) -> Bus {
        let mut rom = vec![0u8; 512 * 0x4000];
        for bank in 0..512 {
            rom[bank * 0x4000..bank * 0x4000 + 2].copy_from_slice(&(bank as u16).to_le_bytes());
        }
        rom[0x147] = cart_type;
        rom[0x149] = 0x04; // 128 KiB RAM
        Bus::new(Cartridge::new(rom).unwrap())
    }

    #[test]
    fn mbc5_rom_banks() {
        let mut b = mbc5_bus(0x19);
        for bank in [0u16, 1, 0xFF, 0x100, 0x1FF] {
            b.write(0x2000, bank as u8);
            b.write(0x3000, (bank >> 8) as u8);
            let got = u16::from_le_bytes([b.read(0x4000), b.read(0x4001)]);
            assert_eq!(got, bank);
        }
    }

    #[test]
    fn mbc5_ram_banks_are_independent() {
        let mut b = mbc5_bus(0x1B);
        assert_eq!(b.read(0xA000), 0xFF); // disabled
        b.write(0x0000, 0x0A);
        for bank in 0..16u8 {
            b.write(0x4000, bank);
            b.write(0xA000, 0x10 + bank);
        }
        for bank in 0..16u8 {
            b.write(0x4000, bank);
            assert_eq!(b.read(0xA000), 0x10 + bank);
        }
    }

    #[test]
    fn mbc5_rumble_bit_is_not_a_bank_bit() {
        let mut b = mbc5_bus(0x1E);
        b.write(0x0000, 0x0A);
        b.write(0xA000, 0x42);
        b.write(0x4000, 0x08); // motor on, still bank 0
        assert_eq!(b.read(0xA000), 0x42);
    }
}
