//! Gives the Windows program its icon and the details Windows shows about it.
fn main() {
    println!("cargo:rerun-if-changed=assets/icon.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") { return; }
    let mut r = winresource::WindowsResource::new(); r.set_icon("assets/icon.ico").set("ProductName", "NPC Studio").set("FileDescription", "NPC Studio").set("OriginalFilename", "NPC Studio.exe").set("LegalCopyright", "GPL-3.0-or-later");
    if let Err(e) = r.compile() { println!("cargo:warning=no icon: {e}"); }
}
