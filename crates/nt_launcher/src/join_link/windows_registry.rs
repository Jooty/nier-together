use std::path::Path;
use std::process::Command;

use crate::join_link::LinkRegistry;

const URL_KEY: &str = r"HKCU\Software\Classes\niertogether";
const COMMAND_KEY: &str = r"HKCU\Software\Classes\niertogether\shell\open\command";
const URL_DESCRIPTION: &str = "URL:Nier Together";
const URL_PROTOCOL_VALUE: &str = "URL Protocol";
const REG_PROGRAM: &str = "reg";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegistryEntry {
    pub key: &'static str,
    pub value_name: Option<&'static str>,
    pub data: String,
}

pub trait RegRunner {
    fn run(&self, arguments: &[String]) -> Result<String, String>;
}

pub struct RegExe;

impl RegRunner for RegExe {
    fn run(&self, arguments: &[String]) -> Result<String, String> {
        let output = Command::new(REG_PROGRAM)
            .args(arguments)
            .output()
            .map_err(|error| format!("could not run reg: {error}"))?;
        if output.status.success() {
            Ok(String::from_utf8_lossy(&output.stdout).into_owned())
        } else {
            Err(format!(
                "reg {} failed",
                arguments.first().map_or("", String::as_str)
            ))
        }
    }
}

pub struct WindowsRegistry {
    runner: Box<dyn RegRunner>,
}

impl WindowsRegistry {
    pub fn new(runner: Box<dyn RegRunner>) -> Self {
        Self { runner }
    }
}

impl LinkRegistry for WindowsRegistry {
    fn registered_for(&self, exe: &Path) -> bool {
        let wanted = open_command(exe);
        self.runner
            .run(&query_arguments(COMMAND_KEY))
            .is_ok_and(|output| output.contains(&wanted))
    }

    fn register(&self, exe: &Path) -> Result<(), String> {
        for entry in registry_plan(exe) {
            self.runner.run(&registry_add_arguments(&entry))?;
        }
        Ok(())
    }

    fn unregister(&self) -> Result<bool, String> {
        if self.runner.run(&query_arguments(URL_KEY)).is_err() {
            return Ok(false);
        }
        self.runner
            .run(&["delete".to_owned(), URL_KEY.to_owned(), "/f".to_owned()])?;
        Ok(true)
    }
}

pub fn registry_plan(exe: &Path) -> Vec<RegistryEntry> {
    vec![
        RegistryEntry {
            key: URL_KEY,
            value_name: None,
            data: URL_DESCRIPTION.to_owned(),
        },
        RegistryEntry {
            key: URL_KEY,
            value_name: Some(URL_PROTOCOL_VALUE),
            data: String::new(),
        },
        RegistryEntry {
            key: COMMAND_KEY,
            value_name: None,
            data: open_command(exe),
        },
    ]
}

pub fn registry_add_arguments(entry: &RegistryEntry) -> Vec<String> {
    let mut arguments = vec!["add".to_owned(), entry.key.to_owned()];
    match entry.value_name {
        Some(name) => arguments.extend(["/v".to_owned(), name.to_owned()]),
        None => arguments.push("/ve".to_owned()),
    }
    arguments.extend([
        "/t".to_owned(),
        "REG_SZ".to_owned(),
        "/d".to_owned(),
        entry.data.clone(),
        "/f".to_owned(),
    ]);
    arguments
}

fn query_arguments(key: &str) -> Vec<String> {
    vec!["query".to_owned(), key.to_owned(), "/ve".to_owned()]
}

fn open_command(exe: &Path) -> String {
    format!("\"{}\" \"%1\"", exe.display())
}
