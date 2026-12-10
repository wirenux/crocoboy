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
- [ ] add banking
    - [x] MBC1
    - [ ] MBC3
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

- [ ] add debug window
    - [x] add tile map,
    - [x] add tileset
    - [x] add sprite in tilemap
    - [x] add viewport
    - [x] add line b/w sprite tileset and other tileset
    - [x] add ppu info
    - [x] add cpu info
        - [x] rearrange it
    - [ ] add step by step (? or scanline by scanline)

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

- [x] add a toast (on main window)
    - [-] on a different thread (don't need it)
    - [x] Toast with name of the rom at start

- [ ] add vsync for old pc

- [ ] add a `.md` file to show progress of the emulator with date end screenshots

- [ ] (LAST) remove data from link cable to text

- [?] add snake.gb to github release

# readme

say that some of the opcode are from an old project so it was fast

can use all dpad key at ounce

pass `cpu_instrs.gb`
pass `instr_timing.gb`

have mbc1

ai usage: understanding some opcode (but no code) & generating test code & help understand the PPU and how to implement it & debug hard ppu concept & for debugging timing related bug

fun fact: used link cxable to get cpu test result because i didn't have a screen at the moment

/!\ on wayland you might need to do `env WAYLAND_DISPLAY= crocoboy <roms.gb>`

ressources used: (maybe add a ressources.md file)

pandocs

https://yushiomote.org/posts/gameboy-emu

https://meganesu.github.io/generate-gb-opcodes/

https://youtu.be/F2AXJgsrs90?si=w2NfO20L2ClVWP0L

https://youtu.be/gYQMdox5gzI?si=iW4bvbK3Rys2BKAF

https://youtu.be/sZDclg-P15s?si=EK1ZakU5Bf3OJKOf

https://youtu.be/B7seNuQncvU?si=btAGzS_m9fI4V1yv

https://youtu.be/lgWQt2RTUjY?si=pPm3ww2-d9J9aOsW
