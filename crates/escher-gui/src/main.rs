//! The program `escher-gui`, which opens the window of Escher.

#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

fn main() -> std::process::ExitCode {
    escher_gui::run()
}
