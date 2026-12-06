//! Picks how the window draws. OpenGL is the fast path: mpv renders straight
//! into it and keeps hardware decoding zero-copy. A PC with no graphics driver
//! (a VM, Windows Sandbox, some Remote Desktop sessions) only has Windows' GDI
//! OpenGL 1.1, which can't open the window at all; there the window uses
//! wgpu (DirectX 12, falling back to the WARP software adapter) and mpv draws
//! frames with the CPU.

/// `NBV_RENDERER=gl` or `=wgpu` forces a choice, for testing.
pub fn use_opengl() -> bool {
    match std::env::var("NBV_RENDERER").as_deref() {
        Ok("gl") | Ok("glow") => return true,
        Ok("wgpu") | Ok("sw") => return false,
        _ => {}
    }
    probe()
}

#[cfg(not(windows))]
fn probe() -> bool {
    true
}

/// Makes a throwaway OpenGL context and asks what it is: true for a real
/// driver with OpenGL 3 or newer.
#[cfg(windows)]
fn probe() -> bool {
    use windows::Win32::Graphics::Gdi::{GetDC, ReleaseDC};
    use windows::Win32::Graphics::OpenGL::*;
    use windows::Win32::UI::WindowsAndMessaging::{CreateWindowExW, DestroyWindow, WINDOW_EX_STYLE, WS_OVERLAPPEDWINDOW};
    use windows::core::w;

    unsafe {
        let Ok(hwnd) = CreateWindowExW(
            WINDOW_EX_STYLE(0),
            w!("STATIC"),
            w!(""),
            WS_OVERLAPPEDWINDOW,
            0,
            0,
            16,
            16,
            None,
            None,
            None,
            None,
        ) else {
            return false;
        };
        let dc = GetDC(Some(hwnd));
        let pfd = PIXELFORMATDESCRIPTOR {
            nSize: size_of::<PIXELFORMATDESCRIPTOR>() as u16,
            nVersion: 1,
            dwFlags: PFD_DRAW_TO_WINDOW | PFD_SUPPORT_OPENGL | PFD_DOUBLEBUFFER,
            iPixelType: PFD_TYPE_RGBA,
            cColorBits: 32,
            cDepthBits: 24,
            iLayerType: PFD_MAIN_PLANE.0 as u8,
            ..Default::default()
        };
        let mut ok = false;
        let fmt = ChoosePixelFormat(dc, &pfd);
        if fmt != 0 && SetPixelFormat(dc, fmt, &pfd).is_ok() {
            if let Ok(rc) = wglCreateContext(dc) {
                if wglMakeCurrent(dc, rc).is_ok() {
                    let s = |name| {
                        let p = glGetString(name);
                        if p.is_null() {
                            String::new()
                        } else {
                            std::ffi::CStr::from_ptr(p as *const _).to_string_lossy().into_owned()
                        }
                    };
                    let version = s(GL_VERSION);
                    let renderer = s(GL_RENDERER);
                    let major: u32 = version.split(['.', ' ']).next().and_then(|v| v.parse().ok()).unwrap_or(0);
                    ok = major >= 3 && !renderer.contains("GDI Generic");
                    let _ = wglMakeCurrent(Default::default(), Default::default());
                }
                let _ = wglDeleteContext(rc);
            }
        }
        ReleaseDC(Some(hwnd), dc);
        let _ = DestroyWindow(hwnd);
        ok
    }
}
