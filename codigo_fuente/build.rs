fn main() {
    #[cfg(target_os = "windows")]
    {
        let mut recursos = winres::WindowsResource::new();
        recursos.set_icon("assets/sprites/icon.ico");
        recursos.compile().expect("no se pudo incrustar el icono en el .exe");
    }
}
