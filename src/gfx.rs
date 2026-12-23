use crate::ppu::{DEBUG_H, DEBUG_W, SCREEN_H, SCREEN_W};
use font8x8::{BASIC_FONTS, UnicodeFonts};

pub const SHADES: [u32; 4] = [0xE0F8D0, 0x88C070, 0x346856, 0x081820];

pub fn plot_pixel(buf: &mut [u32], buf_w: usize, x: isize, y: isize, color: u32) {
    let buf_h = buf.len() / buf_w;
    if x >= 0 && (x as usize) < buf_w && y >= 0 && (y as usize) < buf_h {
        buf[y as usize * buf_w + x as usize] = color;
    }
}

pub fn draw_text(
    buf: &mut [u32],
    buf_w: usize,
    x: usize,
    y: usize,
    text: &str,
    scale: usize,
    color: u32,
) {
    let scale = scale.max(1);
    let mut cursor_x = x;

    for ch in text.chars() {
        if let Some(glyph) = BASIC_FONTS.get(ch) {
            for (row, byte) in glyph.iter().enumerate() {
                for col in 0..8 {
                    if (byte >> col) & 1 == 1 {
                        let px = cursor_x + col * scale;
                        let py = y + row * scale;
                        for dy in 0..scale {
                            for dx in 0..scale {
                                plot_pixel(
                                    buf,
                                    buf_w,
                                    (px + dx) as isize,
                                    (py + dy) as isize,
                                    color,
                                );
                            }
                        }
                    }
                }
            }
        }
        cursor_x += 8 * scale;
    }
}

pub fn draw_rect(
    buf: &mut [u32],
    buf_w: usize,
    x: usize,
    y: usize,
    w: usize,
    h: usize,
    color: u32,
) {
    for dy in 0..h {
        for dx in 0..w {
            plot_pixel(buf, buf_w, (x + dx) as isize, (y + dy) as isize, color);
        }
    }
}

pub fn draw_box(
    buf: &mut [u32],
    buf_w: usize,
    x: usize,
    y: usize,
    w: usize,
    h: usize,
    fill: u32,
    border: u32,
) {
    draw_rect(buf, buf_w, x, y, w, h, border);

    if w > 2 && h > 2 {
        draw_rect(buf, buf_w, x + 1, y + 1, w - 2, h - 2, fill);
    }
}

pub fn draw_toast(buf: &mut [u32], msg: &str) {
    let scale = 1;
    let pad = 3;
    let text_w = msg.chars().count() * 8 * scale;
    let text_h = 8 * scale;
    let (x, y) = (4, 4);

    draw_box(
        buf,
        SCREEN_W,
        x,
        y,
        text_w + pad * 2,
        text_h + pad * 2,
        SHADES[3],
        SHADES[1],
    );

    draw_text(buf, SCREEN_W, x + pad, y + pad, msg, scale, SHADES[0]);
}
