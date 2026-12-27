use std::io::{self, Cursor, Read, Seek, SeekFrom};

use escher_project::{ErrorKind, Project, read};

use crate::common::{
    Entry, JPEG, PNG, TEXT, archive, assert_refused, coloured_project, entries,
    kept_upright_project, opened, polygon_project, ring_project, several_upright_project, text_of,
    upright_project, written,
};

const NOT_PROJECT: &str = "the file is not a project of Escher";
const BAD_TEXT: &str = "the text part does not have the form of a project";

fn assert_text_refused(from: &str, to: &str, kind: ErrorKind, reason: &str) {
    assert_changes_refused(&polygon_project(), &[(from, to)], kind, reason);
}

fn assert_changes_refused(
    project: &Project,
    changes: &[(&str, &str)],
    kind: ErrorKind,
    reason: &str,
) {
    let mut entries = entries(project);
    let mut text = text_of(&written(project));
    for (from, to) in changes {
        assert!(text.contains(from), "{from}");
        text = text.replacen(from, to, 1);
    }
    entries[0] = Entry::new(TEXT, text.as_bytes());
    assert_refused(&archive(&entries), kind, reason);
}

#[test]
fn another_kind_of_file_is_no_project() {
    let text = Entry::new("notes.txt", b"hello");
    let foreign = Entry::new(TEXT, br#"{"format":"other","version":7,"x":[1]}"#);
    let release = Entry::new(TEXT, br#"{"name":"x","version":"1.2.0"}"#);
    let numbered = Entry::new(TEXT, br#"{"version":"1.2.0","format":3}"#);
    let unnamed = Entry::new(TEXT, b"{}");
    for file in [
        Vec::new(),
        b"PK\x03".to_vec(),
        PNG.to_vec(),
        archive(&[]),
        archive(&[text]),
        archive(&[foreign]),
        archive(&[release]),
        archive(&[numbered]),
        archive(&[unnamed]),
        [b"#!/bin/sh\n", written(&coloured_project()).as_slice()].concat(),
    ] {
        assert_refused(&file, ErrorKind::NotProject, NOT_PROJECT);
    }
}

#[test]
fn a_text_part_that_is_repeated_compressed_encrypted_or_changed_is_refused() {
    let text = || entries(&coloured_project()).swap_remove(0);
    for (file, reason) in [
        (
            vec![text(), text()],
            "the file has two entries project.json",
        ),
        (
            vec![text().both(|record| record.method = 8)],
            "the entry project.json is compressed",
        ),
        (
            vec![text().both(|record| record.flags = 1)],
            "the entry project.json is encrypted",
        ),
        (
            vec![text().both(|record| record.size += 1)],
            "the entry project.json declares two sizes",
        ),
        (
            vec![text().both(|record| record.crc ^= 1)],
            "the entry project.json does not have its checksum",
        ),
        (
            vec![text().both(|record| (record.compressed, record.size) = (u32::MAX, u32::MAX))],
            "the entry project.json lies outside the file",
        ),
        (
            vec![text().at(u32::MAX - 1)],
            "the entry project.json lies outside the file",
        ),
    ] {
        assert_refused(&archive(&file), ErrorKind::Damaged, reason);
    }
}

#[test]
fn the_version_is_checked_before_the_other_fields_and_entries() {
    let newer = Entry::new(
        TEXT,
        br#"{"version":3,"slots":7,"format":"escher-project"}"#,
    );
    let packed = Entry::new("motifs/1.svg", b"<svg/>").both(|record| record.method = 8);
    assert_refused(
        &archive(&[newer, packed]),
        ErrorKind::NewerVersion { version: 3 },
        "a newer Escher made the file, in version 3 of the format",
    );
    let first = "\"version\":2";
    for other in ["\"version\":0", "\"version\":null"] {
        assert_text_refused(
            first,
            other,
            ErrorKind::Damaged,
            "the version of the format is not a whole number from 1",
        );
    }
    for (other, cause) in [
        (
            "\"version\":2.0",
            "invalid type: floating point `2.0`, expected u64 at line 1 column 40",
        ),
        (
            "\"version\":2,\"version\":1",
            "duplicate field `version` at line 1 column 48",
        ),
    ] {
        let reason = format!("{BAD_TEXT}: {cause}");
        assert_text_refused(first, other, ErrorKind::Damaged, &reason);
    }
}

#[test]
fn a_text_part_with_other_fields_is_refused_and_the_field_is_named() {
    for (from, to, cause) in [
        ("\"turn\"", "\"twist\"", "unknown field `twist`"),
        (
            "\"look\":{",
            "\"look\":{\"border\":1,",
            "duplicate field `border`",
        ),
        (
            "\"shape\":{}",
            "\"shape\":{\"a\":1,\"a\":2}",
            "duplicate field `a`",
        ),
        ("\"turn\":0.0,", "", "missing field `turn`"),
        (
            "\"polygons\":\"010\",",
            "\"polygons\":\"010\",\"colouring\":\"one\",",
            "surplus field `polygons` beside `colouring`",
        ),
        (
            "\"polygons\":\"010\",",
            "\"colouring\":\"one\",",
            "surplus field `arrangement` beside `colouring`",
        ),
        (
            "\"polygons\":\"010\",",
            "",
            "missing field `polygons` beside `arrangement`",
        ),
        (
            "\"arrangement\":{",
            "\"arrangements\":{",
            "unknown field `arrangements`",
        ),
        (
            "\"polygons\":\"010\",",
            "\"polygons\":\"010\",\"kept\":{\"id\":\"12c\",\"table\":[]},",
            "surplus field `kept` beside an arrangement other than `plain`",
        ),
        (
            "\"table\":[",
            "\"weight\":1,\"table\":[",
            "unknown field `weight`",
        ),
        (
            "\"typed\":{\"width\":4096,\"height\":4096}",
            "\"typed\":[4096,4096]",
            "invalid type: sequence, expected an object",
        ),
        (
            "\"arrangement\":{",
            "\"colouring\":null,\"arrangement\":{",
            "invalid type: null, expected a name or an object",
        ),
        (
            "\"turn\"",
            "\"a\\u001b\\u202e'\\\"\"",
            "unknown field `a\\u{1b}\\u{202e}'\"`",
        ),
        (
            "\"longer\":4096",
            "\"longer\":4294967296",
            "invalid value: integer `4294967296`, expected u32",
        ),
        ("\"zoom\":1.0", "\"zoom\":1e999", "number out of range"),
        ("}}", "}", "EOF while parsing an object"),
    ] {
        let mut entries = entries(&polygon_project());
        let text = text_of(&written(&polygon_project()));
        assert!(text.contains(from), "{from}");
        entries[0] = Entry::new(TEXT, text.replacen(from, to, 1).as_bytes());
        let (kind, text) = opened(&archive(&entries)).expect_err("the file is refused");
        assert_eq!(kind, ErrorKind::Damaged);
        let start = format!("cannot read project: {BAD_TEXT}: {cause}");
        assert!(text.starts_with(&start), "{text}");
    }
}

#[test]
fn a_ring_belongs_to_its_model_and_to_a_version_that_has_it() {
    let ring = ",\"ring\":{\"side\":1,\"repeats\":9}";
    let old = ("\"version\":2", "\"version\":1");
    for (changes, cause) in [
        (
            vec![(ring, "")],
            "missing field `ring` beside the model `ring`",
        ),
        (
            vec![("\"model\":\"ring\"", "\"model\":\"band\"")],
            "surplus field `ring` beside a model other than `ring`",
        ),
        (vec![old], "unknown field `ring`"),
        (
            vec![old, ("\"model\":\"ring\"", "\"model\":\"band\"")],
            "unknown field `ring`",
        ),
    ] {
        let reason = format!("{BAD_TEXT}: {cause}");
        assert_changes_refused(&ring_project(), &changes, ErrorKind::Damaged, &reason);
    }
    assert_changes_refused(
        &ring_project(),
        &[old, (ring, "")],
        ErrorKind::InvalidValue,
        "the hyperbolic model has an unknown name",
    );
}

#[test]
fn upright_pictures_need_a_version_that_has_them() {
    let old = ("\"version\":2", "\"version\":1");
    let reason = "the arrangement has an unknown name";
    assert_changes_refused(&upright_project(), &[old], ErrorKind::InvalidValue, reason);
    let reason = "the arrangement has an unknown field";
    for project in [several_upright_project(), kept_upright_project()] {
        assert_changes_refused(&project, &[old], ErrorKind::InvalidValue, reason);
    }
}

#[test]
fn a_file_with_a_wrong_entry_is_refused() {
    type Change = fn(&mut Vec<Entry>);
    let cases: [(Change, &str); 14] = [
        (
            |entries| entries.push(Entry::new("notes.txt", b"")),
            "the file has an entry that is no part of a project",
        ),
        (
            |entries| entries.push(Entry::new("pictures/13.png", PNG)),
            "the file has an entry that is no part of a project",
        ),
        (
            |entries| entries.push(Entry::new("pictures/../1.png", PNG)),
            "the file has an entry that is no part of a project",
        ),
        (
            |entries| entries.push(entries[1].clone()),
            "the file has two entries pictures/1.png",
        ),
        (
            |entries| {
                entries.truncate(1);
                for number in 1..=13 {
                    let end = if number > 12 { "jpg" } else { "png" };
                    let number = (number - 1) % 12 + 1;
                    entries.push(Entry::new(&format!("pictures/{number}.{end}"), PNG));
                }
            },
            "the file has more than 12 pictures",
        ),
        (
            |entries| entries[1] = entries[1].clone().both(|record| record.method = 8),
            "the entry pictures/1.png is compressed",
        ),
        (
            |entries| entries[1].local.method = 8,
            "the entry pictures/1.png is compressed",
        ),
        (
            |entries| entries[2] = entries[2].clone().central(|record| record.flags = 0x2000),
            "the entry pictures/2.jpg is encrypted",
        ),
        (
            |entries| entries[2] = entries[2].clone().central(|record| record.size -= 1),
            "the entry pictures/2.jpg declares two sizes",
        ),
        (
            |entries| {
                entries[2] = entries[2]
                    .clone()
                    .both(|record| (record.size, record.compressed) = (9999, 9999));
            },
            "the entry pictures/2.jpg lies outside the file",
        ),
        (
            |entries| entries[1].local.name = b"pictures/2.png".to_vec(),
            "the entry pictures/1.png has two descriptions that differ",
        ),
        (
            |entries| entries[1].local.crc ^= 1,
            "the entry pictures/1.png has two descriptions that differ",
        ),
        (
            |entries| {
                entries.truncate(2);
                let inner = archive(&[Entry::new("pictures/2.jpg", JPEG)]);
                let data = [PNG, inner.as_slice()].concat();
                let headers = 30 + TEXT.len() + 30 + "pictures/1.png".len();
                let start = headers + entries[0].data.len() + PNG.len();
                entries[1] = Entry::new("pictures/1.png", &data);
                let start = u32::try_from(start).expect("the file is small");
                let other = Entry::new("pictures/2.jpg", JPEG).at(start);
                entries.push(other);
            },
            "two entries of the file overlap",
        ),
        (
            |entries| {
                let text = &entries[0];
                let start = 30 + text.central.name.len() + text.data.len();
                let start = u32::try_from(start).expect("the file is small");
                entries[2] = entries[1].clone().at(start);
                entries[2].central.name = b"pictures/2.jpg".to_vec();
            },
            "the entry pictures/2.jpg has two descriptions that differ",
        ),
    ];
    for (change, reason) in cases {
        let mut entries = entries(&polygon_project());
        change(&mut entries);
        assert_refused(&archive(&entries), ErrorKind::Damaged, reason);
    }
}

#[test]
fn slots_and_pictures_have_to_match() {
    let mut fewer = entries(&polygon_project());
    fewer.pop();
    assert_refused(
        &archive(&fewer),
        ErrorKind::Damaged,
        "a slot names a picture that the file lacks",
    );
    let mut more = entries(&polygon_project());
    more.push(Entry::new("pictures/3.png", PNG));
    assert_refused(
        &archive(&more),
        ErrorKind::Damaged,
        "no slot shows the entry pictures/3.png",
    );
    assert_text_refused(
        "\"file\":\"pictures/1.png\"",
        "\"file\":\"/etc/passwd\"",
        ErrorKind::Damaged,
        "a slot names a picture that the file lacks",
    );
    let slot = r##"{"colour":"#000","placement":{"offset":[0,0],"angle":0,"scale":1}},"##;
    assert_text_refused(
        "\"slots\":[",
        &format!("\"slots\":[{}", slot.repeat(9)),
        ErrorKind::InvalidValue,
        "there are 13 slots, more than 12",
    );
}

#[test]
fn a_value_that_its_type_refuses_is_refused() {
    for (from, to, reason) in [
        (
            "*632",
            "*6?2",
            "the signature is not valid: cannot parse orbifold signature: unexpected character '?'",
        ),
        ("*632", "*2222", "the shape parameter aspect is missing"),
        (
            "\"shape\":{}",
            "\"shape\":{\"aspect\":1}",
            "the signature *632 has no shape parameter `aspect`",
        ),
        (
            "\"010\"",
            "\"01\"",
            "the marks of the polygons are not valid",
        ),
        (
            "\"010\"",
            "\"012\"",
            "the marks of the polygons are not valid",
        ),
        (
            "\"window\"",
            "\"round\"",
            "the shape of the page has an unknown name",
        ),
        (
            "\"shape\":{}",
            "\"shape\":{\"a\\u001b\":1}",
            "the signature *632 has no shape parameter `a\\u{1b}`",
        ),
        ("\"phong\"", "\"Phong\"", "the shading has an unknown name"),
        (
            "\"disk\"",
            "\"ball\"",
            "the hyperbolic model has an unknown name",
        ),
        (
            "#ffffff",
            "white",
            "a colour is not valid: cannot read colour: the text is not of the form #rgb or #rrggbb",
        ),
    ] {
        assert_text_refused(from, to, ErrorKind::InvalidValue, reason);
    }
    for (from, to, start) in [
        ("\"12c\"", "\"12C\"", "the arrangement is not valid: "),
        ("\"zoom\":1.0", "\"zoom\":65", "the view is not valid: "),
        (
            "\"scale\":1.2",
            "\"scale\":0",
            "the placement of a picture is not valid: ",
        ),
    ] {
        let mut entries = entries(&polygon_project());
        let text = text_of(&written(&polygon_project()));
        entries[0] = Entry::new(TEXT, text.replacen(from, to, 1).as_bytes());
        let (kind, text) = opened(&archive(&entries)).expect_err("the file is refused");
        assert_eq!(kind, ErrorKind::InvalidValue);
        let start = format!("cannot read project: {start}");
        assert!(text.starts_with(&start), "{text}");
    }
}

#[test]
fn a_colouring_has_its_name() {
    for (colouring, reason) in [
        ("\"plain\"", "the colouring has an unknown name"),
        (
            "{\"id\":\"2a\",\"table\":[]}",
            "a colouring with one or two colours has an id in place of its name",
        ),
    ] {
        let mut entries = entries(&coloured_project());
        let text = text_of(&written(&coloured_project()));
        let (start, rest) = text.split_once("{\"id\"").expect("the text has an id");
        let (_, end) = rest.split_once('}').expect("the text has an end");
        entries[0] = Entry::new(TEXT, format!("{start}{colouring}{end}").as_bytes());
        assert_refused(&archive(&entries), ErrorKind::InvalidValue, reason);
    }
}

#[test]
fn a_picture_with_a_wrong_checksum_or_of_another_kind_is_refused() {
    let changed = |change: fn(&mut Entry)| {
        let mut entries = entries(&polygon_project());
        change(&mut entries[1]);
        archive(&entries)
    };
    assert_refused(
        &changed(|entry| entry.data[9] ^= 1),
        ErrorKind::Damaged,
        "the entry pictures/1.png does not have its checksum",
    );
    assert_refused(
        &changed(|entry| *entry = Entry::new("pictures/1.png", JPEG)),
        ErrorKind::Damaged,
        "the entry pictures/1.png holds another kind of picture",
    );
    assert_refused(
        &changed(|entry| *entry = Entry::new("pictures/1.png", b"GIF89a")),
        ErrorKind::InvalidValue,
        "a picture is neither a PNG nor a JPEG file",
    );
}

struct Failing {
    file: Cursor<Vec<u8>>,
    reads: usize,
}

impl Read for Failing {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        self.reads = self
            .reads
            .checked_sub(1)
            .ok_or(io::ErrorKind::PermissionDenied)?;
        self.file.read(buffer)
    }
}

impl Seek for Failing {
    fn seek(&mut self, position: SeekFrom) -> io::Result<u64> {
        self.file.seek(position)
    }
}

#[test]
fn read_reports_the_error_of_the_source_wherever_it_fails() {
    let failing = |reads| Failing {
        file: Cursor::new(written(&polygon_project())),
        reads,
    };
    let needed = (0..1000).find(|&reads| read(failing(reads)).is_ok());
    for reads in 0..needed.expect("the project opens") {
        let error = read(failing(reads)).expect_err("the source fails");
        assert_eq!(error.kind(), ErrorKind::Read);
        let source = core::error::Error::source(&error);
        let source = source.and_then(|source| source.downcast_ref::<io::Error>());
        let kind = source.map(io::Error::kind);
        assert_eq!(kind, Some(io::ErrorKind::PermissionDenied));
    }
}

#[test]
fn the_tiles_lack_a_field_that_the_message_names() {
    let text = text_of(&written(&polygon_project()));
    let (start, rest) = text.split_once("\"tiles\":").expect("the text has tiles");
    let (_, end) = rest.split_once(",\"slots\"").expect("the text has slots");
    for (tiles, cause) in [
        ("{}", "missing field `colouring`"),
        (
            "{\"polygons\":\"010\"}",
            "missing field `arrangement` beside `polygons`",
        ),
        (
            "{\"colouring\":\"one\",\"kept\":{\"id\":\"12c\",\"table\":[]}}",
            "surplus field `kept` beside `colouring`",
        ),
    ] {
        let mut entries = entries(&polygon_project());
        let text = format!("{start}\"tiles\":{tiles},\"slots\"{end}");
        entries[0] = Entry::new(TEXT, text.as_bytes());
        let (kind, text) = opened(&archive(&entries)).expect_err("the file is refused");
        assert_eq!(kind, ErrorKind::Damaged);
        assert!(text.contains(cause), "{text}");
    }
}

#[test]
fn a_wrong_field_of_an_arrangement_is_named() {
    let text = text_of(&written(&polygon_project()));
    let (start, rest) = text.split_once("\"tiles\":").expect("the text has tiles");
    let (_, end) = rest.split_once(",\"slots\"").expect("the text has slots");
    let found = "{\"id\":\"36a\",\"table\":[]}";
    for (fields, cause) in [
        (
            format!("\"upright\":{found},\"id\":\"36a\""),
            "surplus field `id` beside `upright`",
        ),
        (
            format!("\"upright\":{found},\"table\":[]"),
            "surplus field `table` beside `upright`",
        ),
        ("\"table\":[]".to_owned(), "missing field `id`"),
        ("\"id\":\"36a\"".to_owned(), "missing field `table`"),
    ] {
        for place in [
            format!("\"arrangement\":{{{fields}}}"),
            format!("\"arrangement\":\"plain\",\"kept\":{{{fields}}}"),
        ] {
            let mut entries = entries(&polygon_project());
            let text = format!("{start}\"tiles\":{{\"polygons\":\"010\",{place}}},\"slots\"{end}");
            entries[0] = Entry::new(TEXT, text.as_bytes());
            let (kind, text) = opened(&archive(&entries)).expect_err("the file is refused");
            assert_eq!(kind, ErrorKind::Damaged, "{place}");
            assert!(text.contains(cause), "{place}: {text}");
        }
    }
}

#[test]
fn an_unknown_name_of_an_arrangement_is_refused() {
    let text = text_of(&written(&polygon_project()));
    let (start, rest) = text.split_once("{\"id\"").expect("the text has an id");
    let (_, end) = rest.split_once('}').expect("the text has an end");
    let mut entries = entries(&polygon_project());
    entries[0] = Entry::new(TEXT, format!("{start}\"one\"{end}").as_bytes());
    let reason = "the arrangement has an unknown name";
    assert_refused(&archive(&entries), ErrorKind::InvalidValue, reason);
}

#[test]
fn a_long_name_is_shortened_in_the_message() {
    let name = format!(
        "start{}\u{1b}{}",
        "\u{1f41f}".repeat(200),
        "x".repeat(100_000)
    );
    let json = serde_json::to_string(&name).expect("the name is text");
    for (from, to) in [
        ("\"turn\"".to_owned(), json.clone()),
        ("\"zoom\":1.0".to_owned(), format!("\"zoom\":{json}")),
        ("\"shape\":{}".to_owned(), format!("\"shape\":{{{json}:1}}")),
        (
            "\"shape\":{}".to_owned(),
            format!("\"shape\":{{{json}:1,{json}:1}}"),
        ),
    ] {
        let mut entries = entries(&polygon_project());
        let text = text_of(&written(&polygon_project()));
        entries[0] = Entry::new(TEXT, text.replacen(&from, &to, 1).as_bytes());
        let (_, text) = opened(&archive(&entries)).expect_err("the file is refused");
        assert!(text.contains("start\u{1f41f}"), "{text}");
        assert!(text.contains("..."), "{text}");
        assert!(text.chars().count() < 500, "{text}");
    }
    let mut entries = entries(&polygon_project());
    let text = text_of(&written(&polygon_project()));
    entries[0] = Entry::new(TEXT, text.replacen("\"turn\"", &json, 1).as_bytes());
    let (_, text) = opened(&archive(&entries)).expect_err("the file is refused");
    assert!(
        text.contains("x`, expected one of `centre`, `turn`"),
        "{text}"
    );
}

#[test]
fn the_checks_run_in_their_order() {
    type Fault = fn(&mut Vec<Entry>);
    fn change(entry: &mut Entry, from: &str, to: &str) {
        let text = String::from_utf8(entry.data.clone()).expect("the text is UTF-8");
        assert!(text.contains(from), "{from}");
        *entry = Entry::new(TEXT, text.replacen(from, to, 1).as_bytes());
    }
    let faults: [(Fault, &str); 7] = [
        (
            |entries| change(&mut entries[0], "\"version\":2", "\"version\":3"),
            "a newer Escher made the file, in version 3 of the format",
        ),
        (
            |entries| change(&mut entries[0], "\"polygons\"", "\"polygon\""),
            BAD_TEXT,
        ),
        (
            |entries| entries.push(Entry::new("notes.txt", b"")),
            "the file has an entry that is no part of a project",
        ),
        (
            |entries| change(&mut entries[0], "pictures/2.jpg", "pictures/3.jpg"),
            "a slot names a picture that the file lacks",
        ),
        (
            |entries| change(&mut entries[0], "\"phong\"", "\"Phong\""),
            "the shading has an unknown name",
        ),
        (
            |entries| entries[2].data[0] ^= 1,
            "the entry pictures/2.jpg does not have its checksum",
        ),
        (
            |entries| entries[1] = Entry::new("pictures/1.png", JPEG),
            "the entry pictures/1.png holds another kind of picture",
        ),
    ];
    for (place, (_, reason)) in faults.iter().enumerate() {
        let mut entries = entries(&polygon_project());
        for (fault, _) in &faults[place..] {
            fault(&mut entries);
        }
        let (_, text) = opened(&archive(&entries)).expect_err("the file is refused");
        let start = format!("cannot read project: {reason}");
        assert!(text.starts_with(&start), "{text}");
    }
}
