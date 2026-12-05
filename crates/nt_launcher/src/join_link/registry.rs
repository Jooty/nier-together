use std::path::{Path, PathBuf};
use std::process::Command;

use crate::join_link::{
    DESKTOP_FILE_NAME, URL_SCHEME_MIME_TYPE, Unregistered, is_registered, registered_text,
    unregistered_text,
};

const XDG_MIME_PROGRAM: &str = "xdg-mime";

pub trait LinkRegistry {
    fn registered_for(&self, exe: &Path) -> bool;
    fn register(&self, exe: &Path) -> Result<(), String>;
    fn unregister(&self) -> Result<bool, String>;
}

pub trait MimeDefaults {
    fn make_launcher_the_default(&self) -> Result<(), String>;
}

pub struct XdgMime;

impl MimeDefaults for XdgMime {
    fn make_launcher_the_default(&self) -> Result<(), String> {
        let status = Command::new(XDG_MIME_PROGRAM)
            .args(["default", DESKTOP_FILE_NAME, URL_SCHEME_MIME_TYPE])
            .status();
        match status {
            Ok(status) if status.success() => Ok(()),
            Ok(_) => Err("xdg-mime could not make the launcher the default".to_owned()),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                Err("xdg-mime is not installed, so join links are not set up".to_owned())
            }
            Err(error) => Err(format!("could not run xdg-mime: {error}")),
        }
    }
}

pub struct DesktopRegistry {
    desktop_file: PathBuf,
    mime: Box<dyn MimeDefaults>,
}

impl DesktopRegistry {
    pub fn new(desktop_file: PathBuf, mime: Box<dyn MimeDefaults>) -> Self {
        Self { desktop_file, mime }
    }
}

impl LinkRegistry for DesktopRegistry {
    fn registered_for(&self, exe: &Path) -> bool {
        std::fs::read_to_string(&self.desktop_file).is_ok_and(|text| is_registered(&text, exe))
    }

    fn register(&self, exe: &Path) -> Result<(), String> {
        let existing = std::fs::read_to_string(&self.desktop_file).ok();
        let text = registered_text(existing.as_deref(), exe);
        if existing.as_deref() != Some(text.as_str()) {
            if let Some(parent) = self.desktop_file.parent() {
                std::fs::create_dir_all(parent)
                    .map_err(|error| format!("could not make the applications folder: {error}"))?;
            }
            std::fs::write(&self.desktop_file, text)
                .map_err(|error| format!("could not write the desktop file: {error}"))?;
        }
        self.mime.make_launcher_the_default()
    }

    fn unregister(&self) -> Result<bool, String> {
        let Ok(text) = std::fs::read_to_string(&self.desktop_file) else {
            return Ok(false);
        };
        match unregistered_text(&text) {
            Unregistered::Untouched => Ok(false),
            Unregistered::Delete => std::fs::remove_file(&self.desktop_file)
                .map(|()| true)
                .map_err(|error| format!("could not remove the desktop file: {error}")),
            Unregistered::Rewrite(rewritten) => std::fs::write(&self.desktop_file, rewritten)
                .map(|()| true)
                .map_err(|error| format!("could not update the desktop file: {error}")),
        }
    }
}

pub fn follow_link_setting(
    enabled: bool,
    registry: &dyn LinkRegistry,
    exe: &Path,
) -> Option<String> {
    if enabled {
        if registry.registered_for(exe) {
            return None;
        }
        return Some(match registry.register(exe) {
            Ok(()) => "join links now open in this launcher".to_owned(),
            Err(error) => format!("join links were not set up: {error}"),
        });
    }
    match registry.unregister() {
        Ok(true) => Some("join links no longer open in this launcher".to_owned()),
        Ok(false) => None,
        Err(error) => Some(format!("join links were not taken back: {error}")),
    }
}

#[cfg(target_os = "linux")]
pub fn system_registry() -> Option<Box<dyn LinkRegistry>> {
    let file = dirs::data_dir()?
        .join("applications")
        .join(DESKTOP_FILE_NAME);
    Some(Box::new(DesktopRegistry::new(file, Box::new(XdgMime))))
}

#[cfg(windows)]
pub fn system_registry() -> Option<Box<dyn LinkRegistry>> {
    Some(Box::new(crate::join_link::WindowsRegistry::new(Box::new(
        crate::join_link::RegExe,
    ))))
}

#[cfg(not(any(target_os = "linux", windows)))]
pub fn system_registry() -> Option<Box<dyn LinkRegistry>> {
    None
}
