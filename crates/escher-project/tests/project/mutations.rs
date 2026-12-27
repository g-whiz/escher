use std::io::Cursor;

use allocation_counter::measure;
use escher_project::{ErrorKind, read};
use proptest::prelude::*;
use proptest::sample::{Index, select};
use serde_json::{Value, json};

use crate::common::{
    Entry, TEXT, archive, coloured_project, entries, entries_of, opened, polygon_project, text_of,
    written,
};

const BUFFERS: u64 = 1 << 18;
const MOST_PER_BYTE: u64 = 32;

fn opens(file: Vec<u8>) -> Result<bool, TestCaseError> {
    let length = u64::try_from(file.len())?;
    let mut result = None;
    let measured = measure(|| result = Some(read(Cursor::new(file))));
    let result = result.expect("the file was read");
    prop_assert!(measured.bytes_max <= BUFFERS + MOST_PER_BYTE * length);
    match &result {
        Ok(project) => {
            let again = opened(&written(project));
            prop_assert_eq!(again.as_ref(), Ok(project));
        }
        Err(error) => prop_assert_ne!(error.kind(), ErrorKind::Read),
    }
    Ok(result.is_ok())
}

fn files() -> impl Strategy<Value = Vec<u8>> {
    (any::<bool>(), any::<bool>()).prop_map(|(with_pictures, by_the_crate)| {
        let project = if with_pictures {
            polygon_project()
        } else {
            coloured_project()
        };
        let file = written(&project);
        if by_the_crate {
            return file;
        }
        let entries = entries_of(&file);
        let entries: Vec<Entry> = entries
            .iter()
            .map(|(name, data)| Entry::new(name, data))
            .collect();
        archive(&entries)
    })
}

fn numbers() -> impl Strategy<Value = u32> {
    prop_oneof![
        any::<u32>(),
        0_u32..2000,
        Just(u32::MAX),
        Just(u32::MAX - 1),
        Just(u32::from(u16::MAX)),
    ]
}

proptest! {
    #[test]
    fn a_shortened_file_is_refused(file in files(), length in any::<Index>()) {
        let length = length.index(file.len());
        prop_assert!(!opens(file[..length].to_vec())?);
    }

    #[test]
    fn changed_bytes_give_an_error_or_a_project(
        mut file in files(),
        changes in proptest::collection::vec((any::<Index>(), any::<u8>()), 1..8),
        near_end in any::<bool>(),
    ) {
        for (place, byte) in changes {
            let first = if near_end { file.len().saturating_sub(300) } else { 0 };
            let place = first + place.index(file.len() - first);
            file[place] = byte;
        }
        opens(file)?;
    }

    #[test]
    fn changed_numbers_give_an_error_or_a_project(
        mut file in files(),
        changes in proptest::collection::vec((any::<Index>(), numbers()), 1..4),
    ) {
        let first = file.len().saturating_sub(300);
        for (place, number) in changes {
            let place = first + place.index(file.len() - first - 4);
            file[place..place + 4].copy_from_slice(&number.to_le_bytes());
        }
        opens(file)?;
    }

    #[test]
    fn repeated_and_moved_parts_give_an_error_or_a_project(
        file in files(),
        [from, to, at] in any::<[Index; 3]>(),
        replaces in any::<bool>(),
    ) {
        let [from, to, at] = [from, to, at].map(|place| place.index(file.len()));
        let part = file[from.min(to)..from.max(to)].to_vec();
        let end = if replaces { (at + part.len()).min(file.len()) } else { at };
        let changed = [&file[..at], &part, &file[end..]].concat();
        opens(changed)?;
    }

    #[test]
    fn overlapping_entries_and_wrong_sizes_are_refused(
        entry in 0_usize..3,
        offset in proptest::option::of(numbers()),
        sizes in proptest::option::of(numbers()),
    ) {
        let entries = entries_of(&written(&polygon_project()));
        let mut entries: Vec<Entry> = entries
            .iter()
            .map(|(name, data)| Entry::new(name, data))
            .collect();
        let whole = archive(&entries);
        let changed = &mut entries[entry];
        changed.offset = offset;
        if let Some(size) = sizes {
            (changed.central.compressed, changed.central.size) = (size, size);
            (changed.local.compressed, changed.local.size) = (size, size);
        }
        let file = archive(&entries);
        let same = file == whole;
        prop_assert_eq!(opens(file)?, same);
    }

    #[test]
    fn random_bytes_after_the_start_of_an_archive_are_refused(
        bytes in proptest::collection::vec(any::<u8>(), 0..400),
    ) {
        prop_assert!(!opens([b"PK\x03\x04", bytes.as_slice()].concat())?);
    }

    #[test]
    fn changed_values_give_an_error_or_a_project(
        with_pictures in any::<bool>(),
        changes in proptest::collection::vec(changes(), 1..4),
    ) {
        let project = if with_pictures {
            polygon_project()
        } else {
            coloured_project()
        };
        let mut text = serde_json::from_str(&text_of(&written(&project)))?;
        for change in &changes {
            change.apply(&mut text);
        }
        let mut entries = entries(&project);
        entries[0] = Entry::new(TEXT, text.to_string().as_bytes());
        opens(archive(&entries))?;
    }
}

#[derive(Clone, Debug)]
enum Change {
    Set(Index, Value),
    Copy(Index, Index),
    Remove(Index, Index),
    Add(Index, String, Value),
}

impl Change {
    fn apply(&self, text: &mut Value) {
        let mut paths = Vec::new();
        add_paths(text, "", &mut paths);
        let path = |place: &Index| place.get(&paths).as_str();
        match self {
            Self::Set(place, value) => set(text, path(place), value.clone()),
            Self::Copy(from, to) => {
                let value = text.pointer(path(from)).cloned();
                set(text, path(to), value.unwrap_or_default());
            }
            Self::Remove(place, field) => match text.pointer_mut(path(place)) {
                Some(Value::Object(fields)) if !fields.is_empty() => {
                    let name = fields.keys().nth(field.index(fields.len())).cloned();
                    fields.remove(&name.unwrap_or_default());
                }
                Some(Value::Array(items)) if !items.is_empty() => {
                    items.remove(field.index(items.len()));
                }
                _ => {}
            },
            Self::Add(place, name, value) => match text.pointer_mut(path(place)) {
                Some(Value::Object(fields)) => {
                    fields.insert(name.clone(), value.clone());
                }
                Some(Value::Array(items)) => items.push(value.clone()),
                _ => {}
            },
        }
    }
}

fn set(text: &mut Value, path: &str, value: Value) {
    if let Some(place) = text.pointer_mut(path) {
        *place = value;
    }
}

fn add_paths(value: &Value, path: &str, paths: &mut Vec<String>) {
    paths.push(path.to_owned());
    match value {
        Value::Object(fields) => {
            for (name, value) in fields {
                add_paths(value, &format!("{path}/{name}"), paths);
            }
        }
        Value::Array(items) => {
            for (index, value) in items.iter().enumerate() {
                add_paths(value, &format!("{path}/{index}"), paths);
            }
        }
        _ => {}
    }
}

fn values() -> impl Strategy<Value = Value> {
    let names = [
        "one",
        "parity",
        "plain",
        "kept",
        "default",
        "upright",
        "window",
        "typed",
        "flat",
        "band",
        "klein",
        "*732",
        "*2222",
        "o",
        "111",
        "3a",
        "12c",
        "64zzzz",
        "#fff",
        "pictures/1.png",
        "aspect",
        "",
    ];
    let numbers = [
        0.0, -0.0, 0.05, 0.25, 1.0, 10.0, 64.0, 1e-308, 1e308, -1e308,
    ];
    prop_oneof![
        Just(Value::Null),
        any::<bool>().prop_map(Value::from),
        any::<u32>().prop_map(Value::from),
        any::<i64>().prop_map(Value::from),
        any::<f64>().prop_map(Value::from),
        select(numbers.to_vec()).prop_map(Value::from),
        select(names.to_vec()).prop_map(Value::from),
        ".{0,20}".prop_map(Value::from),
        Just(json!([])),
        Just(json!({})),
    ]
}

fn changes() -> impl Strategy<Value = Change> {
    let place = any::<Index>;
    let names = ["aspect", "skew", "colouring", "polygons", "picture", "a"];
    let names = select(names.to_vec()).prop_map(str::to_owned);
    prop_oneof![
        4 => (place(), values()).prop_map(|(place, value)| Change::Set(place, value)),
        2 => (place(), place()).prop_map(|(from, to)| Change::Copy(from, to)),
        1 => (place(), place()).prop_map(|(place, field)| Change::Remove(place, field)),
        1 => (place(), names, values())
            .prop_map(|(place, name, value)| Change::Add(place, name, value)),
    ]
}

#[test]
fn deeply_nested_text_is_refused() {
    for piece in ["[", "{\"a\":"] {
        let text = format!("{{\"a\":{}", piece.repeat(200_000));
        let file = archive(&[Entry::new("project.json", text.as_bytes())]);
        let refused = opened(&file).map_err(|(kind, _)| kind);
        assert_eq!(refused, Err(ErrorKind::Damaged));
    }
}

fn peak_of_reading(file: &[u8]) -> (u64, bool) {
    let mut opens = false;
    let measured = measure(|| opens = read(Cursor::new(file)).is_ok());
    (measured.bytes_max, opens)
}

#[test]
fn the_memory_does_not_grow_with_the_number_of_entries() {
    let text = entries(&polygon_project()).swap_remove(0);
    let with_entries = |count: u32| {
        let other = |number| Entry::new(&format!("pictures/{number:05}.png"), b"");
        let entries: Vec<Entry> = (0..count).map(other).chain([text.clone()]).collect();
        archive(&entries)
    };
    let (few, many) = (with_entries(20), with_entries(40_000));
    assert!(many.len() > 100 * few.len());
    let peak = peak_of_reading(&few);
    assert_eq!(peak_of_reading(&many), peak);
    assert!(!peak.1);
}

#[test]
fn a_false_size_takes_no_memory() {
    let project = polygon_project();
    let (honest, opens) = peak_of_reading(&archive(&entries(&project)));
    assert!(opens);
    for place in 0..3 {
        for size in [1 << 20, 1 << 30, u32::MAX - 1] {
            let mut entries = entries(&project);
            entries[place] = entries[place].clone().both(|record| {
                (record.compressed, record.size) = (size, size);
            });
            let (peak, opens) = peak_of_reading(&archive(&entries));
            assert!(!opens);
            assert!(peak <= honest, "{peak} {honest}");
        }
    }
}
