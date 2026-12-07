fn main() {
    #[cfg(target_os = "windows")]
    {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/icons/rustchat.ico");
        res.set("ProductName", "RustChat");
        res.set("FileDescription", "RustChat WhatsApp Web Client");
        if let Err(err) = res.compile() {
            println!("cargo:warning=winresource compile failed: {err}");
        }
    }
}
