//! The window: open a video, it plays. Seek, step through the folder, and
//! export a copy in one click.

use crate::export::{self, Job};
use crate::formats::{self, Export};
use crate::icons::{self, Icon};
use crate::mpv::{self, Event, GlRenderer, Mpv, SwRenderer};
use crate::{appicon, register};
use eframe::egui::{
    self, pos2, vec2, Align, Align2, Color32, CornerRadius, CursorIcon, FontFamily, FontId, Key, Layout, Margin, Rect,
    Response, RichText, Sense, Stroke, StrokeKind, TextureHandle, TextureOptions,
};
use eframe::egui_glow;
use eframe::glow::{self, HasContext};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

const BG: Color32 = Color32::from_rgb(0, 0, 0);
const PANEL: Color32 = Color32::from_rgb(21, 22, 28);
const SURF: Color32 = Color32::from_rgb(31, 33, 41);
const SURF2: Color32 = Color32::from_rgb(43, 46, 57);
const LINE: Color32 = Color32::from_rgb(46, 49, 60);
const TEXT: Color32 = Color32::from_rgb(234, 235, 241);
const DIM: Color32 = Color32::from_rgb(146, 150, 165);
// No BS Video red (assets/brand/BRAND.md).
const ACCENT: Color32 = Color32::from_rgb(242, 84, 91);
const ACCENT_HOVER: Color32 = Color32::from_rgb(246, 118, 124);
const ACCENT2: Color32 = Color32::from_rgb(247, 154, 158);
const DANGER: Color32 = Color32::from_rgb(255, 110, 110);

const SPEEDS: [f64; 7] = [0.25, 0.5, 0.75, 1.0, 1.25, 1.5, 2.0];
const HIDE_AFTER: f64 = 2.5;

pub fn run(path: Option<PathBuf>) -> eframe::Result<()> {
    let icon = appicon::small();
    let (iw, ih) = icon.dimensions();
    let renderer = if crate::gpu::use_opengl() { eframe::Renderer::Glow } else { eframe::Renderer::Wgpu };
    let opts = eframe::NativeOptions {
        renderer,
        viewport: egui::ViewportBuilder::default()
            .with_title("NoBSVideo")
            .with_inner_size([1280.0, 780.0])
            .with_min_inner_size([640.0, 400.0])
            .with_icon(Arc::new(egui::IconData { rgba: icon.into_raw(), width: iw, height: ih }))
            .with_drag_and_drop(true),
        ..Default::default()
    };
    eframe::run_native("NoBSVideo", opts, Box::new(move |cc| Ok(Box::new(App::new(cc, path)))))
}

// ---------------------------------------------------------------- video surface

enum Renderer {
    Gl(GlRenderer),
    Sw(SwRenderer),
}

/// The no-GPU side: mpv draws each frame with the CPU into `buf`, which goes
/// up to egui as an ordinary texture. Works with any egui renderer.
struct Soft {
    renderer: SwRenderer,
    buf: Vec<u8>,
    size: [usize; 2],
    tex: Option<TextureHandle>,
    fresh: bool,
    /// Frames mpv has drawn into `buf`.
    frames: u64,
}

/// Software rendering past this many pixels costs more than it shows.
const SOFT_MAX_PIXELS: f32 = 1920.0 * 1080.0;

impl Soft {
    fn paint(&mut self, ctx: &egui::Context, painter: &egui::Painter, rect: Rect) {
        let px = rect.size() * ctx.pixels_per_point();
        let scale = (SOFT_MAX_PIXELS / (px.x * px.y).max(1.0)).sqrt().min(1.0);
        // A width in multiples of 16 keeps each row 64-byte aligned for mpv.
        let w = ((px.x * scale) as usize / 16 * 16).max(16);
        let h = ((px.y * scale) as usize).max(16);
        let resized = self.size != [w, h];
        if self.renderer.update() || resized || self.fresh {
            self.fresh = false;
            self.size = [w, h];
            self.buf.resize(w * h * 4, 0);
            self.renderer.render(&mut self.buf, w, h);
            self.frames += 1;
            for a in self.buf.iter_mut().skip(3).step_by(4) {
                *a = 255;
            }
            let img = egui::ColorImage::from_rgba_premultiplied([w, h], &self.buf);
            match &mut self.tex {
                Some(t) => t.set(img, TextureOptions::LINEAR),
                None => self.tex = Some(ctx.load_texture("video", img, TextureOptions::LINEAR)),
            }
        }
        if let Some(t) = &self.tex {
            painter.image(t.id(), rect, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
        }
    }
}

/// The GL side: mpv draws into our framebuffer, which is then copied into the
/// spot egui reserved for the video. Lives on the GL thread only.
#[derive(Default)]
struct Surface {
    renderer: Option<GlRenderer>,
    fbo: Option<glow::Framebuffer>,
    tex: Option<glow::Texture>,
    size: (i32, i32),
}

impl Surface {
    fn draw(&mut self, gl: &glow::Context, vp: egui::epaint::ViewportInPixels, clip: egui::epaint::ViewportInPixels) {
        if self.renderer.is_none() {
            return;
        }
        let (w, h) = (vp.width_px, vp.height_px);
        if w <= 0 || h <= 0 {
            return;
        }
        unsafe {
            let resized = self.size != (w, h) || self.fbo.is_none();
            if resized {
                self.free(gl);
                let Ok(tex) = gl.create_texture() else { return };
                gl.bind_texture(glow::TEXTURE_2D, Some(tex));
                gl.tex_image_2d(
                    glow::TEXTURE_2D,
                    0,
                    glow::RGBA8 as i32,
                    w,
                    h,
                    0,
                    glow::RGBA,
                    glow::UNSIGNED_BYTE,
                    glow::PixelUnpackData::Slice(None),
                );
                gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MIN_FILTER, glow::LINEAR as i32);
                gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MAG_FILTER, glow::LINEAR as i32);
                let Ok(fbo) = gl.create_framebuffer() else { return };
                gl.bind_framebuffer(glow::FRAMEBUFFER, Some(fbo));
                gl.framebuffer_texture_2d(glow::FRAMEBUFFER, glow::COLOR_ATTACHMENT0, glow::TEXTURE_2D, Some(tex), 0);
                gl.bind_texture(glow::TEXTURE_2D, None);
                self.tex = Some(tex);
                self.fbo = Some(fbo);
                self.size = (w, h);
            }
            let fbo = self.fbo.unwrap();
            let r = self.renderer.as_ref().unwrap();
            if r.update() || resized {
                r.render(fbo.0.get(), w, h, false);
            }
            gl.bind_framebuffer(glow::READ_FRAMEBUFFER, Some(fbo));
            gl.bind_framebuffer(glow::DRAW_FRAMEBUFFER, None);
            gl.enable(glow::SCISSOR_TEST);
            gl.scissor(clip.left_px, clip.from_bottom_px, clip.width_px, clip.height_px);
            // mpv draws top-down into an FBO; flip while copying.
            gl.blit_framebuffer(
                0,
                0,
                w,
                h,
                vp.left_px,
                vp.from_bottom_px + h,
                vp.left_px + w,
                vp.from_bottom_px,
                glow::COLOR_BUFFER_BIT,
                glow::NEAREST,
            );
            gl.bind_framebuffer(glow::FRAMEBUFFER, None);
        }
    }

    fn free(&mut self, gl: &glow::Context) {
        unsafe {
            if let Some(f) = self.fbo.take() {
                gl.delete_framebuffer(f);
            }
            if let Some(t) = self.tex.take() {
                gl.delete_texture(t);
            }
        }
    }
}

// ---------------------------------------------------------------- state

struct Toast {
    text: String,
    until: f64,
    reveal: Option<PathBuf>,
    err: bool,
}

#[derive(Default, Clone)]
struct Info {
    rows: Vec<(&'static str, String)>,
    w: i64,
    h: i64,
}

#[derive(Default)]
struct Playback {
    pos: f64,
    dur: f64,
    paused: bool,
    volume: f64,
    muted: bool,
    speed: f64,
    looping: bool,
    has_video: bool,
}

pub struct App {
    ctx: egui::Context,
    mpv: Option<Arc<Mpv>>,
    surface: Arc<Mutex<Surface>>,
    /// Set instead of `surface` when there is no OpenGL: mpv draws with the CPU.
    soft: Option<Soft>,
    fatal: Option<String>,
    path: Option<PathBuf>,
    folder: Vec<PathBuf>,
    idx: usize,
    play: Playback,
    file_error: Option<String>,
    info: Option<Info>,
    show_info: bool,
    show_help: bool,
    fullscreen: bool,
    last_motion: f64,
    drag_seek: Option<f64>,
    job: Option<Job>,
    toasts: Vec<Toast>,
    logo: TextureHandle,
    mark: TextureHandle,
}

fn setup_style(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    let read = |paths: &[&str]| paths.iter().find_map(|p| std::fs::read(p).ok());
    let ui_font = if cfg!(windows) {
        read(&["C:\\Windows\\Fonts\\segoeui.ttf"])
    } else if cfg!(target_os = "macos") {
        read(&["/System/Library/Fonts/SFNS.ttf", "/System/Library/Fonts/Helvetica.ttc"])
    } else {
        read(&["/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf"])
    };
    if let Some(b) = ui_font {
        fonts.font_data.insert("ui".into(), Arc::new(egui::FontData::from_owned(b)));
        fonts.families.entry(FontFamily::Proportional).or_default().insert(0, "ui".into());
    }
    let mut bold = Vec::new();
    if let Some(b) = read(&["C:\\Windows\\Fonts\\seguisb.ttf"]) {
        fonts.font_data.insert("ui-bold".into(), Arc::new(egui::FontData::from_owned(b)));
        bold.push("ui-bold".to_string());
    }
    bold.extend(fonts.families.get(&FontFamily::Proportional).cloned().unwrap_or_default());
    fonts.families.insert(FontFamily::Name("bold".into()), bold);
    ctx.set_fonts(fonts);

    let mut v = egui::Visuals::dark();
    v.panel_fill = PANEL;
    v.window_fill = SURF;
    v.extreme_bg_color = BG;
    v.faint_bg_color = SURF;
    v.override_text_color = Some(TEXT);
    v.selection.bg_fill = ACCENT.gamma_multiply(0.55);
    v.selection.stroke = Stroke::new(1.0, ACCENT);
    v.hyperlink_color = ACCENT2;
    v.window_stroke = Stroke::new(1.0, LINE);
    v.window_corner_radius = CornerRadius::same(14);
    v.menu_corner_radius = CornerRadius::same(12);
    v.slider_trailing_fill = true;
    let r = CornerRadius::same(8);
    v.widgets.noninteractive.corner_radius = r;
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, LINE);
    v.widgets.inactive.corner_radius = r;
    v.widgets.inactive.bg_fill = SURF;
    v.widgets.inactive.weak_bg_fill = SURF;
    v.widgets.inactive.bg_stroke = Stroke::NONE;
    v.widgets.hovered.corner_radius = r;
    v.widgets.hovered.bg_fill = SURF2;
    v.widgets.hovered.weak_bg_fill = SURF2;
    v.widgets.hovered.bg_stroke = Stroke::new(1.0, LINE);
    v.widgets.active.corner_radius = r;
    v.widgets.active.bg_fill = ACCENT;
    v.widgets.active.weak_bg_fill = ACCENT;
    v.widgets.open.corner_radius = r;
    ctx.set_theme(egui::Theme::Dark);
    ctx.all_styles_mut(|s| {
        s.visuals = v.clone();
        s.spacing.item_spacing = vec2(8.0, 8.0);
        s.spacing.button_padding = vec2(12.0, 6.0);
        s.spacing.slider_width = 90.0;
        s.spacing.interact_size.y = 28.0;
        use egui::TextStyle as T;
        s.text_styles.insert(T::Body, FontId::proportional(14.0));
        s.text_styles.insert(T::Button, FontId::proportional(14.0));
        s.text_styles.insert(T::Small, FontId::proportional(12.0));
        s.text_styles.insert(T::Heading, FontId::new(17.0, FontFamily::Name("bold".into())));
    });
}

fn bold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("bold".into()))
}

fn reveal(path: &Path) {
    #[cfg(windows)]
    {
        let _ = std::process::Command::new("explorer.exe").arg(format!("/select,{}", path.display())).spawn();
    }
    #[cfg(target_os = "macos")]
    {
        let _ = std::process::Command::new("open").arg("-R").arg(path).spawn();
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        if let Some(d) = path.parent() {
            let _ = std::process::Command::new("xdg-open").arg(d).spawn();
        }
    }
}

fn human_bytes(b: u64) -> String {
    if b >= 1 << 30 {
        format!("{:.2} GB", b as f64 / (1u64 << 30) as f64)
    } else if b >= 1 << 20 {
        format!("{:.1} MB", b as f64 / (1u64 << 20) as f64)
    } else if b >= 1024 {
        format!("{:.0} KB", b as f64 / 1024.0)
    } else {
        format!("{b} B")
    }
}

// ---------------------------------------------------------------- widgets

fn icon_button(ui: &mut egui::Ui, icon: Icon, tip: &str, active: bool, enabled: bool) -> Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(36.0, 36.0), if enabled { Sense::click() } else { Sense::hover() });
    let p = ui.painter();
    let bg = if active {
        ACCENT.gamma_multiply(0.22)
    } else if resp.hovered() && enabled {
        SURF2
    } else {
        Color32::TRANSPARENT
    };
    p.rect_filled(rect.shrink(1.0), CornerRadius::same(9), bg);
    let col = if !enabled {
        DIM.gamma_multiply(0.35)
    } else if active {
        ACCENT
    } else if resp.hovered() {
        Color32::WHITE
    } else {
        TEXT
    };
    icons::paint(p, rect.shrink(8.5), icon, col);
    resp.on_hover_text(tip)
}

/// Export format chip: outlined, lights up on hover.
fn fmt_chip(ui: &mut egui::Ui, label: &str, enabled: bool) -> Response {
    let galley = ui.painter().layout_no_wrap(label.to_string(), bold(12.5), TEXT);
    let size = vec2(galley.size().x + 20.0, 32.0);
    let (rect, resp) = ui.allocate_exact_size(size, if enabled { Sense::click() } else { Sense::hover() });
    let p = ui.painter();
    let hov = resp.hovered() && enabled;
    let pressed = resp.is_pointer_button_down_on() && enabled;
    p.rect_filled(rect, CornerRadius::same(8), if pressed { ACCENT } else if hov { ACCENT.gamma_multiply(0.3) } else { SURF });
    p.rect_stroke(rect, CornerRadius::same(8), Stroke::new(1.0, if hov { ACCENT } else { LINE }), StrokeKind::Inside);
    let tc = if !enabled { DIM.gamma_multiply(0.45) } else if hov { Color32::WHITE } else { TEXT };
    p.galley_with_override_text_color(rect.center() - galley.size() / 2.0, galley, tc);
    resp
}

fn primary_button(ui: &mut egui::Ui, label: &str) -> Response {
    let galley = ui.painter().layout_no_wrap(label.to_string(), bold(14.0), Color32::WHITE);
    let size = vec2(galley.size().x + 32.0, 38.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let base = if resp.hovered() { ACCENT_HOVER } else { ACCENT };
    ui.painter().rect_filled(rect, CornerRadius::same(10), base);
    ui.painter().galley_with_override_text_color(rect.center() - galley.size() / 2.0, galley, Color32::WHITE);
    resp
}

fn sep(ui: &mut egui::Ui) {
    let (r, _) = ui.allocate_exact_size(vec2(9.0, 22.0), Sense::hover());
    ui.painter().vline(r.center().x, r.y_range(), Stroke::new(1.0, LINE));
}

// ---------------------------------------------------------------- app

impl App {
    fn new(cc: &eframe::CreationContext<'_>, path: Option<PathBuf>) -> Self {
        let ctx = cc.egui_ctx.clone();
        setup_style(&ctx);
        let tex = |name: &str, img: image::RgbaImage| {
            let size = [img.width() as usize, img.height() as usize];
            ctx.load_texture(name, egui::ColorImage::from_rgba_unmultiplied(size, img.as_raw()), TextureOptions::LINEAR)
        };
        let logo = tex("logo", appicon::small());
        let mark = tex("mark", appicon::large());
        let mut app = App {
            ctx: ctx.clone(),
            mpv: None,
            surface: Arc::default(),
            soft: None,
            fatal: None,
            path: None,
            folder: Vec::new(),
            idx: 0,
            play: Playback { volume: 100.0, speed: 1.0, ..Default::default() },
            file_error: None,
            info: None,
            show_info: false,
            show_help: false,
            fullscreen: false,
            last_motion: 0.0,
            drag_seek: None,
            job: None,
            toasts: Vec::new(),
            logo,
            mark,
        };
        match Self::start_player(cc) {
            Ok((m, r)) => {
                let c = ctx.clone();
                m.on_wakeup(Box::new(move || c.request_repaint()));
                let c = ctx.clone();
                match r {
                    Renderer::Gl(r) => {
                        r.on_update(Box::new(move || c.request_repaint()));
                        app.surface.lock().unwrap().renderer = Some(r);
                    }
                    Renderer::Sw(r) => {
                        r.on_update(Box::new(move || c.request_repaint()));
                        app.soft = Some(Soft { renderer: r, buf: Vec::new(), size: [0, 0], tex: None, fresh: true, frames: 0 });
                    }
                }
                app.mpv = Some(Arc::new(m));
            }
            Err(e) => app.fatal = Some(format!("{e:#}")),
        }
        if let Some(p) = path {
            app.open(p);
        }
        app
    }

    fn start_player(cc: &eframe::CreationContext<'_>) -> anyhow::Result<(Mpv, Renderer)> {
        let m = Mpv::new(&[
            ("vo", "libmpv"),
            ("hwdec", "auto-safe"),
            ("keep-open", "yes"),
            ("idle", "yes"),
            ("terminal", "no"),
            ("config", "no"),
            ("load-scripts", "no"),
            ("ytdl", "no"),
            ("audio-client-name", "NoBSVideo"),
            ("video-timing-offset", "0"),
            ("screenshot-format", "png"),
            ("volume-max", "150"),
        ])?;
        let r = match cc.get_proc_address.clone() {
            Some(gpa) => Renderer::Gl(GlRenderer::new(&m, Box::new(move |name| gpa(name)))?),
            None => Renderer::Sw(SwRenderer::new(&m)?),
        };
        Ok((m, r))
    }

    fn toast(&mut self, text: impl Into<String>, reveal: Option<PathBuf>, err: bool) {
        let now = self.ctx.input(|i| i.time);
        self.toasts.push(Toast { text: text.into(), until: now + if err { 7.0 } else { 4.5 }, reveal, err });
        self.ctx.request_repaint();
    }

    fn open(&mut self, path: PathBuf) {
        let path = mpv::strip_verbatim(&std::fs::canonicalize(&path).unwrap_or(path));
        let (folder, idx) = formats::siblings(&path);
        self.folder = folder;
        self.idx = idx;
        self.load(path);
    }

    fn load(&mut self, path: PathBuf) {
        self.file_error = None;
        self.info = None;
        self.play.pos = 0.0;
        self.play.dur = 0.0;
        self.play.has_video = false;
        let title = format!("{} — NoBSVideo", formats::file_name(&path));
        self.ctx.send_viewport_cmd(egui::ViewportCommand::Title(title));
        if let Some(m) = &self.mpv {
            if let Err(e) = m.command(&["loadfile", &path.display().to_string()]) {
                self.file_error = Some(e.to_string());
            }
            m.set_flag("pause", false);
        }
        self.path = Some(path);
    }

    fn step_file(&mut self, delta: i32) {
        let n = self.folder.len();
        if n < 2 {
            return;
        }
        self.idx = (self.idx as i32 + delta).rem_euclid(n as i32) as usize;
        let p = self.folder[self.idx].clone();
        self.load(p);
    }

    fn open_dialog(&mut self) {
        let mut d = rfd::FileDialog::new().add_filter("Videos", formats::VIDEO_EXTS).add_filter("All files", &["*"]);
        if let Some(dir) = self.path.as_ref().and_then(|p| p.parent()) {
            d = d.set_directory(dir);
        }
        if let Some(p) = d.pick_file() {
            self.open(p);
        }
    }

    fn cmd(&self, args: &[&str]) {
        if let Some(m) = &self.mpv {
            m.command_async(args);
        }
    }

    fn toggle_pause(&mut self) {
        if let Some(m) = &self.mpv {
            // At the end, play starts over.
            if self.play.paused && self.play.dur > 0.0 && self.play.pos >= self.play.dur - 0.05 {
                m.command_async(&["seek", "0", "absolute"]);
            }
            m.set_flag("pause", !self.play.paused);
            self.play.paused = !self.play.paused;
        }
    }

    fn seek_rel(&self, secs: f64) {
        self.cmd(&["seek", &format!("{secs}"), "relative+exact"]);
    }

    fn set_volume(&mut self, v: f64) {
        let v = v.clamp(0.0, 150.0);
        self.play.volume = v;
        if let Some(m) = &self.mpv {
            m.set_f64("volume", v);
            if self.play.muted {
                m.set_flag("mute", false);
            }
        }
    }

    fn set_speed(&mut self, s: f64) {
        self.play.speed = s;
        if let Some(m) = &self.mpv {
            m.set_f64("speed", s);
        }
    }

    fn speed_step(&mut self, dir: i32) {
        let i = SPEEDS.iter().position(|&s| (s - self.play.speed).abs() < 1e-6).unwrap_or(3) as i32;
        let j = (i + dir).clamp(0, SPEEDS.len() as i32 - 1) as usize;
        self.set_speed(SPEEDS[j]);
    }

    fn toggle_loop(&mut self) {
        if let Some(m) = &self.mpv {
            let _ = m.set_str("loop-file", if self.play.looping { "no" } else { "inf" });
        }
    }

    fn set_fullscreen(&mut self, on: bool) {
        self.fullscreen = on;
        self.ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(on));
    }

    fn export(&mut self, fmt: Export) {
        let Some(p) = self.path.clone() else { return };
        if self.job.is_some() {
            return;
        }
        let c = self.ctx.clone();
        self.job = Some(export::start(&p, fmt, move || c.request_repaint()));
    }

    fn snapshot(&mut self) {
        let (Some(m), Some(p)) = (&self.mpv, &self.path) else { return };
        if !self.play.has_video {
            return;
        }
        let stem = p.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
        let t = mpv::fmt_time(self.play.pos).replace(':', "-");
        let out = formats::unique_out(&p.with_file_name(format!("{stem} {t}.png")), "png");
        match m.command(&["screenshot-to-file", &out.display().to_string(), "video"]) {
            Ok(()) => self.toast(format!("Saved frame {}", formats::file_name(&out)), Some(out), false),
            Err(e) => self.toast(format!("Couldn't save the frame: {e}"), None, true),
        }
    }

    fn delete_current(&mut self) {
        let Some(p) = self.path.clone() else { return };
        // The player holds the file open; let go of it before moving it.
        self.cmd(&["stop"]);
        if let Some(m) = &self.mpv {
            let _ = m.command(&["stop"]);
        }
        match trash::delete(&p) {
            Ok(()) => {
                self.toast(format!("Moved {} to the Recycle Bin", formats::file_name(&p)), None, false);
                self.folder.retain(|q| q != &p);
                if self.folder.is_empty() {
                    self.path = None;
                    self.ctx.send_viewport_cmd(egui::ViewportCommand::Title("NoBSVideo".into()));
                } else {
                    self.idx = self.idx.min(self.folder.len() - 1);
                    let n = self.folder[self.idx].clone();
                    self.load(n);
                }
            }
            Err(e) => {
                self.toast(format!("Couldn't delete: {e}"), None, true);
                self.load(p);
            }
        }
    }

    fn read_info(&self) -> Option<Info> {
        let m = self.mpv.as_ref()?;
        let p = self.path.as_ref()?;
        let mut rows = vec![("File", formats::file_name(p))];
        if let Ok(md) = std::fs::metadata(p) {
            rows.push(("Size", human_bytes(md.len())));
        }
        if let Some(f) = m.get_str("file-format") {
            rows.push(("Container", f.split(',').next().unwrap_or_default().to_string()));
        }
        let (w, h) = (m.get_i64("width").unwrap_or(0), m.get_i64("height").unwrap_or(0));
        if let Some(c) = m.get_str("video-format") {
            rows.push(("Video", c));
            rows.push(("Resolution", format!("{w} × {h}")));
        }
        if let Some(f) = m.get_f64("container-fps") {
            rows.push(("Frame rate", format!("{f:.2}").trim_end_matches('0').trim_end_matches('.').to_string() + " fps"));
        }
        if let Some(a) = m.get_str("audio-codec-name") {
            let ch = m.get_i64("audio-params/channel-count").map(|c| format!(", {c} ch")).unwrap_or_default();
            let sr = m.get_i64("audio-params/samplerate").map(|r| format!(", {:.1} kHz", r as f64 / 1000.0)).unwrap_or_default();
            rows.push(("Audio", format!("{a}{ch}{sr}")));
        }
        if let Some(d) = m.get_f64("duration") {
            rows.push(("Length", mpv::fmt_time(d)));
        }
        if w > 0 {
            let dec = match m.get_str("hwdec-current").as_deref() {
                None | Some("") | Some("no") => "CPU".to_string(),
                Some(h) => format!("GPU ({h})"),
            };
            let draw = if self.soft.is_some() { "CPU (no usable GPU)" } else { "GPU (OpenGL)" };
            rows.push(("Decoding", dec));
            rows.push(("Drawing", draw.to_string()));
        }
        Some(Info { rows, w, h })
    }

    fn poll(&mut self) {
        let Some(m) = self.mpv.clone() else { return };
        while let Some(ev) = m.next_event(0.0) {
            match ev {
                Event::FileLoaded => {
                    self.file_error = None;
                    self.info = None;
                }
                Event::EndFile { error: Some(e), .. } => {
                    self.file_error = Some(format!("Couldn't play this file: {e}"));
                }
                _ => {}
            }
        }
        self.play.pos = m.get_f64("time-pos").unwrap_or(0.0);
        self.play.dur = m.get_f64("duration").unwrap_or(0.0);
        self.play.paused = m.get_flag("pause").unwrap_or(false);
        self.play.volume = m.get_f64("volume").unwrap_or(100.0);
        self.play.muted = m.get_flag("mute").unwrap_or(false);
        self.play.speed = m.get_f64("speed").unwrap_or(1.0);
        self.play.looping = m.get_str("loop-file").map(|s| s != "no").unwrap_or(false);
        self.play.has_video = m.get_str("video-format").is_some();
        if self.info.is_none() && self.play.dur > 0.0 {
            self.info = self.read_info();
        }
        // Frames drive repaints for video; audio-only files still need a ticking clock.
        if self.path.is_some() && !self.play.paused {
            self.ctx.request_repaint_after(std::time::Duration::from_millis(250));
        }

        if let Some(job) = &self.job {
            if let Some(r) = job.take_result() {
                let fmt = job.fmt;
                self.job = None;
                match r {
                    Ok(out) => self.toast(format!("Saved {}", formats::file_name(&out)), Some(out), false),
                    Err(e) if e == "Cancelled" => self.toast(format!("{} export cancelled", fmt.label()), None, false),
                    Err(e) => self.toast(format!("{} export failed: {e}", fmt.label()), None, true),
                }
            } else {
                self.ctx.request_repaint_after(std::time::Duration::from_millis(150));
            }
        }
    }

    fn handle_drops(&mut self) {
        let dropped: Vec<PathBuf> = self.ctx.input(|i| i.raw.dropped_files.iter().map(|f| f.path().to_path_buf()).collect());
        if let Some(p) = dropped.into_iter().find(|p| p.is_file()) {
            self.open(p);
        }
    }

    fn shortcuts(&mut self) {
        let has = self.path.is_some();
        let (ev, mods) = self.ctx.input(|i| (i.events.clone(), i.modifiers));
        for e in ev {
            let egui::Event::Key { key, pressed: true, .. } = e else { continue };
            match key {
                Key::O if mods.command => self.open_dialog(),
                Key::Space | Key::K if has => self.toggle_pause(),
                Key::ArrowLeft if has => self.seek_rel(if mods.shift { -1.0 } else { -5.0 }),
                Key::ArrowRight if has => self.seek_rel(if mods.shift { 1.0 } else { 5.0 }),
                Key::J if has => self.seek_rel(-10.0),
                Key::L if has => self.seek_rel(10.0),
                Key::Comma if has => self.cmd(&["frame-back-step"]),
                Key::Period if has => self.cmd(&["frame-step"]),
                Key::Home if has => self.cmd(&["seek", "0", "absolute"]),
                Key::ArrowUp => self.set_volume(self.play.volume + 5.0),
                Key::ArrowDown => self.set_volume(self.play.volume - 5.0),
                Key::M => {
                    if let Some(m) = &self.mpv {
                        m.set_flag("mute", !self.play.muted);
                    }
                }
                Key::PageDown | Key::N => self.step_file(1),
                Key::PageUp | Key::P => self.step_file(-1),
                Key::OpenBracket => self.speed_step(-1),
                Key::CloseBracket => self.speed_step(1),
                Key::Backspace => self.set_speed(1.0),
                Key::R => self.toggle_loop(),
                Key::S if has && !mods.command => self.snapshot(),
                Key::I => self.show_info = !self.show_info,
                Key::F | Key::F11 | Key::Enter => self.set_fullscreen(!self.fullscreen),
                Key::Escape if self.fullscreen => self.set_fullscreen(false),
                Key::Escape => self.show_help = false,
                Key::Delete if has => self.delete_current(),
                Key::F1 => self.show_help = !self.show_help,
                _ => {}
            }
        }
    }

    // ------------------------------------------------------------ layout

    fn top_bar(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_centered(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            let (r, _) = ui.allocate_exact_size(vec2(28.0, 28.0), Sense::hover());
            ui.painter().image(self.logo.id(), r, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
            ui.add_space(6.0);
            let title = self.path.as_ref().map(|p| formats::file_name(p)).unwrap_or_else(|| "NoBSVideo".into());
            ui.add(egui::Label::new(RichText::new(title).font(bold(14.5))).truncate());
            if let Some(i) = &self.info {
                if i.w > 0 {
                    ui.add_space(6.0);
                    ui.label(RichText::new(format!("{}×{}", i.w, i.h)).color(DIM).small());
                }
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                self.main_menu(ui);
                if icon_button(ui, Icon::Full, "Full screen (F)", self.fullscreen, true).clicked() {
                    self.set_fullscreen(!self.fullscreen);
                }
                if icon_button(ui, Icon::Info, "File info (I)", self.show_info, self.path.is_some()).clicked() {
                    self.show_info = !self.show_info;
                }
                if icon_button(ui, Icon::Open, "Open (Ctrl+O)", false, true).clicked() {
                    self.open_dialog();
                }
            });
        });
    }

    fn main_menu(&mut self, ui: &mut egui::Ui) {
        let r = ui.menu_button(RichText::new("  •••  ").font(bold(14.0)), |ui| {
            ui.set_min_width(280.0);
            if ui.button("Open video…   Ctrl+O").clicked() {
                ui.close();
                self.open_dialog();
            }
            ui.separator();
            let reg = if cfg!(windows) { "Register locally (default app + Peek preview)" } else { "Register locally (default app)" };
            if ui.button(reg).clicked() {
                ui.close();
                match register::register() {
                    Ok(m) => self.toast(m, None, false),
                    Err(e) => self.toast(format!("Couldn't register: {e}"), None, true),
                }
            }
            if ui.button("Unregister").clicked() {
                ui.close();
                match register::unregister() {
                    Ok(m) => self.toast(m, None, false),
                    Err(e) => self.toast(format!("Couldn't unregister: {e}"), None, true),
                }
            }
            ui.separator();
            if ui.button("Keyboard shortcuts   F1").clicked() {
                ui.close();
                self.show_help = true;
            }
            ui.label(RichText::new(format!("NoBSVideo {}", env!("CARGO_PKG_VERSION"))).small().color(DIM));
        });
        r.response.on_hover_text("Menu");
    }

    fn seek_bar(&mut self, ui: &mut egui::Ui) {
        let w = ui.available_width();
        let (rect, resp) = ui.allocate_exact_size(vec2(w, 18.0), Sense::click_and_drag());
        let dur = self.play.dur;
        let enabled = dur > 0.0;
        let at = |x: f32| (((x - rect.left()) / rect.width()).clamp(0.0, 1.0) as f64) * dur;
        if enabled {
            if let Some(p) = resp.interact_pointer_pos() {
                if resp.dragged() || resp.drag_started() {
                    let t = at(p.x);
                    if self.drag_seek.map(|o| (o - t).abs() > 0.03).unwrap_or(true) {
                        self.cmd(&["seek", &format!("{t}"), "absolute+keyframes"]);
                    }
                    self.drag_seek = Some(t);
                }
                if resp.clicked() || resp.drag_stopped() {
                    self.cmd(&["seek", &format!("{}", at(p.x)), "absolute+exact"]);
                    self.drag_seek = None;
                }
            }
            if resp.drag_stopped() {
                self.drag_seek = None;
            }
        }
        let hot = enabled && (resp.hovered() || resp.dragged());
        let shown = self.drag_seek.unwrap_or(self.play.pos);
        let frac = if enabled { (shown / dur).clamp(0.0, 1.0) as f32 } else { 0.0 };
        let p = ui.painter();
        let track = Rect::from_center_size(rect.center(), vec2(rect.width(), if hot { 6.0 } else { 4.0 }));
        p.rect_filled(track, CornerRadius::same(3), SURF2);
        let mut done = track;
        done.set_right(track.left() + track.width() * frac);
        p.rect_filled(done, CornerRadius::same(3), ACCENT);
        if hot {
            p.circle_filled(pos2(done.right(), track.center().y), 7.0, Color32::WHITE);
            if let Some(h) = resp.hover_pos() {
                let t = mpv::fmt_time(at(h.x));
                let g = p.layout_no_wrap(t, FontId::proportional(12.5), Color32::WHITE);
                let r = Rect::from_center_size(pos2(h.x.clamp(rect.left() + 30.0, rect.right() - 30.0), rect.top() - 16.0), g.size() + vec2(14.0, 6.0));
                let lp = ui.ctx().layer_painter(egui::LayerId::new(egui::Order::Tooltip, egui::Id::unique("seektip")));
                lp.rect_filled(r, CornerRadius::same(6), Color32::from_black_alpha(220));
                lp.galley(r.center() - g.size() / 2.0, g, Color32::WHITE);
            }
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
    }

    fn controls(&mut self, ui: &mut egui::Ui) {
        let has = self.path.is_some();
        ui.horizontal_centered(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            let (icon, tip) = if self.play.paused { (Icon::Play, "Play (Space)") } else { (Icon::Pause, "Pause (Space)") };
            if icon_button(ui, icon, tip, false, has).clicked() {
                self.toggle_pause();
            }
            let multi = self.folder.len() > 1;
            if icon_button(ui, Icon::Prev, "Previous video in folder (PgUp)", false, multi).clicked() {
                self.step_file(-1);
            }
            if icon_button(ui, Icon::Next, "Next video in folder (PgDn)", false, multi).clicked() {
                self.step_file(1);
            }
            ui.add_space(6.0);
            let t = format!("{} / {}", mpv::fmt_time(self.drag_seek.unwrap_or(self.play.pos)), mpv::fmt_time(self.play.dur));
            ui.label(RichText::new(t).color(if has { TEXT } else { DIM }).font(FontId::monospace(13.0)));
            ui.add_space(6.0);
            let (vi, vt) = if self.play.muted || self.play.volume < 0.5 { (Icon::Mute, "Unmute (M)") } else { (Icon::Volume, "Mute (M)") };
            if icon_button(ui, vi, vt, false, true).clicked() {
                if let Some(m) = &self.mpv {
                    m.set_flag("mute", !self.play.muted);
                }
            }
            let mut v = self.play.volume as f32;
            let r = ui.add(egui::Slider::new(&mut v, 0.0..=100.0).show_value(false)).on_hover_text(format!("Volume {v:.0}% (↑ ↓)"));
            if r.changed() {
                self.set_volume(v as f64);
            }
            ui.add_space(4.0);
            let sp = format!("{}×", format!("{:.2}", self.play.speed).trim_end_matches('0').trim_end_matches('.'));
            let sr = ui
                .add(egui::Button::new(RichText::new(sp).font(bold(12.5))).min_size(vec2(44.0, 30.0)).corner_radius(8))
                .on_hover_text("Speed: click for faster, right-click for slower ([ ])");
            if sr.clicked() {
                // 1 → 1.25 → 1.5 → 2 → back to 1
                let i = SPEEDS.iter().position(|&s| (s - self.play.speed).abs() < 1e-6).unwrap_or(3);
                self.set_speed(if i >= 3 && i + 1 < SPEEDS.len() { SPEEDS[i + 1] } else { 1.0 });
            }
            if sr.secondary_clicked() {
                self.speed_step(-1);
            }
            if icon_button(ui, Icon::Loop, "Repeat (R)", self.play.looping, has).clicked() {
                self.toggle_loop();
            }

            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                if icon_button(ui, Icon::Trash, "Move to Recycle Bin (Del)", false, has).clicked() {
                    self.delete_current();
                }
                if icon_button(ui, Icon::Folder, "Show in folder", false, has).clicked() {
                    if let Some(p) = &self.path {
                        reveal(p);
                    }
                }
                sep(ui);
                if let Some(job) = &self.job {
                    let cancel = icon_button(ui, Icon::Close, "Cancel export", false, true).clicked();
                    let f = job.fraction();
                    ui.add(egui::ProgressBar::new(f).desired_width(160.0).desired_height(10.0).fill(ACCENT));
                    ui.label(RichText::new(format!("{} {:.0}%", job.fmt.label(), f * 100.0)).font(bold(12.5)));
                    if cancel {
                        job.cancel.store(true, std::sync::atomic::Ordering::Relaxed);
                    }
                } else {
                    if icon_button(ui, Icon::Camera, "Save this frame as PNG (S)", false, has && self.play.has_video).clicked() {
                        self.snapshot();
                    }
                    for f in Export::ALL.into_iter().rev() {
                        let enabled = has && (f == Export::Mp3 || self.play.has_video);
                        if fmt_chip(ui, f.label(), enabled).on_hover_text(format!("Save a .{} copy next to the original. {}", f.ext(), f.hint())).clicked() {
                            self.export(f);
                        }
                    }
                    ui.label(RichText::new("Export").color(DIM));
                }
            });
        });
    }

    fn bottom(&mut self, ui: &mut egui::Ui) {
        ui.add_space(6.0);
        self.seek_bar(ui);
        ui.add_space(2.0);
        ui.allocate_ui(vec2(ui.available_width(), 44.0), |ui| self.controls(ui));
    }

    fn video_area(&mut self, ui: &mut egui::Ui) {
        let rect = ui.max_rect();
        let resp = ui.interact(rect, egui::Id::unique("video"), Sense::click());
        let p = ui.painter_at(rect);
        p.rect_filled(rect, CornerRadius::ZERO, BG);

        if let Some(e) = &self.fatal {
            p.text(rect.center() - vec2(0.0, 14.0), Align2::CENTER_CENTER, "The video engine didn't start", bold(18.0), TEXT);
            p.text(rect.center() + vec2(0.0, 14.0), Align2::CENTER_CENTER, e, FontId::proportional(13.0), DIM);
            return;
        }
        if self.path.is_none() {
            let c = rect.center();
            let mr = Rect::from_center_size(c - vec2(0.0, 130.0), vec2(132.0, 132.0));
            p.image(self.mark.id(), mr, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
            p.text(c - vec2(0.0, 40.0), Align2::CENTER_CENTER, "Drop a video here", bold(22.0), TEXT);
            p.text(c - vec2(0.0, 12.0), Align2::CENTER_CENTER, "or", FontId::proportional(14.0), DIM);
            let mut child = ui.new_child(egui::UiBuilder::new().max_rect(Rect::from_center_size(c + vec2(0.0, 26.0), vec2(160.0, 40.0))).layout(Layout::top_down(Align::Center)));
            if primary_button(&mut child, "Open a video").clicked() {
                self.open_dialog();
            }
            return;
        }

        if self.play.has_video && let Some(soft) = &mut self.soft {
            soft.paint(&self.ctx, &p, rect);
        } else if self.play.has_video {
            let s = self.surface.clone();
            let cb = egui_glow::CallbackFn::new(move |info, painter| {
                s.lock().unwrap().draw(painter.gl(), info.viewport_in_pixels(), info.clip_rect_in_pixels());
            });
            ui.painter().add(egui::PaintCallback { rect, callback: Arc::new(cb) });
        } else if self.file_error.is_none() && self.play.dur > 0.0 {
            p.text(rect.center(), Align2::CENTER_CENTER, "♪  audio only", bold(18.0), DIM);
        }
        if let Some(e) = &self.file_error {
            p.text(rect.center(), Align2::CENTER_CENTER, e, FontId::proportional(15.0), DANGER);
        }
        if self.play.paused && self.play.dur > 0.0 && self.drag_seek.is_none() {
            let c = rect.center();
            p.circle_filled(c, 34.0, Color32::from_black_alpha(150));
            icons::paint(&p, Rect::from_center_size(c + vec2(3.0, 0.0), vec2(34.0, 34.0)), Icon::Play, Color32::WHITE);
        }
        if resp.clicked() {
            self.toggle_pause();
        }
        if resp.double_clicked() {
            self.set_fullscreen(!self.fullscreen);
        }
        let scroll = ui.input(|i| if resp.hovered() { i.smooth_scroll_delta.y } else { 0.0 });
        if scroll != 0.0 {
            self.set_volume(self.play.volume + scroll as f64 * 0.1);
        }
    }

    fn info_ui(&mut self) {
        if !self.show_info {
            return;
        }
        let Some(info) = self.info.clone() else { return };
        egui::Area::new(egui::Id::unique("info"))
            .anchor(Align2::RIGHT_TOP, vec2(-14.0, if self.fullscreen { 14.0 } else { 70.0 }))
            .show(&self.ctx, |ui| {
                egui::Frame::new()
                    .fill(Color32::from_rgba_unmultiplied(21, 22, 28, 235))
                    .stroke(Stroke::new(1.0, LINE))
                    .corner_radius(12)
                    .inner_margin(Margin::same(14))
                    .show(ui, |ui| {
                        ui.set_max_width(340.0);
                        egui::Grid::new("info-grid").num_columns(2).min_col_width(70.0).spacing(vec2(16.0, 6.0)).show(ui, |ui| {
                            for (k, v) in &info.rows {
                                ui.label(RichText::new(*k).color(DIM));
                                ui.add(egui::Label::new(RichText::new(v).color(TEXT)).wrap());
                                ui.end_row();
                            }
                        });
                    });
            });
    }

    fn toasts_ui(&mut self) {
        let now = self.ctx.input(|i| i.time);
        self.toasts.retain(|t| t.until > now);
        if self.toasts.is_empty() {
            return;
        }
        let mut reveal_p = None;
        let mut y = -120.0;
        for (i, t) in self.toasts.iter().enumerate().rev() {
            let resp = egui::Area::new(egui::Id::NULL.with(("toast", i)))
                .anchor(Align2::CENTER_BOTTOM, vec2(0.0, y))
                .order(egui::Order::Foreground)
                .show(&self.ctx, |ui| {
                    egui::Frame::new()
                        .fill(Color32::from_rgb(36, 38, 48))
                        .stroke(Stroke::new(1.0, if t.err { DANGER } else { LINE }))
                        .corner_radius(12)
                        .inner_margin(Margin::symmetric(16, 10))
                        .show(ui, |ui| {
                            ui.set_max_width(640.0);
                            ui.horizontal(|ui| {
                                let (r, _) = ui.allocate_exact_size(vec2(8.0, 8.0), Sense::hover());
                                ui.painter().circle_filled(r.center(), 4.0, if t.err { DANGER } else { ACCENT2 });
                                ui.add(egui::Label::new(RichText::new(&t.text).color(TEXT)).wrap());
                                if let Some(p) = &t.reveal {
                                    if ui.link("Show in folder").clicked() {
                                        reveal_p = Some(p.clone());
                                    }
                                }
                            });
                        });
                });
            y -= resp.response.rect.height() + 8.0;
        }
        if let Some(p) = reveal_p {
            reveal(&p);
        }
        let next = self.toasts.iter().map(|t| t.until).fold(f64::MAX, f64::min);
        self.ctx.request_repaint_after(std::time::Duration::from_secs_f64((next - now).max(0.05)));
    }

    fn help_ui(&mut self) {
        let mut open = self.show_help;
        egui::Window::new(RichText::new("Keyboard shortcuts").font(bold(16.0)))
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .anchor(Align2::CENTER_CENTER, vec2(0.0, 0.0))
            .show(&self.ctx, |ui| {
                egui::Grid::new("keys").num_columns(2).spacing(vec2(28.0, 6.0)).show(ui, |ui| {
                    for (k, v) in [
                        ("Space or K · click", "Play / pause"),
                        ("← / →", "Back / forward 5 s (Shift: 1 s)"),
                        ("J / L", "Back / forward 10 s"),
                        (", / .", "Previous / next frame"),
                        ("↑ / ↓ · wheel", "Volume"),
                        ("M", "Mute"),
                        ("[ / ] · Backspace", "Slower / faster · normal speed"),
                        ("R", "Repeat"),
                        ("PgUp / PgDn", "Previous / next video in the folder"),
                        ("S", "Save the current frame as PNG"),
                        ("F · F11 · double-click", "Full screen"),
                        ("I", "File info"),
                        ("Delete", "Move to Recycle Bin (no prompt)"),
                        ("Ctrl+O", "Open"),
                    ] {
                        ui.label(RichText::new(k).font(bold(13.0)).color(ACCENT));
                        ui.label(v);
                        ui.end_row();
                    }
                });
            });
        self.show_help = open;
    }

    /// For UI tests: `NBV_SNAPSHOT=out.png` captures the window after
    /// `NBV_SNAPSHOT_FRAME` frames (default 90) and quits. Next to it,
    /// out.png.txt says how the player did, for CI to check.
    fn self_snapshot(&mut self) {
        let Ok(out) = std::env::var("NBV_SNAPSHOT") else { return };
        let at: u64 = std::env::var("NBV_SNAPSHOT_FRAME").ok().and_then(|s| s.parse().ok()).unwrap_or(90);
        let frame = self.ctx.cumulative_frame_nr();
        if frame == 5 {
            for s in std::env::var("NBV_SNAPSHOT_SETUP").unwrap_or_default().split(',') {
                match s {
                    "info" => self.show_info = true,
                    "help" => self.show_help = true,
                    "pause" => {
                        if let Some(m) = &self.mpv {
                            m.set_flag("pause", true);
                        }
                    }
                    "export" => self.export(Export::Gif),
                    "export-webm" => self.export(Export::WebM),
                    _ => {}
                }
            }
        }
        if frame == at {
            let player = match (&self.fatal, &self.mpv) {
                (Some(e), _) => format!("error: {e}"),
                (None, Some(_)) => "ok".to_string(),
                (None, None) => "none".to_string(),
            };
            let report = [
                format!("player={player}"),
                format!("drawing={}", if self.soft.is_some() { "cpu" } else { "gpu" }),
                format!("cpu_frames={}", self.soft.as_ref().map_or(0, |s| s.frames)),
                format!("has_video={}", self.play.has_video),
                format!("position={:.2}", self.play.pos),
                format!("vulkan={}", mpv::loaded_vulkan().unwrap_or_default()),
            ]
            .join("\n");
            let _ = std::fs::write(format!("{out}.txt"), report);
            let c2 = self.ctx.clone();
            self.ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(egui::ScreenshotCallback::new(move |img| {
                let [w, h] = img.size;
                let bytes: Vec<u8> = img.pixels.iter().flat_map(|c| c.to_array()).collect();
                if let Some(rgba) = image::RgbaImage::from_raw(w as u32, h as u32, bytes) {
                    let _ = rgba.save(&out);
                }
                c2.send_viewport_cmd(egui::ViewportCommand::Close);
                c2.request_repaint();
            })));
        }
        if frame < at + 300 {
            self.ctx.request_repaint();
        } else {
            self.ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }
}

impl eframe::App for App {
    fn ui(&mut self, root: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.poll();
        self.handle_drops();
        self.shortcuts();

        let (now, moved, pointer) = self.ctx.input(|i| (i.time, i.pointer.delta() != egui::Vec2::ZERO || i.pointer.any_down(), i.pointer.hover_pos()));
        if moved {
            self.last_motion = now;
        }
        let idle = now - self.last_motion > HIDE_AFTER;

        if !self.fullscreen {
            egui::Panel::top("top")
                .exact_size(52.0)
                .frame(egui::Frame::new().fill(PANEL).inner_margin(Margin::symmetric(12, 0)).stroke(Stroke::new(1.0, LINE)))
                .show(root, |ui| self.top_bar(ui));
            egui::Panel::bottom("bottom")
                .exact_size(78.0)
                .frame(egui::Frame::new().fill(PANEL).inner_margin(Margin::symmetric(14, 0)).stroke(Stroke::new(1.0, LINE)))
                .show(root, |ui| self.bottom(ui));
        }
        egui::CentralPanel::default().frame(egui::Frame::new().fill(BG)).show(root, |ui| self.video_area(ui));

        if self.fullscreen {
            let ctx = self.ctx.clone();
            let screen = ctx.content_rect();
            let near_bottom = pointer.map(|p| p.y > screen.bottom() - 110.0).unwrap_or(false);
            let show = !idle || near_bottom || self.play.paused || self.job.is_some();
            if show {
                egui::Area::new(egui::Id::unique("fs-bar"))
                    .anchor(Align2::CENTER_BOTTOM, vec2(0.0, 0.0))
                    .order(egui::Order::Foreground)
                    .show(&ctx, |ui| {
                        egui::Frame::new()
                            .fill(Color32::from_rgba_unmultiplied(14, 15, 20, 225))
                            .inner_margin(Margin::symmetric(18, 0))
                            .show(ui, |ui| {
                                ui.set_width(screen.width() - 36.0);
                                ui.set_height(78.0);
                                self.bottom(ui);
                            });
                    });
            } else {
                self.ctx.set_cursor_icon(CursorIcon::None);
                self.ctx.request_repaint_after(std::time::Duration::from_millis(500));
            }
            if !idle {
                self.ctx.request_repaint_after(std::time::Duration::from_secs_f64(HIDE_AFTER));
            }
        }
        self.info_ui();
        self.toasts_ui();
        self.help_ui();
        self.self_snapshot();
    }

    fn on_exit(&mut self, gl: Option<&glow::Context>) {
        // Cancel an export in progress and let it delete its partial file.
        if let Some(j) = self.job.take() {
            j.cancel.store(true, std::sync::atomic::Ordering::Relaxed);
            let until = std::time::Instant::now() + std::time::Duration::from_secs(5);
            while j.result.lock().unwrap().is_none() && std::time::Instant::now() < until {
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
        }
        let mut s = self.surface.lock().unwrap();
        if let Some(gl) = gl {
            s.free(gl);
        }
        s.renderer = None; // before the player itself goes away
        drop(s);
        self.soft = None;
        self.mpv = None;
    }
}
