use crate::state::Reader;
use gilrs::{Axis, Button, Gilrs};

#[derive(Clone, Debug)]
pub struct Joypad {
    select: u8,
    dpad: u8,
    buttons: u8,
}

impl Joypad {
    pub fn new() -> Self {
        Self {
            select: 0x30,
            dpad: 0,
            buttons: 0,
        }
    }

    pub fn write(&mut self, value: u8) {
        self.select = value & 0x30;
    }

    pub fn read(&self) -> u8 {
        let mut nibble = 0x0F;
        if self.select & 0x10 == 0 {
            // dpad
            nibble &= !self.dpad;
        }
        if self.select & 0x20 == 0 {
            // button
            nibble &= !self.buttons;
        }
        0xC0 | self.select | nibble
    }

    pub fn set_state(&mut self, dpad: u8, buttons: u8) -> bool {
        let before = self.read() & 0x0F;
        self.dpad = dpad;
        self.buttons = buttons;
        let after = self.read() & 0x0F;
        (before & !after) != 0
    }

    pub fn save_state(&self, out: &mut Vec<u8>) {
        out.extend_from_slice(&[self.select, self.dpad, self.buttons]);
    }

    pub fn load_state(&mut self, r: &mut Reader) {
        self.select = r.u8();
        self.dpad = r.u8();
        self.buttons = r.u8();
    }
}

impl Default for Joypad {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Default)]
pub struct PadState {
    pub dpad: u8,
    pub buttons: u8,
    pub save: bool,
    pub load: bool,
    pub paused: bool,
    pub reset: bool,
    pub turbo: bool,
    pub r_stick: bool,
    pub l_stick: bool,
}

pub fn gamepad_state(girls: &mut Gilrs) -> PadState {
    while girls.next_event().is_some() {}

    let mut out = PadState::default();

    for (_id, pad) in girls.gamepads() {
        let x = pad.value(Axis::LeftStickX);
        let y = pad.value(Axis::LeftStickY);

        if pad.is_pressed(Button::DPadRight) || x > 0.5 {
            out.dpad |= 1 << 0;
        }
        if pad.is_pressed(Button::DPadLeft) || x < -0.5 {
            out.dpad |= 1 << 1;
        }
        if pad.is_pressed(Button::DPadUp) || y > 0.5 {
            out.dpad |= 1 << 2;
        }
        if pad.is_pressed(Button::DPadDown) || y < -0.5 {
            out.dpad |= 1 << 3;
        }

        if pad.is_pressed(Button::East) {
            out.buttons |= 1 << 0;
        }
        if pad.is_pressed(Button::South) {
            out.buttons |= 1 << 1;
        }

        let l_down = pad.is_pressed(Button::LeftTrigger);
        let r_down = pad.is_pressed(Button::RightTrigger);

        if pad.is_pressed(Button::Select) {
            if r_down {
                out.load = true;
            } else {
                out.buttons |= 1 << 2;
            }
        }
        if pad.is_pressed(Button::Start) {
            if r_down {
                out.save = true;
            } else {
                out.buttons |= 1 << 3;
            }
        }

        if l_down && r_down {
            out.paused = !out.paused;
        }

        if pad.is_pressed(Button::West) && r_down {
            out.reset = !out.reset;
        }

        if pad.is_pressed(Button::North) && r_down {
            out.turbo = !out.turbo;
        }

        if pad.is_pressed(Button::LeftThumb) {
            out.l_stick = !out.l_stick;
        }

        if pad.is_pressed(Button::RightThumb) {
            out.r_stick = !out.r_stick;
        }
    }

    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_pressed_reads_all_ones() {
        let j = Joypad::new();
        assert_eq!(j.read(), 0xFF);
    }

    #[test]
    fn dpad_is_visible_only_when_selected() {
        let mut j = Joypad::new();
        j.set_state(0b0001, 0); // Right pressed

        j.write(0x20); // bit 4 = 0: d-pad selected
        assert_eq!(j.read() & 0x0F, 0b1110);

        j.write(0x10); // bit 5 = 0: buttons selected
        assert_eq!(j.read() & 0x0F, 0b1111);
    }

    #[test]
    fn buttons_are_read_when_selected() {
        let mut j = Joypad::new();
        j.set_state(0, 0b1000); // Start pressed
        j.write(0x10);
        assert_eq!(j.read() & 0x0F, 0b0111);
    }

    #[test]
    fn press_requests_an_interrupt_only_once() {
        let mut j = Joypad::new();
        j.write(0x20); // d-pad selected
        assert!(j.set_state(0b0001, 0)); // new press
        assert!(!j.set_state(0b0001, 0)); // still held
        assert!(!j.set_state(0, 0)); // release
    }

    #[test]
    fn unselected_group_does_not_interrupt() {
        let mut j = Joypad::new();
        j.write(0x20); // d-pad selected, buttons not
        assert!(!j.set_state(0, 0b0001)); // A pressed
    }
}
