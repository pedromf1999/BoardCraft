//! Puts the languages into the program, and the icon and the version number
//! into the one for Windows.

fn main() {
    let locales = concat!(env!("CARGO_MANIFEST_DIR"), "/../../locales");
    let catalogs = craft_i18n_build::Catalogs::new("boardcraft").app_dir(locales);
    if let Err(error) = catalogs.write("craft_i18n.rs") {
        println!("cargo::error={error}");
    }

    const ICON: &str = "../../assets/app-icon/boardcraft.ico";
    println!("cargo::rerun-if-changed={ICON}");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let mut resource = winresource::WindowsResource::new();
    resource
        .set_icon(ICON)
        .set("ProductName", "BoardCraft")
        .set("FileDescription", "BoardCraft")
        .set("LegalCopyright", "MIT OR Apache-2.0");
    if let Err(error) = resource.compile() {
        // It runs without them.
        println!("cargo::warning=no icon in the program: {error}");
    }
}
