# Command-Line Interface Design

| Field | Value |
| --- | --- |
| Status | Living document |
| Date | 2026-12-22 |
| Applies to | `crates/escher-cli`: the library target, the binary `escher`, and its tests |

## 1. Scope

This document specifies the package `escher-cli`: its public surface, the commands `info`, `render`, and `render-masks` with their options, the information text, the diagnostics, and the exit statuses.

The design documents of the other crates specify the grammar of a signature, the domains and their parameters, the presentations and searches, and the rendering, each with the `Display` text of its errors. `docs/design/architecture.md` holds the decisions with the label `DEC`. The external tools with which a user paints over a mask are outside this design (`DEC-66`).

## 2. Requirements Language

Best Current Practice (BCP) 14 defines the key words in this section.

The key words "MUST", "MUST NOT", "REQUIRED", "SHALL", "SHALL NOT", "SHOULD", "SHOULD NOT", "RECOMMENDED", "NOT RECOMMENDED", "MAY", and "OPTIONAL" in this document are to be interpreted as described in BCP 14 [RFC2119] [RFC8174] when, and only when, they appear in all capitals, as shown here.

The labels CLI-13, CLI-27, CLI-30, CLI-33, CLI-36, and CLI-64 are withdrawn and are not reused.

### 2.1. Terminology

This document uses the terms of Section 2.2 of `docs/writing-documentation.md`, of Section 2.1 of `docs/design/architecture.md`, and of the design documents of the other crates. It adds these terms:

- ON: The reference `docs/research/orbifold-notation.md`, cited as `ON` and a section number, such as ON 7.3.
- information text: The text that `escher info` writes to standard output for a valid signature (Section 5).
- domain: The `FundamentalDomain` that `escher-domain` builds for a signature.
- setting: One value of the option `--set`, a parameter name and a number joined by `=`.
- colouring: A subgroup of finite index $k$ of the side presentation of the domain with its coset table, whose $k$ cosets give the $k$ colours of the tiles.
- valid colouring: A colouring in which no two tiles that share a side have the same colour (`DEC-65`, GRP-42 of `docs/design/group.md`). In this document, the valid colourings are those of `ColouringSet::ValidClasses`, one for each conjugacy class of subgroups (`DEC-37`, GRP-44).
- colour count: The number $k$ of colours of a colouring.
- colouring id: The colour count in decimal followed by lower-case letters, such as `3a` (GRP-37 of `docs/design/group.md`).
- colour limit: The largest colour count $N$ that `info` searches, set by `--max-colours`.
- search limit: The step budget or the limit on the stored colourings of a search of `escher-group` (GRP-35 and GRP-36 of `docs/design/group.md`).
- parity colouring: The valid colouring with 2 colours of the domain, `2a`, which some domains lack. A domain has at most one (`UNV-36`).
- all-reversing domain: A domain with at least one side, every side of which has the orientation `Orientation::Reversing`.
- coset limit: `CosetLimit::DEFAULT` of `escher-group`, written $L$.
- order line: A line of the information text that reports the number of cosets of the trivial subgroup of a presentation (Section 5.7).
- colour item: One of the items of `--colours` that the commas separate, a colour or an image item.
- image item: A colour item of the form `image:FILE`, which names a PNG file as an image fill.
- regular construction: A Wythoff construction whose faces are the polygons of a regular tiling, `010` or `100` on `*pq2` with $p \ge q \ge 3$ (Section 5.29 of `docs/design/render.md`).
- construction with several face types: A Wythoff construction with two or three face types (Section 5.35 of `docs/design/render.md`).
- arrangement: A subgroup that puts a picture on every face of a construction, turned or mirrored (Sections 5.30 and 5.35 of `docs/design/render.md`).
- picture: One orbit of the faces of one type under an arrangement, which shows one image that the user paints. The pictures of a regular construction are named A, B, C, and so on.
- picture name: With several face types, the position of the corner of the type, 0, 1, or 2, followed by the letter of the picture within its type, such as `1B` (Section 5.36 of `docs/design/render.md`).
- arrangement id: The name of an arrangement, in the form of a colouring id, such as `12a`, whose number is the index of the arrangement.
- least index: The least index $L$ of an arrangement of a construction with several face types, the least common multiple of the $2 n_k$ over the orders $n_k$ of the corners with a face, which `WholeFace::index` gives.
- diagnostic: The text that `escher` writes to standard error when it fails (Section 6).
- signature error: An error of `escher-signature`, including a bad orbifold.
- usage error: An error that `clap` reports for the command line itself.

## 3. Package Structure

### 3.1. Public Surface

The package has a library target and the binary `escher`. The library target lets a test run every command in the test process with in-memory streams. This listing shows its public items, with bodies omitted:

```rust
#[must_use]
pub fn run<I, T>(
    args: I,
    stdout: &mut impl std::io::Write,
    stderr: &mut impl std::io::Write,
) -> Status
where
    I: IntoIterator<Item = T>,
    T: Into<std::ffi::OsString>;

#[non_exhaustive]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Status {
    Success,
    Failure,
    Usage,
}

impl From<Status> for std::process::ExitCode {}
```

CLI-1. The library target MUST expose `run` and `Status` and no other public item, because every further item becomes an interface that later crates can depend on, while the command line is the only interface that this crate promises.

### 3.2. The `run` Function

`args` holds the program name first. `run` is a thin generic wrapper around a private non-generic function (rule API-13 of `docs/rust-coding-standards.md`).

CLI-2. `run` MUST write only to the two streams it is given, to the output file of `render`, and to the files of `render-masks`, and MUST NOT panic on any input or any output error, or else a test cannot observe all output, and one malformed argument or closed pipe aborts the program.

`info` returns its errors as a list and `render` returns at most one. `run` writes the diagnostic of each error in order and returns `Failure` when there is at least one, so `info --check --presentation` can report the diagnostics of Sections 6.9 and 6.7. No `anyhow::Error` appears in a public signature (rule ERR-2 of `docs/rust-coding-standards.md`).

Every write to `stdout` goes through one private helper, which writes the whole text and then flushes, so that a write error that buffering delays still reaches the status. The helper wraps the `std::io::Error` in a private error type, by which the diagnostic code tells a broken pipe on standard output from one on the output file (Section 6.6).

### 3.3. Status

| `Status` | Exit status |
| --- | --- |
| `Success` | 0 |
| `Failure` | 1 |
| `Usage` | 2 |

Section 7 states when `run` returns each value.

### 3.4. Binary

CLI-3. `main.rs` MUST hold only the call of `run` with the locked standard streams and the conversion of its status, because code in the binary runs only in a test that starts a process, and this crate has one such test.

### 3.5. Private Modules

| Module | Contents |
| --- | --- |
| `args` | The `clap` types and the value parsers other than that of colours |
| `info` | The information text |
| `render` | The steps of Section 4.5, the parser of colours, the image items, the default colours, the statistics lines, and the resolution of a colouring and of an arrangement, which `info` and `masks` share |
| `masks` | The steps of Section 4.8 and the names of the mask files |
| `diagnostic` | The diagnostics |

## 4. Command Line

### 4.1. Synopsis

```text
escher info [--check] [--presentation] [--colourings] [--max-colours <N>] [--wythoff <MARKS>] <SIGNATURE>
escher render [OPTIONS] --output <FILE> <SIGNATURE>
escher render-masks [OPTIONS] --output <FILE> <SIGNATURE>
escher --help
escher --version
```

The short forms are `-h` for `--help`, `-V` for `--version`, and `-o` for `--output`. No other option has one.

### 4.2. Parser Settings

`clap` parses the command line with its derive API. `run` calls `try_parse_from`, so `clap` never exits the process. These settings differ from the defaults of `clap`:

| Setting | Value | Reason |
| --- | --- | --- |
| `bin_name` | `escher` | The usage line names the binary, whatever the program name in `args` is |
| `version` | The package version | Enables `--version` and `-V` |
| `arg_required_else_help` | `true` | `escher` with no argument is a usage error that prints the help |
| `disable_help_subcommand` | `true` | Help has one form, the option `--help` |
| Cargo feature `color` | Off | The output is plain text |

The command name stays the package name, `escher-cli`, so that `--version` prints it.

The help constants in `args` and the snapshots of the help hold the help text. The help of `SIGNATURE` says to put a signature that contains `*`, `(`, or `)` in single quotes in a POSIX shell, and the help of `--colours` says the same of its colours, because `#` starts a comment.

`--set` and `--centre` also have a long help, which `--help` prints and `-h` does not. The long help of `--set` lists each shape parameter with the signatures that take it. The owner asked that the help document clearly how `--centre` names a corner (`DEC-131`), so its long help states:

- The corners are numbered from 0 in the order of the line `Corner angles in degrees` of `escher info`, with that line of `*732` and the order of each of its corners.
- Two commands with `--wythoff 010` show a heptagon and a vertex of $\{7, 3\}$ at the centre.
- The number names a corner and not its order, a domain can have more corners than its signature has orders, and a number without a corner is refused.
- Only the view moves.

The arguments that `render` and `render-masks` share come from one flattened struct, so explicit display orders keep the options of the fill together and those of the view and the ball last.

CLI-4. `escher --version` and `escher -V` MUST write the package name, one space, the package version, and a newline to standard output, such as `escher-cli 0.1.0`, and return `Success`, because a script may read it.

### 4.3. The `info` Command

`info` takes the signature and the options of Section 4.1, in any order. An argument that is not valid UTF-8 and a repeated option are usage errors. An argument that starts with `-` is read as an option, and no signature starts with `-`.

| Option | Effect |
| --- | --- |
| `--check` | Runs `verify()` on the domain and adds the verification lines (Section 5.6) |
| `--presentation` | Adds the presentation lines (Section 5.7) |
| `--colourings` | Names each colouring that the colouring lines count (Section 5.8) |
| `--max-colours <N>` | The colour limit, a decimal integer from 1 to `IndexLimit::MAX`, which is 64, with the default 12. With `--wythoff`, it also bounds the number of pictures that the arrangement lines list (Section 5.10, `DEC-126`) |
| `--wythoff <MARKS>` | Adds the arrangement lines (Section 5.10), with the value and the parser of `--wythoff` of `render` (Section 4.6), and changes no other line (`DEC-119`) |

A private parser reads `--max-colours` as ASCII decimal digits only and passes the number to `IndexLimit::new`, so `escher-group` alone checks the range. Every other value, such as `0`, `65`, `+5`, or ` 5`, is a usage error with the message `expected a decimal integer from 1 to 64`, whose upper end comes from `IndexLimit::MAX`.

CLI-5. `info`, `render`, and `render-masks` MUST pass their argument unchanged to the `FromStr` implementation of `Signature`, and MUST NOT trim, normalize, or check it first, because a second reading of the grammar can diverge from that of `escher-signature`, and the byte spans of an error then no longer match the argument.

`info` takes no setting. It builds the domain with `FundamentalDomain::build`, so it describes the default shape. On a signature error, it writes the diagnostic of Section 6 and nothing to standard output.

### 4.5. The `render` Command

`render` takes the signature, the required option `--output`, and the options of Section 4.6. An argument that is not valid UTF-8 is a usage error, except the value of `--output`, which is any path. An option given more than once is a usage error, except `--set`.

Several Euclidean signatures share a picture, because their tiles and borders coincide (`DEC-55`, Section 5.14 of `docs/design/render.md`). With `--colouring one`, `**`, `xx`, `*x`, `22*`, `22x`, and `2*22` give the image of `*2222`, `4*2` that of `442`, and `3*3` that of `632`. A user tells them apart with a colouring id.

`render` runs these steps in this order. It stops at the first step that fails and writes the diagnostic of Section 6.8, or at step 1 that of Section 6.1:

1. Parse the signature (CLI-5).
2. Read the border colour and then the background colour.
3. Put the settings into a `ShapeParameters` in the order given, and stop at the first setting whose name an earlier setting gave. Build the domain with `FundamentalDomain::build_with` (CLI-29).
4. Choose the colouring, the value of `--colouring` or the default of CLI-34, and read the fill colours for it, or take the default colours (CLI-44). Reading them includes opening and decoding the file of each image item (CLI-60). With `--wythoff`, do the following instead, in this order:
   1. Refuse `--colouring` (CLI-62).
   2. Build the construction with `Wythoff::new`.
   3. Without `--arrangement`, read one colour for each face type (CLI-63).
   4. With `--arrangement`, build `WholeFace::new`, refuse an id from 65 to 84 on a regular construction (CLI-75), and read one colour item for each picture of the id (CLI-67).
5. Check the render options: build them with a placeholder fill of one colour, build a renderer from the domain and these options, and drop both. `escher-render` checks every value for every geometry, and the renderer checks the position of `--centre` (CLI-72).
6. Build the fill, and build the render options again with it:
   - `Fill::One` or `Fill::Parity` where CLI-48 states them.
   - Otherwise the coset fill of the colouring that CLI-43 or CLI-61 resolves, with `Paint::Solid` for a colour and `Paint::Image` for an image item.
   - With `--wythoff`, the Wythoff fill, or with `--arrangement` the whole-face fill of the arrangement that CLI-66 or CLI-75 resolves.
7. Build a thread pool with the number of threads of `--threads`.
8. Build the renderer, render the image on the thread pool in bands of one row, and merge the statistics of the bands.
9. Encode the image as PNG.
10. Write the PNG bytes to the output file (Section 4.7).
11. With `--stats`, write the statistics lines (Section 4.7).

`--arrangement` without `--wythoff` is refused at the start of step 4 (CLI-65).

Steps 4 and 5 come before the search of step 6, because an input error is certain, while a search can take seconds and can stop at a limit that says nothing about the input. The one exception is the default colouring of a domain that is not all-reversing, whose number of colours is known only after the search of CLI-34.

CLI-35. When the colouring is `parity` and the domain has no valid colouring with 2 colours, `render` MUST stop at step 6 with the diagnostic of Section 6.8 and write no file, because an image in one colour would hide that the requested colouring was not drawn (`DEC-32`).

To resolve a colouring id with the colour count $k$, step 6 calls `colourings_of_index` of `escher-group` on `side_presentation()` of the domain with `ColouringSet::ValidClasses`, $k$ as its `IndexLimit`, and `SearchBudget::DEFAULT`, and then `find` with the id (`DEC-44`). A private function takes the budget as a parameter, so a unit test can reach the stop at a limit with a small one. When `find` returns none, the diagnostic says that the colouring does not exist if `is_complete()` is true, and that the search stopped at a limit otherwise.

CLI-43. `render` MUST resolve a colouring id other than `1a`, and `parity` on a domain that is not all-reversing, through the side presentation of the domain that it renders and `colourings_of_index` of its colour count with `ColouringSet::ValidClasses`. It MUST run no search of another colour count, MUST stop at step 6 with a diagnostic and write no file when the colouring does not exist or the search reaches a search limit, and MUST NOT claim that an id does not exist when the search stopped at a limit. A search of other colour counts costs time and can reach a limit first, only a finished search shows that an id does not exist, and `info` lists the ids of that set (`DEC-37`, `DEC-71`).

CLI-21. `render` MUST NOT create, truncate, or otherwise change the output file before rendering and encoding have succeeded, because a failed `render` then leaves an existing file as it was and creates no empty file.

CLI-22. `render` MUST build its own thread pool for each call, with exactly the number of threads of step 7, and MUST NOT use the global pool of `rayon`, because the global pool is configured once for the whole process and takes its size from the environment.

CLI-23. The bytes of the output file MUST NOT depend on the number of threads, because a user who changes `--threads` for speed expects the same image. Section 3.2 of `docs/design/render.md` states that a band renders the same bytes as the same rows of the whole image.

CLI-29. `render` MUST pass every setting to `escher-domain` through `FundamentalDomain::build_with`, and MUST let only `build_with` decide whether the settings are accepted, because a second check could differ from it. Only after `build_with` returns `UnknownParameter` or `ParameterOutOfRange` does `render` read `parameters` and `ParameterSpec`, to find the setting that the diagnostic names.

The setting that the diagnostic names is the first whose name is not a parameter of the signature, and only when every name is one, the first whose value is outside its range.

### 4.6. Option Values

`clap` checks only the syntax of an option value, and a malformed value is a usage error. A value outside a limit gives `Failure`. This table gives the syntax and the default of each option of `render`:

| Option | Value | Default |
| --- | --- | --- |
| `-o`, `--output <FILE>` | Any path | None. The option is required (`DEC-7`) |
| `--size <WIDTHxHEIGHT>` | Two decimal integers of digits only, each a `u32`, joined by a lower-case `x` | `512x512` |
| `--colouring <COLOURING>` | `one`, `parity`, or a colouring id (CLI-42) | CLI-34 |
| `--colours <COLOURS>` | Colour items separated by commas, as many as the colouring needs (`DEC-29`, `DEC-91`). CLI-63 and CLI-67 state the items with `--wythoff` | The first default colours, as many as are needed (CLI-44) |
| `--wythoff <MARKS>` | Three characters, each `0` or `1` (CLI-62) | None. `render` draws the tiles of the domain |
| `--arrangement <ID>` | An arrangement id, only with `--wythoff` (CLI-65) | None |
| `--border-width <WIDTH>` | A number that `f64` parses, in the unit of `--border-unit`. The value `0` draws no border | `1` with `pixels` and `0.05` with `intrinsic` (`DEC-7`, `DEC-79`) |
| `--border-unit <UNIT>` | `pixels` or `intrinsic` | `pixels` |
| `--border-colour <COLOUR>` | One colour | `#000000` (`DEC-7`) |
| `--samples <N>` | A `u32`. The grid of samples in each pixel is N by N | `4` (`DEC-7`) |
| `--max-folds <N>` | A `u32` | `1500` (`DEC-7`) |
| `--background <COLOUR>` | One colour | `#ffffff` (`DEC-7`) |
| `--threads <N>` | A decimal integer from 1 to 256 | `std::thread::available_parallelism`, or 1 when it returns an error, and at most 256 |
| `--stats` | None, a flag | Off |
| `--set <NAME=VALUE>` | A name that is not empty, the first `=`, and a number that `f64` parses. The option may be given more than once | None. Each shape parameter has the default that `escher info` lists |
| `--rotation <YAW,PITCH,ROLL>` | Three numbers in degrees | `0,0,0` (`DEC-16`) |
| `--light <X,Y,Z>` | Three numbers | `-1,1,2` (`DEC-16`) |
| `--shading <SHADING>` | `phong` or `none` | `phong` (`DEC-16`) |
| `--model <MODEL>` | `disk`, `half-plane`, `band`, or `klein` | `disk` |
| `--centre <N>` | A `u32`, the position of a corner of the domain, counted from 0 (CLI-72) | None. The picture is centred on the domain |

The private parsers return these messages, which `clap` puts into its usage error:

| Option | Message |
| --- | --- |
| `--size` | `expected two decimal integers joined by x, such as 512x512` |
| `--set` | `expected a parameter name and a number joined by =, such as aspect=1.5` |
| `--rotation`, `--light` | `expected three numbers separated by commas, such as 20,35,0` |
| `--colouring` | `expected one, parity, or a colouring id such as 4a` |
| `--wythoff` | `expected three digits 0 or 1, such as 010` |
| `--arrangement` | `expected an arrangement id such as 12a` |

No parser trims a value. A NaN or infinite number reads as a number, and `escher-domain` or `escher-render` rejects it.

CLI-24. `render` MUST pass the size, the sample grid, the border width with its unit, the fold cap, the light direction, the angles of the rotation after their conversion to radians, the hyperbolic model, and the position of `--centre` to `escher-render` unchanged, and MUST NOT check them against a limit itself, because a second check can differ from the limits of Section 4.1 of `docs/design/render.md`.

The limit of 256 threads is this crate's own, because the thread pool belongs to it.

**The view of the ball.** The yaw turns the front of the ball to the right, the pitch turns it up, and the roll turns the image counterclockwise, in this order. The light direction points from the ball to the light, with X to the right, Y up, and Z toward the viewer, and its length is ignored. `none` gives `Shading::Flat`. On a hyperbolic or Euclidean signature, `escher-render` checks these three options and they have no effect.

CLI-31. `--rotation` and `--light` MUST accept a value that starts with `-`, through the `clap` setting `allow_hyphen_values`, because many rotations and the default light direction start with a negative number, which `clap` otherwise rejects as an unknown argument. The cost is that an option name directly after either option is read as its value.

**The model and the border unit.**

CLI-55. `render` MUST accept as the value of `--model` exactly `disk`, `half-plane`, `band`, and `klein`, and MUST pass the variant of the same name of `HyperbolicModel` to `escher-render` for every signature without a check of the geometry, because `escher-render` alone decides which domains read the model (RND-23 and RND-52 of `docs/design/render.md`). On a Euclidean or spherical signature the option has no effect and gives no diagnostic (`DEC-77`).

CLI-56. `render` MUST accept as the value of `--border-unit` exactly `pixels` and `intrinsic`, MUST take the width 1 with `pixels` and 0.05 with `intrinsic` when `--border-width` is absent, and MUST pass the variant of the same name of `BorderUnit` to `escher-render` for every signature, because a width of 1 in the intrinsic unit can cover whole tiles (`DEC-79`).

With `intrinsic`, the width is the full width of the band around each wall in the metric of the geometry (Section 5.17 of `docs/design/render.md`). Both units have the same limits (`DEC-78`).

**The centre.** `--centre` puts a corner of the domain at the centre of the picture and changes only the view (`DEC-130`, `DEC-136`). The value names a corner by its position and not by its order, because two corners can have the same order (`DEC-131`). The positions follow `vertices()` of the domain, which is the order of the line `Corner angles in degrees` of `info`, and a flat angle of 180 degrees counts. So on `*732`, 0 is the corner of order 7, 1 that of order 3, and 2 that of order 2. The domain of `1` has no corner, and every position is refused (`DEC-134`).

With `--model`, the corner shows where the model shows the centre of the disk. With `--rotation`, the centring comes first.

CLI-72. `render` MUST pass the value of `--centre` unchanged to `escher-render`, MUST NOT compare it with the corners of the domain itself, and MUST build a renderer at step 5, so that `escher-render` refuses a position that the domain does not have before the searches of step 6, because a second check could differ from RND-80 of `docs/design/render.md`, and a certain input error never waits for a search.

CLI-73. `render-masks` and `info` MUST NOT accept `--centre`, because the face masks do not follow it (`DEC-132`), a polygon mask has no view, and `info` draws nothing.

**Colours.** A colour is `#` followed by exactly three or exactly six hexadecimal digits in either case. In `#rrggbb`, each pair is one 8-bit sRGB channel. In `#rgb`, each digit stands for the channel whose two digits both equal it, so `#e9c` is `#ee99cc`. Every colour is opaque (`DEC-7`).

Step 4 splits the value of `--colours` at each comma. It first compares the number of items with the number needed, then reads each item in order, and then opens and decodes the file of each image item in order. An item that starts with `image:` is an image item, and every other item is read as a colour, so an empty item is not a colour. The path after `image:` is not empty and cannot hold a comma.

CLI-60. `render` MUST open the file of each image item at the path as given, relative to the working directory, with no expansion of `~`, a variable, or a pattern. It MUST decode the file only through `Image::decode_png`, MUST stop at step 4 with the diagnostic of Section 6.8 and write no file when it cannot open or decode it, and MUST name the image only by the position of its item. An expansion would read a file that the user did not name, a second check could differ from the limits of `escher-render`, which are the only ones (`DEC-92`), and the path is untrusted text (CLI-26).

CLI-61. When an item of `--colours` is an image item, `render` MUST draw the colouring with the coset fill, because `Fill::One` and `Fill::Parity` take no image (`DEC-91`). It MUST resolve `one` and `1a` as the one colouring of `colourings_of_index` with `ColouringSet::All` and the colour count 1, and `parity` as `2a` through the search of CLI-34, also on an all-reversing domain. With solid paints only, the coset fill of `1a` MUST give the bytes of `one`, and that of `2a` the bytes of `parity`, so that an image item changes no tile of another colour.

**The colouring.**

CLI-42. `render` MUST accept as the value of `--colouring` exactly `one`, `parity`, and the text that the `FromStr` implementation of `ColouringId` accepts, MUST read an id through that implementation only, and MUST give a usage error for every other value, because a second reading of the grammar could differ from that of `escher-group`. An id that parses but names no colouring of the domain is a render error, because whether it exists depends on the signature.

CLI-48. Without an image item, `render` MUST draw `one` and `1a` with `Fill::One` on every domain, `parity` on an all-reversing domain with `Fill::Parity`, and `parity` on any other domain with the coset fill of `2a`. With the same colours, `--colouring 2a` MUST give the bytes of `--colouring parity` on every domain, because a user who copies an id from `info` expects the picture of its alias. That `Fill::Parity` colours by the cosets of the orientation-preserving subgroup is `UNV-18`, and that `2a` is the only valid colouring with 2 colours is `UNV-36`.

`1a` is valid only for the domain of `1`, and the owner keeps it available on every domain as an exception (`DEC-65`).

CLI-34. Without `--colouring`, `render` MUST use `parity` on an all-reversing domain, with no search. On any other domain, it MUST call `colourings_of_index` with `ColouringSet::ValidClasses`, the colour count 2, and `SearchBudget::DEFAULT` at step 4, and MUST use `parity` when the list holds a colouring and `one` when the search is complete and the list is empty (`DEC-72`). When the search is not complete, it MUST stop with the diagnostic of a search that stopped at a limit, naming `parity`, and write no file, because an image in one colour would claim that the domain has no such colouring.

The default colours are these 12 (`DEC-29`, `DEC-39`):

| Entry | Colour | Entry | Colour |
| --- | --- | --- | --- |
| 1 | `#e9c46a` | 7 | `#774296` |
| 2 | `#2a9d8f` | 8 | `#c29810` |
| 3 | `#913671` | 9 | `#077da0` |
| 4 | `#91ab3b` | 10 | `#fe9cb5` |
| 5 | `#3b70c2` | 11 | `#519a47` |
| 6 | `#ffa289` | 12 | `#4f51aa` |

Entries 1 and 2 are those of `DEC-7`. Entries 3 to 12 are proposed within `DEC-39` and are not checked for colour-vision deficiency.

CLI-44. Without `--colours`, `render` MUST take the first $k$ entries of this table for a colouring with $k$ colours. For more than 12 colours it MUST stop at step 4 with the diagnostic of Section 6.8 that asks for $k$ colours with `--colours`, and write no file, because a table that cycles would give two cosets colours that a viewer cannot tell apart.

**Wythoff constructions.** `--wythoff` draws the faces of a Wythoff construction on a reflection triangle (Sections 5.24 to 5.27 of `docs/design/render.md`), and `escher-render` refuses any other domain. A digit `1` turns on the mirror opposite its corner (`DEC-99`). The faces are centred at the corners: a corner whose two mirrors are both off has no face, one with one mirror on has a face with as many sides as its order, except a corner of order 2, which has none, and one with both mirrors on has a face with twice as many sides. Each corner with a face is one face type.

For a signature `*pq2` with $p \ge q \ge 3$, `010` draws $\{p, q\}$ and `100` its dual $\{q, p\}$. These are the Wythoff symbols `q | p 2` and `p | q 2` of [CLM1954] (Section 10.3 of `docs/research/colourings.md`, which also lists the other constructions). On a hyperbolic triangle the correspondence rests on `UNV-37` and `UNV-38`.

CLI-62. `render` MUST accept as the value of `--wythoff` exactly three characters, each `0` or `1`, one for each corner of the canonical signature in its order. It MUST pass the character of position $k$, counted from 0, to `escher-render` as mark $k$, `true` for `1`, because `escher-render` alone decides which domains and marks give faces (RND-65 of `docs/design/render.md`, `DEC-107`). It MUST stop at step 4 with the diagnostic of Section 6.8 and write no file when `--colouring` is also given, because a colouring of the tiles has no meaning for the faces (`DEC-105`).

`000`, and marks that give no face on the signature, such as `100` on `*n22`, are render errors and not usage errors.

CLI-63. With `--wythoff` and without `--arrangement`, `render` MUST draw the Wythoff fill, MUST take exactly one colour for each face type, in the order of the corners that have a face, or the first default colours without `--colours`, and MUST run no colouring search (`DEC-68`, `DEC-105`). It MUST stop at step 4 with the diagnostic of Section 6.8 and write no file for an item that is not a colour, an image item included, because an image item that it accepted would give an image without the picture and without a diagnostic.

**Arrangements.** `--arrangement` puts a picture on every face of a construction, turned or mirrored. `WholeFace::new` refuses a construction with one face type that is not a regular tiling, such as `010` on `*522` (`DEC-120`). The owner decided the flow (`DEC-111`, `DEC-124`): `info --wythoff` lists the arrangements by id, `render-masks` writes one face mask for each picture, the user paints over each, and `render` puts them on the faces. Several pictures, more than three of them, mirrored neighbours, and one arrangement for every kind of polygon are the owner's decisions too (`DEC-112`, `DEC-129`, `DEC-137`). The commands, the options, the ids, and the names are proposals (`DEC-115`, `DEC-119`, `DEC-125` to `DEC-128`, `DEC-139` to `DEC-145`).

The number of an arrangement id is the index of the arrangement, so it tells how many pictures the id needs:

| Construction | Index | Pictures | Index limit |
| --- | --- | --- | --- |
| Regular, with faces of $n$ sides | $2nm$ | $m \ge 1$ | 64, the limit of `IndexLimit` (`DEC-139`) |
| Several face types, with corners of order $n_k$ | $t$, a multiple of the least index $L$ | $t / (2 n_k)$ for each type | 84, the arrangement index limit (GRP-47 of `docs/design/group.md`) |

So a face of a regular construction with $n$ sides has arrangements with at most $\lfloor 32/n \rfloor$ pictures, such as 10 for triangles, 5 for hexagons, 4 for heptagons, 1 for faces of 17 to 32 sides, and none above 32 sides. A construction with several face types has at most 63 pictures, and one with a least index above 84, such as `*752` with `111`, has none.

A colouring id and an arrangement id can have the same text, and the two options never read each other's ids.

CLI-65. `render` and `render-masks` MUST accept as the value of `--arrangement` exactly the text that `ColouringId::parse_arrangement` accepts, whose number is at most 84 for every construction (GRP-48 of `docs/design/group.md`), and MUST give a usage error for every other value, because a second grammar could accept an id that `escher-group` cannot rank. They MUST stop at step 4 with a diagnostic and write no file when `--arrangement` is given without `--wythoff`, because an arrangement belongs to the faces of a construction.

CLI-66. `render` and `render-masks` MUST resolve an arrangement id of a regular construction through one call of `free_classes_of_index` with the presentation and the stabilizer words of the `WholeFace` of the domain that they draw and `SearchBudget::DEFAULT`. The index is the number of the id when it is a multiple of $2n$, and $2n$ otherwise, checked with `IndexLimit::new`. They MUST run no other search, because the ids that `info --wythoff` lists come from the same call. They MUST stop at step 6 with a diagnostic and write no file when the tiling has no arrangement with that number of pictures, the id names none, the index is above the index limit, or the search stops at a limit, and MUST NOT claim that an arrangement does not exist when the search stopped at a limit, because a stopped search shows nothing (GRP-35 of `docs/design/group.md`).

An id whose number is not a multiple of $2n$ names no arrangement (`UNV-51`) and is read as an id with one picture. The search at $2n$ still runs for it, so that the diagnostic can give the number of arrangements.

CLI-67. With `--arrangement`, `render` MUST draw the whole-face fill, and MUST take exactly one item of `--colours` for each picture of the id, each a colour or an image item, which it reads as CLI-60 states. It MUST give the item in position $k$ to picture $k$, counted from A, or with several face types in the order of the picture names, by corner and then by letter, because the names of the mask files follow the same order (CLI-71, CLI-76). Without `--colours`, it MUST take the first default colours, one for each picture, under CLI-44.

CLI-75. With `--arrangement` on a construction with several face types, `render` and `render-masks` MUST resolve the id as CLI-66 states, but at the index of the id when it is a multiple of the least index $L$ and at $L$ otherwise, under the arrangement index limit, which `escher-group` checks. For an id whose number is not a multiple of $L$, `render` MUST count the pictures of the index $L$, so that the diagnostics of steps 4 and 6 name the same number.

On a regular construction, they MUST refuse an id whose number is from 65 to 84 at step 4, directly after `WholeFace::new` and before any item of `--colours` is read, with the error of `IndexLimit::new` for that number, because such an id names no arrangement of a regular construction, and would otherwise count more pictures than the 12 default colours cover.

`--arrangement` combines with every other option of `render` as `--wythoff` does. A reflection triangle has no shape parameter, so every setting is refused.

### 4.7. Output of `render`

Step 10 writes the PNG bytes with `std::fs::write`, which creates the file or replaces an existing one without asking (`DEC-30`). It creates no directory.

With `--stats`, step 11 writes these lines in this order, each in the form of Section 5.1. Every count is an integer of the statistics of `escher-render` (Section 3.2 of `docs/design/render.md`):

| Label | Value |
| --- | --- |
| `Samples` | The number of samples, outside samples included |
| `Mean folds` | The total number of folds divided by the number of inside samples, rounded down to two digits after the point, or `0.00` when every sample is an outside sample. `u128` arithmetic avoids an overflow |
| `Maximum folds` | The largest number of folds of one sample |
| `Unconverged samples` | The number of samples that reached the fold cap or met a value that is not finite |
| `Time` | The wall-clock time of step 8 in seconds, `{:.3}`, followed by one space and `s` |

CLI-25. `render` MUST write nothing to standard output without `--stats`, and with `--stats` only the statistics lines, after the output file is written, because a script that captures standard output must not mistake other text for statistics, and statistics written before the file would describe an image that may not exist.

### 4.8. The `render-masks` Command

`render-masks` takes the signature, the required option `--output`, and the options `--size`, `--colouring`, `--set`, `--wythoff`, and `--arrangement`. One `clap` argument struct defines the signature and these five options for `render` and `render-masks`, so their syntax, parsers, and defaults cannot differ. The rules of Section 4.5 on arguments that are not valid UTF-8 and on repeated options apply here too. The command has no other option, because a polygon mask depends only on the domain and the colouring (RND-58 of `docs/design/render.md`), and a face mask only on the construction and the arrangement (RND-74).

These commands write the masks of a colouring with 4 colours to `/tmp/masks/mask-0.png` to `mask-3.png`, and render the tiling with the images that the user painted over them:

```sh
escher render-masks '*642' --colouring 4a -o /tmp/masks/mask.png
escher render '*642' --colouring 4a --colours 'image:/tmp/masks/fill-0.png,image:/tmp/masks/fill-1.png,image:/tmp/masks/fill-2.png,image:/tmp/masks/fill-3.png' -o tiling.png
```

Without `--wythoff`, the command runs these steps in this order, and stops at the first that fails with the diagnostic of Section 6.10:

1. Parse the signature (CLI-5).
2. Find the file name and the extension of the value of `--output` (CLI-58).
3. Build the domain with the settings, as step 3 of `render` does (CLI-29).
4. Refuse `--arrangement` (CLI-65), and then choose the colouring, as step 4 of `render` does.
5. Check the size by building render options with a placeholder fill.
6. Resolve the colouring as `render` does with an image item (CLI-43, CLI-61).
7. Build the masks with `Masks::new`, which refuses a domain without a mask polygon (RND-63 of `docs/design/render.md`).
8. For each colour in turn, on the calling thread: render its mask with `Masks::render`, encode it, and write it with `std::fs::write`.

With `--wythoff`, the steps run in the order 1, 3, 4, 2, 5, 6, 7, 8, because the number of pictures depends on the whole face that step 4 builds, with these changes:

- Step 4 refuses `--colouring`, then a missing `--arrangement`, then builds the construction and the whole face, and refuses an id from 65 to 84 on a regular construction (CLI-75).
- Step 2 finds the file names of CLI-71 or CLI-76, and none for an id with one picture (CLI-69).
- Step 6 resolves the arrangement (CLI-66, CLI-75).
- Steps 7 and 8 render the face mask of each picture in turn with `WholeFace::render_mask`, encode it, and write it.

A successful `render-masks` writes nothing to standard output or standard error.

CLI-58. `render-masks` MUST name the mask file of colour $c$ by the file stem of the value of `--output`, `-`, $c$ in decimal with no leading zero, and, when the value has an extension, `.` and that extension, in the directory of the value. The stem and the extension are those of `std::path::Path`. It MUST stop at step 2 with the diagnostic of Section 6.10 when the value has no file stem, such as `/` or `..`. The user finds each mask by the position that its colour has in `--colours`, and the path alone tells which files the command can write.

So `-o archive.tar.png` gives `archive.tar-0.png`, `-o masks` gives `masks-0`, and `-o mask.` gives `mask-0.`. The names keep the bytes of a path that is not UTF-8.

CLI-59. `render-masks` MUST NOT create, truncate, or otherwise change any file before steps 1 to 7, or with `--wythoff` steps 1 to 6, have succeeded. It MUST write the files in the order of the colours or the pictures, each after its mask has rendered and encoded, MUST stop at the first write that fails, MUST replace an existing file without asking (`DEC-30`), and MUST create no directory, because a failed check then changes no file, and the order tells the user which files a failed write left.

CLI-69. With `--wythoff`, `render-masks` MUST require `--arrangement`, and for an arrangement with one picture MUST write exactly one file, the face mask, to the value of `--output` as given, because one file needs no derived name (`DEC-118`).

CLI-71. For an arrangement of a regular construction with $m \ge 2$ pictures, `render-masks` MUST write exactly $m$ files, the face mask of picture $k$, counted from 0 for A, to the name that CLI-58 gives for colour $k$, because the number is then the position of the item of `--colours` that takes the picture (`DEC-124`, `DEC-127`).

CLI-76. For an arrangement of a construction with several face types, `render-masks` MUST write exactly one file for each picture, named as CLI-58 names a mask with the picture name in place of the colour, such as `tile-0A.png` and `tile-1B.png` from `-o tile.png`, in the order of the picture names, by corner and then by letter, because a user finds each mask by the name that the listing prints for it (`DEC-144`).

## 5. Information Text

### 5.1. Lines

`info` writes the lines of this table, in this order. Each line is the label, a colon, one space, and the value, followed by a line feed. "A domain is built" means that `FundamentalDomain::build` returned `Ok`. The row numbers are names for citation and not positions, and row 13 does not exist:

| Row | Label | Printed when | Value |
| --- | --- | --- | --- |
| 1 | `Signature` | Always | The `Display` text of `Signature`, which is the canonical signature |
| 2 | `Geometry` | Always | `spherical`, `Euclidean`, or `hyperbolic` |
| 3 | `Euler characteristic` | Always | `euler_characteristic()` (Section 5.2) |
| 4 | `Compact` | Always | `yes` or `no`, from `is_compact()` |
| 5 | `Frieze` | `is_compact()` is false | `yes` or `no`, from `is_frieze()` |
| 6 | `General non-compact` | `is_compact()` is false | `yes` or `no`, from `is_general_non_compact()` |
| 7 | `Group order` | `group_order()` returns a value, which it does for a spherical signature | The integer |
| 8 | `Area` | `area_over_pi()` returns a value, which it does for a spherical or hyperbolic signature | Section 5.2 |
| 9 | `Deformation dimension` | `deformation_dimension()` returns a value, which it does for a compact hyperbolic signature | The integer |
| 35 | `Regular tiling` | The conditions of Section 5.9 hold | The Schlafli symbols of the tiling and of its dual (Section 5.9) |
| 10 | `Parameter` | Once for each item of `parameters`, in its order | The name, the range, and the default, such as `aspect, range 0.125 to 8, default 1` |
| 11 | `Domain` | Always | The summary of the sides, or `none, ` followed by the `Display` text of the error (Section 5.5) |
| 12 | `Mirror sides`, then `Side pairs` | A domain with a paired side is built. `Mirror sides` appears only when it also has a mirror side | Section 5.5 |
| 14 | `Corner angles in degrees` | A domain with at least one side is built | Each value of `corner_angles()` in degrees, in corner order |
| 15 | `Side lengths` | As row 14 | Each value of `side_lengths()`, in side order |
| 16 | `Domain area` | A domain is built | `area()` |
| 17 | `Colourings` | A domain is built | The number of valid colourings and the colour count to which the list is complete (Section 5.8) |
| 18 | `Colourings with <k> colours` | Row 17 has a number, once for each colour count that has a valid colouring, in increasing order | The number of valid colourings with $k$ colours |
| 19 | `Colouring` | `--colourings` is given and row 17 has a number, once for each colouring | The id, the colour count, and an alias |
| 36 | `Arrangements` | `--wythoff` is given and a domain is built | The number of arrangements at the least index searched (Section 5.10) |
| 37 | `Arrangement` | Once for each arrangement of a row 36 or 38, directly after that row | The id, the pictures, and the edge pairing |
| 38 | `Arrangements with <m> pictures` | Once for each further index | The number of arrangements with $m$ pictures in all |
| 20 | `Presentation` | `--presentation` is given | The size of the Conway presentation (Section 5.7) |
| 21 | `Generators` | The Conway presentation exists | Its generator names |
| 22 | `Relators` | As row 21 | Its relators |
| 23 | `Order by coset enumeration` | As row 21, and the signature is spherical | The order line |
| 24 | `Side presentation` | `--presentation` is given and a domain is built | The size of the side presentation |
| 25 | `Side generators` | The side presentation exists | Its generator names |
| 26 | `Side relators` | As row 25 | Its relators |
| 27 | `Side order by coset enumeration` | As row 25, and the signature is spherical | The order line |
| 28 to 33 | `Check isometries`, `Check pairings`, `Check walls`, `Check relators`, `Check angles`, `Check area` | `--check` is given and a domain is built | The result of the check of `Verification` with that name (Section 5.6) |
| 34 | `Verification` | As row 28 | `passed` or `failed`, from `Verification::passed()` |

CLI-6. `info` MUST print exactly the lines of this table, in this order and under these conditions, because every reader of the text relies on one layout, and an extra or missing line changes what a reader concludes about the signature. The table has no name of the group in another notation (`DEC-20`).

### 5.2. Number Formats

Every number is written in ASCII decimal digits with no separator. A list separates its values with a comma and one space.

| Value | Form | Example |
| --- | --- | --- |
| Euler characteristic | The `Display` text of `Rational`: a reduced fraction, or an integer when the denominator is 1 | `-1/84` |
| Area, $2\pi \lvert \chi \rvert$ (ON 7.3), from the rational $n/d$ of `area_over_pi()` | `npi/d`, without $n$ when it is 1 and without `/d` when $d$ is 1 | `pi`, `pi/42`, `4pi`, `2pi/3` |
| Minimum, maximum, and default of a parameter | The `Display` text of `f64` | `0.125` |
| Corner angle, after `f64::to_degrees`, side length, and domain area | `{:.6}` | `25.714286` |
| Residual and tolerance | `{:.1e}`, which writes an infinite value as `inf` | `1.0e-9` |

### 5.4. Stability and Omissions

The information text is not a stable interface (`DEC-23`).

CLI-7. A change that alters the information text MUST update its snapshots in the same change, because the snapshot diff is how a reviewer sees each change to the text (rule TEST-2 of `docs/rust-coding-standards.md`).

The owner's goal that `info` reports which numbers of colours can be chosen is met by the lines `Colourings with <k> colours`. One colour is always available through `one` and is listed only for `1` (`DEC-73`).

### 5.5. Domain Summary

The value of the `Domain` line takes one of these forms. The number of pairs is half the number of sides that are not mirrors. The words are `mirror side` and `pair` for the number 1:

| Mirror sides | Form | Example |
| --- | --- | --- |
| No side exists | `no sides` | `no sides` for `1` |
| Every side | `<n> mirror sides` | `3 mirror sides` for `*732` |
| None | `<n> sides in <k> pairs` | `4 sides in 2 pairs` for `732` |
| Some | `<n> sides, <m> mirror sides and <k> pairs` | `6 sides, 2 mirror sides and 2 pairs` for `22*` |

CLI-51. `info` MUST choose the form of the `Domain` line from the number of sides of kind `PairingKind::Mirror`, and MUST NOT choose it from `reverses_orientation()`, because that is also true for domains without a mirror, such as that of `xx`. When the domain has both mirror sides and paired sides, `info` MUST print the `Mirror sides` line before the `Side pairs` line, because a reader needs to know which sides are mirrors to read the pairs (`DEC-54`).

CLI-53. For a domain with no side, `info` MUST print `Domain: no sides` and MUST NOT print rows 14 and 15, because they would be empty. For a side of kind `PairingKind::RotaryReflection`, the `Side pairs` line MUST name the kind `rotary reflection`, because that kind is what tells `nx` from `nn` (`DEC-54`, `DEC-57`).

The value of the `Mirror sides` line lists the indices of the mirror sides in increasing order: `2`, `2 and 5`, or `2, 3, and 4`.

CLI-32. For a domain with a paired side, `info` MUST print one `Side pairs` line that names each pair of partner sides once, because the pairs and their kinds tell a group from another with the same tiles, such as `22*` from `**`.

The value of the `Side pairs` line has one item `<i> and <j> by <kind>` for each side $i$ whose `partner()` $j$ is larger than $i$, in increasing order of $i$. The kind is `rotation`, `translation`, `glide reflection`, or `rotary reflection`, such as `0 and 1 by rotation, 2 and 5 by translation, 3 and 4 by rotation` for `2222`. `PairingKind` is `#[non_exhaustive]`, so any later kind prints as `another isometry`.

When `build` returns an error, the value of the `Domain` line is `none, ` followed by the `Display` text of the top error only, for every error kind, such as `none, cannot build fundamental domain: the signature 4*3 is not supported`.

CLI-16. `info` MUST take the values of rows 10 to 16 and 28 to 34 from `escher-domain` unchanged, except for the formats of Section 5.2, and MUST NOT measure or check the domain itself, because a second computation can differ from what `verify()` checks.

CLI-17. Without `--check`, `info` MUST print the `Domain` line with `none` and return `Success` for a valid signature for which `build` returns an error, because the signature is still valid and classified, and another status would tell a script that the signature is invalid.

### 5.6. Verification Lines

With `--check`, when a domain is built, `info` calls `verify()` once. The value of each of rows 28 to 33 has this form, where the result is `passed` or `failed`:

```text
<result>, residual <residual>, tolerance <tolerance>
```

A residual of infinity marks a failed structural condition or a computation that gave no finite number (Section 8.1 of `docs/design/domain.md`).

CLI-18. With `--check`, `info` MUST print one line for each check that `Verification` reports, with its result, its residual, and its tolerance, in the order of Section 8.2 of `docs/design/domain.md`, and then the overall result, because the overall result alone does not show which condition failed or by how much.

### 5.7. Presentation Lines

With `--presentation`, `info` prints the Conway presentation, which `conway_presentation` of `escher-group` reads from the signature alone, and the side presentation, which `side_presentation()` reads from the domain, so that a reader can compare two independent readings of the group (`DEC-35`).

The value of row 20 or 24 is `<n> generators, <m> relators`, with `generator` and `relator` for the number 1. When the call returns an error, the value is `none, ` followed by the `Display` text of the error, and the rows that depend on the presentation do not appear. The values of the other rows list the generator names and the relator texts of `display_relator`, such as `(r1 r2)^5`, or `none` when there are none.

`display_relator` returns `None` only for a relator that uses a generator that the presentation lacks, which no input is expected to produce. `info` then prints none of the rows of that presentation and returns the error `internal error: a relator of the <subject> names a generator that it does not have`, with `presentation` or `side presentation` as the subject, which gives the status `Failure`.

CLI-37. `info` MUST print rows 20 to 27 only with `--presentation`, because a script that reads the text without the flag must not meet lines that the flag adds.

CLI-38. `info` MUST print the generator names and the relator texts that `escher-group` gives, unchanged, and MUST NOT reduce, reorder, or rewrite a relator, because the text is what a reader checks against the sources of the presentation.

An order line reports one coset enumeration of the presentation over the trivial subgroup, with the coset limit $L$. $N$ is `group_order()` of the signature, which is $2/\chi$ (ON 7.3). The value is chosen in this order:

| Case | Value | Status |
| --- | --- | --- |
| $N > L$ | `not run, the group order <N> is above the limit of <L> cosets`, with no enumeration | Unchanged |
| The table has the index $N$ | `<N>, equal to 2/chi` | Unchanged |
| The table has another index $K$ | `<K>, different from 2/chi, which is <N>` | `Failure`, with the diagnostic of Section 6.9 |
| `enumerate` returns `CosetLimitReached` | `not found within <L> cosets` | Unchanged |
| `enumerate` returns any other error, which no input is expected to reach | `not run, ` followed by the `Display` text of the error | Unchanged |

The first row is sound because the limit counts every coset that a run defines (GRP-16 of `docs/design/group.md`), and a closed table over the trivial subgroup has one coset for each element (Sections 7.9 and 7.15 of `docs/research/colourings.md`). A run that reaches the limit shows nothing about the index (GRP-17), so the line claims nothing more.

CLI-39. `info` MUST print an order line only for a spherical signature, and MUST NOT run an enumeration when the group order is above the coset limit, because an enumeration of a Euclidean or hyperbolic group cannot finish, and a run that cannot finish within the limit costs time and shows nothing.

CLI-41. `info` MUST enumerate with `CosetLimit::DEFAULT` and MUST offer no option that sets the limit, because the gate of CLI-39 depends on one known limit, and an option would add an input whose cost is not measured.

### 5.8. Colouring Lines

For every built domain, `info` prints the number of valid colourings, one for each conjugacy class of subgroups (`DEC-37`, `DEC-38`, `DEC-73`). It calls the search of `escher-group` on the side presentation once, with `ColouringSet::ValidClasses`, the colour limit $N$, and `SearchBudget::DEFAULT`: `count_colourings`, which stores no colouring, or with `--colourings` `colourings`, which returns them in the order of the ids. The result is complete to a colour count $m$, its `complete_to()`.

The value of row 17 is chosen in this order, with $n$ the number of valid colourings with at most $m$ colours and the word `colour` for the number 1:

| Case | Value |
| --- | --- |
| `side_presentation()` or the search returns an error | `none, ` followed by the `Display` text of the error |
| The search completed every colour count up to $N$ | `<n>, complete to <N> colours` |
| The search reached a search limit after the colour count $m < N$, where $m$ can be 0 | `<n>, complete to <m> colours, the search stopped at a limit before <m + 1> colours` |

A colour count without a valid colouring has no row 18. The value of row 19 is the id, the colour count, and for two ids an alias, as in `1a, 1 colour, alias one`, `2a, 2 colours, alias parity`, and `4a, 4 colours`.

CLI-45. For every built domain, `info` MUST print row 17 and the rows 18, and with `--colourings` the rows 19, MUST take every count, id, and order of the ids from `escher-group` unchanged, and MUST mark exactly `1a` with `alias one` and exactly `2a` with `alias parity`, because the ids are what a user passes to `render --colouring`, and a count or an order computed again could differ from the one that `render` uses.

CLI-46. `--max-colours` MUST set the colour limit of rows 17 to 19 together, and with `--colourings` rows 17 and 18 MUST come from the same call as the rows 19, because a count that came from another call could disagree with the list beside it. The colour limit changes no id (GRP-37, GRP-39 of `docs/design/group.md`).

With `--colourings`, row 17 can name a lower colour count than without it, because only `colourings` has a limit on the stored colourings (GRP-36 of `docs/design/group.md`).

CLI-47. When the search reaches a search limit, `info` MUST print the third form of row 17 and no line about a colour count above $m$, because a stopped search shows nothing about the colour counts that it did not complete. Every outcome of the colouring lines MUST leave the status as it would be without them, because the signature and its domain are still valid.

The ids depend on the numbering of the sides of the domain, which DOM-37 of `docs/design/domain.md` makes part of the contract of `escher-domain`.

### 5.9. Regular Tiling Line

`info` prints row 35 when the canonical signature names the symmetry group of a regular tiling, or its rotation group (`DEC-67`). The line appears exactly when all of these conditions hold (`DEC-81`):

1. The signature has no handle and no crosscap.
2. It has either no cone point and one boundary with three corners, or no boundary and three cone points. Their orders are $p$, $q$, and $r$, in the order of the canonical form, which is descending.
3. All three orders are finite.
4. $r$ is 2 and $q$ is at least 3.

The conditions select `*pq2` and `pq2` with $p \ge q \ge 3$ in all three geometries. The value is `{p,q}, dual {q,p}` when $p > q$, and `{p,p}, self-dual` when $p = q$, such as `{7,3}, dual {3,7}` for `*732` (`DEC-82`). The orders carry no parentheses, so `*(101)32` gives `{101,3}, dual {3,101}`.

Three statements of this section are unverified and form `UNV-37`: that `*pq2` names the symmetry group of $\{p, q\}$, with the corner of order $p$ at the centre of a tile, that `pq2` names its rotation group, and that $\{q, p\}$ is its dual.

CLI-57. `info` MUST print row 35 exactly for these signatures, with or without a domain, and MUST compute it from the canonical signature alone, through the public accessors of `Signature` (`DEC-83`), because a line that depended on the spelling of the argument or on the domain would give one group two descriptions.

### 5.10. Arrangement Lines

With `--wythoff`, when a domain is built, `info` builds the construction with `Wythoff::new` and the whole face with `WholeFace::new`, and lists the arrangements index by index. Each index has one call of `free_classes_of_index` with `SearchBudget::DEFAULT`, through the private function of CLI-66, and one count line, also when the count is 0. A construction with one face type that is not a regular tiling is refused.

| Construction | Indices searched | Total of pictures |
| --- | --- | --- |
| Regular | $2nm$ for $m$ from 1 to the largest $m$ that is at most the colour limit with $2nm \le 64$. $m = 1$ is always tried, and gives the error of the index limit when $2n > 64$ | $m$ |
| Several face types | The least index $L$, whatever the colour limit, then each further multiple $t \le 84$ of $L$ whose total of pictures is at most the colour limit (`DEC-143`) | $m_t = \sum_k t / (2 n_k)$ over the face types |

The colour limit bounds the number of pictures and not the index, because a picture is what the user paints (`DEC-126`). `info` holds the bound 84 in a private constant, because `escher-group` does not make its limit public.

The first index has row 36, and each further index a row 38. Both choose their value in this order:

| Case | Value |
| --- | --- |
| A step returns an error, such as `Wythoff::new`, `WholeFace::new`, or an index above the limit | `none, ` followed by the `Display` text of the error |
| The search stopped at a limit | `none, the search stopped at a limit` |
| The search is complete | The number of arrangements in decimal, which can be `0` |

The value of row 37 is these parts, separated by `, `:

1. The id.
2. With more than one picture, `<m> pictures`.
3. With several face types, for each type in the order of the corners, its pictures and its number of sides, such as `1A of 8 sides` or `2A to 2B of 4 sides`.
4. `turned only` when no neighbour is mirrored, and `with mirrored neighbours` otherwise.
5. `edges ` and the edge pairing from `WholeFace::edges`, each pair once in the order of its lower edge: `<i> and <j> turned` or `<i> and <j> mirrored`, and `<i> turned` or `<i> mirrored` for an edge that meets itself.

An edge is its number with one picture, the letter and the number with several pictures, such as `B2`, and the picture name and the number with several face types, such as `1B2`. Edges are ordered by picture and then by number. They are numbered counterclockwise around each face mask from edge 0, which the mask marks with a black tick at its midpoint (`DEC-123`, Sections 5.31 and 5.32 of `docs/design/render.md`).

These lines show the form for one picture, for several pictures, and for several face types:

```text
Arrangement: 12g, turned only, edges 0 and 3 turned, 1 and 4 turned, 2 and 5 turned
Arrangement: 18a, 3 pictures, turned only, edges A0 and A1 turned, A2 and B0 turned, B1 and C0 turned, B2 turned, C1 and C2 turned
Arrangement: 8b, 4 pictures, 0A of 8 sides, 1A of 8 sides, 2A to 2B of 4 sides, turned only, edges 0A0 and 1A1 turned, 0A1 and 2A0 turned, 0A2 and 1A3 turned, 0A3 and 2B2 turned, 0A4 and 1A5 turned, 0A5 and 2A2 turned, 0A6 and 1A7 turned, 0A7 and 2B0 turned, 1A0 and 2A1 turned, 1A2 and 2B3 turned, 1A4 and 2A3 turned, 1A6 and 2B1 turned
```

CLI-68. With `--wythoff`, `info` MUST print rows 36 to 38 in the forms and the order of this section for every built domain, and MUST take every id, its order, the face types, and the edge pairing from `escher-group` and `escher-render` unchanged, because the ids are what a user passes to `--arrangement`, and a pairing computed again could differ from the one that `render` draws. For a regular construction, the lines of one picture come first and name no picture, whatever the colour limit. Every outcome of the arrangement lines MUST leave the status as it would be without them, because a construction without arrangements is still a valid input.

CLI-70. With `--wythoff` on a regular construction, `info` MUST search each index of the table with its own call, MUST stop after the first call that returns an error or is not complete and print no further line, and MUST NOT add an option, a limit, or a budget of its own. A search at a larger index reaches its budget sooner (Section 7.14 of `docs/design/group.md`), so a call after a stopped one would spend its budget and claim nothing, and `--max-colours` already lets a user shorten the listing (`DEC-126`, `DEC-129`).

CLI-74. With `--wythoff` on a construction with several face types, `info` MUST search the least index and then each further index of the table, one call for each, and MUST stop as CLI-70 states, because the least index is the first that can hold an arrangement, and the total of pictures is what a user paints and passes to `--colours`. A regular construction keeps the index limit of 64 (`DEC-139`).

## 6. Diagnostics

### 6.1. Format

CLI-8. `run` MUST write every diagnostic to standard error and none to standard output, because a caller that captures standard output would otherwise read an error as data.

A diagnostic other than a usage error has this form:

```text
error: <Display text of the error>
  caused by: <Display text of each further error in the chain>
<echo line>
<caret line>
```

Only a signature error has the echo line and the caret line. The text after its `error: ` is the `Display` text of `escher-signature`:

| Argument | Lines after the first |
| --- | --- |
| Empty | None |
| 1 to 120 characters | The echo line and the caret line |
| More than 120 characters | The line `  at bytes <start>..<end>`, with the byte span in decimal |

### 6.2. Echo of the Signature

The echo line is two spaces followed by the argument with the replacement of CLI-9.

CLI-9. The diagnostic MUST replace every character of the argument outside the printable ASCII range `0x20` to `0x7E`, other than the infinity sign U+221E, with `?`, and MUST NOT echo more than 120 characters, because the argument is untrusted, and an echoed control character can send an escape sequence to the user's terminal.

### 6.3. Caret Line

The caret line is two spaces, one space for each character of the argument before the span, and one `^` for each character in the span. The span of `escher-signature` counts bytes, and the caret line counts characters, so the infinity sign takes one column:

```text
error: cannot parse orbifold signature: unexpected character 'q'
  *22∞q
      ^
```

### 6.5. Usage Errors

On an error of `try_parse_from`, `run` writes the plain text of `error.render()` to standard output when `error.use_stderr()` is false, which is the case for `--help` and `--version`, and to standard error otherwise.

CLI-15. `run` MUST replace every control character other than the line feed with `?` in the help, version, and usage text that `clap` produces, before it writes that text, because `clap` echoes an untrusted argument unchanged, and an echoed control character can send an escape sequence to the user's terminal.

### 6.6. Output Errors

CLI-10. `run` MUST return `Failure` when a write or a flush of standard output fails, including that of the help and the version text, and MUST NOT write a diagnostic when that failure is a broken pipe on standard output, because a status of 0 would report output that never arrived, while a diagnostic for a closed pipe reports the reader's choice as an error.

For any other failure, the diagnostic is `error: cannot write to standard output` with the `std::io::Error` as its cause, and no other diagnostic follows. A broken pipe on the output file of `render`, such as a FIFO, is an ordinary failed write of that file.

A failed write to standard error is discarded in the form of rule ERR-5 of `docs/rust-coding-standards.md`, and the status stays what it would have been.

### 6.7. Verification Errors

With `--check`, `info` writes the information text first and then one of these diagnostics:

| Case | Diagnostic |
| --- | --- |
| At least one check fails | `error: cannot verify fundamental domain: <k> of 6 checks failed` |
| `build` returns an error | `error: cannot verify fundamental domain`, with the error of `escher-domain` as its cause |

### 6.8. Render Errors

An error of a library, of the thread pool, or of an option that a library rejects gives `error: cannot render <signature>`, with the canonical signature, and the error as its cause. This covers these cases, among others:

- `build_with` returns an error kind that the table below does not name, such as an order over a limit or a shape that fails verification.
- `escher-render` rejects a render option, the position of `--centre`, the construction, or the whole face.
- An index is above the index limit or the arrangement index limit.
- With an image item, the domain has no mask polygon.

The cause of a thread pool error is `cannot start the thread pool`, with the text of `rayon` as a further cause.

Every other failure gives a diagnostic of this table. Each starts with `error: cannot render <signature>: `, except the last, and the table shows an example of the text after it. The words agree with the number, as in `1 colour` and `1 was given`:

| Case | Step | Text |
| --- | --- | --- |
| `--border-colour` or `--background` is not a colour | 2 | `--border-colour is not of the form #rgb or #rrggbb` |
| Two settings give the same name | 3 | `setting 2 of --set names the same parameter as setting 1`, counted from 1 |
| `build_with` returns `UnsupportedSignature` | 3 | `rendering this signature is not supported`, with the error of `escher-domain` as its cause |
| `build_with` returns `UnknownParameter` (CLI-29) | 3 | `the signature has no shape parameter foo, and its parameter is aspect`. The end names every parameter in the order of `parameters`: `and its parameters are aspect and skew` for two, a list with `, and ` before the last for more, and `nor any other` for none |
| `build_with` returns `ParameterOutOfRange` (CLI-29) | 3 | `the value 9 of the parameter aspect is outside its range of 0.125 to 8`, with each number as the `Display` text of its `f64` |
| The domain has no valid colouring with 2 colours for `parity` (CLI-35) | 6 | `the colouring parity does not exist, because the signature has no colouring with 2 colours` |
| The colouring id names no colouring (CLI-43) | 6 | `the colouring 3a does not exist, because the signature has no colouring with 3 colours`, with the number of valid colourings with that colour count, such as `1 colouring with` |
| The search for a colouring stops at a limit (CLI-34, CLI-43) | 4 for the default colouring, 6 otherwise | `the search for the colouring 12a stopped at a limit before it found it`, with `parity` for `parity` and for the default colouring |
| More than 12 colours or pictures and no `--colours` (CLI-44, CLI-67) | 4 | `the colouring 15a needs 15 colours, more than the 12 default colours, so give 15 colours with --colours`, or `the arrangement 84a needs 41 colours, ...` |
| The wrong number of items of `--colours` | 4 | `the colouring parity needs 2 colours, and 3 were given`, or `the Wythoff construction needs ...` or `the arrangement 18a needs ...` |
| An item is neither a colour nor an image item with a path | 4 | `colour 2 of --colours is not of the form #rgb, #rrggbb, or image:FILE`, counted from 1. With `--wythoff` and no `--arrangement`, the text ends in `#rgb or #rrggbb` (CLI-63) |
| The file of an image item cannot be opened (CLI-60) | 4 | `the image of colour 2 of --colours cannot be opened`, with the `std::io::Error` as its cause |
| `Image::decode_png` returns an error (CLI-60) | 4 | `the image of colour 2 of --colours cannot be used`, with the error of `escher-render` as its cause, and as a further cause the error of `png`, if any, with the replacement of CLI-9 and no source of its own |
| `--wythoff` and `--colouring` are both given (CLI-62) | 4 | `--wythoff cannot be combined with --colouring` |
| `--arrangement` without `--wythoff` (CLI-65) | 4 | `--arrangement needs --wythoff` |
| The complete search finds no arrangement (CLI-66, CLI-75) | 6 | `the tiling has no arrangement that puts one picture on every polygon` for one picture, and `the tiling has no arrangement with 2 pictures` for more |
| The arrangement id names none (CLI-66, CLI-75) | 6 | `the arrangement 12h does not exist, because the tiling has 7 arrangements with 1 picture`, with the number of arrangements and the total of pictures of the index searched (`DEC-128`) |
| The search for an arrangement stops at a limit (CLI-66) | 6 | `the search for the arrangement 12a stopped at a limit before it found it` |
| The output file cannot be written | 10 | `error: cannot write the output file`, with the `std::io::Error` as its cause |

The text for `UnsupportedSignature` meets the requirement of Section 5.8 of `docs/design/architecture.md` that `render` names the signature and says that rendering it is not supported. `escher-domain` checks the support of the signature before the settings (DOM-18 of `docs/design/domain.md`).

CLI-26. A diagnostic of `render` or `render-masks` MUST NOT repeat the value of an option, the output path, the path of an image item, or the name of a mask file, because each is untrusted and may hold control characters. There are three exceptions:

- A colouring id or an arrangement id, under CLI-49.
- The name of a setting that names no parameter of the signature, echoed with the replacement of CLI-9 but with no limit on its length.
- The value of a setting outside the range of its parameter, as the `Display` text of the parsed `f64`.

CLI-49. A diagnostic MUST name a colouring only by `one`, `parity`, or the `Display` text of the parsed `ColouringId`, and an arrangement only by that text, and MUST NOT copy the text that the user gave, because the `Display` text holds only a decimal number and lower-case letters.

### 6.9. Order Errors

With `--presentation`, `info` writes the information text first, and then this diagnostic when an order line reports an index that differs from the group order:

```text
error: cannot confirm group order: the presentation gives <K> cosets, and 2/chi is <N>
```

For the side presentation, the text reads `the side presentation gives`. The internal error of Section 5.7 has a diagnostic of its own. `info` writes one diagnostic for each presentation that reports a fault, the Conway presentation first. When both report a different index, it writes only that of the Conway presentation, because the information text already shows both values. With `--check`, the diagnostic of Section 6.7 follows.

CLI-40. `info` MUST return `Failure` and write this diagnostic when an enumeration finds an index other than the group order, because a presentation, the enumeration, or the classification is then wrong. Every other outcome of the presentation lines, except the internal error, MUST leave the status as it would be without the flag, because a skipped run, a run that reaches the limit, or a missing presentation shows no defect.

### 6.10. Mask Errors

A failure of `render-masks` that Section 6.8 covers gives the same diagnostic with `cannot render the masks of` in place of `cannot render`. These cases complete it:

| Case | Diagnostic |
| --- | --- |
| The value of `--output` has no file stem (CLI-58) | `error: cannot render the masks of *732: the output path names no file` |
| `--wythoff` without `--arrangement` (CLI-69) | `error: cannot render the masks of *632: --wythoff needs --arrangement` |
| The mask of a colour cannot be written | `error: cannot write the mask of colour 2`, with the `std::io::Error` as its cause |
| The one face mask cannot be written | `error: cannot write the face mask`, with the same cause |
| One of several face masks cannot be written | `error: cannot write the face mask of picture B`, or `picture 1B` with several face types, with the same cause |

## 7. Streams and Exit Status

| Status | When |
| --- | --- |
| `Success` | The command wrote its whole output, including `--help` and `--version`, and nothing below applies. A signature without a domain is a success of `info` without `--check` (CLI-17), and no outcome of the colouring lines or the arrangement lines changes the status (CLI-47, CLI-68) |
| `Failure` | A signature error, a failed write to standard output, the internal error of Section 5.7, or any other diagnostic of Sections 6.7 to 6.10 |
| `Usage` | `clap` reports a usage error (Section 6.5) |

CLI-11. `run` MUST return `Failure` for every signature error, including a bad orbifold, because a caller that gets 0 for an invalid signature treats the missing information as valid (`DEC-24`).

CLI-19. `info --check` MUST return `Failure` when a check fails and when the signature has no domain, and MUST return `Success` only when every check passed, because a script reads the exit status as the verdict, and a status of 0 for a signature with nothing to check reads as verified.

## 8. Testing

### 8.1. Tests

The integration tests live in one binary, `crates/escher-cli/tests/cli/`, with its snapshots. Every test except the smoke test calls `run` with in-memory streams. A test that writes files uses a directory of its own under `CARGO_TARGET_TMPDIR/escher-cli`, which a helper empties first.

| Layer | Oracle | What it catches |
| --- | --- | --- |
| Snapshot tests | A committed snapshot of the status and both streams | Any change to the information text, the help, a usage error, a diagnostic, or the statistics lines |
| Plain tests of the streams and files | The assertions of the requirements | A wrong status, an output file that depends on the number of threads or that a failure changes, a wrong default or alias, a wrong name of a mask file, and an input error that waits for a search |
| Plain tests against the libraries | The images, masks, and arrangements that `escher-render` and `escher-group` give for the same input | A value that the command line passes on wrongly, from the arrangement lines through the masks to the image items |
| Plain tests against sources | The counts of the Euclidean catalogue and the criterion of [YUNCKEN2003] (Sections 5.9.2 and 5.9.5 of `docs/research/colourings.md`) | A wrong search of the arrangements, or a wrong reading of the source |
| Unit tests | Values written by hand | A wrong parser or formatter, and the paths that no known input reaches, such as a failed check, a different index, and, through a small budget, a search that stops at a limit |
| Property test | Section 8.3.2 | Section 8.3.5 |
| Smoke test | The exit status of the process | A binary that does not call `run` or does not convert its status |

The plain tests compare the arrangement lines of several pictures with the library only for constructions whose searches all complete under the default budget. The snapshot of `escher info '*732' --wythoff 111`, which searches the index 84, is the acceptance test of the command line for `DEC-139`.

A snapshot ends with the marker line `--- end`, because `insta` trims the whitespace at the end of a snapshot, so a missing final line feed would otherwise pass. Snapshots must be deterministic (rule TEST-2 of `docs/rust-coding-standards.md`), which gives these rules:

CLI-20. A snapshot MUST NOT hold a residual of a check, which the snapshot helper replaces with `<residual>`. The exact value of each of rows 14 to 16 of a snapshot MUST lie farther from a rounding boundary of the sixth digit than the error bound of Sections 9.3 to 9.9 of `docs/design/domain.md`. Otherwise the test fails on a platform whose mathematics library rounds differently, although the program is correct.

CLI-28. A snapshot MUST NOT hold the value of a statistics line other than `Samples`, which the snapshot helper replaces with `<value>`, because the time differs on every run and the fold counts can differ between correct builds (`UNV-3`).

CLI-50. A snapshot test of `info` on a reflection polygon or on its double MUST set `--max-colours` to at most 4, to at most 3 for a reflection polygon with 7 or 8 corners and for the double of a polygon with 6 or more corners, and to at most 2 with `--check` or `--presentation`, because a larger colour limit can make the test take seconds or its search reach the step budget.

CLI-52. A snapshot test of `info` on a wallpaper domain MUST use the default colour limit, unless its debug time exceeds that of the snapshot of `*2222`, because the colouring lines up to 12 colours are what `info` prints by default, and the search of these domains is fast in a debug build.

CLI-54. A snapshot test of `info` on a spherical group domain MUST use the default colour limit, for the reasons of CLI-52.

### 8.2. Snapshots Under nextest

A snapshot test fails when the output differs from its committed file. Outside CI, `insta` then writes the new snapshot beside it as a `.snap.new` file, which `.gitignore` ignores. An agent reviews and accepts it with `cargo insta review`, which no recipe wraps.

These environment variables of `insta` matter here:

| Variable | Behaviour when unset |
| --- | --- |
| `INSTA_UPDATE` | `auto`, which gives the `.snap.new` file outside CI |
| `CI` | Not CI. Any value other than `false`, `0`, or the empty string counts as CI, and so does `TF_BUILD` when `CI` is unset |
| `INSTA_FORCE_PASS` | False |
| `INSTA_REQUIRE_FULL_MATCH` | False, so `insta` trims the whitespace at the end of a snapshot |
| `INSTA_WORKSPACE_ROOT` | `insta` finds the workspace root with the `cargo` that `CARGO` names, which nextest sets |

CLI-12. An agent MUST NOT set `INSTA_FORCE_PASS` in a recipe, a hook, or a workflow, because it turns a failing snapshot test into a pass, and a changed text then reaches `main` unreviewed.

### 8.3. Coverage of the Supported Set

Section 4 of `docs/design/domain.md` specifies the set of signatures that the proof of concept renders. A property test runs `render` over generated valid signatures and over a fixed list, and the snapshots of `info` cover each class of signature.

#### 8.3.1. Generator

The strategies `order` and `structured_text` of the test support crate `escher-reference` generate the signatures, and the property tests of `escher-domain` share them (rule TEST-15 of `docs/rust-coding-standards.md`). The test skips a text that the parser of `escher-signature` refuses.

#### 8.3.2. Oracle

The oracle reads the parts of the parsed `Signature`, its `geometry`, and its `is_compact`. It calls no function of `escher-domain`, so a wrong decision of `build_with` does not become the expectation of the test. It decides in these steps:

1. A spherical signature is supported. A Euclidean signature is supported when it is compact. A hyperbolic signature is supported when it is compact, has no handle and no crosscap, and has either one boundary and no cone point or no boundary, with at least 3 orders. Every other valid signature is unsupported.
2. A supported signature with more than 8 orders is over a limit (DOM-38 of `docs/design/domain.md`).
3. A supported signature `2*n` with $n > 50$ is over a limit (DOM-63).
4. Any other supported signature with an order above 100 is over a limit (DOM-3).
5. Every other supported signature is in the set.

#### 8.3.3. Assertions

CLI-77. For each valid signature that the generator or the fixed list gives, the property test MUST run `escher render <signature> --size 8x8 --samples 1 -o <path>` and MUST assert the outcome that the oracle gives, because a signature of the set that `render` refuses would otherwise pass unnoticed:

- In the set: the status `Success`, nothing on either stream, and a PNG file whose header gives 8 by 8 pixels.
- Unsupported: the status `Failure`, nothing on standard output, no file, and exactly the diagnostic of Section 6.8 for `UnsupportedSignature`.
- Over a limit: the status `Failure`, nothing on standard output, no file, the first line `error: cannot render <canonical>`, and a second line that starts with `  caused by: cannot build fundamental domain: `.

The test also asserts that the oracle gives "unsupported" for every signature whose `is_general_non_compact` is true. A failure is a defect of the code or of Section 4 of `docs/design/domain.md`. A fix that would change the set or add a limit goes to the owner (`DEC-64`), and no change to the oracle or the fixed list makes the test pass.

#### 8.3.4. Fixed List

A fixed list in the test holds signatures at the limits on their orders, which the generator rarely or never draws. Each entry carries its outcome, and the test asserts that the oracle gives it, so an error in the oracle fails the test on the list.

#### 8.3.5. What the Property Test Catches

The test catches a signature of the set that `render` refuses, a signature outside it that `render` draws, a refusal that names the wrong cause, a limit off by one, and a panic of `run`.

It does not show that an image is right, and it runs only the default options. The oracle and `escher-domain` implement the same section of `docs/design/domain.md` and read the same accessors of `escher-signature`, so an error in that section or in the classification passes both.

#### 8.3.6. Snapshot Corpus of `info`

CLI-78. The snapshots of `info` MUST hold at least one signature of each class below, from a run with no option other than the `--max-colours` that CLI-50 requires, because a class without a snapshot can change its information text with no test failing (CLI-7):

- In the set: a hyperbolic reflection triangle, a hyperbolic reflection polygon, the rotation signature of each, each of the 17 Euclidean groups, and each spherical family, `*332`, `*432`, `*532`, `332`, `432`, `532`, `*n22`, `*nn`, `n22`, `nn`, `3*2`, `2*n`, `n*`, `nx`, `*`, `x`, and `1`.
- Refused: cone points with a boundary, a handle, crosscaps, two or more boundaries, a frieze, a triangle with an ideal corner and its rotation signature, a general non-compact signature, an order above 100, an order of `2*n` above 50, and more than 8 orders.
- A bad orbifold, in the module `diagnostics`.

## 9. Dependencies

### 9.1. Workspace Dependencies

The manifests list the dependencies. These choices constrain a change to them:

| Dependency | Constraint |
| --- | --- |
| `clap` | Without `color`, `env`, and `wrap_help`, so the output is plain text and does not depend on the environment, and `anstream` is not built |
| `insta` | Without `colors`, so `console` is not built |
| `rayon` | The thread pool of `render` (`DEC-21`, which also records the risk that the owner accepts) |
| `anyhow` | At least 1.0.103, which fixes RUSTSEC-2026-0190 |

The crate declares neither `escher-geometry` nor `glam`, because it reads only plain numbers from the domain. It declares no `png`, because `escher-render` encodes and decodes, and the tests read the PNG header by hand. It declares no Cargo feature.

### 9.2. Verified Resolution

The project parses colours itself (`DEC-29`). `csscolorparser` with its default features and `palette` brought `syn` 2 beside the `syn` 3 of the workspace and failed the ban on duplicate versions, and `csscolorparser` without its default features read no colour name.

### 9.3. Dependency Risks

CLI-14. The dev-dependencies of this crate MUST stay inside the dependency policy of Section 8 of `docs/design/tooling.md`, so that `cargo deny list` names `insta` and its dependencies, because their licences, advisories, and duplicates otherwise go unchecked.

## 10. Unverified Statements

This table lists the unverified statements of Section 7 of `docs/design/poc-plan.md` that this crate relies on, as PLAN-3 of that document requires. It relies on most of them through the crates that it calls, whose design documents state the details.

| Label | How this crate relies on it | Relied on in |
| --- | --- | --- |
| `UNV-1` | `render` relies on the fold to stop for a reflection domain. `Unconverged samples` counts the samples for which it does not | 4.5, 4.7 |
| `UNV-2` | As for `UNV-1`, for a domain with paired sides | 4.5, 4.7 |
| `UNV-3` | A sample on or next to a wall can take either neighbouring tile, so CLI-28 masks the fold counts | 8.1 |
| `UNV-4` | The default fold cap rests on fold counts that no source bounds | 4.6 |
| `UNV-6` | `info` summarizes and `render` draws a reflection polygon from the construction of SymmHub's cuts | 4.5, 5.1, 5.5 |
| `UNV-7` | As for `UNV-6`, for the order of the cuts, which fixes what each parameter means | 4.5, 5.1, 5.5 |
| `UNV-10` | The `Parameter` lines list the parameters of the construction and claim no count of the shape parameters | 5.1 |
| `UNV-11` | `info` and `render` use wallpaper domains and spherical group domains whose constructions no source states | 4.5, 5.5 |
| `UNV-13` | `--model band` uses a map that only the code of SymmHub states | 4.6 |
| `UNV-14` | `--border-unit intrinsic` uses a distance to a wall that no source states in the evaluated form | 4.6 |
| `UNV-15` | The border comes from the gradient form of the border estimate (`DEC-28`) | 4.5 |
| `UNV-16` | The ball comes from the lift onto the ball and the Phong reflection model, whose primary paper is unread | 4.6 |
| `UNV-17` | The colourings of `info`, `render`, and `render-masks` are read as colourings of the tiling through the coset colour | 4.6, 4.8, 5.8 |
| `UNV-18` | `Fill::Parity` gives the bytes of the coset fill of `2a` on an all-reversing domain (CLI-48) | 4.6 |
| `UNV-19` | The order lines and the colourings come from the enumeration and the search of `escher-group` | 4.6, 5.7, 5.8 |
| `UNV-20` | `info` prints and accepts the spellings of an order of 10 or more, of infinity, and of `1` | 5.1, 5.5 |
| `UNV-21` | `info` prints the geometry and the area of a non-compact signature, and no deformation dimension | 5.1 |
| `UNV-22` | `info` and `render` use a rotation domain as a domain of the rotation subgroup, and `--presentation` reads a boundary without corners as GRP-7 of `docs/design/group.md` states | 4.5, 5.5, 5.7 |
| `UNV-26` | `--check` reports the checks of walls that the formula through two points gives | 5.6 |
| `UNV-27` | As for `UNV-6`, for the default shape and the ranges of the parameters | 4.5, 5.1, 5.5 |
| `UNV-28` | `info` and `render` use the vertex coordinates of the Euclidean triangles | 4.5, 5.5 |
| `UNV-29` | `info` and `render` use a lune as a fundamental domain | 4.5, 5.5 |
| `UNV-30` | `info` and `render` use the double of a lune as a domain of the rotation subgroup | 4.5, 5.5 |
| `UNV-31` | As for `UNV-30`, for the double of a reflection polygon | 4.5, 5.5 |
| `UNV-32` | `--presentation` prints the cycle relators of a rotation domain as words | 5.7 |
| `UNV-33` | `info` and `render` use a wallpaper domain as a domain of the group of its signature | 4.5, 5.5 |
| `UNV-34` | As for `UNV-33`, for a spherical group domain. The order lines cannot tell these groups from others of the same order (DOM-64 of `docs/design/domain.md`) | 4.5, 5.5, 5.7 |
| `UNV-35` | The valid colourings are those that meet the condition on the side generators of GRP-42 of `docs/design/group.md` | 4.6, 5.8 |
| `UNV-36` | `parity` names `2a` as the only valid colouring with 2 colours. If a domain had two, it would name the first | 4.6 |
| `UNV-37` | The regular tiling line, and the reading of `010` and `100` as a regular tiling and its dual | 4.6, 5.9 |
| `UNV-38` | `--wythoff` draws the faces of the face rule, which the sources state for the sphere only | 4.6 |
| `UNV-39` | As for `UNV-38`, for the face of each sample | 4.6 |
| `UNV-40` | As for `UNV-38`, for the generator point | 4.6 |
| `UNV-41` | `info --wythoff` lists, and `render --arrangement` resolves, the arrangements that the search finds with the stabilizer words | 4.6, 4.8, 5.10, 8.1 |
| `UNV-42` | As for `UNV-41` | 4.6, 4.8, 5.10, 8.1 |
| `UNV-43` | As for `UNV-41`, for the number of pictures | 4.6, 4.8, 5.10, 8.1 |
| `UNV-44` | As for `UNV-41`, for the stabilizer words of a regular tiling | 4.6, 4.8, 5.10 |
| `UNV-45` | As for `UNV-41`, for the edge pairing of one picture | 4.6, 4.8, 5.10 |
| `UNV-46` | As for `UNV-41`, for the picture of each face | 4.6 |
| `UNV-47` | As for `UNV-41`, with several face types | 4.6, 4.8, 5.10 |
| `UNV-48` | As for `UNV-47`, for the face of each type | 4.6, 4.8 |
| `UNV-49` | As for `UNV-47`, for the arrangements that the union of the stabilizer words finds | 4.6, 5.10 |
| `UNV-50` | As for `UNV-47`, for the number of pictures of each type | 4.6, 5.10 |
| `UNV-51` | As for `UNV-41`, for the pictures of an arrangement with several pictures | 4.6, 4.8, 5.10, 8.1 |
| `UNV-52` | As for `UNV-41`, for the meetings between pictures | 4.6, 4.8, 5.10 |
| `UNV-53` | As for `UNV-41`, for the picture of each face with several pictures | 4.6 |
| `UNV-54` | As for `UNV-47`, for the pictures of each type | 4.6, 4.8, 5.10 |
| `UNV-55` | As for `UNV-47`, for the meetings between types | 4.6, 4.8, 5.10 |
| `UNV-56` | As for `UNV-47`, for the picture of each face | 4.6 |

## 11. Assumptions and Open Questions

### 11.1. Assumptions

- The infinity sign takes one column in the terminal. A terminal that renders it as wide shifts the caret one column to the right for each infinity sign before the span.
- With its features `env` and `wrap_help` off, `clap` reads no environment variable. A reading of the source of `clap_builder` supports this, and no run has confirmed it.
- A setting of `--set` does not change the side presentation of a domain, so the colouring ids of a signature do not depend on it (Section 5.4, DOM-37, DOM-43, and DOM-53 of `docs/design/domain.md`). No test of this crate compares two settings.
- `rayon` reads `RAYON_NUM_THREADS` only for a pool whose builder sets no number of threads, so it does not affect the pool of `render`. Nothing has confirmed this.
- The residuals of passed checks and the fold counts can differ between platforms. No run on two platforms has measured this, and masking them is safe either way.

### 11.3. Points for the Owner

None of these blocks the implementation. A missing number is a point that is settled or that another document holds.

2. `info` prints the area of a non-compact hyperbolic signature, which rests on `UNV-21`. The alternative prints it only for a compact signature.
6. A signature with a domain prints both `Area`, the exact value, and `Domain area`, measured from the domain. The alternative drops `Domain area`.
7. Every valid signature has a `Domain` line. The alternative prints none when no domain is built.
9. The background is opaque only (`DEC-7`). A transparent one needs a rule for averaging samples with alpha, which no source gives.
10. The default fill colours are `#e9c46a` and `#2a9d8f` (`DEC-7`).
11. The limit is 256 threads. The alternative is no limit beyond `u32`.
12. The diagnostic of a failed write does not name the path (CLI-26). The alternative repeats it with the replacement of CLI-9.
13. `--set` is an option of `render` and `render-masks` and not of `info`. The alternative adds a failure path to `info` and an exception to CLI-17.
14. The form and the place of the `Parameter` line (Section 5.1).
15. The value forms of `--rotation`, `--light`, and `--shading`. The alternative is other forms, such as one option for each angle.
16. A value that starts with `-` for `--rotation` and `--light` (CLI-31). The alternative accepts only the form with `=`.
17. The options of the ball have no effect on a hyperbolic or Euclidean signature. The alternative is an error.
19. `--colouring parity` is an error where the domain has no valid colouring with 2 colours (CLI-35, `DEC-32`). The alternative draws one colour.
20. The number of fill colours follows the colouring. The alternative chooses the colouring from the number of colours given.
21. `--presentation` prints both presentations (`DEC-35`). The alternative prints only the Conway presentation.
22. No order line appears outside the sphere (CLI-39). The alternative prints a line that says that the enumeration was not run.
23. No option sets the coset limit (CLI-41). The alternative is an option such as `--max-cosets`.
24. The gate of the enumeration is a group order of 16384, near which `escher info --presentation` takes seconds. The largest group order of a domain that `escher-domain` builds is 400, so a lower gate, such as 4096, would keep every built domain.
25. An enumeration that reaches the coset limit leaves the status at 0 (CLI-40), although it may indicate a defect. The alternative is exit status 1.
27. The default colours 3 to 12 are not checked for colour-vision deficiency, and more than 12 colours need `--colours` (CLI-44). The alternative is other or more entries after such a check.
28. No option sets the step budget of the colouring search. The alternative adds an input whose cost is not bounded.
29. A search that stops at a limit leaves the status of `info` unchanged (CLI-47), while `render` gives `Failure`. The alternative for `info` is a status of its own.
30. `parity` keeps `Fill::Parity` on an all-reversing domain, so its default colouring runs no search (CLI-48). The alternative draws it through `2a` on every domain.
31. A higher colour limit can complete fewer colour counts than a lower one, because the runs by index share one budget (GRP-35 of `docs/design/group.md`).
32. The default colour limit is 12 also on the reflection polygons and their doubles, whose search is slow. The alternative is a default that falls with the number of generators.
33. The colouring ids of the doubles of the reflection polygons (`DEC-50`) hold only until the roadmap item `M15` renumbers the sides of their domains, and no line marks them as provisional. The alternative marks them or refuses such an id.
34. Several Euclidean signatures share a default picture (`DEC-55`, Section 4.5). Point 40 of Section 12.3 of `docs/design/render.md` holds the alternative.
35. The third form of the `Domain` line with a `Mirror sides` line (CLI-51). The alternative lists the kind of every side in one line.
38. Several spherical signatures share a picture (`DEC-61`). With the default colouring, `5x` renders the image of `*55` and `x` that of `*`, and the default images of `*`, `x`, and `1` differ only in a thin rim. Points 42 and 43 of Section 12.3 of `docs/design/render.md` hold the alternatives.
41. The regular tiling line appears only for `*pq2` and `pq2` with finite $p \ge q \ge 3$ (`DEC-81`). The alternative also prints `{n,2}, dual {2,n}` for `*n22` and `n22`, and a symbol with an infinite order.
42. The larger order comes first, and equal orders print `self-dual` (`DEC-82`). The alternative puts the smaller order first, or prints `{4,4}, dual {4,4}`.
43. The masks are numbered from 0 with no leading zero (`DEC-87`, CLI-58), so `mask-10.png` sorts before `mask-2.png`. The alternatives are leading zeros or numbers from 1.
45. The printed form of an arrangement (`DEC-119`, Section 5.10). The alternatives are a shorter form, such as `0-3t`, or a line for each edge.
46. The option name `--arrangement` and the use of `--wythoff` on `info` (`DEC-119`). The alternatives are other names, such as `--picture`.
47. The regular tilings with faces of more than 32 sides are refused through the index limit of 64. The alternative is a higher limit, whose cost is not measured.
49. `--max-colours` bounds the number of pictures that `info` lists (`DEC-126`, `DEC-129`, CLI-70), so a default listing can be long and can spend a whole step budget. This reads the owner's "at least one per colour in the colouring" as the likeness of a picture to a colour, which the owner may mean otherwise. The alternatives are an option of its own, the index limit alone, or a shorter default.
50. The printed form of an arrangement with several pictures (`DEC-126`). The alternatives are a letter on every edge also for one picture, or a line for each picture.
51. The pictures are lettered in the listing, their masks numbered from 0, and the items of `--colours` counted from 1 in the diagnostics (`DEC-127`). The alternatives are mask files named with the letter, or numbered pictures.
52. The diagnostic that an id does not exist names the number of pictures also for one picture (`DEC-128`). The alternative omits it.
53. Each number of pictures has a count line of its own. The alternative is one count line for all.
54. The positions of `--centre` count from 0 and include flat vertices, and a position that does not exist is refused (`DEC-134`). The alternatives are positions from 1, only the vertices that are not flat, or the domain centre for `1`.
55. The owner has not seen the help text of `--centre` (`DEC-131`, Section 4.2). The alternative is a line of `info` that prints the position of each corner.
56. With several face types, `--max-colours` bounds the total number of pictures (`DEC-143`, CLI-74). The alternative bounds the largest number of any one type.
57. More than 12 pictures need `--colours` (`DEC-144`, CLI-67). The alternative is more default colours, after the check of point 27.
58. The printed form of an arrangement of several face types (`DEC-143`). The alternatives are a line for each type, or a separator in the edge, such as `1B.2`.
59. The limit of 84 applies to several face types only (`DEC-139`). The alternative applies it to the regular constructions too, which lengthens their listings.
60. The ids from `65a` to `84zzzz` parse on a regular construction, and step 4 refuses them (CLI-75). The alternative keeps the usage error, which needs the construction before the parser runs.
61. The least index is listed also when its total of pictures is above the colour limit, such as the 41 pictures of `*732` with `111` (`DEC-143`, CLI-74). The alternative prints a count line that says that nothing is listed.
62. The mask files of several face types carry their picture names (`DEC-144`, CLI-76). The alternative numbers them from 0, which keeps one naming rule but makes a user count to find a picture.

## 12. Security Considerations

These risks remain after the limits of the crates and CLI-9, CLI-15, and CLI-26:

- The commands read and write files with the permissions of the user, and follow a symbolic link at the path. A caller who passes a path from an untrusted party lets that party choose which file `render` reads or overwrites and which files `render-masks` overwrites, so checking the path is the caller's task.
- An image item that names a FIFO or a device can make `render` wait or read without end, because no limit applies to the length of the file (Section 13 of `docs/design/render.md`).
- The images of one render have no shared limit (`DEC-92`). A colouring has at most 64 colours and an arrangement at most 63 pictures, and the texels of one image take at most $2^{28}$ bytes, so those of one render take at most $2^{34}$ bytes.
- The options of `render` at their largest values together allow a rendering that runs for a very long time, which only the user can stop.
- A usage error echoes the characters of an unknown argument that are not control characters, such as the formatting characters of the Unicode general category Cf.
- A write that fails after `std::fs::write` has opened the file, such as on a full disk, leaves it truncated or partly written.

## 14. References

### 14.1. Normative References

- [RFC2119] Bradner, S., "Key words for use in RFCs to Indicate Requirement Levels", BCP 14, RFC 2119, March 1997, <https://www.rfc-editor.org/info/rfc2119>.
- [RFC8174] Leiba, B., "Ambiguity of Uppercase vs Lowercase in RFC 2119 Key Words", BCP 14, RFC 8174, May 2017, <https://www.rfc-editor.org/info/rfc8174>.

### 14.2. Informative References

- [CLM1954] The entry in Section 15 of `docs/research/colourings.md`.
- [YUNCKEN2003] The entry in Section 15 of `docs/research/colourings.md`.
