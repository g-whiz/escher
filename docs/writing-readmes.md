# Writing READMEs

| Field | Value |
| --- | --- |
| Status | Living document |
| Date | 2026-12-26 |
| Applies to | The root `README.md`, and the `README.md` of each crate once a crate has its own |

## 1. Scope

This guide governs the content, structure, examples, links, and rendering of every README. `docs/writing-documentation.md`, the writing guide, governs their language and punctuation.

The product is the window application `escher-gui`, with the command-line tool `escher` of the package `escher-cli` beside it. Every crate of the workspace sets `publish = false` and inherits the workspace field `readme = "README.md"`, so the root README is the only README, and no crate has hosted API documentation. The rules that only a published crate needs stay in this guide with their identifiers, and each says that it applies from the first publication of a crate.

## 2. Requirements Language

### 2.1. Key Words

Best Current Practice (BCP) 14 defines the key words in this section.

The key words "MUST", "MUST NOT", "REQUIRED", "SHALL", "SHALL NOT", "SHOULD", "SHOULD NOT", "RECOMMENDED", "NOT RECOMMENDED", "MAY", and "OPTIONAL" in this document are to be interpreted as described in BCP 14 [RFC2119] [RFC8174] when, and only when, they appear in all capitals, as shown here.

### 2.2. Terminology

- root README: The file `README.md` at the root of the repository, which GitHub shows as the project page.
- crate README: A file `README.md` in the package directory of a crate, such as `crates/escher-render/README.md`, which Cargo packages and crates.io renders as the page of the crate. No crate README exists yet.
- README: The root README, or a crate README once one exists.
- first publication: The first release that publishes a crate of this repository on crates.io. No crate has had one.
- home: The one place where a fact is stated in full.
- pointer: One sentence that names a fact and links to its home.
- alert: A block quote that starts with a marker such as `> [!WARNING]`, which GitHub and crates.io render as a highlighted box.
- status notice: The alert that states the status of a crate in its crate README.
- hosted API documentation: A rustdoc site that a workflow builds from each release tag. The repository has none, and the change that makes the first publication of a crate decides its host and address.

## 3. Readers and Purpose

RDM-1. Each README MUST answer, in this order, what its subject is, why a reader would use it, how to take the first step, and where to go next, for the reader of its kind. The reader of the root README is an artist who wants to make tilings from their own pictures and is not a programmer. The sections from `Command-Line Tool` on also address other visitors. A README that answers these questions out of order, or for another kind of reader, loses the reader before the first step.

The README links to the design documents for reference material, such as every option of `escher`.

Checked by: judgement.

## 4. Where Each Fact Lives

### 4.1. Homes

RDM-2. Each fact in Table 1 MUST be stated in full in its home only. Two statements of one fact diverge, and after the first publication of a crate, the copy in its published README cannot be fixed until the next release.

Table 1. Where each fact lives.

| Fact | Home | Elsewhere |
| --- | --- | --- |
| The status of the project: the latest release, what is not published, and what can change in a later version | Section `Status` of the root README | From the first publication of a crate, the status notice of its crate README (Section 6.3) |
| Every command, option, output line, diagnostic, and exit status of `escher` | `docs/design/cli.md` | Commands and their output as examples in `Command-Line Tool` and `Command-Line Examples` of the root README, and a link in `Documentation` |
| The behaviour of the window, with its controls, keys, limits, and messages | `docs/design/gui.md` | `Getting Started` and `Using the Window` of the root README, as steps for a task and as facts that the window itself does not explain |
| The signatures that have a fundamental domain, and the shape parameters of each with their ranges and defaults | `docs/design/domain.md` | `Supported Signatures` of the root README, as a table by geometry with examples and the limits on corner orders, and a list of the signatures that take each shape parameter, without ranges or defaults |
| Minimum supported Rust version (MSRV) | `Getting Started` of the root README, under `Building From Source`, matching `rust-version` in the workspace manifest | None |
| Supported operating systems | `Requirements` of the root README | From the first publication of a crate, `Requirements` of its crate README states only what differs for it |
| Licence of the project | `Licence` of the root README, matching the `license` field of the workspace manifest | From the first publication of a crate, `Licence` of its crate README |
| The API, errors, and Cargo features of a library crate | Crate-level and item documentation of the crate | None |
| How the crates are built and why | Design documents under `docs/design/` | A link in `Documentation` of the root README |
| The mathematics that the code implements, with its sources | Research documents under `docs/research/` | A link in `Documentation` of the root README |
| The rules of the repository for contributors | `AGENTS.md` | A link in `Documentation` of the root README |
| Changes between releases | The GitHub release of each tag | None |

### 4.2. Pointers

RDM-3. Outside its home, a document MAY state a fact of Table 1 only in the form that the Elsewhere column gives. Where that form is a pointer or a link, the document MUST NOT restate details of the fact, such as a list of options, a range, a default, a limit, or a condition. A pointer keeps the reader one click from the full fact, while a partial copy reads as complete and goes stale without notice.

This illustration shows a pointer in the section `Documentation` of the root README:

```markdown
The [command-line design](https://github.com/g-whiz/escher/blob/main/docs/design/cli.md) describes every command, option, output line, and exit status of `escher`.
```

### 4.3. What Moves Out of a README

RDM-4. A README MUST NOT hold the list of Cargo features, API reference material, the full list of options of a command, error messages or troubleshooting steps, environment variables, or build internals. These belong in the homes of Table 1, where rustdoc checks the links and examples of API documentation and the snapshot tests of `escher-cli` fix its help text. A copy in a README is checked by nothing.

Checked by: judgement, for Sections 4.1 to 4.3.

## 5. The Root README

### 5.1. Sections and Order

RDM-5. The root README MUST have the sections of Table 2, in that order, with exactly these headings, and MUST NOT add other sections. A link to a heading by its anchor breaks when the heading changes, and a reader who knows the README finds the same content in the same place after each change.

Table 2. Sections of the root README.

| Order | Heading | Presence | Content |
| --- | --- | --- | --- |
| 1 | `# Escher` | Required | The title, optionally followed by the badge of Section 8.6 |
| 2 | None | Required | The opening paragraph of Section 5.2, with the image of the window (RDM-29) |
| 3 | `## Status` | Required | The status of Section 5.3 |
| 4 | `## Requirements` | Required | The supported platforms, and what `escher-gui` needs beyond them |
| 5 | `## Getting Started` | Required | The first step of Section 5.5 |
| 6 | `## Using the Window` | Required | One subsection for each task of the window, with what the window itself does not explain |
| 7 | `## Command-Line Tool` | Required | Where `escher` is, how to build it, and its first render (Section 5.5) |
| 8 | `## Command-Line Examples` | Optional | Commands of `escher` in the form that RDM-23 gives, each with the output that RDM-19 allows or the image that RDM-29 requires |
| 9 | `## Supported Signatures` | Required | The summary of the signatures and shape parameters that Table 1 allows |
| 10 | `## Crates` | Required | The table of Section 5.4 |
| 11 | `## Documentation` | Required | Links to the design document of the command-line tool, the design documents, the research documents, and, for contributors, `AGENTS.md`. From the first publication of a crate, also a link to its hosted API documentation |
| 12 | `## Licence` | Required | The licence of the project, with a link to its text |

A Contributing section is absent while the project has no contribution policy. GitHub builds a table of contents from the headings, so the README has none of its own.

### 5.2. Opening

RDM-6. The first sentence of the root README MUST say what the project is by its category, in at most 120 characters, and the second sentence MUST say what it covers. A visitor reads the first sentence to decide whether to read on.

This illustration shows the form of the opening:

```markdown
Escher is an application for artists that makes symmetric tilings from your own pictures. You choose a symmetry, put your pictures on the tiles, and export the tiling as a PNG image.
```

### 5.3. Status

RDM-7. The section `Status` MUST name the latest release, and MUST state on which systems nobody has tried it by hand, that no library crate is published, and that the commands, options, and output of `escher` can change in a later version. A visitor who expects a stable tool otherwise builds a script on output that the next version changes.

From the first publication of a crate, the section also states that the published crates are pre-releases and that a dependent names the full pre-release version, such as `"0.2.0-alpha.1"`. Cargo matches a pre-release only from a requirement that names a pre-release, so a dependent who writes `"0.2"` gets a resolution error.

### 5.4. Crates

RDM-8. The section `Crates` MUST hold one table with one row for each crate of the workspace and the columns Crate and Use it to. The Crate column links the crate name to its source directory on GitHub, and the Use it to column has one sentence. From the first publication of a crate, its row links to its crate README, and the table gains the column API documentation, which links to the page of each published crate on the hosted API documentation.

The rows start with the programs that a visitor runs, `escher-gui` and then `escher-cli`, followed by the libraries, each above every library that it depends on: `escher-project`, `escher-scene`, `escher-render`, `escher-domain`, `escher-group`, `escher-signature`, and `escher-geometry`. The test support crate `escher-reference` comes last. A visitor scans the table top down from the product to its parts.

### 5.5. Getting Started

RDM-9. The section `Getting Started` MUST show how to download the latest release and open `escher-gui` on each supported system, including the way past a warning of the system, which RDM-4 would otherwise keep out. It MUST then lead to an exported image with the reader's own picture on the tiles, and only after that show how to check the download and how to build from source. The section `Command-Line Tool` MUST say where the download holds `escher`, and MUST show, as commands in a `sh` block, how to build it from a clone, and one command that renders a first image. A visitor who cannot try a program from the page has no way to judge whether it fits. From the first publication of `escher-cli`, the section `Command-Line Tool` also shows the command that installs the published tool with its full version.

Checked by: judgement, for Sections 5.1 to 5.5. A tool could check the headings and their order, but no configured tool does.

## 6. Crate READMEs

RDM-10 to RDM-15 apply to a crate from its first publication.

### 6.1. Sections and Order

RDM-10. A crate README MUST have the sections of Table 3, in that order, with exactly these headings, and MUST NOT add other sections. A reader who moves between the crates of this project finds the same content under the same heading on each page.

Table 3. Sections of a crate README.

| Order | Heading | Presence | Content |
| --- | --- | --- | --- |
| 1 | `# <crate-name>` | Required | The package name, exactly as in the manifest |
| 2 | None | Required | The opening paragraph of Section 6.2 |
| 3 | None | Required | The status notice of Section 6.3 |
| 4 | `## Installation` | Required | The snippet of Section 6.4 |
| 5 | `## Example` | Required | The example of Section 7 |
| 6 | `## Requirements` | Required when the crate needs more than Cargo | Pointers to what the crate needs beyond Cargo |
| 7 | `## Documentation` | Required | Links to the page of the crate on the hosted API documentation and to the root README |
| 8 | `## Licence` | Required | The licence of the crate and a link to its text |

### 6.2. Opening

RDM-11. The first sentence of a crate README MUST say what the crate is, with the meaning of the `description` field of its manifest, and the second sentence MUST say where the crate fits and which crate a reader uses instead for a different need. A reader who reaches a library from a search, such as `escher-geometry`, otherwise depends on the wrong crate when the tool `escher` is what the reader wants.

### 6.3. Status Notice

RDM-12. Directly under the opening, a crate README MUST hold one alert of type `WARNING` of at most two sentences, which states the status of the crate and links to `https://github.com/g-whiz/escher#status`. A reader on crates.io does not see the root README, so without the notice the reader expects a stable API.

### 6.4. Installation

RDM-13. The section `Installation` of the crate README of a library crate MUST hold a `toml` block with the dependency table that the crate is meant for and one line that names the crate with the full version of its manifest. A requirement without the full version of a pre-release fails to resolve, as Section 5.3 explains.

The one exception is `escher-cli`, whose section `Installation` holds, in a `sh` block, the command that installs the tool `escher` with the full version of its manifest. The library target of `escher-cli` exposes only what its binary needs, so a dependency snippet would invite a use that the package does not support.

### 6.5. Content by Kind of Crate

RDM-14. A crate README MUST meet the row of Table 4 for the kind of its crate. Each kind has a different first step and a different crate that most readers want instead.

Table 4. Content of a crate README by kind of crate.

| Kind | Crates | The opening says | The example |
| --- | --- | --- | --- |
| Command-line tool | `escher-cli` | That the package installs the tool `escher`, which renders the tiling of a signature in orbifold notation into a PNG file | One `escher render` command in a `sh` block, instead of a Rust program |
| Renderer | `escher-render` | That the crate renders the tiling of a fundamental domain into an image, and that most users run `escher render` instead | Rendering one domain and encoding the image as PNG in memory |
| Domain library | `escher-domain` | That the crate builds and verifies the fundamental domain of a signature, and that `escher-render` draws it | Building the domain of one signature and printing a measurement of it |
| Group library | `escher-group` | That the crate works with group presentations, coset enumeration, and the colourings of a tiling, and that `escher-domain` gives the presentation of a domain | Building the Conway presentation of one signature and counting its colourings |
| Signature library | `escher-signature` | That the crate parses and classifies a signature in orbifold notation, and that `escher-domain` builds its domain | Parsing one signature and printing its canonical form and geometry |
| Geometry library | `escher-geometry` | That the crate computes in the hyperbolic plane, the Euclidean plane, and on the sphere, and that `escher-domain` builds domains from it | One distance or isometry in one geometry |

### 6.6. Manifest

RDM-15. The manifest of a crate MUST set `readme = "README.md"` to its own crate README and MUST NOT inherit the `readme` field of the workspace. Cargo packages the file that the field names and crates.io renders it as the page of the crate [CARGO-MANIFEST], so an inherited root README shows every crate the same project page. Before its first publication, a crate inherits the field, so that Cargo finds a README for each crate.

Checked by: judgement, for Sections 6.1 to 6.6. A tool could check that each packaged crate holds a `README.md` as a regular file, but no configured tool does.

## 7. Examples

### 7.1. Form

RDM-16. From the first publication of a library crate, the example of its crate README MUST be one complete program of 5 to 30 lines, counting its `use` declarations and its `main`, that performs the first task a reader of that crate needs. It MUST use `?` and MUST NOT use `unwrap` or `expect`, because readers copy the example into their programs.

RDM-17. A README example in Rust MUST NOT contain hidden lines, which start with `# `, and MUST show its `use` declarations and a `fn main() -> Result<(), Box<dyn std::error::Error>>` instead. GitHub renders a hidden line as written, so the reader sees `# ` lines that rustdoc would hide. This replaces, for README examples only, the hidden `Ok` line of Section 7.5 of the writing guide. The rule applies from the first publication of a crate, because only a crate README holds Rust code (RDM-22).

RDM-18. In every other respect, a README example in Rust MUST follow Section 7.5 of the writing guide, including `no_run` with its reason in the lead-in, never `ignore`, and the `text` block for an example that cannot compile as a doctest. Every code block of a README, in any language, has a language tag. A reader cannot tell a broken example from a correct one, so these rules keep the compiler checking it.

RDM-19. When an example or a command prints, the README SHOULD show what it prints in a `text` block after it, with a lead-in that says so, and the output MUST be what the example or command prints. A reader compares the output with the result on their own machine, so a wrong output reads as a failure.

### 7.2. Doctests

RDM-20. From the first publication of a crate, a crate whose crate README holds Rust code MUST compile that code as doctests by including the README in `src/lib.rs` in this form only:

```rust
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
pub struct ReadmeDoctests;
```

A README example that no build compiles goes stale with the next change to the API. Rustdoc compiles every Rust block of the included file as a doctest, and the item exists only while rustdoc collects doctests.

RDM-21. A crate MUST NOT use a README as its crate-level documentation, such as with `#![doc = include_str!("../README.md")]`. The two pages serve different readers with different link forms: a README needs absolute URLs and visible example lines, while crate-level documentation needs intra-doc links and the sections of Section 7.4 of the writing guide. The checkers of that guide also do not read documentation written as a `#[doc]` attribute, so their enforced rules would become judgement rules.

RDM-22. The root README MUST NOT hold a Rust code block, because no crate includes it, so nothing compiles that code. It holds `sh`, `powershell`, `text`, and `toml` blocks only.

### 7.3. Commands

RDM-23. Every command in a README MUST be exact, in a `sh` block, or in a `powershell` block for a command that only Windows has, with a lead-in that says what it does and the directory it runs from. A block of several commands MAY instead have one lead-in that names the directory, with a comment line above each command that says what it does. A section of several commands MAY name the directory once, in the lead-in of the section. An author MUST run every command that a change adds or alters before the change is done, because no tool runs README commands and a reader runs them as written.

A signature that contains `*`, `(`, or `)` is in single quotes in every command, because a POSIX shell treats these characters as special and would otherwise pass other arguments to `escher`.

This illustration shows the form of a block of several commands:

````markdown
Run these commands in any directory:

```sh
# Print the properties of *632.
escher info '*632'
# List the colourings of *642 with up to 3 colours.
escher info --colourings --max-colours 3 '*642'
```
````

Checked by: `check-doctest-attributes` reports a code block marked `ignore` in every `README.md`. From the first publication of a crate, `cargo test --doc` compiles the Rust code of each included crate README, and `check-doctest` runs it. The presence of the include, hidden lines, example length and style, printed output, quoting, and commands are judgement rules.

## 8. Links and Rendering

### 8.1. Absolute Links

RDM-24. Every link and every image in a README MUST use an absolute `https` URL, except an in-page anchor that RDM-26 allows. crates.io resolves relative links only in limited cases, and a relative image in a README at the root of a workspace can fail to resolve [CRATESIO-MD] [CARGO-16865]. The root README is the readme of every crate today, so a relative link breaks on the first publication of a crate that still inherits it. A link to a file in the repository uses the form `https://github.com/g-whiz/escher/blob/main/<path>`, and a link to a directory the form `https://github.com/g-whiz/escher/tree/main/<path>`.

A link to `main` shows the current code. From the first publication of a crate, the code on `main` can differ from the released version, so a fact that must match a release lives in the hosted API documentation.

### 8.2. API Documentation Links

RDM-25. A README MUST NOT link to API documentation that does not exist, such as a docs.rs page of a crate that is not published, because a reader who follows such a link finds no documentation. The owner has not decided where API documentation will be hosted. The change that first publishes a crate decides the host, and from then on a README links to the API documentation of that crate at that host. A README MAY link to the crates.io page and the API documentation of a crate in the change that publishes it, before the release makes the links resolve.

### 8.3. In-Page Anchors

RDM-26. A README MAY link to a heading of the same page with `#<anchor>` and to a heading of the root README with `https://github.com/g-whiz/escher#<anchor>`. crates.io rewrites in-page links to match its own heading identifiers, so an in-page anchor works on both sites [CRATESIO-MD]. Tables 2 and 3 fix the headings, so the anchors stay stable.

### 8.4. Alerts

RDM-27. A README MUST use an alert for the status notice of a crate README and MAY use one more alert, only for a fact whose omission harms the reader. GitHub and crates.io both render alerts [CRATESIO-MD], and a page with many alerts teaches the reader to skip them.

### 8.5. HTML

RDM-28. A README MUST NOT contain raw HTML. crates.io sanitizes HTML and keeps only a short list of elements [CRATESIO-MD], so an element that GitHub shows can disappear from the page of a published crate that uses the README.

### 8.6. Images and Badges

RDM-29. The root README MUST show, directly under the code block of each command in `Command-Line Tool` and `Command-Line Examples` that renders an image, the image that the command writes. Each such command is in a code block of its own. Each image MUST meet all of these conditions:

- It is a file under `docs/images/` that the recipe `readme-images` writes with exactly the command shown.
- It is linked by an absolute URL of the form `https://raw.githubusercontent.com/g-whiz/escher/main/docs/images/<name>.png`.
- Its alternative text describes what the image shows, in one short sentence.

Directly under the opening paragraph, the root README also MUST show `docs/images/window.png`, an image of the window with pictures on the tiles, because an artist judges the application by it. The recipe `readme-window` writes it, and the second and third conditions hold for it too. A change that visibly alters the window as this image shows it runs that recipe and commits the image.

The README MUST NOT hold an image other than these and the badge of RDM-30, and a crate README holds no image. A change that alters a shown command or the output of `escher render` MUST run `readme-images` and commit the changed images in the same change. A reader sees what each command draws before running it and compares the result with the image, so an image that another command wrote reads as a failure.

RDM-30. Only the root README MAY hold a badge, at most one, which is the status of the CI workflow at `https://github.com/g-whiz/escher/actions/workflows/ci.yml/badge.svg`, directly under the title. A README MUST NOT load a badge from a third-party service, because a third-party image tells another host who reads the page.

Checked by: judgement, for Sections 8.1 to 8.6. A tool could check absolute URLs, raw HTML, images, badges, and that each link resolves, but no configured tool does.

## 9. What a README Never Contains

RDM-31. A README MUST NOT contain any of these items, because each goes stale with the next change, and from the first publication of a crate a published copy stays stale until the next release:

- Progress records, as Section 3.6 of the writing guide defines them. The section `Status` of RDM-7 and the summary of `Supported Signatures` state what a user can do now, and they are not progress records.
- A changelog, which belongs in the GitHub release of each tag.
- API reference material, which belongs in the crate documentation.
- Marketing adjectives, such as the promotional adjectives of `docs/avoiding-claudelish.md` and `simple`, `easy`, `modern`, and `production-ready`. A README states a property as a fact the reader can check.
- The section number or rule identifier of a document under `docs/`, or the path of such a document written as text. A link by absolute URL that Table 1 allows is the one way a README names such a document, because a reader on crates.io cannot open a path.
- A path from a local machine, a `TODO`, a `FIXME`, or an attribution line.

Checked by: judgement. `check-doc-references` does not read READMEs.

## 10. Language and Maintenance

RDM-32. A README MUST follow Section 8 of the writing guide and `docs/avoiding-claudelish.md`, so that every page of the project uses one spelling and ASCII punctuation and none uses the phrases that the second guide lists.

RDM-33. A change that alters a fact MUST update its home, and every pointer that the change makes false, in the same change, as Hard Rule 1 of `AGENTS.md` requires. From the first publication of a crate, versions follow two rules. A crate README ships inside its package, so each example in it that names a version of the crates MUST name the version of its package, as the API documentation does, and the change that raises that version raises the example. The root README is not packaged on its own, so each example in it MUST name the latest published version, and the change that follows a publication raises it, so that a visitor can install what the README shows.

Checked by: `check-prose` for ASCII punctuation, semicolons, and the listed spellings, and `check-typos` for misspellings. The phrases of `docs/avoiding-claudelish.md` and the versions that RDM-33 requires are judgement rules.

## 11. References

- [CARGO-16865] The Cargo Team, "Issue 16865", rust-lang/cargo, opened 2026-04-09, <https://github.com/rust-lang/cargo/issues/16865>.
- [CARGO-MANIFEST] The Cargo Team, "The Manifest Format", The Cargo Book, <https://doc.rust-lang.org/cargo/reference/manifest.html>.
- [CRATESIO-MD] The crates.io Team, "crates_io_markdown", source code of the crates.io Markdown renderer, <https://raw.githubusercontent.com/rust-lang/crates.io/main/crates/crates_io_markdown/src/lib.rs>.
- [RFC2119] Bradner, S., "Key words for use in RFCs to Indicate Requirement Levels", BCP 14, RFC 2119, March 1997, <https://www.rfc-editor.org/info/rfc2119>.
- [RFC8174] Leiba, B., "Ambiguity of Uppercase vs Lowercase in RFC 2119 Key Words", BCP 14, RFC 8174, May 2017, <https://www.rfc-editor.org/info/rfc8174>.
