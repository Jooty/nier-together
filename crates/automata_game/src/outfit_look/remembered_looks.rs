use std::fs;
use std::io::ErrorKind;
use std::path::Path;
use std::sync::atomic::{AtomicU32, Ordering};

use crate::outfit_look::{
    CLOTH_STATE_OFF, CLOTH_STATE_ON, LOOK_KIND_COUNT, LOOK_SLOT_COUNT, LookKind, look_items,
};

pub const REMEMBERED_LOOKS_FILE_NAME: &str = "niertogether-looks.toml";
const CHARACTER_TABLE_KEYS: [&str; LOOK_SLOT_COUNT] = ["2b", "9s", "a2"];

static TEMP_FILE_SERIAL: AtomicU32 = AtomicU32::new(0);

pub type KindValues = [Option<i32>; LOOK_KIND_COUNT];

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct RememberedLooks {
    pub slots: [KindValues; LOOK_SLOT_COUNT],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SaveOutcome {
    Written,
    Unchanged,
}

pub fn kind_key(kind: LookKind) -> &'static str {
    match kind {
        LookKind::Outfit => "outfit",
        LookKind::Accessory => "accessory",
        LookKind::Hair => "hair",
        LookKind::PodSkin => "pod_skin",
        LookKind::GunSkin => "gun_skin",
        LookKind::ClothState => "cloth_state",
    }
}

pub fn is_known_look_value(slot: usize, kind: LookKind, value: i32) -> bool {
    match kind {
        LookKind::ClothState => value == CLOTH_STATE_OFF || value == CLOTH_STATE_ON,
        _ => look_items(slot, kind)
            .iter()
            .any(|item| item.value == value),
    }
}

pub fn parse_remembered_looks(text: &str) -> (RememberedLooks, Vec<String>) {
    let mut looks = RememberedLooks::default();
    let mut notes = Vec::new();
    let table = match text.parse::<toml::Table>() {
        Ok(table) => table,
        Err(error) => {
            notes.push(format!(
                "the remembered looks file is broken and ignored: {error}"
            ));
            return (looks, notes);
        }
    };
    for (name, entry) in &table {
        let Some(slot) = CHARACTER_TABLE_KEYS.iter().position(|key| key == name) else {
            notes.push(format!(
                "remembered looks: unknown character {name:?} dropped"
            ));
            continue;
        };
        let Some(kinds) = entry.as_table() else {
            notes.push(format!(
                "remembered looks: {name:?} is not a table, dropped"
            ));
            continue;
        };
        for (key, value) in kinds {
            match remembered_value(slot, key, value) {
                Ok((kind, value)) => looks.slots[slot][kind.index()] = Some(value),
                Err(note) => notes.push(format!("remembered looks: [{name}] {note}")),
            }
        }
    }
    (looks, notes)
}

fn remembered_value(
    slot: usize,
    key: &str,
    value: &toml::Value,
) -> Result<(LookKind, i32), String> {
    let Some(kind) = LookKind::ALL
        .into_iter()
        .find(|kind| kind_key(*kind) == key)
    else {
        return Err(format!("unknown key {key:?} dropped"));
    };
    let Some(number) = value.as_integer().and_then(|n| i32::try_from(n).ok()) else {
        return Err(format!("{key} is not a number, dropped"));
    };
    if !is_known_look_value(slot, kind, number) {
        return Err(format!(
            "{key} = {number} is not offered for this character, dropped"
        ));
    }
    Ok((kind, number))
}

pub fn write_remembered_looks(looks: &RememberedLooks) -> String {
    let mut table = toml::Table::new();
    for (slot, values) in looks.slots.iter().enumerate() {
        let mut kinds = toml::Table::new();
        for kind in LookKind::ALL {
            if let Some(value) = values[kind.index()] {
                kinds.insert(
                    kind_key(kind).to_owned(),
                    toml::Value::Integer(value.into()),
                );
            }
        }
        if !kinds.is_empty() {
            table.insert(
                CHARACTER_TABLE_KEYS[slot].to_owned(),
                toml::Value::Table(kinds),
            );
        }
    }
    toml::to_string(&table).unwrap_or_default()
}

pub fn read_remembered_looks(path: &Path) -> (Option<RememberedLooks>, Vec<String>) {
    match fs::read_to_string(path) {
        Ok(text) => {
            let (looks, notes) = parse_remembered_looks(&text);
            (Some(looks), notes)
        }
        Err(error) if error.kind() == ErrorKind::NotFound => (None, Vec::new()),
        Err(error) => (
            None,
            vec![format!("the remembered looks file cannot be read: {error}")],
        ),
    }
}

pub fn save_remembered_slot(
    path: &Path,
    slot: usize,
    values: KindValues,
) -> Result<SaveOutcome, String> {
    if slot >= LOOK_SLOT_COUNT {
        return Err(format!("slot {slot} is not a character"));
    }
    let (existing, _) = read_remembered_looks(path);
    let file_exists = existing.is_some();
    let mut looks = existing.unwrap_or_default();
    if looks.slots[slot] == values && (file_exists || values.iter().all(Option::is_none)) {
        return Ok(SaveOutcome::Unchanged);
    }
    looks.slots[slot] = values;
    write_atomically(path, &write_remembered_looks(&looks))?;
    Ok(SaveOutcome::Written)
}

pub fn inspect_remembered_looks(path: &Path) -> Result<Option<RememberedLooks>, String> {
    let text = match fs::read_to_string(path) {
        Ok(text) => text,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error.to_string()),
    };
    text.parse::<toml::Table>()
        .map_err(|error| error.to_string())?;
    Ok(Some(parse_remembered_looks(&text).0))
}

pub fn set_remembered_look(
    path: &Path,
    slot: usize,
    kind: LookKind,
    value: Option<i32>,
) -> Result<SaveOutcome, String> {
    if slot >= LOOK_SLOT_COUNT {
        return Err(format!("slot {slot} is not a character"));
    }
    if let Some(value) = value
        && !is_known_look_value(slot, kind, value)
    {
        return Err(format!("{value} is not offered for slot {slot}"));
    }
    let mut table = match fs::read_to_string(path) {
        Ok(text) => text
            .parse::<toml::Table>()
            .map_err(|error| error.to_string())?,
        Err(error) if error.kind() == ErrorKind::NotFound => {
            if value.is_none() {
                return Ok(SaveOutcome::Unchanged);
            }
            toml::Table::new()
        }
        Err(error) => return Err(error.to_string()),
    };
    let table_key = CHARACTER_TABLE_KEYS[slot];
    let key = kind_key(kind);
    match value {
        Some(value) => {
            let entry = table
                .entry(table_key)
                .or_insert_with(|| toml::Value::Table(toml::Table::new()));
            let Some(kinds) = entry.as_table_mut() else {
                return Err(format!("[{table_key}] is not a table"));
            };
            let wanted = toml::Value::Integer(value.into());
            if kinds.get(key) == Some(&wanted) {
                return Ok(SaveOutcome::Unchanged);
            }
            kinds.insert(key.to_owned(), wanted);
        }
        None => {
            let Some(kinds) = table.get_mut(table_key).and_then(toml::Value::as_table_mut) else {
                return Ok(SaveOutcome::Unchanged);
            };
            if kinds.remove(key).is_none() {
                return Ok(SaveOutcome::Unchanged);
            }
            if kinds.is_empty() {
                table.remove(table_key);
            }
        }
    }
    write_atomically(path, &toml::to_string(&table).unwrap_or_default())?;
    Ok(SaveOutcome::Written)
}

fn write_atomically(path: &Path, text: &str) -> Result<(), String> {
    let serial = TEMP_FILE_SERIAL.fetch_add(1, Ordering::Relaxed);
    let temp = path.with_extension(format!("{}.{serial}.tmp", std::process::id()));
    fs::write(&temp, text).map_err(|error| error.to_string())?;
    fs::rename(&temp, path).map_err(|error| {
        let _ = fs::remove_file(&temp);
        error.to_string()
    })
}
