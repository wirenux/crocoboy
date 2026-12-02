use std::io::{self, Write};

use crate::cartridge::Cartridge;

#[derive(Debug)]
pub struct Bus {
    pub cartridge: Cartridge,
    vram: [u8; 0x2000], // 0x8000..=0x9FFF
    eram: [u8; 0x2000], // 0xA000..=0xBFFF (cartridge RAM)
    wram: [u8; 0x2000], // 0xC000..=0xDFFF
    oam: [u8; 0xA0],    // 0xFE00..=0xFE9F
    io: [u8; 0x80],     // 0xFF00..=0xFF7F
    hram: [u8; 0x7F],   // 0xFF80..=0xFFFE
    ie: u8,             // 0xFFFF
    sb: u8,
    sc: u8,
    // MBC1
    rom_bank: u8,
    bank2: u8,
    mode: u8,
    ram_enabled: bool,
    div_counter: u16,
}

impl Bus {
    pub fn new(cartridge: Cartridge) -> Self {
        Self {
            cartridge,
            vram: [0; 0x2000],
            eram: [0; 0x2000],
            wram: [0; 0x2000],
            oam: [0; 0xA0],
            io: [0; 0x80],
            hram: [0; 0x7F],
            ie: 0,
            sb: 0x00,
            sc: 0x7E,
            // MBC1
            rom_bank: 1,
            bank2: 0,
            mode: 0,
            ram_enabled: false,
            div_counter: 0,
        }
    }

    pub fn read(&mut self, address: u16) -> u8 {
        match address {
            0x0000..=0x3FFF => {
                let bank = if self.mode == 1 {
                    (self.bank2 as usize) << 5
                } else {
                    0
                };
                self.rom_bytes(bank * 0x4000 + address as usize)
            }
            0x4000..=0x7FFF => {
                let bank = ((self.bank2 as usize) << 5) | self.rom_bank as usize;
                self.rom_bytes(bank * 0x4000 + (address as usize - 0x4000))
            }
            0x8000..=0x9FFF => self.vram[(address - 0x8000) as usize],
            0xA000..=0xBFFF => self.eram[(address - 0xA000) as usize],
            0xC000..=0xDFFF => self.wram[(address - 0xC000) as usize],
            0xE000..=0xFDFF => self.wram[(address - 0xE000) as usize],
            0xFE00..=0xFE9F => self.oam[(address - 0xFE00) as usize],
            0xFEA0..=0xFEFF => 0xFF, // unusable
            0xFF01 => self.sb,
            0xFF02 => self.sc,
            0xFF04 => (self.div_counter >> 8) as u8,
            0xFF0F => self.io[0x0F] | 0xE0, // IF: upper 3 bits read as 1
            0xFF00..=0xFF7F => self.io[(address - 0xFF00) as usize],
            0xFF80..=0xFFFE => self.hram[(address - 0xFF80) as usize],
            0xFFFF => self.ie,
        }
    }

    pub fn write(&mut self, address: u16, value: u8) {
        match address {
            0x0000..=0x1FFF => self.ram_enabled = value & 0x0F == 0x0A,
            0x2000..=0x3FFF => {
                let v = value & 0x1F;
                self.rom_bank = if v == 0 { 1 } else { v }; // bank 0 maps to 1
            }
            0x4000..=0x5FFF => self.bank2 = value & 0x03,
            0x6000..=0x7FFF => self.mode = value & 0x01,
            0x8000..=0x9FFF => self.vram[(address - 0x8000) as usize] = value,
            0xA000..=0xBFFF => self.eram[(address - 0xA000) as usize] = value,
            0xC000..=0xDFFF => self.wram[(address - 0xC000) as usize] = value,
            0xE000..=0xFDFF => self.wram[(address - 0xE000) as usize] = value,
            0xFE00..=0xFE9F => self.oam[(address - 0xFE00) as usize] = value,
            0xFEA0..=0xFEFF => {} // unusable
            0xFF01 => self.sb = value,
            0xFF02 => {
                self.sc = value;
                if value & 0x80 != 0 {
                    print!("{}", self.sb as char);
                    let _ = io::stdout().flush();
                    self.sc &= !0x80;
                }
            }
            0xFF04 => self.div_counter = 0,
            0xFF0F => self.io[0x0F] = value & 0x1F,
            0xFF00..=0xFF7F => self.io[(address - 0xFF00) as usize] = value,
            0xFF80..=0xFFFE => self.hram[(address - 0xFF80) as usize] = value,
            0xFFFF => self.ie = value,
        }
    }

    fn rom_bytes(&self, offset: usize) -> u8 {
        self.cartridge.rom[offset % self.cartridge.rom.len()]
    }

    pub fn pending_interrupts(&self) -> u8 {
        self.ie & self.io[0x0F] & 0x1F
    }

    pub fn clear_interrupt(&mut self, bit: u8) {
        self.io[0x0F] &= !(1 << bit);
    }

    pub fn tick(&mut self, cycles: u32) {
        for _ in 0..cycles {
            let old = self.timer_signal();
            self.div_counter = self.div_counter.wrapping_add(1);
            let new = self.timer_signal();

            if old && !new {
                let tima = self.io[0x05];
                if tima == 0xFF {
                    self.io[0x05] = self.io[0x06];
                    self.io[0x0F] |= 1 << 2;
                } else {
                    self.io[0x05] = tima + 1
                }
            }
        }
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
}
