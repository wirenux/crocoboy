use std::{thread, time::Duration};

use crate::ppu::{SCREEN_H, SCREEN_W};
use font8x8::{BASIC_FONTS, UnicodeFonts};
use minifb::{Key, Window};

const SCALE: usize = 2;
const HOLD_FRAMES: u32 = 90;
const FADE_STEP_FRAMES: u32 = 8;

pub fn play(window: &mut Window, pixels: &mut [u32], shades: &[u32; 4], name: &str) {
    let text_w = name.chars().count() * 8 * SCALE;
    let text_h = 8 * SCALE;
    let x = (SCREEN_W as isize - text_w as isize) / 2;
    let target_y = (SCREEN_H as isize - text_h as isize) / 2;
    let start_y = -(text_h as isize);

    let scroll_frames = (target_y - start_y) as u32; // 1 px per frame
    let fade_start = scroll_frames + HOLD_FRAMES;
    let frame_time = Duration::from_secs_f64(70_224.0 / 4_194_304.0);

    let mut frame = 0u32;
    loop {
        if !window.is_open() {
            return;
        }
        if [Key::Enter, Key::Space, Key::X, Key::Z, Key::Escape]
            .iter()
            .any(|&k| window.is_key_down(k))
        {
            return; // skip
        }

        let (y, ink) = if frame < scroll_frames {
            (start_y + frame as isize, 3)
        } else if frame < fade_start {
            (target_y, 3)
        } else {
            let step = (frame - fade_start) / FADE_STEP_FRAMES;
            if step > 3 {
                return;
            }
            (target_y, 3 - step as usize)
        };

        pixels.fill(shades[0]);
        draw_text(pixels, x + 1, y + 1, name, shades[ink.saturating_sub(1)]);
        draw_text(pixels, x, y, name, shades[ink]);

        window
            .update_with_buffer(pixels, SCREEN_W, SCREEN_H)
            .unwrap();
        thread::sleep(frame_time);
        frame += 1;
    }
}

fn draw_text(pixels: &mut [u32], x: isize, y: isize, text: &str, color: u32) {
    let mut cursor_x = x;
    for ch in text.chars() {
        if let Some(glyph) = BASIC_FONTS.get(ch) {
            for (row, byte) in glyph.iter().enumerate() {
                for col in 0..8 {
                    if (byte >> col) & 1 == 1 {
                        fill_block(
                            pixels,
                            cursor_x + (col * SCALE) as isize,
                            y + (row * SCALE) as isize,
                            color,
                        );
                    }
                }
            }
        }
        cursor_x += (8 * SCALE) as isize;
    }
}

fn fill_block(pixels: &mut [u32], x: isize, y: isize, color: u32) {
    for dy in 0..SCALE as isize {
        for dx in 0..SCALE as isize {
            let (px, py) = (x + dx, y + dy);
            if px >= 0 && (px as usize) < SCREEN_W && py >= 0 && (py as usize) < SCREEN_H {
                pixels[py as usize * SCREEN_W + px as usize] = color;
            }
        }
    }
}
