# Scene Design

| Field | Value |
| --- | --- |
| Status | Living document |
| Date | 2026-12-27 |
| Applies to | `crates/escher-scene` |

## 1. Scope

This document specifies the crate `escher-scene`, which holds what every front end of Escher must decide in the same way: the default colours, colouring, and arrangement, the colouring or arrangement that a choice names, and the fill that draws it. Two copies of these rules would diverge, and one id would then give different pictures in two programs.

`docs/design/group.md` specifies the searches and the grammar of the ids, and `docs/design/render.md` the fills, the constructions, and the whole face. The options and diagnostics of the command line are in `docs/design/cli.md`.

## 2. Requirements Language

Best Current Practice (BCP) 14 defines the key words in this section.

The key words "MUST", "MUST NOT", "REQUIRED", "SHALL", "SHALL NOT", "SHOULD", "SHOULD NOT", "RECOMMENDED", "NOT RECOMMENDED", "MAY", and "OPTIONAL" in this document are to be interpreted as described in BCP 14 [RFC2119] [RFC8174] when, and only when, they appear in all capitals, as shown here.

The label SCN-13 is withdrawn and is not reused.

### 2.1. Terminology

This document uses the terms of Section 2.1 of `docs/design/architecture.md` and of `docs/design/render.md`, and adds these:

- front end: A program that lets a user choose colours, a colouring, or an arrangement, such as `escher`.
- valid colouring: A colouring in which no two tiles that share a side have the same colour (`DEC-65`, GRP-42 of `docs/design/group.md`). In this document, the valid colourings are those of `ColouringSet::ValidClasses`, one for each conjugacy class of subgroups (`DEC-37`, GRP-44).
- parity colouring: The valid colouring with 2 colours of a domain, `2a`, which some domains lack. A domain has at most one (`UNV-36`).
- all-reversing domain: A domain with at least one side, every side of which has the orientation `Orientation::Reversing`.
- valid arrangement: An arrangement with as many pictures as there are kinds of polygon, or one in which no edge of a picture meets an edge of the same picture, itself included, as `WholeFace::edges` reports it (`DEC-161`).
- upright pictures: One picture for each kind of polygon, turned by the rule of Section 5.44 of `docs/design/render.md` instead of an arrangement (`DEC-163`).
- upright turning: The pictures of an arrangement on the same polygons, but turned by the rule of upright pictures (`DEC-166`).
- turnings: The upright turning, and the valid arrangements that give the polygons the same colouring and differ only in how the pictures are turned or mirrored (Section 6.4).
- least index: The least index $L$ of an arrangement of a construction, which `WholeFace::index` gives: $2n$ for a regular construction with faces of $n$ sides, and with several face types the least common multiple of the $2 n_k$ over the orders $n_k$ of the corners with a face.

## 3. Public Surface

| Items | Responsibility |
| --- | --- |
| `parse_colour`, `colour_text`, `default_colours`, `MOST_DEFAULT_COLOURS` | Colours from text and back, the default colours of a tiling for which the user gave none, and how many default colours exist (Section 4) |
| `ColouringChoice`, `ChosenColouring`, `COLOURING_SET`, `colourings_with` | The choice of a colouring, by name or from a list, its resolution by a search, and its fill (Section 5) |
| `wythoff_fill` | The fill of a Wythoff construction, with one colour for each face type in the order of the corners |
| `whole_face`, `ArrangementChoice`, `picture_count`, `Pictures`, `Picture`, `arrangement_indices`, `arrangements_of_index`, `is_valid_arrangement`, `resolve_arrangement`, `whole_face_fill` | The choice of upright pictures or an arrangement, the pictures that it needs, the listing of arrangements, the resolution of an id, and the fill (Sections 6.1 and 6.2) |
| `PolygonTiling`, `PolygonArrangement` | The tilings by polygons that a domain offers, the upright pictures and the arrangements of each with their fills, and the number of pictures that a stored id needs (Section 6.3) |
| `PolygonColourings`, `PolygonColouring` | The colourings of the polygons with a number of pictures, and the turnings of each (Section 6.4) |
| `table_entries`, `find_by_table` | The coset table of a found colouring or arrangement as a list of numbers to store, and the search for the result that has a stored table (Section 5.2 of `docs/design/project.md`) |
| `Error`, `ErrorKind`, `Result` | The errors (Section 7) |

Every function that can search takes the `SearchBudget` from its caller, so the front end bounds the search, and a test can reach the limit with a small budget.

## 4. Colours

SCN-1. `parse_colour` MUST accept exactly `#` followed by three or six hexadecimal digits in either case, with no other character, not even a space, and MUST be the one parser of colour text in the workspace, because a second parser would be a second definition of what a colour string means (`DEC-29`). In `#rrggbb`, each pair of digits is one 8-bit sRGB channel. In `#rgb`, each digit stands for the channel whose two digits both equal it, so `#e9c` is `#ee99cc`. Every colour is opaque (`DEC-7`). `colour_text` writes a colour as `#rrggbb` in lower case, with each channel rounded to 8 bits.

The default colours are these 12 (`DEC-39`):

| Entry | Colour | Entry | Colour |
| --- | --- | --- | --- |
| 1 | `#e9c46a` | 7 | `#774296` |
| 2 | `#2a9d8f` | 8 | `#c29810` |
| 3 | `#913671` | 9 | `#077da0` |
| 4 | `#91ab3b` | 10 | `#fe9cb5` |
| 5 | `#3b70c2` | 11 | `#519a47` |
| 6 | `#ffa289` | 12 | `#4f51aa` |

Entries 1 and 2 are those of `DEC-7`. Entries 3 to 12 are proposed within `DEC-39` (point 27 of Section 11 of `docs/design/cli.md`).

SCN-2. `default_colours` MUST return the first $k$ entries of this table for $k$ colours, and MUST return `TooFewDefaultColours` for more than 12, because a table that cycles would give two cosets or pictures the same colour.

## 5. Colourings

### 5.1. Choice and Resolution

A `ColouringChoice` is `One`, `Parity`, or a `ColouringId`. `One` and the id `1a` name the colouring with one colour, which stays available on every domain as an exception to the valid colourings (`DEC-65`). `Parity` is the alias of the parity colouring.

SCN-3. The crate MUST look up every id other than `1a` in `COLOURING_SET`, which is `ColouringSet::ValidClasses`, and a front end MUST search the same set when it lists ids, because an id is a rank within one set, and another set can give the same id to another colouring (`DEC-37`, `DEC-71`).

SCN-4. The crate MUST keep choosing a colouring and resolving it as two calls: the first makes a `ChosenColouring`, whose number of colours is known, and the second, `resolve`, `resolved`, or `fill`, runs the search. With one call, a front end could report a wrong number of colours or an unreadable file only after the search, which can take seconds and can stop at a limit that says nothing about the input. The first call searches only for the default colouring of a domain that is not all-reversing, whose number of colours is not known otherwise.

SCN-5. `ChosenColouring::default_for` MUST choose `Parity` on an all-reversing domain with no search. On any other domain, it MUST search the colour count 2, MUST choose `Parity` when the list holds a colouring and `One` when the search is complete and the list is empty (`DEC-72`), and MUST return `ColouringSearchStopped` when the search is not complete, because one colour would then claim that the domain has no such colouring.

The value keeps the colouring that this search found, and the second call uses it without a search. `ChosenColouring::resolved` runs the search of `resolve` and returns the choice with its colouring kept, for a front end that builds many fills. The caller passes the same domain to every call. The crate does not check this, but `fill` returns `Library` when `CosetFill::new` refuses the colouring of another domain.

`colourings_with` lists the colourings with a given number of colours, for a front end that lets its user pick one. It runs one search of the set that SCN-6 gives for that number, so with one colour it lists `1a`. A search that stops at a limit is no error there, so the caller checks `is_complete()`. `From<Colouring>` makes a `ChosenColouring` that keeps the picked colouring, and no later call searches for it.

### 5.2. Resolution

SCN-6. Unless the value already holds its colouring, `resolve` MUST run one call of `colourings_of_index` on the side presentation of the domain, at the colour count of the choice, and no other search, because a search of another colour count costs time and can reach a limit first. It searches `COLOURING_SET`, and for `One` and `1a` `ColouringSet::All`, whose one colouring of the colour count 1 is `1a`. It MUST return `MissingColouring` only when the search is complete, and `ColouringSearchStopped` otherwise, because a stopped search does not show that an id does not exist (GRP-35 of `docs/design/group.md`).

`resolve` searches for `Parity` also on an all-reversing domain, because its caller needs the coset table, such as for `Masks`.

### 5.3. Fill

`fill` takes one paint for each colour, in the order of the colours, and returns `PaintCount` for another number before any search.

SCN-7. `fill` MUST return `Fill::One` for `One` and `1a` on every domain, and `Fill::Parity` for `Parity` on an all-reversing domain, both only when every paint is solid, because these fills need no search and take no image (`DEC-91`). In every other case, it MUST return the coset fill of the colouring that `resolve` finds. With solid paints, the coset fill of `1a` MUST give the bytes of `Fill::One`, and that of `2a` the bytes of `Fill::Parity`, so that an image in one colour changes no tile of another colour. That `Fill::Parity` colours by the cosets of the orientation-preserving subgroup is `UNV-18`.

## 6. Pictures on Polygons

`whole_face` builds the Wythoff construction of the marks and its whole face, which the functions of Sections 6.1 and 6.2 take. `escher-render` alone decides which domains and marks it accepts.

### 6.1. Index and Pictures

The number of an arrangement id is the index of the arrangement, so it tells without a search how many pictures the id needs:

| Construction | Index | Pictures | Index limit |
| --- | --- | --- | --- |
| Regular, with faces of $n$ sides | $2nm$ | $m \ge 1$ | 64, `IndexLimit::MAX` (`DEC-139`) |
| Several face types, with corners of order $n_k$ | $t$, a multiple of the least index $L$ | $t / (2 n_k)$ for each type | 84, `ColouringId::MAX_ARRANGEMENT_INDEX` (GRP-47 of `docs/design/group.md`) |

An id whose number is not a multiple of the least index names no arrangement (`UNV-50`, `UNV-51`). It counts as an id with the least index, for its pictures and for its search, so that an error can say how many arrangements exist with that number of pictures.

The limits allow at most $\lfloor 32/n \rfloor$ pictures on a regular construction, so no arrangement when $n > 32$, and at most 63 with several face types.

An `ArrangementChoice` is `Upright`, `Id`, or `UprightIn`, and the last two hold a `ColouringId`. It has `From<ColouringId>`, which gives `Id`, and `Display` writes `upright`, the id, or `upright:` and the id. `Upright` needs one picture for each face type, whatever the number of sides. `UprightIn`, the upright turning of an arrangement, needs the pictures of its id.

`picture_count` gives the number of pictures of a choice, for an id also when the least index is above 84, so that a front end can say how many paints it needs. On a regular construction, it refuses an id from 65 to 84 with the kind `Library` and the error of `IndexLimit::new`, because `ColouringId::parse_arrangement` accepts numbers up to 84 for every construction.

SCN-8. `Pictures::list` MUST return the pictures by corner and then by letter, which is the order of the paints of `whole_face_fill`, and MUST name them with one letter from A, with the position of the corner before the letter when there are several face types, such as `1B`. The listing, the masks, and the paints then agree on which picture a name means. One letter is enough, because an index of at most 84 gives at most 21 pictures at one corner. `Pictures::upright` gives the pictures of `Upright`, with the names of the same rule, and `Pictures::of_choice` those of any choice, with the errors of `picture_count`.

### 6.2. Listing and Resolution

SCN-9. `arrangement_indices` MUST return the least index first, whatever the largest number of pictures $N$ that the caller gives, and then each further multiple of it that is within the index limit and needs at most $N$ pictures in all (`DEC-126`, `DEC-143`). Without the least index, a front end would show nothing for a tiling that needs more than $N$ pictures. The least index can itself be above the index limit, and `arrangements_of_index` then returns an error.

`Pictures::of_index` and `arrangements_of_index` return `InvalidArrangementIndex` for an index that is 0, is not a multiple of the least index, or is above 84, because no arrangement can have it. For 0 and for a multiple above 84, the error of `arrangements_of_index` has the error of `escher-group` as its source. On a regular construction, a multiple from 65 to 84 is valid for `Pictures::of_index`, and `arrangements_of_index` refuses it with the kind `Library` and the error of `IndexLimit::new`.

`arrangements_of_index` runs one call of `free_classes_of_index` with the presentation and the stabilizer words of the whole face. A search that stops at a limit is no error there, so its caller checks `is_complete()`. It returns every arrangement, valid or not, and `is_valid_arrangement` tells which ones a front end may list. It takes the edges that `WholeFace::edges` gave, so a front end that also prints them computes them once.

SCN-15. A front end MUST list the valid arrangements only, with the ids that the unfiltered search gives, and MUST still accept the id of any other arrangement, because an id must keep its meaning in commands and in projects. The listed ids therefore have gaps.

SCN-10. `resolve_arrangement` MUST find an id through one call of `arrangements_of_index` and no other search, because the ids that a front end lists come from that function. It MUST return `MissingArrangement` only when the search is complete, and `ArrangementSearchStopped` otherwise, for the reason of SCN-6.

`whole_face_fill` resolves an id and builds the fill. For `UprightIn` it resolves the id in the same way and calls `WholeFaceFill::upright_in`. For `Upright` it calls `WholeFaceFill::upright` and runs no search. Like `fill`, it returns `PaintCount` for a wrong number of paints before any search. `wythoff_fill`, which needs no search, returns the same kind.

### 6.3. Tilings by Polygons

`PolygonTiling::all` lists the tilings by polygons of a domain, which are the constructions that `whole_face` accepts, in the order of the marks `010`, `100`, `001`, `011`, `101`, `110`, and `111`. The regular tilings therefore come first: the domain of a signature `*pq2` with $p \ge q \ge 3$ has $\{p, q\}$ with the marks `010` and, when $p > q$, the dual $\{q, p\}$ with `100`. All other tilings have two or three kinds of polygon.

The list leaves out marks that an exchange of two corners of equal order turns into earlier ones, because the crate assumes that both give the same tiling, which is not proved (`UNV-60`).

Every domain but a triangle of mirrors gives an empty list, because `escher-render` refuses it with `InvalidOption`.

`kinds` gives the face types in the order of the corners. A front end draws them in plain colours with `wythoff_fill`, which needs no search. `has_several_kinds` is false for a regular tiling.

`marks` tells the tilings of one domain apart. `stands_for` tells whether a tiling has the given marks, or is the one that the list holds in place of them because of an exchange of corners. When the domain changes, a front end uses it to find the tiling that continues the present choice.

Every tiling in the list takes upright pictures, which are the default for pictures on polygons. `upright_pictures` gives their list and `upright_fill` their fill, without a search.

For a front end that lets its user pick an arrangement, these functions list the choices, take one, and find a stored one again:

- `picture_counts` gives the numbers of pictures that a user can choose, in increasing order and without a search. The first is the number of kinds, that of the upright pictures. The others are those of the indices of SCN-9 that are within the index limit and need at most 12 pictures (`MOST_DEFAULT_COLOURS`), because no default colours exist for more. The number of kinds stays in the list when no such index gives it. A number other than the first can have no valid arrangement.
- `colourings` runs at most one search for the valid arrangements with one of these numbers (Section 6.4), and returns `InvalidPictureCount` for any other number.
- `arrangements` runs one search for all arrangements with a number of pictures, valid or not, so that a stored one is found. It returns `InvalidPictureCount` when no index within the limits gives the number, also when that is the number of kinds.
- `colourings_among` groups the result of `arrangements` as `colourings` does, without a search, so that one search gives the list and finds a stored arrangement that is not valid.
- In `colourings` and `arrangements`, a search that stops at a limit is no error, as for `arrangements_of_index`.
- `arrangement` makes a `PolygonArrangement` from a listed arrangement. It returns the kind `Library` when the whole face refuses an arrangement of another tiling.
- `pictures_with` gives the number of pictures that a stored id needs, without a search, so that `arrangements` can list the candidates for `find_by_table`. It returns `TooFewDefaultColours` for more than 12 pictures, and otherwise the errors of `picture_count` (Section 6.1).

`PolygonArrangement` keeps the arrangement that the search found, so `fill` and `upright_fill`, which gives the upright turning, run no search, and a front end can build a new fill after each change of a picture. Both return `PaintCount` for a wrong number of paints. `has_mirrored_neighbour` and `is_valid` tell what `WholeFace::edges` reports.

### 6.4. Colourings of the Polygons

`PolygonTiling::colourings` groups the valid arrangements with a given number of pictures by the colouring that they give the polygons (`DEC-164`). `PolygonColourings::list` holds one `PolygonColouring` for each, in the order of their lowest ids, and `is_complete` tells whether the search was complete. `turnings` lists the arrangements of one colouring by id. The first of them, with the lowest id, also gives the upright turning, which a front end lists before them and takes as the default (`DEC-166`). The others give an equal colouring, so one upright turning is enough.

With as many pictures as kinds, all arrangements are valid and give each kind one colour, so the list holds at most one colouring. It looks like the upright pictures, so a front end shows both as one entry, with the upright pictures as its first turning. When no index within the limits gives the number of kinds, `colourings` returns an empty, complete list without a search.

SCN-14. `colourings` MUST put two arrangements into one `PolygonColouring` exactly when their least tables are equal, because plain previews of equal colourings would look the same. The least table of an arrangement comes from these steps:

1. Give each coset the list of its pictures, one for each face type.
2. Start with the classes of cosets with equal lists, and split them until, for every column of the coset table, the cosets of one class lead into one class.
3. From each class as the start, number the classes breadth first, with the columns in order, and number the pictures of each kind in the order in which they appear. Write down the row and the pictures of each class.
4. Keep the least of these tables in lexicographic order.

That equal least tables mean equal colourings, up to a symmetry of the group and a renaming of the pictures, is `UNV-71`. The rule ignores the further symmetry of a tiling with corners of equal order, so two mirror-image colourings can remain as two entries.

## 7. Errors

`Error` has the shape of ERR-1 of `docs/rust-coding-standards.md`. `ErrorKind` carries the values involved, such as the choice and the number of colourings that exist.

SCN-11. The crate MUST NOT name a command-line flag or a control of a window in an error, because each front end tells its user where to correct the input in its own terms. The error of `parse_colour` also does not hold the text that it refused, which is untrusted.

SCN-12. Except for the refusals for which Section 6.3 gives an empty list, the crate MUST return every error of another crate as the `source()` of its own error, of the kind `Library` or, where Section 6.2 states it, `InvalidArrangementIndex`, and MUST give it back unchanged through `Error::into_source`, because a front end that prints the chain of sources can then report the cause without a line for this crate. CLI-79 of `docs/design/cli.md` states how `escher` does so.

## 8. Dependencies

The crate depends on `escher-domain`, `escher-group`, and `escher-render`, and on no external crate. `escher-signature` is a dev-dependency only, because the crate takes a built domain and never a signature. The crate starts no threads and opens no files. Only its example `app_icon`, which draws the icon of Escher, writes files.

## 9. Tests

Unit tests cover a complete search that finds no arrangement for an id, with a search made to find none.

| Layer | Oracle | What it catches |
| --- | --- | --- |
| Tests of colours, choices, ids, and errors | Values written by hand for small signatures | A wrong default, set, index, picture name, count, or text |
| Tests of the tilings by polygons | Tilings, numbers of pictures, and ids written by hand, the marks that `whole_face` accepts, the lists of `arrangements_of_index`, and the fill of `whole_face_fill` for the same id | A tiling offered wrongly or not found for its marks, a list for another number of pictures, and a fill of another arrangement |
| Tests of the colourings of the polygons | A direct comparison of the pictures on a patch of polygons, under every symmetry that moves the patch onto the reference polygons and every renaming | Two entries for one colouring, one entry for two, and an arrangement that is not valid |
| Tests of the stored tables | Each result of a search, found again among all results of that search, and tables that no result has | Two results with one table, and a result for a wrong table |
| Tests with a small budget | The kind of the error, or success where no search is needed | A needless or second search, and a stopped search reported as a missing id or arrangement |
| Comparison of pixels | The rendering of `Fill::One` against that of the coset fill of `1a` | A breach of SCN-7 for one colour |
| Snapshots of `escher-cli` | Section 8.1 of `docs/design/cli.md` | A changed default, id, or text that a user sees |

## 10. Unverified Statements

This is the list that PLAN-3 of `docs/design/poc-plan.md` requires. The crate relies on other statements only through the crates that it calls, whose design documents list them.

| Label | How this crate relies on it | Relied on in |
| --- | --- | --- |
| `UNV-18` | `Fill::Parity` stands for the coset fill of `2a` on an all-reversing domain | 5.3 |
| `UNV-36` | `Parity` takes the first valid colouring with 2 colours as the only one | 5.1, 5.2 |
| `UNV-43` | The number of pictures of a regular construction follows from the index, so the ids and the lists have the numbers of pictures that they claim | 6.1, 6.3 |
| `UNV-50` | As for `UNV-43`, for each of several face types | 6.1, 6.3 |
| `UNV-51` | An id whose number is not a multiple of $2n$ names no arrangement | 6.1 |
| `UNV-60` | Of the marks that differ only by an exchange of corners of equal order, the first stands for the others, in the list and in `stands_for`. If the statement is wrong, a tiling is missing from the list, and a front end can continue a choice with another tiling after a change of domain. No image is wrong | 6.3 |
| `UNV-71` | Arrangements with equal least tables are the turnings of one colouring | 6.4 |

## 11. Security Considerations

The text of a colour, and the counts, ids, and indices that a caller passes, are untrusted. The crate refuses more default colours than its table holds (SCN-2), a colour count or an index above the limits of Section 7.12 of `docs/design/group.md`, and a wrong number of paints. `parse_colour` refuses a text with more than 6 bytes after the `#` before it reads the digits. The caller chooses the `SearchBudget`, whose maximum that section also gives, so a caller with a deadline passes a small one.

## 12. References

- [RFC2119] Bradner, S., "Key words for use in RFCs to Indicate Requirement Levels", BCP 14, RFC 2119, March 1997, <https://www.rfc-editor.org/info/rfc2119>.
- [RFC8174] Leiba, B., "Ambiguity of Uppercase vs Lowercase in RFC 2119 Key Words", BCP 14, RFC 8174, May 2017, <https://www.rfc-editor.org/info/rfc8174>.
