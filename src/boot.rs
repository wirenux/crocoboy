use std::{
    thread,
    time::{Duration, Instant},
};

use crate::{
    apu::Apu,
    joypad::gamepad_state,
    ppu::{SCREEN_H, SCREEN_W},
};
use font8x8::{BASIC_FONTS, UnicodeFonts};
use gilrs::Gilrs;
use minifb::{Key, Window};

const SCALE: usize = 2;
const HOLD_FRAMES: u32 = 90;
const FADE_STEP_FRAMES: u32 = 8;

const DING_GAP_FRAMES: u32 = 5;

const SKIP_KEYS: [Key; 4] = [Key::Enter, Key::Space, Key::X, Key::Z];

fn skip_pressed(window: &Window, gilrs: &mut Option<Gilrs>) -> bool {
    let pad = gilrs.as_mut().map_or(Default::default(), gamepad_state);
    SKIP_KEYS
        .iter()
        .any(|&k| window.is_key_down(k) || pad.buttons != 0)
}

fn start_note(apu: &mut Apu, freq: u16) {
    apu.write(0xFF10, 0x00); // no sweep
    apu.write(0xFF11, 0x80); // duty 50%
    apu.write(0xFF12, 0xF3); // vol 15, decay, period 3
    apu.write(0xFF13, freq as u8);
    apu.write(0xFF14, 0x80 | (freq >> 8) as u8); // trigger
}

pub fn play(
    window: &mut Window,
    pixels: &mut [u32],
    shades: &[u32; 4],
    name: &str,
    gilrs: &mut Option<Gilrs>,
    push_audio: &mut dyn FnMut(&[f32]),
) {
    let text_w = name.chars().count() * 8 * SCALE;
    let text_h = 8 * SCALE;
    let x = (SCREEN_W as isize - text_w as isize) / 2;
    let target_y = (SCREEN_H as isize - text_h as isize) / 2;
    let start_y = -(text_h as isize);

    let scroll_frames = (target_y - start_y) as u32; // 1 px per frame
    let fade_start = scroll_frames + HOLD_FRAMES;
    let frame_time = Duration::from_secs_f64(70_224.0 / 4_194_304.0);

    let mut apu = Apu::new();

    let mut frame = 0u32;

    let mut next = Instant::now();

    loop {
        if !window.is_open() {
            return;
        }
        if skip_pressed(window, gilrs) {
            break;
        }

        if frame == scroll_frames {
            start_note(&mut apu, 0x783); // 1048 Hz
        } else if frame == scroll_frames + DING_GAP_FRAMES {
            start_note(&mut apu, 0x7C1); // 2080 Hz
        }

        for _ in 0..70_224 {
            apu.tick();
        }
        push_audio(&apu.take_samples());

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

        next += frame_time;
        let now = Instant::now();
        if next > now {
            let wait = next - now;
            if wait > Duration::from_millis(1) {
                thread::sleep(wait - Duration::from_millis(1));
            }
            while Instant::now() < next {
                std::hint::spin_loop();
            }
        } else {
            next = now;
        }
        frame += 1;
    }

    pixels.fill(shades[0]);
    while window.is_open() && skip_pressed(window, gilrs) {
        window
            .update_with_buffer(pixels, SCREEN_W, SCREEN_H)
            .unwrap();
        thread::sleep(frame_time);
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
