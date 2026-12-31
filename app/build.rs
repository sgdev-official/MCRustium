//! Embeds MCRustium's icon in the Windows executable.
fn main() {
    println!("cargo:rerun-if-changed=../icon.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let manifest_dir = std::path::PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap());
    let icon = manifest_dir.join("../icon.ico");
    if !icon.is_file() {
        println!("cargo:warning=icon.ico not found; building without the executable icon");
        return;
    }
    let mut resource = winresource::WindowsResource::new();
    resource.set_icon(&icon.to_string_lossy());
    if let Err(error) = resource.compile() {
        println!("cargo:warning=could not embed the executable icon: {error}");
    }
}
