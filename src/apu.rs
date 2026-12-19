use crate::state::Reader;

const APU_SAMPLE_RATE: u32 = 48_000;
const CPU_CLOCK: u32 = 4_194_304;
const DUTY_PATTERNS: [u8; 4] = [0b1000_0000, 0b1000_0001, 0b1110_0001, 0b0111_1110];
const FRAME_SEQUENCER_PERIOD: u16 = 8192;

#[derive(Clone, Debug)]
pub struct Apu {
    nr1: [u8; 5],
    nr2: [u8; 5],
    nr3: [u8; 5],
    nr4: [u8; 5],
    nr5: [u8; 5],
    wave_ram: [u8; 16],
    sq1_timer: u16,
    sq1_duty_pos: u8,
    sq1_enabled: bool,
    sq1_length: u8,
    sq1_volume: u8,
    sq1_env_timer: u8,
    sq1_sweep_shadow: u16,
    sq1_sweep_timer: u8,
    sq1_sweep_enabled: bool,
    sq2_timer: u16,
    sq2_duty_pos: u8,
    sq2_enabled: bool,
    sq2_length: u8,
    sq2_volume: u8,
    sq2_env_timer: u8,
    sample_accumulator: u32,
    samples: Vec<f32>,
    frame_seq_counter: u16,
    frame_seq_step: u8,
    wave_enabled: bool,
    wave_timer: u16,
    wave_pos: u16,
    wave_length: u16,
    noise_enabled: bool,
    noise_timer: u32,
    noise_lfsr: u16,
    noise_length: u8,
    noise_volume: u8,
    noise_env_timer: u8,
    powered: bool,
}

impl Apu {
    pub const fn new() -> Self {
        Self {
            nr1: [0; 5],
            nr2: [0; 5],
            nr3: [0; 5],
            nr4: [0; 5],
            nr5: [0x77, 0xF3, 0, 0, 0],
            wave_ram: [0; 16],
            sq1_timer: 0,
            sq1_duty_pos: 0,
            sq1_enabled: false,
            sq1_length: 0,
            sq1_volume: 0,
            sq1_env_timer: 0,
            sq1_sweep_shadow: 0,
            sq1_sweep_timer: 0,
            sq1_sweep_enabled: false,
            sq2_timer: 0,
            sq2_duty_pos: 0,
            sq2_enabled: false,
            sq2_length: 0,
            sq2_volume: 0,
            sq2_env_timer: 0,
            sample_accumulator: 0,
            samples: Vec::new(),
            frame_seq_counter: 0,
            frame_seq_step: 0,
            wave_enabled: false,
            wave_timer: 0,
            wave_pos: 0,
            wave_length: 0,
            noise_enabled: false,
            noise_timer: 0,
            noise_lfsr: 0,
            noise_length: 0,
            noise_volume: 0,
            noise_env_timer: 0,
            powered: true,
        }
    }

    pub fn read(&self, address: u16) -> u8 {
        match address {
            0xFF10 => self.nr1[0],
            0xFF11 => self.nr1[1],
            0xFF12 => self.nr1[2],
            0xFF13 => self.nr1[3],
            0xFF14 => self.nr1[4],
            0xFF16 => self.nr2[0],
            0xFF17 => self.nr2[1],
            0xFF18 => self.nr2[2],
            0xFF19 => self.nr2[3],
            0xFF1A => self.nr3[0],
            0xFF1B => self.nr3[1],
            0xFF1C => self.nr3[2],
            0xFF1D => self.nr3[3],
            0xFF1E => self.nr3[4],
            0xFF20 => self.nr4[1],
            0xFF21 => self.nr4[2],
            0xFF22 => self.nr4[3],
            0xFF23 => self.nr4[4],
            0xFF24 => self.nr5[0],
            0xFF25 => self.nr5[1],
            0xFF26 => ((self.powered as u8) << 7) | 0x70 | self.channel_status(),
            0xFF30..=0xFF3F => self.wave_ram[(address - 0xFF30) as usize],
            _ => 0xFF,
        }
    }

    pub fn write(&mut self, address: u16, value: u8) {
        if !self.powered && (0xFF10..=0xFF25).contains(&address) {
            return;
        }

        match address {
            0xFF10 => self.nr1[0] = value,
            0xFF11 => {
                self.nr1[1] = value;

                self.sq1_length = 64 - self.sq1_length_load();
            }
            0xFF12 => {
                self.nr1[2] = value;

                if !self.sq1_dac_power() {
                    self.sq1_enabled = false;
                }
            }
            0xFF13 => self.nr1[3] = value,
            0xFF14 => {
                self.nr1[4] = value;

                if value & 0b1000_0000 != 0 {
                    if self.sq1_dac_power() {
                        self.sq1_enabled = true;
                    }

                    self.sq1_sweep_shadow = self.sq1_frequency();
                    self.sq1_sweep_timer = if self.sq1_sweep_period() == 0 {
                        8
                    } else {
                        self.sq1_sweep_period()
                    };
                    self.sq1_sweep_enabled =
                        self.sq1_sweep_period() != 0 || self.sq1_sweep_shift() != 0;

                    if self.sq1_sweep_shift() != 0 && self.sq1_sweep_calculate() > 2047 {
                        self.sq1_enabled = false;
                    }

                    if self.sq1_length == 0 {
                        self.sq1_length = 64;
                    }

                    self.sq1_volume = self.sq1_env_volume();
                    self.sq1_env_timer = if self.sq1_env_period() == 0 {
                        8
                    } else {
                        self.sq1_env_period()
                    };

                    self.sq1_timer = (2048 - self.sq1_frequency()) * 4;
                }
            }
            0xFF16 => {
                self.nr2[0] = value;

                self.sq2_length = 64 - self.sq2_length_load();
            }
            0xFF17 => {
                self.nr2[1] = value;

                if !self.sq2_dac_power() {
                    self.sq2_enabled = false;
                }
            }
            0xFF18 => self.nr2[2] = value,
            0xFF19 => {
                self.nr2[3] = value;

                if value & 0b1000_0000 != 0 {
                    if self.sq2_dac_power() {
                        self.sq2_enabled = true;
                    }
                    if self.sq2_length == 0 {
                        self.sq2_length = 64;
                    }

                    self.sq2_volume = self.sq2_env_volume();
                    self.sq2_env_timer = if self.sq2_env_period() == 0 {
                        8
                    } else {
                        self.sq2_env_period()
                    };

                    self.sq2_timer = (2048 - self.sq2_frequency()) * 4;
                }
            }
            0xFF1A => {
                self.nr3[0] = value;

                if !self.wave_dac_power() {
                    self.wave_enabled = false;
                }
            }
            0xFF1B => {
                self.nr3[1] = value;

                self.wave_length = 256 - value as u16;
            }
            0xFF1C => self.nr3[2] = value,
            0xFF1D => self.nr3[3] = value,
            0xFF1E => {
                self.nr3[4] = value;

                if value & 0b1000_0000 != 0 {
                    if self.wave_dac_power() {
                        self.wave_enabled = true;
                    }

                    if self.wave_length == 0 {
                        self.wave_length = 256;
                    }

                    self.wave_timer = (2048 - self.wave_frequency()) * 2;
                    self.wave_pos = 0;
                }
            }
            0xFF20 => {
                self.nr4[1] = value;
                self.noise_length = 64 - self.noise_length_load();
            }
            0xFF21 => {
                self.nr4[2] = value;

                if !self.noise_dac_power() {
                    self.noise_enabled = false;
                }
            }
            0xFF22 => self.nr4[3] = value,
            0xFF23 => {
                self.nr4[4] = value;

                if value & 0b1000_0000 != 0 {
                    if self.noise_dac_power() {
                        self.noise_enabled = true;
                    }

                    if self.noise_length == 0 {
                        self.noise_length = 64;
                    }

                    self.noise_volume = self.noise_env_volume();

                    self.noise_env_timer = if self.noise_env_period() == 0 {
                        8
                    } else {
                        self.noise_env_period()
                    };

                    self.noise_timer = self.noise_period();
                    self.noise_lfsr = 0x7FFF;
                }
            }
            0xFF24 => self.nr5[0] = value,
            0xFF25 => self.nr5[1] = value,
            0xFF26 => {
                let on = value & 0x80 != 0;
                if self.powered && !on {
                    self.power_off();
                } else if !self.powered && on {
                    self.frame_seq_counter = 0;
                    self.frame_seq_step = 0;
                }
                self.powered = on;
            }
            0xFF30..=0xFF3F => self.wave_ram[(address - 0xFF30) as usize] = value,
            _ => {}
        };
    }

    pub fn tick(&mut self) {
        if self.powered {
            self.clock();
        }

        self.sample_accumulator += APU_SAMPLE_RATE;

        if self.sample_accumulator >= CPU_CLOCK {
            self.sample_accumulator -= CPU_CLOCK;

            let left = self.mix_side(true);
            let right = self.mix_side(false);
            self.samples.push(left);
            self.samples.push(right);
        }
    }

    fn clock(&mut self) {
        if self.sq1_enabled {
            if self.sq1_timer > 0 {
                self.sq1_timer -= 1;
            }

            if self.sq1_timer == 0 {
                self.sq1_timer = (2048 - self.sq1_frequency()) * 4;

                self.sq1_duty_pos += 1;

                if self.sq1_duty_pos == 8 {
                    self.sq1_duty_pos = 0;
                }
            }
        }

        if self.sq2_enabled {
            if self.sq2_timer > 0 {
                self.sq2_timer -= 1;
            }

            if self.sq2_timer == 0 {
                self.sq2_timer = (2048 - self.sq2_frequency()) * 4;

                self.sq2_duty_pos += 1;

                if self.sq2_duty_pos == 8 {
                    self.sq2_duty_pos = 0;
                }
            }
        }

        if self.noise_enabled {
            if self.noise_timer > 0 {
                self.noise_timer -= 1;
            }

            if self.noise_timer == 0 {
                self.noise_timer = self.noise_period();

                let xor = (self.noise_lfsr & 1) ^ ((self.noise_lfsr >> 1) & 1);

                self.noise_lfsr >>= 1;

                self.noise_lfsr |= xor << 14;

                if self.noise_width_mode() {
                    self.noise_lfsr &= !(1 << 6);
                    self.noise_lfsr |= xor << 6;
                }
            }
        }

        if self.wave_enabled {
            if self.wave_timer > 0 {
                self.wave_timer -= 1;
            }

            if self.wave_timer == 0 {
                self.wave_timer = (2048 - self.wave_frequency()) * 2;
                self.wave_pos = (self.wave_pos + 1) % 32;
            }
        }

        self.frame_seq_counter += 1;

        if self.frame_seq_counter >= FRAME_SEQUENCER_PERIOD {
            self.frame_seq_counter = 0;

            match self.frame_seq_step {
                0 | 4 => self.clock_length(),
                2 | 6 => {
                    self.clock_length();
                    self.clock_sweep();
                }
                7 => self.clock_envelope(),
                _ => {}
            }

            self.frame_seq_step = (self.frame_seq_step + 1) % 8;
        }
    }

    pub fn take_samples(&mut self) -> Vec<f32> {
        std::mem::take(&mut self.samples)
    }

    fn clock_length(&mut self) {
        if self.sq1_length_enable() && self.sq1_length > 0 {
            self.sq1_length -= 1;

            if self.sq1_length == 0 {
                self.sq1_enabled = false;
            }
        }

        if self.sq2_length_enable() && self.sq2_length > 0 {
            self.sq2_length -= 1;

            if self.sq2_length == 0 {
                self.sq2_enabled = false;
            }
        }

        if self.noise_length_enable() && self.noise_length > 0 {
            self.noise_length -= 1;

            if self.noise_length == 0 {
                self.noise_enabled = false;
            }
        }

        if self.wave_length_enable() && self.wave_length > 0 {
            self.wave_length -= 1;

            if self.wave_length == 0 {
                self.wave_enabled = false;
            }
        }
    }

    fn clock_sweep(&mut self) {
        if self.sq1_sweep_timer > 0 {
            self.sq1_sweep_timer -= 1;
        }

        if self.sq1_sweep_timer == 0 {
            self.sq1_sweep_timer = if self.sq1_sweep_period() == 0 {
                8
            } else {
                self.sq1_sweep_period()
            };

            if self.sq1_sweep_enabled && self.sq1_sweep_period() != 0 {
                let new_freq = self.sq1_sweep_calculate();

                if new_freq > 2047 {
                    self.sq1_enabled = false;
                } else if self.sq1_sweep_shift() != 0 {
                    self.sq1_sweep_shadow = new_freq;
                    self.nr1[3] = new_freq as u8;
                    self.nr1[4] = (self.nr1[4] & 0xF8) | ((new_freq >> 8) as u8 & 0x07);

                    if self.sq1_sweep_calculate() > 2047 {
                        self.sq1_enabled = false;
                    }
                }
            }
        }
    }

    fn clock_envelope(&mut self) {
        if self.sq1_env_period() != 0 {
            if self.sq1_env_timer > 0 {
                self.sq1_env_timer -= 1;
            }

            if self.sq1_env_timer == 0 {
                self.sq1_env_timer = self.sq1_env_period();

                if self.sq1_env_add() && self.sq1_volume < 15 {
                    self.sq1_volume += 1;
                } else if !self.sq1_env_add() && self.sq1_volume > 0 {
                    self.sq1_volume -= 1;
                }
            }
        }

        if self.sq2_env_period() != 0 {
            if self.sq2_env_timer > 0 {
                self.sq2_env_timer -= 1;
            }

            if self.sq2_env_timer == 0 {
                self.sq2_env_timer = self.sq2_env_period();

                if self.sq2_env_add() && self.sq2_volume < 15 {
                    self.sq2_volume += 1;
                } else if !self.sq2_env_add() && self.sq2_volume > 0 {
                    self.sq2_volume -= 1;
                }
            }
        }

        if self.noise_env_period() != 0 {
            if self.noise_env_timer > 0 {
                self.noise_env_timer -= 1;
            }

            if self.noise_env_timer == 0 {
                self.noise_env_timer = self.noise_env_period();

                if self.noise_env_add() && self.noise_volume < 15 {
                    self.noise_volume += 1;
                } else if !self.noise_env_add() && self.noise_volume > 0 {
                    self.noise_volume -= 1;
                }
            }
        }
    }

    fn channel_status(&self) -> u8 {
        (self.sq1_enabled as u8)
            | ((self.sq2_enabled as u8) << 1)
            | ((self.wave_enabled as u8) << 2)
            | ((self.noise_enabled as u8) << 3)
    }

    fn power_off(&mut self) {
        self.nr1 = [0; 5];
        self.nr2 = [0; 5];
        self.nr3 = [0; 5];
        self.nr4 = [0; 5];
        self.nr5[0] = 0;
        self.nr5[1] = 0;
        self.sq1_enabled = false;
        self.sq2_enabled = false;
        self.wave_enabled = false;
        self.noise_enabled = false;
        self.frame_seq_counter = 0;
        self.frame_seq_step = 0;
    }

    fn channel_sample(&self, ch: u8) -> f32 {
        match ch {
            0 => self.sq1_output() as f32 * (self.sq1_volume as f32 / 15.0),
            1 => self.sq2_output() as f32 * (self.sq2_volume as f32 / 15.0),
            2 => self.wave_output() as f32 / 15.0,
            _ => self.noise_output() as f32 * (self.noise_volume as f32 / 15.0),
        }
    }

    fn mix_side(&self, left: bool) -> f32 {
        let (shift, vol) = if left {
            (4, self.apu_volume_left())
        } else {
            (0, self.apu_volume_right())
        };

        let mut sum = 0.0;
        for ch in 0..4u8 {
            if (self.nr5[1] >> (ch + shift)) & 1 != 0 {
                sum += self.channel_sample(ch);
            }
        }

        sum * (vol as f32 + 1.0) / 8.0 * 0.2
    }

    pub fn save_state(&self, out: &mut Vec<u8>) {
        out.extend_from_slice(&self.nr1);
        out.extend_from_slice(&self.nr2);
        out.extend_from_slice(&self.nr3);
        out.extend_from_slice(&self.nr4);
        out.extend_from_slice(&self.nr5);

        out.push(self.powered as u8);
        out.extend_from_slice(&self.wave_ram);
    }

    pub fn load_state(&mut self, r: &mut Reader) {
        r.fill(&mut self.nr1);
        r.fill(&mut self.nr2);
        r.fill(&mut self.nr3);
        r.fill(&mut self.nr4);
        r.fill(&mut self.nr5);
        self.powered = r.bool();
        r.fill(&mut self.wave_ram);
    }

    // Helper SQ1
    fn sq1_sweep_calculate(&self) -> u16 {
        let delta = self.sq1_sweep_shadow >> self.sq1_sweep_shift();

        if self.sq1_sweep_negate() {
            self.sq1_sweep_shadow - delta
        } else {
            self.sq1_sweep_shadow + delta
        }
    }

    #[inline]
    pub const fn apu_volume_left(&self) -> u8 {
        (self.nr5[0] & 0b0111_0000) >> 4
    }

    #[inline]
    pub const fn apu_volume_right(&self) -> u8 {
        self.nr5[0] & 0b0000_0111
    }

    #[inline]
    pub const fn apu_status_sq1(&self) -> bool {
        self.sq1_enabled
    }

    #[inline]
    pub const fn apu_enable_sq1_left(&self) -> bool {
        ((self.nr5[1] & 0b0001_0000) >> 4) != 0
    }

    #[inline]
    pub const fn apu_enable_sq1_right(&self) -> bool {
        (self.nr5[1] & 0b0000_0001) != 0
    }

    #[inline]
    pub const fn sq1_dac_power(&self) -> bool {
        (self.nr1[2] & 0b1111_1000) != 0
    }

    #[inline]
    pub const fn sq1_sweep_period(&self) -> u8 {
        (self.nr1[0] & 0b0111_0000) >> 4
    }

    #[inline]
    pub const fn sq1_sweep_negate(&self) -> bool {
        ((self.nr1[0] & 0b0000_1000) >> 3) != 0
    }

    #[inline]
    pub const fn sq1_sweep_shift(&self) -> u8 {
        self.nr1[0] & 0b0000_0111
    }

    #[inline]
    pub const fn sq1_duty(&self) -> u8 {
        (self.nr1[1] & 0b1100_0000) >> 6
    }

    #[inline]
    pub const fn sq1_length_load(&self) -> u8 {
        self.nr1[1] & 0b0011_1111
    }

    #[inline]
    pub const fn sq1_env_volume(&self) -> u8 {
        self.nr1[2] >> 4
    }

    #[inline]
    pub const fn sq1_env_add(&self) -> bool {
        ((self.nr1[2] & 0b0000_1000) >> 3) != 0
    }

    #[inline]
    pub const fn sq1_env_period(&self) -> u8 {
        self.nr1[2] & 0b0000_0111
    }

    #[inline]
    pub const fn sq1_frequency_lsb(&self) -> u8 {
        self.nr1[3]
    }

    #[inline]
    pub const fn sq1_trigger(&self) -> bool {
        (self.nr1[4] >> 7) != 0
    }

    #[inline]
    pub const fn sq1_length_enable(&self) -> bool {
        ((self.nr1[4] & 0b0100_0000) >> 6) != 0
    }

    #[inline]
    pub const fn sq1_frequency_msb(&self) -> u8 {
        self.nr1[4] & 0b0000_0111
    }

    #[inline]
    pub const fn sq1_frequency(&self) -> u16 {
        ((self.sq1_frequency_msb() as u16) << 8) | (self.sq1_frequency_lsb() as u16)
    }

    #[inline]
    pub fn sq1_output(&self) -> u8 {
        if !self.sq1_enabled {
            return 0;
        }

        let pattern = DUTY_PATTERNS[self.sq1_duty() as usize];

        let mask = 1u8 << self.sq1_duty_pos;

        if pattern & mask != 0 { 1 } else { 0 }
    }

    // SQ2
    #[inline]
    pub const fn sq2_duty(&self) -> u8 {
        (self.nr2[0] & 0b1100_0000) >> 6
    }

    #[inline]
    pub const fn sq2_frequency(&self) -> u16 {
        (((self.nr2[3] & 0b0000_0111) as u16) << 8) | (self.nr2[2] as u16)
    }

    #[inline]
    pub const fn sq2_dac_power(&self) -> bool {
        (self.nr2[1] & 0b1111_1000) != 0
    }

    #[inline]
    pub const fn sq2_length_load(&self) -> u8 {
        self.nr2[0] & 0b0011_1111
    }

    #[inline]
    pub const fn sq2_length_enable(&self) -> bool {
        (self.nr2[3] & 0b0100_0000) != 0
    }

    #[inline]
    pub const fn sq2_env_volume(&self) -> u8 {
        self.nr2[1] >> 4
    }

    #[inline]
    pub const fn sq2_env_add(&self) -> bool {
        ((self.nr2[1] & 0b0000_1000) >> 3) != 0
    }

    #[inline]
    pub const fn sq2_env_period(&self) -> u8 {
        self.nr2[1] & 0b0000_0111
    }

    #[inline]
    pub fn sq2_output(&self) -> u8 {
        if !self.sq2_enabled {
            return 0;
        }

        let pattern = DUTY_PATTERNS[self.sq2_duty() as usize];

        let mask = 1u8 << self.sq2_duty_pos;

        if pattern & mask != 0 { 1 } else { 0 }
    }

    // NOISE

    #[inline]
    pub const fn noise_dac_power(&self) -> bool {
        (self.nr4[2] & 0b1111_1000) != 0
    }

    #[inline]
    pub const fn noise_length_load(&self) -> u8 {
        self.nr4[1] & 0b0011_1111
    }

    #[inline]
    pub const fn noise_length_enable(&self) -> bool {
        (self.nr4[4] & 0b0100_0000) != 0
    }

    #[inline]
    pub const fn noise_env_volume(&self) -> u8 {
        self.nr4[2] >> 4
    }

    #[inline]
    pub const fn noise_env_add(&self) -> bool {
        (self.nr4[2] & 0b0000_1000) != 0
    }

    #[inline]
    pub const fn noise_env_period(&self) -> u8 {
        self.nr4[2] & 0b0000_0111
    }

    #[inline]
    pub const fn noise_clock_shift(&self) -> u8 {
        self.nr4[3] >> 4
    }

    #[inline]
    pub const fn noise_width_mode(&self) -> bool {
        (self.nr4[3] & 0b0000_1000) != 0
    }

    #[inline]
    pub const fn noise_divisor_code(&self) -> u8 {
        self.nr4[3] & 0b0000_0111
    }

    #[inline]
    pub const fn noise_period(&self) -> u32 {
        const DIVISORS: [u32; 8] = [8, 16, 32, 48, 64, 80, 96, 112];

        DIVISORS[self.noise_divisor_code() as usize] << self.noise_clock_shift()
    }

    #[inline]
    pub const fn noise_output(&self) -> u8 {
        if !self.noise_enabled {
            return 0;
        }

        if self.noise_lfsr & 1 == 0 { 1 } else { 0 }
    }

    // WAVE
    #[inline]
    pub const fn wave_dac_power(&self) -> bool {
        (self.nr3[0] & 0b1000_0000) != 0
    }

    #[inline]
    pub const fn wave_length_load(&self) -> u8 {
        self.nr3[1]
    }

    #[inline]
    pub const fn wave_volume_code(&self) -> u8 {
        (self.nr3[2] & 0b0110_0000) >> 5
    }

    #[inline]
    pub const fn wave_frequency(&self) -> u16 {
        (((self.nr3[4] & 0b0000_0111) as u16) << 8) | (self.nr3[3] as u16)
    }

    #[inline]
    pub const fn wave_length_enable(&self) -> bool {
        (self.nr3[4] & 0b0100_0000) != 0
    }

    #[inline]
    pub fn wave_output(&self) -> u8 {
        if !self.wave_enabled {
            return 0;
        }

        let byte = self.wave_ram[(self.wave_pos / 2) as usize];
        let nibble = if self.wave_pos.is_multiple_of(2) {
            byte >> 4
        } else {
            byte & 0x0F
        };

        match self.wave_volume_code() {
            0 => 0,
            code => nibble >> (code - 1),
        }
    }
}

impl Default for Apu {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn apu() -> Apu {
        Apu::new()
    }

    // --------------------------------------------------
    // Register read/write tests
    // --------------------------------------------------

    #[test]
    fn test_default_register_values() {
        let apu = apu();

        for address in [
            0xFF10, 0xFF11, 0xFF12, 0xFF13, 0xFF14, 0xFF16, 0xFF17, 0xFF18, 0xFF19, 0xFF1A, 0xFF1B,
            0xFF1C, 0xFF1D, 0xFF1E, 0xFF20, 0xFF21, 0xFF22, 0xFF23,
        ] {
            assert_eq!(apu.read(address), 0, "Address {address:#06X}");
        }

        assert_eq!(apu.read(0xFF24), 0x77);
        assert_eq!(apu.read(0xFF25), 0xF3);
        assert_eq!(apu.read(0xFF26), 0xF0);
    }

    #[test]
    fn test_write_and_read_all_sound_registers() {
        let mut apu = apu();

        let registers = [
            0xFF10, 0xFF11, 0xFF12, 0xFF13, 0xFF14, 0xFF16, 0xFF17, 0xFF18, 0xFF19, 0xFF1A, 0xFF1B,
            0xFF1C, 0xFF1D, 0xFF1E, 0xFF20, 0xFF21, 0xFF22, 0xFF23, 0xFF24, 0xFF25,
        ];

        for (i, address) in registers.iter().enumerate() {
            let value = (i as u8).wrapping_mul(13).wrapping_add(7);

            apu.write(*address, value);

            assert_eq!(
                apu.read(*address),
                value,
                "Failed at register {address:#06X}"
            );
        }
    }

    #[test]
    fn test_unknown_register_reads_ff() {
        let apu = apu();

        assert_eq!(apu.read(0xFF0F), 0xFF);
        assert_eq!(apu.read(0xFF15), 0xFF);
        assert_eq!(apu.read(0xFF1F), 0xFF);
        assert_eq!(apu.read(0xFF27), 0xFF);
    }

    #[test]
    fn test_unknown_register_writes_are_ignored() {
        let mut apu = apu();

        apu.write(0xFF15, 0x42);
        apu.write(0xFF1F, 0x42);
        apu.write(0xFF27, 0x42);

        assert_eq!(apu.read(0xFF15), 0xFF);
        assert_eq!(apu.read(0xFF1F), 0xFF);
        assert_eq!(apu.read(0xFF27), 0xFF);
    }

    // --------------------------------------------------
    // Wave RAM tests
    // --------------------------------------------------

    #[test]
    fn test_wave_ram_read_write() {
        let mut apu = apu();

        for i in 0..16 {
            let address = 0xFF30 + i;
            let value = (i * 17) as u8;

            apu.write(address, value);

            assert_eq!(apu.read(address), value);
        }
    }

    #[test]
    fn test_wave_ram_boundaries() {
        let mut apu = apu();

        apu.write(0xFF30, 0xAB);
        apu.write(0xFF3F, 0xCD);

        assert_eq!(apu.read(0xFF30), 0xAB);
        assert_eq!(apu.read(0xFF3F), 0xCD);
    }

    // --------------------------------------------------
    // Master volume tests
    // --------------------------------------------------

    #[test]
    fn test_left_volume() {
        let mut apu = apu();

        apu.write(0xFF24, 0b0111_0000);

        assert_eq!(apu.apu_volume_left(), 7);

        apu.write(0xFF24, 0b0011_0000);

        assert_eq!(apu.apu_volume_left(), 3);
    }

    #[test]
    fn test_right_volume() {
        let mut apu = apu();

        apu.write(0xFF24, 0b0000_0111);

        assert_eq!(apu.apu_volume_right(), 7);

        apu.write(0xFF24, 0b0000_0011);

        assert_eq!(apu.apu_volume_right(), 3);
    }

    // --------------------------------------------------
    // Channel routing tests
    // --------------------------------------------------

    #[test]
    fn test_square1_left_routing() {
        let mut apu = apu();

        apu.write(0xFF25, 0b0001_0000);

        assert!(apu.apu_enable_sq1_left());
        assert!(!apu.apu_enable_sq1_right());
    }

    #[test]
    fn test_square1_right_routing() {
        let mut apu = apu();

        apu.write(0xFF25, 0b0000_0001);

        assert!(!apu.apu_enable_sq1_left());
        assert!(apu.apu_enable_sq1_right());
    }

    #[test]
    fn test_square1_status() {
        let mut apu = apu();

        assert!(!apu.apu_status_sq1());

        apu.write(0xFF12, 0xF0);
        apu.write(0xFF14, 0x80);

        assert!(apu.apu_status_sq1());
    }

    // --------------------------------------------------
    // Square 1 DAC tests
    // --------------------------------------------------

    #[test]
    fn test_square1_dac_power() {
        let mut apu = apu();

        assert!(!apu.sq1_dac_power());

        apu.write(0xFF12, 0b0000_1000);

        assert!(apu.sq1_dac_power());

        apu.write(0xFF12, 0b0000_0111);

        assert!(!apu.sq1_dac_power());
    }

    // --------------------------------------------------
    // Sweep tests
    // --------------------------------------------------

    #[test]
    fn test_sweep_period() {
        let mut apu = apu();

        apu.write(0xFF10, 0b0111_0000);

        assert_eq!(apu.sq1_sweep_period(), 7);
    }

    #[test]
    fn test_sweep_negate() {
        let mut apu = apu();

        apu.write(0xFF10, 0b0000_1000);

        assert!(apu.sq1_sweep_negate());

        apu.write(0xFF10, 0);

        assert!(!apu.sq1_sweep_negate());
    }

    #[test]
    fn test_sweep_shift() {
        let mut apu = apu();

        apu.write(0xFF10, 0b0000_0111);

        assert_eq!(apu.sq1_sweep_shift(), 7);
    }

    // --------------------------------------------------
    // Envelope tests
    // --------------------------------------------------

    #[test]
    fn test_envelope_volume() {
        let mut apu = apu();

        apu.write(0xFF12, 0b1010_0000);

        assert_eq!(apu.sq1_env_volume(), 10);
    }

    #[test]
    fn test_envelope_add() {
        let mut apu = apu();

        apu.write(0xFF12, 0b0000_1000);

        assert!(apu.sq1_env_add());

        apu.write(0xFF12, 0);

        assert!(!apu.sq1_env_add());
    }

    #[test]
    fn test_envelope_period() {
        let mut apu = apu();

        apu.write(0xFF12, 0b0000_0111);

        assert_eq!(apu.sq1_env_period(), 7);
    }

    // --------------------------------------------------
    // Duty and length tests
    // --------------------------------------------------

    #[test]
    fn test_square1_duty() {
        let mut apu = apu();

        for duty in 0..4 {
            apu.write(0xFF11, duty << 6);

            assert_eq!(apu.sq1_duty(), duty);
        }
    }

    #[test]
    fn test_square1_length_load() {
        let mut apu = apu();

        apu.write(0xFF11, 0b0011_1111);

        assert_eq!(apu.sq1_length_load(), 63);
    }

    #[test]
    fn test_square1_length_enable() {
        let mut apu = apu();

        apu.write(0xFF14, 0b0100_0000);

        assert!(apu.sq1_length_enable());

        apu.write(0xFF14, 0);

        assert!(!apu.sq1_length_enable());
    }

    // --------------------------------------------------
    // Frequency and trigger tests
    // --------------------------------------------------

    #[test]
    fn test_square1_frequency_lsb() {
        let mut apu = apu();

        apu.write(0xFF13, 0xAB);

        assert_eq!(apu.sq1_frequency_lsb(), 0xAB);
    }

    #[test]
    fn test_square1_frequency_msb() {
        let mut apu = apu();

        apu.write(0xFF14, 0x05);

        assert_eq!(apu.sq1_frequency_msb(), 5);
    }

    #[test]
    fn test_square1_frequency_combination() {
        let mut apu = apu();

        apu.write(0xFF13, 0xAB);
        apu.write(0xFF14, 0x05);

        assert_eq!(apu.sq1_frequency(), 0x05AB);
    }

    #[test]
    fn test_square1_frequency_ignores_unused_bits() {
        let mut apu = apu();

        apu.write(0xFF13, 0x34);
        apu.write(0xFF14, 0xF8);

        assert_eq!(apu.sq1_frequency(), 0x0034);
    }

    #[test]
    fn test_square1_trigger() {
        let mut apu = apu();

        assert!(!apu.sq1_trigger());

        apu.write(0xFF14, 0x80);

        assert!(apu.sq1_trigger());

        apu.write(0xFF14, 0);

        assert!(!apu.sq1_trigger());
    }

    // --------------------------------------------------
    // Clone and debug tests
    // --------------------------------------------------

    #[test]
    fn test_clone_preserves_registers() {
        let mut original = apu();

        original.write(0xFF12, 0xF3);
        original.write(0xFF30, 0xAB);

        let cloned = original.clone();

        assert_eq!(cloned.read(0xFF12), 0xF3);
        assert_eq!(cloned.read(0xFF30), 0xAB);
    }

    #[test]
    fn test_constants() {
        assert_eq!(APU_SAMPLE_RATE, 48_000);
        assert_eq!(CPU_CLOCK, 4_194_304);
    }

    #[test]
    fn sq2_tick_advances_every_four_ticks() {
        let mut apu = Apu::new();

        apu.write(0xFF17, 0xF0);
        apu.write(0xFF18, 0xFF);
        apu.write(0xFF19, 0x87);

        assert_eq!(apu.sq2_duty_pos, 0);

        for _ in 0..3 {
            apu.tick();
        }

        assert_eq!(apu.sq2_duty_pos, 0);

        apu.tick();

        assert_eq!(apu.sq2_duty_pos, 1);
    }

    #[test]
    fn sq1_tick_advances_every_four_ticks() {
        let mut apu = Apu::new();

        apu.write(0xFF12, 0xF0);
        apu.write(0xFF13, 0xFF);
        apu.write(0xFF14, 0x87); // SQ1: trigger, freq 0x7FF (period 4)
        apu.write(0xFF18, 0x00);
        apu.write(0xFF19, 0x80); // SQ2: trigger, freq 0 (period 8192)

        for _ in 0..8 {
            apu.tick();
        }

        assert_eq!(apu.sq1_duty_pos, 2);
    }

    #[test]
    fn sq2_output_follows_duty_pattern() {
        let mut apu = Apu::new();

        apu.write(0xFF16, 0b1000_0000); // Duty 2
        apu.write(0xFF17, 0xF0); // DAC on
        apu.write(0xFF18, 0xFF);
        apu.write(0xFF19, 0x87); // Trigger

        assert_eq!(apu.sq2_output(), 1); // Position 0

        for _ in 0..4 {
            apu.tick();
        }

        assert_eq!(apu.sq2_output(), 0); // Position 1
    }

    #[test]
    fn generates_audio_samples_at_48khz() {
        let mut apu = Apu::new();

        for _ in 0..CPU_CLOCK {
            apu.tick();
        }

        assert_eq!(apu.take_samples().len(), APU_SAMPLE_RATE as usize * 2)
    }

    #[test]
    fn sq1_trigger_with_dac_off_stays_disabled() {
        let mut apu = Apu::new();

        apu.write(0xFF14, 0x80);

        assert!(!apu.sq1_enabled);
    }

    #[test]
    fn sq1_trigger_with_dac_on_enables() {
        let mut apu = Apu::new();

        apu.write(0xFF12, 0xF0);
        apu.write(0xFF14, 0x80);

        assert!(apu.sq1_enabled);
    }

    #[test]
    fn sq1_dac_off_disables_running_channel() {
        let mut apu = Apu::new();

        apu.write(0xFF12, 0xF0);
        apu.write(0xFF14, 0x80);
        assert!(apu.sq1_enabled);

        apu.write(0xFF12, 0x00);
        assert!(!apu.sq1_enabled);
    }

    #[test]
    fn sq2_trigger_with_dac_off_stays_disabled() {
        let mut apu = Apu::new();

        apu.write(0xFF19, 0x80);

        assert!(!apu.sq2_enabled);
    }

    #[test]
    fn sq2_trigger_with_dac_on_enables() {
        let mut apu = Apu::new();

        apu.write(0xFF17, 0xF0);
        apu.write(0xFF19, 0x80);

        assert!(apu.sq2_enabled);
    }

    #[test]
    fn sq2_dac_off_disables_running_channel() {
        let mut apu = Apu::new();

        apu.write(0xFF17, 0xF0);
        apu.write(0xFF19, 0x80);
        assert!(apu.sq2_enabled);

        apu.write(0xFF17, 0x00);
        assert!(!apu.sq2_enabled);
    }

    #[test]
    fn sq1_length_expires_channel() {
        let mut apu = Apu::new();

        apu.write(0xFF12, 0xF0);
        apu.write(0xFF11, 0x3F); // length counter = 1
        apu.write(0xFF14, 0xC0); // trigger + length enable
        assert!(apu.sq1_enabled);

        for _ in 0..8192 {
            apu.tick(); // step 0 clocks length
        }

        assert!(!apu.sq1_enabled);
    }

    #[test]
    fn sq1_length_disabled_keeps_playing() {
        let mut apu = Apu::new();

        apu.write(0xFF12, 0xF0);
        apu.write(0xFF11, 0x3F);
        apu.write(0xFF14, 0x80); // trigger, length NOT enabled

        for _ in 0..(8192 * 8) {
            apu.tick();
        }

        assert!(apu.sq1_enabled);
    }

    #[test]
    fn sq1_trigger_reloads_zero_length() {
        let mut apu = Apu::new();

        apu.write(0xFF12, 0xF0);
        apu.write(0xFF14, 0x80);

        assert_eq!(apu.sq1_length, 64);
    }

    #[test]
    fn sq2_length_expires_channel() {
        let mut apu = Apu::new();

        apu.write(0xFF17, 0xF0);
        apu.write(0xFF16, 0x3F);
        apu.write(0xFF19, 0xC0);
        assert!(apu.sq2_enabled);

        for _ in 0..8192 {
            apu.tick();
        }

        assert!(!apu.sq2_enabled);
    }

    #[test]
    fn sq2_length_disabled_keeps_playing() {
        let mut apu = Apu::new();

        apu.write(0xFF17, 0xF0);
        apu.write(0xFF16, 0x3F);
        apu.write(0xFF19, 0x80);

        for _ in 0..(8192 * 8) {
            apu.tick();
        }

        assert!(apu.sq2_enabled);
    }

    #[test]
    fn sq2_trigger_reloads_zero_length() {
        let mut apu = Apu::new();

        apu.write(0xFF17, 0xF0);
        apu.write(0xFF19, 0x80);

        assert_eq!(apu.sq2_length, 64);
    }

    #[test]
    fn envelope_period_zero_keeps_volume() {
        let mut apu = Apu::new();

        apu.write(0xFF12, 0xF0); // volume 15, period 0
        apu.write(0xFF14, 0x80);

        for _ in 0..(8192 * 8 * 3) {
            apu.tick();
        }

        assert_eq!(apu.sq1_volume, 15);
    }

    #[test]
    fn sq1_envelope_decreases_volume() {
        let mut apu = Apu::new();

        apu.write(0xFF12, 0xF1); // volume 15, decrease, period 1
        apu.write(0xFF14, 0x80);

        for _ in 0..(8192 * 8) {
            apu.tick(); // step 7 clocks the envelope once
        }

        assert_eq!(apu.sq1_volume, 14);
    }

    #[test]
    fn sq1_envelope_stops_at_zero() {
        let mut apu = Apu::new();

        apu.write(0xFF12, 0x11); // volume 1, decrease, period 1
        apu.write(0xFF14, 0x80);

        for _ in 0..(8192 * 8 * 3) {
            apu.tick();
        }

        assert_eq!(apu.sq1_volume, 0);
    }

    #[test]
    fn sq1_envelope_stops_at_fifteen() {
        let mut apu = Apu::new();

        apu.write(0xFF12, 0xF9); // volume 15, add, period 1
        apu.write(0xFF14, 0x80);

        for _ in 0..(8192 * 8 * 2) {
            apu.tick();
        }

        assert_eq!(apu.sq1_volume, 15);
    }

    #[test]
    fn sq2_envelope_decreases_volume() {
        let mut apu = Apu::new();

        apu.write(0xFF17, 0xF1);
        apu.write(0xFF19, 0x80);

        for _ in 0..(8192 * 8) {
            apu.tick();
        }

        assert_eq!(apu.sq2_volume, 14);
    }

    #[test]
    fn volume_zero_channel_is_silent() {
        let mut apu = Apu::new();

        apu.write(0xFF12, 0x08); // volume 0, add mode keeps the DAC on
        apu.write(0xFF13, 0xFF);
        apu.write(0xFF14, 0x87);

        for _ in 0..CPU_CLOCK {
            apu.tick();
        }

        assert!(apu.take_samples().iter().all(|&s| s == 0.0));
    }

    #[test]
    fn sweep_up_raises_frequency() {
        let mut apu = Apu::new();

        apu.write(0xFF10, 0x11); // period 1, add, shift 1
        apu.write(0xFF12, 0xF0);
        apu.write(0xFF13, 0x00);
        apu.write(0xFF14, 0x84); // trigger, freq 0x400

        for _ in 0..(8192 * 3) {
            apu.tick(); // first sweep clock is step 2
        }

        assert_eq!(apu.sq1_frequency(), 0x600);
    }

    #[test]
    fn sweep_down_lowers_frequency() {
        let mut apu = Apu::new();

        apu.write(0xFF10, 0x19); // period 1, negate, shift 1
        apu.write(0xFF12, 0xF0);
        apu.write(0xFF13, 0x00);
        apu.write(0xFF14, 0x84);

        for _ in 0..(8192 * 3) {
            apu.tick();
        }

        assert_eq!(apu.sq1_frequency(), 0x200);
    }

    #[test]
    fn sweep_overflow_on_trigger_disables_channel() {
        let mut apu = Apu::new();

        apu.write(0xFF10, 0x11);
        apu.write(0xFF12, 0xF0);
        apu.write(0xFF13, 0xFF);
        apu.write(0xFF14, 0x87); // freq 0x7FF

        assert!(!apu.sq1_enabled);
    }

    #[test]
    fn sweep_second_check_disables_channel_early() {
        let mut apu = Apu::new();

        apu.write(0xFF10, 0x11);
        apu.write(0xFF12, 0xF0);
        apu.write(0xFF13, 0x00);
        apu.write(0xFF14, 0x85); // freq 0x500: 1920 now, 2880 after the next step
        assert!(apu.sq1_enabled);

        for _ in 0..(8192 * 3) {
            apu.tick();
        }

        assert_eq!(apu.sq1_frequency(), 0x780);
        assert!(!apu.sq1_enabled);
    }

    #[test]
    fn sweep_period_zero_keeps_frequency() {
        let mut apu = Apu::new();

        apu.write(0xFF10, 0x01); // period 0, add, shift 1
        apu.write(0xFF12, 0xF0);
        apu.write(0xFF13, 0x00);
        apu.write(0xFF14, 0x84);

        for _ in 0..(8192 * 8 * 3) {
            apu.tick();
        }

        assert_eq!(apu.sq1_frequency(), 0x400);
        assert!(apu.sq1_enabled);
    }

    #[test]
    fn sweep_writeback_keeps_length_enable() {
        let mut apu = Apu::new();

        apu.write(0xFF10, 0x11);
        apu.write(0xFF12, 0xF0);
        apu.write(0xFF13, 0x00);
        apu.write(0xFF14, 0xC4); // trigger + length enable, freq 0x400

        for _ in 0..(8192 * 3) {
            apu.tick();
        }

        assert!(apu.sq1_length_enable());
    }

    // --------------------------------------------------
    // Wave channel tests
    // --------------------------------------------------

    #[test]
    fn wave_length_load_is_256_minus_value() {
        let mut apu = Apu::new();

        apu.write(0xFF1B, 0x00);
        assert_eq!(apu.wave_length, 256);

        apu.write(0xFF1B, 0xFF);
        assert_eq!(apu.wave_length, 1);
    }

    #[test]
    fn wave_trigger_with_dac_off_stays_disabled() {
        let mut apu = Apu::new();

        apu.write(0xFF1E, 0x80);

        assert!(!apu.wave_enabled);
    }

    #[test]
    fn wave_trigger_with_dac_on_enables() {
        let mut apu = Apu::new();

        apu.write(0xFF1A, 0x80);
        apu.write(0xFF1E, 0x80);

        assert!(apu.wave_enabled);
    }

    #[test]
    fn wave_dac_off_disables_running_channel() {
        let mut apu = Apu::new();

        apu.write(0xFF1A, 0x80);
        apu.write(0xFF1E, 0x80);
        assert!(apu.wave_enabled);

        apu.write(0xFF1A, 0x00);
        assert!(!apu.wave_enabled);
    }

    #[test]
    fn wave_trigger_reloads_zero_length() {
        let mut apu = Apu::new();

        apu.write(0xFF1A, 0x80);
        apu.write(0xFF1E, 0x80);

        assert_eq!(apu.wave_length, 256);
    }

    #[test]
    fn wave_trigger_resets_position() {
        let mut apu = Apu::new();

        apu.write(0xFF1A, 0x80);
        apu.write(0xFF1D, 0xFF);
        apu.write(0xFF1E, 0x87); // period 2
        for _ in 0..6 {
            apu.tick();
        }
        assert_ne!(apu.wave_pos, 0);

        apu.write(0xFF1E, 0x87); // retrigger
        assert_eq!(apu.wave_pos, 0);
    }

    #[test]
    fn wave_tick_advances_every_two_ticks_at_max_frequency() {
        let mut apu = Apu::new();

        apu.write(0xFF1A, 0x80);
        apu.write(0xFF1D, 0xFF);
        apu.write(0xFF1E, 0x87); // freq 0x7FF: period (2048 - 2047) * 2 = 2

        assert_eq!(apu.wave_pos, 0);

        apu.tick();
        assert_eq!(apu.wave_pos, 0);

        apu.tick();
        assert_eq!(apu.wave_pos, 1);
    }

    #[test]
    fn wave_position_wraps_after_32_steps() {
        let mut apu = Apu::new();

        apu.write(0xFF1A, 0x80);
        apu.write(0xFF1D, 0xFF);
        apu.write(0xFF1E, 0x87); // period 2

        for _ in 0..62 {
            apu.tick();
        }
        assert_eq!(apu.wave_pos, 31);

        for _ in 0..2 {
            apu.tick();
        }
        assert_eq!(apu.wave_pos, 0);
    }

    #[test]
    fn wave_reads_high_nibble_first() {
        let mut apu = Apu::new();

        apu.write(0xFF30, 0xAB);
        apu.write(0xFF1A, 0x80);
        apu.write(0xFF1C, 0b0010_0000); // volume code 1 (100%)
        apu.write(0xFF1D, 0xFF);
        apu.write(0xFF1E, 0x87);

        assert_eq!(apu.wave_output(), 0xA); // position 0: high nibble

        for _ in 0..2 {
            apu.tick();
        }

        assert_eq!(apu.wave_output(), 0xB); // position 1: low nibble
    }

    #[test]
    fn wave_volume_codes_shift_the_sample() {
        let mut apu = Apu::new();

        apu.write(0xFF30, 0xF0); // position 0 = 15
        apu.write(0xFF1A, 0x80);
        apu.write(0xFF1E, 0x80);

        apu.write(0xFF1C, 0b0000_0000); // code 0: mute
        assert_eq!(apu.wave_output(), 0);

        apu.write(0xFF1C, 0b0010_0000); // code 1: 100%
        assert_eq!(apu.wave_output(), 15);

        apu.write(0xFF1C, 0b0100_0000); // code 2: 50%
        assert_eq!(apu.wave_output(), 7);

        apu.write(0xFF1C, 0b0110_0000); // code 3: 25%
        assert_eq!(apu.wave_output(), 3);
    }

    #[test]
    fn wave_output_is_zero_when_disabled() {
        let mut apu = Apu::new();

        apu.write(0xFF30, 0xF0);
        apu.write(0xFF1C, 0b0010_0000);

        assert_eq!(apu.wave_output(), 0);
    }

    #[test]
    fn wave_length_expires_channel() {
        let mut apu = Apu::new();

        apu.write(0xFF1A, 0x80);
        apu.write(0xFF1B, 0xFF); // length counter = 1
        apu.write(0xFF1E, 0xC0); // trigger + length enable
        assert!(apu.wave_enabled);

        for _ in 0..8192 {
            apu.tick(); // step 0 clocks length
        }

        assert!(!apu.wave_enabled);
    }

    #[test]
    fn wave_length_disabled_keeps_playing() {
        let mut apu = Apu::new();

        apu.write(0xFF1A, 0x80);
        apu.write(0xFF1B, 0xFF);
        apu.write(0xFF1E, 0x80); // trigger, length NOT enabled

        for _ in 0..(8192 * 8) {
            apu.tick();
        }

        assert!(apu.wave_enabled);
    }

    #[test]
    fn noise_trigger_with_dac_on_enables() {
        let mut apu = Apu::new();

        apu.write(0xFF21, 0xF0);
        apu.write(0xFF23, 0x80);

        assert!(apu.noise_enabled);
        assert_eq!(apu.noise_lfsr, 0x7FFF);
    }

    #[test]
    fn noise_dac_off_disables_channel() {
        let mut apu = Apu::new();

        apu.write(0xFF21, 0xF0);
        apu.write(0xFF23, 0x80);
        assert!(apu.noise_enabled);

        apu.write(0xFF21, 0x00);
        assert!(!apu.noise_enabled);
    }

    #[test]
    fn noise_lfsr_advances_after_eight_ticks() {
        let mut apu = Apu::new();

        apu.write(0xFF21, 0xF0);
        apu.write(0xFF22, 0x00);
        apu.write(0xFF23, 0x80);

        for _ in 0..7 {
            apu.tick();
        }

        assert_eq!(apu.noise_lfsr, 0x7FFF);

        apu.tick();

        assert_eq!(apu.noise_lfsr, 0x3FFF);
    }

    #[test]
    fn nr52_reads_power_and_status_bits() {
        let mut apu = Apu::new();
        assert_eq!(apu.read(0xFF26), 0xF0);

        apu.write(0xFF12, 0xF0);
        apu.write(0xFF14, 0x80);
        assert_eq!(apu.read(0xFF26), 0xF1);
    }

    #[test]
    fn nr52_status_bits_are_read_only() {
        let mut apu = Apu::new();
        apu.write(0xFF26, 0x8F);
        assert_eq!(apu.read(0xFF26), 0xF0);
    }

    #[test]
    fn power_off_clears_registers_and_channels() {
        let mut apu = Apu::new();
        apu.write(0xFF12, 0xF0);
        apu.write(0xFF14, 0x80);
        apu.write(0xFF24, 0x55);
        assert!(apu.sq1_enabled);

        apu.write(0xFF26, 0x00);

        assert!(!apu.sq1_enabled);
        assert_eq!(apu.read(0xFF12), 0);
        assert_eq!(apu.read(0xFF24), 0);
        assert_eq!(apu.read(0xFF25), 0);
        assert_eq!(apu.read(0xFF26), 0x70);
    }

    #[test]
    fn writes_are_ignored_while_powered_off() {
        let mut apu = Apu::new();
        apu.write(0xFF26, 0x00);

        apu.write(0xFF12, 0xF0);
        apu.write(0xFF24, 0x77);
        assert_eq!(apu.read(0xFF12), 0);
        assert_eq!(apu.read(0xFF24), 0);

        apu.write(0xFF26, 0x80);
        apu.write(0xFF12, 0xF0);
        assert_eq!(apu.read(0xFF12), 0xF0);
    }

    #[test]
    fn wave_ram_is_writable_while_powered_off() {
        let mut apu = Apu::new();
        apu.write(0xFF26, 0x00);
        apu.write(0xFF30, 0xAB);
        assert_eq!(apu.read(0xFF30), 0xAB);
    }

    #[test]
    fn power_off_keeps_wave_ram() {
        let mut apu = Apu::new();
        apu.write(0xFF30, 0xAB);
        apu.write(0xFF26, 0x00);
        assert_eq!(apu.read(0xFF30), 0xAB);
    }

    #[test]
    fn power_on_resets_frame_sequencer() {
        let mut apu = Apu::new();
        for _ in 0..(8192 * 3) {
            apu.tick();
        }
        assert_ne!(apu.frame_seq_step, 0);

        apu.write(0xFF26, 0x00);
        apu.write(0xFF26, 0x80);
        assert_eq!(apu.frame_seq_step, 0);
    }

    #[test]
    fn nr51_panning_silences_the_other_side() {
        let mut apu = Apu::new();
        apu.write(0xFF25, 0x01); // SQ1 -> right only
        apu.write(0xFF11, 0x80); // duty 2: position 0 is high
        apu.write(0xFF12, 0xF0);
        apu.write(0xFF14, 0x80);

        assert_eq!(apu.mix_side(true), 0.0);
        assert!(apu.mix_side(false) > 0.0);
    }

    #[test]
    fn nr50_volume_zero_is_quiet_but_not_silent() {
        let mut apu = Apu::new();
        apu.write(0xFF11, 0x80);
        apu.write(0xFF12, 0xF0);
        apu.write(0xFF14, 0x80);

        apu.write(0xFF24, 0x07);
        let loud = apu.mix_side(false);
        apu.write(0xFF24, 0x00);
        let quiet = apu.mix_side(false);

        assert!(quiet > 0.0);
        assert!(quiet < loud);
    }
}
