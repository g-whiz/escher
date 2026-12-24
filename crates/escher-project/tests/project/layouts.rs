use escher_project::ErrorKind;

use crate::common::{
    Entry, Layout, PNG, TEXT, add_entries, archive, assert_refused, end_record, entries, field,
    opened, polygon_project, text_of, written, zip64_records,
};

const HIDDEN: &str = "the file has bytes that belong to none of its entries";
const END: &str = "the end of the file does not match its entries";
const DIFFER: &str = "the entry pictures/1.png has two descriptions that differ";
const OTHER_FIELD: u16 = 0x9999;
const UNICODE_PATH: u16 = 0x7075;
const TIMESTAMP: u16 = 0x5455;
const OWNER: u16 = 0x7875;

fn other_entries() -> Vec<Entry> {
    let mut entries = entries(&polygon_project());
    let text = text_of(&written(&polygon_project()));
    let text = text.replacen("\"phong\"", "\"flat\"", 1);
    entries[0] = Entry::new(TEXT, text.as_bytes());
    entries
}

fn assert_damaged(file: &[u8], reason: &str) {
    assert_refused(file, ErrorKind::Damaged, reason);
}

fn assert_not_opened(file: &[u8]) {
    let refused = opened(file).map_err(|(kind, _)| kind);
    assert_eq!(refused, Err(ErrorKind::Damaged));
}

fn with_descriptor(name: &str, data: &[u8], signed: bool, wide: bool) -> Entry {
    let mut entry = Entry::new(name, data).both(|record| record.flags = 8);
    let mut descriptor = Vec::new();
    if signed {
        descriptor.extend(b"PK\x07\x08");
    }
    descriptor.extend(entry.central.crc.to_le_bytes());
    for size in [entry.central.compressed, entry.central.size] {
        if wide {
            descriptor.extend(u64::from(size).to_le_bytes());
        } else {
            descriptor.extend(size.to_le_bytes());
        }
    }
    entry.descriptor = descriptor;
    (entry.local.crc, entry.local.compressed, entry.local.size) = (0, 0, 0);
    entry
}

#[test]
fn two_archives_in_one_file_are_refused() {
    let good = archive(&entries(&polygon_project()));
    let other = archive(&other_entries());
    assert!(opened(&good).is_ok() && opened(&other).is_ok());
    for file in [
        [other.as_slice(), &good].concat(),
        [good.as_slice(), &other].concat(),
        [good.as_slice(), b"junk"].concat(),
    ] {
        assert_not_opened(&file);
    }
}

#[test]
fn a_comment_of_the_archive_is_refused() {
    let other = archive(&other_entries());
    for comment in [b"hello".as_slice(), &other] {
        let mut file = archive(&entries(&polygon_project()));
        let length = u16::try_from(comment.len()).expect("the comment is short");
        let place = file.len() - 2;
        file[place..].copy_from_slice(&length.to_le_bytes());
        file.extend(comment);
        assert_not_opened(&file);
    }
}

#[test]
fn a_comment_of_an_entry_is_refused() {
    for (place, name) in [(0, TEXT), (2, "pictures/2.jpg")] {
        let mut entries = entries(&polygon_project());
        entries[place].central.comment = b"hello".to_vec();
        let reason = format!("the entry {name} has a comment");
        assert_damaged(&archive(&entries), &reason);
    }
}

#[test]
fn bytes_outside_the_entries_are_refused() {
    let good = entries(&polygon_project());
    let mut hidden = Vec::new();
    add_entries(&mut hidden, &other_entries());
    let layout = Layout::after(hidden.clone(), &good);
    let end = end_record(layout.count, layout.size, layout.start);
    assert_damaged(&layout.ended_by(&end), HIDDEN);
    for place in 0..good.len() {
        for bytes in [b"x".as_slice(), &hidden] {
            let mut entries = good.clone();
            entries[place].descriptor = bytes.to_vec();
            assert_damaged(&archive(&entries), HIDDEN);
        }
    }
}

#[test]
fn an_end_record_with_wrong_numbers_is_refused() {
    let layout = Layout::new(&entries(&polygon_project()));
    let &Layout {
        count, size, start, ..
    } = &layout;
    assert!(opened(&layout.ended_by(&end_record(count, size, start))).is_ok());
    for end in [
        end_record(count - 1, size, start),
        end_record(count + 96, size, start),
        end_record(u16::MAX, size, start),
        end_record(count, size - 1, start),
        end_record(count, u32::MAX, start),
    ] {
        assert_damaged(&layout.ended_by(&end), END);
    }
    for wrong in [start - 1, 0] {
        assert_not_opened(&layout.ended_by(&end_record(count, size, wrong)));
    }
    for place in [4, 6, 8] {
        let mut end = end_record(count, size, start);
        end[place] ^= 1;
        assert_damaged(&layout.ended_by(&end), END);
    }
}

#[test]
fn a_directory_hidden_in_the_last_record_is_refused() {
    let mut entries = entries(&polygon_project());
    let mut file = Vec::new();
    let hidden = add_entries(&mut file, &other_entries());
    entries[2].central.extra = field(OTHER_FIELD, &hidden);
    let layout = Layout::new(&entries);
    let size = u32::try_from(hidden.len()).expect("the directory is small");
    let end = end_record(layout.count, size, layout.start);
    assert_damaged(&layout.ended_by(&end), END);
    let zip64 = zip64_records(3, u64::from(size), 0, 0);
    entries[2].central.extra = field(OTHER_FIELD, &[hidden, zip64].concat());
    assert_damaged(&archive(&entries), END);
}

#[test]
fn zip64_end_records_count_when_they_match() {
    let layout = Layout::new(&entries(&polygon_project()));
    let (count, size, start) = (layout.count, layout.size, layout.start);
    let numbers = [u64::from(count), u64::from(size), u64::from(start)];
    let at = numbers[1] + numbers[2];
    let zip64 = |[count, size, start]: [u64; 3], at| zip64_records(count, size, start, at);
    let good = zip64(numbers, at);
    let ends = |zip64: &[u8], end: &[u8]| layout.ended_by(&[zip64, end].concat());
    let marked = end_record(u16::MAX, u32::MAX, u32::MAX);
    for end in [
        end_record(count, size, start),
        end_record(count, size, u32::MAX),
        marked.clone(),
    ] {
        assert_eq!(opened(&ends(&good, &end)), Ok(polygon_project()));
    }
    for end in [
        end_record(count + 1, size, start),
        end_record(count, size, start - 1),
    ] {
        assert_not_opened(&ends(&good, &end));
    }
    for place in 0..3 {
        let mut numbers = numbers;
        numbers[place] += 1;
        assert_not_opened(&ends(&zip64(numbers, at), &marked));
    }
    for (place, byte) in good.iter().enumerate() {
        let mut changed = good.clone();
        changed[place] = !byte;
        let accepted = opened(&ends(&changed, &marked)).is_ok();
        assert_eq!(accepted, (12..16).contains(&place), "{place}");
    }
}

#[test]
fn every_form_of_a_data_descriptor_is_read() {
    let project = polygon_project();
    for (signed, wide) in [(false, false), (true, false), (false, true), (true, true)] {
        let entries: Vec<Entry> = entries(&project)
            .iter()
            .map(|entry| {
                let name = String::from_utf8_lossy(&entry.central.name);
                with_descriptor(&name, &entry.data, signed, wide)
            })
            .collect();
        assert_eq!(opened(&archive(&entries)), Ok(project.clone()));
    }
}

#[test]
fn a_wrong_data_descriptor_is_refused() {
    type Change = fn(&mut Vec<u8>);
    let changes: [(Change, &str); 6] = [
        (Vec::clear, DIFFER),
        (|bytes| bytes[4] ^= 1, DIFFER),
        (|bytes| bytes[8] ^= 1, DIFFER),
        (|bytes| bytes[12] ^= 1, DIFFER),
        (|bytes| bytes.push(0), DIFFER),
        (|bytes| bytes.extend([0; 9]), HIDDEN),
    ];
    for (change, reason) in changes {
        let mut entries = entries(&polygon_project());
        entries[1] = with_descriptor("pictures/1.png", PNG, true, false);
        change(&mut entries[1].descriptor);
        assert_damaged(&archive(&entries), reason);
    }
    let mut entries = entries(&polygon_project());
    entries[1] = with_descriptor("pictures/1.png", PNG, true, false);
    entries[1].local.flags = 0;
    assert_damaged(&archive(&entries), DIFFER);
}

fn with_checksum(data: &[u8], checksum: u32) -> Vec<u8> {
    let mut table = [0_u32; 256];
    for (index, entry) in (0_u32..).zip(&mut table) {
        *entry = (0..8).fold(index, |value, _| {
            if value & 1 == 1 {
                (value >> 1) ^ 0xedb8_8320
            } else {
                value >> 1
            }
        });
    }
    let mut value = !checksum;
    for _ in 0..4 {
        let index = table.iter().position(|entry| entry >> 24 == value >> 24);
        let index = index.expect("each first byte occurs");
        let low = u32::try_from(index).expect("the index is small");
        value = ((value ^ table[index]) << 8) | low;
    }
    let end = value ^ !rawzip::crc32(data);
    let bytes = [data, &end.to_le_bytes()].concat();
    assert_eq!(rawzip::crc32(&bytes), checksum);
    bytes
}

#[test]
fn a_data_descriptor_inside_the_directory_or_another_entry_is_refused() {
    let good = entries(&polygon_project());
    let [text, _, other] = good.as_slice() else {
        panic!("the project has two pictures");
    };
    for (start, size) in [(b"PK\x01\x02", 20_u32), (b"PK\x03\x04", 2 << 16)] {
        let length = usize::try_from(size).expect("the size is small");
        let data = [&PNG[..8], &vec![0; length - 12]].concat();
        let data = with_checksum(&data, u32::from_le_bytes(*start));
        let mut picture = with_descriptor("pictures/1.png", &data, false, false);
        let descriptor = std::mem::take(&mut picture.descriptor);
        let entries = if size == 20 {
            [text.clone(), other.clone(), picture]
        } else {
            [text.clone(), picture, other.clone()]
        };
        let mut file = archive(&entries);
        let after = 30 + TEXT.len() + text.data.len() + length;
        let place = file
            .windows(4)
            .enumerate()
            .filter(|(place, bytes)| bytes == start && *place >= after);
        let (place, _) = place
            .min_by_key(|&(place, _)| place)
            .expect("the record exists");
        file[place..place + descriptor.len()].copy_from_slice(&descriptor);
        assert_damaged(&file, DIFFER);
    }
}

fn second_name(old: &str, new: &str) -> Vec<u8> {
    let checksum = rawzip::crc32(old.as_bytes()).to_le_bytes();
    field(
        UNICODE_PATH,
        &[&[1], checksum.as_slice(), new.as_bytes()].concat(),
    )
}

#[test]
fn a_second_name_of_an_entry_is_refused() {
    let (first, second) = ("pictures/1.png", "pictures/2.jpg");
    for (place, name, other) in [
        (0, TEXT, first),
        (1, first, second),
        (2, second, first),
        (1, first, "../../../evil.sh"),
    ] {
        let extra = second_name(name, other);
        let extra = [field(OTHER_FIELD, b"x"), extra].concat();
        for in_directory in [true, false] {
            let mut entries = entries(&polygon_project());
            let entry = &mut entries[place];
            let record = if in_directory {
                &mut entry.central
            } else {
                &mut entry.local
            };
            record.extra.clone_from(&extra);
            let reason = format!("the entry {name} has a second name");
            assert_damaged(&archive(&entries), &reason);
        }
    }
}

#[test]
fn a_project_packed_again_by_info_zip_without_compression_opens() {
    let time = 1_700_000_000_u32.to_le_bytes();
    let owner = [1, 4, 0xe8, 3, 0, 0, 4, 0xe8, 3, 0, 0];
    let extra = |times: &[u8]| {
        let times = [&[3], times].concat();
        [field(TIMESTAMP, &times), field(OWNER, &owner)].concat()
    };
    let mut entries = entries(&polygon_project());
    entries.rotate_left(1);
    for entry in &mut entries {
        entry.local.extra = extra([time, time].as_flattened());
        entry.central.extra = extra(&time);
    }
    assert_eq!(opened(&archive(&entries)), Ok(polygon_project()));
}

#[test]
fn a_header_before_a_data_descriptor_holds_nothing_or_the_right_values() {
    let good = with_descriptor("pictures/1.png", PNG, true, false);
    let (crc, size) = (good.central.crc, good.central.size);
    let file = |crc, compressed, size, extra: &[u8]| {
        let mut entries = entries(&polygon_project());
        entries[1] = good.clone();
        let local = &mut entries[1].local;
        (local.crc, local.compressed, local.size) = (crc, compressed, size);
        local.extra = extra.to_vec();
        archive(&entries)
    };
    let zip64 = |size: u64| field(1, [size.to_le_bytes(); 2].as_flattened());
    let marked = u32::MAX;
    for file in [
        file(0, 0, 0, &[]),
        file(crc, size, size, &[]),
        file(crc, 0, size, &[]),
        file(0, marked, marked, &[]),
        file(0, marked, marked, &zip64(0)),
        file(0, marked, marked, &zip64(u64::from(size))),
    ] {
        assert_eq!(opened(&file), Ok(polygon_project()));
    }
    for file in [
        file(crc ^ 1, 0, 0, &[]),
        file(0, 5, 0, &[]),
        file(0, 0, 5, &[]),
        file(crc, size, 1 << 31, &[]),
        file(0, marked, marked, &zip64(5)),
    ] {
        assert_damaged(&file, DIFFER);
    }
}
