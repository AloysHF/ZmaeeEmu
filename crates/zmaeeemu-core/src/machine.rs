//! The ZMAEE machine: boot handshake, service traps, frame loop.

use std::collections::{BTreeMap, VecDeque};
use std::path::PathBuf;

use armv4t_emu::reg;

use crate::consts::*;
use crate::cpu::ArmCpu;
use crate::format::AppPackage;
use crate::fs::GuestFs;
use crate::gfx::{slot_payload, Gfx, LAYER_STRIDE};
use crate::image::{looks_like_image, ImageStore};
use crate::mem::GuestMem;
use crate::plat::{self, callback, root};

mod hosted;

struct GuestLibrary {
    table_size: u32,
    object: u32,
    code: std::ops::Range<u32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InputEvent {
    KeyDown(u32),
    KeyUp(u32),
    TouchDown(u32, u32),
    TouchUp(u32, u32),
    TouchMove(u32, u32),
}

/// `IShell::SetTimer` - single-shot, 16 slots, `cb(id, a5)`.
#[derive(Debug, Clone)]
struct ShellTimer {
    id: u32,
    owner: u32,
    a5: u32,
    expire_ms: u64,
    cb: u32,
}

/// `ZMAEE_Start_Timer` - periodic, 8 slots, `cb(slot_index, 0)`.
#[derive(Debug, Clone)]
struct RptTimer {
    used: bool,
    id: u32,
    cb: u32,
    data: u32,
    interval_ms: u64,
    next_ms: u64,
}

#[derive(Debug, Clone, Copy)]
struct TrapResult {
    r0: u32,
    r1: Option<u32>,
    jump: Option<u32>,
    stop: bool,
}

impl TrapResult {
    fn value(r0: u32) -> Self {
        Self {
            r0,
            r1: None,
            jump: None,
            stop: false,
        }
    }
    fn returned(r0: u32, r1: u32) -> Self {
        Self {
            r0,
            r1: Some(r1),
            jump: None,
            stop: false,
        }
    }
    fn jump(jump: u32) -> Self {
        Self {
            r0: 0,
            r1: None,
            jump: Some(jump),
            stop: false,
        }
    }
    fn stop() -> Self {
        Self {
            r0: 0,
            r1: None,
            jump: None,
            stop: true,
        }
    }
}

#[derive(Debug, Clone)]
pub struct BootOptions {
    pub screen: Option<(u32, u32)>,
    pub save_dir: Option<PathBuf>,
    pub trace: bool,
}

impl Default for BootOptions {
    fn default() -> Self {
        Self {
            screen: None,
            save_dir: None,
            trace: std::env::var("ZM_TRACE").map(|v| v == "1").unwrap_or(false),
        }
    }
}

pub struct ZmaeeMachine {
    pub app: AppPackage,
    pub mem: GuestMem,
    /// ARM/Thumb register state. MIPS16 applets use a separate register bank.
    pub cpu: ArmCpu,
    mips: Option<crate::mips16::Mips16>,
    pub gfx: Gfx,
    pub fs: GuestFs,
    pub screen: (u32, u32),
    pub booted: bool,
    pub running: bool,
    pub stop_reason: String,
    pub tick_ms: u64,
    /// Instructions executed since the last clock commit; the clock advances
    /// with them so a callback that busy-waits on GetTickCount sees time pass
    /// instead of spinning until the instruction budget runs out.
    frame_cycles: u64,
    pub frame: u64,
    pub unknown_slots: Vec<(u32, u32)>,
    pub last_traps: VecDeque<u32>,
    /// Trap slot -> number of calls, for compatibility triage.
    pub slot_counts: BTreeMap<u32, u64>,

    heap: crate::heap::Heap,
    cbk: crate::cbk::CbkFiles,
    directory_entries: VecDeque<PathBuf>,
    loading_library: bool,
    global_libraries: BTreeMap<String, GuestLibrary>,
    images: ImageStore,
    instance: u32,
    handler: u32,
    hosted: Option<hosted::Host>,
    registered_loop: u32,
    stage: u8,
    shell_timers: Vec<ShellTimer>,
    rpt_timers: Vec<RptTimer>,
    next_timer_id: u32,
    pending: VecDeque<InputEvent>,
    pointer: Option<(u32, u32)>,
    rng: u32,
    empty_str: u32,
    /// Guest calls that did not reach the stop sentinel (crash or budget).
    pub bad_calls: u64,
    /// Total instruction budget burnt, for cost reporting.
    pub instructions: u64,
    pub trace: bool,
}

impl Drop for ZmaeeMachine {
    fn drop(&mut self) {
        self.flush_saves();
    }
}

impl ZmaeeMachine {
    pub fn new(app: AppPackage, opts: BootOptions) -> Self {
        let screen = app.screen_size(opts.screen);
        let save_dir = opts.save_dir.unwrap_or_else(|| {
            std::env::temp_dir()
                .join("zmaeeemu-saves")
                .join(format!("{:08x}", app.applet_id))
        });
        let fs = GuestFs::new(app.app_dir(), save_dir);
        let mut mem = GuestMem::new(&app.header, &app.payload, HEAP_SIZE);
        let mips =
            crate::mips16::relocate(&app.payload, app.got_offset(), APPLET_ENTRY_OFF, &mut mem);
        let gfx = Gfx::new(screen.0, screen.1);
        let mut m = Self {
            app,
            mem,
            cpu: ArmCpu::new(),
            mips,
            gfx,
            fs,
            screen,
            booted: false,
            running: false,
            stop_reason: String::new(),
            tick_ms: 0,
            frame_cycles: 0,
            frame: 0,
            unknown_slots: Vec::new(),
            last_traps: VecDeque::with_capacity(64),
            slot_counts: BTreeMap::new(),
            heap: crate::heap::Heap::new(),
            cbk: crate::cbk::CbkFiles::new(),
            directory_entries: VecDeque::new(),
            loading_library: false,
            global_libraries: BTreeMap::new(),
            images: ImageStore::new(),
            instance: 0,
            handler: 0,
            hosted: None,
            registered_loop: 0,
            stage: 0,
            shell_timers: Vec::new(),
            rpt_timers: vec![
                RptTimer {
                    used: false,
                    id: 0,
                    cb: 0,
                    data: 0,
                    interval_ms: 0,
                    next_ms: 0,
                };
                8
            ],
            next_timer_id: 0,
            pending: VecDeque::new(),
            pointer: None,
            rng: 0x1234_5678,
            empty_str: SHIM_DATA_BASE + 0x0400,
            bad_calls: 0,
            instructions: 0,
            trace: opts.trace,
        };
        m.init_tables();
        m
    }

    fn init_tables(&mut self) {
        // Route unimplemented imports through the diagnostic trap as well.
        self.fill_vtable(ROOT_TABLE_ADDR, plat::ROOT_TABLE_SIZE);

        // Service vtables.
        self.fill_vtable(SHELL_VT_ADDR, 0x88);
        self.fill_vtable(FILEMGR_VT_ADDR, 0x40);
        self.fill_vtable(FILE_VT_ADDR, 0x28);
        self.fill_vtable(BITMAP_VT_ADDR, 0x1C);
        self.fill_vtable(DISPLAY_VT_ADDR, 0xE4);
        self.fill_vtable(IMAGE_VT_ADDR, 0x80);
        self.fill_vtable(SURF_VT_ADDR, 0x54);
        self.fill_vtable(SETTING_VT_ADDR, 0x38);
        self.fill_vtable(MEDIA_VT_ADDR, 0x64);
        self.fill_vtable(UTIL_VT_ADDR, 0x1C);
        self.fill_vtable(ZIP_VT_ADDR, plat::zip::TABLE_SIZE);
        self.fill_vtable(NETMGR_VT_ADDR, 0x20);
        self.fill_vtable(TAPI_VT_ADDR, 0x20);
        self.fill_vtable(DLL_OBJ_VT_ADDR, plat::extension::TABLE_SIZE);
        self.fill_vtable(CBK_OBJ_VT_ADDR, 0x20);

        // Singleton object vptrs.
        for (obj, vt) in [
            (G_SHELL_ADDR, SHELL_VT_ADDR),
            (G_FILEMGR_ADDR, FILEMGR_VT_ADDR),
            (FILE1, FILE_VT_ADDR),
            (G_NETMGR_ADDR, NETMGR_VT_ADDR),
            (G_TAPI_ADDR, TAPI_VT_ADDR),
            (CBK_OBJ, CBK_OBJ_VT_ADDR),
            (DISPLAY_OBJ, DISPLAY_VT_ADDR),
            (G_BITMAP_ADDR, BITMAP_VT_ADDR),
            (DLL_OBJ, DLL_OBJ_VT_ADDR),
            (SETTING_OBJ, SETTING_VT_ADDR),
            (G_MEDIA_ADDR, MEDIA_VT_ADDR),
            (ZIP_OBJ, ZIP_VT_ADDR),
        ] {
            let _ = self.mem.write_u32(obj, vt);
        }

        // Root/trigger words the entry stub expects.
        let _ = self
            .mem
            .write_u32(BLOB_BASE + ROOT_SLOT_OFF, ROOT_TABLE_ADDR);

        // Empty directory string returned by shell directory queries.
        let _ = self.mem.write_u8(self.empty_str, 0);

        // CBK context: display + screen size + file manager.
        let ctx = INIT_CTX;
        let _ = self.mem.write_u32(CBK_OBJ + callback::CONTEXT, ctx);
        let _ = self.mem.write_u32(ctx + 0x50, DISPLAY_OBJ);
        let _ = self.mem.write_u32(ctx + 0x54, self.screen.0);
        let _ = self.mem.write_u32(ctx + 0x58, self.screen.1);
        let _ = self.mem.write_u32(ctx + 0x64, G_FILEMGR_ADDR);

        // CBK_OBJ+4: inline module path string. Applets build resource paths by
        // copying this string and rewriting the extension ("zmr"), and expect
        // the "X:\..." shape. "c:\<applet short name>" resolves to the applet
        // directory's companion .zmr file.
        let stem = self
            .app
            .path
            .file_stem()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| format!("{:08x}", self.app.applet_id));
        // The applet replaces the final three characters with "zmr" to build
        // the archive name, so the base must carry the `.app` extension.
        let modpath = format!("c:\\{}.app", stem);
        let _ = self.mem.write(CBK_OBJ + 4, modpath.as_bytes());
        let _ = self.mem.write_u8(CBK_OBJ + 4 + modpath.len() as u32, 0);

        // IShell +4 holds its inline working-directory string; ours is empty.
        let _ = self.mem.write_u8(G_SHELL_ADDR + 4, 0);

        // Base layer (layer 0), created the way IDisplay::New does.
        self.create_base_layer();

        // The CBK heap the applets manage themselves, plus the resource-file
        // factory its end-of-region word doubles as.
        crate::cbk::init(&mut self.mem);

        // Slots left deliberately zero in the applet's own address space.
        let _ = self.mem.write_u32(SIZE_SLOT, 0);
        let _ = self.mem.write_u32(API_SLOT, 0);
    }

    fn fill_vtable(&mut self, base: u32, size: u32) {
        let mut off = 0;
        while off < size {
            let _ = self.mem.write_u32(base + off, plat::trap(base + off));
            off += 4;
        }
    }

    fn create_base_layer(&mut self) {
        let (w, h) = self.screen;
        let bytes = w * h * 2;
        let buf = self.gfx.alloc_layer_pixels(&mut self.mem, bytes);
        let Some(buf) = buf else {
            return;
        };
        let p = slot_payload(DISPLAY_OBJ, 0);
        let mut pl = [0u8; LAYER_STRIDE as usize];
        for (off, val) in [
            (0x00, 1u32),
            (0x04, 0),
            (0x08, 0),
            (0x0C, w),
            (0x10, h),
            (0x14, 0),
            (0x18, 0),
            (0x1C, w),
            (0x20, h),
            (0x24, buf),
        ] {
            pl[off..off + 4].copy_from_slice(&val.to_le_bytes());
        }
        let _ = self.mem.write(p, &pl);
        // Firmware memsets the base layer buffer to 0xFF (RGB565 white).
        let _ = self.mem.write(buf, &vec![0xFFu8; bytes as usize]);
        self.gfx.fill_count += 1;
        let _ = self.mem.write_u32(DISPLAY_OBJ + 0x10, buf);
        let _ = self.mem.write_u32(DISPLAY_OBJ + 0x04, 1);
        let _ = self.mem.write_u32(DISPLAY_OBJ + 0x08, 0);
    }

    fn heap_alloc(&mut self, size: u32) -> u32 {
        let addr = self.heap.alloc(size);
        if addr != 0 {
            // The firmware's malloc hands back uninitialised memory; calloc is
            // the caller's job. Zeroing keeps guest behaviour deterministic
            // across runs, which the regression tests rely on.
            self.mem.zero(addr, (size + 15) & !15);
        }
        addr
    }

    /// Boots the applet through the init handshake and the first event loop.
    pub fn boot(&mut self) -> Result<(), String> {
        self.running = true;
        self.set_reg(reg::SP, STACK_TOP - STACK_REDZONE);
        self.set_reg(0, SIZE_SLOT);
        self.set_reg(1, API_SLOT);
        self.set_reg(
            reg::LR,
            plat::trap(ROOT_TABLE_ADDR + root::APPLET_REG_CALLBACK),
        );
        self.set_reg(reg::PC, self.app.entry());
        self.run(20_000_000);
        self.booted = self.handler != 0;
        if !self.booted {
            return Err(format!(
                "boot handshake did not produce a handler (stage={}, pc={:#x}, {})",
                self.stage,
                self.get_reg(reg::PC),
                self.stop_reason
            ));
        }
        Ok(())
    }

    fn set_reg(&mut self, r: u8, v: u32) {
        if let Some(mips) = &mut self.mips {
            mips.set(r, v)
        } else {
            self.cpu.reg_set(r, v)
        }
    }

    fn get_reg(&self, r: u8) -> u32 {
        if let Some(mips) = &self.mips {
            mips.get(r)
        } else {
            self.cpu.reg_get(r)
        }
    }

    /// Runs until the stop sentinel, a fault, or the instruction budget.
    pub fn run(&mut self, budget: u64) {
        let mut executed = 0u64;
        self.stop_reason.clear();
        loop {
            if executed >= budget {
                self.stop_reason = format!("budget exhausted at {:#x}", self.get_reg(reg::PC));
                break;
            }
            let pc = self.get_reg(reg::PC);
            if pc == STOP_ADDRESS {
                break;
            }
            if plat::is_trap(pc) || crate::cbk::is_trap(pc) {
                if self.dispatch_trap(pc) {
                    break;
                }
                executed += 32;
                self.frame_cycles += 32;
                continue;
            }
            if pc < APPLET_ENTRY_OFF {
                self.stop_reason = format!("invalid code address {pc:#x} in package header");
                break;
            }
            if !self.mem.contains(pc, 4) {
                self.stop_reason = format!("pc {pc:#x} outside mapped memory");
                break;
            }
            if self.trace {
                log::debug!(
                    "pc={pc:#010x} r0={:#x} r1={:#x}",
                    self.get_reg(0),
                    self.get_reg(1)
                );
            }
            let step = if let Some(mips) = &mut self.mips {
                mips.step(&mut self.mem)
            } else {
                self.cpu.step_once(&mut self.mem)
            };
            match step {
                crate::cpu::StepOutcome::Running => {
                    executed += 1;
                    self.frame_cycles += 1;
                }
                crate::cpu::StepOutcome::Returned => break,
                crate::cpu::StepOutcome::Faulted(at) => {
                    self.stop_reason = format!("cpu fault at {at:#x}");
                    log::warn!(
                        "CPU fault at {at:#x}; last traps: {:?}",
                        self.last_traps.iter().rev().take(8).collect::<Vec<_>>()
                    );
                    break;
                }
            }
        }
    }

    fn dispatch_trap(&mut self, pc: u32) -> bool {
        let cbk = crate::cbk::is_trap(pc);
        let slot = if cbk { pc } else { plat::trap_slot(pc) };
        *self.slot_counts.entry(slot).or_insert(0) += 1;
        self.last_traps.push_back(slot);
        if self.last_traps.len() > 64 {
            self.last_traps.pop_front();
        }
        log::debug!(
            "trap slot={slot:#010x} r0={:#x} r1={:#x} r2={:#x} r3={:#x} lr={:#x}",
            self.get_reg(0),
            self.get_reg(1),
            self.get_reg(2),
            self.get_reg(3),
            self.get_reg(reg::LR)
        );
        let lr = self.get_reg(reg::LR);
        let res = if cbk {
            self.cbk_trap(crate::cbk::trap_off(pc))
        } else {
            self.service(slot)
        };
        if res.stop {
            self.running = false;
            return true;
        }
        if let Some(j) = res.jump {
            self.set_reg(reg::PC, j);
            return false;
        }
        if let Some(mips) = &mut self.mips {
            mips.set_result(res.r0, res.r1);
            mips.set_pc(lr);
            return false;
        }
        self.set_reg(0, res.r0);
        if let Some(r1) = res.r1 {
            self.set_reg(1, r1);
        }
        self.cpu.set_interworked_target(lr);
        false
    }

    /// Raw C-string bytes at `addr` (without the terminating NUL).
    fn cstr_bytes(&self, addr: u32) -> Vec<u8> {
        let mut out = Vec::new();
        if addr == 0 {
            return out;
        }
        for i in 0..4096u32 {
            match self.mem.read_u8(addr + i) {
                Ok(0) | Err(_) => break,
                Ok(c) => out.push(c),
            }
        }
        out
    }

    fn cstr_len(&self, addr: u32) -> u32 {
        let mut n = 0u32;
        if addr == 0 {
            return 0;
        }
        while n < 4096 {
            match self.mem.read_u8(addr + n) {
                Ok(0) | Err(_) => break,
                Ok(_) => n += 1,
            }
        }
        n
    }

    /// Resolves a zmaee string (either a `{data_ptr, len, cap, inline...}`
    /// object or a bare C-string buffer) to the address of its characters.
    fn resolve_str_ptr(&self, p: u32) -> u32 {
        if p == 0 {
            return 0;
        }
        if let (Ok(data_ptr), Ok(len)) = (self.mem.read_u32(p), self.mem.read_u32(p + 4)) {
            if data_ptr == p.wrapping_add(12) {
                return data_ptr;
            }
            // A one-byte literal can resemble a pointer into the package header.
            if data_ptr >= APPLET_ENTRY_OFF && len < 4096 {
                if let Ok(first) = self.mem.read_u8(data_ptr) {
                    if first == 0 || (0x20..0x80).contains(&first) {
                        // A text buffer can masquerade as an object whose
                        // data_ptr points at an empty string; fall back to
                        // treating `p` itself as a bare C string.
                        if self.cstr_len(data_ptr) == 0 && self.looks_like_text(p) {
                            return p;
                        }
                        return data_ptr;
                    }
                }
            }
        }
        p
    }

    fn looks_like_text(&self, p: u32) -> bool {
        if p == 0 {
            return false;
        }
        for i in 0..4096u32 {
            match self.mem.read_u8(p + i) {
                Ok(0) => return true,
                Ok(c) if (0x20..0x7F).contains(&c) => {}
                _ => return false,
            }
        }
        false
    }

    fn arg(&self, n: u32) -> u32 {
        match n {
            0 => self.get_reg(0),
            1 => self.get_reg(1),
            2 => self.get_reg(2),
            3 => self.get_reg(3),
            _ => {
                let sp = self.get_reg(reg::SP);
                // O32 reserves four stack words for the register arguments.
                let index = if self.mips.is_some() { n } else { n - 4 };
                self.mem.read_u32(sp.wrapping_add(index * 4)).unwrap_or(0)
            }
        }
    }

    fn service(&mut self, slot: u32) -> TrapResult {
        if self.hosted.is_some() && (plat::host::BASE..plat::host::END).contains(&slot) {
            return self.host_service(slot);
        }
        // Root API table.
        if (ROOT_TABLE_ADDR..ROOT_TABLE_ADDR + 0x2000).contains(&slot) {
            let off = slot - ROOT_TABLE_ADDR;
            if plat::ROOT_SLOTS.contains(&off) {
                return self.root_service(off);
            }
        }
        if (SHELL_VT_ADDR..SHELL_VT_ADDR + 0x88).contains(&slot) {
            return self.shell_service(slot - SHELL_VT_ADDR);
        }
        if (DISPLAY_VT_ADDR..DISPLAY_VT_ADDR + 0xE4).contains(&slot) {
            return self.display_service(slot - DISPLAY_VT_ADDR);
        }
        if (FILEMGR_VT_ADDR..FILEMGR_VT_ADDR + 0x40).contains(&slot) {
            return self.filemgr_service(slot - FILEMGR_VT_ADDR);
        }
        if (FILE_VT_ADDR..FILE_VT_ADDR + 0x28).contains(&slot) {
            return self.file_service(slot - FILE_VT_ADDR);
        }
        if (BITMAP_VT_ADDR..BITMAP_VT_ADDR + 0x1C).contains(&slot) {
            return self.bitmap_service(slot - BITMAP_VT_ADDR);
        }
        if (IMAGE_VT_ADDR..IMAGE_VT_ADDR + 0x80).contains(&slot) {
            return self.image_service(slot - IMAGE_VT_ADDR);
        }
        if (SURF_VT_ADDR..SURF_VT_ADDR + 0x54).contains(&slot) {
            return self.surf_service(slot - SURF_VT_ADDR);
        }
        // The archive service is a shared guest interface. Unsupported
        // operations are recorded and return an error without touching data.
        if (ZIP_VT_ADDR..ZIP_VT_ADDR + plat::zip::TABLE_SIZE).contains(&slot) {
            return match slot - ZIP_VT_ADDR {
                plat::zip::ADDREF => TrapResult::value(1),
                plat::zip::RELEASE => TrapResult::value(0),
                _ => {
                    self.unknown_service(slot);
                    TrapResult::value(u32::MAX)
                }
            };
        }
        self.unknown_service(slot)
    }

    fn unknown_service(&mut self, slot: u32) -> TrapResult {
        if let Some((_, hits)) = self.unknown_slots.iter_mut().find(|(s, _)| *s == slot) {
            *hits = hits.saturating_add(1);
        } else {
            self.unknown_slots.push((slot, 1));
            log::debug!(
                "unknown service slot {slot:#x} (lr={:#x})",
                self.get_reg(reg::LR)
            );
        }
        TrapResult::value(0)
    }

    fn root_service(&mut self, off: u32) -> TrapResult {
        let (r0, r1, r2, r3) = (
            self.get_reg(0),
            self.get_reg(1),
            self.get_reg(2),
            self.get_reg(3),
        );
        match off {
            root::GET_SHELL => TrapResult::value(G_SHELL_ADDR),
            root::MALLOC | root::MALLOC_SCREEN => {
                let p = self.heap_alloc(r0);
                log::debug!("malloc({r0:#x}) -> {p:#x}");
                TrapResult::value(p)
            }
            root::FREE | root::FREE_SCREEN => {
                log::debug!("free({r0:#x}) live={:#x}", self.heap.live_bytes());
                self.heap.free(r0);
                TrapResult::value(0)
            }
            root::ABORT => {
                log::info!("applet requested abort");
                TrapResult::stop()
            }
            root::MEMMOVE | root::MEMCPY => {
                if let Ok(v) = self.mem.read_bytes(r1, r2 as usize) {
                    let _ = self.mem.write(r0, &v);
                }
                TrapResult::value(r0)
            }
            root::MEMSET => {
                if self.mem.contains(r0, r2) {
                    let _ = self.mem.write(r0, &vec![r1 as u8; r2 as usize]);
                }
                TrapResult::value(r0)
            }
            root::MEMCMP => {
                let a = self.mem.read_bytes(r0, r2 as usize).unwrap_or_default();
                let b = self.mem.read_bytes(r1, r2 as usize).unwrap_or_default();
                let cmp = a.cmp(&b);
                TrapResult::value(match cmp {
                    std::cmp::Ordering::Less => 0xFFFF_FFFF,
                    std::cmp::Ordering::Equal => 0,
                    std::cmp::Ordering::Greater => 1,
                })
            }
            root::FIND_CHAR => {
                let bytes = self.cstr_bytes(r0);
                let ch = r1 as u8;
                let index = if ch == 0 {
                    Some(bytes.len())
                } else {
                    bytes.iter().position(|&b| b == ch)
                };
                TrapResult::value(index.map_or(0, |i| r0.wrapping_add(i as u32)))
            }
            root::STRNCAT => {
                let bytes = self.cstr_bytes(r1);
                let count = bytes.len().min(r2 as usize);
                if let Some(end) = r0.checked_add(self.cstr_len(r0)) {
                    if r0 != 0 && self.mem.contains(end, count as u32 + 1) {
                        let _ = self.mem.write(end, &bytes[..count]);
                        let _ = self.mem.write_u8(end + count as u32, 0);
                    }
                }
                TrapResult::value(r0)
            }
            root::STRNCPY => {
                if self.mem.contains(r0, r2) {
                    let mut bytes = vec![0; r2 as usize];
                    for (i, byte) in bytes.iter_mut().enumerate() {
                        *byte = self.mem.read_u8(r1.wrapping_add(i as u32)).unwrap_or(0);
                        if *byte == 0 {
                            break;
                        }
                    }
                    let _ = self.mem.write(r0, &bytes);
                }
                TrapResult::value(r0)
            }
            root::STRCMP | root::STRNCMP => {
                let pa = self.resolve_str_ptr(r0);
                let pb = self.resolve_str_ptr(r1);
                let a = self.cstr_bytes(pa);
                let b = self.cstr_bytes(pb);
                let count = if off == root::STRNCMP {
                    r2 as usize
                } else {
                    usize::MAX
                };
                let cmp = a.iter().take(count).cmp(b.iter().take(count));
                TrapResult::value(match cmp {
                    std::cmp::Ordering::Less => 0xFFFF_FFFF,
                    std::cmp::Ordering::Equal => 0,
                    std::cmp::Ordering::Greater => 1,
                })
            }
            root::STRCHR => {
                // Root[0x90] is zmaee_strlen: length of a string object or a
                // raw C string. (Despite the historical slot name.)
                let p = self.resolve_str_ptr(r0);
                TrapResult::value(self.cstr_len(p))
            }
            root::STR_FIND => {
                // Root[0xA8] is zm_strchr: find a byte in a string object or a
                // raw C string, returning a guest address or 0.
                let p = self.resolve_str_ptr(r0);
                let needle = r1 as u8;
                let mut off = 0u32;
                while off < 4096 {
                    match self.mem.read_u8(p + off) {
                        Ok(0) | Err(_) => break,
                        Ok(c) if c == needle => return TrapResult::value(p + off),
                        Ok(_) => off += 1,
                    }
                }
                TrapResult::value(0)
            }
            root::STRSTR => {
                let hp = self.resolve_str_ptr(r0);
                let np = self.resolve_str_ptr(r1);
                if hp == 0 || np == 0 {
                    return TrapResult::value(0);
                }
                let hay = self.cstr_bytes(hp);
                let needle = self.cstr_bytes(np);
                if needle.is_empty() {
                    return TrapResult::value(hp);
                }
                match hay
                    .windows(needle.len())
                    .position(|w| w == needle.as_slice())
                {
                    Some(i) => TrapResult::value(hp + i as u32),
                    None => TrapResult::value(0),
                }
            }
            root::WCSLEN => {
                let mut n = 0u32;
                while n < 4096 && self.mem.read_u16(r0 + n * 2).unwrap_or(0) != 0 {
                    n += 1;
                }
                TrapResult::value(n)
            }
            root::STR_ASSIGN => {
                if let Ok(s) = self.mem.read_cstr(r1, 1024) {
                    let _ = self.mem.write(r0, s.as_bytes());
                    let _ = self.mem.write_u8(r0 + s.len() as u32, 0);
                }
                TrapResult::value(r0)
            }
            root::STR_CTOR => {
                // Root[0x88] is strcpy(dst, src): copy a C string (with NUL).
                if r0 != 0 {
                    let bytes = self.cstr_bytes(r1);
                    let _ = self.mem.write(r0, &bytes);
                    let _ = self.mem.write_u8(r0 + bytes.len() as u32, 0);
                }
                TrapResult::value(r0)
            }
            root::STRPBRK => {
                let charset = if r1 == 0 {
                    b"dufocsxXp".to_vec()
                } else {
                    self.cstr_bytes(r1)
                };
                let found = self
                    .cstr_bytes(r0)
                    .iter()
                    .position(|byte| charset.contains(byte));
                TrapResult::value(found.map_or(0, |offset| r0 + offset as u32))
            }
            root::X12C | root::X130 | root::X140 | root::X16C | root::X3C => TrapResult::value(r0),
            root::STR_TO_NUM => {
                let s = self.mem.read_cstr(r0, 128).unwrap_or_default();
                // Parse the numeric prefix. A delimiter can immediately follow it.
                let digits = s.trim_start_matches(|c: char| c.is_ascii_whitespace());
                let unsigned = digits.strip_prefix(['+', '-']).unwrap_or(digits);
                let hex = unsigned
                    .strip_prefix("0x")
                    .or_else(|| unsigned.strip_prefix("0X"));
                let (base, start) = match (r2, hex) {
                    (0 | 16, Some(rest)) if rest.starts_with(|c: char| c.is_ascii_hexdigit()) => {
                        (16, rest)
                    }
                    (0, _) if unsigned.starts_with('0') => (8, unsigned),
                    (2..=36, _) => (r2, unsigned),
                    _ => (10, unsigned),
                };
                let n = start
                    .bytes()
                    .take_while(|b| char::from(*b).is_digit(base))
                    .count();
                let value = i64::from_str_radix(&start[..n], base).unwrap_or(i64::MAX);
                let value = if digits.starts_with('-') {
                    -value
                } else {
                    value
                };
                if r1 != 0 {
                    let used = if n == 0 { 0 } else { s.len() - start.len() + n };
                    let _ = self.mem.write_u32(r1, r0.wrapping_add(used as u32));
                }
                TrapResult::value(if n == 0 {
                    0
                } else {
                    value.clamp(i32::MIN as i64, i32::MAX as i64) as u32
                })
            }
            root::ATOF => {
                let s = self.mem.read_cstr(r0, 128).unwrap_or_default();
                let v = s.trim().parse::<f64>().unwrap_or(0.0);
                let (lo, hi) = split_f64(v);
                TrapResult::returned(lo, hi)
            }
            root::SPRINTF => {
                let fmt = self.mem.read_cstr(r1, 512).unwrap_or_default();
                // ARM passes a count followed by eight-byte argument slots.
                let count = if r2 == 0 {
                    0
                } else {
                    self.mem.read_u32(r2).unwrap_or(0)
                };
                let mut args = (0..count).map(|index| {
                    let addr = r2
                        .wrapping_add(root::FORMAT_ARGS_COUNT_SIZE + index * root::FORMAT_ARG_SIZE);
                    let low = self.mem.read_u32(addr).unwrap_or(0);
                    let high = self.mem.read_u32(addr.wrapping_add(4)).unwrap_or(0);
                    (u64::from(high) << 32) | u64::from(low)
                });
                // O32 passes a va_list of words, with doubles aligned to eight bytes.
                let out = if self.mips.is_some() && r2 != 0 {
                    let mut ptr = r2;
                    self.format(&fmt, |kind| {
                        if kind == 'f' {
                            ptr = ptr.wrapping_add(7) & !7;
                        }
                        let lo = self.mem.read_u32(ptr).ok()?;
                        ptr = ptr.wrapping_add(4);
                        if kind != 'f' {
                            return Some(u64::from(lo));
                        }
                        let hi = self.mem.read_u32(ptr).ok()?;
                        ptr = ptr.wrapping_add(4);
                        Some(u64::from(hi) << 32 | u64::from(lo))
                    })
                } else {
                    self.format(&fmt, |_| args.next())
                };
                let _ = self.mem.write(r0, out.as_bytes());
                let _ = self.mem.write_u8(r0 + out.len() as u32, 0);
                TrapResult::value(out.len() as u32)
            }
            root::UTF8_TO_UCS2 => {
                if r0 == 0 || r2 == 0 || r3 == 0 {
                    return TrapResult::returned(0, 0);
                }
                let src = self.mem.read_cstr(r0, r1 as usize).unwrap_or_default();
                let mut written = 0;
                for ch in src.chars().take((r3 - 1) as usize) {
                    let unit = u16::try_from(ch as u32).unwrap_or(0xffff);
                    if self
                        .mem
                        .write_u16(r2.wrapping_add(written * 2), unit)
                        .is_err()
                    {
                        break;
                    }
                    written += 1;
                }
                let _ = self.mem.write_u16(r2.wrapping_add(written * 2), 0);
                TrapResult::returned(written, written * 2)
            }
            root::UCS2_TO_UTF8 => {
                if r0 == 0 || r2 == 0 || r3 == 0 {
                    return TrapResult::returned(0, 0);
                }
                let mut bytes = Vec::new();
                for i in 0..r1 {
                    let Ok(unit) = self.mem.read_u16(r0.wrapping_add(i * 2)) else {
                        break;
                    };
                    if unit == 0 {
                        break;
                    }
                    let ch = char::from_u32(unit as u32).unwrap_or(char::REPLACEMENT_CHARACTER);
                    if bytes.len() + ch.len_utf8() >= r3 as usize {
                        break;
                    }
                    bytes.extend_from_slice(ch.encode_utf8(&mut [0; 4]).as_bytes());
                }
                let n = bytes.len() as u32;
                bytes.push(0);
                let _ = self.mem.write(r2, &bytes);
                TrapResult::returned(n, n)
            }
            root::SRAND => {
                self.rng = r0;
                TrapResult::value(0)
            }
            root::RAND => {
                self.rng = self.rng.wrapping_mul(1103515245).wrapping_add(12345);
                TrapResult::value((self.rng >> 16) & 0x7FFF)
            }
            root::SQRT | root::SIN | root::COS | root::TAN | root::ATAN => {
                let x = join_f64(r0, r1);
                let v = match off {
                    root::SQRT => x.sqrt(),
                    root::SIN => x.sin(),
                    root::COS => x.cos(),
                    root::TAN => x.tan(),
                    _ => x.atan(),
                };
                let (lo, hi) = split_f64(v);
                TrapResult::returned(lo, hi)
            }
            root::START_TIMER => TrapResult::value(self.start_rpt_timer(r0, r1, r2)),
            root::STOP_TIMER => TrapResult::value(self.stop_rpt_timer(r0)),
            root::CREATE_CBK => {
                // Some runtimes install services or a private allocator directly
                // in the applet record. Preserve their own service pointers.
                let ins = self.instance;
                let context = self.mem.read_u32(ins + callback::CONTEXT).unwrap_or(0);
                let direct = ins != 0
                    && (context == DISPLAY_OBJ
                        || context == G_SHELL_ADDR
                        || context == G_FILEMGR_ADDR
                        || self.global_libraries.values().any(|lib| {
                            context == lib.object
                                || self.mem.read_u32(ins + callback::UI_LIBRARY) == Ok(lib.object)
                        })
                        || (HEAP_BASE..HEAP_BASE + HEAP_SIZE).contains(&context)
                        || self.mem.read_u32(ins + callback::ALLOCATOR)
                            == Ok(ins + callback::INLINE_ARENA));
                TrapResult::value(if direct { ins } else { CBK_OBJ })
            }
            root::REGISTER_EVENT_LOOP => {
                if r0 != 0 {
                    self.registered_loop = r0;
                }
                log::info!("applet registered event loop entry {r0:#x}");
                TrapResult::value(0)
            }
            root::APPLET_REG_CALLBACK => {
                self.set_reg(0, SIZE_SLOT);
                self.set_reg(1, API_SLOT);
                let target = if self.registered_loop != 0 {
                    self.registered_loop
                } else {
                    plat::trap(ROOT_TABLE_ADDR + root::ENTER_EVENT_LOOP)
                };
                self.set_reg(reg::LR, target);
                TrapResult::jump(self.app.entry())
            }
            root::ENTER_EVENT_LOOP => self.enter_event_loop(),
            root::X68C => TrapResult::value(0),
            _ => self.unknown_service(ROOT_TABLE_ADDR + off),
        }
    }

    fn enter_event_loop(&mut self) -> TrapResult {
        if self.stage == 0 {
            let size = self.mem.read_u32(SIZE_SLOT).unwrap_or(0);
            let handler = self.mem.read_u32(API_SLOT + 8).unwrap_or(0);
            log::info!("handshake: size={size} handler={handler:#x}");
            if handler == 0 {
                self.stop_reason = "handshake handler is zero".into();
                return TrapResult::stop();
            }
            let size = if size == 0 || size > CBK_OBJ_SIZE {
                0x2000
            } else {
                size
            };
            let component = self.component_exports(handler);
            let (exports, table_size) = if component.is_some() {
                (plat::host::EXPORT_SIZE, 32)
            } else {
                (12, 16)
            };
            let blk = self.heap_alloc(size + table_size + 16);
            if blk == 0 {
                return TrapResult::stop();
            }
            for i in 0..exports / 4 {
                let v = self.mem.read_u32(API_SLOT + i * 4).unwrap_or(0);
                let _ = self.mem.write_u32(blk + i * 4, v);
            }
            let instance = blk + table_size;
            let _ = self.mem.write_u32(instance, blk);
            let fname = self
                .app
                .path
                .file_name()
                .map(|s| s.to_string_lossy().to_string())
                .unwrap_or_default();
            let name_len = fname.len().min(size.saturating_sub(5) as usize).min(63);
            let _ = self.mem.write(instance + 4, &fname.as_bytes()[..name_len]);
            let _ = self.mem.write_u8(instance + 4 + name_len as u32, 0);
            self.instance = instance;
            self.handler = handler;
            self.stage = 1;
            log::info!("instance={instance:#x} size={size} handler={handler:#x}");
            // Event convention: r0=this, r1=evt, r2=x, r3=context, r4=this.
            // APP_CMD_INIT hands the applet a zeroed context block in r3.
            if let Some((configure, dispatch)) = component {
                self.start_component(configure, dispatch);
            } else {
                self.call_guest(handler, instance, 0, 0, INIT_CTX, CALLBACK_BUDGET);
            }
            // The guest returns to the loop trap.
            return TrapResult::jump(plat::trap(ROOT_TABLE_ADDR + root::ENTER_EVENT_LOOP));
        }
        if self.stage == 1 {
            self.stage = 2;
            self.call_guest(self.handler, self.instance, 3, 0, 0, CALLBACK_BUDGET);
            return TrapResult::jump(plat::trap(ROOT_TABLE_ADDR + root::ENTER_EVENT_LOOP));
        }
        // Idle: hand control back to the host; run_frame() re-enters.
        TrapResult::stop()
    }

    /// Calls a guest function with the platform's callback convention and
    /// runs until it returns to the stop sentinel.
    fn call_guest(&mut self, target: u32, r0: u32, r1: u32, r2: u32, r3: u32, budget: u64) {
        let sp = self.get_reg(reg::SP);
        let cpsr = self.get_reg(reg::CPSR);
        self.set_reg(reg::LR, STOP_ADDRESS);
        self.set_reg(0, r0);
        self.set_reg(1, r1);
        self.set_reg(2, r2);
        self.set_reg(3, r3);
        if let Some(mips) = &mut self.mips {
            mips.set_pc(target)
        } else {
            self.set_reg(4, r0);
            self.cpu.set_interworked_target(target)
        }
        self.run(budget);
        // An aborted call may have a partial stack frame and a different ISA.
        self.set_reg(reg::CPSR, cpsr);
        self.set_reg(reg::SP, sp);
        if !self.stop_reason.is_empty() {
            self.bad_calls += 1;
            log::debug!(
                "guest call {target:#x} (evt={r1}) did not return cleanly: {}",
                self.stop_reason
            );
        }
    }

    /// Current guest clock: committed milliseconds plus the time accounted for
    /// by instructions executed since the last commit.
    pub fn now_ms(&self) -> u64 {
        self.tick_ms + self.frame_cycles / INSNS_PER_MS
    }

    /// Commits the instruction-driven part of the clock and resets the window.
    fn commit_cycles(&mut self) {
        self.tick_ms += self.frame_cycles / INSNS_PER_MS;
        self.frame_cycles = 0;
    }

    fn start_rpt_timer(&mut self, interval_ms: u32, id: u32, cb: u32) -> u32 {
        // Re-registering the same id replaces the previous timer.
        self.stop_rpt_timer(id);
        let Some(slot) = self.rpt_timers.iter().position(|t| !t.used) else {
            log::warn!("Start_Timer: all 8 slots busy (id={id:#x})");
            return 0xFFFF_FFFF;
        };
        // Some SDKs pass (delay, function, user data) and re-arm the timer.
        // Preserve the periodic (delay, id, function) ABI when both look like code.
        let executable = |pc: u32| {
            (pc >= APPLET_ENTRY_OFF && pc - APPLET_ENTRY_OFF < self.app.payload.len() as u32)
                || self
                    .global_libraries
                    .values()
                    .any(|lib| lib.code.contains(&pc))
        };
        let single = executable(id)
            && !executable(cb)
            && (cb == 0 || (HEAP_BASE..HEAP_BASE + HEAP_SIZE).contains(&cb));
        let interval = interval_ms.max(1) as u64;
        self.rpt_timers[slot] = RptTimer {
            used: true,
            id,
            cb: if single { id } else { cb },
            data: if single { cb } else { 0 },
            interval_ms: if single { 0 } else { interval },
            next_ms: self.now_ms() + interval,
        };
        log::debug!("Start_Timer(interval={interval_ms}ms id={id:#x} cb={cb:#x}) -> slot {slot}");
        slot as u32
    }

    fn stop_rpt_timer(&mut self, id: u32) -> u32 {
        for t in self.rpt_timers.iter_mut() {
            if t.used && t.id == id {
                *t = RptTimer {
                    used: false,
                    id: 0,
                    cb: 0,
                    data: 0,
                    interval_ms: 0,
                    next_ms: 0,
                };
                return 0;
            }
        }
        0xFFFF_FFFF
    }

    fn set_shell_timer(&mut self, dur_ms: u32, cb: u32, owner: u32, a5: u32) -> u32 {
        if self.shell_timers.len() > 15 {
            return 0xFFFF_FFFF;
        }
        self.next_timer_id = self.next_timer_id.wrapping_add(1);
        if self.next_timer_id == 0 {
            self.next_timer_id = 1;
        }
        let id = self.next_timer_id;
        self.shell_timers.push(ShellTimer {
            id,
            owner,
            a5,
            expire_ms: self.now_ms() + dur_ms as u64,
            cb,
        });
        log::debug!("SetTimer(dur={dur_ms}ms cb={cb:#x} owner={owner:#x} a5={a5:#x}) -> id={id}");
        id
    }

    fn cancel_shell_timer(&mut self, id: u32) -> u32 {
        if let Some(pos) = self.shell_timers.iter().position(|t| t.id == id) {
            self.shell_timers.remove(pos);
            0
        } else {
            0xFFFF_FFFF
        }
    }

    fn cancel_owner_timers(&mut self, owner: u32) -> u32 {
        self.shell_timers.retain(|t| t.owner != owner);
        0
    }

    /// Dispatches due timers: at most one single-shot IShell timer per tick,
    /// then every due periodic applet timer.
    fn dispatch_timers(&mut self) {
        let now = self.now_ms();
        // IShell single-shot table: earliest due entry, removed before the call.
        if let Some(pos) = self.shell_timers.iter().position(|t| t.expire_ms <= now) {
            let t = self.shell_timers.remove(pos);
            if t.cb != 0 {
                log::debug!("timer id={} due, calling cb={:#x}", t.id, t.cb);
                self.call_guest(t.cb, t.id, t.a5, 0, 0, SCENE_BUDGET);
            }
        }
        for slot in 0..self.rpt_timers.len() {
            if !self.rpt_timers[slot].used || self.rpt_timers[slot].cb == 0 {
                continue;
            }
            if self.rpt_timers[slot].next_ms > now {
                continue;
            }
            self.rpt_timers[slot].next_ms = now + self.rpt_timers[slot].interval_ms;
            let cb = self.rpt_timers[slot].cb;
            if self.rpt_timers[slot].interval_ms == 0 {
                self.rpt_timers[slot].used = false;
            }
            self.call_guest(
                cb,
                slot as u32,
                self.rpt_timers[slot].data,
                0,
                0,
                CALLBACK_BUDGET,
            );
        }
    }

    /// Runs one emulated frame: timers, queued input, loop re-entry, present.
    pub fn run_frame(&mut self, elapsed_ms: u32) {
        if !self.booted {
            return;
        }
        self.frame += 1;
        // Time spent executing during the previous frame counts, plus the
        // wall-clock slice the host grants this frame.
        self.commit_cycles();
        self.tick_ms += elapsed_ms as u64;

        self.dispatch_timers();

        while let Some(ev) = self.pending.pop_front() {
            let (cmd, a, b) = match ev {
                InputEvent::KeyDown(k) => (5u32, k, 0u32),
                InputEvent::KeyUp(k) => (6, k, 0),
                InputEvent::TouchDown(x, y) => (9, x, y),
                InputEvent::TouchUp(x, y) => (10, x, y),
                InputEvent::TouchMove(x, y) => (11, x, y),
            };
            self.call_guest(self.handler, self.instance, cmd, a, b, SCENE_BUDGET);
            self.refresh_component();
            if self.stage >= 2 {
                self.stage = 2;
            }
        }

        // Re-enter the applet event loop for one idle cycle.
        self.set_reg(
            reg::PC,
            plat::trap(ROOT_TABLE_ADDR + root::ENTER_EVENT_LOOP),
        );
        self.run(8_000_000);

        self.gfx.composite(&self.mem);
    }

    /// Commit pending writes before a reset or content switch.
    pub fn flush_saves(&mut self) {
        self.fs.close_all();
        self.cbk.flush();
    }

    /// Peak guest heap usage, in bytes.
    pub fn heap_peak(&self) -> u64 {
        self.heap.peak_bytes
    }

    /// Bytes currently held by guest allocations.
    pub fn heap_live(&self) -> u64 {
        self.heap.live_bytes()
    }

    /// Guest allocations that failed for lack of space.
    pub fn heap_failures(&self) -> u64 {
        self.heap.fail_count
    }

    pub fn handler(&self) -> u32 {
        self.handler
    }

    pub fn instance(&self) -> u32 {
        self.instance
    }

    /// Translate sampled contact positions into edges and drag events.
    pub fn update_pointer(&mut self, point: Option<(u32, u32)>) {
        let current = point.map(|(x, y)| (x.min(self.screen.0 - 1), y.min(self.screen.1 - 1)));
        let event = match (self.pointer, current) {
            (None, Some((x, y))) => InputEvent::TouchDown(x, y),
            (Some(last), Some((x, y))) if last != (x, y) => InputEvent::TouchMove(x, y),
            (Some((x, y)), None) => InputEvent::TouchUp(x, y),
            _ => return,
        };
        self.pointer = current;
        self.queue_input(event);
    }

    pub fn queue_input(&mut self, ev: InputEvent) {
        self.pending.push_back(ev);
    }

    pub fn take_dirty(&mut self) -> bool {
        std::mem::take(&mut self.gfx.dirty)
    }

    pub fn framebuffer(&self) -> &[u16] {
        &self.gfx.present
    }

    fn cbk_trap(&mut self, off: u32) -> TrapResult {
        use crate::cbk::trap;
        let (r0, r1, r2) = (self.get_reg(0), self.get_reg(1), self.get_reg(2));
        match off {
            trap::OPEN => {
                let raw = self.read_path(r1);
                log::debug!("cbk open: r0={r0:#x} r1={r1:#x} r2={r2:#x} path=\"{raw}\"");
                if let Ok(b) = self.mem.read_bytes(r1.wrapping_sub(16), 80) {
                    log::debug!(
                        "  @r1-16: {}",
                        b.iter()
                            .map(|v| format!("{v:02x}"))
                            .collect::<Vec<_>>()
                            .join(" ")
                    );
                }
                if let Ok(b) = self.mem.read_bytes(r1.wrapping_sub(16), 80) {
                    log::debug!(
                        "  @r1-16 ascii: {}",
                        String::from_utf8_lossy(&b[16..]).escape_debug()
                    );
                }
                let Some(save_path) = self.fs.resolve(&raw, true) else {
                    return TrapResult::value(0);
                };
                let obj = self.cbk.open(&mut self.mem, &raw, r2);
                if obj != 0 {
                    let data = match self.fs.resolve(&raw, false) {
                        Some(path) => match std::fs::read(&path) {
                            Ok(data) => data,
                            Err(e) => {
                                log::warn!("cbk file {path:?}: {e}");
                                self.cbk.release(obj);
                                return TrapResult::value(0);
                            }
                        },
                        None => Vec::new(),
                    };
                    self.cbk.attach(obj, save_path, data);
                }
                TrapResult::value(obj)
            }
            trap::RELEASE => {
                self.cbk.release(r0);
                TrapResult::value(0)
            }
            trap::READ => TrapResult::value(self.cbk.read(&mut self.mem, r0, r1, r2)),
            trap::WRITE => TrapResult::value(self.cbk.write(&self.mem, r0, r1, r2)),
            trap::SEEK => TrapResult::value(self.cbk.seek(r0, r1, r2)),
            trap::SIZE => TrapResult::value(self.cbk.size(r0)),
            _ => self.unknown_service(CBK_TRAP_BASE + off),
        }
    }

    fn bind_callback_context(&mut self, settings: u32) {
        let Some(context) = settings.checked_sub(callback::SETTINGS) else {
            return;
        };
        // The service record belongs to the applet and holds its other runtime objects.
        if self.mem.read_u32(context + callback::FILE_MANAGER) == Ok(G_FILEMGR_ADDR)
            && self.mem.read_u32(context + callback::MEDIA) == Ok(G_MEDIA_ADDR)
            && self.mem.read_u32(settings) == Ok(SETTING_OBJ)
        {
            let _ = self.mem.write_u32(CBK_OBJ + callback::CONTEXT, context);
        }
    }

    fn register_arm_library(
        &mut self,
        app: &AppPackage,
        blob: u32,
        size: u32,
        sp: u32,
    ) -> Option<u32> {
        if app.got_offset() != 0 || app.payload.get(3) != Some(&0xea) {
            return None;
        }
        let base = blob + APPLET_ENTRY_OFF;
        let out = base + app.payload_size;
        self.mem.write(blob, &app.header).ok()?;
        self.mem
            .write_u32(blob + ROOT_SLOT_OFF, ROOT_TABLE_ADDR)
            .ok()?;
        self.mem.write(base, &app.payload).ok()?;
        let mut cpu = ArmCpu::new();
        cpu.reg_set(0, out);
        cpu.reg_set(1, out + 4);
        cpu.reg_set(reg::SP, sp);
        cpu.reg_set(reg::LR, STOP_ADDRESS);
        cpu.reg_set(reg::PC, base);
        for _ in 0..4096 {
            if cpu.pc() == STOP_ADDRESS {
                let bytes = self.mem.read_u32(out).ok()?;
                if !(4..=BLOB_SIZE).contains(&bytes) {
                    return None;
                }
                for offset in (0..size).step_by(4) {
                    let method = self.mem.read_u32(out + 4 + offset).ok()?;
                    if (method != 0 || offset < 12) && !(base..out).contains(&(method & !1)) {
                        log::debug!("invalid library export {offset:x} {method:x}");
                        return None;
                    }
                }
                return Some(bytes);
            }
            if !(base..out).contains(&cpu.pc())
                || !matches!(
                    cpu.step_once(&mut self.mem),
                    crate::cpu::StepOutcome::Running
                )
            {
                return None;
            }
        }
        log::warn!(
            "ARM library registration budget exhausted at {:#x}",
            cpu.pc()
        );
        None
    }

    /// Load a guest image through the same file overlay as the applet.
    /// A successful registration publishes one shared object for this machine.
    fn load_global_library(&mut self, name: String, size: u32) -> Option<u32> {
        if let Some(lib) = self.global_libraries.get(&name) {
            return (lib.table_size == size).then_some(lib.object);
        }
        if self.loading_library || !(4..=4096).contains(&size) || !size.is_multiple_of(4) {
            return None;
        }
        let handle = self.fs.open_file(&name, 1);
        if handle == 0 {
            return None;
        }
        let data = self.fs.read(handle, BLOB_SIZE as usize);
        self.fs.release(handle);
        let app = AppPackage::from_library(std::path::Path::new(&name), data).ok()?;
        let blob = self.heap_alloc(APPLET_ENTRY_OFF + app.payload_size + 4 + size);
        if blob == 0 {
            return None;
        }
        let sp = self.get_reg(reg::SP);
        let instance_size = if self.mips.is_some() {
            crate::mips16::register_library(&app, blob, size, sp, &mut self.mem)
        } else {
            self.register_arm_library(&app, blob, size, sp)
        };
        let object = instance_size.map_or(0, |bytes| self.heap_alloc(bytes));
        if object == 0 {
            self.heap.free(blob);
            log::debug!("guest library registration failed for {name:?}");
            return None;
        }
        let table = blob + APPLET_ENTRY_OFF + app.payload_size + 4;
        let _ = self.mem.write_u32(object, table);
        // ARM interface slot 2 initializes the new object. Keep nested
        // guest calls from clobbering the caller or recursing into the loader.
        if self.mips.is_none() && size >= 12 {
            let init = self.mem.read_u32(table + plat::extension::INIT).ok()?;
            let caller = self.cpu.clone();
            self.loading_library = true;
            self.call_guest(init, object, 0, 0, 0, CALLBACK_BUDGET);
            self.loading_library = false;
            self.cpu = caller;
            if !self.stop_reason.is_empty() {
                self.heap.free(object);
                self.heap.free(blob);
                return None;
            }
        }
        self.global_libraries.insert(
            name,
            GuestLibrary {
                table_size: size,
                object,
                code: blob + APPLET_ENTRY_OFF..table - 4,
            },
        );
        Some(object)
    }

    fn shell_service(&mut self, off: u32) -> TrapResult {
        let (r1, r2, r3) = (self.get_reg(1), self.get_reg(2), self.get_reg(3));
        match off {
            plat::shell::ADDREF => TrapResult::value(1),
            plat::shell::RELEASE => TrapResult::value(0),
            plat::shell::CREATE_INSTANCE => {
                let svc = r1;
                let out = r2;
                let obj = match svc {
                    0x0100_0003 => G_FILEMGR_ADDR,
                    0x0100_0004 => G_NETMGR_ADDR,
                    0x0100_0005 => DISPLAY_OBJ,
                    0x0100_0009 => G_TAPI_ADDR,
                    0x0100_000B => SETTING_OBJ,
                    0x0100_000C => G_MEDIA_ADDR,
                    0x0100_000F => ZIP_OBJ,
                    // A successful result must point to a usable vtable.
                    _ => 0,
                };
                if out != 0 {
                    let _ = self.mem.write_u32(out, obj);
                    if obj == SETTING_OBJ {
                        self.bind_callback_context(out);
                    }
                }
                log::info!("CreateInstance({svc:#x}) -> {obj:#x}");
                TrapResult::value(if obj != 0 { 0 } else { 0xFFFF_FFFD })
            }
            plat::shell::GET_DEVICE_INFO => {
                let out = r1;
                self.mem.zero(out, 0x168);
                let _ = self.mem.write_u32(out, 108);
                let _ = self.mem.write_u32(out + 8, self.screen.0);
                let _ = self.mem.write_u32(out + 12, self.screen.1);
                let _ = self.mem.write_u32(out + 24, 4383);
                let _ = self.mem.write_u32(out + 28, 1);
                let _ = self.mem.write_u32(out + 32, 1);
                let _ = self.mem.write_u32(out + 36, 2048000);
                TrapResult::value(0)
            }
            plat::shell::GET_ROOT_DIR | plat::shell::GET_WORK_DIR | plat::shell::GET_APP_DIR => {
                TrapResult::value(self.empty_str)
            }
            plat::shell::GET_TICK_COUNT => TrapResult::value(self.now_ms() as u32),
            plat::shell::GET_APPLET => TrapResult::value(self.instance),
            plat::shell::IS_GLOBAL_LIBRARY_LOADED | plat::shell::LOAD_GLOBAL_LIBRARY
                if self.mips.is_some() =>
            {
                let name = self
                    .mem
                    .read_cstr(r1, 128)
                    .unwrap_or_default()
                    .to_ascii_lowercase();
                if off == plat::shell::IS_GLOBAL_LIBRARY_LOADED {
                    return TrapResult::value(u32::from(self.global_libraries.contains_key(&name)));
                }
                if r3 == 0 || !self.mem.contains(r3, 4) {
                    return TrapResult::value(0);
                }
                let object = self.load_global_library(name, r2).unwrap_or(0);
                let _ = self.mem.write_u32(r3, object);
                TrapResult::value(object)
            }
            plat::shell::LOAD_DLL => {
                let name = self.read_path(r1);
                if r3 == 0 || !self.mem.contains(r3, 4) {
                    return TrapResult::value(0);
                }
                let obj = self.load_global_library(name, r2).unwrap_or(0);
                let _ = self.mem.write_u32(r3, obj);
                TrapResult::value(obj)
            }
            plat::shell::UNLOAD_DLL => TrapResult::value(0),
            plat::shell::LOAD_LIBRARY_EXT => {
                // The extended ABI passes an interface ID before its output pointer.
                // Only expose a guest object. Never load a host library.
                if r3 == 0 || !self.mem.contains(r3, 4) {
                    return TrapResult::value(0);
                }
                let name = self.mem.read_cstr(r1, 128).unwrap_or_default();
                let obj = if r2 == 0x18 && name.eq_ignore_ascii_case("zmsys001.dll") {
                    DLL_OBJ
                } else {
                    log::debug!("unsupported library {name:?} interface {r2:#x}");
                    0
                };
                let _ = self.mem.write_u32(r3, obj);
                TrapResult::value(obj)
            }
            plat::shell::SET_TIMER => {
                // SetTimer(dur_ms, cb, owner, a5) -> timer id
                let dur = r1;
                let cb = r2;
                let owner = r3;
                let a5 = self.arg(4);
                TrapResult::value(self.set_shell_timer(dur, cb, owner, a5))
            }
            plat::shell::CANCEL_TIMER => TrapResult::value(self.cancel_shell_timer(r1)),
            plat::shell::CANCEL_OWNER_TIMER => TrapResult::value(self.cancel_owner_timers(r1)),
            plat::shell::CLOSE_APPLET => {
                log::info!("applet requested CloseApplet");
                TrapResult::value(0)
            }
            _ => self.unknown_service(SHELL_VT_ADDR + off),
        }
    }

    fn read_rect(&self, ptr: u32) -> (i32, i32, i32, i32) {
        if ptr == 0 {
            return (0, 0, 0, 0);
        }
        (
            self.mem.read_u32(ptr).unwrap_or(0) as i32,
            self.mem.read_u32(ptr + 4).unwrap_or(0) as i32,
            self.mem.read_u32(ptr + 8).unwrap_or(0) as i32,
            self.mem.read_u32(ptr + 12).unwrap_or(0) as i32,
        )
    }

    /// Draws an IImage / IBitmap / surface object at `(dx, dy)`.
    ///
    /// `rect_ptr` (if non-zero) is a source rect `{x, y, w, h}`. When `dw` or
    /// `dh` is zero the image is drawn 1:1; otherwise it is scaled to the
    /// destination size. `mode & 7` is the firmware D4 transform index.
    #[allow(clippy::too_many_arguments)]
    fn draw_object(
        &mut self,
        obj: u32,
        dx: i32,
        dy: i32,
        rect_ptr: u32,
        dw: i32,
        dh: i32,
        mode: u32,
    ) -> bool {
        let Some((w, h, rgba)) = self.images.get_rgba(&self.mem, obj) else {
            log::debug!("draw object {obj:#x}: no pixels");
            return false;
        };
        let (w, h) = (w as i32, h as i32);
        if w <= 0 || h <= 0 {
            return false;
        }
        let (mut sx, mut sy, mut sw, mut sh) = (0, 0, w, h);
        if rect_ptr != 0 {
            let (rx, ry, rw, rh) = self.read_rect(rect_ptr);
            if rw > 0 && rh > 0 {
                sx = rx;
                sy = ry;
                sw = rw;
                sh = rh;
            }
        }
        if sx < 0 || sy < 0 || sx + sw > w || sy + sh > h || sw <= 0 || sh <= 0 {
            sx = 0;
            sy = 0;
            sw = w;
            sh = h;
        }
        let buf = if sx == 0 && sy == 0 && sw == w && sh == h {
            rgba
        } else {
            let mut sub = vec![0u8; (sw * sh * 4) as usize];
            for y in 0..sh {
                let src = (((sy + y) * w + sx) * 4) as usize;
                let dst = (y * sw * 4) as usize;
                sub[dst..dst + (sw * 4) as usize]
                    .copy_from_slice(&rgba[src..src + (sw * 4) as usize]);
            }
            sub
        };
        let (tdw, tdh) = if dw > 0 && dh > 0 { (dw, dh) } else { (sw, sh) };
        self.gfx
            .blit_rgba_scaled(&mut self.mem, dx, dy, tdw, tdh, &buf, sw, sh, mode);
        true
    }

    fn read_text(&self, ptr: u32, len: u32) -> Vec<u16> {
        if ptr == 0 {
            return Vec::new();
        }
        (0..len)
            .map_while(|i| {
                self.mem
                    .read_u16(ptr.checked_add(i.checked_mul(2)?)?)
                    .ok()
                    .filter(|&ch| ch != 0)
            })
            // Single-line drawing leaves line positioning to the applet.
            .filter(|&ch| !matches!(ch, 0x0a | 0x0d))
            .collect()
    }

    fn display_service(&mut self, off: u32) -> TrapResult {
        let r1 = self.get_reg(1);
        let r2 = self.get_reg(2);
        let r3 = self.get_reg(3);
        match off {
            plat::display::ADDREF => TrapResult::value(1),
            plat::display::RELEASE => TrapResult::value(0),
            plat::display::GET_MAX_LAYER_COUNT => TrapResult::value(16),
            plat::display::CREATE_LAYER => {
                TrapResult::value(self.gfx.create_layer(&mut self.mem, r1, r2, r3) as u32)
            }
            plat::display::CREATE_LAYER_EXT => {
                TrapResult::value(self.gfx.create_layer(&mut self.mem, r1, r2, r3) as u32)
            }
            plat::display::FREE_LAYER => {
                TrapResult::value(self.gfx.free_layer(&mut self.mem, r1) as u32)
            }
            plat::display::FREE_ALL_LAYER => {
                for i in 1..16 {
                    self.gfx.free_layer(&mut self.mem, i);
                }
                let _ = self.mem.write_u32(DISPLAY_OBJ + 8, 0);
                TrapResult::value(0)
            }
            plat::display::GET_LAYER_INFO => {
                if r1 > 15 || r2 == 0 {
                    return TrapResult::value(0xFFFF_FFFC);
                }
                let p = slot_payload(DISPLAY_OBJ, r1);
                if self.mem.read_u32(p + 0x24).unwrap_or(0) == 0 {
                    return TrapResult::value(0xFFFF_FFFC);
                }
                if let Ok(pl) = self.mem.read_bytes(p, LAYER_STRIDE as usize) {
                    let _ = self.mem.write(r2, &pl);
                }
                TrapResult::value(0)
            }
            plat::display::SET_ACTIVE_LAYER => {
                if r1 > 15
                    || self
                        .mem
                        .read_u32(slot_payload(DISPLAY_OBJ, r1) + 0x24)
                        .unwrap_or(0)
                        == 0
                {
                    log::debug!("SetActiveLayer({r1}) -> layer missing");
                    return TrapResult::value(0xFFFF_FFFC);
                }
                let _ = self.mem.write_u32(DISPLAY_OBJ + 8, r1);
                TrapResult::value(0)
            }
            plat::display::GET_ACTIVE_LAYER => TrapResult::value(self.gfx.active_layer(&self.mem)),
            plat::display::UPDATE => {
                let rect = (r1 as i32, r2 as i32, r3 as i32, self.arg(4) as i32);
                self.gfx.update(&self.mem, rect, &[0, 1, 2, 3]);
                TrapResult::value(0)
            }
            plat::display::UPDATE_EX => {
                if r1 == 0
                    || r3 == 0
                    || r2 > 4
                    || !self.mem.contains(r1, 16)
                    || !self.mem.contains(r3, r2 * 4)
                {
                    return TrapResult::value((-4i32) as u32);
                }
                let mut layers = [0; 4];
                let selected = &mut layers[..r2 as usize];
                for (i, layer) in selected.iter_mut().enumerate() {
                    *layer = self.mem.read_u32(r3 + i as u32 * 4).unwrap_or(u32::MAX);
                }
                let rect = self.read_rect(r1);
                self.gfx.update(&self.mem, rect, selected);
                TrapResult::value(0)
            }
            plat::display::LOCK_SCREEN | plat::display::UNLOCK_SCREEN => TrapResult::value(0),
            plat::display::SET_LAYER_POSITION => {
                if self.gfx.read_layer(&self.mem, r1).is_none() {
                    return TrapResult::value((-4i32) as u32);
                }
                let p = slot_payload(DISPLAY_OBJ, r1);
                let _ = self.mem.write_u32(p + plat::layer::X, r2);
                let _ = self.mem.write_u32(p + plat::layer::Y, r3);
                TrapResult::value(0)
            }
            plat::display::FILL_RECT => {
                let h = self.arg(4) as i32;
                let color = self.arg(5);
                log::debug!(
                    "FillRect({},{},{},{}) color={color:#08x}",
                    r1 as i32,
                    r2 as i32,
                    r3 as i32,
                    h
                );
                self.gfx
                    .fill_rect(&mut self.mem, r1 as i32, r2 as i32, r3 as i32, h, color);
                TrapResult::value(0)
            }
            plat::display::DRAW_RECT => {
                let h = self.arg(4) as i32;
                let color = self.arg(5);
                self.gfx
                    .draw_rect(&mut self.mem, r1 as i32, r2 as i32, r3 as i32, h, color);
                TrapResult::value(0)
            }
            plat::display::SET_PIXEL => {
                self.gfx.set_pixel(&mut self.mem, r1 as i32, r2 as i32, r3);
                TrapResult::value(0)
            }
            plat::display::DRAW_LINE => {
                let (x1, y1) = (r3 as i32, self.arg(4) as i32);
                let color = self.arg(5);
                self.gfx
                    .draw_line(&mut self.mem, r1 as i32, r2 as i32, x1, y1, color);
                TrapResult::value(0)
            }
            plat::display::DRAW_TEXT => {
                let rect_ptr = r1;
                let text_ptr = r2;
                let len = r3;
                let color = self.arg(4);
                let rect = if rect_ptr != 0 {
                    self.read_rect(rect_ptr)
                } else {
                    (0, 0, self.screen.0 as i32, self.screen.1 as i32)
                };
                let chars = self.read_text(text_ptr, len);
                let flags = self.arg(6);
                log::debug!(
                    "DrawText(rect={:?} len={len} color={color:#08x} text={:?})",
                    rect,
                    String::from_utf16_lossy(&chars[..chars.len().min(24)])
                );
                self.gfx
                    .draw_text(&mut self.mem, rect, &chars, color, flags);
                TrapResult::value(0)
            }
            // All font indices currently use the same native 16px face.
            plat::display::SELECT_FONT => TrapResult::value(0),
            plat::display::GET_FONT_HEIGHT => TrapResult::value(self.gfx.font_size),
            plat::display::GET_FONT_WIDTH => TrapResult::value(self.gfx.font_size / 4),
            plat::display::MEASURE_STRING => {
                let chars = self.read_text(r1, r2);
                let height_out = self.arg(4);
                if r3 != 0 {
                    let _ = self.mem.write_u32(r3, self.gfx.measure_text(&chars));
                }
                if height_out != 0 {
                    let _ = self.mem.write_u32(height_out, self.gfx.font_size);
                }
                TrapResult::value(0)
            }
            plat::display::SET_CLIP_RECT => {
                self.gfx.clip = (r1 as i32, r2 as i32, r3 as i32, self.arg(4) as i32);
                let idx = self.gfx.active_layer(&self.mem);
                let p = slot_payload(DISPLAY_OBJ, idx);
                let _ = self.mem.write_u32(p + 0x14, r1);
                let _ = self.mem.write_u32(p + 0x18, r2);
                let _ = self.mem.write_u32(p + 0x1C, r3);
                let _ = self.mem.write_u32(p + 0x20, self.arg(4));
                TrapResult::value(0)
            }
            plat::display::GET_CLIP_RECT => {
                if r1 != 0 {
                    let idx = self.gfx.active_layer(&self.mem);
                    let p = slot_payload(DISPLAY_OBJ, idx);
                    for (i, o) in [0x14u32, 0x18, 0x1C, 0x20].iter().enumerate() {
                        let v = self.mem.read_u32(p + o).unwrap_or(0);
                        let _ = self.mem.write_u32(r1 + i as u32 * 4, v);
                    }
                }
                TrapResult::value(0)
            }
            plat::display::SET_TRANS_COLOR => {
                let idx = self.gfx.active_layer(&self.mem);
                log::debug!("SetTransColor(layer={idx} enable={r1:#x} color={r2:#08x})");
                let p = slot_payload(DISPLAY_OBJ, idx);
                let _ = self.mem.write_u32(p + plat::layer::KEY_ENABLED, r1);
                let _ = self.mem.write_u32(p + plat::layer::KEY_COLOR, r2);
                TrapResult::value(0)
            }
            plat::display::SET_OPACITY | plat::display::REGISTER_CUSTOM_FONT => {
                TrapResult::value(0)
            }
            plat::display::DRAW_IMAGE => {
                let ok = self.draw_object(r3, r1 as i32, r2 as i32, 0, 0, 0, 0);
                TrapResult::value(ok as u32)
            }
            plat::display::DRAW_BITMAP
            | plat::display::DRAW_BITMAP_EX
            | plat::display::DRAW_BITMAP_FRAME => {
                let rect = self.arg(4);
                let mode = if off == plat::display::DRAW_BITMAP_EX {
                    self.arg(5)
                } else {
                    0
                };
                let ok = self.draw_object(r3, r1 as i32, r2 as i32, rect, 0, 0, mode);
                TrapResult::value(ok as u32)
            }
            plat::display::BITBLT => {
                // A bitmap descriptor starts at the supplied address. An IBitmap
                // object has a vtable and a reference count before the descriptor.
                let rect_ptr = self.arg(4);
                let mode = self.arg(5);
                let (x, y) = (r1 as i32, r2 as i32);
                let (sx, sy, sw, sh) = self.read_rect(rect_ptr);
                if let Some((w, h, pixels)) =
                    self.images
                        .bitmap_info_rgba(&self.mem, r3, sx, sy, sw, sh, self.arg(6) != 0)
                {
                    let (dw, dh) = crate::gfx::transformed_size(w, h, mode);
                    self.gfx
                        .blit_rgba_scaled(&mut self.mem, x, y, dw, dh, &pixels, w, h, mode);
                    return TrapResult::value(1);
                }
                if self.draw_object(r3, x, y, rect_ptr, 0, 0, mode) {
                    return TrapResult::value(1);
                }
                // Fallback: guest-side GDI surface blob.
                let clip = if rect_ptr != 0 {
                    let (rx, ry, rw, rh) = self.read_rect(rect_ptr);
                    Some((rx, ry, rw, rh))
                } else {
                    None
                };
                let ok = self.gfx.blit_surface(&mut self.mem, r3, x, y, clip);
                TrapResult::value(ok as u32)
            }
            plat::display::FLATTEN => {
                if !(1..=16).contains(&r1) || r2 == 0 || !self.mem.contains(r2, r1 * 4) {
                    return TrapResult::value((-4i32) as u32);
                }
                let mut layers = [0; 16];
                let selected = &mut layers[..r1 as usize];
                for (i, layer) in selected.iter_mut().enumerate() {
                    *layer = self.mem.read_u32(r2 + i as u32 * 4).unwrap_or(u32::MAX);
                }
                self.gfx.flatten(&mut self.mem, selected);
                TrapResult::value(0)
            }
            plat::display::STRETCH_BLT => {
                // StretchBlt(display, dstRect*, bitmapInfo*, srcRect*, mask)
                let (dx, dy, dw, dh) = self.read_rect(r1);
                let info = r2;
                let (sl, st, sw, sh) = self.read_rect(r3);
                let mask = self.arg(4) != 0;
                let (dw, dh) = if dw > 0 && dh > 0 { (dw, dh) } else { (sw, sh) };
                let ok = if let Some((rw, rh, rgba)) = self
                    .images
                    .bitmap_info_rgba(&self.mem, info, sl, st, sw, sh, mask)
                {
                    self.gfx
                        .blit_rgba_scaled(&mut self.mem, dx, dy, dw, dh, &rgba, rw, rh, 0);
                    true
                } else {
                    false
                };
                TrapResult::value(ok as u32)
            }
            plat::display::DRAW_IMAGE_EXT => {
                // DrawImageExt(display, x, y, w, h=[sp], img=[sp+4], flags=[sp+8])
                let dh = self.arg(4) as i32;
                let img = self.arg(5);
                let flags = self.arg(6);
                let ok = self.draw_object(img, r1 as i32, r2 as i32, 0, r3 as i32, dh, flags);
                TrapResult::value(ok as u32)
            }
            plat::display::CREATE_BITMAP => {
                let out = self.arg(6);
                TrapResult::value(self.images.create_bitmap(&mut self.mem, r1, r2, r3, out) as u32)
            }
            plat::display::LOAD_BITMAP => {
                let name = self.read_path(r1);
                let out = self.arg(4);
                let code = self.images.load_bitmap(&mut self.mem, &name, &self.fs, out);
                TrapResult::value(code as u32)
            }
            plat::display::CREATE_IMAGE => {
                // CreateImage(display, alloc, free, out) -> 0 on success
                let entry = self.images.create_image(&mut self.mem);
                if r3 != 0 {
                    let _ = self.mem.write_u32(r3, entry);
                }
                log::debug!("CreateImage -> entry={entry:#x} out={r3:#x}");
                TrapResult::value(0)
            }
            plat::display::GET_DM_LAYER_HDLR | plat::display::RELEVANCE_LAYER => {
                TrapResult::value(0xFFFF_FFFF)
            }
            plat::display::REFRESH => {
                self.gfx.composite(&self.mem);
                self.gfx.dirty = true;
                TrapResult::value(0)
            }
            _ => self.unknown_service(DISPLAY_VT_ADDR + off),
        }
    }

    fn write_file_info(&mut self, path: &std::path::Path, out: u32) -> bool {
        use plat::filemgr::*;
        let Ok(meta) = path.symlink_metadata() else {
            return false;
        };
        if meta.is_symlink() {
            return false;
        }
        if out == 0 {
            return true;
        }
        if !self.mem.contains(out, INFO_SIZE) {
            return false;
        }
        self.mem.zero(out, INFO_SIZE);
        let len = meta.len();
        let _ = self.mem.write_u32(out, if meta.is_dir() { 2 } else { 0 });
        let _ = self.mem.write_u32(out + SIZE_HIGH, (len >> 32) as u32);
        let _ = self.mem.write_u32(out + SIZE_LOW, len as u32);
        if let Some(name) = path.file_name() {
            let name = name.to_string_lossy();
            let n = name.len().min((INFO_SIZE - NAME - 1) as usize);
            let _ = self.mem.write(out + NAME, &name.as_bytes()[..n]);
        }
        true
    }

    fn filemgr_service(&mut self, off: u32) -> TrapResult {
        let r1 = self.get_reg(1);
        let r2 = self.get_reg(2);
        match off {
            plat::filemgr::ENUM_INIT => {
                let path = self.read_path(r1);
                self.directory_entries.clear();
                let Some(entries) = self.fs.directory(&path) else {
                    return TrapResult::value(u32::MAX);
                };
                self.directory_entries = entries.into();
                TrapResult::value(0)
            }
            plat::filemgr::ENUM_NEXT => {
                if r1 == 0 {
                    return TrapResult::value(u32::MAX);
                }
                while let Some(path) = self.directory_entries.pop_front() {
                    if self.write_file_info(&path, r1) {
                        return TrapResult::value(0);
                    }
                }
                TrapResult::value(u32::MAX)
            }
            plat::filemgr::ENUM_CLOSE => {
                self.directory_entries.clear();
                TrapResult::value(0)
            }
            plat::filemgr::ADDREF => TrapResult::value(1),
            plat::filemgr::RELEASE => TrapResult::value(0),
            plat::filemgr::OPEN_FILE => {
                let mode = r2;
                let path = self.read_path(r1);
                let handle = self.fs.open_file(&path, mode);
                if handle != 0 {
                    let _ = self.mem.write_u32(handle, FILE_VT_ADDR);
                }
                TrapResult::value(handle)
            }
            plat::filemgr::X14 => {
                let path = self.read_path(r1);
                self.fs.make_dir(&path);
                TrapResult::value(0)
            }
            plat::filemgr::X20 => {
                let path = self.read_path(r1);
                TrapResult::value(if self.fs.exists(&path) {
                    0
                } else {
                    0xFFFF_FFFF
                })
            }
            plat::filemgr::X30 => TrapResult::value(match r1 {
                0 => 'C' as u32,
                1 => 'E' as u32,
                _ => 'T' as u32,
            }),
            plat::filemgr::X34 => TrapResult::value(self.fs.free_size()),
            plat::filemgr::X0C => {
                let path = self.read_path(r1);
                if r2 != 0 {
                    self.mem.zero(r2, plat::filemgr::INFO_SIZE);
                }
                let ok = self
                    .fs
                    .resolve(&path, false)
                    .is_some_and(|path| self.write_file_info(&path, r2));
                TrapResult::value(if ok { 0 } else { u32::MAX })
            }
            _ => self.unknown_service(FILEMGR_VT_ADDR + off),
        }
    }

    fn file_service(&mut self, off: u32) -> TrapResult {
        let handle = self.get_reg(0);
        let r1 = self.get_reg(1);
        let r2 = self.get_reg(2);
        match off {
            plat::file::ADDREF => TrapResult::value(self.fs.add_ref(handle)),
            plat::file::RELEASE => TrapResult::value(self.fs.release(handle)),
            plat::file::READ => {
                let data = self.fs.read(handle, r2 as usize);
                if r1 != 0 && !data.is_empty() {
                    let _ = self.mem.write(r1, &data);
                }
                TrapResult::value(data.len() as u32)
            }
            plat::file::WRITE => {
                let data = self.mem.read_bytes(r1, r2 as usize).unwrap_or_default();
                TrapResult::value(self.fs.write(handle, &data) as u32)
            }
            plat::file::SEEK => TrapResult::value(self.fs.seek(handle, r1, r2 as i32)),
            plat::file::TELL => TrapResult::value(self.fs.tell(handle)),
            _ => self.unknown_service(FILE_VT_ADDR + off),
        }
    }

    fn bitmap_service(&mut self, off: u32) -> TrapResult {
        let r0 = self.get_reg(0);
        let r1 = self.get_reg(1);
        match off {
            0x00 => TrapResult::value(1),
            0x04 => {
                self.images.release(r0);
                TrapResult::value(0)
            }
            0x08 => {
                // SetTransColor(bitmap, color)
                if r0 != 0 {
                    let _ = self.mem.write_u32(r0 + 20, r1);
                    self.images.set_transcolor(r0, r1);
                }
                TrapResult::value(r0)
            }
            0x0C => TrapResult::value(0),
            0x10 => {
                // GetInfo(bitmap, out): copies the 32-byte IBitmap header.
                if r0 == 0 || r1 == 0 {
                    return TrapResult::value(0xFFFF_FFFC);
                }
                if let Ok(b) = self.mem.read_bytes(r0 + 8, 0x20) {
                    let _ = self.mem.write(r1, &b);
                    TrapResult::value(0)
                } else {
                    TrapResult::value(0xFFFF_FFFC)
                }
            }
            _ => self.unknown_service(BITMAP_VT_ADDR + off),
        }
    }

    fn image_service(&mut self, off: u32) -> TrapResult {
        let r0 = self.get_reg(0);
        let r2 = self.get_reg(2);
        let r3 = self.get_reg(3);
        match off {
            0x00 => TrapResult::value(self.images.add_ref(r0).max(1)),
            0x04 => {
                self.images.release(r0);
                TrapResult::value(0)
            }
            0x08 => {
                // SetData(this, mode, ptr, len): ptr is either the file name
                // (string / string object) or inline encoded image bytes.
                if r0 == 0 || r2 == 0 {
                    return TrapResult::value(0xFFFF_FFFF);
                }
                let magic = r3 >= 4
                    && self
                        .mem
                        .read_bytes(r2, (r3 as usize).min(16))
                        .map(|b| looks_like_image(&b))
                        .unwrap_or(false);
                let ok = if magic {
                    let data = self.mem.read_bytes(r2, r3 as usize).unwrap_or_default();
                    self.images.load_image_bytes(&mut self.mem, r0, &data)
                } else {
                    let path = self.read_path(r2);
                    self.images
                        .load_image_file(&mut self.mem, r0, &path, &self.fs)
                };
                TrapResult::value(if ok { 0 } else { 0xFFFF_FFFF })
            }
            0x0C => TrapResult::value(1),
            0x10 => TrapResult::value(self.images.dims(r0).0),
            0x14 => TrapResult::value(self.images.dims(r0).1),
            0x18 => {
                if r0 == 0 {
                    TrapResult::value(0xFFFF_FFFC)
                } else {
                    TrapResult::value(self.images.img_type(&self.mem, r0))
                }
            }
            0x1C => {
                // Decode(this, alloc, free, out, flags)
                TrapResult::value(self.images.decode_to_bitmap(&mut self.mem, r0, r3) as u32)
            }
            _ => self.unknown_service(IMAGE_VT_ADDR + off),
        }
    }

    fn surf_service(&mut self, off: u32) -> TrapResult {
        let r0 = self.get_reg(0);
        let r1 = self.get_reg(1);
        match off {
            0x00 => {
                self.images.release(r0);
                TrapResult::value(0)
            }
            0x10 => {
                // GetRect(this, out): copies the 32-byte bitmap header.
                if r1 != 0 {
                    if let Ok(b) = self.mem.read_bytes(r0 + 8, 0x20) {
                        let _ = self.mem.write(r1, &b);
                    }
                }
                TrapResult::value(0)
            }
            _ => self.unknown_service(SURF_VT_ADDR + off),
        }
    }

    /// Reads a guest string argument.
    ///
    /// Applets pass names either as a plain C string or as the platform's
    /// string object — `{ +0 data pointer, +4 length, +12 inline buffer }`,
    /// with short strings stored inline at `+0` and no pointer at all. Which
    /// form a given call uses differs per applet, so probe: inline, then the
    /// data pointer, then the inline buffer.
    fn read_path(&self, ptr: u32) -> String {
        if ptr == 0 {
            return String::new();
        }
        if let Ok(raw) = self.mem.read_bytes(ptr, 64) {
            if let Some(s) = plausible_name(&raw) {
                return strip_drive(&s);
            }
        }
        if let Ok(dp) = self.mem.read_u32(ptr) {
            if dp != 0 {
                if let Ok(s) = self.mem.read_cstr(dp, 512) {
                    if !s.is_empty() {
                        return strip_drive(&s);
                    }
                }
            }
        }
        if let Ok(s) = self.mem.read_cstr(ptr.wrapping_add(12), 512) {
            if !s.is_empty() {
                return strip_drive(&s);
            }
        }
        String::new()
    }

    fn format(&self, fmt: &str, mut args: impl FnMut(char) -> Option<u64>) -> String {
        let mut out = String::new();
        let mut chars = fmt.chars().peekable();
        while let Some(c) = chars.next() {
            if c != '%' {
                out.push(c);
                continue;
            }
            let mut width = 0usize;
            let zero_pad = chars.peek() == Some(&'0');
            while chars
                .peek()
                .is_some_and(|c| "-+ #.0123456789hl".contains(*c))
            {
                if let Some(digit) = chars.next().and_then(|c| c.to_digit(10)) {
                    width = (width * 10 + digit as usize).min(512);
                }
            }
            let Some(kind) = chars.next() else { break };
            if kind == '%' {
                out.push('%');
                continue;
            }
            if !"diuoxXpcsf".contains(kind) {
                out.push('%');
                out.push(kind);
                continue;
            }
            let value = args(kind).unwrap_or(0);
            let arg = value as u32;
            match kind {
                'd' | 'i' => out.push_str(&(arg as i32).to_string()),
                'u' => out.push_str(&arg.to_string()),
                'o' => out.push_str(&format!("{arg:o}")),
                'x' if zero_pad => out.push_str(&format!("{arg:0width$x}")),
                'X' if zero_pad => out.push_str(&format!("{arg:0width$X}")),
                'x' => out.push_str(&format!("{arg:x}")),
                'X' => out.push_str(&format!("{arg:X}")),
                'p' => out.push_str(&format!("{arg:#x}")),
                'c' => out.push(char::from(arg as u8)),
                'f' => out.push_str(&format!("{:.6}", f64::from_bits(value))),
                's' => {
                    let bytes = self.cstr_bytes(arg);
                    out.push_str(&String::from_utf8_lossy(&bytes));
                }
                _ => unreachable!(),
            }
        }
        out
    }
}

/// Emulated instruction rate: one guest millisecond per this many executed
/// instructions (10 MIPS), in line with the handset-class ARM core.
const INSNS_PER_MS: u64 = 10_000;
// Resource decoding can run synchronously during input and timer callbacks.
const CALLBACK_BUDGET: u64 = 24_000_000;
// A scene change can decompress several full-screen images before returning.
const SCENE_BUDGET: u64 = 64_000_000;

fn split_f64(v: f64) -> (u32, u32) {
    let bits = v.to_bits();
    (bits as u32, (bits >> 32) as u32)
}

/// Recognises a short string stored inline in a string object: printable, long
/// enough to be a name, and shaped like one. Pointer bytes almost always
/// contain a NUL or a high byte, so this cannot mistake a pointer for text.
fn plausible_name(raw: &[u8]) -> Option<String> {
    let end = raw.iter().position(|&b| b == 0)?;
    if end == 0 {
        return None;
    }
    let s = &raw[..end];
    if !s.iter().all(|&b| (0x20..0x7F).contains(&b)) {
        return None;
    }
    Some(String::from_utf8_lossy(s).into_owned())
}

/// Drops a `X:` drive prefix: every drive maps into the same directory tree.
fn strip_drive(s: &str) -> String {
    let b = s.as_bytes();
    if b.len() >= 2 && b[1] == b':' && b[0].is_ascii_alphabetic() {
        return s[2..].to_string();
    }
    s.to_string()
}

fn join_f64(lo: u32, hi: u32) -> f64 {
    f64::from_bits(((hi as u64) << 32) | lo as u64)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::format::HEADER_SIZE;

    fn mips_image(slot: u16) -> Vec<u8> {
        // Synthetic position-independent entry. Load the handler via the GOT
        // and publish it in the delay slot of the return to the launcher.
        let mut header = vec![0; HEADER_SIZE];
        header[0x14..0x18].copy_from_slice(b"Test");
        let mut code = Vec::new();
        for op in [
            0x6a40u16,     // li v0,64
            0xdc40,        // sw v0,0(a0)
            0xb309,        // lw v1,36(pc) at offset 4
            0xe820,        // jr ra
            0xdd60 | slot, // sw v1,slot*4(a1)
            0x6500,
            0xe820, // handler: jr ra
            0xdca4, // sw a1,16(a0)
        ] {
            code.extend(op.to_le_bytes());
        }
        code.resize(32, 0);
        for word in [0u32, 0x8000_0000, 13, 0] {
            code.extend(word.to_le_bytes());
        }
        header[12..16].copy_from_slice(&(code.len() as u32).to_le_bytes());
        header[16..20].copy_from_slice(&32u32.to_le_bytes());
        header.extend(code);
        header
    }

    #[test]
    fn mips_library_exports_guest_methods_and_reuses_the_object() {
        let mut m = test_machine();
        m.mips = Some(crate::mips16::Mips16::default());
        m.set_reg(reg::SP, STACK_TOP - STACK_REDZONE);
        let dir = std::env::temp_dir().join(format!("zmaee-module-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("test.dll"), mips_image(0)).unwrap();
        m.fs = GuestFs::new(dir.clone(), dir.clone());
        let before = m.heap.live_bytes;
        // The library exports only one method.
        assert!(m.load_global_library("test.dll".into(), 8).is_none());
        assert_eq!(m.heap.live_bytes, before);
        m.mem.write(INIT_CTX, b"test.dll\0").unwrap();
        m.set_reg(1, INIT_CTX);
        m.set_reg(2, 4);
        m.set_reg(3, SIZE_SLOT);
        let obj = m.shell_service(plat::shell::LOAD_GLOBAL_LIBRARY).r0;
        std::fs::remove_file(dir.join("test.dll")).unwrap();
        std::fs::remove_dir(dir).unwrap();
        assert_ne!(obj, 0);
        assert_eq!(m.mem.read_u32(SIZE_SLOT), Ok(obj));
        assert_eq!(m.shell_service(plat::shell::IS_GLOBAL_LIBRARY_LOADED).r0, 1);
        assert_eq!(m.shell_service(plat::shell::LOAD_GLOBAL_LIBRARY).r0, obj);
        let table = m.mem.read_u32(obj).unwrap();
        let method = m.mem.read_u32(table).unwrap();
        assert!(method >= HEAP_BASE);
        m.call_guest(method, obj, 42, 0, 0, 20);
        assert_eq!(m.bad_calls, 0);
        assert_eq!(m.mem.read_u32(obj + 16), Ok(42));
    }

    #[test]
    fn mips_entry_registers_a_handler_and_receives_events() {
        let header = mips_image(2);
        let app = AppPackage::from_bytes(std::path::Path::new("test.app"), header).unwrap();
        let mut m = ZmaeeMachine::new(
            app,
            BootOptions {
                save_dir: Some(std::env::temp_dir()),
                ..Default::default()
            },
        );
        m.boot().unwrap();
        assert_eq!(m.handler(), APPLET_ENTRY_OFF + 13);
        assert_eq!(m.mem.read_u32(SIZE_SLOT).unwrap(), 64);
        m.run_frame(50);
        assert_eq!(m.bad_calls, 0);
        assert_eq!(m.mem.read_u32(m.instance + 16), Ok(3));
        let sp = m.get_reg(reg::SP);
        m.mem.write_u32(sp + 16, 123).unwrap();
        assert_eq!(m.arg(4), 123);
        m.call_guest(
            plat::trap(ROOT_TABLE_ADDR + root::GET_SHELL),
            0,
            0,
            0,
            0,
            100,
        );
        assert_eq!(m.bad_calls, 0);
        // Return values arrive in v0, distinct from argument a0.
        m.mem.write_u16(APPLET_ENTRY_OFF, 0xe820).unwrap();
        m.mem.write_u16(APPLET_ENTRY_OFF + 2, 0xdc40).unwrap();
        m.call_guest(APPLET_ENTRY_OFF, SIZE_SLOT, 0, 0, 0, 16);
        assert_eq!(m.mem.read_u32(SIZE_SLOT), Ok(G_SHELL_ADDR));
    }

    fn install_code(m: &mut ZmaeeMachine, words: &[u32]) {
        let bytes: Vec<_> = words.iter().flat_map(|op| op.to_le_bytes()).collect();
        m.mem.write_unsuppressed(APPLET_ENTRY_OFF, &bytes).unwrap();
        m.app.payload_size = bytes.len() as u32;
        m.app.payload = bytes;
    }

    #[test]
    fn dual_registration_runs_the_embedded_handler_on_both_boot_passes() {
        let mut m = test_machine();
        // Branch to a local registration with an inert handler, followed by
        // a separate registration whose handler stores the latest event.
        let words = [
            0xea000000,
            0xe12fff1e,
            0xe3a02060,
            0xe5802000,
            0xe3a00000,
            0xe5810000,
            0xe5810004,
            0xe24f0020,
            0xe5810008,
            0xe12fff1e,
            0xe92d4010,
            0xe5801018,
            0xe8bd8010,
            0xe3a02048,
            0xe5802000,
            0xe3a00000,
            0xe5810000,
            0xe5810004,
            0xe59f0008,
            0xe08f0000,
            0xe5810008,
            0xe12fff1e,
            (-44i32) as u32,
        ];
        install_code(&mut m, &words);
        m.boot().unwrap();
        assert_eq!(m.mem.read_u32(m.instance + 24), Ok(3));
        assert_eq!(m.bad_calls, 0);
        // Out-of-section references must retain the declared entry.
        install_code(&mut m, &words[..22]);
        assert_eq!(m.app.entry(), APPLET_ENTRY_OFF);
        let mut bad = words;
        bad[22] = (-80i32) as u32;
        install_code(&mut m, &bad);
        assert_eq!(m.app.entry(), APPLET_ENTRY_OFF);
    }

    #[test]
    fn component_registers_callbacks_before_dispatching_events() {
        let mut m = test_machine();
        install_code(
            &mut m,
            &[
                0xe3a00000, 0xe12fff1e, 0xe5801010, 0xe12fff1e, // configure: save callbacks
                0xe5801014, 0xe12fff1e,
            ],
        ); // dispatch: save event
        let entry = APPLET_ENTRY_OFF;
        m.set_reg(reg::SP, STACK_TOP - STACK_REDZONE);
        m.mem.write_u32(SIZE_SLOT, 160).unwrap();
        for (i, off) in [0, 4, 0, 16, 8].into_iter().enumerate() {
            m.mem
                .write_u32(API_SLOT + i as u32 * 4, entry + off)
                .unwrap();
        }
        assert!(m.component_exports(entry + 8).is_none());
        m.enter_event_loop();
        m.enter_event_loop();
        let callbacks = m.mem.read_u32(m.instance + 16).unwrap();
        assert_eq!(m.mem.read_u32(callbacks), Ok(plat::trap(plat::host::UI)));
        assert_eq!(m.mem.read_u32(m.instance + 20), Ok(3));
        assert_eq!(m.bad_calls, 0);
    }

    #[test]
    fn component_mips_stub_requires_two_valid_host_exports() {
        let mut m = test_machine();
        m.mips = Some(crate::mips16::Mips16::default());
        install_code(&mut m, &[0x6a00_e820; 5]);
        let stub = APPLET_ENTRY_OFF + 1;
        for i in 0..5 {
            m.mem.write_u32(API_SLOT + 4 * i, stub + 4 * i).unwrap();
        }
        assert_eq!(m.component_exports(stub + 8), Some((stub + 16, stub + 12)));
        m.mem
            .write_u32(API_SLOT + plat::host::CONFIGURE, stub + 20)
            .unwrap();
        assert!(m.component_exports(stub + 8).is_none());
    }

    #[test]
    fn component_mips_resource_path_reads_o32_arguments() {
        let mut m = test_machine();
        m.mips = Some(crate::mips16::Mips16::default());
        let args = INIT_CTX;
        m.mem.write_u32(args, args + 32).unwrap();
        m.mem.write_u32(args + 4, 8).unwrap();
        m.mem.write(args + 8, &1.5f64.to_le_bytes()).unwrap();
        m.mem.write(args + 32, b"sample\0").unwrap();
        m.mem.write(args + 64, b"%s-%d.dat %f\0").unwrap();
        m.set_reg(0, args + 128);
        m.set_reg(1, args + 64);
        m.set_reg(2, args);
        m.root_service(root::SPRINTF);
        assert_eq!(
            m.mem.read_cstr(args + 128, 64).unwrap(),
            "sample-8.dat 1.500000"
        );
    }

    pub(super) fn test_machine() -> ZmaeeMachine {
        let mut header = vec![0; HEADER_SIZE];
        header[0x17c..0x180].copy_from_slice(&240u32.to_le_bytes());
        header[0x180..0x184].copy_from_slice(&320u32.to_le_bytes());
        header[0x14..0x18].copy_from_slice(b"Test");
        let app = AppPackage::from_bytes(std::path::Path::new("test.app"), header).unwrap();
        ZmaeeMachine::new(
            app,
            BootOptions {
                save_dir: Some(std::env::temp_dir()),
                ..Default::default()
            },
        )
    }

    #[test]
    fn arm_library_initializes_a_guest_object_without_overwriting_the_caller() {
        let mut m = test_machine();
        let mut bytes = vec![0; HEADER_SIZE];
        // Register 64 bytes and three methods, then initialize the object.
        for op in [
            0xeaffffffu32,
            0xe3a02040,
            0xe5802000,
            0xe28f200c,
            0xe5812000,
            0xe5812004,
            0xe5812008,
            0xe12fff1e,
            0xe3a0202a,
            0xe5802004,
            0xe12fff1e,
        ] {
            bytes.extend(op.to_le_bytes());
        }
        bytes[12] = 44;
        assert!(AppPackage::from_bytes(std::path::Path::new("test.app"), bytes.clone()).is_err());
        let dir = std::env::temp_dir().join(format!("zmaee-arm-{}", std::process::id()));
        std::fs::create_dir(&dir).unwrap();
        std::fs::write(dir.join("test.dll"), bytes).unwrap();
        m.fs = GuestFs::new(dir.clone(), dir.clone());
        m.mem.write(INIT_CTX, b"test.dll\0").unwrap();
        m.set_reg(reg::SP, STACK_TOP - STACK_REDZONE);
        m.set_reg(1, INIT_CTX);
        m.set_reg(2, 12);
        m.set_reg(3, SIZE_SLOT);
        let obj = m.shell_service(plat::shell::LOAD_DLL).r0;
        std::fs::remove_file(dir.join("test.dll")).unwrap();
        std::fs::remove_dir(dir).unwrap();
        assert_ne!(obj, 0);
        assert_eq!(m.mem.read_u32(SIZE_SLOT), Ok(obj));
        assert_eq!(m.mem.read_u32(obj + 4), Ok(42));
        assert_eq!(m.get_reg(1), INIT_CTX);
        assert_eq!(m.get_reg(reg::SP), STACK_TOP - STACK_REDZONE);
        assert_eq!(m.shell_service(plat::shell::LOAD_DLL).r0, obj);
        assert_eq!(m.bad_calls, 0);
    }

    #[test]
    fn directory_iterator_reports_each_name_once_and_terminates() {
        use plat::filemgr::*;
        let mut m = test_machine();
        let dir = std::env::temp_dir().join(format!("zmaee-iter-{}", std::process::id()));
        std::fs::create_dir(&dir).unwrap();
        std::fs::create_dir(dir.join("items")).unwrap();
        std::fs::write(dir.join("items/one"), b"abc").unwrap();
        m.fs = GuestFs::new(dir.clone(), dir.clone());
        m.mem.write(INIT_CTX, b"items\0").unwrap();
        m.set_reg(1, INIT_CTX);
        let opened = m.filemgr_service(ENUM_INIT).r0;
        m.set_reg(1, HEAP_BASE);
        let first = m.filemgr_service(ENUM_NEXT).r0;
        let end = m.filemgr_service(ENUM_NEXT).r0;
        m.set_reg(1, INIT_CTX);
        m.filemgr_service(ENUM_INIT);
        m.filemgr_service(ENUM_CLOSE);
        std::fs::remove_file(dir.join("items/one")).unwrap();
        std::fs::remove_dir(dir.join("items")).unwrap();
        std::fs::remove_dir(dir).unwrap();
        assert_eq!((opened, first, end), (0, 0, u32::MAX));
        assert_eq!(m.mem.read_u32(HEAP_BASE + SIZE_LOW), Ok(3));
        assert_eq!(m.cstr_bytes(HEAP_BASE + NAME), b"one");
        assert!(m.directory_entries.is_empty());
        assert_eq!(m.filemgr_service(ENUM_INIT).r0, u32::MAX);
        assert!(m.fs.directory("../items").is_none());
    }

    #[test]
    fn bounded_append_builds_a_path_without_overwriting_the_next_field() {
        let mut m = test_machine();
        m.mem.write(HEAP_BASE, b"dir/\0....!").unwrap();
        m.mem.write(HEAP_BASE + 32, b"file.dat\0").unwrap();
        m.set_reg(0, HEAP_BASE);
        m.set_reg(1, HEAP_BASE + 32);
        m.set_reg(2, 4);
        assert_eq!(m.root_service(root::STRNCAT).r0, HEAP_BASE);
        assert_eq!(m.mem.read_bytes(HEAP_BASE, 10).unwrap(), b"dir/file\0!");
    }

    #[test]
    fn archive_interface_has_a_live_vtable_and_reports_unsupported_operations() {
        let mut m = test_machine();
        m.set_reg(1, 0x0100_000f);
        m.set_reg(2, SIZE_SLOT);
        assert_eq!(m.shell_service(plat::shell::CREATE_INSTANCE).r0, 0);
        let obj = m.mem.read_u32(SIZE_SLOT).unwrap();
        assert_eq!(m.mem.read_u32(obj), Ok(ZIP_VT_ADDR));
        let release = ZIP_VT_ADDR + plat::zip::RELEASE;
        assert_eq!(m.mem.read_u32(release), Ok(plat::trap(release)));
        m.set_reg(0, obj);
        assert_eq!(m.service(release).r0, 0);
        assert!(m.unknown_slots.is_empty());
        assert_eq!(m.service(ZIP_VT_ADDR + 8).r0, u32::MAX);
        assert_eq!(m.unknown_slots, [(ZIP_VT_ADDR + 8, 1)]);
    }

    #[test]
    fn indexed_blit_applies_transparency_to_indices_before_palette_lookup() {
        let mut m = test_machine();
        let info = HEAP_BASE;
        let palette = info + 32;
        let pixels = palette + 4;
        for (i, value) in [2, 1, 0, 1, 1, palette, 4, pixels].into_iter().enumerate() {
            m.mem.write_u32(info + i as u32 * 4, value).unwrap();
        }
        // Both entries map to red, but only index 1 is transparent.
        m.mem.write_u32(palette, 0xf800_f800).unwrap();
        m.mem.write(pixels, &[0, 1]).unwrap();
        let dest = m.gfx.read_layer(&m.mem, 0).unwrap().buf;
        let sp = STACK_TOP - STACK_REDZONE;
        m.set_reg(reg::SP, sp);
        m.set_reg(3, info);
        for (mask, expected) in [(1, 0x001f_f800), (0, 0xf800_f800)] {
            m.mem.write_u32(dest, 0x001f_001f).unwrap();
            m.mem.write_u32(sp + 8, mask).unwrap();
            assert_eq!(m.display_service(plat::display::BITBLT).r0, 1);
            assert_eq!(m.mem.read_u32(dest), Ok(expected));
        }
    }

    #[test]
    fn bitblt_rotates_a_cropped_rgb565_descriptor_in_both_directions() {
        let mut m = test_machine();
        let info = HEAP_BASE;
        let pixels = info + 64;
        let rect = info + 96;
        let sp = STACK_TOP - STACK_REDZONE;
        m.set_reg(reg::SP, sp);
        for (i, v) in [3, 1, 1, u32::MAX, 0, 0, 0, pixels].into_iter().enumerate() {
            m.mem.write_u32(info + i as u32 * 4, v).unwrap();
        }
        for (i, v) in [0x001f, 0xf800, 0x07e0].into_iter().enumerate() {
            m.mem.write_u16(pixels + i as u32 * 2, v).unwrap();
        }
        for (i, v) in [1, 0, 2, 1].into_iter().enumerate() {
            m.mem.write_u32(rect + i as u32 * 4, v).unwrap();
        }
        m.mem.write_u32(sp, rect).unwrap();
        m.set_reg(3, info);
        let dest = m.gfx.read_layer(&m.mem, 0).unwrap().buf;
        for (mode, top, bottom) in [(5, 0xf800, 0x07e0), (7, 0x07e0, 0xf800)] {
            m.mem.write_u32(sp + 4, mode).unwrap();
            assert_eq!(m.display_service(plat::display::BITBLT).r0, 1);
            assert_eq!(m.mem.read_u16(dest), Ok(top));
            assert_eq!(m.mem.read_u16(dest + 240 * 2), Ok(bottom));
        }
    }

    #[test]
    fn flatten_composes_positioned_layers_in_order_without_presenting() {
        let mut m = test_machine();
        let rect = HEAP_BASE;
        let ids = HEAP_BASE + 16;
        m.mem.write_u32(rect + 8, 2).unwrap();
        m.mem.write_u32(rect + 12, 1).unwrap();
        for (id, fmt) in [(1, 1), (2, 3)] {
            assert_eq!(m.gfx.create_layer(&mut m.mem, id, rect, fmt), 0);
            m.mem.write_u32(ids + 4 * (id - 1), id).unwrap();
            m.set_reg(1, id);
            m.set_reg(2, 2);
            m.set_reg(3, 1);
            assert_eq!(m.display_service(plat::display::SET_LAYER_POSITION).r0, 0);
        }
        let first = m.gfx.read_layer(&m.mem, 1).unwrap().buf;
        let second = m.gfx.read_layer(&m.mem, 2).unwrap().buf;
        m.mem.write_u32(first, 0xf800_f800).unwrap();
        m.mem.write_u32(second, 0xff00_ff00).unwrap();
        m.mem.write_u32(second + 4, 0x0000_00ff).unwrap();
        let previous = m.framebuffer()[242];
        m.set_reg(1, 2);
        m.set_reg(2, ids);
        m.set_reg(3, 0);
        assert_eq!(m.display_service(plat::display::FLATTEN).r0, 0);
        assert_eq!(m.framebuffer()[242], previous);
        m.gfx.update(&m.mem, (0, 0, 4, 2), &[0]);
        assert_eq!(&m.framebuffer()[242..244], &[0x07e0, 0xf800]);
    }

    #[test]
    fn layer_key_survives_reallocation_and_clip_is_local_to_each_layer() {
        let mut m = test_machine();
        let rect = HEAP_BASE;
        m.mem.write_u32(rect + 8, 2).unwrap();
        m.mem.write_u32(rect + 12, 1).unwrap();
        assert_eq!(m.gfx.create_layer(&mut m.mem, 1, rect, 1), 0);
        m.set_reg(1, 1);
        m.display_service(plat::display::SET_ACTIVE_LAYER);
        m.set_reg(2, 0xffff00ff);
        m.display_service(plat::display::SET_TRANS_COLOR);
        m.set_reg(1, 0);
        m.set_reg(2, 0);
        m.set_reg(3, 1);
        m.set_reg(reg::SP, STACK_TOP - STACK_REDZONE);
        m.mem.write_u32(STACK_TOP - STACK_REDZONE, 1).unwrap();
        m.display_service(plat::display::SET_CLIP_RECT);
        m.display_service(plat::display::FREE_ALL_LAYER);
        m.gfx.fill_rect(&mut m.mem, 0, 0, 2, 1, 0x0000ff);
        assert_eq!(m.gfx.create_layer(&mut m.mem, 1, rect, 1), 0);
        let buf = m.gfx.read_layer(&m.mem, 1).unwrap().buf;
        m.mem.write_u32(buf, 0xf81f_07e0).unwrap();
        m.gfx.update(&m.mem, (0, 0, 2, 1), &[0, 1]);
        assert_eq!(&m.framebuffer()[..2], &[0x07e0, 0x001f]);
    }

    #[test]
    fn bitmap_decode_writes_only_the_output_pointer() {
        let mut m = test_machine();
        let img = m.images.create_image(&mut m.mem);
        m.images.set_image_decoded(
            &mut m.mem,
            img,
            crate::image::DecodedImage {
                w: 1,
                h: 1,
                fmt: 3,
                rgba: vec![255; 4],
                img_type: 1,
                trans: 0,
            },
            "test",
        );
        m.mem.write_u32(HEAP_BASE + 4, img).unwrap();
        assert_eq!(m.images.decode_to_bitmap(&mut m.mem, img, HEAP_BASE), 0);
        assert_ne!(m.mem.read_u32(HEAP_BASE), Ok(0));
        assert_eq!(m.mem.read_u32(HEAP_BASE + 4), Ok(img));
    }

    #[test]
    fn callback_state_is_isolated_from_display_services() {
        let mut m = test_machine();
        m.mem.write_u32(DISPLAY_OBJ, DISPLAY_VT_ADDR).unwrap();
        m.mem.zero(CBK_OBJ + 0x400, 0x400);
        assert_eq!(m.mem.read_u32(DISPLAY_OBJ), Ok(DISPLAY_VT_ADDR));
    }

    #[test]
    fn library_timer_passes_user_data_exactly_once() {
        let mut m = test_machine();
        let entry = HEAP_BASE + 0x100;
        m.global_libraries.insert(
            "test".into(),
            GuestLibrary {
                table_size: 12,
                object: HEAP_BASE + 64,
                code: entry..entry + 8,
            },
        );
        m.mem.write_u32(entry, 0xe5811000).unwrap(); // str r1, [r1]
        m.mem.write_u32(entry + 4, 0xe12fff1e).unwrap();
        m.start_rpt_timer(5, entry, HEAP_BASE);
        m.tick_ms = 5;
        m.dispatch_timers();
        assert_eq!(m.mem.read_u32(HEAP_BASE), Ok(HEAP_BASE));
        assert!(!m.rpt_timers[0].used);
        assert_eq!(m.bad_calls, 0);
    }

    #[test]
    fn resource_names_keep_leading_hex_zeroes() {
        let m = test_machine();
        assert_eq!(m.format("%08x/%08X", |_| Some(0xabc)), "00000abc/00000ABC");
    }

    #[test]
    fn numeric_prefix_ends_at_the_field_separator() {
        let mut m = test_machine();
        for (src, base, value, used) in [
            ("3,", 10, 3, 1),
            (" -0x1a,", 0, (-26i32) as u32, 6),
            ("xyz", 10, 0, 0),
        ] {
            m.mem
                .write(HEAP_BASE, format!("{src}\0").as_bytes())
                .unwrap();
            m.set_reg(0, HEAP_BASE);
            m.set_reg(1, SIZE_SLOT);
            m.set_reg(2, base);
            assert_eq!(m.root_service(root::STR_TO_NUM).r0, value);
            assert_eq!(m.mem.read_u32(SIZE_SLOT), Ok(HEAP_BASE + used));
        }
    }

    #[test]
    fn byte_search_and_bounded_copy_preserve_field_boundaries() {
        let mut m = test_machine();
        let dest = HEAP_BASE + 64;
        m.mem.write(HEAP_BASE, b"123,4\0").unwrap();
        m.set_reg(0, HEAP_BASE);
        m.set_reg(1, b',' as u32);
        assert_eq!(m.root_service(root::FIND_CHAR).r0, HEAP_BASE + 3);
        m.mem.write(dest, b"####").unwrap();
        m.set_reg(0, dest);
        m.set_reg(1, HEAP_BASE);
        m.set_reg(2, 3);
        assert_eq!(m.root_service(root::STRNCPY).r0, dest);
        assert_eq!(m.cstr_bytes(dest), b"123#");
    }

    #[test]
    fn prefix_comparison_distinguishes_two_resource_types() {
        let mut m = test_machine();
        m.mem.write(HEAP_BASE, b"abc_1\0").unwrap();
        m.mem.write(HEAP_BASE + 64, b"abd_2\0").unwrap();
        m.set_reg(0, HEAP_BASE);
        m.set_reg(1, HEAP_BASE + 64);
        m.set_reg(2, 2);
        assert_eq!(m.root_service(root::STRNCMP).r0, 0);
        m.set_reg(2, 3);
        assert_eq!(m.root_service(root::STRNCMP).r0, u32::MAX);
    }

    #[test]
    fn single_character_delimiter_is_not_a_header_pointer() {
        let mut m = test_machine();
        m.mem.write(HEAP_BASE, b"ab{c\0").unwrap();
        m.mem.write(HEAP_BASE + 64, b"{\0").unwrap();
        m.mem.write(0x7b, b"q\0").unwrap();
        m.set_reg(0, HEAP_BASE);
        m.set_reg(1, HEAP_BASE + 64);
        assert_eq!(m.root_service(root::STRSTR).r0, HEAP_BASE + 2);
    }

    #[test]
    fn root_conversion_lookup_returns_the_match_inside_the_original_string() {
        let mut machine = test_machine();
        let spec = HEAP_BASE;
        let charset = HEAP_BASE + 0x100;
        machine.mem.write(spec, b"04x!").unwrap();
        machine.mem.write(charset, b"dsx").unwrap();
        machine.set_reg(0, spec);
        machine.set_reg(1, charset);
        assert_eq!(machine.root_service(root::STRPBRK).r0, spec + 2);
        machine.set_reg(0, spec + 3);
        assert_eq!(machine.root_service(root::STRPBRK).r0, 0);
    }

    #[test]
    fn root_sprintf_builds_paths_from_guest_argument_records() {
        let mut machine = test_machine();
        let fmt = HEAP_BASE;
        let args = HEAP_BASE + 0x100;
        let name = HEAP_BASE + 0x200;
        let out = HEAP_BASE + 0x300;
        machine.mem.write(fmt, b"res\\%s-%u").unwrap();
        machine.mem.write(name, b"button").unwrap();
        for (offset, value) in [
            (0, 2),
            (4, name),
            (8, 0xdead_beef),
            (12, 7),
            (16, 0xdead_beef),
        ] {
            machine.mem.write_u32(args + offset, value).unwrap();
        }
        machine.set_reg(0, out);
        machine.set_reg(1, fmt);
        machine.set_reg(2, args);
        let written = machine.root_service(root::SPRINTF).r0;
        assert_eq!(machine.mem.read_cstr(out, 64).unwrap(), "res\\button-7");
        assert_eq!(written, 12);
    }

    #[test]
    fn unimplemented_root_calls_return_to_caller_and_count_hits() {
        let mut machine = test_machine();
        let slot = ROOT_TABLE_ADDR + 4;
        let entry = machine.mem.read_u32(slot).unwrap();
        assert_eq!(entry, plat::trap(slot));
        for _ in 0..2 {
            machine.call_guest(entry, 1, 2, 3, 4, 256);
            assert_eq!(machine.cpu.pc(), STOP_ADDRESS);
            assert_eq!(machine.get_reg(0), 0);
        }
        assert_eq!(machine.unknown_slots, [(slot, 2)]);
    }

    #[test]
    fn null_callback_does_not_execute_the_package_header() {
        let mut machine = test_machine();
        machine.call_guest(0, 0, 0, 0, 0, 8);
        assert_eq!(machine.bad_calls, 1);
        assert_eq!(machine.cpu.pc(), 0);
    }

    #[test]
    fn allocator_starts_with_empty_lists_for_every_size_class() {
        let machine = test_machine();
        let allocator = machine.mem.read_u32(CBK_OBJ + 0x4c).unwrap();
        for (offset, stride) in [(4, 4), (16, 8), (28, 16), (40, 32)] {
            let bucket = allocator + offset;
            assert_eq!(machine.mem.read_u32(bucket), Ok(0));
            assert_eq!(machine.mem.read_u32(bucket + 4), Ok(0));
            assert_eq!(machine.mem.read_u32(bucket + 8), Ok(stride));
        }
    }

    #[test]
    fn callback_context_follows_the_guest_service_record() {
        let mut machine = test_machine();
        let context = HEAP_BASE + 0x100;
        for (service, offset) in [
            (0x0100_0003, 0x64),
            (0x0100_000c, 0x68),
            (0x0100_000b, 0x6c),
        ] {
            assert_eq!(machine.mem.read_u32(CBK_OBJ + 0x48), Ok(INIT_CTX));
            machine.set_reg(1, service);
            machine.set_reg(2, context + offset);
            machine.shell_service(plat::shell::CREATE_INSTANCE);
        }
        assert_eq!(machine.mem.read_u32(CBK_OBJ + 0x48), Ok(context));
    }

    #[test]
    fn font_index_and_ucs2_measurement_use_glyph_metrics() {
        let mut m = test_machine();
        let sp = STACK_TOP - 256;
        m.set_reg(reg::SP, sp);
        m.set_reg(1, 1);
        m.display_service(plat::display::SELECT_FONT);
        assert_eq!(m.display_service(plat::display::GET_FONT_HEIGHT).r0, 16);
        m.mem.write(HEAP_BASE, b"A\0\x2d\x4e\0\0X\0").unwrap();
        m.set_reg(1, HEAP_BASE);
        m.set_reg(2, 4);
        m.set_reg(3, HEAP_BASE + 16);
        m.mem.write_u32(sp, HEAP_BASE + 20).unwrap();
        assert_eq!(m.display_service(plat::display::MEASURE_STRING).r0, 0);
        assert_eq!(m.mem.read_u32(HEAP_BASE + 16).unwrap(), 24);
        assert_eq!(m.mem.read_u32(HEAP_BASE + 20).unwrap(), 16);
    }

    #[test]
    fn line_uses_register_endpoint_and_stack_colour() {
        let mut m = test_machine();
        let sp = STACK_TOP - 256;
        m.set_reg(reg::SP, sp);
        m.mem.write_u32(HEAP_BASE + 8, 16).unwrap();
        m.mem.write_u32(HEAP_BASE + 12, 16).unwrap();
        assert_eq!(m.gfx.create_layer(&mut m.mem, 1, HEAP_BASE, 1), 0);
        m.mem.write_u32(DISPLAY_OBJ + 8, 1).unwrap();
        m.set_reg(1, 0);
        m.set_reg(2, 1);
        m.set_reg(3, 6);
        m.mem.write_u32(sp, 1).unwrap();
        m.mem.write_u32(sp + 4, 0xff).unwrap();
        m.display_service(plat::display::DRAW_LINE);
        let layer = m.gfx.read_layer(&m.mem, 1).unwrap();
        assert_eq!(m.mem.read_u16(layer.buf + 44).unwrap(), 31);
    }

    #[test]
    fn cbk_writes_only_to_overlay_and_reopens_updated_file() {
        let base = std::env::temp_dir().join(format!("zmaee-fs-{}", std::process::id()));
        let dir = base.join("app");
        let save = base.join("save");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("file.dat"), b"old").unwrap();
        let mut m = test_machine();
        m.fs = GuestFs::new(dir.clone(), save.clone());
        m.mem.write(HEAP_BASE, b"file.dat\0").unwrap();
        m.set_reg(1, HEAP_BASE);
        let obj = m.cbk_trap(crate::cbk::trap::OPEN).r0;
        m.mem.write(HEAP_BASE + 32, b"new").unwrap();
        m.cbk.write(&m.mem, obj, HEAP_BASE + 32, 3);
        m.cbk.release(obj);
        let resource = std::fs::read(dir.join("file.dat")).unwrap();
        let updated = m.fs.resolve("file.dat", false).unwrap();
        let data = std::fs::read(&updated).unwrap();
        std::fs::remove_dir_all(&base).unwrap();
        assert_eq!(resource, b"old");
        assert_eq!(updated, save.join("file.dat"));
        assert_eq!(data, b"new");
    }

    #[test]
    fn save_paths_are_relative_and_accept_bare_names() {
        let mut m = test_machine();
        m.mem.write(HEAP_BASE, b"settings\0").unwrap();
        assert_eq!(m.read_path(HEAP_BASE), "settings");
        assert!(m.fs.resolve("../escape", true).is_none());
        assert!(m.fs.resolve("D:escape", true).is_none());
        assert!(!m.fs.make_dir(".."));
    }

    #[test]
    fn current_applet_returns_the_live_instance_with_guest_owned_fields() {
        let mut m = test_machine();
        m.instance = HEAP_BASE + 0x100;
        for context in [DISPLAY_OBJ, G_SHELL_ADDR, G_FILEMGR_ADDR, HEAP_BASE + 64] {
            m.mem
                .write_u32(m.instance + callback::CONTEXT, context)
                .unwrap();
            let current = m.root_service(root::CREATE_CBK).r0;
            assert_eq!(current, m.instance);
            assert_eq!(m.mem.read_u32(current + callback::CONTEXT), Ok(context));
        }
    }

    #[test]
    fn update_ex_excludes_scratch_layers_and_preserves_other_pixels() {
        let mut m = test_machine();
        let rect = HEAP_BASE;
        m.mem.write_u32(rect + 8, 2).unwrap();
        m.mem.write_u32(rect + 12, 1).unwrap();
        assert_eq!(m.gfx.create_layer(&mut m.mem, 3, rect, 1), 0);
        m.gfx.composite(&m.mem);
        let buf = m.gfx.read_layer(&m.mem, 0).unwrap().buf;
        m.mem.write_u32(buf, 0x12345678).unwrap();
        m.mem.write_u32(rect + 8, 1).unwrap();
        m.set_reg(1, rect);
        m.set_reg(2, 1);
        m.set_reg(3, rect + 16);
        m.display_service(plat::display::UPDATE_EX);
        m.gfx.composite(&m.mem);
        assert_eq!(m.framebuffer()[0], 0x5678);
        assert_eq!(m.framebuffer()[1], 0);
        m.set_reg(2, 5);
        assert_eq!(
            m.display_service(plat::display::UPDATE_EX).r0,
            (-4i32) as u32
        );
    }

    #[test]
    fn timer_with_callback_in_second_argument_fires_once() {
        let mut m = test_machine();
        let entry = APPLET_ENTRY_OFF;
        m.app.payload.resize(16, 0);
        // Increment a word following the code, then return.
        for (index, op) in [0xe59f1008, 0xe2811001, 0xe58f1000, 0xe12fff1e]
            .into_iter()
            .enumerate()
        {
            m.mem.write_u32(entry + index as u32 * 4, op).unwrap();
        }
        m.start_rpt_timer(50, entry, 0);
        m.tick_ms = 50;
        m.dispatch_timers();
        assert_eq!(m.mem.read_u32(entry + 16), Ok(1));
        m.tick_ms = 100;
        m.dispatch_timers();
        assert_eq!(m.mem.read_u32(entry + 16), Ok(1));
    }

    #[test]
    fn failed_callback_does_not_leak_stack_or_thumb_state_into_next_event() {
        let mut m = test_machine();
        let sp = STACK_TOP - 128;
        m.set_reg(reg::SP, sp);
        // push {lr}, bx r2 (Thumb code at entry+12).
        m.mem.write_u32(APPLET_ENTRY_OFF, 0xe52de004).unwrap();
        m.mem.write_u32(APPLET_ENTRY_OFF + 4, 0xe12fff12).unwrap();
        m.mem.write_u16(APPLET_ENTRY_OFF + 12, 0xe7fe).unwrap();
        m.call_guest(APPLET_ENTRY_OFF, 0, 0, APPLET_ENTRY_OFF + 13, 0, 10);
        assert_eq!(m.bad_calls, 1);
        assert_eq!(m.get_reg(reg::SP), sp);
        assert!(!m.cpu.thumb_mode());
        m.mem.write_u32(APPLET_ENTRY_OFF, 0xe12fff1e).unwrap();
        m.call_guest(APPLET_ENTRY_OFF, 0, 0, 0, 0, 5);
        assert_eq!(m.bad_calls, 1);
    }

    #[test]
    fn callback_can_enter_thumb_code_and_return_to_arm_host() {
        let mut m = test_machine();
        m.mem.write_u16(APPLET_ENTRY_OFF, 0x202a).unwrap();
        m.mem.write_u16(APPLET_ENTRY_OFF + 2, 0x4770).unwrap();
        m.call_guest(APPLET_ENTRY_OFF + 1, 0, 0, 0, 0, 5);
        assert_eq!(m.bad_calls, 0);
        assert_eq!(m.get_reg(0), 42);
    }

    #[test]
    fn pointer_reports_edges_and_releases_at_last_screen_position() {
        let mut m = test_machine();
        m.update_pointer(Some((10, 20)));
        m.update_pointer(Some((10, 20)));
        m.update_pointer(Some((240, 320)));
        m.update_pointer(None);
        m.update_pointer(None);
        assert_eq!(
            m.pending.iter().copied().collect::<Vec<_>>(),
            vec![
                InputEvent::TouchDown(10, 20),
                InputEvent::TouchMove(239, 319),
                InputEvent::TouchUp(239, 319)
            ]
        );
    }

    #[test]
    fn inline_line_break_controls_have_no_glyph_or_advance() {
        let mut m = test_machine();
        let addr = HEAP_BASE;
        m.mem.write(addr, b"A\0\r\0\n\0B\0").unwrap();
        m.set_reg(1, addr);
        m.set_reg(2, 4);
        m.set_reg(3, addr + 16);
        m.set_reg(reg::SP, STACK_TOP - 16);
        m.display_service(plat::display::MEASURE_STRING);
        assert_eq!(m.mem.read_u32(addr + 16), Ok(16));
        let line = m.read_text(addr + 2, 2);
        m.gfx.draw_text(&mut m.mem, (0, 0, 32, 16), &line, 0, 0);
        m.gfx.composite(&m.mem);
        assert!(m.framebuffer().iter().all(|&pixel| pixel == 0xffff));
    }

    #[test]
    fn opening_a_save_keeps_the_archive_and_its_position_alive() {
        let mut m = test_machine();
        let base = std::env::temp_dir().join(format!("zmaee-handle-{}", std::process::id()));
        std::fs::create_dir_all(&base).unwrap();
        std::fs::write(base.join("archive.dat"), b"ABCDE").unwrap();
        m.fs = GuestFs::new(base.clone(), base.join("save"));
        m.mem.write(HEAP_BASE, b"archive.dat\0").unwrap();
        m.mem.write(HEAP_BASE + 32, b"slot.bin\0").unwrap();
        m.set_reg(1, HEAP_BASE);
        m.set_reg(2, 1);
        m.set_reg(3, HEAP_BASE + 128);
        m.mem.write_u32(HEAP_BASE + 128, 0xabcdef).unwrap();
        let archive = m.filemgr_service(plat::filemgr::OPEN_FILE).r0;
        m.set_reg(0, archive);
        m.set_reg(1, HEAP_BASE + 64);
        m.set_reg(2, 2);
        assert_eq!(m.file_service(plat::file::READ).r0, 2);
        m.set_reg(1, HEAP_BASE + 32);
        m.set_reg(2, 1);
        let missing = m.filemgr_service(plat::filemgr::OPEN_FILE).r0;
        m.set_reg(2, 12);
        let save = m.filemgr_service(plat::filemgr::OPEN_FILE).r0;
        m.set_reg(0, save);
        m.set_reg(1, HEAP_BASE + 64);
        m.set_reg(2, 2);
        m.file_service(plat::file::WRITE);
        m.file_service(plat::file::RELEASE);
        m.set_reg(0, archive);
        let pos = m.file_service(plat::file::TELL).r0;
        let count = m.file_service(plat::file::READ).r0;
        m.file_service(plat::file::RELEASE);
        let bytes = std::fs::read(base.join("save/slot.bin")).unwrap();
        std::fs::remove_dir_all(&base).unwrap();
        assert_eq!(missing, 0);
        assert_ne!(archive, save);
        assert_eq!(m.mem.read_u32(save), Ok(FILE_VT_ADDR));
        assert_eq!(m.mem.read_u32(HEAP_BASE + 128), Ok(0xabcdef));
        assert_eq!(pos, 2);
        assert_eq!(count, 2);
        assert_eq!(bytes, b"AB");
        assert_eq!(m.mem.read_bytes(HEAP_BASE + 64, 2).unwrap(), b"CD");
    }

    #[test]
    fn conversions_reserve_space_for_terminators_and_respect_source_lengths() {
        let mut m = test_machine();
        let src = HEAP_BASE;
        let dst = src + 64;
        m.mem.write(src, b"ABCD\0").unwrap();
        m.mem.write(dst, &[0xff; 12]).unwrap();
        m.set_reg(0, src);
        m.set_reg(1, 3);
        m.set_reg(2, dst);
        m.set_reg(3, 2);
        assert_eq!(m.root_service(root::UTF8_TO_UCS2).r0, 1);
        assert_eq!(m.mem.read_bytes(dst, 6).unwrap(), b"A\0\0\0\xff\xff");
        m.set_reg(1, 2);
        m.set_reg(3, 6);
        assert_eq!(m.root_service(root::UTF8_TO_UCS2).r0, 2);
        m.set_reg(1, u32::MAX);
        assert_eq!(m.root_service(root::UTF8_TO_UCS2).r0, 4);
        m.set_reg(3, 0);
        assert_eq!(m.root_service(root::UTF8_TO_UCS2).r0, 0);
        assert_eq!(m.mem.read_u16(dst), Ok(65));
    }

    #[test]
    fn conversions_never_emit_partial_utf8_or_overwrite_the_next_field() {
        let mut m = test_machine();
        let src = HEAP_BASE;
        let dst = src + 64;
        m.mem.write(src, b"A\0\x2d\x4e\0\0").unwrap();
        m.mem.write(dst, &[0xff; 8]).unwrap();
        m.set_reg(0, src);
        m.set_reg(1, 2);
        m.set_reg(2, dst);
        m.set_reg(3, 4);
        assert_eq!(m.root_service(root::UCS2_TO_UTF8).r0, 1);
        assert_eq!(m.mem.read_bytes(dst, 5).unwrap(), b"A\0\xff\xff\xff");
        m.set_reg(3, 5);
        assert_eq!(m.root_service(root::UCS2_TO_UTF8).r0, 4);
        assert_eq!(m.mem.read_bytes(dst, 6).unwrap(), b"A\xe4\xb8\xad\0\xff");
    }

    #[test]
    fn input_handler_can_finish_a_long_resource_decode() {
        let mut m = test_machine();
        m.booted = true;
        m.stage = 2;
        m.handler = APPLET_ENTRY_OFF;
        // A finite countdown models a CPU-bound decoder in the key callback.
        for (i, op) in [0xe3a00602, 0xe2500001, 0x1afffffd, 0xe12fff1e]
            .into_iter()
            .enumerate()
        {
            m.mem.write_u32(m.handler + i as u32 * 4, op).unwrap();
        }
        m.queue_input(InputEvent::KeyUp(25));
        m.run_frame(50);
        assert_eq!(m.bad_calls, 0);
    }

    #[test]
    fn root_move_preserves_source_bytes_across_overlap() {
        let mut m = test_machine();
        let base = HEAP_BASE;
        m.mem.write(base, b"abcdef").unwrap();
        m.set_reg(0, base + 1);
        m.set_reg(1, base);
        m.set_reg(2, 4);
        assert_eq!(m.root_service(root::MEMMOVE).r0, base + 1);
        assert_eq!(m.mem.read_bytes(base, 6).unwrap(), b"aabcdf");
        m.set_reg(0, base);
        m.set_reg(1, base + 1);
        assert_eq!(m.root_service(root::MEMMOVE).r0, base);
        assert_eq!(m.mem.read_bytes(base, 6).unwrap(), b"abcddf");
    }

    #[test]
    fn shell_timer_can_complete_a_large_archive_scan() {
        let mut m = test_machine();
        let cb = APPLET_ENTRY_OFF;
        // Count 2^20 service calls, then return through the saved LR.
        let code = [
            0xe1a0600e,
            0xe3a04940,
            0xe59f500c,
            0xe12fff35,
            0xe2544001,
            0x1afffffc,
            0xe12fff16,
            plat::trap(ROOT_TABLE_ADDR + root::RAND),
        ];
        for (i, op) in code.into_iter().enumerate() {
            m.mem.write_u32(cb + i as u32 * 4, op).unwrap();
        }
        m.set_shell_timer(0, cb, 0, 0);
        m.dispatch_timers();
        assert_eq!(m.bad_calls, 0);
        assert_eq!(
            m.slot_counts.get(&(ROOT_TABLE_ADDR + root::RAND)),
            Some(&(1 << 20))
        );
    }

    #[test]
    fn unavailable_classes_return_an_error_and_clear_the_output_pointer() {
        let mut m = test_machine();
        for class in [0x0100_0013, 0x0100_0016] {
            m.mem.write_u32(HEAP_BASE, 0x1234).unwrap();
            m.set_reg(1, class);
            m.set_reg(2, HEAP_BASE);
            assert_eq!(
                m.shell_service(plat::shell::CREATE_INSTANCE).r0,
                0xffff_fffd
            );
            assert_eq!(m.mem.read_u32(HEAP_BASE), Ok(0));
        }
    }

    #[test]
    fn extended_library_load_returns_a_dispatchable_guest_interface() {
        let mut m = test_machine();
        let out = HEAP_BASE + 64;
        m.mem.write(HEAP_BASE, b"zmsys001.dll\0").unwrap();
        m.set_reg(1, HEAP_BASE);
        m.set_reg(2, 0x18);
        m.set_reg(3, out);
        let handle = m.shell_service(plat::shell::LOAD_LIBRARY_EXT).r0;
        assert_ne!(handle, 0);
        let object = m.mem.read_u32(out).unwrap();
        assert_ne!(object, 0);
        assert_eq!(m.mem.read_u32(object), Ok(DLL_OBJ_VT_ADDR));
        let slot = DLL_OBJ_VT_ADDR + plat::extension::EVENT;
        assert_eq!(m.mem.read_u32(slot), Ok(plat::trap(slot)));
        m.service(slot);
        assert_eq!(m.unknown_slots, [(slot, 1)]);
        m.mem.write(HEAP_BASE, b"unknown.dll\0").unwrap();
        assert_eq!(m.shell_service(plat::shell::LOAD_LIBRARY_EXT).r0, 0);
        assert_eq!(m.mem.read_u32(out), Ok(0));
    }
}
