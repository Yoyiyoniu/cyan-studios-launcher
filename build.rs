fn main() {
    println!("cargo::rerun-if-changed=assets/icons/icon.ico");
    #[cfg(windows)]
    winresource::WindowsResource::new()
        .set_icon("assets/icons/icon.ico")
        .compile()
        .expect("no se pudo incrustar el icono");
}
