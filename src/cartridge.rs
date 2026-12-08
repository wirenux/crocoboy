#[derive(Clone, Debug)]
pub struct Cartridge {
    pub rom: Vec<u8>,
}

impl Cartridge {
    pub fn new(rom: Vec<u8>) -> Result<Self, String> {
        if rom.len() < 0x150 {
            return Err("File is to small to be a Game boy ROM".into());
        }
        Ok(Self { rom })
    }

    pub fn title(&self) -> String {
        self.rom[0x134..0x144]
            .iter()
            .take_while(|&&b| b != 0)
            .map(|&b| b as char)
            .collect()
    }

    pub fn cartridge_type(&self) -> u8 {
        self.rom[0x147]
    }

    pub fn rom_size(&self) -> Option<usize> {
        let code = self.rom[0x148];
        (code <= 8).then(|| 0x8000 << code) // 32 KiB << n
    }
}
