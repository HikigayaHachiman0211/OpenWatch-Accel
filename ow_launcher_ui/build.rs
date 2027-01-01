fn main() {
    println!("cargo:rerun-if-changed=assets/app_icon.ico");
    println!("cargo:rerun-if-changed=assets/app_icon_256.png");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/app_icon.ico");
        res.set("ProductName", "OpenWatch 一键加速启动器");
        res.set("FileDescription", "OpenWatch (OW1 1.74) 社区服一键加速与启动器");
        res.set("LegalCopyright", "OpenWatch Community Helper");
        if let Err(e) = res.compile() {
            panic!("Failed to embed Windows icon resource: {}", e);
        }
    }
}
