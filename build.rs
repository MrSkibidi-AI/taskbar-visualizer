fn main() {
    #[cfg(windows)]
    {
        let mut resource = winres::WindowsResource::new();
        resource.set_icon("assets/taskbar-visualizer.ico");
        resource.set("ProductName", "Taskbar Visualizer");
        resource.set("FileDescription", "Taskbar Visualizer");
        resource.set("LegalCopyright", "MIT");
        resource
            .compile()
            .expect("could not compile the Windows resources");

        // MinGW's linker only pulls archive members that define referenced
        // symbols, so link the resource object directly on GNU targets.
        if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("gnu") {
            if let Ok(out_dir) = std::env::var("OUT_DIR") {
                let object = format!("{out_dir}/resource.o");
                if std::path::Path::new(&object).exists() {
                    println!("cargo:rustc-link-arg={object}");
                }
            }
        }
    }
}
