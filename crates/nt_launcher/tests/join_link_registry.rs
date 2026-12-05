use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use nt_launcher::join_link::{
    DesktopRegistry, LinkRegistry, MimeDefaults, RegRunner, Unregistered, WindowsRegistry,
    exec_command_for, follow_link_setting, is_registered, registered_text, registry_add_arguments,
    registry_plan, unregistered_text,
};

use crate::scratch::fresh_dir;

const EXE: &str = "/opt/nier together/nt_launcher";
const OTHER_EXE: &str = "/home/player/nt_launcher";
const OWNERS_FILE: &str = "[Desktop Entry]\nName=Nier Together\nExec=/home/player/nt_launcher\nIcon=niertogether\nType=Application\nCategories=Game;\n";

struct CountingMime {
    calls: Rc<RefCell<u32>>,
    fails: bool,
}

impl MimeDefaults for CountingMime {
    fn make_launcher_the_default(&self) -> Result<(), String> {
        *self.calls.borrow_mut() += 1;
        if self.fails {
            Err("xdg-mime is not installed, so join links are not set up".to_owned())
        } else {
            Ok(())
        }
    }
}

fn registry_in(name: &str, fails: bool) -> (DesktopRegistry, PathBuf, Rc<RefCell<u32>>) {
    let file = fresh_dir(name).join("applications/niertogether.desktop");
    let calls = Rc::new(RefCell::new(0));
    let mime = CountingMime {
        calls: Rc::clone(&calls),
        fails,
    };
    (
        DesktopRegistry::new(file.clone(), Box::new(mime)),
        file,
        calls,
    )
}

#[test]
fn a_missing_desktop_file_is_made_with_the_basics() {
    let text = registered_text(None, Path::new(EXE));
    assert!(text.starts_with("[Desktop Entry]\n"));
    for line in [
        "Type=Application",
        "Name=Nier Together",
        "Exec=\"/opt/nier together/nt_launcher\" %u",
        "Icon=niertogether",
        "Categories=Game;",
        "MimeType=x-scheme-handler/niertogether;",
        "X-NierTogether-Added=created;",
    ] {
        assert!(text.lines().any(|found| found == line), "{line}");
    }
}

#[test]
fn a_plain_desktop_file_gets_the_scheme_and_the_argument_and_keeps_its_lines() {
    let text = registered_text(Some(OWNERS_FILE), Path::new(OTHER_EXE));
    for line in OWNERS_FILE
        .lines()
        .filter(|line| !line.starts_with("Exec="))
    {
        assert!(text.lines().any(|found| found == line), "{line}");
    }
    assert!(
        text.lines()
            .any(|line| line == "Exec=/home/player/nt_launcher %u")
    );
    assert!(
        text.lines()
            .any(|line| line == "MimeType=x-scheme-handler/niertogether;")
    );
    assert!(
        text.lines()
            .any(|line| line == "X-NierTogether-Added=argument;mime;")
    );
}

#[test]
fn a_file_that_already_handles_the_scheme_is_left_as_it_is() {
    let registered = "[Desktop Entry]\nName=Mine\nExec=nier-launch %u\nMimeType=text/plain;x-scheme-handler/niertogether;\n";
    assert_eq!(
        registered_text(Some(registered), Path::new(EXE)),
        registered
    );
    assert!(is_registered(registered, Path::new(EXE)));
    assert_eq!(unregistered_text(registered), Unregistered::Untouched);
}

#[test]
fn registering_twice_changes_nothing_the_second_time() {
    let once = registered_text(Some(OWNERS_FILE), Path::new(OTHER_EXE));
    assert!(is_registered(&once, Path::new(OTHER_EXE)));
    assert_eq!(registered_text(Some(&once), Path::new(OTHER_EXE)), once);
}

#[test]
fn another_mime_type_in_the_file_stays_when_the_scheme_is_added_and_removed() {
    let owners = "[Desktop Entry]\nName=Mine\nExec=nier-launch\nMimeType=text/plain;\n";
    let added = registered_text(Some(owners), Path::new(EXE));
    assert!(
        added
            .lines()
            .any(|line| line == "MimeType=text/plain;x-scheme-handler/niertogether;")
    );
    let Unregistered::Rewrite(back) = unregistered_text(&added) else {
        panic!("a rewrite");
    };
    assert_eq!(back, owners);
}

#[test]
fn a_file_the_launcher_made_is_moved_to_a_new_exe_and_deleted_on_removal() {
    let made = registered_text(None, Path::new(EXE));
    let moved = registered_text(Some(&made), Path::new(OTHER_EXE));
    assert!(
        moved
            .lines()
            .any(|line| line == "Exec=\"/home/player/nt_launcher\" %u")
    );
    assert!(!is_registered(&made, Path::new(OTHER_EXE)));
    assert_eq!(unregistered_text(&moved), Unregistered::Delete);
}

#[test]
fn removing_takes_back_only_what_was_added_to_a_plain_file() {
    let added = registered_text(Some(OWNERS_FILE), Path::new(OTHER_EXE));
    let Unregistered::Rewrite(back) = unregistered_text(&added) else {
        panic!("a rewrite");
    };
    assert_eq!(back, OWNERS_FILE);
}

#[test]
fn other_groups_of_the_file_are_kept_in_place() {
    let owners = "[Desktop Entry]\nName=Mine\nExec=nier-launch\n\n[Desktop Action play]\nName=Play\nExec=nier-launch --play\n";
    let added = registered_text(Some(owners), Path::new(EXE));
    assert!(added.contains("[Desktop Action play]\nName=Play\nExec=nier-launch --play\n"));
    let entry_end = added.find("[Desktop Action play]").expect("group kept");
    assert!(added[..entry_end].contains("MimeType=x-scheme-handler/niertogether;"));
    let Unregistered::Rewrite(back) = unregistered_text(&added) else {
        panic!("a rewrite");
    };
    assert_eq!(back, owners);
}

#[test]
fn a_file_without_a_desktop_entry_group_gets_one_after_its_text() {
    let text = registered_text(Some("# nothing here\n"), Path::new(EXE));
    assert!(text.starts_with("# nothing here\n[Desktop Entry]\n"));
}

#[test]
fn odd_desktop_files_never_panic() {
    for text in [
        "",
        "\n\n",
        "[Desktop Entry]",
        "[Desktop Entry]\nExec",
        "[Desktop Entry]\nExec=\nMimeType=\n",
        "Exec=x\n[Desktop Entry]\n[Other]\n",
        "[Desktop Entry]\nMimeType=;;;\nX-NierTogether-Added=;;argument\n",
        "\u{e9}\u{e9}=\u{e9}\n[Desktop Entry]\n\u{e9}",
    ] {
        let added = registered_text(Some(text), Path::new(EXE));
        let _ = unregistered_text(&added);
        let _ = unregistered_text(text);
    }
}

#[test]
fn an_exe_path_is_quoted_for_the_exec_line() {
    assert_eq!(exec_command_for(Path::new("/a b/c")), "\"/a b/c\"");
    assert_eq!(exec_command_for(Path::new("/a\"b")), "\"/a\\\\\"b\"");
    assert_eq!(exec_command_for(Path::new("/a$b")), "\"/a\\\\$b\"");
}

#[test]
fn registering_on_a_scratch_path_writes_the_file_and_asks_xdg_mime_once() {
    let (registry, file, calls) = registry_in("join_registry_new", false);
    assert!(!registry.registered_for(Path::new(EXE)));
    registry.register(Path::new(EXE)).expect("registers");
    assert!(registry.registered_for(Path::new(EXE)));
    assert!(std::fs::read_to_string(&file).expect("file").contains("%u"));
    assert_eq!(*calls.borrow(), 1);
    assert!(!registry.registered_for(Path::new(OTHER_EXE)));
}

#[test]
fn a_missing_xdg_mime_is_reported_but_the_file_is_still_written() {
    let (registry, file, _) = registry_in("join_registry_no_xdg", true);
    let error = registry
        .register(Path::new(EXE))
        .expect_err("xdg-mime missing");
    assert!(error.contains("xdg-mime"));
    assert!(file.exists());
}

#[test]
fn removing_a_file_the_launcher_made_deletes_it_and_an_owners_file_is_only_edited() {
    let (registry, file, _) = registry_in("join_registry_remove_made", false);
    registry.register(Path::new(EXE)).expect("registers");
    assert_eq!(registry.unregister(), Ok(true));
    assert!(!file.exists());
    assert_eq!(registry.unregister(), Ok(false));

    let (registry, file, _) = registry_in("join_registry_remove_owners", false);
    std::fs::create_dir_all(file.parent().expect("parent")).expect("dir");
    std::fs::write(&file, OWNERS_FILE).expect("owners file");
    registry.register(Path::new(OTHER_EXE)).expect("registers");
    assert_eq!(registry.unregister(), Ok(true));
    assert_eq!(std::fs::read_to_string(&file).expect("file"), OWNERS_FILE);
}

#[test]
fn a_file_the_launcher_never_touched_is_not_removed_when_the_setting_is_off() {
    let (registry, file, _) = registry_in("join_registry_off_untouched", false);
    let owners = "[Desktop Entry]\nExec=x %u\nMimeType=x-scheme-handler/niertogether;\n";
    std::fs::create_dir_all(file.parent().expect("parent")).expect("dir");
    std::fs::write(&file, owners).expect("owners file");
    assert_eq!(follow_link_setting(false, &registry, Path::new(EXE)), None);
    assert_eq!(std::fs::read_to_string(&file).expect("file"), owners);
}

#[test]
fn the_setting_on_registers_once_and_off_takes_it_back() {
    let (registry, file, calls) = registry_in("join_registry_setting", false);
    let on = follow_link_setting(true, &registry, Path::new(EXE));
    assert!(on.is_some());
    assert!(file.exists());
    assert_eq!(follow_link_setting(true, &registry, Path::new(EXE)), None);
    assert_eq!(*calls.borrow(), 1);
    assert!(follow_link_setting(false, &registry, Path::new(EXE)).is_some());
    assert!(!file.exists());
    assert_eq!(follow_link_setting(false, &registry, Path::new(EXE)), None);
}

#[test]
fn a_failed_registration_gives_one_plain_log_line() {
    let (registry, _, _) = registry_in("join_registry_failure", true);
    let line = follow_link_setting(true, &registry, Path::new(EXE)).expect("a line");
    assert!(line.contains("xdg-mime"));
}

#[test]
fn the_registry_plan_names_the_protocol_and_the_open_command() {
    let plan = registry_plan(Path::new(r"C:\Games\Nier Together\nt_launcher.exe"));
    assert_eq!(plan.len(), 3);
    assert!(
        plan.iter()
            .all(|entry| entry.key.starts_with(r"HKCU\Software\Classes\niertogether"))
    );
    assert!(
        plan.iter()
            .any(|entry| entry.value_name == Some("URL Protocol") && entry.data.is_empty())
    );
    let command = plan.last().expect("command entry");
    assert!(command.key.ends_with(r"shell\open\command"));
    assert_eq!(command.value_name, None);
    assert_eq!(
        command.data,
        r#""C:\Games\Nier Together\nt_launcher.exe" "%1""#
    );
}

#[test]
fn a_registry_entry_becomes_reg_add_arguments() {
    let plan = registry_plan(Path::new(r"C:\x\nt_launcher.exe"));
    assert_eq!(
        registry_add_arguments(&plan[1]),
        [
            "add",
            r"HKCU\Software\Classes\niertogether",
            "/v",
            "URL Protocol",
            "/t",
            "REG_SZ",
            "/d",
            "",
            "/f"
        ]
    );
    assert_eq!(registry_add_arguments(&plan[2])[2], "/ve");
}

#[derive(Clone, Default)]
struct FakeReg {
    calls: Rc<RefCell<Vec<Vec<String>>>>,
    command: Rc<RefCell<Option<String>>>,
}

impl RegRunner for FakeReg {
    fn run(&self, arguments: &[String]) -> Result<String, String> {
        self.calls.borrow_mut().push(arguments.to_vec());
        match arguments[0].as_str() {
            "query" => self
                .command
                .borrow()
                .clone()
                .ok_or_else(|| "missing".to_owned()),
            "add" if arguments[1].ends_with("command") => {
                *self.command.borrow_mut() = Some(arguments[arguments.len() - 2].clone());
                Ok(String::new())
            }
            "delete" => {
                *self.command.borrow_mut() = None;
                Ok(String::new())
            }
            _ => Ok(String::new()),
        }
    }
}

#[test]
fn the_windows_registry_registers_checks_and_takes_back_through_reg() {
    let fake = FakeReg::default();
    let registry = WindowsRegistry::new(Box::new(fake.clone()));
    let exe = Path::new(r"C:\x\nt_launcher.exe");
    assert!(!registry.registered_for(exe));
    assert_eq!(registry.unregister(), Ok(false));
    registry.register(exe).expect("registers");
    assert!(registry.registered_for(exe));
    assert!(!registry.registered_for(Path::new(r"C:\y\nt_launcher.exe")));
    assert_eq!(registry.unregister(), Ok(true));
    assert!(!registry.registered_for(exe));
    let deleted = fake
        .calls
        .borrow()
        .iter()
        .filter(|call| call[0] == "delete")
        .count();
    assert_eq!(deleted, 1);
}
