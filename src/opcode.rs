use crate::{bus::Bus, cpu::Cpu};

impl Cpu {
    pub fn step(&mut self, bus: &mut Bus) {
        let opcode = self.fetch_bytes(bus);
        eprintln!("Next opcode: {:X}", opcode);
        match opcode {
            0x00 => {}
            _ => panic!("Unimplemented opcode: {:X}", opcode),
        }
    }
}
