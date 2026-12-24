//! A small binding to libmpv, loaded at run time from the folder the real exe
//! is in (winget runs us through a symlink, so we resolve it first).
//!
//! Only the calls nbv needs: create a player, set options, run commands, read
//! properties, poll events, and draw frames into an OpenGL framebuffer.

use anyhow::{anyhow, bail, Context, Result};
use std::ffi::{c_char, c_int, c_void, CStr, CString};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

pub const FORMAT_STRING: c_int = 1;
pub const FORMAT_FLAG: c_int = 3;
pub const FORMAT_INT64: c_int = 4;
pub const FORMAT_DOUBLE: c_int = 5;

pub const EVENT_SHUTDOWN: c_int = 1;
pub const EVENT_END_FILE: c_int = 7;
pub const EVENT_FILE_LOADED: c_int = 8;
pub const EVENT_PLAYBACK_RESTART: c_int = 21;
pub const EVENT_PROPERTY_CHANGE: c_int = 22;

pub const END_EOF: c_int = 0;
pub const END_ERROR: c_int = 4;

const RENDER_PARAM_INVALID: c_int = 0;
const RENDER_PARAM_API_TYPE: c_int = 1;
const RENDER_PARAM_OPENGL_INIT_PARAMS: c_int = 2;
const RENDER_PARAM_OPENGL_FBO: c_int = 3;
const RENDER_PARAM_FLIP_Y: c_int = 4;
const RENDER_PARAM_BLOCK_FOR_TARGET_TIME: c_int = 12;
const RENDER_PARAM_SW_SIZE: c_int = 17;
const RENDER_PARAM_SW_FORMAT: c_int = 18;
const RENDER_PARAM_SW_STRIDE: c_int = 19;
const RENDER_PARAM_SW_POINTER: c_int = 20;

#[repr(C)]
pub struct RawEvent {
    pub event_id: c_int,
    pub error: c_int,
    pub reply_userdata: u64,
    pub data: *mut c_void,
}

#[repr(C)]
struct RawEndFile {
    reason: c_int,
    error: c_int,
}

#[repr(C)]
struct RawProperty {
    name: *const c_char,
    format: c_int,
    data: *mut c_void,
}

#[repr(C)]
struct RenderParam {
    kind: c_int,
    data: *mut c_void,
}

#[repr(C)]
struct GlInitParams {
    get_proc_address: unsafe extern "C" fn(*mut c_void, *const c_char) -> *mut c_void,
    get_proc_address_ctx: *mut c_void,
}

#[repr(C)]
struct GlFbo {
    fbo: c_int,
    w: c_int,
    h: c_int,
    internal_format: c_int,
}

type Handle = *mut c_void;
type RenderCtx = *mut c_void;
type Wakeup = unsafe extern "C" fn(*mut c_void);

struct Api {
    _lib: libloading::Library,
    create: unsafe extern "C" fn() -> Handle,
    initialize: unsafe extern "C" fn(Handle) -> c_int,
    terminate_destroy: unsafe extern "C" fn(Handle),
    set_option_string: unsafe extern "C" fn(Handle, *const c_char, *const c_char) -> c_int,
    command: unsafe extern "C" fn(Handle, *mut *const c_char) -> c_int,
    command_async: unsafe extern "C" fn(Handle, u64, *mut *const c_char) -> c_int,
    get_property: unsafe extern "C" fn(Handle, *const c_char, c_int, *mut c_void) -> c_int,
    observe_property: unsafe extern "C" fn(Handle, u64, *const c_char, c_int) -> c_int,
    free: unsafe extern "C" fn(*mut c_void),
    wait_event: unsafe extern "C" fn(Handle, f64) -> *mut RawEvent,
    set_wakeup_callback: unsafe extern "C" fn(Handle, Option<Wakeup>, *mut c_void),
    error_string: unsafe extern "C" fn(c_int) -> *const c_char,
    render_create: unsafe extern "C" fn(*mut RenderCtx, Handle, *mut RenderParam) -> c_int,
    render_set_update_callback: unsafe extern "C" fn(RenderCtx, Option<Wakeup>, *mut c_void),
    render_update: unsafe extern "C" fn(RenderCtx) -> u64,
    render_render: unsafe extern "C" fn(RenderCtx, *mut RenderParam) -> c_int,
    render_free: unsafe extern "C" fn(RenderCtx),
}

unsafe impl Send for Api {}
unsafe impl Sync for Api {}

static API: OnceLock<std::result::Result<Api, String>> = OnceLock::new();

/// The folder the real nbv executable lives in, with symlinks resolved.
pub fn exe_dir() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|p| std::fs::canonicalize(&p).ok().or(Some(p)))
        .and_then(|p| p.parent().map(Path::to_path_buf))
        .map(|p| strip_verbatim(&p))
        .unwrap_or_else(|| PathBuf::from("."))
}

/// `\\?\C:\x` -> `C:\x`, so paths we write into the registry look normal.
pub fn strip_verbatim(p: &Path) -> PathBuf {
    let s = p.to_string_lossy();
    match s.strip_prefix(r"\\?\") {
        Some(rest) if !rest.starts_with("UNC\\") => PathBuf::from(rest),
        _ => p.to_path_buf(),
    }
}

pub fn lib_name() -> &'static str {
    if cfg!(windows) {
        "libmpv-2.dll"
    } else if cfg!(target_os = "macos") {
        "libmpv.2.dylib"
    } else {
        "libmpv.so.2"
    }
}

fn load() -> std::result::Result<Api, String> {
    let local = exe_dir().join(lib_name());
    let open = || unsafe {
        if local.exists() {
            libloading::Library::new(&local)
        } else {
            libloading::Library::new(lib_name())
        }
    };
    // libmpv imports vulkan-1.dll, which comes with GPU drivers, not with
    // Windows; the copy shipped next to it covers PCs that have none.
    let lib = open().map_err(|e| load_error(&local, &e))?;
    macro_rules! sym {
        ($name:literal) => {
            *unsafe { lib.get(concat!($name, "\0").as_bytes()) }.map_err(|e| format!("{}: {e}", $name))?
        };
    }
    Ok(Api {
        create: sym!("mpv_create"),
        initialize: sym!("mpv_initialize"),
        terminate_destroy: sym!("mpv_terminate_destroy"),
        set_option_string: sym!("mpv_set_option_string"),
        command: sym!("mpv_command"),
        command_async: sym!("mpv_command_async"),
        get_property: sym!("mpv_get_property"),
        observe_property: sym!("mpv_observe_property"),
        free: sym!("mpv_free"),
        wait_event: sym!("mpv_wait_event"),
        set_wakeup_callback: sym!("mpv_set_wakeup_callback"),
        error_string: sym!("mpv_error_string"),
        render_create: sym!("mpv_render_context_create"),
        render_set_update_callback: sym!("mpv_render_context_set_update_callback"),
        render_update: sym!("mpv_render_context_update"),
        render_render: sym!("mpv_render_context_render"),
        render_free: sym!("mpv_render_context_free"),
        _lib: lib,
    })
}

/// Where the vulkan-1.dll in use was loaded from, if it is loaded.
#[cfg(windows)]
pub fn loaded_vulkan() -> Option<String> {
    use windows::Win32::System::LibraryLoader::{GetModuleFileNameW, GetModuleHandleW};
    let m = unsafe { GetModuleHandleW(windows::core::w!("vulkan-1.dll")) }.ok()?;
    let mut buf = [0u16; 1024];
    let n = unsafe { GetModuleFileNameW(Some(m), &mut buf) } as usize;
    (n > 0).then(|| String::from_utf16_lossy(&buf[..n]))
}

#[cfg(not(windows))]
pub fn loaded_vulkan() -> Option<String> {
    None
}

/// Says why libmpv would not load, in words a person can act on.
fn load_error(local: &std::path::Path, e: &libloading::Error) -> String {
    #[cfg(windows)]
    if !local.exists() {
        return format!("{} is missing. It belongs next to nbv.exe; reinstall NoBSVideo.", lib_name());
    }
    #[cfg(not(windows))]
    let _ = local;
    #[cfg(windows)]
    if unsafe { libloading::Library::new("vulkan-1.dll") }.is_err() {
        return "vulkan-1.dll, which the video engine needs, is missing. It belongs next to nbv.exe; reinstall NoBSVideo."
            .into();
    }
    format!("{} could not be loaded ({e}).", lib_name())
}

fn api() -> Result<&'static Api> {
    API.get_or_init(load).as_ref().map_err(|e| anyhow!("{e}"))
}

fn cstr(s: &str) -> CString {
    CString::new(s.replace('\0', "")).unwrap()
}

fn check(code: c_int, what: &str) -> Result<()> {
    if code >= 0 {
        return Ok(());
    }
    let a = api()?;
    let msg = unsafe { CStr::from_ptr((a.error_string)(code)) }.to_string_lossy().into_owned();
    bail!("{what}: {msg}")
}

/// Something that happened in the player.
#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    FileLoaded,
    /// Playback of a file ended. `error` is set when it could not be played.
    EndFile { eof: bool, error: Option<String> },
    /// The first picture or sound after opening a file or seeking is out.
    Restarted,
    /// A watched property (`Mpv::observe`) has a new value.
    Changed { name: String, value: Value },
    Shutdown,
}

/// The value of a watched property.
#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    /// It has none just now, like the length when no file is open.
    None,
    Flag(bool),
    Num(f64),
    Text(String),
}

/// One mpv player instance.
pub struct Mpv {
    h: Handle,
}

unsafe impl Send for Mpv {}
unsafe impl Sync for Mpv {}

impl Mpv {
    /// A player with `opts` set before it starts (options that only work at start-up).
    pub fn new(opts: &[(&str, &str)]) -> Result<Mpv> {
        let a = api()?;
        let h = unsafe { (a.create)() };
        if h.is_null() {
            bail!("mpv could not start");
        }
        let m = Mpv { h };
        for (k, v) in opts {
            m.set_option(k, v)?;
        }
        check(unsafe { (a.initialize)(h) }, "mpv start")?;
        Ok(m)
    }

    pub fn set_option(&self, k: &str, v: &str) -> Result<()> {
        let a = api()?;
        let (k2, v2) = (cstr(k), cstr(v));
        check(unsafe { (a.set_option_string)(self.h, k2.as_ptr(), v2.as_ptr()) }, k)
    }

    pub fn command(&self, args: &[&str]) -> Result<()> {
        let a = api()?;
        let owned: Vec<CString> = args.iter().map(|s| cstr(s)).collect();
        let mut ptrs: Vec<*const c_char> = owned.iter().map(|c| c.as_ptr()).collect();
        ptrs.push(std::ptr::null());
        check(unsafe { (a.command)(self.h, ptrs.as_mut_ptr()) }, args.first().copied().unwrap_or("command"))
    }

    /// Fire and forget: for seeks while dragging, so the UI never waits.
    pub fn command_async(&self, args: &[&str]) {
        let Ok(a) = api() else { return };
        let owned: Vec<CString> = args.iter().map(|s| cstr(s)).collect();
        let mut ptrs: Vec<*const c_char> = owned.iter().map(|c| c.as_ptr()).collect();
        ptrs.push(std::ptr::null());
        unsafe { (a.command_async)(self.h, 0, ptrs.as_mut_ptr()) };
    }

    /// Sets a property without waiting for it to happen.
    pub fn set(&self, k: &str, v: &str) {
        self.command_async(&["set", k, v]);
    }

    /// Sends `Event::Changed` for `name` now and whenever it changes. `kind`
    /// says what sort of value to send it as.
    pub fn observe(&self, name: &str, kind: &Value) {
        let Ok(a) = api() else { return };
        let format = match kind {
            Value::None => return,
            Value::Flag(_) => FORMAT_FLAG,
            Value::Num(_) => FORMAT_DOUBLE,
            Value::Text(_) => FORMAT_STRING,
        };
        let name = cstr(name);
        unsafe { (a.observe_property)(self.h, 0, name.as_ptr(), format) };
    }

    pub fn get_f64(&self, k: &str) -> Option<f64> {
        let a = api().ok()?;
        let k2 = cstr(k);
        let mut v = 0f64;
        let r = unsafe { (a.get_property)(self.h, k2.as_ptr(), FORMAT_DOUBLE, &mut v as *mut _ as *mut c_void) };
        (r >= 0).then_some(v)
    }

    pub fn get_i64(&self, k: &str) -> Option<i64> {
        let a = api().ok()?;
        let k2 = cstr(k);
        let mut v = 0i64;
        let r = unsafe { (a.get_property)(self.h, k2.as_ptr(), FORMAT_INT64, &mut v as *mut _ as *mut c_void) };
        (r >= 0).then_some(v)
    }

    pub fn get_str(&self, k: &str) -> Option<String> {
        let a = api().ok()?;
        let k2 = cstr(k);
        let mut p: *mut c_char = std::ptr::null_mut();
        let r = unsafe { (a.get_property)(self.h, k2.as_ptr(), FORMAT_STRING, &mut p as *mut _ as *mut c_void) };
        if r < 0 || p.is_null() {
            return None;
        }
        let s = unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned();
        unsafe { (a.free)(p as *mut c_void) };
        Some(s)
    }

    /// The next event, waiting up to `timeout` seconds (0 = don't wait).
    pub fn next_event(&self, timeout: f64) -> Option<Event> {
        let a = api().ok()?;
        loop {
            let ev = unsafe { &*(a.wait_event)(self.h, timeout) };
            match ev.event_id {
                0 => return None,
                EVENT_SHUTDOWN => return Some(Event::Shutdown),
                EVENT_FILE_LOADED => return Some(Event::FileLoaded),
                EVENT_PLAYBACK_RESTART => return Some(Event::Restarted),
                EVENT_PROPERTY_CHANGE => {
                    let p = unsafe { &*(ev.data as *const RawProperty) };
                    let name = unsafe { CStr::from_ptr(p.name) }.to_string_lossy().into_owned();
                    let value = unsafe {
                        match p.format {
                            FORMAT_FLAG => Value::Flag(*(p.data as *const c_int) != 0),
                            FORMAT_DOUBLE => Value::Num(*(p.data as *const f64)),
                            FORMAT_STRING => Value::Text(CStr::from_ptr(*(p.data as *const *const c_char)).to_string_lossy().into_owned()),
                            _ => Value::None,
                        }
                    };
                    return Some(Event::Changed { name, value });
                }
                EVENT_END_FILE => {
                    let ef = unsafe { &*(ev.data as *const RawEndFile) };
                    let error = (ef.reason == END_ERROR).then(|| {
                        unsafe { CStr::from_ptr((a.error_string)(ef.error)) }.to_string_lossy().into_owned()
                    });
                    return Some(Event::EndFile { eof: ef.reason == END_EOF, error });
                }
                _ => {
                    if timeout > 0.0 {
                        continue;
                    }
                }
            }
        }
    }

    /// Calls `f` (from any thread) whenever there may be new events.
    pub fn on_wakeup(&self, f: Box<dyn Fn() + Send + Sync>) {
        let Ok(a) = api() else { return };
        let data = Box::into_raw(Box::new(f)) as *mut c_void; // lives as long as the process
        unsafe { (a.set_wakeup_callback)(self.h, Some(trampoline), data) };
    }
}

unsafe extern "C" fn trampoline(data: *mut c_void) {
    let f = unsafe { &*(data as *const Box<dyn Fn() + Send + Sync>) };
    f();
}

impl Drop for Mpv {
    fn drop(&mut self) {
        if let Ok(a) = api() {
            unsafe { (a.terminate_destroy)(self.h) };
        }
    }
}

/// Draws mpv's video into OpenGL framebuffers. Must be used (and dropped) on
/// the thread that owns the GL context, and dropped before its `Mpv`.
pub struct GlRenderer {
    ctx: RenderCtx,
    _proc: Box<GetProc>,
}

type GetProc = Box<dyn Fn(&CStr) -> *const c_void + Send + Sync>;

unsafe extern "C" fn get_proc(ctx: *mut c_void, name: *const c_char) -> *mut c_void {
    let f = unsafe { &*(ctx as *const GetProc) };
    f(unsafe { CStr::from_ptr(name) }) as *mut c_void
}

impl GlRenderer {
    pub fn new(mpv: &Mpv, get_proc_address: GetProc) -> Result<GlRenderer> {
        let a = api()?;
        let proc_box: Box<GetProc> = Box::new(get_proc_address);
        let mut init = GlInitParams {
            get_proc_address: get_proc,
            get_proc_address_ctx: &*proc_box as *const GetProc as *mut c_void,
        };
        let api_type = cstr("opengl");
        let mut params = [
            RenderParam { kind: RENDER_PARAM_API_TYPE, data: api_type.as_ptr() as *mut c_void },
            RenderParam { kind: RENDER_PARAM_OPENGL_INIT_PARAMS, data: &mut init as *mut _ as *mut c_void },
            RenderParam { kind: RENDER_PARAM_INVALID, data: std::ptr::null_mut() },
        ];
        let mut ctx: RenderCtx = std::ptr::null_mut();
        check(unsafe { (a.render_create)(&mut ctx, mpv.h, params.as_mut_ptr()) }, "video output")
            .context("OpenGL video output")?;
        Ok(GlRenderer { ctx, _proc: proc_box })
    }

    /// Calls `f` (from mpv's threads) when a new frame wants drawing.
    pub fn on_update(&self, f: Box<dyn Fn() + Send + Sync>) {
        let Ok(a) = api() else { return };
        let data = Box::into_raw(Box::new(f)) as *mut c_void;
        unsafe { (a.render_set_update_callback)(self.ctx, Some(trampoline), data) };
    }

    /// Lets mpv do pending work; true when a new frame is ready.
    pub fn update(&self) -> bool {
        api().map(|a| unsafe { (a.render_update)(self.ctx) } & 1 != 0).unwrap_or(false)
    }

    /// Draw the current frame into `fbo` (`w`×`h` pixels).
    pub fn render(&self, fbo: u32, w: i32, h: i32, flip_y: bool) {
        let Ok(a) = api() else { return };
        let mut f = GlFbo { fbo: fbo as c_int, w, h, internal_format: 0 };
        let mut flip: c_int = flip_y as c_int;
        let mut block: c_int = 0; // never stall the UI thread waiting for display time
        let mut params = [
            RenderParam { kind: RENDER_PARAM_OPENGL_FBO, data: &mut f as *mut _ as *mut c_void },
            RenderParam { kind: RENDER_PARAM_FLIP_Y, data: &mut flip as *mut _ as *mut c_void },
            RenderParam { kind: RENDER_PARAM_BLOCK_FOR_TARGET_TIME, data: &mut block as *mut _ as *mut c_void },
            RenderParam { kind: RENDER_PARAM_INVALID, data: std::ptr::null_mut() },
        ];
        unsafe { (a.render_render)(self.ctx, params.as_mut_ptr()) };
    }
}

// Only ever touched on the GL thread; the Mutex around it is for egui callbacks.
unsafe impl Send for GlRenderer {}

impl Drop for GlRenderer {
    fn drop(&mut self) {
        if let Ok(a) = api() {
            unsafe { (a.render_free)(self.ctx) };
        }
    }
}

/// Seconds as `1:02:03` or `2:03`.
pub fn fmt_time(t: f64) -> String {
    let t = t.max(0.0) as u64;
    let (h, m, s) = (t / 3600, (t / 60) % 60, t % 60);
    if h > 0 { format!("{h}:{m:02}:{s:02}") } else { format!("{m}:{s:02}") }
}

/// Draws mpv's video into memory with the CPU, for PCs with no usable GPU
/// (VMs, Remote Desktop, Windows Sandbox). Slow, but it always works.
pub struct SwRenderer {
    ctx: RenderCtx,
}

impl SwRenderer {
    pub fn new(mpv: &Mpv) -> Result<SwRenderer> {
        let a = api()?;
        let api_type = cstr("sw");
        let mut params = [
            RenderParam { kind: RENDER_PARAM_API_TYPE, data: api_type.as_ptr() as *mut c_void },
            RenderParam { kind: RENDER_PARAM_INVALID, data: std::ptr::null_mut() },
        ];
        let mut ctx: RenderCtx = std::ptr::null_mut();
        check(unsafe { (a.render_create)(&mut ctx, mpv.h, params.as_mut_ptr()) }, "video output")
            .context("software video output")?;
        Ok(SwRenderer { ctx })
    }

    /// Calls `f` (from mpv's threads) when a new frame wants drawing.
    pub fn on_update(&self, f: Box<dyn Fn() + Send + Sync>) {
        let Ok(a) = api() else { return };
        let data = Box::into_raw(Box::new(f)) as *mut c_void;
        unsafe { (a.render_set_update_callback)(self.ctx, Some(trampoline), data) };
    }

    /// Lets mpv do pending work; true when a new frame is ready.
    pub fn update(&self) -> bool {
        api().map(|a| unsafe { (a.render_update)(self.ctx) } & 1 != 0).unwrap_or(false)
    }

    /// Draw the current frame as RGBA (alpha left at 255) into `buf`, `w`×`h`.
    pub fn render(&self, buf: &mut [u8], w: usize, h: usize) {
        let Ok(a) = api() else { return };
        assert!(buf.len() >= w * h * 4);
        let mut size: [c_int; 2] = [w as c_int, h as c_int];
        let format = cstr("rgb0");
        let mut stride: usize = w * 4;
        let mut block: c_int = 0;
        let mut params = [
            RenderParam { kind: RENDER_PARAM_SW_SIZE, data: size.as_mut_ptr() as *mut c_void },
            RenderParam { kind: RENDER_PARAM_SW_FORMAT, data: format.as_ptr() as *mut c_void },
            RenderParam { kind: RENDER_PARAM_SW_STRIDE, data: &mut stride as *mut _ as *mut c_void },
            RenderParam { kind: RENDER_PARAM_SW_POINTER, data: buf.as_mut_ptr() as *mut c_void },
            RenderParam { kind: RENDER_PARAM_BLOCK_FOR_TARGET_TIME, data: &mut block as *mut _ as *mut c_void },
            RenderParam { kind: RENDER_PARAM_INVALID, data: std::ptr::null_mut() },
        ];
        unsafe { (a.render_render)(self.ctx, params.as_mut_ptr()) };
    }
}

unsafe impl Send for SwRenderer {}

impl Drop for SwRenderer {
    fn drop(&mut self) {
        if let Ok(a) = api() {
            unsafe { (a.render_free)(self.ctx) };
        }
    }
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn times() {
        assert_eq!(fmt_time(0.0), "0:00");
        assert_eq!(fmt_time(65.4), "1:05");
        assert_eq!(fmt_time(3723.0), "1:02:03");
    }

    #[test]
    fn verbatim() {
        assert_eq!(strip_verbatim(Path::new(r"\\?\C:\a\b")), PathBuf::from(r"C:\a\b"));
        assert_eq!(strip_verbatim(Path::new(r"C:\a")), PathBuf::from(r"C:\a"));
    }
}
