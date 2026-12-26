//! Compiles the user interface and, on Windows, adds the icon and the version
//! to the program.

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let configuration = slint_build::CompilerConfiguration::new()
        .with_debug_info(true)
        .with_style("fluent".to_owned());
    slint_build::compile_with_config("ui/main.slint", configuration)?;
    #[cfg(windows)]
    add_windows_resources()?;
    Ok(())
}

#[cfg(windows)]
fn add_windows_resources() -> std::io::Result<()> {
    const ICON: &str = "../../packaging/icon/escher.ico";
    println!("cargo::rerun-if-changed={ICON}");
    winresource::WindowsResource::new()
        .set_icon(ICON)
        .set("ProductName", "Escher")
        .set("FileDescription", "Escher")
        .compile_for("escher-gui")
}
