#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
//! NoBSVideo (`nbv`): double-click a video, it plays. One click exports a copy.

mod app;
mod appicon;
mod export;
mod formats;
mod gpu;
mod icons;
mod mpv;
mod player;
#[cfg(windows)]
mod preview;
mod register;
mod titlebar;
mod reveal;

use std::path::PathBuf;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let Some(first) = args.first() {
        let f = first.to_ascii_lowercase();
        // COM starts us with -Embedding to serve the Peek / Explorer preview.
        if f == "-embedding" || f == "/embedding" {
            #[cfg(windows)]
            preview::serve();
            return;
        }
        if f.starts_with("--") || f == "-h" || f == "/?" {
            attach_console();
            std::process::exit(cli(&args));
        }
    }
    if let Err(e) = app::run(args.first().map(PathBuf::from)) {
        // A GUI exe has no console, so say it where it can be seen.
        show_error(&format!(
            "NoBSVideo could not open its window ({e}).\n\nIt draws with OpenGL 3 or, failing that, DirectX 12."
        ));
    }
}

#[cfg(windows)]
fn show_error(msg: &str) {
    use windows::Win32::UI::WindowsAndMessaging::{MB_ICONERROR, MB_OK, MessageBoxW};
    let text: Vec<u16> = msg.encode_utf16().chain([0]).collect();
    let title: Vec<u16> = "NoBSVideo".encode_utf16().chain([0]).collect();
    unsafe {
        MessageBoxW(None, windows::core::PCWSTR(text.as_ptr()), windows::core::PCWSTR(title.as_ptr()), MB_OK | MB_ICONERROR);
    }
}

#[cfg(not(windows))]
fn show_error(msg: &str) {
    eprintln!("{msg}");
}

fn cli(args: &[String]) -> i32 {
    match args[0].as_str() {
        "--convert" if args.len() >= 3 => export::cli(&args[1], &args[2..]),
        "--register" => report(register::register()),
        "--unregister" => report(register::unregister()),
        "--sample" if args.len() >= 2 => report(export::sample(&PathBuf::from(&args[1]), args.get(2).map(String::as_str), 8).map(|_| args[1].clone())),
        #[cfg(windows)]
        "--preview-test" if args.len() == 3 => report(preview::self_test(&args[1], &args[2]).map(|_| args[2].clone())),
        "--version" => {
            println!("nbv {}", env!("CARGO_PKG_VERSION"));
            0
        }
        _ => {
            println!(
                "nbv video                              play\n\
                 nbv --convert mp4|webm|gif|mp3 <files or folders>   save copies next to the originals\n\
                 nbv --register | --unregister          default app, Explorer menu, Peek preview\n\
                 nbv --version"
            );
            0
        }
    }
}

fn report(r: anyhow::Result<String>) -> i32 {
    match r {
        Ok(m) => {
            println!("{m}");
            0
        }
        Err(e) => {
            eprintln!("{e:#}");
            1
        }
    }
}

/// The release build has no console window; borrow the parent's for CLI output.
fn attach_console() {
    #[cfg(windows)]
    unsafe {
        use windows::Win32::System::Console::{AttachConsole, ATTACH_PARENT_PROCESS};
        let _ = AttachConsole(ATTACH_PARENT_PROCESS);
    }
}
