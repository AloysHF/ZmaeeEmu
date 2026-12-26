//! Platform service addresses and slot tables.
//!
//! The applet never talks to the host directly: every service is a fixed
//! guest address. Root API calls go through the root table at
//! [`ROOT_TABLE_ADDR`]; each entry points into the trampoline window, which
//! the machine intercepts. Service objects carry a vtable of trampoline
//! pointers built the same way.

use crate::consts::*;

/// A slot address inside the shim translates linearly into the trampoline
/// window, so a trap's PC identifies its slot.
pub const fn trap(slot: u32) -> u32 {
    TRAMP_BASE + (slot - SHIM_BASE)
}

/// Whether an address is inside the trampoline window.
pub fn is_trap(pc: u32) -> bool {
    (TRAMP_BASE..TRAMP_BASE + TRAMP_SIZE).contains(&pc)
}

/// The slot address a trampoline PC corresponds to.
pub fn trap_slot(pc: u32) -> u32 {
    SHIM_BASE + (pc - TRAMP_BASE)
}

/// Compiler helper imports outside the ordinary root slot numbering.
pub(crate) const MIPS_MEMSET: u32 = 0x416;
pub(crate) const MIPS_MEMCPY: u32 = 0x417;
pub(crate) const MIPS_IMPORT: u32 = 0xf000_0000;
pub const ROOT_TABLE_SIZE: u32 = 0x2000;

/// Five-method component and the two callback tables provided by its host.
pub(crate) mod host {
    use super::SHIM_BASE;
    pub const DISPATCH: u32 = 12;
    pub const CONFIGURE: u32 = 16;
    pub const EXPORT_SIZE: u32 = 20;
    pub const CALLBACK_SIZE: u32 = 100;
    pub const BASE: u32 = SHIM_BASE + 0x3000;
    pub const UI: u32 = BASE;
    pub const DISPLAY: u32 = BASE + 4;
    pub const TEXT: u32 = BASE + 0x40;
    pub const ROW: u32 = BASE + 0x60;
    pub const UI_TABLE: u32 = BASE + 0x400;
    pub const END: u32 = UI_TABLE + 0x400;
    pub const APPEND: u32 = UI_TABLE + 0x20;
    pub const FIND: u32 = UI_TABLE + 0x8c;
    pub const GET_CONTEXT: u32 = UI_TABLE + 0xd8;
    pub const SET_CONTEXT: u32 = UI_TABLE + 0xdc;
    pub const WINDOW: u32 = UI_TABLE + 0xfc;
    pub const INPUT: u32 = UI_TABLE + 0x118;
    pub const HEADER: u32 = BASE + 0x14;
    pub const KEY_DOWN: u32 = 10;
    pub const KEY_UP: u32 = 11;
    pub const CURRENT: u32 = UI_TABLE + 0xec;
    pub const LOOKUP: u32 = UI_TABLE + 0x134;

    pub const ROW_SIZE: u32 = 0x38;
    pub const FOCUS: u32 = 2;
    pub const CUSTOM_DRAW: u32 = 0x80;
    pub const WIDGET_SIZE: u32 = 0x80;
    pub const FLAGS: u32 = 4;
    pub const KIND: u32 = 8;
    pub const NAME: u32 = 12;
    pub const LABEL: u32 = 16;
    pub const BOUNDS: u32 = 20;
    pub const PAINT: u32 = 0x20;
    pub const MEASURE: u32 = 0x24;
    pub const EVENT_DATA: u32 = 4;
    pub const CREATE: u32 = 2;
    pub const DRAW: u32 = 4;
    pub const OWNER_DRAW: u32 = 13;
}

pub mod callback {
    pub const CONTEXT: u32 = 0x48;
    pub const UI_LIBRARY: u32 = 0x5c;
    pub const ALLOCATOR: u32 = 0x4c;
    pub const INLINE_ARENA: u32 = 0x78;
    pub const FILE_MANAGER: u32 = 0x64;
    pub const MEDIA: u32 = 0x68;
    pub const SETTINGS: u32 = 0x6c;
}

pub mod root {
    pub const GET_SHELL: u32 = 0x000;
    pub const MALLOC: u32 = 0x008;
    pub const FREE: u32 = 0x00C;
    pub const ABORT: u32 = 0x014;
    pub const UTF8_TO_UCS2: u32 = 0x020;
    pub const UCS2_TO_UTF8: u32 = 0x024;
    pub const MALLOC_SCREEN: u32 = 0x030;
    pub const FREE_SCREEN: u32 = 0x034;
    pub const X3C: u32 = 0x03C;
    pub const SRAND: u32 = 0x040;
    pub const RAND: u32 = 0x044;
    pub const MEMCMP: u32 = 0x050;
    pub const MEMMOVE: u32 = 0x058;
    pub const MEMCPY: u32 = 0x05C;
    pub const MEMSET: u32 = 0x060;
    pub const X68C: u32 = 0x68C;
    pub const SPRINTF: u32 = 0x06C;
    pub const ATOF: u32 = 0x070;
    pub const STR_TO_NUM: u32 = 0x074;
    pub const STR_ASSIGN: u32 = 0x078;
    pub const FIND_CHAR: u32 = 0x07c;
    pub const STRCMP: u32 = 0x080;
    pub const STRNCMP: u32 = 0x084;
    pub const STR_CTOR: u32 = 0x088;
    pub const STRCHR: u32 = 0x090;
    pub const STRNCAT: u32 = 0x094;
    pub const STRNCPY: u32 = 0x098;
    pub const STRPBRK: u32 = 0x0A4;
    pub const STR_FIND: u32 = 0x0A8;
    pub const STRSTR: u32 = 0x0B0;
    pub const WCSLEN: u32 = 0x0D8;
    pub const SQRT: u32 = 0x104;
    pub const ATAN: u32 = 0x110;
    pub const COS: u32 = 0x114;
    pub const SIN: u32 = 0x118;
    pub const TAN: u32 = 0x11C;
    pub const X12C: u32 = 0x12C;
    pub const X130: u32 = 0x130;
    pub const X140: u32 = 0x140;
    pub const START_TIMER: u32 = 0x148;
    pub const STOP_TIMER: u32 = 0x14C;
    pub const CREATE_CBK: u32 = 0x154;
    pub const X16C: u32 = 0x16C;
    pub const ENTER_EVENT_LOOP: u32 = 0x1180;
    pub const REGISTER_EVENT_LOOP: u32 = 0x1184;
    pub const APPLET_REG_CALLBACK: u32 = 0x118C;

    pub const FORMAT_ARGS_COUNT_SIZE: u32 = 4;
    pub const FORMAT_ARG_SIZE: u32 = 8;
}

pub mod extension {
    pub const INIT: u32 = 8;
    pub const TABLE_SIZE: u32 = 0x18;
    pub const EVENT: u32 = 0x0c;
}

pub mod shell {
    pub const ADDREF: u32 = 0x00;
    pub const RELEASE: u32 = 0x04;
    pub const CREATE_INSTANCE: u32 = 0x08;
    pub const X0C: u32 = 0x0C;
    pub const GET_DEVICE_INFO: u32 = 0x10;
    pub const GET_ROOT_DIR: u32 = 0x14;
    pub const SET_WORK_DIR: u32 = 0x18;
    pub const GET_WORK_DIR: u32 = 0x1C;
    pub const CLOSE_APPLET: u32 = 0x24;
    pub const GET_APPLET: u32 = 0x30;
    pub const SET_TIMER: u32 = 0x3C;
    pub const CANCEL_TIMER: u32 = 0x40;
    pub const CANCEL_OWNER_TIMER: u32 = 0x44;
    pub const GET_TICK_COUNT: u32 = 0x48;
    pub const LOAD_DLL: u32 = 0x58;
    pub const UNLOAD_DLL: u32 = 0x5C;
    pub const IS_GLOBAL_LIBRARY_LOADED: u32 = 0x68;
    pub const LOAD_GLOBAL_LIBRARY: u32 = 0x6c;
    pub const LOAD_LIBRARY_EXT: u32 = 0x78;
    pub const GET_APP_DIR: u32 = 0x80;
}

pub mod zip {
    pub const TABLE_SIZE: u32 = 0x14;
    pub const ADDREF: u32 = 0;
    pub const RELEASE: u32 = 4;
}

pub mod layer {
    pub const CLIP_RECT: u32 = 0x14;
    pub const X: u32 = 4;
    pub const Y: u32 = 8;
    pub const KEY_ENABLED: u32 = 0x2c;
    pub const KEY_COLOR: u32 = 0x30;
}

pub mod display {
    pub const ADDREF: u32 = 0x00;
    pub const RELEASE: u32 = 0x04;
    pub const GET_MAX_LAYER_COUNT: u32 = 0x08;
    pub const CREATE_LAYER: u32 = 0x0C;
    pub const CREATE_LAYER_EXT: u32 = 0x10;
    pub const FREE_LAYER: u32 = 0x14;
    pub const FREE_ALL_LAYER: u32 = 0x18;
    pub const GET_LAYER_INFO: u32 = 0x1C;
    pub const SET_ACTIVE_LAYER: u32 = 0x20;
    pub const SET_LAYER_POSITION: u32 = 0x24;
    pub const UPDATE: u32 = 0x28;
    pub const UPDATE_EX: u32 = 0x2C;
    pub const GET_ACTIVE_LAYER: u32 = 0x30;
    pub const LOCK_SCREEN: u32 = 0x34;
    pub const UNLOCK_SCREEN: u32 = 0x38;
    pub const REGISTER_CUSTOM_FONT: u32 = 0x3C;
    pub const SELECT_FONT: u32 = 0x40;
    pub const GET_FONT_WIDTH: u32 = 0x44;
    pub const GET_FONT_HEIGHT: u32 = 0x48;
    pub const MEASURE_STRING: u32 = 0x4C;
    pub const DRAW_TEXT: u32 = 0x50;
    pub const SET_TRANS_COLOR: u32 = 0x54;
    pub const SET_OPACITY: u32 = 0x58;
    pub const SET_CLIP_RECT: u32 = 0x5C;
    pub const GET_CLIP_RECT: u32 = 0x60;
    pub const SET_PIXEL: u32 = 0x64;
    pub const DRAW_LINE: u32 = 0x68;
    pub const DRAW_RECT: u32 = 0x6C;
    pub const FILL_RECT: u32 = 0x70;
    pub const DRAW_ROUND_RECT: u32 = 0x74;
    pub const DRAW_CIRCLE: u32 = 0x78;
    pub const FILL_CIRCLE: u32 = 0x7C;
    pub const FILL_GRADIENT_RECT: u32 = 0x88;
    pub const DRAW_IMAGE: u32 = 0x90;
    pub const DRAW_BITMAP: u32 = 0x94;
    pub const DRAW_BITMAP_EX: u32 = 0x98;
    pub const DRAW_BITMAP_FRAME: u32 = 0x9C;
    pub const CREATE_BITMAP: u32 = 0xA0;
    pub const LOAD_BITMAP: u32 = 0xA4;
    pub const CREATE_IMAGE: u32 = 0xA8;
    pub const BITBLT: u32 = 0xAC;
    pub const FLATTEN: u32 = 0xb0;
    pub const STRETCH_BLT: u32 = 0xB4;
    pub const GET_DM_LAYER_HDLR: u32 = 0xC0;
    pub const RELEVANCE_LAYER: u32 = 0xC4;
    pub const REFRESH: u32 = 0xC8;
    pub const DRAW_IMAGE_EXT: u32 = 0xCC;
}

pub mod filemgr {
    pub const ADDREF: u32 = 0x00;
    pub const RELEASE: u32 = 0x04;
    pub const OPEN_FILE: u32 = 0x08;
    pub const X0C: u32 = 0x0C;
    pub const X14: u32 = 0x14;
    pub const X20: u32 = 0x20;
    pub const ENUM_INIT: u32 = 0x24;
    pub const ENUM_NEXT: u32 = 0x28;
    pub const ENUM_CLOSE: u32 = 0x2c;
    pub const INFO_SIZE: u32 = 0x4c;
    pub const SIZE_HIGH: u32 = 4;
    pub const SIZE_LOW: u32 = 8;
    pub const NAME: u32 = 12;
    pub const X30: u32 = 0x30;
    pub const X34: u32 = 0x34;
}

pub mod file {
    pub const OBJECT_STRIDE: u32 = 0x10;
    pub const CAPACITY: u32 = (crate::consts::G_NETMGR_ADDR - crate::consts::FILE1) / OBJECT_STRIDE;
    pub const ADDREF: u32 = 0x00;
    pub const RELEASE: u32 = 0x04;
    pub const READ: u32 = 0x08;
    pub const WRITE: u32 = 0x0C;
    pub const SEEK: u32 = 0x20;
    pub const TELL: u32 = 0x24;
}

/// Human-readable name for a slot address, for diagnostics.
pub fn slot_name(slot: u32) -> String {
    const ROOT: &[(u32, &str)] = &[
        (root::GET_SHELL, "root.GetShell"),
        (root::MALLOC, "root.malloc"),
        (root::FREE, "root.free"),
        (root::ABORT, "root.abort"),
        (root::UTF8_TO_UCS2, "root.utf8_to_ucs2"),
        (root::UCS2_TO_UTF8, "root.ucs2_to_utf8"),
        (root::MALLOC_SCREEN, "root.malloc_screen"),
        (root::FREE_SCREEN, "root.free_screen"),
        (root::SRAND, "root.srand"),
        (root::RAND, "root.rand"),
        (root::MEMCMP, "root.memcmp"),
        (root::MEMMOVE, "root.memmove"),
        (root::MEMCPY, "root.memcpy"),
        (root::MEMSET, "root.memset"),
        (root::SPRINTF, "root.sprintf"),
        (root::ATOF, "root.atof"),
        (root::STR_TO_NUM, "root.str_to_num"),
        (root::STR_ASSIGN, "root.str_assign"),
        (root::FIND_CHAR, "root.find_char"),
        (root::STRCMP, "root.strcmp"),
        (root::STRNCMP, "root.strncmp"),
        (root::STR_CTOR, "root.str_ctor"),
        (root::STRCHR, "root.strchr"),
        (root::STRNCAT, "root.strncat"),
        (root::STRNCPY, "root.strncpy"),
        (root::STRPBRK, "root.strpbrk"),
        (root::STR_FIND, "root.str_find"),
        (root::STRSTR, "root.strstr"),
        (root::WCSLEN, "root.wcslen"),
        (root::SQRT, "root.sqrt"),
        (root::ATAN, "root.atan"),
        (root::COS, "root.cos"),
        (root::SIN, "root.sin"),
        (root::TAN, "root.tan"),
        (root::START_TIMER, "root.start_timer"),
        (root::STOP_TIMER, "root.stop_timer"),
        (root::CREATE_CBK, "root.create_cbk"),
        (root::ENTER_EVENT_LOOP, "root.enter_event_loop"),
        (root::REGISTER_EVENT_LOOP, "root.register_event_loop"),
        (root::APPLET_REG_CALLBACK, "root.reg_callback"),
    ];
    for (base, size, prefix, names) in [
        (
            SHELL_VT_ADDR,
            0x88u32,
            "shell",
            &[
                "AddRef",
                "Release",
                "CreateInstance",
                "x0C",
                "GetDeviceInfo",
                "GetRootDir",
                "SetWorkDir",
                "GetWorkDir",
                "x20",
                "CloseApplet",
                "x28",
                "x2C",
                "GetApplet",
                "x34",
                "x38",
                "SetTimer",
                "CancelTimer",
                "CancelOwnerTimer",
                "GetTickCount",
                "x4C",
                "x50",
                "x54",
                "LoadDLL",
                "UnloadDLL",
                "x60",
                "x64",
                "IsGlobalLibraryLoaded",
                "LoadGlobalLibrary",
                "x70",
                "x74",
                "LoadLibraryExt",
                "x7C",
                "GetAppDir",
                "x84",
            ][..],
        ),
        (
            DISPLAY_VT_ADDR,
            0xE4,
            "display",
            &[
                "AddRef",
                "Release",
                "GetMaxLayerCount",
                "CreateLayer",
                "CreateLayerExt",
                "FreeLayer",
                "FreeAllLayer",
                "GetLayerInfo",
                "SetActiveLayer",
                "SetLayerPosition",
                "Update",
                "UpdateEx",
                "GetActiveLayer",
                "LockScreen",
                "UnlockScreen",
                "RegisterCustomFont",
                "SelectFont",
                "GetFontWidth",
                "GetFontHeight",
                "MeasureString",
                "DrawText",
                "SetTransColor",
                "SetOpacity",
                "SetClipRect",
                "GetClipRect",
                "SetPixel",
                "DrawLine",
                "DrawRect",
                "FillRect",
                "DrawRoundRect",
                "DrawCircle",
                "FillCircle",
                "DrawArc",
                "FillArc",
                "FillGradientRect",
                "AlphaBlendRect",
                "DrawImage",
                "DrawBitmap",
                "DrawBitmapEx",
                "DrawBitmapFrame",
                "CreateBitmap",
                "LoadBitmap",
                "CreateImage",
                "BitBlt",
                "Flatten",
                "StretchBlt",
                "DrawAntialiasingLine",
                "DrawWLine",
                "GetDMLayerHdlr",
                "RelevanceLayer",
                "Refresh",
                "DrawImageExt",
                "DrawSysWallPaper",
                "DrawBorderText",
                "PushAndSetAlphaLayer",
                "PopAndRestoreAlphaLayer",
                "RotateScreen",
            ][..],
        ),
        (
            FILEMGR_VT_ADDR,
            0x40,
            "filemgr",
            &[
                "AddRef",
                "Release",
                "OpenFile",
                "GetInfo",
                "x10",
                "mkdir",
                "x18",
                "x1C",
                "TestFile",
                "EnumInit",
                "EnumNext",
                "EnumClose",
                "StorageSupport",
                "GetFreeSize",
                "x38",
                "x3C",
            ][..],
        ),
        (
            FILE_VT_ADDR,
            0x28,
            "file",
            &[
                "AddRef", "Release", "Read", "Write", "x10", "x14", "x18", "x1C", "Seek", "Tell",
            ][..],
        ),
        (
            ZIP_VT_ADDR,
            zip::TABLE_SIZE,
            "zip",
            &["AddRef", "Release", "x08", "x0C", "x10"][..],
        ),
        (
            BITMAP_VT_ADDR,
            0x1C,
            "bitmap",
            &["AddRef", "Release", "x08", "GetInfo", "x10", "x14", "x18"][..],
        ),
    ] {
        if slot >= base && slot < base + size {
            let idx = ((slot - base) / 4) as usize;
            if let Some(n) = names.get(idx) {
                return format!("{prefix}.{n}");
            }
        }
    }
    if (ROOT_TABLE_ADDR..ROOT_TABLE_ADDR + 0x2000).contains(&slot) {
        let off = slot - ROOT_TABLE_ADDR;
        if let Some((_, n)) = ROOT.iter().find(|(o, _)| *o == off) {
            return (*n).to_string();
        }
        return format!("root[{off:#x}]");
    }
    format!("slot[{slot:#x}]")
}

/// Every root slot that is filled with a trampoline address.
pub const ROOT_SLOTS: &[u32] = &[
    root::GET_SHELL,
    root::MALLOC,
    root::FREE,
    root::ABORT,
    root::UTF8_TO_UCS2,
    root::UCS2_TO_UTF8,
    root::MALLOC_SCREEN,
    root::FREE_SCREEN,
    root::X3C,
    root::SRAND,
    root::RAND,
    root::MEMCMP,
    root::MEMMOVE,
    root::MEMCPY,
    root::MEMSET,
    root::SPRINTF,
    root::ATOF,
    root::STR_TO_NUM,
    root::STR_ASSIGN,
    root::FIND_CHAR,
    root::STRCMP,
    root::STRNCMP,
    root::STR_CTOR,
    root::STRCHR,
    root::STRNCAT,
    root::STRNCPY,
    root::STRPBRK,
    root::STR_FIND,
    root::STRSTR,
    root::WCSLEN,
    root::SQRT,
    root::ATAN,
    root::COS,
    root::SIN,
    root::TAN,
    root::X12C,
    root::X130,
    root::X140,
    root::START_TIMER,
    root::STOP_TIMER,
    root::CREATE_CBK,
    root::X16C,
    root::X68C,
    root::ENTER_EVENT_LOOP,
    root::REGISTER_EVENT_LOOP,
    root::APPLET_REG_CALLBACK,
];
