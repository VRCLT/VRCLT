fn main() {
    println!("cargo:rerun-if-changed=assets/icon.ico");
    if std::env::var_os("CARGO_CFG_WINDOWS").is_none() {
        return;
    }
    winresource::WindowsResource::new()
        .set_icon("assets/icon.ico")
        .set("ProductName", "VRCLT")
        .set("FileDescription", "VRCLT Live Translator")
        .compile()
        .expect("embed Windows icon");
}
