//! The shell preview handler, served by this exe as a COM local server
//! (`nbv -Embedding`). PowerToys Peek and the Explorer preview pane use it for
//! video formats they can't play themselves. It embeds a plain mpv window with
//! mpv's own on-screen controller, looping, inside the host's window.

use crate::mpv::Mpv;
use std::cell::RefCell;
use std::sync::atomic::{AtomicIsize, Ordering};
use windows::core::{implement, Interface, Ref, Result, BOOL, GUID, PCWSTR};
use windows::Win32::Foundation::{E_FAIL, E_NOTIMPL, HWND, RECT, S_FALSE};
use windows::Win32::Graphics::Gdi::{GetStockObject, BLACK_BRUSH, HBRUSH};
use windows::Win32::System::Com::{
    CoInitializeEx, CoRegisterClassObject, CoRevokeClassObject, CoUninitialize, IClassFactory, IClassFactory_Impl,
    CLSCTX_LOCAL_SERVER, COINIT_APARTMENTTHREADED, REGCLS_MULTIPLEUSE,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Ole::{IObjectWithSite, IObjectWithSite_Impl, IOleWindow, IOleWindow_Impl};
use windows::Win32::UI::Shell::PropertiesSystem::{IInitializeWithFile, IInitializeWithFile_Impl};
use windows::Win32::UI::Shell::{IPreviewHandler, IPreviewHandler_Impl};
use windows::Win32::UI::WindowsAndMessaging::*;

static LIVE: AtomicIsize = AtomicIsize::new(0);

#[derive(Default)]
struct State {
    path: Option<String>,
    parent: HWND,
    rect: RECT,
    child: HWND,
    mpv: Option<Mpv>,
    site: Option<windows::core::IUnknown>,
}

#[implement(IPreviewHandler, IInitializeWithFile, IObjectWithSite, IOleWindow)]
struct Handler {
    s: RefCell<State>,
}

impl Handler {
    fn new() -> Self {
        LIVE.fetch_add(1, Ordering::SeqCst);
        Handler { s: RefCell::default() }
    }
}

impl Drop for Handler {
    fn drop(&mut self) {
        unload(&mut self.s.borrow_mut());
        LIVE.fetch_sub(1, Ordering::SeqCst);
    }
}

fn unload(s: &mut State) {
    s.mpv = None; // waits for mpv to let go of its window
    if !s.child.is_invalid() {
        unsafe {
            let _ = DestroyWindow(s.child);
        }
        s.child = HWND::default();
    }
}

fn place(s: &State) {
    if !s.child.is_invalid() {
        let r = s.rect;
        unsafe {
            let _ = MoveWindow(s.child, r.left, r.top, r.right - r.left, r.bottom - r.top, true);
        }
    }
}

const CLASS: PCWSTR = windows::core::w!("NoBSVideoPreview");

impl IInitializeWithFile_Impl for Handler_Impl {
    fn Initialize(&self, path: &PCWSTR, _mode: u32) -> Result<()> {
        self.s.borrow_mut().path = Some(unsafe { path.to_string() }.map_err(|_| windows::core::Error::from(E_FAIL))?);
        Ok(())
    }
}

impl IPreviewHandler_Impl for Handler_Impl {
    fn SetWindow(&self, hwnd: HWND, prc: *const RECT) -> Result<()> {
        let mut s = self.s.borrow_mut();
        s.parent = hwnd;
        if !prc.is_null() {
            s.rect = unsafe { *prc };
        }
        if !s.child.is_invalid() {
            unsafe {
                let _ = SetParent(s.child, Some(hwnd));
            }
            place(&s);
        }
        Ok(())
    }

    fn SetRect(&self, prc: *const RECT) -> Result<()> {
        let mut s = self.s.borrow_mut();
        if !prc.is_null() {
            s.rect = unsafe { *prc };
        }
        place(&s);
        Ok(())
    }

    fn DoPreview(&self) -> Result<()> {
        let mut s = self.s.borrow_mut();
        let Some(path) = s.path.clone() else { return Err(E_FAIL.into()) };
        unload(&mut s);
        let r = s.rect;
        let child = unsafe {
            CreateWindowExW(
                WINDOW_EX_STYLE::default(),
                CLASS,
                windows::core::w!(""),
                WS_CHILD | WS_VISIBLE | WS_CLIPCHILDREN,
                r.left,
                r.top,
                r.right - r.left,
                r.bottom - r.top,
                Some(s.parent),
                None,
                GetModuleHandleW(None).ok().map(|h| h.into()),
                None,
            )?
        };
        s.child = child;
        let wid = (child.0 as isize).to_string();
        let mpv = Mpv::new(&[
            ("wid", &wid),
            ("terminal", "no"),
            ("config", "no"),
            ("ytdl", "no"),
            ("hwdec", "auto-safe"),
            ("keep-open", "yes"),
            ("loop-file", "inf"),
            ("osc", "yes"),
            ("input-default-bindings", "yes"),
            ("input-vo-keyboard", "yes"),
            ("force-window", "yes"),
            ("audio-client-name", "NoBSVideo preview"),
        ])
        .map_err(|_| windows::core::Error::from(E_FAIL))?;
        mpv.command(&["loadfile", &path]).map_err(|_| windows::core::Error::from(E_FAIL))?;
        s.mpv = Some(mpv);
        Ok(())
    }

    fn Unload(&self) -> Result<()> {
        unload(&mut self.s.borrow_mut());
        Ok(())
    }

    fn SetFocus(&self) -> Result<()> {
        let s = self.s.borrow();
        if !s.child.is_invalid() {
            unsafe {
                let _ = windows::Win32::UI::Input::KeyboardAndMouse::SetFocus(Some(s.child));
            }
        }
        Ok(())
    }

    fn QueryFocus(&self) -> Result<HWND> {
        Ok(unsafe { windows::Win32::UI::Input::KeyboardAndMouse::GetFocus() })
    }

    fn TranslateAccelerator(&self, _msg: *const MSG) -> Result<()> {
        Err(S_FALSE.into())
    }
}

impl IOleWindow_Impl for Handler_Impl {
    fn GetWindow(&self) -> Result<HWND> {
        let s = self.s.borrow();
        Ok(if s.child.is_invalid() { s.parent } else { s.child })
    }

    fn ContextSensitiveHelp(&self, _enter: BOOL) -> Result<()> {
        Err(E_NOTIMPL.into())
    }
}

impl IObjectWithSite_Impl for Handler_Impl {
    fn SetSite(&self, site: Ref<windows::core::IUnknown>) -> Result<()> {
        self.s.borrow_mut().site = site.cloned();
        Ok(())
    }

    fn GetSite(&self, riid: *const GUID, ppv: *mut *mut core::ffi::c_void) -> Result<()> {
        match &self.s.borrow().site {
            Some(site) => unsafe { site.query(riid, ppv).ok() },
            None => Err(E_FAIL.into()),
        }
    }
}

#[implement(IClassFactory)]
struct Factory;

impl IClassFactory_Impl for Factory_Impl {
    fn CreateInstance(
        &self,
        outer: Ref<windows::core::IUnknown>,
        riid: *const GUID,
        ppv: *mut *mut core::ffi::c_void,
    ) -> Result<()> {
        if outer.is_some() {
            return Err(windows::Win32::Foundation::CLASS_E_NOAGGREGATION.into());
        }
        let h: IPreviewHandler = Handler::new().into();
        unsafe { h.query(riid, ppv).ok() }
    }

    fn LockServer(&self, lock: BOOL) -> Result<()> {
        LIVE.fetch_add(if lock.as_bool() { 1 } else { -1 }, Ordering::SeqCst);
        Ok(())
    }
}

unsafe extern "system" fn wndproc(h: HWND, m: u32, w: windows::Win32::Foundation::WPARAM, l: windows::Win32::Foundation::LPARAM) -> windows::Win32::Foundation::LRESULT {
    unsafe { DefWindowProcW(h, m, w, l) }
}

/// Runs the COM server until nothing has used it for a while.
pub fn serve() {
    unsafe {
        if CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_err() {
            return;
        }
        let hinst = GetModuleHandleW(None).ok();
        let wc = WNDCLASSW {
            lpfnWndProc: Some(wndproc),
            hInstance: hinst.map(|h| h.into()).unwrap_or_default(),
            lpszClassName: CLASS,
            hbrBackground: HBRUSH(GetStockObject(BLACK_BRUSH).0),
            ..Default::default()
        };
        RegisterClassW(&wc);
        let clsid = crate::register::preview_guid();
        let factory: IClassFactory = Factory.into();
        let Ok(cookie) = CoRegisterClassObject(&clsid, &factory, CLSCTX_LOCAL_SERVER, REGCLS_MULTIPLEUSE) else {
            CoUninitialize();
            return;
        };
        SetTimer(None, 0, 4000, None);
        let mut idle_ticks = 0;
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            if msg.message == WM_TIMER && msg.hwnd.is_invalid() {
                if LIVE.load(Ordering::SeqCst) <= 0 {
                    idle_ticks += 1;
                    if idle_ticks >= 2 {
                        break;
                    }
                } else {
                    idle_ticks = 0;
                }
                continue;
            }
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        let _ = CoRevokeClassObject(cookie);
        CoUninitialize();
    }
}

/// `nbv --preview-test <video> <out.png>`: hosts the preview handler in a
/// window of our own (no COM registration needed), lets it play for a few
/// seconds and saves what is on screen. For testing what Peek will show.
pub fn self_test(file: &str, out: &str) -> anyhow::Result<()> {
    use windows::Win32::Foundation::POINT;
    use windows::Win32::Graphics::Gdi::*;
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let hinst = GetModuleHandleW(None)?;
        let wc = WNDCLASSW {
            lpfnWndProc: Some(wndproc),
            hInstance: hinst.into(),
            lpszClassName: CLASS,
            hbrBackground: HBRUSH(GetStockObject(BLACK_BRUSH).0),
            ..Default::default()
        };
        RegisterClassW(&wc);
        let host = CreateWindowExW(
            WS_EX_TOPMOST,
            CLASS,
            windows::core::w!("NoBSVideo preview test"),
            WS_POPUP | WS_VISIBLE,
            100,
            100,
            800,
            450,
            None,
            None,
            Some(hinst.into()),
            None,
        )?;
        let h: IPreviewHandler = Handler::new().into();
        let init: IInitializeWithFile = h.cast()?;
        init.Initialize(&windows::core::HSTRING::from(file), 0)?;
        let mut rc = RECT::default();
        GetClientRect(host, &mut rc)?;
        h.SetWindow(host, &rc)?;
        h.DoPreview()?;
        let until = std::time::Instant::now() + std::time::Duration::from_secs(4);
        let mut msg = MSG::default();
        while std::time::Instant::now() < until {
            while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        // Copy the window's area of the screen.
        let mut p = POINT::default();
        let _ = ClientToScreen(host, &mut p);
        let (w, hgt) = (rc.right, rc.bottom);
        let screen = GetDC(None);
        let mem = CreateCompatibleDC(Some(screen));
        let bmp = CreateCompatibleBitmap(screen, w, hgt);
        let old = SelectObject(mem, bmp.into());
        BitBlt(mem, 0, 0, w, hgt, Some(screen), p.x, p.y, SRCCOPY)?;
        let mut bi = BITMAPINFO::default();
        bi.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
        bi.bmiHeader.biWidth = w;
        bi.bmiHeader.biHeight = -hgt;
        bi.bmiHeader.biPlanes = 1;
        bi.bmiHeader.biBitCount = 32;
        let mut buf = vec![0u8; (w * hgt * 4) as usize];
        GetDIBits(mem, bmp, 0, hgt as u32, Some(buf.as_mut_ptr() as *mut _), &mut bi, DIB_RGB_COLORS);
        SelectObject(mem, old);
        let _ = DeleteObject(bmp.into());
        let _ = DeleteDC(mem);
        ReleaseDC(None, screen);
        for px in buf.chunks_mut(4) {
            px.swap(0, 2);
            px[3] = 255;
        }
        h.Unload()?;
        drop(h);
        let _ = DestroyWindow(host);
        image::RgbaImage::from_raw(w as u32, hgt as u32, buf)
            .ok_or_else(|| anyhow::anyhow!("capture failed"))?
            .save(out)?;
        Ok(())
    }
}
