// Coloca o ícone e os dados do produto no .exe (aparece no Explorer e na barra de tarefas).
fn main() {
    println!("cargo:rerun-if-changed=assets/icon.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/icon.ico");
        res.set("ProductName", "Fone FPS");
        res.set("FileDescription", "Fone FPS");
        res.set("LegalCopyright", "MIT License");
        res.compile().expect("falha ao embutir o ícone");
    }
}
