// Prevents additional console window on Windows in release, DO NOT REMOVE!!
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    // Linux: AppImage en Wayland con Mesa nueva (ver wayland_fix.rs).
    anvil_craft_lib::wayland_fix::apply();
    anvil_craft_lib::run()
}
