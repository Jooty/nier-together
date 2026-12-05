mod desktop_file;
mod handoff;
mod parse;
mod registry;
mod windows_registry;

pub use desktop_file::{
    DESKTOP_FILE_NAME, URL_SCHEME_MIME_TYPE, Unregistered, exec_command_for, is_registered,
    registered_text, unregistered_text,
};
pub use handoff::{JoinListener, hand_off, port_file_path};
pub use parse::{JoinLink, LinkArgument, invite_link, link_argument, parse_join_link};
pub use registry::{
    DesktopRegistry, LinkRegistry, MimeDefaults, XdgMime, follow_link_setting, system_registry,
};
pub use windows_registry::{
    RegExe, RegRunner, RegistryEntry, WindowsRegistry, registry_add_arguments, registry_plan,
};

pub const LINK_SCHEME: &str = "niertogether";
pub const SITE_BASE_URL: &str = "https://niertogether.ctrldevil.com";
pub const INVITE_PAGE_PATH: &str = "/join";
pub const JOIN_LINK_PREFIX: &str = "niertogether://join/";
pub const MAX_LINK_CHARS: usize = 512;
pub const HANDOFF_GREETING: &str = "NIERTOGETHER-JOIN ";
pub const HANDOFF_REPLY: &[u8; 3] = b"OK\n";
pub const HANDOFF_MAX_MESSAGE_BYTES: usize = 700;
pub const HANDOFF_CONNECT_TIMEOUT_MILLIS: u64 = 500;
pub const HANDOFF_READ_TIMEOUT_MILLIS: u64 = 1000;
pub const LISTENER_POLL_MILLIS: u64 = 50;
pub const PORT_FILE_NAME: &str = "join.port";
pub const PORT_FILE_MAX_BYTES: u64 = 16;

/// Passes a join link on this launcher's command line to a launcher that already runs, and says whether
/// that launcher took it, so this one can exit.
pub fn handed_to_running_launcher() -> bool {
    let link = link_argument(
        std::env::args_os()
            .skip(1)
            .filter_map(|argument| argument.into_string().ok()),
    );
    let LinkArgument::Link(join) = &link else {
        return false;
    };
    port_file_path().is_some_and(|file| hand_off(&file, join))
}
