use std::{env, fs, process};

use crocoboy::{
    bus::Bus,
    cartridge::Cartridge,
    cpu::Cpu,
    ppu::{DEBUG_H, DEBUG_W, SCREEN_H, SCREEN_W},
};
use minifb::{Key, Scale, Window, WindowOptions};

const SHADES: [u32; 4] = [0xE0F8D0, 0x88C070, 0x346856, 0x081820];

fn main() {
    let Some(path) = env::args().nth(1) else {
        eprintln!("Usage: crocoboy <rom.gb>");
        process::exit(1);
    };

    let rom = fs::read(&path).unwrap_or_else(|e| {
        eprintln!("Can't read {path}: {e}");
        process::exit(1)
    });

    let cart = Cartridge::new(rom).unwrap_or_else(|e| {
        eprintln!("{e}");
        process::exit(1);
    });

    let mbc = mbc_name(cart.cartridge_type());
    let mut window_title = format!("CrocoBoy - {} ({})", cart.title(), mbc);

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

    let mut save: Option<(Cpu, Bus)> = None;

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
            save = Some((cpu.clone(), bus.clone()));
            eprintln!("Saved!"); // TODO: later remplace with a toast on main window
        }
        save_was_down = save_down;

        let load_down =
            super_key && (debug_window.is_key_down(Key::L) || window.is_key_down(Key::L));

        if load_down && !load_was_down {
            // TODO: load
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
        window
            .update_with_buffer(&pixels, SCREEN_W, SCREEN_H)
            .unwrap()
    }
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
