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
        }
    }

    pub fn read(&mut self, address: u16) -> u8 {
        match address {
            0x0000..=0x7FFF => self
                .cartridge
                .rom
                .get(address as usize)
                .copied()
                .unwrap_or(0xFF),
            0x8000..=0x9FFF => self.vram[(address - 0x8000) as usize],
            0xA000..=0xBFFF => self.eram[(address - 0xA000) as usize],
            0xC000..=0xDFFF => self.wram[(address - 0xC000) as usize],
            0xE000..=0xFDFF => self.wram[(address - 0xE000) as usize],
            0xFE00..=0xFE9F => self.oam[(address - 0xFE00) as usize],
            0xFEA0..=0xFEFF => 0xFF, // unusable
            0xFF01 => self.sb,
            0xFF02 => self.sc,
            0xFF0F => self.io[0x0F] | 0xE0, // IF: upper 3 bits read as 1
            0xFF00..=0xFF7F => self.io[(address - 0xFF00) as usize],
            0xFF80..=0xFFFE => self.hram[(address - 0xFF80) as usize],
            0xFFFF => self.ie,
        }
    }

    pub fn write(&mut self, address: u16, value: u8) {
        match address {
            0x0000..=0x7FFF => {} // TODO: MBC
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
            0xFF0F => self.io[0x0F] = value & 0x1F,
            0xFF00..=0xFF7F => self.io[(address - 0xFF00) as usize] = value,
            0xFF80..=0xFFFE => self.hram[(address - 0xFF80) as usize] = value,
            0xFFFF => self.ie = value,
        }
    }
}
