use std::{env, fs, path::Path, process};

use crocoboy::{
    bus::Bus,
    cartridge::Cartridge,
    cpu::{self, Cpu},
    ppu::{DEBUG_H, DEBUG_W, SCREEN_H, SCREEN_W},
    state::Reader,
};
use font8x8::{BASIC_FONTS, UnicodeFonts};
use minifb::{Key, Scale, Window, WindowOptions};

const SHADES: [u32; 4] = [0xE0F8D0, 0x88C070, 0x346856, 0x081820];

const ART: &str = r##" _____________
| _"_________ |
||.---------.||
|||         |||
|||         |||
|||         |||
||'---------'/|
| """"""""""` |
| ||  ^^^  () |
|[  ]    ()   |
| ||          |
|     _ _     |
|          :::|
|         .::'/
'""""""""""""`"##;

const W: usize = 16;

fn main() {
    let Some(path) = env::args().nth(1) else {
        eprintln!("Usage: crocoboy <rom.gb>");
        process::exit(1);
    };

    let rom = fs::read(&path).unwrap_or_else(|e| {
        eprintln!("Can't read {path}: {e}");
        process::exit(1)
    });

    let rom_name = Path::new(&path)
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("Unknown")
        .to_string();

    let cart = Cartridge::new(rom).unwrap_or_else(|e| {
        eprintln!("{e}");
        process::exit(1);
    });

    let mbc = mbc_name(cart.cartridge_type());
    let window_title = format!("CrocoBoy - {} ({})", cart.title(), mbc);

    let mut bus = Bus::new(cart);
    let mut cpu = Cpu::new();

    let mut debug_window = Window::new(
        "CrocoBoy - VRAM Viewer",
        DEBUG_W,
        DEBUG_H,
        WindowOptions {
            scale: Scale::X2,
            ..WindowOptions::default()
        },
    )
    .expect("Can't open window");

    let mut window = Window::new(
        &window_title,
        SCREEN_W,
        SCREEN_H,
        WindowOptions {
            scale: Scale::X4,
            ..WindowOptions::default()
        },
    )
    .expect("Can't open window");

    window.set_target_fps(60);

    let mut pixels = vec![0u32; SCREEN_W * SCREEN_H];

    let mut debug_pixels = vec![0u32; DEBUG_W * DEBUG_H];
    let mut show_9c00 = false;

    let mut m_was_down = false;
    let mut save_was_down = false;
    let mut load_was_down = false;

    let mut state_path = Path::new(&path).with_extension("gbstate");

    let mut toast_state: bool = true;
    let mut toast: Option<(String, u32)> = Some((shorten(&rom_name, 18), 180)); // Message, time (in frame, 120 = 2sec (at 60fps))

    while window.is_open() && !window.is_key_down(Key::Escape) {
        let mut dpad = 0u8;
        if window.is_key_down(Key::Right) {
            dpad |= 1 << 0;
        }
        if window.is_key_down(Key::Left) {
            dpad |= 1 << 1;
        }
        if window.is_key_down(Key::Up) {
            dpad |= 1 << 2;
        }
        if window.is_key_down(Key::Down) {
            dpad |= 1 << 3;
        }

        let mut buttons = 0u8;
        if window.is_key_down(Key::X) {
            buttons |= 1 << 0;
        } // A
        if window.is_key_down(Key::Z) {
            buttons |= 1 << 1;
        } // B
        if window.is_key_down(Key::RightShift) {
            buttons |= 1 << 2;
        } // Select
        if window.is_key_down(Key::Enter) {
            buttons |= 1 << 3;
        } // Start

        if bus.joypad.set_state(dpad, buttons) {
            bus.request_interrupt(4);
        }

        let mut elapsed = 0;
        while !bus.ppu.frame_ready && elapsed < 70_224 {
            let cycles = cpu.step(&mut bus);
            bus.tick(cycles);
            elapsed += cycles;
        }
        bus.ppu.frame_ready = false;

        let super_key = (debug_window.is_key_down(Key::LeftSuper)
            || debug_window.is_key_down(Key::RightSuper))
            || (window.is_key_down(Key::LeftSuper) || window.is_key_down(Key::RightSuper));

        let m_down = debug_window.is_key_down(Key::M) || window.is_key_down(Key::M);
        if m_down && !m_was_down {
            show_9c00 = !show_9c00;
        }
        m_was_down = m_down;

        let save_down =
            super_key && (debug_window.is_key_down(Key::S) || window.is_key_down(Key::S));

        if save_down && !save_was_down {
            match save_to_file(&state_path, &cpu, &bus) {
                Ok(()) => toast = Some(("Saved!".to_string(), 120)),
                Err(e) => {
                    eprintln!("{e}");
                    toast = Some(("Save failed".to_string(), 120));
                }
            }
        }
        save_was_down = save_down;

        let load_down =
            super_key && (debug_window.is_key_down(Key::L) || window.is_key_down(Key::L));

        if load_down && !load_was_down {
            match load_from_file(&state_path, &mut cpu, &mut bus) {
                Ok(()) => toast = Some(("Loaded!".to_string(), 120)),
                Err(e) => {
                    eprintln!("{e}");
                    toast = Some(("No saved file!".to_string(), 120));
                }
            }
        }
        load_was_down = load_down;

        if debug_window.is_open() {
            let map_name = if show_9c00 { "9C00" } else { "9800" };
            debug_window.set_title(&format!("CrocoBoy - DEBUG (VRAM - 0x{map_name})",));
            bus.ppu
                .render_vram_debug(&mut debug_pixels, &SHADES, show_9c00, &cpu);
            debug_window
                .update_with_buffer(&debug_pixels, DEBUG_W, DEBUG_H)
                .unwrap();
        }

        for (dst, &shade) in pixels.iter_mut().zip(bus.ppu.framebuffer.iter()) {
            *dst = SHADES[shade as usize];
        }

        if let Some((msg, frames)) = &mut toast {
            draw_toast(&mut pixels, msg);
            *frames -= 1;
        }
        if matches!(toast, Some((_, 0))) {
            toast = None;
        }

        window
            .update_with_buffer(&pixels, SCREEN_W, SCREEN_H)
            .unwrap()
    }
}

fn plot_pixel(buf: &mut [u32], x: isize, y: isize, color: u32) {
    if x >= 0 && x < SCREEN_W as isize && y >= 0 && y < SCREEN_H as isize {
        buf[y as usize * SCREEN_W + x as usize] = color;
    }
}

fn draw_text(buf: &mut [u32], x: usize, y: usize, text: &str, scale: usize, color: u32) {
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
                                plot_pixel(buf, (px + dx) as isize, (py + dy) as isize, color);
                            }
                        }
                    }
                }
            }
        }
        cursor_x += 8 * scale;
    }
}

fn draw_rect(buf: &mut [u32], x: usize, y: usize, w: usize, h: usize, color: u32) {
    for dy in 0..h {
        for dx in 0..w {
            plot_pixel(buf, (x + dx) as isize, (y + dy) as isize, color);
        }
    }
}

fn draw_box(buf: &mut [u32], x: usize, y: usize, w: usize, h: usize, fill: u32, border: u32) {
    draw_rect(buf, x, y, w, h, border);

    if w > 2 && h > 2 {
        draw_rect(buf, x + 1, y + 1, w - 2, h - 2, fill);
    }
}

fn draw_toast(buf: &mut [u32], msg: &str) {
    let scale = 1;
    let pad = 3;
    let text_w = msg.chars().count() * 8 * scale;
    let text_h = 8 * scale;
    let (x, y) = (4, 4);

    draw_box(
        buf,
        x,
        y,
        text_w + pad * 2,
        text_h + pad * 2,
        SHADES[3],
        SHADES[1],
    );

    draw_text(buf, x + pad, y + pad, msg, scale, SHADES[0]);
}

fn shorten(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        s.to_string()
    } else {
        let head: String = s.chars().take(max.saturating_sub(3)).collect();
        format!("{head}...")
    }
}

fn save_to_file(path: &Path, cpu: &Cpu, bus: &Bus) -> std::io::Result<()> {
    let mut data = header();
    cpu.save_state(&mut data);
    bus.save_state(&mut data);
    fs::write(path, data)
}

fn load_from_file(path: &Path, cpu: &mut Cpu, bus: &mut Bus) -> Result<(), String> {
    let data = fs::read(path).map_err(|e| e.to_string())?;
    let skip = header().len();

    let mut expected = Vec::new();
    cpu.save_state(&mut expected);
    bus.save_state(&mut expected);
    if data.len() != skip + expected.len() {
        return Err("Bad state file".into());
    }

    let mut r = Reader::new(&data[skip..]);
    cpu.load_state(&mut r);
    bus.load_state(&mut r);
    Ok(())
}

fn header() -> Vec<u8> {
    let mut h = Vec::new();
    for line in ART
        .lines()
        .chain([concat!("CrocoBoy-V", env!("CARGO_PKG_VERSION"))])
    {
        debug_assert!(line.len() <= W, "art line is to long: {line}");
        h.extend_from_slice(line.as_bytes());
        h.resize(h.len() + W.saturating_sub(line.len()), b' ');
    }
    h
}

fn mbc_name(cart_type: u8) -> &'static str {
    match cart_type {
        0x00 | 0x08 | 0x09 => "ROM only",
        0x01..=0x03 => "MBC1",
        0x05 | 0x06 => "MBC2",
        0x0B..=0x0D => "MMM01",
        0x0F..=0x13 => "MBC3",
        0x19..=0x1E => "MBC5",
        0x20 => "MBC6",
        0x22 => "MBC7",
        0xFC => "Pocket Camera",
        0xFD => "Bandai TAMA5",
        0xFE => "HuC3",
        0xFF => "HuC1",
        _ => "unknown",
    }
}
