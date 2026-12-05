#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

fn main() -> eframe::Result {
    if nt_launcher::join_link::handed_to_running_launcher() {
        return Ok(());
    }
    kindred_launcher::window::run(nt_launcher::nier_app::nier_config())
}
