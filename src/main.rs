use std::{
    env, fs, io,
    path::{Path, PathBuf},
    process,
    time::{Duration, Instant},
};

use crocoboy::{
    boot,
    bus::Bus,
    cartridge::Cartridge,
    cpu::Cpu,
    gfx::{self, SHADES, draw_box, draw_text, draw_toast},
    joypad::{PadState, gamepad_state},
    lan::{LanLink, Packet, Pending},
    menu::{InGameMenu, MenuAction, home_menu},
    ppu::{DEBUG_H, DEBUG_W, SCREEN_H, SCREEN_W},
    state::Reader,
};

use gilrs::Gilrs;
use minifb::{
    Key::{self},
    MENU_KEY_CTRL, Menu, Scale, Window, WindowOptions,
};

mod audio;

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

const MOD_NAME: &str = if cfg!(target_os = "macos") {
    "Cmd"
} else {
    "Ctrl"
};

const NATIVE_MENU: bool = cfg!(any(target_os = "macos", target_os = "windows"));

const MENU_OPEN: usize = 1;
const MENU_PAUSE: usize = 2;
const MENU_SAVE: usize = 3;
const MENU_LOAD: usize = 4;
const MENU_RESET: usize = 5;

const MENU_MOD: usize = MENU_KEY_CTRL;

const TURBO_SPEED: u32 = 4;

fn main() {
    #![cfg_attr(
        all(target_os = "windows", not(debug_assertions)),
        windows_subsystem = "windows"
    )]

    let args: Vec<String> = env::args().skip(1).collect();

    let headless = args.iter().any(|a| a == "--headless");
    let debug_args = args.iter().any(|a| a == "--debug");

    if args.iter().any(|a| a == "--help") {
        println!(
            "CrocoBoy {}, a Game Boy emulator

USAGE:
    crocoboy [ROM] [OPTIONS]

ARGS:
    [ROM]               Path to a .gb ROM (without it, the menu starts)

OPTIONS:
    --debug             Open the VRAM viewer window
    --headless          Run without windows (needs a ROM)
    --frames <N>        Stop after N frames (freeze in window mode, exit in headless)
    --no-boot           Skip the boot animation
    --host <PORT>       Host a link cable session over LAN
    --join <IP:PORT>    Join a link cable session over LAN
    --help              Print this help

KEYS:
    Arrows              D-pad
    X / Z               A / B
    Enter               Start
    Right Shift         Select
    Escape              Open / close the in-game menu
    P                   Pause / unpause
    N                   Step one frame (pauses)
    T                   Toggle turbo
    G                   Set the program counter (hex address)
    M                   Switch VRAM map (9800 / 9C00) (only with --debug)
    {m}+S / {m}+L       Save / load state
    {m}+R               Reset
    {m}+O               Open a ROM

GAMEPAD:
    D-pad / Left stick  D-pad
    East / South        A / B
    Start / Select      Start / Select
    RT + Start          Save state
    RT + Select         Load state
    RT + West           Reset
    RT + North          Toggle turbo
    LT + RT             Pause / unpause
    L3 + R3             Open / close the in-game menu",
            env!("CARGO_PKG_VERSION"),
            m = MOD_NAME
        );
        process::exit(0);
    }

    let no_boot = args.iter().any(|a| a == "--no-boot");

    let max_frames = args
        .iter()
        .position(|a| a == "--frames")
        .and_then(|i| args.get(i + 1))
        .and_then(|v| v.parse().ok());

    let arg: Option<String> = {
        let mut it = args.iter();
        let mut found = None;
        while let Some(a) = it.next() {
            if a == "--frames" || a == "--host" || a == "--join" {
                it.next();
                continue;
            }
            if a.starts_with("--") {
                continue;
            }
            found = Some(a.clone());
            break;
        }
        found
    };

    if headless && arg.is_none() {
        eprintln!("Usage: crocoboy --headless <rom.gb> [--frames N]");
        process::exit(1);
    }

    let mut in_menu = arg.is_none();

    let rom = match &arg {
        Some(p) => fs::read(p).unwrap_or_else(|e| {
            eprintln!("Can't read {p}: {e}");
            process::exit(1)
        }),
        None => vec![0; 0x8000],
    };

    let rom_name = match &arg {
        Some(p) => Path::new(p)
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("Unknown")
            .to_string(),
        None => "".to_string(),
    };

    let cart = Cartridge::new(rom).unwrap_or_else(|e| {
        eprintln!("{e}");
        process::exit(1);
    });

    let mbc = mbc_name(cart.cartridge_type());
    let window_title = format!("CrocoBoy - {} ({})", cart.title(), mbc);

    let mut bus = Bus::new(cart);
    let mut cpu = Cpu::new();

    #[cfg(target_os = "linux")]
    if std::env::var_os("WAYLAND_DISPLAY").is_some() && std::env::var_os("DISPLAY").is_some() {
        unsafe { std::env::remove_var("WAYLAND_DISPLAY") };
    }

    let flag_value = |name: &str| {
        args.iter()
            .position(|a| a == name)
            .and_then(|i| args.get(i + 1))
            .cloned()
    };

    let mut link: Option<LanLink> = None;

    let mut pending: Option<Pending> = if let Some(port) = flag_value("--host") {
        let port: u16 = port.parse().unwrap_or_else(|_| {
            eprintln!("Invalid port");
            process::exit(1)
        });
        println!("Waiting for a client on port {port}...");
        Some(LanLink::start_host(port))
    } else if let Some(addr) = flag_value("--join") {
        let (ip, port) = addr.rsplit_once(':').unwrap_or_else(|| {
            eprintln!("Use --join <ip>:<port>");
            process::exit(1)
        });
        let port: u16 = port.parse().unwrap_or_else(|_| {
            eprintln!("Invalid port");
            process::exit(1)
        });
        Some(LanLink::start_join(ip, port))
    } else {
        None
    };

    let mut audio = if headless {
        None
    } else {
        Some(audio::AudioPlayer::new())
    };

    let mut debug_window = if headless || !debug_args {
        None
    } else {
        Some(
            Window::new(
                "CrocoBoy - VRAM Viewer",
                DEBUG_W,
                DEBUG_H,
                WindowOptions {
                    scale: Scale::X2,
                    ..WindowOptions::default()
                },
            )
            .expect("Can't open window"),
        )
    };

    let mut window = if headless {
        None
    } else {
        let mut w = Window::new(
            &window_title,
            SCREEN_W,
            SCREEN_H,
            WindowOptions {
                scale: Scale::X4,
                ..WindowOptions::default()
            },
        )
        .expect("Can't open window");

        let mut file_menu = Menu::new("File").unwrap();
        file_menu
            .add_item("Open ROM", MENU_OPEN)
            .shortcut(Key::O, MENU_MOD)
            .build();

        let mut game_menu = Menu::new("Game").unwrap();
        game_menu
            .add_item("Pause", MENU_PAUSE)
            .shortcut(Key::P, MENU_MOD)
            .build();
        game_menu
            .add_item("Save", MENU_SAVE)
            .shortcut(Key::S, MENU_MOD)
            .build();
        game_menu
            .add_item("Load", MENU_LOAD)
            .shortcut(Key::L, MENU_MOD)
            .build();
        game_menu
            .add_item("Reset", MENU_RESET)
            .shortcut(Key::R, MENU_MOD)
            .build();

        w.add_menu(&file_menu);
        w.add_menu(&game_menu);
        Some(w)
    };

    let mut pixels = vec![0u32; SCREEN_W * SCREEN_H];

    let mut debug_pixels = vec![0u32; DEBUG_W * DEBUG_H];
    let mut show_9c00 = false;

    let mut m_was_down = false;
    let mut save_was_down = false;
    let mut load_was_down = false;
    let mut open_was_down = false;
    let mut pause_was_down = false;
    let mut reset_was_down = false;
    let mut n_was_down = false;
    let mut step_requested = false;
    let mut g_was_down = false;

    let mut turbo = false;
    let mut t_was_down = false;

    let mut state_path: Option<PathBuf> =
        arg.as_ref().map(|p| Path::new(p).with_extension("gbstate"));

    let mut toast: Option<(String, u32)> = if !in_menu {
        Some((shorten(&rom_name, 18), 180))
    } else {
        None
    }; // Message, time (in frame, 120 = 2sec (at 60fps))

    let frame_time = Duration::from_secs_f64(70_224.0 / 4_194_304.0);
    let mut next_frame = Instant::now();

    let mut gilrs = Gilrs::new().ok();

    if let Some(w) = window.as_mut() {
        if !no_boot {
            let mut push = |s: &[f32]| {
                if let Some(a) = audio.as_mut() {
                    a.push_samples(s);
                }
            };
            boot::play(w, &mut pixels, &SHADES, "wirenux", &mut gilrs, &mut push);
        }
    }

    let mut frames_run = 0u32;
    let mut fps_timer = Instant::now();
    let mut fps_frames = 0u32;
    let mut fps = 0u32;

    let mut esc_was_down = false;

    let mut pad_save_was_down = false;
    let mut pad_load_was_down = false;
    let mut pad_paused_was_down = false;
    let mut pad_reset_was_down = false;
    let mut pad_turbo_was_down = false;
    let mut pad_menu_combo_was_down = false;

    let mut up_was_down = false;
    let mut dn_was_down = false;
    let mut ent_was_down = false;

    let mut paused = false;

    let mut menu = InGameMenu::new();

    let mut input_mode: Option<&'static str> = None;
    let mut input_buf = String::new();
    let mut input_enter_was_down = false;
    let mut input_esc_was_down = false;

    let mut eat_enter = false;

    loop {
        let pad = gilrs.as_mut().map_or(PadState::default(), gamepad_state);

        if let Some(p) = &pending {
            if let Some(result) = p.poll() {
                pending = None;
                match result {
                    Ok(l) => {
                        link = Some(l);
                        toast = Some(("Link connected!".to_string(), 120));
                    }
                    Err(e) => {
                        eprintln!("Link failed: {e}");
                        toast = Some(("Link failed".to_string(), 120));
                    }
                }
            }
        }

        if let Some(w) = &window {
            if !w.is_open() {
                break;
            }

            let esc_down = w.is_key_down(Key::Escape);
            let pad_combo = pad.l_stick && pad.r_stick;

            if ((esc_down && !esc_was_down) || (pad_combo && !pad_menu_combo_was_down)) && !in_menu
            {
                menu.open = !menu.open;
            }
            esc_was_down = esc_down;
            pad_menu_combo_was_down = pad_combo;
        }

        let frozen = max_frames.is_some_and(|m| frames_run >= m);
        if frozen && headless {
            break;
        }

        let stepping = step_requested;

        if !frozen && (!paused || stepping) && !in_menu && !menu.open && input_mode.is_none() {
            if let Some(w) = &window {
                let mut dpad = 0u8;

                if w.is_key_down(Key::Right) {
                    dpad |= 1 << 0;
                }
                if w.is_key_down(Key::Left) {
                    dpad |= 1 << 1;
                }
                if w.is_key_down(Key::Up) {
                    dpad |= 1 << 2;
                }
                if w.is_key_down(Key::Down) {
                    dpad |= 1 << 3;
                }

                let mut buttons = 0u8;
                if w.is_key_down(Key::X) {
                    buttons |= 1 << 0;
                } // A
                if w.is_key_down(Key::Z) {
                    buttons |= 1 << 1;
                } // B
                if w.is_key_down(Key::RightShift) {
                    buttons |= 1 << 2;
                } // Select
                if eat_enter {
                    if !w.is_key_down(Key::Enter) {
                        eat_enter = false;
                    }
                } else if w.is_key_down(Key::Enter) {
                    buttons |= 1 << 3;
                } // Start

                dpad |= pad.dpad;
                buttons |= pad.buttons;

                if bus.joypad.set_state(dpad, buttons) {
                    bus.request_interrupt(4);
                }
            }

            let frames_this_iter = if stepping {
                1
            } else if turbo {
                TURBO_SPEED
            } else {
                1
            };
            let start = Instant::now();

            for _ in 0..frames_this_iter {
                if max_frames.is_some_and(|m| frames_run >= m) {
                    break;
                }

                run_frame(&mut cpu, &mut bus, &mut link);
                frames_run += 1;

                if let Some(audio) = audio.as_mut() {
                    let samples = bus.apu.take_samples();
                    if !stepping {
                        audio.push_samples(&samples);
                    }
                }

                if turbo && start.elapsed() >= Duration::from_millis(16) {
                    break;
                }
            }
        }
        step_requested = false;

        if let Some(window) = window.as_mut() {
            let menu_id = window.is_menu_pressed(); // BEFORE the closure
            let m_open = menu_id == Some(MENU_OPEN);
            let m_pause = menu_id == Some(MENU_PAUSE);
            let m_save = menu_id == Some(MENU_SAVE);
            let m_load = menu_id == Some(MENU_LOAD);
            let m_reset = menu_id == Some(MENU_RESET);

            let key_down = |k: Key| {
                window.is_key_down(k) || debug_window.as_ref().is_some_and(|d| d.is_key_down(k))
            };

            let super_key = if cfg!(target_os = "macos") {
                key_down(Key::LeftSuper) || key_down(Key::RightSuper)
            } else {
                key_down(Key::LeftCtrl) || key_down(Key::RightCtrl)
            };

            let up_now = key_down(Key::Up) || (pad.dpad & (1 << 2)) != 0;
            let up_pressed = up_now && !up_was_down;
            up_was_down = up_now;

            let dn_now = key_down(Key::Down) || (pad.dpad & (1 << 3)) != 0;
            let down_pressed = dn_now && !dn_was_down;
            dn_was_down = dn_now;

            let ent_now = key_down(Key::Enter) || (pad.buttons & 0b11) != 0;
            let enter_pressed = !eat_enter && ent_now && !ent_was_down;
            ent_was_down = ent_now;

            let m_down = key_down(Key::M);
            if m_down && !m_was_down {
                show_9c00 = !show_9c00;
            }
            m_was_down = m_down;

            let g_down = key_down(Key::G);
            if g_down && !g_was_down && !in_menu && input_mode.is_none() {
                input_mode = Some("pc");
                input_buf = format!("{:04X}", cpu.pc());
                input_enter_was_down = true;
            }
            g_was_down = g_down;

            let t_down = key_down(Key::T);
            let pad_turbo = pad.turbo && !pad_turbo_was_down;
            if (t_down && !t_was_down) || pad_turbo {
                turbo = !turbo;
                toast = Some((
                    if turbo {
                        "Turbo ON".to_string()
                    } else {
                        "Turbo OFF".to_string()
                    },
                    120,
                ));
            }
            t_was_down = t_down;
            pad_turbo_was_down = pad.turbo;

            let pause_down = key_down(Key::P) && !super_key;
            let pad_pause = pad.paused && !pad_paused_was_down;
            if (pause_down && !pause_was_down) || pad_pause || m_pause {
                paused = !paused;
                toast = Some((if paused { "Paused" } else { "Unpaused" }.to_string(), 120));
            }
            pause_was_down = pause_down;
            pad_paused_was_down = pad.paused;

            let n_down = key_down(Key::N);
            if n_down && !n_was_down {
                if !paused {
                    paused = true;
                }
                step_requested = true;
                toast = Some(("Step".to_string(), 30));
            }
            n_was_down = n_down;

            // Cmd+S: save state
            let save_down = !NATIVE_MENU && super_key && key_down(Key::S);
            let pad_save = pad.save && !pad_save_was_down;
            if (save_down && !save_was_down) || pad_save || m_save {
                if let Some(sp) = &state_path {
                    match save_to_file(sp, &cpu, &bus) {
                        Ok(()) => toast = Some(("Saved!".to_string(), 120)),
                        Err(e) => {
                            eprintln!("{e}");
                            toast = Some(("Save failed".to_string(), 120));
                        }
                    }
                } else {
                    toast = Some(("No ROM loaded".to_string(), 120));
                }
            }
            save_was_down = save_down;
            pad_save_was_down = pad.save;

            // Cmd+L: load state
            let load_down = !NATIVE_MENU && super_key && key_down(Key::L);
            let pad_load = pad.load && !pad_load_was_down;
            if (load_down && !load_was_down) || pad_load || m_load {
                if let Some(sp) = &state_path {
                    match load_from_file(sp, &mut cpu, &mut bus) {
                        Ok(()) => toast = Some(("Loaded!".to_string(), 120)),
                        Err(e) => {
                            eprintln!("{e}");
                            toast = Some(("No saved state!".to_string(), 120));
                        }
                    }
                } else {
                    toast = Some(("No ROM loaded".to_string(), 120));
                }
            }
            load_was_down = load_down;
            pad_load_was_down = pad.load;

            let reset_down = !NATIVE_MENU && super_key & key_down(Key::R);
            let pad_reset = pad.reset && !pad_reset_was_down;
            if (reset_down && !reset_was_down) || pad_reset || m_reset {
                bus.reset();
                cpu = Cpu::new();
                paused = false;
                toast = Some(("Reset".to_string(), 120));
            }
            reset_was_down = reset_down;
            pad_reset_was_down = pad.reset;

            // Cmd+O: open a ROM
            let open_down = !NATIVE_MENU && super_key && key_down(Key::O);
            if (open_down && !open_was_down) || m_open {
                in_menu = false;
                let picked = rfd::FileDialog::new()
                    .add_filter("Game Boy ROM", &["gb", "gbc"])
                    .pick_file();

                if let Some(p) = picked {
                    match load_cart(&p) {
                        Ok(cart) => {
                            in_menu = false;
                            let name = p
                                .file_name()
                                .and_then(|n| n.to_str())
                                .unwrap_or("Unknown")
                                .to_string();
                            window.set_title(&format!(
                                "CrocoBoy - {} ({})",
                                cart.title(),
                                mbc_name(cart.cartridge_type())
                            ));
                            state_path = Some(p.with_extension("gbstate"));
                            bus = Bus::new(cart);
                            cpu = Cpu::new();
                            toast = Some((shorten(&name, 18), 180));
                        }
                        Err(e) => {
                            eprintln!("{e}");
                            toast = Some(("Can't open ROM".to_string(), 120));
                        }
                    }
                }
            }
            open_was_down = open_down;

            fps_frames += 1;
            if fps_timer.elapsed() >= Duration::from_secs(1) {
                fps = fps_frames;
                fps_frames = 0;
                fps_timer = Instant::now();
            }

            // debug window
            if let Some(debug_window) = debug_window.as_mut() {
                if debug_window.is_open() {
                    let map_name = if show_9c00 { "9C00" } else { "9800" };
                    debug_window.set_title(&format!("CrocoBoy - DEBUG (VRAM - 0x{map_name})"));
                    bus.ppu
                        .render_vram_debug(&mut debug_pixels, &SHADES, show_9c00, &cpu);

                    let text = format!("{fps} FPS");
                    let box_w = text.len() * 8 + 6;
                    let x = DEBUG_W.saturating_sub(box_w);
                    draw_box(
                        &mut debug_pixels,
                        DEBUG_W,
                        x,
                        0,
                        box_w,
                        14,
                        SHADES[3],
                        SHADES[1],
                    );
                    draw_text(&mut debug_pixels, DEBUG_W, x + 3, 3, &text, 1, SHADES[0]);

                    debug_window
                        .update_with_buffer(&debug_pixels, DEBUG_W, DEBUG_H)
                        .unwrap();
                }
            }

            // main screen
            if in_menu {
                pixels.fill(SHADES[0]);
                home_menu(&mut pixels);
            } else {
                for (dst, &shade) in pixels.iter_mut().zip(bus.ppu.framebuffer.iter()) {
                    *dst = SHADES[shade as usize];
                }
            }

            if let Some(mode) = input_mode {
                let esc_now = window.is_key_down(Key::Escape);
                let enter_now = window.is_key_down(Key::Enter);

                if esc_now && !input_esc_was_down {
                    input_mode = None;
                    menu.open = true; // back to menu
                } else if enter_now && !input_enter_was_down {
                    let val = input_buf.trim().to_string();
                    if mode == "pc" {
                        if let Ok(addr) = u16::from_str_radix(&val, 16) {
                            cpu.set_pc(addr);
                            toast = Some((format!("PC={addr:04X}"), 120));
                            input_mode = None;
                            eat_enter = true;
                        } else {
                            toast = Some(("Invalid hex".to_string(), 120));
                        }
                    } else if mode == "host" {
                        if let Ok(port) = val.parse::<u16>() {
                            pending = Some(LanLink::start_host(port));
                            toast = Some((format!("Hosting on: {port}"), 120));
                            input_mode = None;
                            eat_enter = true;
                        } else {
                            toast = Some(("Invalid port".to_string(), 120));
                        }
                    } else if let Some((ip, p)) = val.rsplit_once(':') {
                        if let Ok(port) = p.parse::<u16>() {
                            pending = Some(LanLink::start_join(ip, port));
                            toast = Some((format!("Joining {val}"), 120));
                            input_mode = None;
                            eat_enter = true;
                        } else {
                            toast = Some(("Invalid port".to_string(), 120));
                        }
                    } else {
                        toast = Some(("Use ip:port".to_string(), 120));
                    }
                } else {
                    let shift =
                        window.is_key_down(Key::LeftShift) || window.is_key_down(Key::RightShift);
                    for k in window.get_keys_pressed(minifb::KeyRepeat::No) {
                        match k {
                            Key::Backspace => {
                                input_buf.pop();
                            }
                            Key::A if mode == "pc" => input_buf.push('A'),
                            Key::B if mode == "pc" => input_buf.push('B'),
                            Key::C if mode == "pc" => input_buf.push('C'),
                            Key::D if mode == "pc" => input_buf.push('D'),
                            Key::E if mode == "pc" => input_buf.push('E'),
                            Key::F if mode == "pc" => input_buf.push('F'),
                            Key::Key0 | Key::NumPad0 => input_buf.push('0'),
                            Key::Key1 | Key::NumPad1 => input_buf.push('1'),
                            Key::Key2 | Key::NumPad2 => input_buf.push('2'),
                            Key::Key3 | Key::NumPad3 => input_buf.push('3'),
                            Key::Key4 | Key::NumPad4 => input_buf.push('4'),
                            Key::Key5 | Key::NumPad5 => input_buf.push('5'),
                            Key::Key6 | Key::NumPad6 => input_buf.push('6'),
                            Key::Key7 | Key::NumPad7 => input_buf.push('7'),
                            Key::Key8 | Key::NumPad8 => input_buf.push('8'),
                            Key::Key9 | Key::NumPad9 => input_buf.push('9'),
                            Key::Period | Key::NumPadDot => input_buf.push('.'),
                            Key::Semicolon if mode == "join" && shift => input_buf.push(':'),
                            _ => {}
                        }
                    }
                }

                input_esc_was_down = esc_now;
                input_enter_was_down = enter_now;

                gfx::draw_input(&mut pixels, &input_buf);
            } else if menu.open {
                match menu.update(up_pressed, down_pressed, enter_pressed) {
                    MenuAction::Resume => menu.open = false,
                    MenuAction::Save => {
                        if let Some(sp) = &state_path {
                            match save_to_file(sp, &cpu, &bus) {
                                Ok(()) => toast = Some(("Saved!".to_string(), 120)),
                                Err(e) => {
                                    eprintln!("{e}");
                                    toast = Some(("Save failed".to_string(), 120));
                                }
                            }
                        }
                        menu.open = false;
                    }
                    MenuAction::Load => {
                        if let Some(sp) = &state_path {
                            match load_from_file(sp, &mut cpu, &mut bus) {
                                Ok(()) => toast = Some(("Loaded!".to_string(), 120)),
                                Err(_) => toast = Some(("No saved state!".to_string(), 120)),
                            }
                        }
                        menu.open = false;
                    }
                    MenuAction::Reset => {
                        bus.reset();
                        cpu = Cpu::new();
                        menu.open = false;
                    }
                    MenuAction::Host => {
                        menu.open = false;
                        input_mode = Some("host");
                        input_buf = "7777".into();
                        input_enter_was_down = window.is_key_down(Key::Enter);
                    }
                    MenuAction::Join => {
                        menu.open = false;
                        input_mode = Some("join");
                        input_buf = "127.0.0.1:7777".into();
                        input_enter_was_down = window.is_key_down(Key::Enter);
                    }
                    MenuAction::Quit => {
                        if confirm_quit(window) {
                            break;
                        }
                        menu.open = false;
                    }
                    MenuAction::None => {}
                }

                if menu.open {
                    menu.draw(&mut pixels);
                }
            }

            // toast
            if let Some((msg, frames)) = &mut toast {
                draw_toast(&mut pixels, msg);
                *frames -= 1;
            }
            if matches!(toast, Some((_, 0))) {
                toast = None;
            }

            window
                .update_with_buffer(&pixels, SCREEN_W, SCREEN_H)
                .unwrap();
        }

        if !headless && !turbo {
            next_frame += frame_time;
            let now = Instant::now();
            if next_frame > now {
                let wait = next_frame - now;
                if wait > Duration::from_millis(1) {
                    std::thread::sleep(wait - Duration::from_millis(1));
                }
                while Instant::now() < next_frame {
                    std::hint::spin_loop();
                }
            } else {
                next_frame = now;
            }
        }
    }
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

fn load_cart(path: &Path) -> Result<Cartridge, String> {
    let rom = fs::read(path).map_err(|e| format!("Can't read {}: {e}", path.display()))?;
    Cartridge::new(rom).map_err(|e| e.to_string())
}

fn confirm_quit(parent: &Window) -> bool {
    rfd::MessageDialog::new()
        .set_title("CrocoBoy")
        .set_description("Are you sure you want to quit?")
        .set_level(rfd::MessageLevel::Warning)
        .set_buttons(rfd::MessageButtons::YesNo)
        .set_parent(parent)
        .show()
        == rfd::MessageDialogResult::Yes
}

fn pump_serial(bus: &mut Bus, link: &mut Option<LanLink>) {
    if let Some(byte) = bus.take_serial_out() {
        match link.as_mut() {
            Some(l) => {
                if l.send_clock(byte).is_err() {
                    *link = None;
                    bus.serial_reply(0xFF);
                }
            }
            None => {
                print!("{}", byte as char);
                let _ = io::Write::flush(&mut io::stdout());
                bus.serial_reply(0xFF);
            }
        }
    }

    let Some(l) = link.as_mut() else { return };
    let mut failed = false;

    while let Some(packet) = l.poll() {
        match packet {
            Packet::Clock(byte) => {
                let reply = bus.serial_clocked_by_peer(byte);
                if l.send_reply(reply).is_err() {
                    failed = true;
                    break;
                }
            }
            Packet::Reply(byte) => bus.serial_reply(byte),
        }
    }

    if failed || !l.is_alive() {
        *link = None;
        bus.serial_reply(0xFF);
    }
}

fn run_frame(cpu: &mut Cpu, bus: &mut Bus, link: &mut Option<LanLink>) {
    let mut elapsed = 0;
    while !bus.ppu.frame_ready && elapsed < 70_224 {
        let cycles = cpu.step(bus);
        bus.tick(cycles);
        pump_serial(bus, link);
        elapsed += cycles;
    }
    bus.ppu.frame_ready = false;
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
