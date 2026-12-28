<p align="center">
    <img src="assets/logo-x16.png" height="256px" />
    <h1 align="center">Crocoboy</h1>
</p>

<p align="center">
    <img src="https://img.shields.io/badge/Rust-F54A2A.svg?e&logo=rust&logoColor=white" />
    <img src="https://img.shields.io/badge/Linux-FCC000?logo=linux&logoColor=black" />
    <img src="https://img.shields.io/badge/macOS-000000?logo=apple&logoColor=F0F0F0" />
    <img src="https://custom-icon-badges.demolab.com/badge/Windows-0078D6?logo=windows11&logoColor=white" />
    <img src="https://img.shields.io/badge/License-MIT-green.svg?style=flat" />
    <img src="https://hackatime-badge.hackclub.com/U0B8A3MPYKH/crocoboy" />
    <br />
    A <a href="https://fr.wikipedia.org/wiki/Game_Boy">Game Boy</a> emulator build in Rust (on my own :D)
</p>


a wip gb emulator in rust

## Images

## Features & Compatibility

- **Cartridge banking**: No MBC, MBC1, MBC2, MBC3 (with RTC), and MBC5 (tested with DMG-compatible GBC titles like `Link's Awakening DX`).
- **PPU & APU**: Background, window, sprites, STAT interrupts, 4-channel audio (`cpal` + `ringbuf`), save/load state support, fake boot animation, and LAN link cable (TCP).
- **Debug window (`--debug`)**: Tile map, tileset, sprites overlay, viewport, PPU/CPU info, FPS counter, PC override, and frame-stepping.
- **Test ROMs**: Passes `cpu_instrs.gb`, `instr_timing.gb`, `dmg-acid2`, and `oam_bug` (with partial Mooneye `acceptance/` coverage).

## Installation & Quick Start

The easiest way to download **Crocoboy** is to go to the [Github Release](https://github.com/wirenux/crocoboy/releases) and get the latest version `( ദ്ദി ˙ᗜ˙ )`. (Otherwise you can build the project from source on your own here: [Development](#development))

1. Launch Crocoboy, use `File > Open ROM` (or `Cmd/Ctrl+O`) to open a ROM (both `.gb` and DMG-compatible `.gbc` ROMs are supported)
2. Enjoy ! `ദ്ദി(˵ •̀ ᴗ - ˵ ) ✧`

## Usage

```bash
crocoboy                          # open the menu
crocoboy [ROM] (.gb / .gbc)       # open a .gb / .gbc ROM
crocoboy game.gb --no-boot        # skip the boot animation
crocoboy game.gb --debug          # open the VRAM viewer window
crocoboy game.gb --headless       # run without windows
crocoboy game.gb --frames 600     # stop after N frames
crocoboy game.gb --host [PORT]    # host a link cable session over LAN
crocoboy game.gb --join [IP:PORT] # join a link cable session over LAN
crocoboy --help                   # show the usage
```

**Note:** Save states (`.gbstate`) are stored alongside the ROM file.

## Controls

| Action | Keyboard | Gamepad |
| :--- | :--- | :--- |
| D-pad | Arrow keys (all D-pad directions can be used at once) | D-pad / Left stick |
| B / A | Z / X | South / East |
| Start / Select | Enter / Right Shift | Start / Select |
| In-game menu | Escape | L3 + R3 |
| Pause / unpause | P | LT + RT |
| Step 1 frame (pauses) | N | - |
| Toggle turbo (4x) | T | RT + North |
| Set PC (hex) | G | - |
| Switch VRAM map (9800 / 9C00, `--debug`) | M | - |
| Save / load state | `Cmd/Ctrl+S` / `Cmd/Ctrl+L` | RT + Start / RT + Select |
| Reset | `Cmd/Ctrl+R` | RT + West |
| Open ROM | `Cmd/Ctrl+O` | (In menu) |

**Note:** Every action shown here can be found in the in-game menu.

## Development

> [!IMPORTANT]
> You must have [Rust](https://rust-lang.org/) and [Cargo](https://doc.rust-lang.org/cargo/) installed on your computer

### Building Crocoboy from source

* Clone the repository with

```bash
git clone https://github.com/wirenux/crocoboy.git
cd crocoboy
```

* Then install the dependencies and run the program with:

```bash
cargo run
# or launch with a ROM
cargo run -- path/to/game.gb
```

## Boring Stuff (¬⤙¬ )

### Legal Notice

**Crocoboy** is an [emulator](https://en.wikipedia.org/wiki/Emulator) and does not include commercial ROMs or official boot ROMs. Only use ROMs you legally own or homebrew/test ROMs.

### Use of AI

- Some opcode scaffolding came from an earlier project to speed up initial setup. ([CuneGameboy](github.com/wirenux/CuneGameboy/))

- AI was used for understanding specific opcodes (no copy-pasted emulator core), generating test snippets, understanding PPU/timing edge cases, and planning the APU architecture.

Everything else is built on my own. `ദ്ദി(˵ •̀ ᴗ - ˵ ) ✧`

### Fun Fact

To get CPU test results I readed over the link cable port because there wasn't a screen hooked up yet.

### Credits ₍^. .^₎⟆

This project is created by [@wirenux](https://github.com/wirenux) in [Rust](https://rust-lang.org/), using [mini_fb](https://docs.rs/minifb/latest/minifb/), [cpal](https://docs.rs/cpal/latest/cpal/), [gilrs](https://docs.rs/gilrs/latest/gilrs/), [rfd](https://docs.rs/rfd/latest/rfd/), [font8x8](https://docs.rs/font8x8/latest/font8x8/), [ringbuf](https://docs.rs/ringbuf/latest/ringbuf/).

Logo created by [@wirenux](https://github.com/wirenux) (using [Aseprite](https://aseprite.org/))

### Resources

- [Pan Docs](gbdev.io/pandocs/)
- [Game Boy Emulator in Rust (yushiomote)](https://yushiomote.org/posts/gameboy-emu)
- [Game Boy Opcodes Table](https://meganesu.github.io/generate-gb-opcodes/)
- [Game Boy Graphics & How To Code Them - NesHacker](https://youtu.be/F2AXJgsrs90?si=w2NfO20L2ClVWP0L)
- [How Cartridges worked on the Nintendo Game Boy - MVG](https://youtu.be/gYQMdox5gzI?si=iW4bvbK3Rys2BKAF)
- [How To Write An Emulator - Part 1 (CPU 1/4) - Drudgerist](https://youtu.be/sZDclg-P15s?si=EK1ZakU5Bf3OJKOf)
- [How To Write An Emulator - Part 5 (PPU) - Drudgerist](https://www.youtube.com/watch?v=iVla-teuag0)
- [How To Write An Emulator - Part 6 (APU) - Drudgerist](https://www.youtube.com/watch?v=JY-7JNXJgH8)
- [RustFest Rome 2018 - Ryan Levick: Oh Boy! Creating a Game Boy Emulator in Rust](https://youtu.be/B7seNuQncvU?si=btAGzS_m9fI4V1yv)
- [Building a Gameboy Emulator with Rust - EP02 - More Reading and trying to load the Boot ROM - Douglas Correa](https://youtu.be/lgWQt2RTUjY?si=pPm3ww2-d9J9aOsW)
- [CuneGameboy](https://github.com/wirenux/CuneGameboy/)

### License

This project is released under the [MIT License](./LICENSE)