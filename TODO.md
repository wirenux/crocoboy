- [x] Setup cartridge.rs
- [x] Load a rom
- [x] Get the name / type / info from the rom
- [x] do all opcode for 01-special.gb Blargg's cpu_instrs
- [x] add sb & sc to bus to get passed/failed message in the terminal
- [x] add memory in bus.rs
- [x] pass 01-special.gb
- [x] pass `cpu_instrs.gb`
    - [x] 01
    - [x] 02 -> need interupts + timer
    - [x] 03
    - [x] 04
    - [x] 05
    - [x] 06
    - [x] 07
    - [x] 08
    - [x] 09
    - [x] 10
    - [x] 11
- [x] add banking
    - [x] No MBC (32 KiB rom only)
    - [x] MBC1
    - [x] MBC2
    - [x] MBC3
    - [x] MBC5
    - [-] MBC6 (only used on 1 game - `Net de Get: minigame`)
- [x] add cycle to step()
- [x] add Bus::tick
- [x] add test to bus and opcode
- [x] pass instr_timing.gb

- [x] CPU ! :YAY:
- [x] PPU
    - [x] background
    - [x] sprite
    - [x] window
    - [x] add STAT interrupts (problem find in zelda and mario land 1)
    - [x] pass oam_bug
    - [x] pass dmg-acid2
        - [x] make the hair dissapear (add `if bg_enabled`)
- [x] joypad

- [x] add debug window
    - [x] add tile map,
    - [x] add tileset
    - [x] add sprite in tilemap
    - [x] add viewport
    - [x] add line b/w sprite tileset and other tileset
    - [x] add ppu info
    - [x] add cpu info
        - [x] rearrange it
    - [x] add step by step (frame by frame) (need to drop the sound)
        - [x] pause the game if not already

- [x] put title of rom in window title
- [x] put type of rom in window title `(MBC1)`

- [x] get oam_bug.gb to run
    - [x] fix 01
    - [x] fix 02
    - [x] fix 03
    - [x] fix 04
    - [x] fix 05
    - [x] fix 06
    - [x] fix 07
    - [x] fix 08

- [x] get mem_timing.gb to run
    - [x] fix 01
    - [x] fix 02
    - [x] fix 03

- [-] get interupt_time.gb to run (only for cgb which i'm not doing)

- [?] get mooneye `acceptance/` to run (to see if passed, look at `B` `C` `D` `E` `H` `L` they should make the fibonnaci suite (number are in hex so you need to convert them to base 10))
      you can also know if a test failed or passed with the link port to char, `"` mean passed, `BBBBBB` mean failed
    - [ ] call_timing
    - [ ] ret_timing
    - [ ] push_timing
    - [ ] rst_timing
    - [x] ei_timing
    - [x] halt_ime0_ei
    - [x] intr_timing
    - [ ] rapid_di_ei

- [x] add save state as file
    - [-] add a if condition in main.rs to stop when copying data (don't need it since it's single threaded)
    - [x] detect cmd/supper
    - [x] detect cmd/super+s and cmd/super+l
    - [x] clone cpu bus(= ppu, joypad) (just for debug final is with file)
    - [x] print them (debug)
    - [x] add load
    - [x] save them as binary
    - [x] being able to open a savestate file
        - [-] add a if when opening to stop the emulator (don't need it since it's single threaded)
    - [x] toast on save and load
    - [x] remove the framebuffer from the save (doesn't really change anything)
    - [x] make the save file < 32KiB

- [x] add a toast (on main window)
    - [-] on a different thread (don't need it)
    - [x] Toast with name of the rom at start

- [-] add vsync for old pc

- [x] create a home menu saying that the user should do cmd+o to open a file
    - [x] "CROCOBOY" center top
    - [-] bar under it
    - [x] box (dark shade interior - light dark exterior)
        - [x] "No ROM loaded" (in light dark) centered
        - [x] "Press {MOD_NAME}+O"
        - [x] to open a ROM
    - [x] version number in the bottom right
    - [x] "Esc: quit" in bottom left
    - [x] make it disappear when loading a rom

- [x] file dialog to open a rom (with super/cmd+o)

- [x] add APU
    - [x] use `cpal` and `ringbuf`
    - [x] add read
    - [x] add write
    - [x] add audio output
    - [x] fix output sample rate (48 kHz)
    - [x] frame sequencer (512 Hz)
    - [x] sq wave ch 1
        - [x] frequency, duty, trigger
        - [x] mixed into output
        - [x] length counter
        - [x] volume envelope
        - [x] frequency sweep
        - [x] DAC power check
    - [x] sq wave ch 2
        - [x] frequency, duty, trigger
        - [x] mixed into output
        - [x] length counter
        - [x] volume envelope
        - [x] DAC power check
    - [x] NR50 / NR51 / NR52 (master volume, panning, power, status bits)
    - [x] wave ch
    - [x] noise ch
    - [x] add save / load state

- [x] support controller (with `gilrs`)
    - [x] Buttons
    - [x] Dpad
    - [x] Sticks
    - [x] Hotkeys
        - [x] Save
        - [x] Load
        - [x] Pause (LB + RB)
        - [x] Reset (RB + West)
        - [x] Turbo (RB + North)

- [x] `P` pause the game

- [x] add `--headless` flag to not create the window

- [x] add `--frames XX` flag to stop the emulator at frame `XX`

- [-] add BOOT ROM support (don't include the real one but let the user do so)

- [x] add a fake boot loader (the classic scrolling text)
    - [x] add sound to it
    - [x] make a controller action skip the animation

- [x] in-game menu with left+right stick button or `ESC`
    - [x] able to control with the pad
    - [x] add in the menu:
        - [x] Resume
        - [x] Load State
        - [x] Save State
        - [x] Reset
        - [x] Exit

- [x] turbo mode (a real one) (x4)

- [x] LINK cable support over LAN (tcp)
    - [x] "backend"
        - [x] open a port specified by the user (an put a warning if port is already used)
        - [x] ask if the user is a host or a client
        - [x] ask the user to the enter ip address and the port of the other computer
        - [x] make host and join non-blocking
    - [x] UI
        - [x] open a port specified by the user (an put a warning if port is already used)
        - [x] ask if the user is a host or a client
        - [x] ask the user to the enter ip address and the port of the other computer
        - [x] add toast about current action (like "waiting on XXXX")

- [x] add prefix in `.gbstate` with magic byte / signature / info (containing `CROCOBOY-VX.X`)
    - [x] also add a ascii art of a gameboy

- [x] add a `are you sure you want to quit ?` with a yes/no alert
    - [x] add window as a parent to get focus + app icon

- [x] add an RTC implementation

- [x] add `--help` flag for control and info about the emulator
    - [x] add MOD_NAME to know if `Cmd` should be printed or `Ctrl`

- [x] add an FPS counter in debug window

- [x] once mbc5 is added test gbc gb compatible game (like link's awakening dx)

- [x] add WAYLAND_DISPLAY fix

- [x] no cmd window on windows

- [x] being able to change PC position

- [x] remove the fps limiter (from mini_fb) and build one

- [x] create the debug window only when `--debug`

- [x] add Super+R to reset the emulator (but keep the current ROM)

- [-] fix ppu transparent problem (not an emulator problem)

- [-] fix the sprite overlapping problem (not an emulator problem)

- [-] fix chomp-chomp flicker chain (in awakening) (not an emulator problem)

- [x] add every command to the macos topbar

- [-] detect if user use WAYLAND if yes add a println!() with color saying that you need to put a specific thing before anything else

- [x] (LAST) update every keybinds in `--help`

- [ ] (BEFORE LAST) steal icon from DMGTile and remove it from readme.md (of DMGTile)

- [?] (LAST) add a `.md` file to show progress of the emulator with date end screenshots

- [x] (LAST) remove data from link cable to text

- [-] add snake.gb to github release

- [?] add a github CI

# readme

say that some of the opcode are from an old project so it was fast ?

think about what to put in the phantom & blog screenshots

can use all dpad key at ounce

pass `cpu_instrs.gb`
pass `instr_timing.gb`

have mbc1, 2, 3, 5

ai usage: understanding some opcode (but no code) & generating test code (just copy/paste) & help understand the PPU and how to implement it & debug hard ppu concept & for debugging timing related bug & plan apu implementation (but all code is written by me)

fun fact: used link cable to get cpu test result because i didn't have a screen at the moment

/!\ on wayland you might need to do `env WAYLAND_DISPLAY= crocoboy <roms.gb>`

add legal warning or something like that to talk about roms, boot roms, etc...

debug window with `--debug`

say that the `.gbstate` file is stored where the rom is stored

(`menu.gb` rom is in `assets/`)

add a link to the wikipedia definition of Emulator

ressources used: (maybe add a ressources.md file)

pandocs

https://yushiomote.org/posts/gameboy-emu

https://meganesu.github.io/generate-gb-opcodes/

https://youtu.be/F2AXJgsrs90?si=w2NfO20L2ClVWP0L

https://youtu.be/gYQMdox5gzI?si=iW4bvbK3Rys2BKAF

https://youtu.be/sZDclg-P15s?si=EK1ZakU5Bf3OJKOf

https://youtu.be/B7seNuQncvU?si=btAGzS_m9fI4V1yv

https://youtu.be/lgWQt2RTUjY?si=pPm3ww2-d9J9aOsW

https://www.youtube.com/watch?v=JY-7JNXJgH8

https://github.com/wirenux/CuneGameboy/
