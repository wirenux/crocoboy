use std::io::{self, Write};

use crate::cartridge::Cartridge;

#[derive(Debug)]
pub struct Bus {
    pub cartridge: Cartridge,
    wram: [u8; 0x2000],
    sb: u8,
    sc: u8,
    // vram
    // wram
    // oam
    // io
    // hram
    // ie
}

impl Bus {
    pub fn new(cartridge: Cartridge) -> Self {
        Self {
            cartridge,
            wram: [0; 0x2000],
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
            0xC000..=0xDFFF => self.wram[(address - 0xC000) as usize],
            0xE000..=0xFDFF => self.wram[(address - 0xE000) as usize],
            0xFF01 => self.sb,
            0xFF02 => self.sc,
            _ => 0xFF, // TODO: remove later when bus is done
        }
    }

    pub fn write(&mut self, address: u16, value: u8) {
        match address {
            0x0000..=0x7FFF => {
                // TODO: route MBC bank etc...
            }
            0xC000..=0xDFFF => self.wram[(address - 0xC000) as usize] = value,
            0xE000..=0xFDFF => self.wram[(address - 0xE000) as usize] = value,
            0xFF01 => self.sb = value,
            0xFF02 => {
                self.sc = value;
                if value & 0x80 != 0 {
                    print!("{}", self.sb as char);
                    let _ = io::stdout().flush();
                    self.sc &= !0x80;
                }
            }
            _ => {
                #[cfg(debug_assertions)]
                eprintln!("Unhandled write: {value:#04x} -> {address:#06x}");
            }
        }
    }
}
