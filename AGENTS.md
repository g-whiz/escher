# Agent Instructions

Escher is a Rust application for creating symmetry-based graphics, like those in some works of M. C. Escher, with the SymmHub project as prior art. It covers the planar symmetries that orbifold notation expresses, in Euclidean, spherical, and hyperbolic geometry. The goal is a tool in which an artist draws a motif on fundamental domains, sees it replicated live over the tiling, reshapes the tiles, animates the result, and renders it as raster images.

Best Current Practice (BCP) 14 defines the key words in the next paragraph.

The key words "MUST", "MUST NOT", "REQUIRED", "SHALL", "SHALL NOT", "SHOULD", "SHOULD NOT", "RECOMMENDED", "NOT RECOMMENDED", "MAY", and "OPTIONAL" in this document are to be interpreted as described in BCP 14 [RFC2119] [RFC8174] when, and only when, they appear in all capitals, as shown here.

## Hard Rules

1. **Documentation changes with the code, once.** In the same change as the code, the agent MUST update the design document of each component or tool that the change alters, and every statement elsewhere that the change makes false, because the next agent builds on it. It finds those statements by searching for the names that the change touches, and it sets the Date field of each touched document.

   The agent MUST NOT mirror a fact into several documents, because the copies diverge. It states the fact once and cites that place. A change also removes the text that it makes redundant, and documents stay lean under Section 3.8 of the writing guide.
2. **Documentation follows the writing guide.** The agent MUST write every document and all rustdoc documentation in accordance with `docs/writing-documentation.md` (the writing guide) and `docs/avoiding-claudelish.md`, because readers depend on their conventions. `README.md` also follows `docs/writing-readmes.md`.
3. **Rust code follows the coding standard.** The agent MUST write all Rust code in accordance with `docs/rust-coding-standards.md` (the coding standard), because a reviewer rejects code that breaks it. Before writing Rust, the agent reads the sections that its Section 1.2 names.
4. **Deterministic checks belong to tools.** The agent MUST leave every check that a tool can perform to that tool, and MUST NOT send anything that a tool can find to an agent for review, because a reviewer misses what a tool reports every time.

   An agent that checks by hand something a tool could check adds the tool check in the same change, or proposes it in its report. A new rule that a tool can check goes into the tool configuration (Section 16 of the coding standard, Section 3.5 of the writing guide).
5. **Comments follow the writing guide.** Rust source contains only API documentation on public items, `# Safety` sections, and `// SAFETY:` comments, and never a `TODO` or a `FIXME` (Section 7.2 of the writing guide). In the `justfile` and the scripts, the only comments are text addressed to a human, such as help and usage text.
6. **Lint exceptions use `#[expect]`.** The agent MUST record every lint exception as `#[expect(lint, reason = "...")]` on the narrowest scope and MUST NOT use `#[allow]`, because an `#[allow]` hides the lint silently after it goes stale. No agent weakens the lint or tool configuration to make a check pass (LINT-1 and LINT-2 of the coding standard).
7. **Soundness and security by default.** When two approaches are otherwise comparable, the agent MUST choose the sounder and more secure one and say so in its report, because unsound or insecure code that works is rarely revisited.

   The workspace denies `unsafe_code`, and no crate opts out. A crate that needs it records the reason in its design document first (Section 4.4 of the coding standard). No file contains a secret, and no workflow reads one.

   A continuous integration (CI) workflow MUST verify the SHA-256 checksum of every download whose upstream publishes one, and MUST stop before it uses a file whose checksum differs, because a tampered file runs with the permissions of the job. A workflow pins every action to a full commit SHA and grants its token read access only (Section 7.2 of `docs/design/tooling.md`).
8. **Every action is a `just` recipe.** Every command, build step, and check is a recipe with a help comment in the root `justfile`, which is one flat file with `[group]` attributes and no `just` modules. The agent invokes no script under `scripts/` directly when a recipe wraps it. Every shell script starts with `#!/usr/bin/env bash` and `set -euo pipefail`, and all shell is `shellcheck`-clean.
9. **No attribution.** No commit, pull request, issue, or file contains a generated-by line, a `Co-Authored-By` trailer, or a link to an agent session.
10. **No extra documentation.** The agent writes no document beyond `README.md`, `AGENTS.md`, `CLAUDE.md`, and the `docs/` tree, with design documents in `docs/design/` and research documents in `docs/research/`.
11. **Work in a worktree.** Files change only in a git worktree under `.worktrees/`, never in the main checkout. Branches are named `feature/<short-description>`, lowercase and hyphenated. The agent commits and pushes its branch without asking, opens no pull request, and never force-pushes.

   The agent MUST run `just merge` only after the CI run for the last commit of the branch concluded `success` with every job succeeded, because a merge without that result can put a failing commit on `main`. Section 14.7 of `docs/design/tooling.md` gives the procedure, including the case of a fresh branch with the tree of a verified one. `just merge` pushes `main`, and the agent MAY push `main` itself when that push did not happen.
12. **Canadian English and ASCII punctuation.** All prose, including API documentation, commit messages, and recipe help text, uses Canadian English spelling and ASCII punctuation (Section 8 of the writing guide).
13. **Consult the references before inventing a pattern.** Before it uses a design pattern or makes a design choice that the coding standard does not cover, the agent MUST look the topic up in `docs/rust-references.md` (its Section 1.1 gives the steps), read the sources from the highest tier down, and extend the standard in the same change (its Section 16), because a reviewer cannot check code against a rule that does not exist.
14. **Mathematics comes from cited sources.** The code implements the mathematics that the references under `docs/research/` state, under Sections 3.7, 5.4, and 5.5 of the writing guide. Before building on a claim, the agent reads the Open Questions and Unverified Claims section of the reference, because a claim listed there is not established.

   The agent MUST NOT write an original proof or derivation in prose, because nothing verifies it. Each result is cited to a source that proves it, proved in a machine-checked Lean development, or recorded as unverified in that section. When a proof needs Lean and Lean is not installed, the agent installs it or asks the owner to.

   When the agent cannot read a source, it records the source in `docs/research/source-requests.md` and continues, because a missing source MUST NOT block the research. The agent MUST NOT commit anything from `references/`, because the repository has no right to redistribute it.
15. **Code cites no project document.** The agent MUST NOT cite, in a code file, a Markdown file under `docs/`, a section of one, or a rule identifier that one defines, such as `TOOL-14`, because a reader of a published crate does not see the documents. This covers API documentation, comments, `reason` strings, error and panic messages, help and usage text, and configuration files.

   Code also MUST NOT hold project history wording, such as "this version" or a milestone, and it MUST state a reason in plain words where a citation would have carried it. `check-doc-references` finds the citations, and history wording stays a judgement rule.

## Project Status

As of 2026-12-26, the proof of concept is complete: milestones `M1` to `M13` and `M19` to `M27` of `docs/design/poc-plan.md`. `M14` to `M18` moved to the roadmap. The tool `escher` has three commands, which `docs/design/cli.md` specifies:

- `escher info` reports on a signature: its classification, domain, shape parameters, valid colourings, presentations, and Wythoff arrangements.
- `escher render` writes the tiling of a signature to a PNG file, with solid colours, image fills, or the faces of a Wythoff construction. It can draw a hyperbolic tiling as a ring, which the window application cannot yet.
- `escher render-masks` writes the PNG masks that a user paints to make image fills.

They support the compact hyperbolic reflection triangles, the reflection polygons with four to eight corners, the rotation signatures of both, all 17 Euclidean groups, and every spherical signature, with corner orders up to 100. Section 4 of `docs/design/domain.md` gives the exact set and limits, and Section 5.22 of `docs/design/render.md` the domains without masks and image fills.

The window application `escher-gui`, which `just gui` starts, shows the tiling of a signature, typed or chosen from thumbnails, for the same signatures, in its default colouring or in one that the user chooses from previews. It fills the tiles, or the polygons of one or several kinds that the tiles form, with plain colours and with PNG and JPEG pictures that the user places by dragging, and offers previews of the arrangements of the pictures on the polygons. Some polygons take plain colours only. Sliders change the shape of the tiles, for the signatures with shape parameters. It also pans, turns, and zooms the view, switches the hyperbolic model, changes the border, the background, and the shading, undoes and redoes changes, saves the work as a project file and opens it again, keeps recovery copies of unsaved work and offers them after a crash, and exports the tiling, or the masks to paint its pictures over, to PNG files. Section 12 of `docs/design/gui.md` lists the milestones that remain.

`just release-archive` builds an archive with both programs for Linux x86_64, macOS on Apple silicon, or Windows x86_64 (Section 14.10 of `docs/design/tooling.md`). Nothing is released.

| Crate | Purpose | Design document in `docs/design/` |
| --- | --- | --- |
| `escher-cli` | The binary `escher` and its commands | `cli.md` |
| `escher-gui` | The window application, built with Slint | `gui.md` |
| `escher-signature` | Parses, prints, and classifies a signature | `signature.md` |
| `escher-geometry` | Hyperbolic, Euclidean, and spherical geometry over the `glam` types | `geometry.md` |
| `escher-group` | Presentations, coset enumeration, and the low-index search for colourings | `group.md` |
| `escher-domain` | Builds and verifies a fundamental domain with its side pairings | `domain.md` |
| `escher-render` | Renders a tiling per pixel and encodes it as PNG | `render.md` |
| `escher-scene` | Chooses default colours, colourings, and arrangements and builds the fills, for every front end | `scene.md` |
| `escher-project` | Reads and writes the project files of the window application | `project.md` |
| `escher-reference` | Test support: reference arithmetic, signature strategies, and file helpers | `architecture.md` |

These do not exist yet: the parts that the design documents mark with a milestone `H2`, `H4` to `H6`, or `G15`, rendering on the graphics processing unit (GPU), and a Lean development. The map of the bent band and the star exists in `escher-geometry`, but nothing draws with it yet. The agent MUST NOT assume that a planned crate, recipe, file, or tool exists, because code built on something absent cannot work.

A change that alters what exists updates this section in the same short form, with no inventory of tests or files. Progress goes only here, never into a design document.

## Repository Layout

| Path | Contents |
| --- | --- |
| `README.md` | The README, also the readme of every crate |
| `docs/rust-references.md` | The external sources behind the coding standard |
| `docs/design/architecture.md` | The crates, the conventions between them, the owner's decisions (Section 10.1), and the proposed defaults, which stand until the owner changes them (Section 10.2) |
| `docs/design/gui.md` | The design of the graphical user interface (GUI) application, with its planned milestones |
| `docs/design/roadmap.md` | The releases after the proof of concept, and the owner's decisions for them |
| `docs/design/poc-plan.md` | The milestone labels and the unverified statements `UNV-n` |
| `docs/design/tooling.md` | The recipes, hooks, checkers, CI, dependency policy, and container image |
| `docs/research/` | The subject-matter references, the surveys, and the sources to supply |
| `docs/images/` | The images of `README.md`, which `just readme-images` writes, except `window.png`, the image of the window, which `just readme-window` writes |
| `packaging/` | The icon, which `just app-icon` draws, the macOS and Linux desktop files of the release archives, and the licence texts that crates do not ship |
| `references/` | Copyrighted sources that the owner supplies, ignored by git |

Each crate `crates/escher-<name>/` has one integration-test binary in `tests/<name>/`, with `main.rs` and the shared helpers in `common.rs`. `escher-reference` has only `src/lib.rs`.

A change updates this section only when it makes a row false or adds a path whose purpose its name does not tell.

## Technology Decisions

`docs/design/tooling.md` and Section 4 of the coding standard govern the toolchain and the tools. The crates build on stable Rust only. The minimum supported Rust version (MSRV) is 1.99, which `rust-version` in the root `Cargo.toml` declares, and TOOL-5 says when it may change. The licence is GPL-3.0-or-later. Nothing is published without the owner's explicit go-ahead.

The owner's decisions for the product:

- The workspace has several crates, each with one concern.
- The GUI application uses Slint, and its first iteration renders on the CPU.
- Live rendering on the GPU comes in a later release (Section 3 of `docs/design/roadmap.md`). It uses Slang through the crates `slango` and `slang-slint` of the sibling project slang-rust, which are on crates.io.
- The platforms are Linux during development, then macOS and Windows with the first release, then Android and iOS. CI already builds and tests on macOS and Windows, and Section 3.1 of `docs/design/roadmap.md` names what is missing there.
- All rendering is raster and per pixel. Escher has no vector output and no forward rendering path.
- Aperiodic tilings are out of scope for now.

## Development Workflow

1. Start from the section of the design document that covers the change. A new component gets its design document first, on a branch that merges before its code, and mathematics starts from its subject-matter reference (Hard Rule 14).
2. Make the change in a worktree with the document updates of Hard Rule 1, and fix what the checks report.
3. Commit in small commits, each with one group of related changes. The subject line is in the imperative mood, such as `Add the PNG renderer`, and the body says why.
4. Push the branch, and verify it in CI with the procedure of Section 14.7 of `docs/design/tooling.md`. Every CI check is a `just` recipe, so a failure on Linux reproduces in the container with the same command.
5. The agent MUST fix every review finding labelled Important before the merge, because such a finding is a defect that would reach `main`. It lists the deferred nits in its report.
6. Run `just merge BRANCH` from the main checkout. It squash-merges the branch, removes the worktree and the branch, and pushes `main`.

`just hooks-install` installs the git hooks once per clone.

## Validating Changes

Run `just check` before every merge. It needs network access. `just fmt` formats Rust and TOML files. `just --list` shows the narrower recipes, and Section 3.2 of `docs/design/tooling.md` says what each one runs. `just check` leaves out `check-features`, `check-msrv`, `check-clippy-no-debug-assertions`, and `coverage`, which CI runs. Section 14.4 of that document covers failures that need more than fixing what the output names.

A change to a command or an image that `README.md` shows also needs `just readme-images`, or `just readme-window` for the image of the window, with the changed images committed.

When a snapshot test fails because the output change is intended, review and accept it with this command, which no recipe wraps, and commit the `.snap` file:

```sh
cargo insta review
```

When a golden image test fails because the image change is intended, follow Section 14.9 of `docs/design/tooling.md`, which uses `just update-golden`.

This command, which no recipe wraps, prints the largest errors that the accuracy tests measure. A filter such as `-E 'test(wall_through_close)'` selects one test:

```sh
cargo nextest run -p escher-geometry -p escher-domain -p escher-render --no-capture
```

## References

- [RFC2119] Bradner, S., "Key words for use in RFCs to Indicate Requirement Levels", BCP 14, RFC 2119, March 1997, <https://www.rfc-editor.org/info/rfc2119>.
- [RFC8174] Leiba, B., "Ambiguity of Uppercase vs Lowercase in RFC 2119 Key Words", BCP 14, RFC 8174, May 2017, <https://www.rfc-editor.org/info/rfc8174>.
