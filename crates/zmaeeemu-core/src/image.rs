//! IImage / IBitmap objects: resource decoding and guest pixel pools.
//!
//! Applets load graphics through three related object families:
//!
//! * `IImage` (`Display::CreateImage` → `SetData` → `Decode` → `Release`) is a
//!   decoder facade. `SetData` accepts either a path/name or inline encoded
//!   bytes; `Decode` turns it into an `IBitmap`.
//! * `IBitmap` (`Display::LoadBitmap` / `CreateBitmap` / `Decode`) is the
//!   concrete drawing source. Its fields live in guest memory at `+8..+40` and
//!   applets' own GDI reads those directly.
//! * the `surface` facade at `entry + 8` (`SURF_VT_ADDR`) exposes the same
//!   fields through a `GetRect`-style accessor.
//!
//! Records (dimensions, format, colour key, decoded RGBA copy) live host-side
//! in [`ImageStore`]; guest-visible structs and pixels are written into the
//! shim pool so applet code can consume them directly.

use std::collections::BTreeMap;

use crate::consts::*;
use crate::fs::GuestFs;
use crate::mem::GuestMem;

/// ZMCF colour format → bytes per pixel (`.rodata` table 0x5B500).
const CF_BPP: [u32; 5] = [1, 2, 4, 4, 4];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImgKind {
    Entry,
    Surf,
    Bitmap,
}

#[derive(Debug, Clone)]
pub struct ImageRec {
    pub kind: ImgKind,
    pub w: u32,
    pub h: u32,
    pub fmt: u32,
    pub trans: u32,
    pub pixels: u32,
    pub pal: u32,
    pub pal_size: u32,
    pub rgba: Vec<u8>,
    pub name: String,
    pub img_type: u32,
    pub refcnt: i32,
}

impl ImageRec {
    fn new(kind: ImgKind) -> Self {
        Self {
            kind,
            w: 0,
            h: 0,
            fmt: 0,
            trans: 0xFFFF_FFFF,
            pixels: 0,
            pal: 0,
            pal_size: 0,
            rgba: Vec::new(),
            name: String::new(),
            img_type: 0,
            refcnt: 1,
        }
    }
}

#[derive(Debug, Clone)]
pub struct DecodedImage {
    pub w: u32,
    pub h: u32,
    pub fmt: u32,
    pub trans: u32,
    pub rgba: Vec<u8>,
    pub img_type: u32,
}

#[derive(Debug, Clone)]
pub struct ImageStore {
    recs: BTreeMap<u32, ImageRec>,
    next_img: usize,
    next_bmp: usize,
    pix_next: u32,
}

impl Default for ImageStore {
    fn default() -> Self {
        Self::new()
    }
}

impl ImageStore {
    pub fn new() -> Self {
        Self {
            recs: BTreeMap::new(),
            next_img: 0,
            next_bmp: 0,
            pix_next: IMG_PIXEL_BASE,
        }
    }

    fn alloc_pixels(&mut self, mem: &mut GuestMem, bytes: u32) -> u32 {
        let bytes = (bytes + 15) & !15;
        if bytes == 0 || bytes > IMG_PIXEL_SIZE {
            return 0;
        }
        if self.pix_next + bytes > IMG_PIXEL_BASE + IMG_PIXEL_SIZE || self.pix_next < IMG_PIXEL_BASE
        {
            self.pix_next = IMG_PIXEL_BASE;
        }
        let p = self.pix_next;
        self.pix_next += bytes;
        mem.zero(p, bytes);
        p
    }

    fn img_entry_addr(slot: usize) -> u32 {
        IMAGE_POOL_BASE + (slot as u32) * IMAGE_SLOT_STRIDE
    }

    fn bitmap_addr(slot: usize) -> u32 {
        BITMAP_POOL_BASE + (slot as u32) * BITMAP_SLOT_STRIDE
    }

    /// Creates an `IImage` entry (with its paired surface at `entry + 0x40`).
    pub fn create_image(&mut self, mem: &mut GuestMem) -> u32 {
        let count = IMAGE_SLOT_COUNT;
        let mut slot = usize::MAX;
        for i in 0..count {
            let s = (self.next_img + i) % count;
            let entry = Self::img_entry_addr(s);
            if !self.recs.contains_key(&entry) {
                slot = s;
                break;
            }
        }
        if slot == usize::MAX {
            slot = self.next_img % count;
        }
        self.next_img = (slot + 1) % count;
        let entry = Self::img_entry_addr(slot);
        let surf = entry + IMAGE_SURF_OFF;
        mem.zero(entry, IMAGE_SLOT_STRIDE);
        let _ = mem.write_u32(entry, IMAGE_VT_ADDR);
        let _ = mem.write_u32(entry + 4, 0);
        let _ = mem.write_u32(entry + 8, surf);
        let _ = mem.write_u32(entry + 0x18, 0);
        let _ = mem.write_u32(surf, SURF_VT_ADDR);
        let _ = mem.write_u32(surf + 4, 1);
        self.recs.insert(entry, ImageRec::new(ImgKind::Entry));
        self.recs.insert(surf, ImageRec::new(ImgKind::Surf));
        entry
    }

    pub fn release(&mut self, obj: u32) {
        if let Some(r) = self.recs.get_mut(&obj) {
            r.refcnt -= 1;
            if r.refcnt > 0 {
                return;
            }
        }
        let kind = self.recs.get(&obj).map(|r| r.kind);
        self.recs.remove(&obj);
        if kind == Some(ImgKind::Entry) {
            self.recs.remove(&(obj + IMAGE_SURF_OFF));
        }
    }

    pub fn add_ref(&mut self, obj: u32) -> u32 {
        if let Some(r) = self.recs.get_mut(&obj) {
            r.refcnt += 1;
            return r.refcnt as u32;
        }
        0
    }

    pub fn set_transcolor(&mut self, obj: u32, color: u32) {
        if let Some(r) = self.recs.get_mut(&obj) {
            r.trans = color;
            if r.pixels != 0 {
                // Re-derive host pixels with the new colour key.
                r.rgba.clear();
            }
        }
    }

    pub fn dims(&self, obj: u32) -> (u32, u32) {
        if let Some(r) = self.recs.get(&obj) {
            if r.w > 0 && r.h > 0 {
                return (r.w, r.h);
            }
            if r.kind == ImgKind::Entry {
                if let Some(s) = self.recs.get(&(obj + IMAGE_SURF_OFF)) {
                    if s.w > 0 {
                        return (s.w, s.h);
                    }
                }
            }
        }
        (0, 0)
    }

    pub fn img_type(&self, mem: &GuestMem, obj: u32) -> u32 {
        if let Some(r) = self.recs.get(&obj) {
            if r.w > 0 || r.kind != ImgKind::Entry {
                return r.img_type;
            }
        }
        mem.read_u32(obj + 0x18).unwrap_or(0)
    }

    /// Stores decoded data on an image entry (`SetData`).
    pub fn set_image_decoded(
        &mut self,
        mem: &mut GuestMem,
        obj: u32,
        dec: DecodedImage,
        name: &str,
    ) {
        let surf = obj.wrapping_add(IMAGE_SURF_OFF);
        if let Some(r) = self.recs.get_mut(&obj) {
            r.w = dec.w;
            r.h = dec.h;
            r.fmt = dec.fmt;
            r.trans = dec.trans;
            r.rgba = dec.rgba.clone();
            r.name = name.to_string();
            r.img_type = dec.img_type;
        } else {
            let mut r = ImageRec::new(ImgKind::Entry);
            r.w = dec.w;
            r.h = dec.h;
            r.fmt = dec.fmt;
            r.trans = dec.trans;
            r.rgba = dec.rgba.clone();
            r.name = name.to_string();
            r.img_type = dec.img_type;
            self.recs.insert(obj, r);
        }
        // Guest-visible surface fields (IBitmap layout at surf + 8 .. + 40).
        let _ = mem.write_u32(obj + 0x18, dec.img_type);
        let _ = mem.write_u32(surf + 8, dec.w);
        let _ = mem.write_u32(surf + 12, dec.h);
        let _ = mem.write_u32(surf + 16, dec.fmt);
        let _ = mem.write_u32(surf + 20, dec.trans);
        if let Some(sr) = self.recs.get_mut(&surf) {
            sr.w = dec.w;
            sr.h = dec.h;
            sr.fmt = dec.fmt;
            sr.trans = dec.trans;
            sr.name = name.to_string();
            sr.img_type = dec.img_type;
        }
        log::debug!(
            "IImage.SetData(\"{name}\") -> {}x{} fmt={} type={}",
            dec.w,
            dec.h,
            dec.fmt,
            dec.img_type
        );
    }

    pub fn load_image_file(
        &mut self,
        mem: &mut GuestMem,
        obj: u32,
        path: &str,
        fs: &GuestFs,
    ) -> bool {
        let Some(real) = fs.resolve(path, false) else {
            log::debug!("IImage.SetData: resource \"{path}\" not found");
            return false;
        };
        let Ok(bytes) = std::fs::read(&real) else {
            return false;
        };
        let Some(dec) = decode_bytes(&bytes) else {
            log::debug!(
                "IImage.SetData: cannot decode {real:?} ({} bytes)",
                bytes.len()
            );
            return false;
        };
        self.set_image_decoded(mem, obj, dec, &real.to_string_lossy());
        true
    }

    pub fn load_image_bytes(&mut self, mem: &mut GuestMem, obj: u32, data: &[u8]) -> bool {
        let Some(dec) = decode_bytes(data) else {
            log::debug!(
                "IImage.SetData: inline data ({} bytes) not decodable",
                data.len()
            );
            return false;
        };
        self.set_image_decoded(mem, obj, dec, "<memory>");
        true
    }

    /// `IImage::Decode`: builds an `IBitmap` holding RGBA pixels in guest memory.
    pub fn decode_to_bitmap(&mut self, mem: &mut GuestMem, entry: u32, out_ptr: u32) -> i32 {
        let src = match self.recs.get(&entry) {
            Some(r) if !r.rgba.is_empty() => (r.w, r.h, r.rgba.clone(), r.name.clone()),
            _ => {
                if out_ptr != 0 {
                    let _ = mem.write_u32(out_ptr, 0);
                }
                log::debug!("IImage.Decode: entry {entry:#x} has no decoded data");
                return -1;
            }
        };
        let (w, h, rgba, name) = src;
        let Some(obj) = self.alloc_bitmap_obj(mem, w, h, 3, 0xFFFF_FFFF, Some(&rgba), &name) else {
            return -1;
        };
        let _ = mem.write_u32(entry + 8, obj);
        if let Some(r) = self.recs.get_mut(&entry) {
            r.w = w;
            r.h = h;
            r.fmt = 3;
            r.rgba = rgba;
        }
        if let Some(r) = self.recs.get_mut(&(entry + IMAGE_SURF_OFF)) {
            r.w = w;
            r.h = h;
            r.fmt = 3;
        }
        if out_ptr != 0 {
            let _ = mem.write_u32(out_ptr, obj);
            let _ = mem.write_u32(out_ptr + 4, 0);
            let _ = mem.write_u32(out_ptr + 8, w);
            let _ = mem.write_u32(out_ptr + 12, h);
        }
        log::debug!("IImage.Decode -> bitmap {obj:#x} {w}x{h}");
        0
    }

    pub fn load_bitmap(
        &mut self,
        mem: &mut GuestMem,
        name: &str,
        fs: &GuestFs,
        out_ptr: u32,
    ) -> i32 {
        if out_ptr != 0 {
            let _ = mem.write_u32(out_ptr, 0);
        }
        let Some(real) = fs.resolve(name, false) else {
            log::debug!("LoadBitmap(\"{name}\"): not found");
            return -1;
        };
        let Ok(buf) = std::fs::read(&real) else {
            return -1;
        };
        if buf.len() < 20 || &buf[0..4] != b"ZMBM" {
            log::debug!("LoadBitmap(\"{name}\"): not a ZMBM file");
            return -1;
        }
        let wh = u32::from_le_bytes([buf[4], buf[5], buf[6], buf[7]]);
        let fpf = u32::from_le_bytes([buf[8], buf[9], buf[10], buf[11]]);
        let trans = u32::from_le_bytes([buf[12], buf[13], buf[14], buf[15]]);
        let palsize = u32::from_le_bytes([buf[16], buf[17], buf[18], buf[19]]);
        let w = wh & 0xFFFF;
        let h = wh >> 16;
        let fmt = fpf & 0xFFFF;
        let palflag = (fpf >> 16) != 0;
        let bpp = match CF_BPP.get(fmt as usize) {
            Some(&b) => b,
            None => return -1,
        };
        if w == 0 || h == 0 || w > 4096 || h > 4096 {
            log::warn!("LoadBitmap(\"{name}\"): bad size {w}x{h}");
            return -1;
        }
        let px_raw = (w as usize) * (h as usize) * (bpp as usize);
        if 20 + px_raw > buf.len() {
            log::warn!(
                "LoadBitmap(\"{name}\"): truncated ({w}x{h} fmt={fmt} needs {}, has {})",
                20 + px_raw,
                buf.len()
            );
            return -1;
        }
        let px = self.alloc_pixels(mem, px_raw as u32);
        if px == 0 {
            return -1;
        }
        let _ = mem.write(px, &buf[20..20 + px_raw]);
        let mut pal = 0u32;
        let mut pal_size = 0u32;
        if palflag && palsize > 0 && 20 + px_raw + palsize as usize <= buf.len() {
            let p = self.alloc_pixels(mem, palsize);
            if p != 0 {
                let _ = mem.write(p, &buf[20 + px_raw..20 + px_raw + palsize as usize]);
                pal = p;
                pal_size = palsize;
            }
        }
        let rgba = decode_guest_pixels(
            mem, w, h, fmt, trans, pal, pal_size, px, 0, 0, w as i32, h as i32, true,
        )
        .map(|(_, _, v)| v)
        .unwrap_or_default();
        let Some(obj) = self.alloc_bitmap_obj_with_pixels(
            mem, w, h, fmt, trans, palflag, pal, pal_size, px, rgba, name,
        ) else {
            return -1;
        };
        if out_ptr != 0 {
            let _ = mem.write_u32(out_ptr, obj);
        }
        log::debug!(
            "LoadBitmap(\"{name}\") -> {obj:#x} {w}x{h} fmt={fmt} trans={trans:#010x} pix={px:#x}"
        );
        0
    }

    pub fn create_bitmap(
        &mut self,
        mem: &mut GuestMem,
        w: u32,
        h: u32,
        fmt: u32,
        out_ptr: u32,
    ) -> i32 {
        if out_ptr == 0 {
            return -4;
        }
        let _ = mem.write_u32(out_ptr, 0);
        let bpp = match CF_BPP.get(fmt as usize) {
            Some(&b) => b,
            None => return -4,
        };
        if w == 0 || h == 0 || w > 4096 || h > 4096 {
            return -4;
        }
        let px = (w * h * bpp + 3) & !3;
        let pal_bytes = if fmt == 0 { 512 } else { 0 };
        let base = self.alloc_pixels(mem, px + pal_bytes);
        if base == 0 {
            return -2;
        }
        let pal = if fmt == 0 { base + px } else { 0 };
        let Some(obj) = self.alloc_bitmap_obj_with_pixels(
            mem,
            w,
            h,
            fmt,
            0xFFFF_FFFF,
            fmt == 0,
            pal,
            pal_bytes,
            base,
            Vec::new(),
            "<created>",
        ) else {
            return -2;
        };
        let _ = mem.write_u32(out_ptr, obj);
        log::debug!("CreateBitmap({w}x{h} fmt={fmt}) -> {obj:#x} pix={base:#x}");
        0
    }

    #[allow(clippy::too_many_arguments)]
    fn alloc_bitmap_obj_with_pixels(
        &mut self,
        mem: &mut GuestMem,
        w: u32,
        h: u32,
        fmt: u32,
        trans: u32,
        pal_flag: bool,
        pal: u32,
        pal_size: u32,
        px: u32,
        rgba: Vec<u8>,
        name: &str,
    ) -> Option<u32> {
        let count = BITMAP_SLOT_COUNT;
        let mut slot = usize::MAX;
        for i in 0..count {
            let s = (self.next_bmp + i) % count;
            let addr = Self::bitmap_addr(s);
            if !self.recs.contains_key(&addr) {
                slot = s;
                break;
            }
        }
        if slot == usize::MAX {
            slot = self.next_bmp % count;
        }
        self.next_bmp = (slot + 1) % count;
        let obj = Self::bitmap_addr(slot);
        mem.zero(obj, BITMAP_SLOT_STRIDE);
        let _ = mem.write_u32(obj, BITMAP_VT_ADDR);
        let _ = mem.write_u32(obj + 4, 1);
        let _ = mem.write_u32(obj + 8, w);
        let _ = mem.write_u32(obj + 12, h);
        let _ = mem.write_u32(obj + 16, fmt);
        let _ = mem.write_u32(obj + 20, trans);
        let _ = mem.write_u32(obj + 24, u32::from(pal_flag));
        let _ = mem.write_u32(obj + 28, pal);
        let _ = mem.write_u32(obj + 32, pal_size);
        let _ = mem.write_u32(obj + 36, px);
        let _ = mem.write_u32(obj + 40, pal_size);
        let mut r = ImageRec::new(ImgKind::Bitmap);
        r.w = w;
        r.h = h;
        r.fmt = fmt;
        r.trans = trans;
        r.pixels = px;
        r.pal = pal;
        r.pal_size = pal_size;
        r.rgba = rgba;
        r.name = name.to_string();
        self.recs.insert(obj, r);
        Some(obj)
    }

    #[allow(clippy::too_many_arguments)]
    fn alloc_bitmap_obj(
        &mut self,
        mem: &mut GuestMem,
        w: u32,
        h: u32,
        fmt: u32,
        trans: u32,
        rgba: Option<&[u8]>,
        name: &str,
    ) -> Option<u32> {
        let bpp = *CF_BPP.get(fmt as usize)?;
        let px = self.alloc_pixels(mem, w * h * bpp);
        if px == 0 {
            return None;
        }
        if let Some(rgba) = rgba {
            if fmt >= 3 {
                // Guest pixels are 0xAARRGGBB (bytes B,G,R,A).
                let mut out = vec![0u8; (w * h * 4) as usize];
                for i in 0..(w * h) as usize {
                    out[i * 4] = rgba[i * 4 + 2];
                    out[i * 4 + 1] = rgba[i * 4 + 1];
                    out[i * 4 + 2] = rgba[i * 4];
                    out[i * 4 + 3] = rgba[i * 4 + 3];
                }
                let _ = mem.write(px, &out);
            } else {
                write_guest_pixels(mem, px, w, h, fmt, rgba);
            }
        }
        self.alloc_bitmap_obj_with_pixels(
            mem,
            w,
            h,
            fmt,
            trans,
            false,
            0,
            0,
            px,
            rgba.map(|v| v.to_vec()).unwrap_or_default(),
            name,
        )
    }

    /// Returns decoded RGBA8888 pixels for any image/bitmap/surface object.
    pub fn get_rgba(&self, mem: &GuestMem, obj: u32) -> Option<(u32, u32, Vec<u8>)> {
        if obj == 0 {
            return None;
        }
        if let Some(r) = self.recs.get(&obj) {
            if !r.rgba.is_empty() && r.w > 0 && r.h > 0 {
                return Some((r.w, r.h, r.rgba.clone()));
            }
            if r.pixels != 0 && r.w > 0 && r.h > 0 && r.fmt <= 4 {
                let (_, _, v) = decode_guest_pixels(
                    mem, r.w, r.h, r.fmt, r.trans, r.pal, r.pal_size, r.pixels, 0, 0, r.w as i32,
                    r.h as i32, true,
                )?;
                return Some((r.w, r.h, v));
            }
            if r.kind == ImgKind::Entry {
                let surf = mem.read_u32(obj + 8).ok()?;
                if surf != 0 && surf != obj && surf != obj + IMAGE_SURF_OFF {
                    return self.get_rgba(mem, surf);
                }
                if let Some(sr) = self.recs.get(&(obj + IMAGE_SURF_OFF)) {
                    if !sr.rgba.is_empty() {
                        return Some((sr.w, sr.h, sr.rgba.clone()));
                    }
                }
            }
        }
        // Legacy bitmap singleton or externally shaped object: read the
        // IBitmap header straight from guest memory (at +8).
        if let Ok(info) = mem.read_bytes(obj + 8, 0x20) {
            let w = u32::from_le_bytes([info[0], info[1], info[2], info[3]]);
            let h = u32::from_le_bytes([info[4], info[5], info[6], info[7]]);
            let fmt = u32::from_le_bytes([info[8], info[9], info[10], info[11]]);
            let trans = u32::from_le_bytes([info[12], info[13], info[14], info[15]]);
            let pal_flag = u32::from_le_bytes([info[16], info[17], info[18], info[19]]) != 0;
            let pal = u32::from_le_bytes([info[20], info[21], info[22], info[23]]);
            let pal_size = u32::from_le_bytes([info[24], info[25], info[26], info[27]]);
            let px = u32::from_le_bytes([info[28], info[29], info[30], info[31]]);
            if w > 0
                && h > 0
                && w <= 4096
                && h <= 4096
                && px != 0
                && fmt <= 4
                && (pal_flag || fmt != 0)
            {
                let (_, _, v) = decode_guest_pixels(
                    mem, w, h, fmt, trans, pal, pal_size, px, 0, 0, w as i32, h as i32, true,
                )?;
                return Some((w, h, v));
            }
        }
        None
    }

    /// Converts an `IBitmap::GetInfo` block (`{w,h,fmt,trans,palflag,pal,palsize,unused,pix}`)
    /// into RGBA, cropped to `(sx,sy,sw,sh)` (falls back to the whole bitmap).
    #[allow(clippy::too_many_arguments)]
    pub fn bitmap_info_rgba(
        &self,
        mem: &GuestMem,
        info: u32,
        sx: i32,
        sy: i32,
        sw: i32,
        sh: i32,
        enable_key: bool,
    ) -> Option<(i32, i32, Vec<u8>)> {
        let b = mem.read_bytes(info, 0x20).ok()?;
        let w = u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as i32;
        let h = u32::from_le_bytes([b[4], b[5], b[6], b[7]]) as i32;
        let fmt = u32::from_le_bytes([b[8], b[9], b[10], b[11]]);
        let trans = u32::from_le_bytes([b[12], b[13], b[14], b[15]]);
        let pal = u32::from_le_bytes([b[20], b[21], b[22], b[23]]);
        let pal_size = u32::from_le_bytes([b[24], b[25], b[26], b[27]]);
        let px = u32::from_le_bytes([b[28], b[29], b[30], b[31]]);
        if w <= 0 || h <= 0 || w > 4096 || h > 4096 || fmt > 4 || px == 0 {
            return None;
        }
        let mut rx = sx;
        let mut ry = sy;
        let mut rw = sw;
        let mut rh = sh;
        if rw <= 0 || rh <= 0 || rx < 0 || ry < 0 || rx + rw > w || ry + rh > h {
            rx = 0;
            ry = 0;
            rw = w;
            rh = h;
        }
        let (_, _, v) = decode_guest_pixels(
            mem, w as u32, h as u32, fmt, trans, pal, pal_size, px, rx, ry, rw, rh, enable_key,
        )?;
        Some((rw, rh, v))
    }

    /// Number of live records, for diagnostics/tests.
    pub fn live_count(&self) -> usize {
        self.recs.len()
    }
}

fn write_guest_pixels(mem: &mut GuestMem, px: u32, w: u32, h: u32, fmt: u32, rgba: &[u8]) {
    match fmt {
        1 => {
            let mut out = Vec::with_capacity((w * h * 2) as usize);
            for i in 0..(w * h) as usize {
                let r = (rgba[i * 4] as u16 * 31 / 255) << 11;
                let g = (rgba[i * 4 + 1] as u16 * 63 / 255) << 5;
                let b = rgba[i * 4 + 2] as u16 * 31 / 255;
                out.extend_from_slice(&(r | g | b).to_le_bytes());
            }
            let _ = mem.write(px, &out);
        }
        2 => {
            let mut out = Vec::with_capacity((w * h * 4) as usize);
            for i in 0..(w * h) as usize {
                let v = 0xFF00_0000u32
                    | ((rgba[i * 4] as u32) << 16)
                    | ((rgba[i * 4 + 1] as u32) << 8)
                    | rgba[i * 4 + 2] as u32;
                out.extend_from_slice(&v.to_le_bytes());
            }
            let _ = mem.write(px, &out);
        }
        _ => {}
    }
}

/// Decodes guest pixel data (`fmt`: ZMCF, `pixels` points at raw pixels) into a
/// cropped RGBA8888 buffer.
#[allow(clippy::too_many_arguments)]
fn decode_guest_pixels(
    mem: &GuestMem,
    w: u32,
    h: u32,
    fmt: u32,
    trans: u32,
    pal: u32,
    pal_size: u32,
    pixels: u32,
    sx: i32,
    sy: i32,
    sw: i32,
    sh: i32,
    enable_key: bool,
) -> Option<(i32, i32, Vec<u8>)> {
    let bpp = *CF_BPP.get(fmt as usize)?;
    if w == 0 || h == 0 || sw <= 0 || sh <= 0 {
        return None;
    }
    let (sx, sy, sw, sh) = (sx.max(0) as u32, sy.max(0) as u32, sw as u32, sh as u32);
    if sx + sw > w || sy + sh > h {
        return None;
    }
    let row_bytes = (w as usize) * (bpp as usize);
    let mut crop = vec![0u8; (sw as usize) * (sh as usize) * (bpp as usize)];
    for y in 0..sh as usize {
        let mut row = vec![0u8; row_bytes];
        mem.read(pixels + (sy + y as u32) * w * bpp, &mut row)
            .ok()?;
        let src =
            &row[(sx as usize) * (bpp as usize)..(sx as usize + sw as usize) * (bpp as usize)];
        let dst =
            &mut crop[y * (sw as usize) * (bpp as usize)..(y + 1) * (sw as usize) * (bpp as usize)];
        dst.copy_from_slice(src);
    }
    let pal_data = if fmt == 0 && pal != 0 && pal_size >= 2 {
        mem.read_bytes(pal, pal_size as usize).unwrap_or_default()
    } else {
        Vec::new()
    };
    let rgba = decode_raw(&crop, sw, sh, fmt, trans, &pal_data, pal_size, enable_key)?;
    Some((sw as i32, sh as i32, rgba))
}

/// Decodes tightly packed pixels (`sw * sh * bpp`) into RGBA8888.
#[allow(clippy::too_many_arguments)]
fn decode_raw(
    data: &[u8],
    sw: u32,
    sh: u32,
    fmt: u32,
    trans: u32,
    pal_data: &[u8],
    pal_size: u32,
    enable_key: bool,
) -> Option<Vec<u8>> {
    let bpp = *CF_BPP.get(fmt as usize)? as usize;
    let n = (sw as usize) * (sh as usize);
    if data.len() < n * bpp {
        return None;
    }
    let key = if enable_key && (trans as i32) >= 0 {
        Some(trans)
    } else {
        None
    };
    let mut rgba = vec![0u8; n * 4];
    for i in 0..n {
        let o = i * 4;
        let (r, g, b, a) = match fmt {
            0 => {
                let idx = data[i] as usize;
                if pal_data.is_empty() {
                    (0, 0, 0, 255)
                } else if pal_size >= 1024 && pal_data.len() >= (idx + 1) * 4 {
                    let v = u32::from_le_bytes([
                        pal_data[idx * 4],
                        pal_data[idx * 4 + 1],
                        pal_data[idx * 4 + 2],
                        pal_data[idx * 4 + 3],
                    ]);
                    (
                        ((v >> 16) & 0xFF) as u8,
                        ((v >> 8) & 0xFF) as u8,
                        (v & 0xFF) as u8,
                        ((v >> 24) & 0xFF) as u8,
                    )
                } else if pal_data.len() >= (idx + 1) * 2 {
                    let v = u16::from_le_bytes([pal_data[idx * 2], pal_data[idx * 2 + 1]]);
                    (
                        (((v >> 11) & 0x1F) * 255 / 31) as u8,
                        (((v >> 5) & 0x3F) * 255 / 63) as u8,
                        ((v & 0x1F) * 255 / 31) as u8,
                        255,
                    )
                } else {
                    (0, 0, 0, 255)
                }
            }
            1 => {
                let v = u16::from_le_bytes([data[i * 2], data[i * 2 + 1]]);
                if key.is_some_and(|k| (k & 0xFFFF) == v as u32) {
                    (0, 0, 0, 0)
                } else {
                    (
                        (((v >> 11) & 0x1F) * 255 / 31) as u8,
                        (((v >> 5) & 0x3F) * 255 / 63) as u8,
                        ((v & 0x1F) * 255 / 31) as u8,
                        255,
                    )
                }
            }
            2 => {
                let v = u32::from_le_bytes([
                    data[i * 4],
                    data[i * 4 + 1],
                    data[i * 4 + 2],
                    data[i * 4 + 3],
                ]);
                if key.is_some_and(|k| (k & 0xFF_FFFF) == (v & 0xFF_FFFF)) {
                    (0, 0, 0, 0)
                } else {
                    (
                        ((v >> 16) & 0xFF) as u8,
                        ((v >> 8) & 0xFF) as u8,
                        (v & 0xFF) as u8,
                        255,
                    )
                }
            }
            _ => {
                let v = u32::from_le_bytes([
                    data[i * 4],
                    data[i * 4 + 1],
                    data[i * 4 + 2],
                    data[i * 4 + 3],
                ]);
                if key.is_some_and(|k| k == v) {
                    (0, 0, 0, 0)
                } else {
                    (
                        ((v >> 16) & 0xFF) as u8,
                        ((v >> 8) & 0xFF) as u8,
                        (v & 0xFF) as u8,
                        ((v >> 24) & 0xFF) as u8,
                    )
                }
            }
        };
        rgba[o] = r;
        rgba[o + 1] = g;
        rgba[o + 2] = b;
        rgba[o + 3] = a;
    }
    Some(rgba)
}

/// Whether a blob starts with a known encoded-image magic.
pub fn looks_like_image(d: &[u8]) -> bool {
    (d.len() >= 8 && &d[0..4] == b"ZMBM")
        || d.starts_with(b"\x89PNG\r\n\x1a\n")
        || d.starts_with(&[0xFF, 0xD8])
        || d.starts_with(b"GIF8")
        || d.starts_with(b"BM")
}

/// Decodes a standalone image blob (PNG/JPEG/GIF/BMP or `.zbmp`/`ZMBM`).
pub fn decode_bytes(data: &[u8]) -> Option<DecodedImage> {
    if data.len() >= 8 && &data[0..4] == b"ZMBM" {
        return decode_zbmp(data);
    }
    let img_type = if data.starts_with(b"\x89PNG\r\n\x1a\n") {
        1
    } else if data.starts_with(&[0xFF, 0xD8]) {
        2
    } else if data.starts_with(b"GIF8") {
        0
    } else if data.starts_with(b"BM") {
        1
    } else {
        return None;
    };
    let img = image::load_from_memory(data).ok()?;
    let rgba = img.to_rgba8();
    let (w, h) = (rgba.width(), rgba.height());
    if w == 0 || h == 0 {
        return None;
    }
    Some(DecodedImage {
        w,
        h,
        fmt: 3,
        trans: 0xFFFF_FFFF,
        rgba: rgba.into_raw(),
        img_type,
    })
}

fn decode_zbmp(data: &[u8]) -> Option<DecodedImage> {
    if data.len() < 20 {
        return None;
    }
    let wh = u32::from_le_bytes([data[4], data[5], data[6], data[7]]);
    let fpf = u32::from_le_bytes([data[8], data[9], data[10], data[11]]);
    let trans = u32::from_le_bytes([data[12], data[13], data[14], data[15]]);
    let palsize = u32::from_le_bytes([data[16], data[17], data[18], data[19]]);
    let w = wh & 0xFFFF;
    let h = wh >> 16;
    let fmt = fpf & 0xFFFF;
    let palflag = (fpf >> 16) != 0;
    let bpp = *CF_BPP.get(fmt as usize)?;
    if w == 0 || h == 0 || w > 4096 || h > 4096 {
        return None;
    }
    let px_raw = (w as usize) * (h as usize) * (bpp as usize);
    if 20 + px_raw > data.len() {
        return None;
    }
    let pal_bytes = if palflag && palsize as usize <= data.len().saturating_sub(20 + px_raw) {
        palsize
    } else {
        0
    };
    let pal_data = if pal_bytes > 0 {
        &data[20 + px_raw..20 + px_raw + pal_bytes as usize]
    } else {
        &[]
    };
    let rgba = decode_raw(
        &data[20..20 + px_raw],
        w,
        h,
        fmt,
        trans,
        pal_data,
        pal_bytes,
        true,
    )?;
    Some(DecodedImage {
        w,
        h,
        fmt,
        trans,
        rgba,
        img_type: 1,
    })
}
