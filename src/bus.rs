use crate::cartridge::Cartridge;

#[derive(Debug)]
pub struct Bus {
    pub cartridge: Cartridge,
    // vram
    // wram
    // oam
    // io
    // hram
    // ie
}

impl Bus {
    pub fn new(cartridge: Cartridge) -> Self {
        Self { cartridge }
    }

    pub fn read(&mut self, address: u16) -> u8 {
        match address {
            0x0000..=0x7FFF => self
                .cartridge
                .rom
                .get(address as usize)
                .copied()
                .unwrap_or(0xFF),
            _ => 0xFF, // TODO: remove later when bus is done
        }
    }

    pub fn write(&mut self, address: u16, value: u8) {
        match address {
            0x0000..=0x7FFF => {
                // TODO: route MBC bank etc...
            }
            _ => {
                #[cfg(debug_assertions)]
                eprintln!("Unhandled write: {value:#04x} -> {address:#06x}");
            }
        }
    }
}
