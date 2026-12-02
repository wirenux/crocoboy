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
- [x] add cycle to step()
- [x] add Bus::tick
- [x] add test to bus and opcode
- [x] pass instr_timing.gb

- [x] CPU ! :YAY:
- [ ] PPU
    - [x] background
    - [x] sprite
    - [x] window
- [x] joypad

- [ ] add debug window
    - [x] add tile map,
    - [x] add tileset
    - [ ] add sprite in tilemap
    - [ ] add window
    - [ ] add viewport
- [ ] try glichting with left+right in pokemon and zelda

- [ ] add save state as file

- [ ] add snake.gb to github release

# readme

say that some of the opcode are from an old project so it was fast

can use all dpad key at ounce

ai usage: understanding some opcode (but no code) & generating test code & help understand the PPU and how to implement it
