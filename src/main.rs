use std::{env, fs, process};

use crocoboy::{bus::Bus, cartridge::Cartridge, cpu::Cpu};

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

    println!("title: {}", cart.title());
    println!("cartridge type: {}", cart.cartridge_type());

    let mut bus = Bus::new(cart);
    let mut cpu = Cpu::new();

    loop {
        let cycles = cpu.step(&mut bus);
        bus.tick(cycles);
    }
}
