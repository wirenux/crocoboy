use crate::cpu::Cpu;
use crate::state::Reader;
use font8x8::{BASIC_FONTS, UnicodeFonts};

pub const SCREEN_W: usize = 160;
pub const SCREEN_H: usize = 144;

pub const DEBUG_W: usize = 384;
pub const DEBUG_H: usize = 256;

const COLOR_BLUE: u32 = 0x003B82F6;
const COLOR_RED: u32 = 0x00EF4444;
const COLOR_SEPARATOR: u32 = 0x00F59E0B;
const COLOR_BLACK: u32 = 0x00000000;
const COLOR_GREEN: u32 = 0x0022C55E;

const OAM_BUG_SHIFT: i32 = 0;
const OAM_BUG_LAST_ROW: usize = 19;

#[derive(Clone, Debug)]
pub struct Ppu {
    pub lcdc: u8,
    stat: u8,
    pub scy: u8,
    pub scx: u8,
    ly: u8,
    pub lyc: u8,
    pub bgp: u8,
    dots: u32,
    pub vram: [u8; 0x2000],
    pub framebuffer: Vec<u8>,
    pub frame_ready: bool,
    pub oam: [u8; 0xA0],
    pub obp0: u8,
    pub obp1: u8,
    pub wy: u8,
    pub wx: u8,
    win_line: u8,
    snap_scx: u8,
    snap_scy: u8,
    snap_wx: u8,
    snap_wy: u8,
    prev_stat_line: bool,
    first_line_after_enable: bool,
}

struct Sprite {
    y: i16,
    x: i16,
    tile: u8,
    flags: u8,
    index: usize,
}

impl Ppu {
    pub fn new() -> Self {
        Self {
            lcdc: 0x91, // value after boot ROM, lcd on
            stat: 0,
            scy: 0,
            scx: 0,
            ly: 0,
            lyc: 0,
            bgp: 0xFC,
            dots: 0,
            vram: [0; 0x2000],
            framebuffer: vec![0; SCREEN_W * SCREEN_H],
            frame_ready: false,
            oam: [0; 0xA0],
            obp0: 0x00,
            obp1: 0x00,
            wy: 0,
            wx: 0,
            win_line: 0,
            snap_scx: 0,
            snap_scy: 0,
            snap_wx: 0,
            snap_wy: 0,
            prev_stat_line: false,
            first_line_after_enable: false,
        }
    }

    pub fn ly(&self) -> u8 {
        self.ly
    }

    fn lcd_on(&self) -> bool {
        self.lcdc & 0x80 != 0
    }

    pub fn mode(&self) -> u8 {
        if !self.lcd_on() {
            return 0;
        }
        if self.ly >= 144 {
            1 // VBlank
        } else if self.first_line_after_enable && self.ly == 0 {
            if self.dots < 76 {
                0
            } else if self.dots < 248 {
                3 // drawing pixel
            } else {
                0 // HBlank
            }
        } else if self.dots < 80 {
            2 // OAM scan
        } else if self.dots < 252 {
            3 // drawing pixel
        } else {
            0 // HBlank
        }
    }

    pub fn tick(&mut self, cycles: u32) -> u8 {
        if !self.lcd_on() {
            return 0;
        }
        let mut irq = 0;
        for _ in 0..cycles {
            self.dots += 1;
            let (render_dot, line_dots) = if self.first_line_after_enable && self.ly == 0 {
                (248, 452)
            } else {
                (252, 456)
            };

            if self.dots == render_dot && self.ly < 144 {
                self.render_scanline();
            }
            if self.dots == line_dots {
                self.dots = 0;
                self.first_line_after_enable = false;
                self.ly = (self.ly + 1) % 154;
                if self.ly == 0 {
                    self.win_line = 0;
                }
                if self.ly == 144 {
                    irq |= 1 << 0;
                    self.frame_ready = true;
                }
            }

            let line = self.stat_line();
            if line && !self.prev_stat_line {
                irq |= 1 << 1;
            }
            self.prev_stat_line = line;
        }

        irq
    }

    pub fn read_stat(&self) -> u8 {
        let coincidence = (self.ly == self.lyc) as u8;
        0x80 | (self.stat & 0x78) | (coincidence << 2) | self.mode()
    }

    pub fn write_stat(&mut self, value: u8) {
        self.stat = value & 0x78 // bit 0-2 are read only
    }

    pub fn write_lcdc(&mut self, value: u8) {
        let was_on = self.lcd_on();
        self.lcdc = value;
        if was_on && !self.lcd_on() {
            self.ly = 0;
            self.dots = 0;
            self.win_line = 0;
            self.prev_stat_line = false;
            self.first_line_after_enable = false;
            self.framebuffer.fill(0);
        } else if !was_on && self.lcd_on() {
            self.ly = 0;
            self.dots = 0;
            self.win_line = 0;
            self.prev_stat_line = false;
            self.first_line_after_enable = true;
        }
    }

    fn decode_tile_pixel(&self, base: usize, x: u8, y: u8) -> u8 {
        let row = base + (y % 8) as usize * 2;
        let lo = self.vram[row];
        let hi = self.vram[row + 1];
        let bit = 7 - (x % 8);
        (((hi >> bit) & 1) << 1) | ((lo >> bit) & 1)
    }

    fn tile_pixel(&self, tile_idx: u8, x: u8, y: u8) -> u8 {
        let base: usize = if self.lcdc & 0x10 != 0 {
            tile_idx as usize * 16
        } else {
            (0x1000 + (tile_idx as i8 as i32) * 16) as usize
        };
        self.decode_tile_pixel(base, x, y)
    }

    fn sprite_on_line(&self, ly: i16) -> Vec<Sprite> {
        let height: i16 = if self.lcdc & 0x04 != 0 { 16 } else { 8 };
        let mut found = Vec::with_capacity(10);

        for (index, chunk) in self.oam.chunks_exact(4).enumerate() {
            let y = chunk[0] as i16 - 16;
            let x = chunk[1] as i16 - 8;
            if ly >= y && ly < y + height {
                found.push(Sprite {
                    y,
                    x,
                    tile: chunk[2],
                    flags: chunk[3],
                    index,
                });
                if found.len() == 10 {
                    break;
                }
            }
        }

        found
    }

    fn render_sprites(&mut self, bg_ids: &[u8; SCREEN_W]) {
        if self.lcdc & 0x02 == 0 {
            return;
        }

        let height: i16 = if self.lcdc & 0x04 != 0 { 16 } else { 8 };
        let ly_i16 = self.ly as i16;
        let mut sprites = self.sprite_on_line(ly_i16);

        sprites.sort_by(|a, b| (b.x, b.index).cmp(&(a.x, a.index)));

        for sprite in sprites {
            let mut row = ly_i16 - sprite.y;
            if sprite.flags & 0x40 != 0 {
                row = height - 1 - row;
            }

            let tile_idx = if height == 16 {
                (sprite.tile & 0xFE) + (row / 8) as u8
            } else {
                sprite.tile
            };
            let tile_row = (row % 8) as u8;

            let pal = if sprite.flags & 0x10 != 0 {
                self.obp1
            } else {
                self.obp0
            };

            for px in 0..8u8 {
                let screen_x_i16 = sprite.x + px as i16;
                if screen_x_i16 < 0 || screen_x_i16 >= SCREEN_W as i16 {
                    continue;
                }
                let screen_x = screen_x_i16 as usize;

                let src_x = if sprite.flags & 0x20 != 0 { 7 - px } else { px };

                let id = self.decode_tile_pixel(tile_idx as usize * 16, src_x, tile_row);

                if id == 0 {
                    continue;
                }

                if (sprite.flags & 0x80 != 0) && bg_ids[screen_x] != 0 {
                    continue;
                }

                let shade = (pal >> (id * 2)) & 3;
                self.framebuffer[ly_i16 as usize * SCREEN_W + screen_x] = shade;
            }
        }
    }

    fn render_scanline(&mut self) {
        if self.ly == 0 {
            self.snap_scx = self.scx;
            self.snap_scy = self.scy;
            self.snap_wx = self.wx;
            self.snap_wy = self.wy;
        }

        let ly = self.ly as usize;
        let mut bg_ids = [0u8; SCREEN_W];

        let bg_enabled = self.lcdc & 0x01 != 0;

        if bg_enabled {
            for x in 0..SCREEN_W {
                let bg_x = (x as u8).wrapping_add(self.scx);
                let bg_y = (ly as u8).wrapping_add(self.scy);

                let map_base: usize = if self.lcdc & 0x08 != 0 {
                    0x1C00
                } else {
                    0x1800
                };

                let tile_col = (bg_x / 8) as usize;
                let tile_row = (bg_y / 8) as usize;

                let tile_idx = self.vram[map_base + tile_row * 32 + tile_col];

                let id = self.tile_pixel(tile_idx, bg_x, bg_y);
                bg_ids[x] = id;
                let shade = (self.bgp >> (id * 2)) & 3;

                self.framebuffer[ly * SCREEN_W + x] = shade;
            }
        } else {
            self.framebuffer[ly * SCREEN_W..(ly + 1) * SCREEN_W].fill(0);
        }

        let win_enabled =
            (self.lcdc & 0x20 != 0) && (self.ly as i16) >= (self.wy as i16) && self.wx < 167;

        if win_enabled {
            let win_start_x = self.wx as i16 - 7;
            let map_base_win: usize = if self.lcdc & 0x40 != 0 {
                0x1C00
            } else {
                0x1800
            };
            let mut drew_win_pixel = false;

            for x in 0..SCREEN_W {
                let x_i16 = x as i16;
                if x_i16 < win_start_x {
                    continue;
                }

                let win_x = (x_i16 - win_start_x) as u8;
                let win_y = self.win_line;

                let tile_col = (win_x / 8) as usize;
                let tile_row = (win_y / 8) as usize;
                let tile_idx = self.vram[map_base_win + tile_row * 32 + tile_col];

                let id = self.tile_pixel(tile_idx, win_x, win_y);
                bg_ids[x] = id;
                let shade = (self.bgp >> (id * 2)) & 3;

                self.framebuffer[ly * SCREEN_W + x] = shade;
                drew_win_pixel = true;
            }

            if drew_win_pixel {
                self.win_line = self.win_line.saturating_add(1);
            }
        }

        self.render_sprites(&bg_ids);
    }

    pub fn render_vram_debug(
        &self,
        buf: &mut [u32],
        shades: &[u32; 4],
        map_select_9c00: bool,
        cpu: &Cpu,
    ) {
        buf.fill(shades[0]);
        for tile_idx in 0..384usize {
            let tx = (tile_idx % 16) * 8;
            let ty = (tile_idx / 16) * 8;
            let base = tile_idx * 16;

            for y in 0..8u8 {
                for x in 0..8u8 {
                    let id = self.decode_tile_pixel(base, x, y);
                    let shade = (self.bgp >> (id * 2)) & 3;
                    buf[(ty + y as usize) * DEBUG_W + (tx + x as usize)] = shades[shade as usize];
                }
            }
        }

        let map_base: usize = if map_select_9c00 { 0x1C00 } else { 0x1800 };
        for row in 0..32usize {
            for col in 0..32usize {
                let tile_idx = self.vram[map_base + row * 32 + col];
                let base = if self.lcdc & 0x10 != 0 {
                    tile_idx as usize * 16
                } else {
                    (0x1000 + (tile_idx as i8 as i32) * 16) as usize
                };

                for y in 0..8u8 {
                    for x in 0..8u8 {
                        let id = self.decode_tile_pixel(base, x, y);
                        let shade = (self.bgp >> (id * 2)) & 3;
                        let dst_x = 128 + col * 8 + x as usize;
                        let dst_y = row * 8 + y as usize;
                        buf[dst_y * DEBUG_W + dst_x] = shades[shade as usize];
                    }
                }
            }
        }

        Self::draw_hline(buf, 0, 127, 64, COLOR_SEPARATOR);
        Self::draw_hline(buf, 0, 127, 192, COLOR_SEPARATOR);
        Self::draw_ppu_text_info(self, buf, 0, 196);
        Self::draw_cpu_text_info(buf, 0, 216, cpu);

        self.draw_viewport_box(buf, COLOR_BLUE);
        self.draw_sprite_boxes(buf, 128, 0, COLOR_RED);
        self.draw_window_box(buf, 128, 0, COLOR_GREEN, map_select_9c00);
    }

    fn plot_debug_pixel(buf: &mut [u32], x: isize, y: isize, color: u32) {
        if x >= 0 && x < DEBUG_W as isize && y >= 0 && y < DEBUG_H as isize {
            buf[y as usize * DEBUG_W + x as usize] = color;
        }
    }

    fn draw_rect_outline(buf: &mut [u32], x0: isize, y0: isize, w: isize, h: isize, color: u32) {
        if w <= 0 || h <= 0 {
            return;
        }
        let x1 = x0 + w - 1;
        let y1 = y0 + h - 1;

        for x in x0..=x1 {
            Self::plot_debug_pixel(buf, x, y0, color);
            Self::plot_debug_pixel(buf, x, y1, color);
        }

        for y in y0..=y1 {
            Self::plot_debug_pixel(buf, x0, y, color);
            Self::plot_debug_pixel(buf, x1, y, color);
        }
    }

    fn draw_viewport_box(&self, buf: &mut [u32], color: u32) {
        let map_x0 = 128isize;
        let scx = self.snap_scx;
        let scy = self.snap_scy;
        let w = SCREEN_W as u8; // 160
        let h = SCREEN_H as u8; // 144

        let top_y = scy as isize;
        let bot_y = scy.wrapping_add(h - 1) as isize;

        for dx in 0..w {
            let bx = scx.wrapping_add(dx) as isize;
            let tx = map_x0 + bx;
            Self::plot_debug_pixel(buf, tx, top_y, color);
            Self::plot_debug_pixel(buf, tx, bot_y, color);
        }

        let left_x = map_x0 + (scx as isize);
        let right_x = map_x0 + (scx.wrapping_add(w - 1) as isize);

        for dy in 0..h {
            let ty = scy.wrapping_add(dy) as isize;
            Self::plot_debug_pixel(buf, left_x, ty, color);
            Self::plot_debug_pixel(buf, right_x, ty, color);
        }
    }

    fn draw_window_box(
        &self,
        buf: &mut [u32],
        offset_x: isize,
        offset_y: isize,
        color: u32,
        map_select_9c00: bool,
    ) {
        if self.lcdc & 0x20 == 0 || self.snap_wy >= 167 || self.snap_wy >= SCREEN_H as u8 {
            return;
        }

        let raw_x0 = self.snap_wx as isize - 7;
        let x0 = raw_x0.max(0);
        let y0 = self.snap_wy as isize;
        let w = (SCREEN_W as isize) - x0;
        let h = (SCREEN_H as isize) - y0;

        let draw_x = (offset_x + x0).max(offset_x);
        let max_w = (offset_x + 256) - draw_x;
        let clamped_w = w.min(max_w);

        Self::draw_rect_outline(buf, draw_x, offset_y + y0, clamped_w, h, color);

        let win_use_9c00 = self.lcdc & 0x40 != 0;
        if win_use_9c00 != map_select_9c00 {
            Self::draw_rect_outline(buf, offset_x, offset_y, 8, 8, COLOR_SEPARATOR);
        }
    }

    fn plot_map_pixel(
        buf: &mut [u32],
        map_x0: isize,
        map_y0: isize,
        mx: isize,
        my: isize,
        color: u32,
    ) {
        let wx = mx.rem_euclid(256);
        let wy = my.rem_euclid(256);
        Self::plot_debug_pixel(buf, map_x0 + wx, map_y0 + wy, color);
    }

    fn draw_sprite_boxes(&self, buf: &mut [u32], offset_x: isize, offset_y: isize, color: u32) {
        if self.lcdc & 0x02 == 0 {
            return;
        }
        let height: isize = if self.lcdc & 0x04 != 0 { 16 } else { 8 };
        let scx = self.snap_scx as isize;
        let scy = self.snap_scy as isize;

        for chunk in self.oam.chunks_exact(4) {
            let sy = chunk[0] as isize - 16;
            let sx = chunk[1] as isize - 8;
            if sx + 8 > 0 && sx < SCREEN_W as isize && sy + height > 0 && sy < SCREEN_H as isize {
                let x0 = sx + scx;
                let y0 = sy + scy;
                let x1 = x0 + 8 - 1;
                let y1 = y0 + height - 1;

                for x in x0..=x1 {
                    Self::plot_map_pixel(buf, offset_x, offset_y, x, y0, color);
                    Self::plot_map_pixel(buf, offset_x, offset_y, x, y1, color);
                }
                for y in y0..=y1 {
                    Self::plot_map_pixel(buf, offset_x, offset_y, x0, y, color);
                    Self::plot_map_pixel(buf, offset_x, offset_y, x1, y, color);
                }
            }
        }
    }

    fn draw_hline(buf: &mut [u32], x0: isize, x1: isize, y: isize, color: u32) {
        let (start, end) = if x0 <= x1 { (x0, x1) } else { (x1, x0) };
        for x in start..=end {
            Self::plot_debug_pixel(buf, x, y, color);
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
                                    Self::plot_debug_pixel(
                                        buf,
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

    fn draw_ppu_text_info(&self, buf: &mut [u32], x: usize, y: usize) {
        Self::draw_text(buf, x, y, &format!("SCX:{}", self.scx), 1, COLOR_BLACK);
        Self::draw_text(buf, x, y + 8, &format!("SCY:{}", self.scy), 1, COLOR_BLACK);
        Self::draw_text(buf, x + 64, y, &format!("WX:{}", self.wx), 1, COLOR_BLACK);
        Self::draw_text(
            buf,
            x + 64,
            y + 8,
            &format!("WY:{}", self.wy),
            1,
            COLOR_BLACK,
        );
    }

    fn draw_cpu_text_info(buf: &mut [u32], x: usize, y: usize, cpu: &Cpu) {
        let items = [
            (x, y, format!("A:{:02X}", cpu.a)),
            (x + 56, y, format!("F:{:02X}", cpu.f)), // if you have `f`
            (x, y + 8, format!("B:{:02X}", cpu.b)),
            (x + 56, y + 8, format!("C:{:02X}", cpu.c)),
            (x, y + 16, format!("D:{:02X}", cpu.d)),
            (x + 56, y + 16, format!("E:{:02X}", cpu.e)),
            (x, y + 24, format!("H:{:02X}", cpu.h)),
            (x + 56, y + 24, format!("L:{:02X}", cpu.l)),
            (x, y + 32, format!("PC:{:04X}", cpu.pc)),
            (x + 64, y + 32, format!("SP:{:04X}", cpu.sp)),
        ];

        for (tx, ty, label) in items {
            Self::draw_text(buf, tx, ty, &label, 1, COLOR_BLACK);
        }
    }

    fn stat_line(&self) -> bool {
        let mut mode = self.mode();

        if self.first_line_after_enable && self.ly == 0 && self.dots < 76 {
            mode = 3;
        }

        let coincidence = self.ly == self.lyc;

        (self.stat & 0x40 != 0 && coincidence) // LYC = LY
            || (self.stat & 0x20 != 0 && mode == 2) // OAM Scan
            || (self.stat & 0x10 != 0 && mode == 1) // VBlank
            || (self.stat & 0x08 != 0 && mode == 0) // HBlank
    }

    fn oam_bug_row(&self, delay: i32) -> Option<usize> {
        if !self.lcd_on() {
            return None;
        }

        let mut line = self.ly as i32;
        let mut t = self.dots as i32 + delay + OAM_BUG_SHIFT;

        if t >= 456 {
            t -= 456;
            line = (line + 1) % 154;
        } else if t < 0 {
            t += 456;
            line = (line + 153) % 154;
        }

        if line >= 144 {
            return None;
        }
        if line == self.ly as i32 && self.ly == 0 && self.first_line_after_enable {
            return None;
        }
        if t >= 80 {
            return None;
        }

        let row = (t / 4) as usize;
        if row > OAM_BUG_LAST_ROW {
            return None;
        }

        Some(row)
    }

    fn oam_word(&self, i: usize) -> u16 {
        u16::from_le_bytes([self.oam[i], self.oam[i + 1]])
    }

    fn apply_row_corruption(&mut self, row: usize, is_write: bool) {
        if row == 0 {
            return;
        }
        let cur = row * 8;
        let prev = cur - 8;

        let a = self.oam_word(cur);
        let b = self.oam_word(prev);
        let c = self.oam_word(prev + 4);

        let first = if is_write {
            ((a ^ c) & (b ^ c)) ^ c
        } else {
            b | (a & c)
        };

        self.oam[cur..cur + 2].copy_from_slice(&first.to_le_bytes());
        self.oam.copy_within(prev + 2..prev + 8, cur + 2);
    }

    fn corrupt_oam_row(&mut self, is_write: bool, delay: i32) {
        if let Some(row) = self.oam_bug_row(delay) {
            self.apply_row_corruption(row, is_write);
        }
    }

    pub fn on_oam_inc_dec(&mut self, addr: u16, delay: i32) {
        if (0xFE00..=0xFEFF).contains(&addr) {
            self.corrupt_oam_row(true, delay);
        }
    }

    pub fn on_oam_access(&mut self, addr: u16, is_write: bool, delay: i32) {
        if (0xFE00..=0xFEFF).contains(&addr) {
            self.corrupt_oam_row(is_write, delay);
        }
    }

    pub fn on_oam_read_inc_dec(&mut self, addr: u16, delay: i32) {
        if !(0xFE00..=0xFEFF).contains(&addr) {
            return;
        }

        let Some(row) = self.oam_bug_row(delay) else {
            return;
        };

        if (4..=18).contains(&row) {
            let r2 = (row - 2) * 8;
            let r1 = (row - 1) * 8;
            let r0 = row * 8;

            let a = self.oam_word(r2); // first word, two rows up
            let b = self.oam_word(r1); // first word, previous row
            let c = self.oam_word(r0); // first word, current row
            let d = self.oam_word(r1 + 4); // third word, previous row

            let nb = (b & (a | c | d)) | (a & c & d);
            self.oam[r1..r1 + 2].copy_from_slice(&nb.to_le_bytes());

            // previous row (after corruption) is copied two rows up
            let mut copy = [0u8; 8];
            copy.copy_from_slice(&self.oam[r1..r1 + 8]);
            self.oam[r2..r2 + 8].copy_from_slice(&copy);
        }

        self.apply_row_corruption(row, false);
    }

    pub fn save_state(&self, out: &mut Vec<u8>) {
        out.extend_from_slice(&[
            self.lcdc,
            self.stat,
            self.scy,
            self.scx,
            self.ly,
            self.lyc,
            self.bgp,
            self.obp0,
            self.obp1,
            self.wy,
            self.wx,
            self.win_line,
            self.snap_scx,
            self.snap_scy,
            self.snap_wx,
            self.snap_wy,
            self.frame_ready as u8,
            self.prev_stat_line as u8,
            self.first_line_after_enable as u8,
        ]);
        out.extend_from_slice(&self.dots.to_le_bytes());
        out.extend_from_slice(&self.vram);
        out.extend_from_slice(&self.oam);
        out.extend_from_slice(&self.framebuffer);
    }

    pub fn load_state(&mut self, r: &mut Reader) {
        self.lcdc = r.u8();
        self.stat = r.u8();
        self.scy = r.u8();
        self.scx = r.u8();
        self.ly = r.u8();
        self.lyc = r.u8();
        self.bgp = r.u8();
        self.obp0 = r.u8();
        self.obp1 = r.u8();
        self.wy = r.u8();
        self.wx = r.u8();
        self.win_line = r.u8();
        self.snap_scx = r.u8();
        self.snap_scy = r.u8();
        self.snap_wx = r.u8();
        self.snap_wy = r.u8();
        self.frame_ready = r.bool();
        self.prev_stat_line = r.bool();
        self.first_line_after_enable = r.bool();
        self.dots = r.u32();
        r.fill(&mut self.vram);
        r.fill(&mut self.oam);
        r.fill(&mut self.framebuffer);
    }
}

impl Default for Ppu {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ly_advances_every_456_dots() {
        let mut ppu = Ppu::new();
        ppu.tick(455);
        assert_eq!(ppu.ly(), 0);
        ppu.tick(1);
        assert_eq!(ppu.ly(), 1);
    }

    #[test]
    fn frame_is_70224_dots() {
        let mut ppu = Ppu::new();
        ppu.tick(70224);
        assert_eq!(ppu.ly(), 0); // wrapped back to the first line
    }

    #[test]
    fn vblank_interrupt_at_line_144() {
        let mut ppu = Ppu::new();
        let irq = ppu.tick(456 * 143);
        assert_eq!(irq, 0);
        assert_eq!(ppu.ly(), 143);
        let irq = ppu.tick(456);
        assert_eq!(ppu.ly(), 144);
        assert_eq!(irq & 0x01, 1);
    }

    #[test]
    fn modes_follow_the_line() {
        let mut ppu = Ppu::new();
        assert_eq!(ppu.mode(), 2); // dot 0
        ppu.tick(80);
        assert_eq!(ppu.mode(), 3);
        ppu.tick(172);
        assert_eq!(ppu.mode(), 0);
        ppu.tick(456 - 252 + 456 * 143); // reach line 144
        assert_eq!(ppu.mode(), 1);
    }

    #[test]
    fn lcd_off_stops_and_resets() {
        let mut ppu = Ppu::new();
        ppu.tick(456 * 10);
        ppu.write_lcdc(0x11); // bit 7 cleared
        assert_eq!(ppu.ly(), 0);
        ppu.tick(10_000);
        assert_eq!(ppu.ly(), 0);
    }

    #[test]
    fn stat_reports_coincidence() {
        let mut ppu = Ppu::new();
        ppu.lyc = 1;
        assert_eq!(ppu.read_stat() & 0x04, 0);
        ppu.tick(456);
        assert_eq!(ppu.read_stat() & 0x04, 0x04);
    }

    #[test]
    fn tile_pixel_decodes_a_row() {
        let mut ppu = Ppu::new();
        ppu.vram[0] = 0x3C;
        ppu.vram[1] = 0x7E;
        let row: Vec<u8> = (0..8).map(|x| ppu.tile_pixel(0, x, 0)).collect();
        assert_eq!(row, vec![0, 2, 3, 3, 3, 3, 2, 0]);
    }

    #[test]
    fn tile_pixel_uses_the_requested_row() {
        let mut ppu = Ppu::new();
        // row 1 of tile 0 is at bytes 2 and 3
        ppu.vram[2] = 0xFF;
        ppu.vram[3] = 0x00;
        assert_eq!(ppu.tile_pixel(0, 0, 0), 0); // row 0 is empty
        assert_eq!(ppu.tile_pixel(0, 0, 1), 1); // row 1: low bit set only
    }

    #[test]
    fn tile_pixel_signed_addressing() {
        let mut ppu = Ppu::new();
        ppu.write_lcdc(0x81); // bit 4 clear: 0x8800 mode
        ppu.vram[0x1000] = 0x80; // tile 0 lives at 0x9000
        ppu.vram[0x0800] = 0x80; // tile 0x80 (= -128) lives at 0x8800
        assert_eq!(ppu.tile_pixel(0, 0, 0), 1);
        assert_eq!(ppu.tile_pixel(0x80, 0, 0), 1);
        assert_eq!(ppu.tile_pixel(0x01, 0, 0), 0); // tile 1 (0x9010) is empty
    }

    #[test]
    fn scx_shifts_the_background() {
        let mut ppu = Ppu::new();
        ppu.vram[0] = 0b1000_0000; // leftmost pixel of tile 0 is id 1
        ppu.vram[1] = 0x00;
        ppu.bgp = 0b1110_0100;

        ppu.tick(252);
        assert_eq!(ppu.framebuffer[0], 1); // scx = 0: visible at x = 0

        let mut ppu2 = Ppu::new();
        ppu2.vram[0] = 0b1000_0000;
        ppu2.vram[1] = 0x00;
        ppu2.bgp = 0b1110_0100;
        ppu2.scx = 1;
        ppu2.tick(252);
        assert_eq!(ppu2.framebuffer[0], 0); // scx = 1: x = 0 now shows bg x = 1
    }

    fn count_stat_irqs(ppu: &mut Ppu, dots: u32) -> u32 {
        let mut n = 0;
        for _ in 0..dots {
            if ppu.tick(1) & 0x02 != 0 {
                n += 1;
            }
        }
        n
    }

    #[test]
    fn stat_mode0_fires_at_hblank() {
        let mut ppu = Ppu::new();
        ppu.write_stat(0x08);
        assert_eq!(ppu.tick(251) & 0x02, 0);
        assert_eq!(ppu.tick(1) & 0x02, 0x02); // dot 252: mode 0
    }

    #[test]
    fn stat_mode2_fires_at_line_start() {
        let mut ppu = Ppu::new();
        ppu.tick(100); // line 0, past OAM scan
        ppu.write_stat(0x20);
        assert_eq!(ppu.tick(355) & 0x02, 0);
        assert_eq!(ppu.tick(1) & 0x02, 0x02); // wraps to line 1: mode 2
    }

    #[test]
    fn stat_mode1_fires_once_at_vblank() {
        let mut ppu = Ppu::new();
        ppu.write_stat(0x10);
        assert_eq!(count_stat_irqs(&mut ppu, 456 * 144 - 1), 0);
        assert_eq!(count_stat_irqs(&mut ppu, 1), 1); // line 144 begins
        assert_eq!(count_stat_irqs(&mut ppu, 456 * 10 - 1), 0); // no per-line irqs
    }

    #[test]
    fn stat_lyc_fires_once_on_match() {
        let mut ppu = Ppu::new();
        ppu.lyc = 5;
        ppu.write_stat(0x40);
        assert_eq!(count_stat_irqs(&mut ppu, 456 * 5 - 1), 0);
        assert_eq!(count_stat_irqs(&mut ppu, 1), 1);
        assert_eq!(count_stat_irqs(&mut ppu, 455), 0);
    }

    #[test]
    fn stat_lyc_needs_its_enable_bit() {
        let mut ppu = Ppu::new();
        ppu.lyc = 1;
        ppu.write_stat(0x00);
        assert_eq!(ppu.tick(456) & 0x02, 0);
        assert_eq!(ppu.read_stat() & 0x04, 0x04); // coincidence flag still reads
    }

    #[test]
    fn stat_blocking_mode0_and_mode1() {
        let mut ppu = Ppu::new();
        ppu.write_stat(0x18); // HBlank + VBlank
        // 144 HBlanks; the VBlank start doesn't make a new edge
        assert_eq!(count_stat_irqs(&mut ppu, 70224), 144);
    }

    #[test]
    fn stat_edge_still_works_after_lcd_toggle() {
        let mut ppu = Ppu::new();
        ppu.write_stat(0x08);
        assert_eq!(count_stat_irqs(&mut ppu, 252), 1);
        ppu.write_lcdc(0x11); // LCD off
        ppu.write_lcdc(0x91); // LCD on
        assert_eq!(count_stat_irqs(&mut ppu, 252), 1);
    }

    #[test]
    fn stat_no_irq_when_nothing_enabled() {
        let mut ppu = Ppu::new(); // ly == lyc == 0 at start
        assert_eq!(count_stat_irqs(&mut ppu, 70224), 0);
    }
}
