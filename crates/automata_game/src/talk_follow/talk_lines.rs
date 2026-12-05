pub fn talk_hook_on_line() -> String {
    "talk: the UI confirm trigger is hooked; the host tells its talk advances, a watching guest presses them".to_owned()
}

pub fn talk_presses_setting_line(on: bool) -> String {
    if on {
        "talk: talk_presses_follow_the_host is on: a watching guest presses confirm for the host's talk advances".to_owned()
    } else {
        "talk: talk_presses_follow_the_host is off: the guest injects no presses, the host still tells its advances and the guest still logs them".to_owned()
    }
}

pub fn talk_hook_missing_line(address: u64) -> String {
    format!(
        "talk: the start of the UI confirm trigger at {address:#x} is not the noted one, nothing hooked"
    )
}

pub fn talk_press_told_line(count: u32) -> String {
    format!("talk: the host advanced its talk, told the partner advance {count}")
}

pub fn talk_press_injected_line(injected: u32, host_told: u32, own_advances: u32) -> String {
    format!(
        "talk: pressed confirm for one frame ({injected} injected of the host's {host_told}; this game saw {own_advances} advances)"
    )
}

pub fn talk_press_dropped_line(pending: u32, host_told: u32) -> String {
    format!(
        "talk: {pending} advance(s) of the host's {host_told} found no open talk here and were dropped"
    )
}
