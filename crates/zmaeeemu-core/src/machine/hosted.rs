//! Minimal host for components with a null standalone handler.
//! Only local windows are supported. There is no account or network session.
use super::*;
use plat::host as abi;

#[derive(Default)]
pub(super) struct Host {
    context: u32,
    window: Option<Window>,
    rows: Vec<u32>,
    focus: usize,
    show_menu: bool,
    dirty: bool,
}

struct Window {
    callback: u32,
    nodes: Vec<Node>,
    menu: Vec<String>,
    popup: Vec<String>,
}

struct Node {
    kind: u32,
    flags: u32,
    name: String,
    text: String,
    addr: u32,
    height: i32,
}

// Compiled widget tags.
const VBOX: u32 = 5;
const HBOX: u32 = 6;
const LABEL: u32 = 10;
const MENU: u32 = 14;
const SPACE: u32 = 15;
const WINDOW: u32 = 24;
const BAR: u32 = 0xff285c89;
const CANVAS: u32 = 0xfff6f6f6;

// Compiled layouts store byte lengths including the trailing NUL.
fn word(data: &mut &[u8]) -> Option<u32> {
    Some(u32::from_le_bytes(data.split_off(..4)?.try_into().ok()?))
}

fn string(data: &mut &[u8]) -> Option<String> {
    let len = word(data)? as usize;
    if len == 0 {
        return Some(String::new());
    }
    let bytes = data.split_off(..len)?.strip_suffix(&[0])?;
    Some(std::str::from_utf8(bytes).ok()?.to_owned())
}

impl Window {
    fn parse(mut data: &[u8], callback: u32) -> Option<Self> {
        let mut w = Self {
            callback,
            nodes: Vec::new(),
            menu: Vec::new(),
            popup: Vec::new(),
        };
        if !data.starts_with(&WINDOW.to_le_bytes()) {
            return None;
        }
        w.node(&mut data, 0)?;
        Some(w)
    }

    fn node(&mut self, data: &mut &[u8], depth: usize) -> Option<()> {
        if self.nodes.len() >= 64 || depth > 12 {
            return None;
        }
        let kind = word(data)?;
        let flags = word(data)?;
        let name = string(data)?;
        let text = string(data)?;
        let mut children = 0;
        let height;
        match kind {
            // Window, vertical and horizontal boxes. A scrollbar can
            // replace the absent-scrollbar sentinel before the child count.
            WINDOW | VBOX | HBOX => {
                let props = data.split_off(..28)?;
                height = i32::from(u16::from_le_bytes([props[10], props[11]]));
                match word(data)? {
                    u32::MAX => {}
                    18 => {
                        data.split_off(..64)?;
                    }
                    _ => return None,
                }
                children = word(data)?;
            }
            LABEL => {
                let props = data.split_off(..48)?;
                height = i32::from(u16::from_le_bytes([props[10], props[11]]));
            }
            SPACE => {
                height = (word(data)? >> 16) as i32;
            }
            8 => {
                let props = data.split_off(..99)?;
                height = i32::from(u16::from_le_bytes([props[10], props[11]]));
            }
            MENU => {
                height = word(data)? as i32;
                data.split_off(..164)?;
                for _ in 0..4 {
                    self.menu.push(string(data)?);
                }
                match word(data)? {
                    u32::MAX => {}
                    12 => {
                        word(data)?;
                        string(data)?;
                        string(data)?;
                        data.split_off(..140)?;
                        let count = word(data)?;
                        if count > 16 {
                            return None;
                        }
                        for _ in 0..count {
                            if word(data)? != 13 {
                                return None;
                            }
                            word(data)?;
                            string(data)?;
                            self.popup.push(string(data)?);
                            if word(data)? != u32::MAX {
                                return None;
                            }
                        }
                    }
                    _ => return None,
                }
                word(data)?;
            }
            _ => return None,
        }
        self.nodes.push(Node {
            kind,
            flags,
            name,
            text,
            addr: 0,
            height,
        });
        for _ in 0..children {
            self.node(data, depth + 1)?;
        }
        if matches!(kind, WINDOW | VBOX | HBOX) {
            word(data)?;
        }
        Some(())
    }
}

impl ZmaeeMachine {
    fn guest_callback(&self, addr: u32) -> bool {
        let isa = if self.mips.is_some() {
            addr & 1 == 1
        } else {
            addr & 3 == 0
        };
        isa && (addr & !1)
            .checked_sub(APPLET_ENTRY_OFF)
            .is_some_and(|i| i.saturating_add(4) <= self.app.payload_size)
    }

    pub(super) fn component_exports(&self, handler: u32) -> Option<(u32, u32)> {
        let entry = |off| self.mem.read_u32(API_SLOT + off).ok();
        let in_code = |addr: u32| self.guest_callback(addr);
        let configure = entry(abi::CONFIGURE)?;
        let dispatch = entry(abi::DISPATCH)?;
        if ![entry(0)?, entry(4)?, handler, configure, dispatch]
            .into_iter()
            .all(in_code)
            || dispatch == handler
            || configure == dispatch
        {
            return None;
        }
        // Both ISAs use a tiny return-zero standalone event stub.
        let stub = if self.mips.is_some() {
            self.mem.read_u32(handler & !1).ok()? == 0x6a00_e820
        } else {
            self.mem.read_u32(handler).ok()? == 0xe3a0_0000
                && self.mem.read_u32(handler + 4).ok()? == 0xe12f_ff1e
        };
        stub.then_some((configure, dispatch))
    }

    pub(super) fn start_component(&mut self, configure: u32, dispatch: u32) {
        let callbacks = self.heap_alloc(abi::CALLBACK_SIZE);
        if callbacks == 0 {
            return;
        }
        self.hosted = Some(Host::default());
        for off in (0..abi::CALLBACK_SIZE).step_by(4) {
            let _ = self
                .mem
                .write_u32(callbacks + off, plat::trap(abi::BASE + off));
        }
        self.fill_vtable(abi::UI_TABLE, abi::END - abi::UI_TABLE);
        // Supply only the guest directory. No user ID or payment buffer.
        let _ = self.mem.write(INIT_CTX, b"dir=.\\\r\n\0");
        self.call_guest(
            configure,
            self.instance,
            callbacks,
            INIT_CTX,
            0,
            CALLBACK_BUDGET,
        );
        self.handler = dispatch;
        self.call_guest(dispatch, self.instance, 0, 0, 0, CALLBACK_BUDGET);
        self.present_window();
    }

    fn load_window(&mut self, ptr: u32, callback: u32) -> Option<u32> {
        if !self.guest_callback(callback) {
            return None;
        }
        let addr = self.mem.read_u32(ptr).ok()?;
        let data = self.mem.read_bytes(addr, 4096).ok()?;
        let mut window = Window::parse(&data, callback)?;
        let size = window
            .nodes
            .iter()
            .map(|n| abi::WIDGET_SIZE + ((n.name.len() + n.text.len() + 5) as u32 & !3))
            .sum();
        let mut p = self.heap_alloc(size);
        if p == 0 {
            return None;
        }
        let root = p;
        for n in &mut window.nodes {
            n.addr = p;
            let name = p + abi::WIDGET_SIZE;
            let text = name + n.name.len() as u32 + 1;
            self.mem.write_u32(p, root).ok()?;
            self.mem.write_u32(p + abi::KIND, n.kind).ok()?;
            self.mem.write_u32(p + abi::FLAGS, n.flags).ok()?;
            self.mem.write_u32(p + abi::NAME, name).ok()?;
            self.mem.write_u32(p + abi::LABEL, text).ok()?;
            self.mem.write(name, n.name.as_bytes()).ok()?;
            self.mem.write(text, n.text.as_bytes()).ok()?;
            p = (text + n.text.len() as u32 + 4) & !3;
        }
        self.hosted.as_mut()?.window = Some(window);
        Some(root)
    }

    pub(super) fn host_service(&mut self, slot: u32) -> TrapResult {
        let (a, b) = (self.arg(0), self.arg(1));
        let host = self.hosted.as_mut().unwrap();
        let window = host.window.as_ref();
        let value = match slot {
            abi::UI => abi::UI_TABLE,
            abi::DISPLAY => DISPLAY_OBJ,
            abi::INPUT if a == abi::KEY_DOWN => u32::from(host.input(b)),
            abi::INPUT if a == abi::KEY_UP => 0,
            abi::GET_CONTEXT => host.context,
            abi::SET_CONTEXT => {
                host.context = a;
                0
            }
            abi::WINDOW if window.is_none() => self.load_window(a, b).unwrap_or_else(|| {
                log::warn!("Unsupported component window at {a:#x}");
                0
            }),
            abi::CURRENT => window.map_or(0, |w| w.nodes[0].addr),
            abi::FIND | abi::LOOKUP => {
                let name = self
                    .mem
                    .read_cstr(if slot == abi::FIND { b } else { a }, 128)
                    .unwrap_or_default();
                window
                    .and_then(|w| w.nodes.iter().find(|n| n.name == name))
                    .map_or(0, |n| n.addr)
            }
            abi::APPEND
                if host.rows.len() < 64 && b != 0 && self.mem.contains(b, abi::ROW_SIZE) =>
            {
                host.rows.push(b);
                1
            }
            abi::TEXT if self.mem.contains(b, 16) => {
                let rect = self.read_rect(b);
                let chars = self.read_text(self.arg(3), self.arg(4).min(1024));
                self.gfx
                    .draw_text(&mut self.mem, rect, &chars, 0xffffffff, 0x14);
                1
            }
            abi::HEADER | abi::ROW if self.mem.contains(b, 16) => {
                let (x, y, w, h) = self.read_rect(b);
                let colour = if slot == abi::HEADER {
                    BAR
                } else if self.arg(3) != 0 {
                    0xff2979b3
                } else {
                    0xff33485b
                };
                self.gfx.fill_rect(&mut self.mem, x, y, w, h, colour);
                1
            }
            _ => return self.unknown_service(slot),
        };
        TrapResult::value(value)
    }

    fn widget_event(&mut self, target: u32, widget: u32, kind: u32, data: u32) {
        let _ = self.mem.write_u32(INIT_CTX, kind);
        let _ = self.mem.write_u32(INIT_CTX + abi::EVENT_DATA, data);
        self.call_guest(target, widget, INIT_CTX, 0, 0, CALLBACK_BUDGET);
    }

    fn widget_rect(&mut self, p: u32, y: i32, h: i32) {
        for (i, v) in [0, y, self.screen.0 as i32, h].into_iter().enumerate() {
            let _ = self.mem.write_u16(p + abi::BOUNDS + i as u32 * 2, v as u16);
        }
    }

    // Run owner-draw callbacks only after the guest returns from initialization.
    fn present_window(&mut self) {
        let Some(window) = self.hosted.as_ref().and_then(|h| h.window.as_ref()) else {
            return;
        };
        let root = window.nodes[0].addr;
        let callback = window.callback;
        let width = self.screen.0 as i32;
        let height = self.screen.1 as i32;
        let mut y = 0;
        let mut custom = Vec::new();
        self.gfx
            .fill_rect(&mut self.mem, 0, 0, width, height, CANVAS);
        for n in &window.nodes {
            let h = n.height.clamp(0, height);
            match n.kind {
                LABEL => {
                    let top = y == 0;
                    let h = h.max(if top { 30 } else { 22 });
                    if top {
                        self.gfx.fill_rect(&mut self.mem, 0, y, width, h, BAR);
                    }
                    if n.flags & abi::CUSTOM_DRAW != 0 && n.text.is_empty() {
                        custom.push((n.addr, y, h));
                    } else {
                        self.gfx.draw_text(
                            &mut self.mem,
                            (10, y, width - 20, h),
                            &n.text.encode_utf16().collect::<Vec<_>>(),
                            if top { 0xffffffff } else { 0xff222222 },
                            if top { 0x14 } else { 0x10 },
                        );
                    }
                    y += h;
                }
                8 => {
                    self.gfx
                        .fill_rect(&mut self.mem, 10, y, width - 20, h, 0xffffffff);
                    self.gfx
                        .draw_rect(&mut self.mem, 10, y, width - 20, h, 0xff808080);
                    y += h;
                }
                MENU => {
                    self.gfx
                        .fill_rect(&mut self.mem, 0, height - h, width, h, BAR);
                    for (i, s) in window.menu.iter().take(3).enumerate() {
                        self.gfx.draw_text(
                            &mut self.mem,
                            (width * i as i32 / 3, height - h, width / 3, h),
                            &s.encode_utf16().collect::<Vec<_>>(),
                            0xffffffff,
                            0x14,
                        );
                    }
                }
                SPACE => y += h,
                _ => {}
            }
        }
        self.widget_event(callback, root, abi::CREATE, 0);
        let clip =
            slot_payload(DISPLAY_OBJ, self.gfx.active_layer(&self.mem)) + plat::layer::CLIP_RECT;
        let saved = self.mem.read_bytes(clip, 16).ok();
        let bounds = self.gfx.clip;
        for (p, top, h) in custom {
            self.widget_rect(p, top, h);
            self.widget_event(callback, root, abi::OWNER_DRAW, p);
        }
        if let Some(bytes) = saved {
            let _ = self.mem.write(clip, &bytes);
        }
        self.gfx.clip = bounds;
        for row in self.hosted.as_ref().unwrap().rows.clone() {
            let measure = self.mem.read_u32(row + abi::MEASURE).unwrap_or(0);
            let paint = self.mem.read_u32(row + abi::PAINT).unwrap_or(0);
            if !self.guest_callback(measure) || !self.guest_callback(paint) {
                continue;
            }
            self.call_guest(measure, row, INIT_CTX, 0, 0, CALLBACK_BUDGET);
            let h = i32::from(self.mem.read_u16(INIT_CTX + 2).unwrap_or(0)).min(height);
            self.widget_rect(row, y, h);
            y += h;
        }
        self.hosted.as_mut().unwrap().dirty = true;
        self.refresh_component();
    }

    pub(super) fn refresh_component(&mut self) {
        let Some(host) = self.hosted.as_mut() else {
            return;
        };
        if !std::mem::take(&mut host.dirty) {
            return;
        }
        let rows = host.rows.clone();
        let focus = host.focus;
        let width = self.screen.0 as i32;
        let height = self.screen.1 as i32;
        if let Some(window) = host.window.as_ref().filter(|w| !w.popup.is_empty()) {
            let bottom = height
                - window
                    .nodes
                    .iter()
                    .find(|n| n.kind == MENU)
                    .map_or(0, |n| n.height.clamp(0, height));
            let w = (width * 2 / 3).max(1);
            let top = bottom - window.popup.len() as i32 * 28;
            for (i, label) in window.popup.iter().enumerate() {
                let y = top + i as i32 * 28;
                if host.show_menu {
                    self.gfx.fill_rect(
                        &mut self.mem,
                        0,
                        y,
                        w,
                        28,
                        if i == focus { BAR } else { 0xffffffff },
                    );
                    self.gfx.draw_rect(&mut self.mem, 0, y, w, 28, 0xff668099);
                    self.gfx.draw_text(
                        &mut self.mem,
                        (8, y, w - 8, 28),
                        &label.encode_utf16().collect::<Vec<_>>(),
                        if i == focus { 0xffffffff } else { 0xff142c44 },
                        0x10,
                    );
                } else {
                    self.gfx.fill_rect(&mut self.mem, 0, y, w, 28, CANVAS);
                }
            }
        }
        for (i, row) in rows.into_iter().enumerate() {
            let flags = self.mem.read_u32(row + abi::FLAGS).unwrap_or(0) & !abi::FOCUS;
            let _ = self.mem.write_u32(
                row + abi::FLAGS,
                flags | if i == focus { abi::FOCUS } else { 0 },
            );
            let paint = self.mem.read_u32(row + abi::PAINT).unwrap_or(0);
            if self.guest_callback(paint) {
                self.widget_event(paint, row, abi::DRAW, 0);
            }
        }
    }
}

impl Host {
    fn input(&mut self, mask: u32) -> bool {
        use crate::virtual_keypad::{KEY_DOWN, KEY_SOFT_LEFT, KEY_SOFT_RIGHT, KEY_UP};
        let count = self.window.as_ref().map_or(0, |w| w.popup.len());
        let len = if self.show_menu {
            count
        } else {
            self.rows.len()
        };
        if mask == 1 << KEY_SOFT_LEFT && count > 0 {
            self.show_menu = true;
            self.focus = 0;
        } else if mask == 1 << KEY_SOFT_RIGHT && self.show_menu {
            self.show_menu = false;
            self.focus = 0;
        } else if mask == 1 << KEY_DOWN && len > 0 {
            self.focus = (self.focus + 1) % len;
        } else if mask == 1 << KEY_UP && len > 0 {
            self.focus = (self.focus + len - 1) % len;
        } else {
            return false;
        }
        self.dirty = true;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::virtual_keypad::{KEY_DOWN, KEY_SOFT_LEFT, KEY_SOFT_RIGHT};

    fn text(data: &mut Vec<u8>, s: &str) {
        data.extend((s.len() as u32 + 1).to_le_bytes());
        data.extend(s.as_bytes());
        data.push(0);
    }

    fn menu_layout() -> Vec<u8> {
        let mut data = Vec::new();
        let word = |d: &mut Vec<u8>, v: u32| d.extend(v.to_le_bytes());
        word(&mut data, WINDOW);
        data.extend([0; 40]);
        word(&mut data, u32::MAX);
        word(&mut data, 2);
        word(&mut data, LABEL);
        word(&mut data, 1);
        text(&mut data, "heading");
        text(&mut data, "Test page");
        data.extend([0; 48]);
        word(&mut data, MENU);
        data.extend([0; 12]);
        word(&mut data, 30);
        data.extend([0; 164]);
        for s in ["Menu", "OK", "Back", "Cancel"] {
            text(&mut data, s);
        }
        word(&mut data, 12);
        data.extend([0; 152]);
        word(&mut data, 2);
        for s in ["Red", "Blue"] {
            word(&mut data, 13);
            data.extend([0; 8]);
            text(&mut data, s);
            word(&mut data, u32::MAX);
        }
        word(&mut data, u32::MAX);
        word(&mut data, 0);
        data
    }

    #[test]
    fn component_layout_rejects_truncation_and_invalid_lengths() {
        let mut data = menu_layout();
        let w = Window::parse(&data, 0).unwrap();
        assert_eq!(w.nodes[1].text, "Test page");
        assert_eq!(w.popup, ["Red", "Blue"]);
        for i in 0..data.len() {
            assert!(Window::parse(&data[..i], 0).is_none());
        }
        data[8..12].copy_from_slice(&u32::MAX.to_le_bytes());
        assert!(Window::parse(&data, 0).is_none());
    }

    #[test]
    fn component_window_renders_and_tracks_soft_keys() {
        let mut m = super::super::tests::test_machine();
        m.hosted = Some(Host::default());
        m.app.payload_size = 4;
        m.mem
            .write_unsuppressed(APPLET_ENTRY_OFF, &0xe12fff1eu32.to_le_bytes())
            .unwrap();
        let data = m.heap_alloc(4096);
        m.mem.write(data, &menu_layout()).unwrap();
        m.mem.write_u32(INIT_CTX, data).unwrap();
        m.set_reg(0, INIT_CTX);
        m.set_reg(1, APPLET_ENTRY_OFF);
        let root = m.service(abi::WINDOW).r0;
        assert_ne!(root, 0);
        m.present_window();
        assert_eq!(m.gfx.text_count, 4);
        assert_eq!(m.bad_calls, 0);
        m.gfx.composite(&m.mem);
        let closed = m.gfx.present.clone();
        let mut key = |key: u32| {
            m.set_reg(0, abi::KEY_DOWN);
            m.set_reg(1, 1 << key);
            m.service(abi::INPUT);
            m.refresh_component();
            m.gfx.composite(&m.mem);
            m.gfx.present.clone()
        };
        let open = key(KEY_SOFT_LEFT);
        assert!(open != closed);
        assert!(key(KEY_DOWN) != open);
        assert!(key(KEY_SOFT_RIGHT) == closed);
    }

    #[test]
    fn component_row_focus_reaches_guest_paint_callback() {
        let mut m = super::super::tests::test_machine();
        m.hosted = Some(Host::default());
        // Copy the widget flags to a private word on every paint.
        let ops = [0xe5902004u32, 0xe5802030, 0xe12fff1e];
        let code: Vec<_> = ops.iter().flat_map(|op| op.to_le_bytes()).collect();
        m.app.payload_size = code.len() as u32;
        m.mem.write_unsuppressed(APPLET_ENTRY_OFF, &code).unwrap();
        let rows = [m.heap_alloc(abi::ROW_SIZE), m.heap_alloc(abi::ROW_SIZE)];
        for p in rows {
            m.mem.write_u32(p + abi::PAINT, APPLET_ENTRY_OFF).unwrap();
            m.set_reg(1, p);
            m.service(abi::APPEND);
        }
        m.set_reg(0, abi::KEY_DOWN);
        m.set_reg(1, 1 << KEY_DOWN);
        m.service(abi::INPUT);
        m.refresh_component();
        assert_eq!(m.mem.read_u32(rows[0] + 48), Ok(0));
        assert_eq!(m.mem.read_u32(rows[1] + 48), Ok(abi::FOCUS));
        assert_eq!(m.bad_calls, 0);
    }
}
