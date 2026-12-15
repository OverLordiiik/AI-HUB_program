// Встраивает иконку в AI Hub.exe (её видно в проводнике, на панели задач и в ярлыках).
fn main() {
    println!("cargo:rerun-if-changed=assets/icon.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").unwrap_or_default() == "windows" {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/icon.ico");
        res.set("ProductName", "AI Hub");
        res.set("FileDescription", "AI Hub");
        res.compile().expect("Не удалось встроить иконку");
    }
}
