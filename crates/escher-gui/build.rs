//! Compiles the user interface.

fn main() -> Result<(), slint_build::CompileError> {
    let configuration = slint_build::CompilerConfiguration::new()
        .with_debug_info(true)
        .with_style("fluent".to_owned());
    slint_build::compile_with_config("ui/main.slint", configuration)
}
