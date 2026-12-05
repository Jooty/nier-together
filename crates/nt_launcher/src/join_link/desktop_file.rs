use std::path::Path;

pub const DESKTOP_FILE_NAME: &str = "niertogether.desktop";
pub const URL_SCHEME_MIME_TYPE: &str = "x-scheme-handler/niertogether";
const GROUP_HEADER: &str = "[Desktop Entry]";
const ADDED_KEY: &str = "X-NierTogether-Added";
const FLAG_CREATED: &str = "created";
const FLAG_MIME_TYPE: &str = "mime";
const FLAG_URL_ARGUMENT: &str = "argument";
const URL_ARGUMENT: &str = "%u";
const ALL_URLS_ARGUMENT: &str = "%U";
const NEW_FILE_NAME: &str = "Nier Together";
const NEW_FILE_ICON: &str = "niertogether";
const NEW_FILE_CATEGORIES: &str = "Game;";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Unregistered {
    Untouched,
    Delete,
    Rewrite(String),
}

pub fn exec_command_for(exe: &Path) -> String {
    let mut quoted = String::from("\"");
    for character in exe.to_string_lossy().chars() {
        match character {
            '\\' => quoted.push_str("\\\\\\\\"),
            '"' | '`' | '$' => {
                quoted.push_str("\\\\");
                quoted.push(character);
            }
            _ => quoted.push(character),
        }
    }
    quoted.push('"');
    quoted
}

pub fn is_registered(existing: &str, exe: &Path) -> bool {
    registered_text(Some(existing), exe) == existing
}

pub fn registered_text(existing: Option<&str>, exe: &Path) -> String {
    let Some(existing) = existing else {
        return new_file_text(exe);
    };
    let mut lines: Vec<String> = existing.lines().map(str::to_owned).collect();
    let (start, mut end) = match group_range(&lines) {
        Some(range) => range,
        None => {
            lines.push(GROUP_HEADER.to_owned());
            (lines.len(), lines.len())
        }
    };
    let mut flags = added_flags(&lines[start..end]);
    let own_file = flags.iter().any(|flag| flag == FLAG_CREATED);
    match position_of(&lines[start..end], "Exec") {
        Some(at) => {
            let value = lines[start + at]["Exec=".len()..].trim_end().to_owned();
            let wanted = if own_file {
                format!("{} {URL_ARGUMENT}", exec_command_for(exe))
            } else if value.ends_with(&format!(" {URL_ARGUMENT}"))
                || value.ends_with(&format!(" {ALL_URLS_ARGUMENT}"))
            {
                value
            } else {
                add_flag(&mut flags, FLAG_URL_ARGUMENT);
                format!("{value} {URL_ARGUMENT}")
            };
            lines[start + at] = format!("Exec={wanted}");
        }
        None => {
            lines.insert(
                end,
                format!("Exec={} {URL_ARGUMENT}", exec_command_for(exe)),
            );
            end += 1;
            add_flag(&mut flags, FLAG_URL_ARGUMENT);
        }
    }
    match position_of(&lines[start..end], "MimeType") {
        Some(at) => {
            let mut types = mime_types(&lines[start + at]);
            if !types.iter().any(|kind| kind == URL_SCHEME_MIME_TYPE) {
                types.push(URL_SCHEME_MIME_TYPE.to_owned());
                add_flag(&mut flags, FLAG_MIME_TYPE);
                lines[start + at] = mime_line(&types);
            }
        }
        None => {
            lines.insert(end, mime_line(&[URL_SCHEME_MIME_TYPE.to_owned()]));
            end += 1;
            add_flag(&mut flags, FLAG_MIME_TYPE);
        }
    }
    put_added_line(&mut lines, start, end, &flags);
    join_lines(&lines)
}

pub fn unregistered_text(existing: &str) -> Unregistered {
    let mut lines: Vec<String> = existing.lines().map(str::to_owned).collect();
    let Some((start, end)) = group_range(&lines) else {
        return Unregistered::Untouched;
    };
    let flags = added_flags(&lines[start..end]);
    if flags.is_empty() {
        return Unregistered::Untouched;
    }
    if flags.iter().any(|flag| flag == FLAG_CREATED) {
        return Unregistered::Delete;
    }
    let mut end = end;
    if flags.iter().any(|flag| flag == FLAG_MIME_TYPE)
        && let Some(at) = position_of(&lines[start..end], "MimeType")
    {
        let mut types = mime_types(&lines[start + at]);
        types.retain(|kind| kind != URL_SCHEME_MIME_TYPE);
        if types.is_empty() {
            lines.remove(start + at);
            end -= 1;
        } else {
            lines[start + at] = mime_line(&types);
        }
    }
    if flags.iter().any(|flag| flag == FLAG_URL_ARGUMENT)
        && let Some(at) = position_of(&lines[start..end], "Exec")
    {
        let value = lines[start + at]["Exec=".len()..].trim_end().to_owned();
        let without = value
            .strip_suffix(&format!(" {URL_ARGUMENT}"))
            .unwrap_or(&value);
        lines[start + at] = format!("Exec={without}");
    }
    if let Some(at) = position_of(&lines[start..end], ADDED_KEY) {
        lines.remove(start + at);
    }
    Unregistered::Rewrite(join_lines(&lines))
}

fn new_file_text(exe: &Path) -> String {
    let lines = [
        GROUP_HEADER.to_owned(),
        "Type=Application".to_owned(),
        format!("Name={NEW_FILE_NAME}"),
        format!("Exec={} {URL_ARGUMENT}", exec_command_for(exe)),
        format!("Icon={NEW_FILE_ICON}"),
        format!("Categories={NEW_FILE_CATEGORIES}"),
        "Terminal=false".to_owned(),
        mime_line(&[URL_SCHEME_MIME_TYPE.to_owned()]),
        format!("{ADDED_KEY}={FLAG_CREATED};"),
    ];
    join_lines(&lines)
}

fn group_range(lines: &[String]) -> Option<(usize, usize)> {
    let header = lines.iter().position(|line| line.trim() == GROUP_HEADER)?;
    let end = lines[header + 1..]
        .iter()
        .position(|line| line.trim_start().starts_with('['))
        .map_or(lines.len(), |offset| header + 1 + offset);
    Some((header + 1, end))
}

fn position_of(group: &[String], key: &str) -> Option<usize> {
    group.iter().position(|line| {
        line.split_once('=')
            .is_some_and(|(found, _)| found.trim() == key)
    })
}

fn added_flags(group: &[String]) -> Vec<String> {
    position_of(group, ADDED_KEY)
        .and_then(|at| group[at].split_once('='))
        .map(|(_, value)| {
            value
                .split(';')
                .filter(|flag| !flag.is_empty())
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_default()
}

fn add_flag(flags: &mut Vec<String>, flag: &str) {
    if !flags.iter().any(|known| known == flag) {
        flags.push(flag.to_owned());
    }
}

fn put_added_line(lines: &mut Vec<String>, start: usize, end: usize, flags: &[String]) {
    if flags.is_empty() {
        return;
    }
    let line = format!("{ADDED_KEY}={};", flags.join(";"));
    match position_of(&lines[start..end], ADDED_KEY) {
        Some(at) => lines[start + at] = line,
        None => lines.insert(end, line),
    }
}

fn mime_types(line: &str) -> Vec<String> {
    line.split_once('=')
        .map(|(_, value)| value)
        .unwrap_or_default()
        .split(';')
        .filter(|kind| !kind.is_empty())
        .map(str::to_owned)
        .collect()
}

fn mime_line(types: &[String]) -> String {
    format!("MimeType={};", types.join(";"))
}

fn join_lines(lines: &[String]) -> String {
    let mut text = lines.join("\n");
    text.push('\n');
    text
}
