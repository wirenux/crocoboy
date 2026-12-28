<p align="center">
    <img src="assets/logo-x8.png" height="256px" />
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
    A <a href="https://en.wikipedia.org/wiki/Game_Boy">Game Boy</a> emulator built in Rust (on my own :D)
</p>

## Why does Crocoboy even exist ( °ヮ° ) ?

I tought of this project for multiple month but was affraid that I couldn't make it, but now I did it ! I make it to understand how the gameboy work and also because creating emulator is fun :D

## Images

| ![Boot animation](assets/boot.png)<br>**Boot animation** | ![Game](assets/game.png)<br>**A game running** |
| :---: | :---: |
| ![Debug window](assets/debug.png)<br>**Debug window (`--debug`)** | ![In-game menu](assets/menu.png)<br>**In-game menu** |
| ![Home menu](assets/home.png)<br>**Home menu** | ![Link cable](assets/link.png)<br>**Link cable (two instances over LAN)** |

## Features & Compatibility

- **CPU**: all the opcodes with cycle-accurate timing, interrupts, timer and the OAM bug
- **Cartridge banking**: No MBC, MBC1, MBC2, MBC3 (with RTC), and MBC5 (tested with DMG-compatible GBC titles like `Link's Awakening DX`)
- **PPU**: background, window, sprites and STAT interrupts
- **APU**: all 4 channel (2 square, wave, noise), sweep, envelopes, length counters, panning and master volume, with output through `cpal` + `ringbuf`
- **Controller support** (via `gilrs`), with hotkeys for save, load, pause, reset and turbo
- **Save states** (`.gbstate`), a **fake boot animation** (skippable with any key or button), an **in-game menu** and **4x turbo mode**
- **LAN link cable** over TCP (see [Link cable](#link-cable)).
- **Debug window (`--debug`)**: tile map, tileset, sprites overlay, viewport, PPU/CPU info, FPS counter, PC override, and frame-stepping
- **Headless mode (`--headless`)** to run without any window (useful for test ROMs)

### Test ROMs

| ROM | Status |
| :--- | :--- |
| Blargg `cpu_instrs.gb` | Pass |
| Blargg `instr_timing.gb` | Pass |
| Blargg `mem_timing.gb` | Pass |
| Blargg `oam_bug.gb` | Pass |
| `dmg-acid2` | Pass |
| Mooneye `acceptance/` | `ei_timing`, `halt_ime0_ei`, `intr_timing` pass. <br> `call_timing`, `ret_timing`, `push_timing`, `rst_timing`, `rapid_di_ei` don't pass yet |

## Limitations

- No Game Boy Color features (no color, only DNG-compatible `.gbc` ROMs work)
- No MBC6 or MBC7 (and other exotic mappers like HuC1/HuC3, Pocket Camera, TAMA5)
- No boot ROM support: Crocoboy uses a fake boot animation instead
- **A game's own in-game save (cartridge RAM) is not written to a `.sav` file.** It only lives in memory and inside the `.gbstate` file, so use a save state if you want to keep your progress.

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
| Pause / unpause | P | LB + RB |
| Step 1 frame (pauses) | N | - |
| Toggle turbo (4x) | T | RB + North |
| Set PC (hex) | G | - |
| Switch VRAM map (9800 / 9C00, `--debug`) | M | - |
| Save / load state | `Cmd/Ctrl+S` / `Cmd/Ctrl+L` | RB + Start / RB + Select |
| Reset | `Cmd/Ctrl+R` | RB + West |
| Open ROM | `Cmd/Ctrl+O` | (In menu) |

**Note:** Every action shown here can be found in the in-game menu or in the menu bar.

## Link cable

Crocoboy can emulate the link cable between two computer using your local network.

- **From the command line:** one player runs `crocoboy game.gb --host 7777`, the other runs `crocoboy game.gb --join <host-ip>:7777`

- **From the in-game menu:** pick `Host` (enter a port) or `Join` (enter `ip:port`).

Both player need to run a game that supports the link cable. Make sure the port is allowed trought the host's firewall

## Development

> [!IMPORTANT]
> You must have [Rust](https://rust-lang.org/) and [Cargo](https://doc.rust-lang.org/cargo/) installed on your computer

### Building Crocoboy from source

* Clone the repository with

```bash
git clone https://github.com/wirenux/crocoboy.git
cd crocoboy
```

* On **Linux** you might need some system libraries first (for audio, gamepad and file dialogs). On Debian/Ubuntu:

```bash
sudo apt install libasound2-dev libudev-dev libgtk-3-dev
```

* Then install the dependencies and run the program with:

```bash
cargo run
# or launch with a ROM
cargo run -- path/to/game.gb
```

* Run the tests with:

```bash
cargo test
```

## Boring Stuff (¬⤙¬ )

### Legal Notice

**Crocoboy** is an [emulator](https://en.wikipedia.org/wiki/Emulator) and does not include commercial ROMs or official boot ROMs. Only use ROMs you legally own or homebrew/test ROMs.

### Use of AI

- Some opcode scaffolding came from an earlier project to speed up initial setup. ([CuneGameboy](https://github.com/wirenux/CuneGameboy/))

- AI was used for understanding specific opcodes, generating test snippets (copy/pasted), understanding PPU/timing edge cases, debugging hard PPU and timing bugs, and planning the APU architecture.

Everything else is built on my own, and all the emulator code is written by me. `ദ്ദി(˵ •̀ ᴗ - ˵ ) ✧`

### Fun Fact

To get CPU test results I read over the link cable port because there wasn't a screen hooked up yet.

### Credits ₍^. .^₎⟆

This project is created by [@wirenux](https://github.com/wirenux) in [Rust](https://rust-lang.org/), using [minifb](https://docs.rs/minifb/latest/minifb/), [cpal](https://docs.rs/cpal/latest/cpal/), [ringbuf](https://docs.rs/ringbuf/latest/ringbuf/), [gilrs](https://docs.rs/gilrs/latest/gilrs/), [rfd](https://docs.rs/rfd/latest/rfd/) and [font8x8](https://docs.rs/font8x8/latest/font8x8/).

Logo created by [@wirenux](https://github.com/wirenux) (using [Aseprite](https://aseprite.org/))

### Resources

- [Pan Docs](https://gbdev.io/pandocs/)
- [Game Boy Emulator in Rust (yushiomote)](https://yushiomote.org/posts/gameboy-emu)
- [Game Boy Opcodes Table](https://meganesu.github.io/generate-gb-opcodes/)
- [Game Boy Graphics & How To Code Them - NesHacker](https://youtu.be/F2AXJgsrs90)
- [How Cartridges worked on the Nintendo Game Boy - MVG](https://youtu.be/gYQMdox5gzI)
- [How To Write An Emulator - Part 1 (CPU 1/4) - Drudgerist](https://youtu.be/sZDclg-P15s)
- [How To Write An Emulator - Part 5 (PPU) - Drudgerist](https://www.youtube.com/watch?v=iVla-teuag0)
- [How To Write An Emulator - Part 6 (APU) - Drudgerist](https://www.youtube.com/watch?v=JY-7JNXJgH8)
- [RustFest Rome 2018 - Ryan Levick: Oh Boy! Creating a Game Boy Emulator in Rust](https://youtu.be/B7seNuQncvU)
- [Building a Gameboy Emulator with Rust - EP02 - Douglas Correa](https://youtu.be/lgWQt2RTUjY)
- [CuneGameboy](https://github.com/wirenux/CuneGameboy/)

### License

This project is released under the [MIT License](./LICENSE)