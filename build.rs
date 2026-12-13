use std::env;
use std::fs::File;
use std::path::PathBuf;

#[path = "src/logo.rs"]
mod logo;

fn main() {
    println!("cargo:rerun-if-changed=src/logo.rs");
    println!("cargo:rerun-if-changed=build.rs");

    let out = PathBuf::from(env::var("OUT_DIR").unwrap());
    let icon_path = out.join("noting.ico");

    let mut dir = ico::IconDir::new(ico::ResourceType::Icon);
    for size in [16, 32, 48, 256] {
        let pixels = logo::render(size);
        let image = ico::IconImage::from_rgba_data(size, size, pixels);
        dir.add_entry(ico::IconDirEntry::encode(&image).unwrap());
    }
    dir.write(File::create(&icon_path).unwrap()).unwrap();

    if env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut res = winresource::WindowsResource::new();
        res.set_icon(icon_path.to_str().unwrap());
        res.set("ProductName", "Noting");
        res.set("FileDescription", "A tiny offline notepad with tabs");
        res.set("OriginalFilename", "noting.exe");
        res.compile().unwrap();
    }
}
