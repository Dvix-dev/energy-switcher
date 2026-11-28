fn main() {
    println!("cargo:rerun-if-changed=assets/icon.ico");
    println!("cargo:rerun-if-changed=build.rs");

    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    if !std::path::Path::new("assets/icon.ico").exists() {
        return;
    }

    let mut resource = winresource::WindowsResource::new();
    resource.set_icon("assets/icon.ico");
    resource.set("ProductName", "Energy Switcher");
    resource.set("FileDescription", "Energy Switcher - planes de energia");
    resource.set("OriginalFilename", "energy-switcher.exe");

    if let Err(error) = resource.compile() {
        println!("cargo:warning=no se pudo incrustar el icono: {error}");
    }
}
