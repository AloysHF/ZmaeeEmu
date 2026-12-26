//! Display bridge: layout, layers, RGB565 rasterization, text, blits.
//!
//! Layer descriptors live in guest memory in the platform's own layout
//! (`display + 36 + 52*idx`); the pixel buffers are allocated from a guest
//! arena. Drawing targets the active layer, exactly like the firmware, and a
//! per-frame compositor produces the RGB565 surface the frontends present.

use crate::consts::*;
use crate::mem::GuestMem;
use crate::plat::layer;
use serde::{Deserialize, Serialize};

pub const LAYER_STRIDE: u32 = 52;
pub const LAYER_PAYLOAD_OFF: u32 = 36;

/// Quarter turns and diagonal reflections exchange the two axes.
pub fn transformed_size(w: i32, h: i32, mode: u32) -> (i32, i32) {
    if matches!(mode & 7, 2 | 4 | 5 | 7) {
        (h, w)
    } else {
        (w, h)
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct LayerState {
    pub fmt: u32,
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    pub cx: i32,
    pub cy: i32,
    pub cw: i32,
    pub ch: i32,
    pub buf: u32,
    pub tenable: u32,
    pub tcolor: u32,
}

impl LayerState {
    fn visible_pixel(&self, mem: &GuestMem, x: i32, y: i32) -> Option<u32> {
        let pos = (y as u32)
            .checked_mul(self.w as u32)?
            .checked_add(x as u32)?;
        if self.fmt == 1 {
            let pixel = mem
                .read_u16(self.buf.checked_add(pos.checked_mul(2)?)?)
                .ok()?;
            if self.tenable != 0 && pixel == rgb888_to_565(self.tcolor) {
                return None;
            }
            return Some(rgb565_to_888(pixel));
        }
        let pixel = mem
            .read_u32(self.buf.checked_add(pos.checked_mul(4)?)?)
            .ok()?;
        let color = pixel & 0xff_ffff;
        (pixel >> 24 != 0 && (self.tenable == 0 || color != self.tcolor & 0xff_ffff))
            .then_some(color)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Gfx {
    pub width: u32,
    pub height: u32,
    /// Guest address of the next free byte in the layer arena.
    next_pixel: u32,
    pub pen: u32,
    pub font_size: u32,
    /// Last requested clip. Drawing uses the clip stored on each guest layer.
    pub clip: (i32, i32, i32, i32),
    /// Composited RGB565 surface for presentation.
    pub present: Vec<u16>,
    explicit_updates: bool,
    pub dirty: bool,
    pub fill_count: u64,
    pub text_count: u64,
    pub blit_count: u64,
}

fn rgb888_to_565(c: u32) -> u16 {
    (((c >> 19) << 11) | (((c >> 10) << 5) & 0x7E0) | ((c >> 3) & 0x1F)) as u16
}

fn rgb565_to_888(c: u16) -> u32 {
    let r = ((c >> 11) & 0x1F) as u32;
    let g = ((c >> 5) & 0x3F) as u32;
    let b = (c & 0x1F) as u32;
    ((r * 255 / 31) << 16) | ((g * 255 / 63) << 8) | (b * 255 / 31)
}

pub fn slot_payload(display: u32, idx: u32) -> u32 {
    display + LAYER_PAYLOAD_OFF + LAYER_STRIDE * idx
}

impl Gfx {
    pub fn new(width: u32, height: u32) -> Self {
        Self {
            width,
            height,
            next_pixel: LAYER_PIXEL_BASE,
            pen: 0xFF_FFFF,
            font_size: 16,
            clip: (0, 0, width as i32, height as i32),
            explicit_updates: false,
            present: vec![0; (width * height) as usize],
            dirty: true,
            fill_count: 0,
            text_count: 0,
            blit_count: 0,
        }
    }

    /// Reserves a zeroed pixel buffer in the guest arena.
    pub fn alloc_layer_pixels(&mut self, mem: &mut GuestMem, bytes: u32) -> Option<u32> {
        self.alloc_pixels(mem, bytes)
    }

    fn alloc_pixels(&mut self, mem: &mut GuestMem, bytes: u32) -> Option<u32> {
        let end = LAYER_PIXEL_BASE + LAYER_PIXEL_SIZE;
        if bytes == 0 || self.next_pixel.checked_add(bytes)? > end {
            return None;
        }
        let addr = self.next_pixel;
        self.next_pixel += (bytes + 15) & !15;
        mem.zero(addr, bytes);
        Some(addr)
    }

    pub fn read_layer(&self, mem: &GuestMem, idx: u32) -> Option<LayerState> {
        if idx > 15 {
            return None;
        }
        let p = slot_payload(DISPLAY_OBJ, idx);
        let fmt = mem.read_u32(p).ok()?;
        let buf = mem.read_u32(p + 0x24).ok()?;
        if buf == 0 {
            return None;
        }
        Some(LayerState {
            fmt,
            x: mem.read_u32(p + layer::X).ok()? as i32,
            y: mem.read_u32(p + layer::Y).ok()? as i32,
            w: mem.read_u32(p + 0x0C).ok()? as i32,
            h: mem.read_u32(p + 0x10).ok()? as i32,
            cx: mem.read_u32(p + 0x14).ok()? as i32,
            cy: mem.read_u32(p + 0x18).ok()? as i32,
            cw: mem.read_u32(p + 0x1C).ok()? as i32,
            ch: mem.read_u32(p + 0x20).ok()? as i32,
            buf,
            tenable: mem.read_u32(p + layer::KEY_ENABLED).ok()?,
            tcolor: mem.read_u32(p + layer::KEY_COLOR).ok()?,
        })
    }

    pub fn active_layer(&self, mem: &GuestMem) -> u32 {
        mem.read_u32(DISPLAY_OBJ + 8).unwrap_or(0)
    }

    /// Creates a layer exactly like `IDisplay::CreateLayer(display, idx, rect, fmt)`.
    pub fn create_layer(&mut self, mem: &mut GuestMem, idx: u32, rect_ptr: u32, fmt: u32) -> i32 {
        if idx == 0 || idx > 15 || rect_ptr == 0 {
            return -4;
        }
        if !(1..=4).contains(&fmt) {
            return -4;
        }
        let p = slot_payload(DISPLAY_OBJ, idx);
        if mem.read_u32(p + 0x24).unwrap_or(0) != 0 {
            return -8;
        }
        let rect = match mem.read_bytes(rect_ptr, 16) {
            Ok(v) => v,
            Err(_) => return -4,
        };
        let (x, y, w, h) = (
            i32::from_le_bytes([rect[0], rect[1], rect[2], rect[3]]),
            i32::from_le_bytes([rect[4], rect[5], rect[6], rect[7]]),
            i32::from_le_bytes([rect[8], rect[9], rect[10], rect[11]]),
            i32::from_le_bytes([rect[12], rect[13], rect[14], rect[15]]),
        );
        if w <= 0 || h <= 0 || w > LAYER_MAX_W as i32 || h > LAYER_MAX_H as i32 {
            return -4;
        }
        let bpp = match fmt {
            1 => 2,
            _ => 4,
        };
        let bytes = (w as u32) * (h as u32) * bpp;
        let Some(buf) = self.alloc_pixels(mem, bytes) else {
            return -2;
        };
        let _ = mem.write_u8(DISPLAY_OBJ + idx + 20, 16);
        let mut pl = [0u8; LAYER_STRIDE as usize];
        for (off, val) in [
            (0x00, fmt),
            (0x04, x as u32),
            (0x08, y as u32),
            (0x0C, w as u32),
            (0x10, h as u32),
            (0x14, 0),
            (0x18, 0),
            (0x1C, w as u32),
            (0x20, h as u32),
            (0x24, buf),
        ] {
            pl[off..off + 4].copy_from_slice(&val.to_le_bytes());
        }
        // The key belongs to the layer slot and survives pixel-buffer replacement.
        let _ = mem.write(p, &pl[..layer::KEY_ENABLED as usize]);
        log::info!("CreateLayer(idx={idx} {w}x{h} fmt={fmt}) buf={buf:#X}");
        0
    }

    /// Frees a layer's descriptor and buffer (the arena does not reclaim).
    pub fn free_layer(&mut self, mem: &mut GuestMem, idx: u32) -> i32 {
        if idx > 15 {
            return -4;
        }
        let p = slot_payload(DISPLAY_OBJ, idx);
        if mem.read_u32(p + 0x24).unwrap_or(0) == 0 {
            return -4;
        }
        mem.zero(p, layer::KEY_ENABLED);
        let _ = mem.write_u8(DISPLAY_OBJ + idx + 20, 0);
        0
    }

    fn layer_bounds(&self, l: &LayerState) -> (i32, i32, i32, i32) {
        let lx = l.cx.max(0);
        let ly = l.cy.max(0);
        let rx = l.cx.saturating_add(l.cw).min(l.w);
        let by = l.cy.saturating_add(l.ch).min(l.h);
        (lx, ly, rx.max(lx), by.max(ly))
    }

    fn write_px(&self, mem: &mut GuestMem, l: &LayerState, x: i32, y: i32, color: u32) {
        if x < 0 || y < 0 || x >= l.w || y >= l.h || l.buf == 0 {
            return;
        }
        let (lx, ly, rx, by) = self.layer_bounds(l);
        if x < lx || y < ly || x >= rx || y >= by {
            return;
        }
        let _ = if l.fmt == 1 {
            let c = rgb888_to_565(color);
            mem.write_u16(l.buf + ((y * l.w + x) as u32) * 2, c)
        } else {
            let c = color | 0xFF00_0000;
            mem.write_u32(l.buf + ((y * l.w + x) as u32) * 4, c)
        };
    }

    pub fn fill_rect(&mut self, mem: &mut GuestMem, x: i32, y: i32, w: i32, h: i32, color: u32) {
        let idx = self.active_layer(mem);
        let Some(l) = self.read_layer(mem, idx) else {
            return;
        };
        if w <= 0 || h <= 0 {
            return;
        }
        self.fill_count += 1;
        let (lx, ly, rx, by) = self.layer_bounds(&l);
        let x0 = x.max(lx);
        let y0 = y.max(ly);
        let x1 = x.saturating_add(w).min(rx);
        let y1 = y.saturating_add(h).min(by);
        if x1 <= x0 || y1 <= y0 {
            return;
        }
        if l.fmt == 1 {
            let c = rgb888_to_565(color);
            let mut row = vec![0u8; ((x1 - x0) * 2) as usize];
            for i in 0..(x1 - x0) as usize {
                row[i * 2..i * 2 + 2].copy_from_slice(&c.to_le_bytes());
            }
            for yy in y0..y1 {
                let _ = mem.write(l.buf + ((yy * l.w + x0) as u32) * 2, &row);
            }
        } else {
            let c = color | 0xFF00_0000;
            let mut row = vec![0u8; ((x1 - x0) * 4) as usize];
            for i in 0..(x1 - x0) as usize {
                row[i * 4..i * 4 + 4].copy_from_slice(&c.to_le_bytes());
            }
            for yy in y0..y1 {
                let _ = mem.write(l.buf + ((yy * l.w + x0) as u32) * 4, &row);
            }
        }
        self.dirty = true;
    }

    pub fn set_pixel(&mut self, mem: &mut GuestMem, x: i32, y: i32, color: u32) {
        let idx = self.active_layer(mem);
        if let Some(l) = self.read_layer(mem, idx) {
            self.write_px(mem, &l, x, y, color);
            self.dirty = true;
        }
    }

    pub fn draw_line(
        &mut self,
        mem: &mut GuestMem,
        x0: i32,
        y0: i32,
        x1: i32,
        y1: i32,
        color: u32,
    ) {
        let idx = self.active_layer(mem);
        let Some(l) = self.read_layer(mem, idx) else {
            return;
        };
        let dx = (x1 - x0).abs();
        let dy = -(y1 - y0).abs();
        let sx = if x0 < x1 { 1 } else { -1 };
        let sy = if y0 < y1 { 1 } else { -1 };
        let (mut x, mut y, mut err) = (x0, y0, dx + dy);
        loop {
            self.write_px(mem, &l, x, y, color);
            if x == x1 && y == y1 {
                break;
            }
            let e2 = 2 * err;
            if e2 >= dy {
                err += dy;
                x += sx;
            }
            if e2 <= dx {
                err += dx;
                y += sy;
            }
        }
        self.dirty = true;
    }

    pub fn draw_rect(&mut self, mem: &mut GuestMem, x: i32, y: i32, w: i32, h: i32, color: u32) {
        if w <= 0 || h <= 0 {
            return;
        }
        self.fill_rect(mem, x, y, w, 1, color);
        self.fill_rect(mem, x, y + h - 1, w, 1, color);
        self.fill_rect(mem, x, y, 1, h, color);
        self.fill_rect(mem, x + w - 1, y, 1, h, color);
    }

    pub fn measure_text(&self, chars: &[u16]) -> u32 {
        chars
            .iter()
            .map(|&cu| {
                let ch = char::from_u32(cu as u32).unwrap_or(char::REPLACEMENT_CHARACTER);
                unifont::get_glyph(ch).map_or(8, |g| g.get_width() as u32)
            })
            .sum()
    }

    /// Draws a single UCS-2 line using the native 16px Unicode face.
    pub fn draw_text(
        &mut self,
        mem: &mut GuestMem,
        rect: (i32, i32, i32, i32),
        chars: &[u16],
        color: u32,
        flags: u32,
    ) {
        let Some(l) = self.read_layer(mem, self.active_layer(mem)) else {
            return;
        };
        self.text_count += 1;
        let (left, top, w, h) = rect;
        if w <= 0 || h <= 0 {
            return;
        }
        let right = left.saturating_add(w);
        let bottom = top.saturating_add(h);
        let dx = w - self.measure_text(chars) as i32;
        let dy = h - self.font_size as i32;
        let mut x = left.saturating_add(if flags & 2 != 0 {
            dx
        } else if flags & 4 != 0 {
            dx / 2
        } else {
            0
        });
        let y = top.saturating_add(if flags & 0x20 != 0 {
            dy
        } else if flags & 0x10 != 0 {
            dy / 2
        } else {
            0
        });
        for &cu in chars {
            if x >= right {
                break;
            }
            let ch = char::from_u32(cu as u32).unwrap_or(char::REPLACEMENT_CHARACTER);
            let Some(g) = unifont::get_glyph(ch) else {
                x = x.saturating_add(8);
                continue;
            };
            for gy in 0..16 {
                let py = y.saturating_add(gy);
                if py < top || py >= bottom {
                    continue;
                }
                for gx in 0..g.get_width() {
                    let px = x.saturating_add(gx as i32);
                    if px >= left && px < right && g.get_pixel(gx, gy as usize) {
                        self.write_px(mem, &l, px, py, color);
                    }
                }
            }
            x = x.saturating_add(g.get_width() as i32);
        }
        self.dirty = true;
    }

    /// Blits a guest GDI surface `{w, h, bpp, trans, pixels...}` at `(dx, dy)`.
    pub fn blit_surface(
        &mut self,
        mem: &mut GuestMem,
        surf: u32,
        dx: i32,
        dy: i32,
        clip: Option<(i32, i32, i32, i32)>,
    ) -> bool {
        let Ok(head) = mem.read_bytes(surf, 16) else {
            return false;
        };
        let w = i32::from_le_bytes([head[0], head[1], head[2], head[3]]);
        let h = i32::from_le_bytes([head[4], head[5], head[6], head[7]]);
        let bpp = i32::from_le_bytes([head[8], head[9], head[10], head[11]]);
        let trans = u32::from_le_bytes([head[12], head[13], head[14], head[15]]);
        if w <= 0 || h <= 0 || w > 2048 || h > 2048 {
            return false;
        }
        let bytes_per = match bpp {
            2 => 2,
            3 => 3,
            4 => 4,
            _ => return false,
        };
        let Ok(pixels) = mem.read_bytes(surf + 16, (w * h * bytes_per) as usize) else {
            return false;
        };
        let idx = self.active_layer(mem);
        let Some(l) = self.read_layer(mem, idx) else {
            return false;
        };
        let (cx0, cy0, cw, ch) = clip.unwrap_or((0, 0, w, h));
        self.blit_count += 1;
        let use_trans = trans != 0xFFFF_FFFF;
        for yy in 0..h {
            if yy < cy0 || yy >= cy0 + ch {
                continue;
            }
            for xx in 0..w {
                if xx < cx0 || xx >= cx0 + cw {
                    continue;
                }
                let off = ((yy * w + xx) * bytes_per) as usize;
                let src = match bpp {
                    2 => {
                        let v = u16::from_le_bytes([pixels[off], pixels[off + 1]]);
                        if use_trans && v as u32 == (trans & 0xFFFF) {
                            continue;
                        }
                        rgb565_to_888(v)
                    }
                    3 => {
                        let v = ((pixels[off] as u32) << 16)
                            | ((pixels[off + 1] as u32) << 8)
                            | pixels[off + 2] as u32;
                        if use_trans && v == (trans & 0xFF_FFFF) {
                            continue;
                        }
                        v
                    }
                    _ => {
                        let v = u32::from_le_bytes([
                            pixels[off],
                            pixels[off + 1],
                            pixels[off + 2],
                            pixels[off + 3],
                        ]);
                        if v >> 24 == 0 || (use_trans && v == trans) {
                            continue;
                        }
                        v & 0xFF_FFFF
                    }
                };
                self.write_px(mem, &l, dx + xx, dy + yy, src);
            }
        }
        self.dirty = true;
        true
    }

    fn read_px(&self, mem: &GuestMem, l: &LayerState, x: i32, y: i32) -> u32 {
        if x < 0 || y < 0 || x >= l.w || y >= l.h || l.buf == 0 {
            return 0;
        }
        if l.fmt == 1 {
            mem.read_u16(l.buf + ((y * l.w + x) as u32) * 2)
                .map(rgb565_to_888)
                .unwrap_or(0)
        } else {
            mem.read_u32(l.buf + ((y * l.w + x) as u32) * 4)
                .map(|v| v & 0xFF_FFFF)
                .unwrap_or(0)
        }
    }

    /// Blits an RGBA8888 buffer (`sw`×`sh`) into the active layer, nearest-neighbour
    /// scaled to `dw`×`dh` at `(dx, dy)`. `mode & 7` selects the D4 transform
    /// (mirror / rotate) exactly like the firmware's `GDI_BitBlt_Ext`.
    #[allow(clippy::too_many_arguments)]
    pub fn blit_rgba_scaled(
        &mut self,
        mem: &mut GuestMem,
        dx: i32,
        dy: i32,
        dw: i32,
        dh: i32,
        rgba: &[u8],
        sw: i32,
        sh: i32,
        mode: u32,
    ) {
        if dw <= 0 || dh <= 0 || sw <= 0 || sh <= 0 {
            return;
        }
        let idx = self.active_layer(mem);
        let Some(l) = self.read_layer(mem, idx) else {
            return;
        };
        let (cx0, cy0, cx1, cy1) = self.layer_bounds(&l);
        if cx1 <= cx0 || cy1 <= cy0 {
            return;
        }
        let mode = mode & 7;
        let (tw, th) = transformed_size(dw, dh, mode);
        for oy in cy0.saturating_sub(dy).max(0)..dh.min(cy1.saturating_sub(dy)) {
            for ox in cx0.saturating_sub(dx).max(0)..dw.min(cx1.saturating_sub(dx)) {
                let (ux, uy) = match mode {
                    1 => (dw - 1 - ox, oy),
                    2 => (dh - 1 - oy, dw - 1 - ox),
                    3 => (ox, dh - 1 - oy),
                    4 => (oy, ox),
                    5 => (oy, dw - 1 - ox),
                    6 => (dw - 1 - ox, dh - 1 - oy),
                    7 => (dh - 1 - oy, ox),
                    _ => (ox, oy),
                };
                let sx = ((ux as i64 * sw as i64) / tw as i64) as i32;
                let sy = ((uy as i64 * sh as i64) / th as i64) as i32;
                if sx < 0 || sy < 0 || sx >= sw || sy >= sh {
                    continue;
                }
                let tx = dx + ox;
                let ty = dy + oy;
                let p = ((sy * sw + sx) * 4) as usize;
                let a = rgba[p + 3];
                if a == 0 {
                    continue;
                }
                // Firmware treats RGB565 magenta as a transparent key.
                if rgba[p] == 0xF8 && rgba[p + 1] == 0x18 && rgba[p + 2] == 0xF8 {
                    continue;
                }
                let (r, g, b) = if a == 255 {
                    (rgba[p], rgba[p + 1], rgba[p + 2])
                } else {
                    let d = self.read_px(mem, &l, tx, ty);
                    let dr = (d >> 16) & 0xFF;
                    let dg = (d >> 8) & 0xFF;
                    let db = d & 0xFF;
                    let aa = a as u32;
                    (
                        ((rgba[p] as u32 * aa + dr * (255 - aa)) / 255) as u8,
                        ((rgba[p + 1] as u32 * aa + dg * (255 - aa)) / 255) as u8,
                        ((rgba[p + 2] as u32 * aa + db * (255 - aa)) / 255) as u8,
                    )
                };
                let color = ((r as u32) << 16) | ((g as u32) << 8) | b as u32;
                self.write_px(mem, &l, tx, ty, color);
            }
        }
        self.blit_count += 1;
        self.dirty = true;
    }

    /// Composite the selected layers into guest memory before a later UpdateEx.
    pub fn flatten(&mut self, mem: &mut GuestMem, layers: &[u32]) {
        let active = self.active_layer(mem);
        let Some(target) = self.read_layer(mem, active) else {
            return;
        };
        for &idx in layers {
            if idx == active {
                continue;
            }
            let Some(src) = self.read_layer(mem, idx) else {
                continue;
            };
            for y in 0..src.h.min(LAYER_MAX_H as i32) {
                for x in 0..src.w.min(LAYER_MAX_W as i32) {
                    if let Some(color) = src.visible_pixel(mem, x, y) {
                        self.write_px(
                            mem,
                            &target,
                            x.saturating_add(src.x),
                            y.saturating_add(src.y),
                            color,
                        );
                    }
                }
            }
        }
        self.dirty = true;
    }

    /// A host frame must not expose scratch layers after a guest presentation.
    pub fn composite(&mut self, mem: &GuestMem) {
        if !self.explicit_updates {
            self.paint(
                mem,
                (0, 0, self.width as i32, self.height as i32),
                &[0, 1, 2, 3],
            );
        }
    }

    pub fn update(&mut self, mem: &GuestMem, rect: (i32, i32, i32, i32), layers: &[u32]) {
        if rect.2 <= 0 || rect.3 <= 0 {
            return;
        }
        self.paint(mem, rect, layers);
        self.explicit_updates = true;
        self.dirty = true;
    }

    fn paint(&mut self, mem: &GuestMem, rect: (i32, i32, i32, i32), layers: &[u32]) {
        let (left, top, w, h) = rect;
        let right = left.saturating_add(w).min(self.width as i32);
        let bottom = top.saturating_add(h).min(self.height as i32);
        let mut writes = 0u64;
        for &idx in layers {
            let Some(l) = self.read_layer(mem, idx) else {
                continue;
            };
            if l.w <= 0 || l.h <= 0 || l.fmt == 0 {
                continue;
            }
            log::debug!(
                "composite layer {idx}: fmt={} at ({},{}) {}x{} buf={:#x} px0={:#x}",
                l.fmt,
                l.x,
                l.y,
                l.w,
                l.h,
                l.buf,
                mem.read_u32(l.buf).unwrap_or(0)
            );

            let before = writes;
            for y in 0..l.h.min(self.height as i32) {
                for x in 0..l.w.min(self.width as i32) {
                    let (px, py) = (l.x.saturating_add(x), l.y.saturating_add(y));
                    if px < left.max(0) || py < top.max(0) || px >= right || py >= bottom {
                        continue;
                    }
                    let Some(color) = l.visible_pixel(mem, x, y) else {
                        continue;
                    };
                    self.present[(py as u32 * self.width + px as u32) as usize] =
                        rgb888_to_565(color);
                    writes += 1;
                }
            }
            log::debug!(
                "layer {idx} wrote {} px (w={} h={} x={} y={} fmt={})",
                writes - before,
                l.w,
                l.h,
                l.x,
                l.y,
                l.fmt
            );
        }
        log::debug!("composite done: writes={writes}");
    }

    /// ARGB pixels for a desktop window.
    pub fn argb_pixels(&self) -> Vec<u32> {
        self.present
            .iter()
            .map(|&c| {
                let v = rgb565_to_888(c);
                0xFF00_0000 | v
            })
            .collect()
    }

    /// RGB565 bytes for a libretro frame.
    pub fn rgb565_bytes(&self) -> Vec<u8> {
        self.present.iter().flat_map(|c| c.to_le_bytes()).collect()
    }
}

impl Default for Gfx {
    fn default() -> Self {
        Self::new(DEFAULT_SCREEN_W, DEFAULT_SCREEN_H)
    }
}
