fn main() {
    #[cfg(windows)]
    {
        use std::path::PathBuf;

        let manifest_dir =
            PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"));
        let icon_path = manifest_dir.join("..").join("..").join("assets").join("app.ico");
        println!("cargo:rerun-if-changed={}", icon_path.display());

        let mut res = winresource::WindowsResource::new();
        if icon_path.is_file() {
            res.set_icon(&icon_path.to_string_lossy());
        }
        res.set("ProductName", "Ether Editor");
        res.set("FileDescription", "Ether Editor — HoYoverse Fandom Wikitext Editor");
        res.set("OriginalFilename", "EtherEditorRust.exe");
        res.set("InternalName", "EtherEditorRust");
        res.set("LegalCopyright", "MIT License — Ether Editor Contributors");
        res.compile().expect("Failed to compile Windows icon/version resources");
    }
}
