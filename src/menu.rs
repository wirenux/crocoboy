use crate::gfx::{SHADES, draw_box, draw_rect, draw_text};
use crate::ppu::{SCREEN_H, SCREEN_W};

const MOD_NAME: &str = if cfg!(target_os = "macos") {
    "Cmd"
} else {
    "Ctrl"
};

pub enum MenuAction {
    None,
    Resume,
    Save,
    Load,
    Reset,
    Host,
    Join,
    Quit,
}

pub struct InGameMenu {
    pub open: bool,
    pub cursor: usize,
}

const MENU_ITEM: [&str; 7] = ["Resume", "Save", "Load", "Reset", "Host", "Join", "Quit"];

impl InGameMenu {
    pub fn new() -> Self {
        Self {
            open: false,
            cursor: 0,
        }
    }

    pub fn update(&mut self, up: bool, down: bool, confirm: bool) -> MenuAction {
        if up && self.cursor > 0 {
            self.cursor -= 1;
        }
        if down && self.cursor + 1 < MENU_ITEM.len() {
            self.cursor += 1;
        }
        if confirm {
            return match self.cursor {
                0 => MenuAction::Resume,
                1 => MenuAction::Save,
                2 => MenuAction::Load,
                3 => MenuAction::Reset,
                4 => MenuAction::Host,
                5 => MenuAction::Join,
                _ => MenuAction::Quit,
            };
        }
        MenuAction::None
    }

    pub fn draw(&self, buf: &mut [u32]) {
        const PAD: usize = 8;
        const LINE_H: usize = 10;
        const CURSOR_W: usize = 2;

        let longest = MENU_ITEM
            .iter()
            .map(|s| s.chars().count())
            .max()
            .unwrap_or(0);

        let text_w = (CURSOR_W + longest) * 8;
        let box_w = text_w + PAD * 2;
        let box_h = (MENU_ITEM.len() - 1) * LINE_H + 8 + PAD * 2;

        let x = SCREEN_W.saturating_sub(box_w) / 2;
        let y = SCREEN_H.saturating_sub(box_h) / 2;

        draw_box(buf, SCREEN_W, x, y, box_w, box_h, SHADES[0], SHADES[3]);

        for (i, label) in MENU_ITEM.iter().enumerate() {
            let text = if i == self.cursor {
                format!("> {label}")
            } else {
                format!("  {label}")
            };
            draw_text(
                buf,
                SCREEN_W,
                x + PAD,
                y + PAD + i * LINE_H,
                &text,
                1,
                SHADES[3],
            );
        }
    }
}

impl Default for InGameMenu {
    fn default() -> Self {
        Self::new()
    }
}

pub fn home_menu(buf: &mut [u32]) {
    draw_text(buf, SCREEN_W, 17, 20, "CrocoBoy", 2, SHADES[3]);

    draw_box(buf, SCREEN_W, 16, 52, 128, 64, SHADES[3], SHADES[1]);

    draw_text(buf, SCREEN_W, 28, 64, "No ROM loaded", 1, SHADES[1]);
    draw_text(
        buf,
        SCREEN_W,
        if MOD_NAME == "Cmd" { 34 } else { 32 },
        82,
        &format!("Press {MOD_NAME}+O").to_string(),
        1,
        SHADES[0],
    );
    draw_text(buf, SCREEN_W, 28, 96, "to open a ROM", 1, SHADES[0]);

    draw_text(buf, SCREEN_W, 0, SCREEN_H - 8, "Esc: quit", 1, SHADES[3]);
    draw_text(
        buf,
        SCREEN_W,
        SCREEN_W - 48,
        SCREEN_H - 8,
        &format!("v{}", env!("CARGO_PKG_VERSION")).to_string(),
        1,
        SHADES[3],
    );
}
