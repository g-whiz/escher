# Project File Design

| Field | Value |
| --- | --- |
| Status | Living document |
| Date | 2026-12-27 |
| Applies to | `crates/escher-project`, and what a program does with a project file |

## 1. Scope

This document specifies the project file, in which an artist saves the work and opens it again later, and the crate `escher-project`, which reads and writes it. "The program" is the window application `escher-gui`.

Section 3 of `docs/design/gui.md` records the owner's decisions, its Section 6.7 specifies the controls, the question about unsaved work, and undo, and its Section 6.8 the recovery copies, which have the same format. Exchange with other programs is out of scope.

## 2. Requirements Language

Best Current Practice (BCP) 14 defines the key words in this section.

The key words "MUST", "MUST NOT", "REQUIRED", "SHALL", "SHALL NOT", "SHOULD", "SHOULD NOT", "RECOMMENDED", "NOT RECOMMENDED", "MAY", and "OPTIONAL" in this document are to be interpreted as described in BCP 14 [RFC2119] [RFC8174] when, and only when, they appear in all capitals, as shown here.

### 2.1. Terminology

This document uses the terms of Section 2.1 of `docs/design/gui.md`, and adds these:

- text part: The entry `project.json` of a project file.
- found result: A colouring or an arrangement that a search has found.
- table: The coset table of a found result (Section 6 of `docs/design/group.md`).

## 3. Crate

The format has a crate of its own, because `escher` may read projects later without Slint, and `escher-scene` has no external dependency.

The public surface is the type `Project` with its parts, the functions `read` and `write()`, and the errors. `Project::has_same_work_as` compares two projects without the centre, turn, and zoom of the view, for the question about unsaved work (GUI-31 of `docs/design/gui.md`).

The crate runs no search, builds no domain, and never sees a path.

## 4. Container

A project file has the extension `.escher` and is a ZIP archive with these entries:

- `project.json`: The text part, in JSON [RFC8259].
- `pictures/1.png`, `pictures/2.jpg`, and so on: The picture files.

PRJ-1. The writer MUST store every entry without compression, and the reader refuses any other (PRJ-8). The pictures are compressed already, and an entry that is not compressed takes no more memory than its bytes in the file, so a small file cannot fill the memory with its entries.

ZIP lets the artist get the pictures out with any archive program, even when Escher refuses the file. One JSON file with the pictures in Base64 would take a third more space, and a binary layout of its own would need a parser that only this project tests.

`rawzip` has no `unsafe` code and no dependency, but leaves the checks of PRJ-8 to its caller. The better-known crate `zip` brings about five new crates and compression code, and also leaves some of these checks to its caller.

## 5. Contents

The JSON Schema `crates/escher-project/project.schema.json` is the authoritative definition of the text part. This shortened illustration shows its form:

```json
{
  "format": "escher-project",
  "version": 2,
  "symmetry": { "signature": "*732", "shape": {} },
  "tiles": { "polygons": "010", "arrangement": "upright" },
  "slots": [
    {
      "colour": "#e9c46a",
      "picture": { "file": "pictures/1.png", "name": "fish.png" },
      "placement": { "offset": [0.1, 0.0], "angle": 0.5, "scale": 1.2 }
    }
  ]
}
```

The signature is stored in its canonical form. The slots include the greyed ones and those whose colour GUI-29 of `docs/design/gui.md` keeps, and a slot between them that keeps nothing has its default colour. Hidden slots at the end that have only their default colour are not stored. The view is stored, because the artist expects the same sight.

The undo history, the selection, the open panel, and the path of an export are not stored.

PRJ-2. A number MUST come back exactly as it was saved, because a changed one would move the picture and make an opened project look unsaved. This needs the feature `float_roundtrip` of `serde_json`.

### 5.1. Pictures

PRJ-3. A project file MUST contain the bytes of each picture file as the artist opened it, and MUST NOT contain a path to it, because a project has to open after the picture was moved or deleted. A picture that several slots share is stored once.

Decoded pixels would take several times as much space for JPEG photographs, and every save would have to encode them again.

The picture also keeps its file name, for display only. The names of the entries come from the writer.

### 5.2. Found Results

An id is a rank in the list of a search (GRP-37 and GRP-45 of `docs/design/group.md`), so a later Escher that orders or limits its search differently would give the same id to another result. A table identifies its colouring whatever the order is, because equal subgroups have equal tables. But only a search makes a `Colouring` (GRP-1), and an untrusted table should not reach the renderer.

PRJ-4. The file MUST hold both the id and the table of each found result. The program MUST run the search for the number of the id, MUST take the result whose table equals the stored one (`find_by_table` of `escher-scene`), whatever its id is now, and MUST use the stored table for nothing else.

The id gives the number of colours to search or, through `PolygonTiling::pictures_with` of `escher-scene`, the number of pictures. The colouring with one colour and the parity colouring are stored as `one` and `parity` without a table, also when the artist chose them as `1a` or `2a`, because a domain has at most one of each (`UNV-36` for the second).

A stored arrangement that is not valid (Section 2.1 of `docs/design/scene.md`) opens as it is, although the window no longer lists it, because the artist's work must not change.

For one upright picture for each kind of polygon, `arrangement` is `upright`, and for polygons in plain colours `plain`. For the upright turning of an arrangement (Section 2.1 of `docs/design/scene.md`), it is an object whose one field `upright` holds that arrangement as a found result. The optional field `kept` beside `plain` holds, in the same form as `arrangement`, the arrangement or upright turning to which "Pictures" returns (Section 6.6 of `docs/design/gui.md`). It is absent when "Pictures" gives one upright picture for each kind.

When no result has the stored table, or the search stops, the project opens with the default colouring or fill, or in the plain colours without the kept arrangement, and a message says so. All slots stay, so no picture is lost, and GUI-33 of `docs/design/gui.md` protects the stored result in the file.

The file stores a default colouring as the colouring that it is, because another version could choose another default.

PRJ-13. The reader MUST accept the value `default` of `arrangement` as `upright`, and the writer MUST NOT write it. Files from before upright pictures hold it when they were saved before the search for the default arrangement had ended or after it had found none. It meant that Escher chooses, so such a project opens with the present default. An absent `kept` beside `plain` in those files meant the default arrangement of that time, and now "Pictures" gives upright pictures there, without a message. No release wrote such a file. Every other project of that time holds its arrangement and opens unchanged.

## 6. Versions

PRJ-5. The text part MUST name the format and a version, a whole number from 1. A change MUST raise the version when it adds, removes, or reinterprets a value, also when it renumbers the sides or corners of a domain, because the tables and marks then mean something else. A version that no release has written yet MAY still gain values.

A change that widens the accepted range of any stored value, such as the set of signatures that Escher draws, MUST also raise the version, whichever crate or program checks that range. An older Escher would otherwise refuse the file without saying that a newer one made it. A change that narrows one MUST say what happens to the values that older versions allowed. A test notices a changed limit only where the schema states it, so not for the numbers in a signature, the shape parameters, and the ranges of the program.

PRJ-6. The reader MUST check the format, then the version, and only then the other fields and entries, and MUST refuse a newer version with a message that a newer Escher made the file, because everything else could have a new form. Every version therefore keeps the entry `project.json`, stored in a ZIP archive, with these two fields.

PRJ-7. In a version that it knows, the reader MUST refuse an unknown, repeated, or missing field and name it. Ignoring an unknown field would lose its value at the next save. As the schema requires, the reader also refuses `null` for an optional field and an array in place of an object.

The writer writes the newest version only. By the owner's decision, a new version of Escher may refuse an older project with a clear message until the first release. After the first release, projects from every released version keep opening.

### 6.1. Versions 2 and 3

The writer writes version 2. Version 3 is planned for the milestone `H5` of Section 3.2 of `docs/design/roadmap.md`. Both versions add names and fields to `view`, for hyperbolic models:

| Version | New name of `model` | New field of `view` |
| --- | --- | --- |
| 2 | `ring` | `ring`, an object with the optional whole numbers `side` and `repeats`. An absent one is automatic |
| 3 | `bent-band` | `angle`, in whole degrees |
| 3 | `star` | `arms`, a whole number |
| 3 | `bent-band` and `star` | `arm_length`, a whole number |

A field of this table is present exactly when `model` has a name in its row. The ranges are those of Sections 5.41 and 5.42 of `docs/design/render.md`. The longer arms of the milestone `H6` widen the range of `arm_length`, so they raise the version again (PRJ-5).

Version 2 also adds the value `upright` of `arrangement` and the field `upright` for the upright turning of an arrangement (Section 5.2).

PRJ-12. The reader MUST accept a file of version 1, which no release writes, with exactly the names and fields of that version, and everything but `default` and an absent `kept` (PRJ-13) MUST keep its meaning, because artists keep their projects. Nothing else has to be converted, since the new versions only add. The reader refuses `ring` and `upright` in a file of version 1 as an unknown name or field. The committed files of version 1 stay in the tests unchanged.

Release 1.0.0 writes version 2 and refuses a file of version 3 with the message of PRJ-6, also when the project uses neither the bent band nor the star, because the writer writes the newest version only.

A stored ring that no longer closes does not make the reader refuse the project. The project opens with the ring still chosen, and the window shows the hint of GUI-46 of `docs/design/gui.md`.

A stored `side` that the domain does not have does not make the reader refuse the project either. It counts as automatic, and it stays in the file until the project has an unsaved change.

## 7. Reading

A project file is untrusted, because artists send projects to each other.

PRJ-8. The reader MUST make these checks in this order, and MUST refuse the whole file at the first failure, because a partly opened project would replace the complete one at the next save:

1. The file starts as a ZIP archive does.
2. Exactly one entry has the name `project.json`. It is well described, as defined below, and has the right checksum.
3. The text part has the format and a known version (PRJ-6).
4. The text part has exactly the fields of that version (PRJ-7). The tiles have either a colouring, or polygons with an arrangement, and `kept` only beside `plain`.
5. The archive has at most 13 entries, which are the text part and one picture for each of 12 slots. Every name has the form that the writer gives, none occurs twice, and no entry has a comment. Every entry is well described, and the parts of the file have the layout below.
6. The slots number at most 12, and each picture that they name has an entry. There is no other entry.
7. A found colouring has at least three colours (Section 5.2). The marks of the polygons and each name, such as that of the shading, are among those of the schema. Every other value passes the constructor or the range that the window uses for it: the parser of the signature, the names and ranges of its shape parameters, `ColouringId`, `parse_colour`, `PicturePlacement::new`, and `View::new`.
8. Each picture has the right checksum.
9. Each picture starts as a file of the kind that its extension names.

ZIP describes each entry twice, in the list of entries and beside its data. An entry is well described when it lies before that list, and both descriptions call it stored and unencrypted, give one size with and without compression, and agree in the name, the size, the checksum, and whether a data descriptor follows the data. When one follows, the checksum before the data can also be 0, and each size there 0 or the ZIP64 marker. Neither description gives a second name (extra field 0x7075).

From its first byte to its last, the file consists of these parts, without a gap or an overlap:

- The entries, each with its data descriptor if it has one. The descriptor repeats the checksum and both sizes, with or without its signature, and with 4 or 8 bytes for each size.
- The list of entries. The signature of a ZIP64 locator does not stand 20 bytes before its end, because another program could follow it.
- The end records: the classic one, alone or after the ZIP64 record and its locator. They give the true offset, size, and count of the list, name one disk, and have no comment or other data. Beside ZIP64 records, a classic field can hold the ZIP64 marker instead.

Without these rules, another program could show other contents of the same file than Escher. The reader ignores extra fields other than the second name and the ZIP64 sizes, and details such as the time of an entry. The next save drops them.

The limit of 12 slots fits every document, because the window never has more slots than default colours (`MOST_DEFAULT_COLOURS` of `escher-scene`). A stored table needs no check, because it is only compared (PRJ-4).

PRJ-9. Before it allocates memory for an entry, the reader MUST check that its declared size fits in the file, because a size in the file can be a lie. It stores no list of the entries before step 5, which limits their number.

PRJ-10. The program MUST decode each picture through the checks of a picture that the artist opens (Section 14 of `docs/design/gui.md`), and MUST clean its name in the same way before showing it. The next save stores the name unchanged.

PRJ-11. The program MUST NOT write an entry to the disk or use a name in the file as a path, because such a name can lead outside the project.

The program then builds the domain and finds the colouring or the arrangement. It refuses the project in these cases:

- The look or the page is outside the ranges of the program.
- This version cannot draw the signature, or the shape cannot be built.
- The domain has no tiling with the stored marks.
- The id needs more than 12 colours or pictures.
- A picture is damaged.

A slot that the tiles need and the file lacks starts with its default colour. A view that the renderer refuses gives the home view instead, because the view is not the work of the artist.

## 8. Dependencies

| Crate | Licence | Purpose | Notes |
| --- | --- | --- | --- |
| `rawzip` | MIT | The archive | Below version 1.0 |
| `serde`, with `derive` | MIT or Apache-2.0 | The fields of the text part | Slint also brings it |
| `serde_json`, with `float_roundtrip` and `raw_value` | MIT or Apache-2.0 | JSON. With `raw_value`, any other value of `format` means a foreign file, also one that is no text | The build of Slint also brings it |
| `glam` | MIT or Apache-2.0 | The coordinates that `PicturePlacement` and `View` take | `escher-render` also uses it |

`deny.toml` allows these licences. No type of these crates appears in the public surface (DEP-3 of `docs/rust-coding-standards.md`).

## 9. Tests

| Layer | Oracle | What it catches |
| --- | --- | --- |
| Writing and reading | The contents before and after, for generated values and for every kind of tiles | A lost or rounded value, and a picture whose bytes changed |
| Files of each version, committed | The contents written by hand | A change of the format without a new version |
| Schema | Two written files that together use every field, generated projects, and the verdict of the reader on each limit, name, id, and wrong type | A schema that differs from the code, and a changed limit (PRJ-5) |
| Refused files | Files wrong in one way for the checks of PRJ-8, and in several for the order of steps 3 to 9 | A missing check, a message without its reason, and a wrong order |
| Random, cut, and moved bytes, and changed values in valid JSON | An error, or a project that is the same after another save | A panic, and a project that cannot be saved |
| Memory, measured by its allocations | A bound in proportion to the file, and the peak for few entries and for right sizes | An allocation from a false size, and a list of all entries |
| Found results | The fill before and after, with the stored id changed to another one, and with a table that no result has | A result taken by its id, and an untrusted table that is used |

## 10. Security Considerations

These risks remain:

- The text part takes memory in proportion to its length, for which the reader has no limit of its own.
- An ignored extra field can hold bytes that a recovery tool would find, and the reader does not check whether an entry is marked as a directory.
- Twelve pictures at the limit take 3 GiB of memory after decoding. A small file can cause this, because a picture itself is compressed.
- A project contains the original picture files with their metadata, such as the place where a photograph was taken, and anyone who gets the project can read it. The artist may not expect this, so `README.md` warns about it.

## 11. Unverified Statements

This is the list that PLAN-3 of `docs/design/poc-plan.md` requires.

| Label | How this crate relies on it | Relied on in |
| --- | --- | --- |
| `UNV-36` | `Project::new` replaces a found colouring with two colours by the parity colouring. If a domain had two such colourings, a project could open with the other one | 5.2 |

## 12. References

- [RFC2119] Bradner, S., "Key words for use in RFCs to Indicate Requirement Levels", BCP 14, RFC 2119, March 1997, <https://www.rfc-editor.org/info/rfc2119>.
- [RFC8174] Leiba, B., "Ambiguity of Uppercase vs Lowercase in RFC 2119 Key Words", BCP 14, RFC 8174, May 2017, <https://www.rfc-editor.org/info/rfc8174>.
- [RFC8259] Bray, T., "The JavaScript Object Notation (JSON) Data Interchange Format", STD 90, RFC 8259, December 2017, <https://www.rfc-editor.org/info/rfc8259>.
