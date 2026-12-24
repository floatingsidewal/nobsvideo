//! "Register locally": offer nbv as the video app, add a "Convert with
//! NoBSVideo" menu to Explorer, and register the preview handler that PowerToys
//! Peek and the Explorer preview pane use. Everything is per-user (HKCU).

use anyhow::Result;

/// The preview handler's COM class id.
pub const PREVIEW_CLSID: &str = "{488702a8-51e3-41b9-984f-85221f29a42e}";

#[cfg(windows)]
pub fn preview_guid() -> windows::core::GUID {
    windows::core::GUID::from_u128(0x488702a8_51e3_41b9_984f_85221f29a42e)
}

#[cfg(windows)]
pub use win::{register, unregister};

#[cfg(not(windows))]
pub fn register() -> Result<String> {
    anyhow::bail!("Registering is Windows-only for now. On this system, use your file manager's \"Open with\".")
}
#[cfg(not(windows))]
pub fn unregister() -> Result<String> {
    anyhow::bail!("Nothing to unregister on this system")
}

#[cfg(windows)]
mod win {
    use super::*;
    use crate::formats::{self, Export, VIDEO_EXTS};
    use crate::mpv;
    use anyhow::{Context, bail};
    use std::path::{Path, PathBuf};
    use winreg::enums::*;
    use winreg::RegKey;

    const PROGID: &str = "NoBSVideo.Video";
    const APP: &str = "NoBSVideo";
    const MENU: &str = "NoBSVideo.Menu";
    const PREVIEW_SHELLEX: &str = "shellex\\{8895b1c6-b41f-4c1c-a562-0d564250836f}";

    fn install_dir() -> Result<PathBuf> {
        Ok(PathBuf::from(std::env::var("LOCALAPPDATA")?).join("Programs").join("NoBSVideo"))
    }

    /// A file that goes wherever nbv goes.
    struct RuntimeFile {
        name: &'static str,
        /// nbv can't run without it, and every build has it.
        required: bool,
        licence: bool,
    }

    /// The files in runtime-files.txt; build.ps1 packages from the same list.
    fn runtime_files() -> impl Iterator<Item = RuntimeFile> {
        include_str!("../runtime-files.txt")
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty() && !l.starts_with('#'))
            .map(|l| {
                let mut words = l.split_whitespace();
                let name = words.next().unwrap_or_default();
                let tags: Vec<&str> = words.collect();
                let licence = tags.contains(&"licence");
                RuntimeFile { name, required: !licence && !tags.contains(&"optional"), licence }
            })
    }

    /// Copies a downloaded nbv, its DLLs and licences into the user's Programs folder. A
    /// winget copy is used where it is, so `winget upgrade` keeps it current.
    fn install() -> Result<PathBuf> {
        let src_dir = mpv::exe_dir();
        let src = src_dir.join("nbv.exe");
        let managed = src_dir.to_string_lossy().to_lowercase().contains("\\winget\\");
        if managed {
            return Ok(src);
        }
        let dir = install_dir()?;
        if std::fs::canonicalize(&src_dir).ok() == std::fs::canonicalize(&dir).ok() {
            return Ok(src);
        }
        copy_runtime_files(&src_dir, &dir)?;
        Ok(dir.join("nbv.exe"))
    }

    /// Copies the runtime files, keeping any previous copy as `.old`. Checks they
    /// are all there first, so a broken folder never replaces a working copy.
    fn copy_runtime_files(src_dir: &Path, dir: &Path) -> Result<()> {
        for RuntimeFile { name, required, .. } in runtime_files() {
            if required && !src_dir.join(name).exists() {
                bail!("{name} is missing from {}", src_dir.display());
            }
        }
        std::fs::create_dir_all(dir)?;
        for RuntimeFile { name, licence, .. } in runtime_files() {
            let (from, to) = (src_dir.join(name), dir.join(name));
            if !from.exists() {
                continue;
            }
            if to.exists() && !licence {
                // A running exe or loaded DLL can be renamed but not overwritten.
                let old = dir.join(format!("{name}.old"));
                let _ = std::fs::remove_file(&old);
                let _ = std::fs::rename(&to, &old);
            }
            std::fs::copy(&from, &to).with_context(|| format!("copying {name}"))?;
        }
        Ok(())
    }

    pub fn register() -> Result<String> {
        let exe = install()?;
        let exe_s = exe.display().to_string();
        let icon = format!("\"{exe_s}\",0");
        let open_cmd = format!("\"{exe_s}\" \"%1\"");

        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        let (classes, _) = hkcu.create_subkey("Software\\Classes")?;

        let (pk, _) = classes.create_subkey(PROGID)?;
        pk.set_value("", &"Video (NoBSVideo)")?;
        pk.set_value("FriendlyTypeName", &"Video")?;
        pk.create_subkey("DefaultIcon")?.0.set_value("", &icon)?;
        pk.create_subkey("shell\\open\\command")?.0.set_value("", &open_cmd)?;
        pk.create_subkey(PREVIEW_SHELLEX)?.0.set_value("", &PREVIEW_CLSID)?;

        let (app, _) = classes.create_subkey("Applications\\nbv.exe")?;
        app.set_value("FriendlyAppName", &APP)?;
        app.create_subkey("DefaultIcon")?.0.set_value("", &icon)?;
        app.create_subkey("shell\\open\\command")?.0.set_value("", &open_cmd)?;
        let (types, _) = app.create_subkey("SupportedTypes")?;

        let (cap, _) = hkcu.create_subkey("Software\\NoBSVideo\\Capabilities")?;
        cap.set_value("ApplicationName", &APP)?;
        cap.set_value("ApplicationDescription", &"A video player that opens fast and gets out of the way.")?;
        cap.set_value("ApplicationIcon", &icon)?;
        let (fa, _) = cap.create_subkey("FileAssociations")?;

        for ext in VIDEO_EXTS {
            let e = format!(".{ext}");
            classes.create_subkey(format!("{e}\\OpenWithProgids"))?.0.set_value(PROGID, &"")?;
            types.set_value(&e, &"")?;
            fa.set_value(&e, &PROGID)?;
            let (v, _) = classes.create_subkey(format!("SystemFileAssociations\\{e}\\shell\\NoBSVideo"))?;
            v.set_value("MUIVerb", &"Convert with NoBSVideo")?;
            v.set_value("Icon", &icon)?;
            v.set_value("MultiSelectModel", &"Player")?;
            v.set_value("ExtendedSubCommandsKey", &MENU)?;
        }
        hkcu.create_subkey("Software\\RegisteredApplications")?
            .0
            .set_value(APP, &"Software\\NoBSVideo\\Capabilities")?;

        let _ = classes.delete_subkey_all(MENU);
        for (i, f) in Export::ALL.into_iter().enumerate() {
            let (k, _) = classes.create_subkey(format!("{MENU}\\shell\\{i:02}{}", f.ext()))?;
            k.set_value("MUIVerb", &format!("To {}", f.label()))?;
            k.create_subkey("command")?.0.set_value("", &format!("\"{exe_s}\" --convert {} \"%1\"", f.ext()))?;
        }

        // The preview handler: a COM local server in this same exe.
        let (clsid, _) = classes.create_subkey(format!("CLSID\\{PREVIEW_CLSID}"))?;
        clsid.set_value("", &"NoBSVideo preview")?;
        clsid.set_value("DisplayName", &"NoBSVideo preview")?;
        clsid.create_subkey("LocalServer32")?.0.set_value("", &format!("\"{exe_s}\""))?;
        hkcu.create_subkey("Software\\Microsoft\\Windows\\CurrentVersion\\PreviewHandlers")?
            .0
            .set_value(PREVIEW_CLSID, &"NoBSVideo preview")?;
        // Only for formats Peek can't play itself, so Peek's own player keeps the rest.
        for ext in formats::preview_exts() {
            classes.create_subkey(format!(".{ext}\\{PREVIEW_SHELLEX}"))?.0.set_value("", &PREVIEW_CLSID)?;
        }

        notify();
        let _ = std::process::Command::new("explorer.exe")
            .arg("ms-settings:defaultapps?registeredAppUser=NoBSVideo")
            .spawn();
        Ok(format!(
            "Registered {exe_s}. Windows Settings is open: click \"Set default\" there to make NoBSVideo your video app."
        ))
    }

    pub fn unregister() -> Result<String> {
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        let classes = hkcu.open_subkey_with_flags("Software\\Classes", KEY_ALL_ACCESS)?;
        for k in [PROGID, "Applications\\nbv.exe", MENU, &format!("CLSID\\{PREVIEW_CLSID}")] {
            let _ = classes.delete_subkey_all(k);
        }
        for ext in VIDEO_EXTS {
            let e = format!(".{ext}");
            if let Ok(k) = classes.open_subkey_with_flags(format!("{e}\\OpenWithProgids"), KEY_ALL_ACCESS) {
                let _ = k.delete_value(PROGID);
            }
            let _ = classes.delete_subkey_all(format!("SystemFileAssociations\\{e}\\shell\\NoBSVideo"));
            // Remove our preview handler only where it is still ours.
            let key = format!("{e}\\{PREVIEW_SHELLEX}");
            if let Ok(k) = classes.open_subkey(&key) {
                let v: String = k.get_value("").unwrap_or_default();
                if v.eq_ignore_ascii_case(PREVIEW_CLSID) {
                    let _ = classes.delete_subkey_all(&key);
                }
            }
        }
        let _ = hkcu.delete_subkey_all("Software\\NoBSVideo");
        if let Ok(k) = hkcu.open_subkey_with_flags("Software\\RegisteredApplications", KEY_ALL_ACCESS) {
            let _ = k.delete_value(APP);
        }
        if let Ok(k) =
            hkcu.open_subkey_with_flags("Software\\Microsoft\\Windows\\CurrentVersion\\PreviewHandlers", KEY_ALL_ACCESS)
        {
            let _ = k.delete_value(PREVIEW_CLSID);
        }
        notify();
        Ok("NoBSVideo is no longer registered. Any installed copy stays in your local Programs folder.".into())
    }

    fn notify() {
        use windows::Win32::UI::Shell::{SHChangeNotify, SHCNE_ASSOCCHANGED, SHCNF_IDLIST};
        unsafe { SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, None, None) };
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        /// A fresh folder holding `files`, each with its own name and `tag` in it.
        fn folder(test: &str, sub: &str, files: &[&str], tag: &str) -> PathBuf {
            let d = std::env::temp_dir().join(format!("nbv-reg-{test}-{}", std::process::id())).join(sub);
            std::fs::create_dir_all(&d).unwrap();
            for f in files {
                std::fs::write(d.join(f), format!("{f} {tag}")).unwrap();
            }
            d
        }

        fn names(d: &Path) -> Vec<String> {
            let mut v: Vec<String> =
                std::fs::read_dir(d).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
            v.sort();
            v
        }

        #[test]
        fn list_says_what_nbv_needs_to_run() {
            let to_run: Vec<_> = runtime_files().filter(|f| !f.licence).map(|f| (f.name, f.required)).collect();
            assert_eq!(to_run, [("nbv.exe", true), (mpv::lib_name(), true), ("vulkan-1.dll", false)]);
            assert!(runtime_files().filter(|f| f.licence).all(|f| !f.required));
        }

        #[test]
        fn registering_copies_every_runtime_file() {
            let all: Vec<&str> = runtime_files().map(|f| f.name).collect();
            let src = folder("all", "src", &all, "new");
            std::fs::write(src.join("notes.txt"), "not ours").unwrap();
            let dst = src.with_file_name("dst");
            copy_runtime_files(&src, &dst).unwrap();
            assert_eq!(
                names(&dst),
                [
                    "LICENSE",
                    "LICENSE-GPL-3.0.txt",
                    "LICENSE-vulkan-loader.txt",
                    "THIRD-PARTY.md",
                    "libmpv-2.dll",
                    "nbv.exe",
                    "vulkan-1.dll"
                ]
            );
            for f in all {
                assert_eq!(std::fs::read_to_string(dst.join(f)).unwrap(), format!("{f} new"));
            }
            let _ = std::fs::remove_dir_all(src.parent().unwrap());
        }

        #[test]
        fn registering_works_without_a_bundled_vulkan_loader() {
            let src = folder("novk", "src", &["nbv.exe", "libmpv-2.dll", "LICENSE"], "new");
            let dst = folder("novk", "dst", &["nbv.exe", "LICENSE"], "previous");
            copy_runtime_files(&src, &dst).unwrap();
            assert_eq!(names(&dst), ["LICENSE", "libmpv-2.dll", "nbv.exe", "nbv.exe.old"]);
            assert_eq!(std::fs::read_to_string(dst.join("LICENSE")).unwrap(), "LICENSE new");
            assert_eq!(std::fs::read_to_string(dst.join("nbv.exe.old")).unwrap(), "nbv.exe previous");
            let _ = std::fs::remove_dir_all(src.parent().unwrap());
        }

        #[test]
        fn registering_a_broken_folder_leaves_the_old_copy_alone() {
            let src = folder("broken", "src", &["nbv.exe"], "new");
            let dst = folder("broken", "dst", &["nbv.exe", "libmpv-2.dll"], "previous");
            let e = copy_runtime_files(&src, &dst).unwrap_err().to_string();
            assert!(e.contains("libmpv-2.dll is missing"), "{e}");
            assert_eq!(names(&dst), ["libmpv-2.dll", "nbv.exe"]);
            assert_eq!(std::fs::read_to_string(dst.join("nbv.exe")).unwrap(), "nbv.exe previous");
            let _ = std::fs::remove_dir_all(src.parent().unwrap());
        }
    }
}
