// Embeds the app icon and version info into nbv.exe on Windows.
fn main() {
    println!("cargo:rerun-if-changed=assets/brand/nobs-video-mark.ico");
    #[cfg(windows)]
    {
        if std::path::Path::new("assets/brand/nobs-video-mark.ico").exists() {
            let mut res = winresource::WindowsResource::new();
            res.set_icon("assets/brand/nobs-video-mark.ico");
            res.set("ProductName", "NoBSVideo");
            res.set("FileDescription", "NoBSVideo");
            if let Err(e) = res.compile() {
                println!("cargo:warning=icon not embedded: {e}");
            }
        }
    }
}
