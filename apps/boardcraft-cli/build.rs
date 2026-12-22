//! Puts the icon and the version number into the Windows program.

fn main() {
    const ICON: &str = "../../assets/app-icon/boardcraft.ico";
    println!("cargo::rerun-if-changed={ICON}");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let mut resource = winresource::WindowsResource::new();
    resource
        .set_icon(ICON)
        .set("ProductName", "BoardCraft")
        .set("FileDescription", "BoardCraft command line")
        .set("LegalCopyright", "MIT OR Apache-2.0");
    if let Err(error) = resource.compile() {
        // It runs without them.
        println!("cargo::warning=no icon in the program: {error}");
    }
}
