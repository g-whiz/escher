# Tooling Design

| Field | Value |
| --- | --- |
| Status | Living document |
| Date | 2026-12-27 |
| Applies to | The repository's configuration, recipes, hooks, and continuous integration |

## 1. Scope

This document specifies the `just` recipes, the nextest profile, the git hooks, the custom checkers, the continuous integration (CI) workflows, the cargo-deny policy, publishing readiness, the release archives, and the requirements on the container image.

Section 4 of `docs/rust-coding-standards.md` owns the lint tables, `clippy.toml`, the list of tools with what each one checks, and the exact command lines (Section 4.8). `AGENTS.md` owns the hard rules and the development workflow.

## 2. Requirements Language

Best Current Practice (BCP) 14 defines the key words in this section.

The key words "MUST", "MUST NOT", "REQUIRED", "SHALL", "SHALL NOT", "SHOULD", "SHOULD NOT", "RECOMMENDED", "NOT RECOMMENDED", "MAY", and "OPTIONAL" in this document are to be interpreted as described in BCP 14 [RFC2119] [RFC8174] when, and only when, they appear in all capitals, as shown here.

The labels TOOL-1, TOOL-2, TOOL-3, TOOL-10, TOOL-23, and TOOL-32 are reserved and are not assigned.

### 2.1. Terminology

This document uses the terms of Section 2.2 of `docs/writing-documentation.md` (the writing guide) and of Section 2.2 of `docs/rust-coding-standards.md` (the coding standard), and adds these:

- commit SHA: The full 40-character hexadecimal hash that names one git commit.
- container image: The image, defined outside this repository, from which the development container runs.
- custom checker: A script in this repository that checks one rule of the writing guide, the coding standard, or a design document that no installed tool checks (Section 6).
- development container: The container in which agents work on this repository, run from the container image.
- hook: A git hook that pre-commit installs from `.pre-commit-config.yaml` and runs at a git event, such as a commit.
- hosted runner: A machine that GitHub provides and that runs a CI job.
- image rebuild: A rebuild of the container image from its definition.
- nextest profile: A named set of nextest settings in `.config/nextest.toml`, which a recipe selects with the option `--profile`.
- recipe: A named command in the root `justfile`, run with `just <recipe>`.
- Software Package Data Exchange (SPDX) licence identifier: The standard short name of a licence, such as `GPL-3.0-or-later`, which Cargo's `license` field takes.

## 3. Recipes

### 3.1. Rules

The `justfile` follows Hard Rule 8 of `AGENTS.md` and has four groups:

- `checks`: The checks, their self-tests, and `hooks-install`.
- `rust`: The recipes that change files, run tests, or start the window application, and are not checks.
- `git`: `merge` and `worktree-prune`.
- `release`: The recipes that build, pack, and test a release archive (Section 14.10).

TOOL-6. An agent MUST add each recipe of Section 3.2 with the name, the group, and the membership of `check` that the table gives, and MUST update the table in the same change when one of them has to differ. Agents, hooks, and CI call recipes by name, and a recipe that differs from this table breaks every caller that follows it.

TOOL-7. A recipe that runs a command of Section 4.8 of the coding standard MUST run that command as Section 4.8 gives it, and MUST add only these three things:

1. The option `--profile` with a nextest profile of Section 4.
2. The arguments that Section 4.8 names for the recipe `coverage`.
3. In the recipe `test`, the arguments of the caller.

Two recipes are exceptions. `check-clippy-no-debug-assertions` MUST run the Clippy command with `-p escher-gui` in place of `--workspace --all-targets`, and with `CARGO_PROFILE_DEV_DEBUG_ASSERTIONS=false` in its environment, because `escher-gui` has code only for Windows builds without debug assertions (Section 4 of `docs/design/gui.md`), which `check-clippy` never compiles.

`update-golden` MUST run the command of `test` narrowed to the golden image test of `escher-render`, with `-p escher-render` in place of `--workspace`, that test as the filter of `-E`, and `ESCHER_UPDATE_GOLDEN=1` in its environment, because its purpose is to rewrite the golden files, and a failure of an unrelated test would make it fail after it has written them. It is not part of `check` and verifies nothing, so the narrowing loses no check.

An agent that has to change the command MUST change Section 4.8 in the same change. Two command lines for one check diverge, and an agent that runs the documented command then gets a result different from the recipe's.

The commands of Section 4.8 that run Clippy, build the documentation, run the doctests, run the tests, and measure coverage pass `--workspace` and `--all-features`, so each of them covers every member and the code of every Cargo feature. The coverage report alone leaves out the test support crate `escher-reference` (TEST-15 of the coding standard).

The formatting command of Section 4.8 ends with the list of every Rust file that git tracks or does not ignore. `fmt` and `check-fmt` compute that list with `git ls-files`, and it is part of the command, not an addition.

TOOL-8. The recipe `check` MUST pass in the development container without a hardware graphics processing unit (GPU) and without a display, and MUST NOT run a recipe that needs either. An agent runs `check` before every merge in the container, and CI runs it on a hosted runner that is not required to provide either.

TOOL-9. An agent MUST NOT add a recipe for a tool that the container image does not provide until an image rebuild adds the tool, because the recipe would fail `check` for every agent until then.

TOOL-30. `taplo.toml` MUST set `indent_string = "    "` in its `[formatting]` table and `exclude = ["target/**", ".worktrees/**"]`. `typos.toml` MUST accept each correct word that typos reports in the repository. Otherwise `check-toml` and `check-typos` fail on files that are correct, because taplo by default indents with two spaces, while `.editorconfig` sets four, and it does not read `.gitignore`, so it would check the build directory and every worktree.

`typos.toml` accepts correct text in three forms: patterns in `extend-ignore-re`, identifiers in `[default.extend-identifiers]`, and words in `[default.extend-words]`. An agent adds each new entry in the narrowest form that accepts the correct text, because every wider form stops typos from checking more of the repository:

- A pattern accepts text that is correct only in one context, such as the id of a colouring in a snapshot of `escher info`.
- An identifier accepts a short token that is correct only as a whole, such as mathematical notation.
- A word accepts every occurrence in any case, such as the surname of a cited author.

A document that describes this configuration describes the accepted text instead of spelling it out, because typos checks that document too. No file is excluded from typos.

`typos.toml` sets no locale, and typos then accepts both `colour` and `color`, so `scripts/check-prose` and its word list enforce Canadian spelling (Section 8 of the writing guide).

### 3.2. Recipe Table

"Section 4.8" in this table is Section 4.8 of the coding standard, which gives each command line. "Through `check-rust`" means that `check` runs the recipe as part of `check-rust`.

| Recipe | Group | Runs | In `check` |
| --- | --- | --- | --- |
| `default` | none | `just --list --unsorted` | No |
| `check` | `checks` | The recipes that this table marks (Section 3.3) | Not applicable |
| `check-prose` | `checks` | `scripts/check-prose` (Section 6.6) | Yes |
| `check-shell` | `checks` | `scripts/check-shell` | Yes |
| `check-commit-message` | `checks` | `scripts/check-commit-message` on one file, for the `commit-msg` hook | No |
| `hooks-install` | `checks` | `pre-commit install` | No |
| `merge` | `git` | `scripts/merge-branch`, which squash-merges a branch onto `main` with the subject and body of every commit of the branch in the message, pushes `main`, and deletes the branch on `origin` when its tip there is part of the squash (Section 14.7) | No |
| `worktree-prune` | `git` | `scripts/worktree-prune` | No |
| `fmt` | `rust` | The formatting command of Section 4.8 in the form that changes the files, and `taplo fmt` | No |
| `check-rust` | `checks` | The recipes that this table marks (Section 3.3) | Yes |
| `check-fmt` | `checks` | The formatting command of Section 4.8 | Through `check-rust` |
| `check-clippy` | `checks` | The Clippy command of Section 4.8 | Through `check-rust` |
| `check-clippy-no-debug-assertions` | `checks` | Clippy on `escher-gui` without debug assertions (TOOL-7) | No, the CI job `platforms` runs it on Windows |
| `check-doc` | `checks` | The documentation command of Section 4.8 | Through `check-rust` |
| `check-doctest` | `checks` | The doctest command of Section 4.8 | Through `check-rust` |
| `test` | `rust` | The nextest command of Section 4.8 with the `default` profile and any arguments of the caller, such as `--no-fail-fast` | Through `check-rust` |
| `update-golden` | `rust` | The golden image test of `escher-render`, which writes each image over its committed file (TOOL-7, Section 14.9) | No |
| `readme-images` | `rust` | `scripts/readme-images`, which builds `escher` in release mode and runs each `escher render` and `escher render-masks` command that `README.md` shows in `docs/images/`, and then removes the masks that `README.md` does not show. One render reads `bird.png` there, a source file that no command writes | No |
| `readme-window` | `rust` | The example `window_image` of `escher-gui` in release mode, which writes `docs/images/window.png`. It draws the window in memory, with pictures that it paints itself, so it needs no display. The text uses the fonts of the system, so the file can differ on another machine | No |
| `app-icon` | `rust` | The example `app_icon` of `escher-scene` in release mode, which draws the icon files in `packaging/icon/` (Section 14.10) | No |
| `gui` | `rust` | `cargo run --release --locked -p escher-gui`, which opens the window and needs a display | No |
| `check-deny` | `checks` | The cargo-deny command of Section 4.8 | Through `check-rust` |
| `check-licences` | `checks` | `scripts/collect-licences` for each of the three targets of the release archives (Section 8.1). It builds nothing and keeps no output | Through `check-rust` |
| `check-rust-comments` | `checks` | The comment checker of Section 6.2 | Through `check-rust` |
| `check-doc-headings` | `checks` | The heading checker of Section 6.3 | Through `check-rust` |
| `check-doctest-attributes` | `checks` | The doctest attribute checker of Section 6.4 | Through `check-rust` |
| `check-feature-docs` | `checks` | The feature documentation checker of Section 6.5 | Through `check-rust` |
| `check-workflow-pins` | `checks` | The workflow pin checker of Section 6.8 | Yes |
| `check-doc-references` | `checks` | The document reference checker of Section 6.9 | Yes |
| `check-<checker>-self-test`, one for each custom checker and for `check-commit-message` | `checks` | The self-test of the checker (TOOL-15) | Yes |
| `pack-release-archive-self-test` | `checks` | `scripts/pack-release-archive` on small folders, to check that packing a folder twice gives equal archives and that a symbolic link is refused | Yes |
| `test-archive-icon-self-test` | `checks` | `scripts/test-archive-icon-self-test`, which checks that the icon check of `test-release-archive` accepts the right icon for each system and refuses a missing or wrong icon, a missing or wrong version on Windows, and a folder of an unknown system. It also compares each image in the committed `escher.ico` and `escher.icns` with the PNG file of its size, except the image of 1024 pixels, which has no PNG file, so only its size is checked | Yes |
| `check-typos` | `checks` | The typos command of Section 4.8 | Yes |
| `check-toml` | `checks` | The taplo command of Section 4.8 | Yes |
| `check-workflows` | `checks` | The actionlint command of Section 4.8 | Yes |
| `check-unused-deps` | `checks` | The cargo machete command of Section 4.8 | Through `check-rust` |
| `check-features` | `checks` | The cargo hack command of Section 4.8 for the feature powerset | No, the CI job `ci-only` runs it |
| `check-msrv` | `checks` | The command of Section 4.8 for the minimum supported Rust version (MSRV) | No, the CI job `ci-only` runs it |
| `coverage` | `rust` | The cargo llvm-cov command of Section 4.8 with the `default` profile, which writes the LCOV report `target/lcov.info`. It prints no coverage summary, and it is not a gate | No, the CI job `coverage` runs it |
| `release-archive` | `release` | `scripts/release-archive`, which builds `escher` and `escher-gui` in release mode for the present system and packs them (Section 14.10) | No |
| `pack-release-archive` | `release` | `scripts/pack-release-archive`, which packs one folder of `target/release-archives/` again (Section 14.10) | No |
| `test-release-archive` | `release` | `scripts/test-release-archive`, which checks the checksum of one archive, unpacks it, compares its icon with the files in `packaging/icon/` through `scripts/test-archive-icon`, runs `escher`, and starts `escher-gui` for some seconds. It needs a display. On Windows, the product name and the description in `escher-gui.exe` have to be `Escher`, and its version that in the name of the archive. On macOS, `iconutil` also has to read the icon file. Under X11, the window has to carry the class `escher-gui` and an icon, which needs `xwininfo` and `xprop` (Section 14.2) | No |

`check-commit-message` requires the path of the message file, `pack-release-archive` that of the folder, and `test-release-archive` that of the archive. `merge` requires the branch and passes any further argument to `scripts/merge-branch`. `check-feature-docs` takes the paths of Cargo manifests, and every other custom checker takes the paths of the files to check. Without paths, a checker checks every relevant file (TOOL-14).

### 3.3. Aggregate Recipes

The `justfile` holds the order in which `check` and `check-rust` run their recipes. The checks that do not compile the workspace come first, so that they report first.

`check-workflows` can run in `check` only while the repository has a workflow, because actionlint exits with status 3 when it finds none.

## 4. nextest Profiles

`.config/nextest.toml` defines one profile, `default`, which is the profile of `test` and `coverage`. It sets no `default-filter`, so it selects every test of the workspace.

TOOL-11. A profile MUST NOT retry a failed test, because a retry turns an intermittent failure into a pass, which hides the defect that caused the failure. The `default` profile sets `retries = 0` explicitly.

TOOL-12. A recipe that runs nextest MUST pass when its profile selects no test, because an empty selection is not a test failure, and a workspace can hold no test. Every nextest command of Section 4.8 of the coding standard therefore passes `--no-tests=warn`.

The root `Cargo.toml` sets the optimization levels of the `dev` profile, from which the `test` profile of Cargo inherits. The crates of the workspace build with `opt-level = 1`, because the tests render whole images, which is slow without optimization. Every dependency builds with `opt-level = 0`, which keeps a clean build short. The exception is the dev-dependency `astro-float-num`, at `opt-level = 3` for the reason that Section 11 of `docs/design/geometry.md` states.

## 5. Git Hooks

TOOL-13. A hook of the `pre-commit` stage MUST run only checks that do not compile the workspace. A commit hook that compiles the workspace makes every commit wait for a build, and Clippy, the tests, and the documentation build already run in `check` before every merge and in CI.

These local hooks run in the `pre-commit` stage, each through the recipe of the same name:

| Hook | Runs when |
| --- | --- |
| `check-prose` | A staged Markdown or Rust file changes. It passes the paths of those files to the recipe |
| `check-shell` | The `justfile` or a file under `scripts/` changes |
| `check-fmt` | A staged Rust file changes |
| `check-typos` | Every commit |
| `check-toml` | A staged TOML file changes |
| `check-workflows`, `check-workflow-pins` | A staged file under `.github/` changes |
| `check-doc-references` | A staged file that the checker reads changes, or a Markdown file under `docs/`, because a document can define a new rule identifier (Section 6.9) |

Each of these hooks except `check-prose` runs its recipe on the whole repository. The `pre-commit` stage also runs hooks of the repository `pre-commit-hooks`, pinned to a commit SHA, which check YAML and JSON syntax, file endings, trailing whitespace, merge conflict markers, private keys, and large files. The `commit-msg` hook runs `check-commit-message`, and the `post-merge` hook runs `worktree-prune`.

The Claude Code hook in `.claude/settings.json` runs `scripts/claude-hook-prose` after every edit, which runs `check-prose` on an edited `.md` or `.rs` file inside the repository. On findings, the script exits with status 2, which Claude Code treats as a blocking error. When `check-prose` fails for another reason, such as a Rust file that cannot be lexed because it is only partly edited, the script exits with status 1, which does not block.

The allow list of `.claude/settings.json` holds the commands that Claude Code runs without asking: `just --list`, `just check` and every recipe that it runs, `check-commit-message`, `check-features`, `shellcheck`, and `git status`. It asks before any other recipe, such as `fmt`, `merge`, `check-msrv`, or `coverage`.

## 6. Custom Checkers

A custom checker enforces a rule that can be checked deterministically and that no installed tool checks.

### 6.1. Conventions

TOOL-14. Each custom checker MUST be a script under `scripts/` with a recipe of the same name in the `checks` group. It MUST follow the conventions that the usage text of `scripts/check-prose` states, which are:

- One `path:line: message` line for each finding.
- Exit status 0 without findings, 1 with findings, and 2 when a file cannot be read or the setup is broken, after checking every readable file.
- Usage text on `-h`.

With no paths, the checker checks every relevant file in the git repository, tracked or not ignored. A checker that differs breaks the hooks and the recipes, which rely on these exit statuses to tell a finding from a broken setup.

The one departure is a checker that needs an input to know what to look for, such as the project documents of Section 6.9. It exits with status 2 before it checks any file when that input is missing or unusable.

These files cannot be read, so a checker reports them on standard error, exits with status 2, and still checks the other files:

- A file that is not valid UTF-8. The exception is a Markdown file given to `check-prose`, in which an invalid byte is a finding.
- A Rust file that ends inside a string literal, a raw string literal, a block comment, or a character literal, and, for a checker that reads documentation comments, inside an attribute. A lexer that read the rest of the file as part of the literal would report nothing after it, and the check would pass while it checked nothing there.

Each checker prints every finding and every error message through the helper `emit` of `scripts/rust_lexer.py`, which escapes every character outside printable ASCII, so that a checked file or a file name cannot send a terminal control sequence to the terminal that shows the output. A backslash prints unchanged.

A checker reports a failed git call and a file that cannot be read in its own words, which do not depend on the version of git or on the operating system, because the self-tests fix the exact text of each error. The exception is a failure of `cargo metadata`, whose first error line `check-feature-docs` repeats.

The checkers are written in Python 3 and run with `python3 -I`. Those that read Rust share the lexer `scripts/rust_lexer.py`, which splits Rust source into comments, literals, and other tokens, groups `///` and `//!` comments into the Markdown text that rustdoc reads, and finds fenced code blocks in that text. The lexer never reads a shebang line as a comment.

TOOL-15. Each custom checker MUST have a self-test recipe named after it with the suffix `-self-test`, which `check` runs. The recipe MUST run the checker on at least one input that it accepts and one that it rejects for each rule of the checker, and MUST fail unless the checker gives exactly the expected result. A checker that silently stops finding anything passes `check` while it enforces nothing. The inputs MUST be stored under a name that no checker or other tool reads as a real file, because a failing input stored under its real name would be reported by the checker itself.

The self-test recipes run `scripts/self-test-checker` with the name of the checker. Each case is a directory `scripts/fixtures/<checker>/<case>/`, whose input files carry the suffix `.fixture`. The usage text of the runner describes the files of a case and the placeholders for characters that no committed file may hold. `check-commit-message-self-test` keeps its own inline form.

### 6.2. Comment Checker

| Property | Value |
| --- | --- |
| Script and recipe | `check-rust-comments` |
| Rule | Section 7.2 of the writing guide, and Hard Rule 5 of `AGENTS.md` |
| Reads | Every `.rs` file, including generated files |
| Reports | Every comment other than a `///` comment, a `//!` comment, or a safety comment, and every comment of any kind that contains the word `TODO` or `FIXME` |

A safety comment is a run of `//` line comments on consecutive lines, with nothing else between them, whose first line starts with `// SAFETY:`. The checker reports `SAFETY:` in another case or spacing.

The checker reports every block comment, including `/** */` and `/*! */`, which rustdoc treats as documentation, and every line comment that starts with four slashes. Whether a safety comment sits directly above an `unsafe` block is checked by the lints of Section 4.5 of the coding standard, not by this checker.

TOOL-16. The comment checker MUST find comments by reading Rust tokens, so that it does not report the characters `//` and `/*` inside a string literal, a raw string literal, or a character literal. A checker that reports text inside literals produces findings that no fix can remove.

### 6.3. Heading Checker

| Property | Value |
| --- | --- |
| Script and recipe | `check-doc-headings` |
| Rule | Section 7.3 of the writing guide |
| Reads | The `///` comments of every `.rs` file, outside fenced code blocks |
| Reports | A heading of any level that is not one of the level-one standard headings, including a standard heading with the wrong case or level, a standard heading out of order, and a standard heading that appears twice in one item's documentation |

The checker reads both ATX headings, which start with `#`, and setext headings, which are underlined with `=` or `-`. The `///` comments that precede one item, with only attributes and other comments between them, are one item's documentation.

### 6.4. Doctest Attribute Checker

| Property | Value |
| --- | --- |
| Script and recipe | `check-doctest-attributes` |
| Rule | Section 7.5 of the writing guide |
| Reads | The fenced code blocks in the `///` and `//!` comments of every `.rs` file, and in every file named `README.md`. A path given on the command line that is not named `README.md` is read as Rust |
| Reports | A code block whose attributes include `ignore` or an attribute that starts with `ignore-`, such as `ignore-windows` |

The checker splits the info string of a code block into attributes the way rustdoc does. It splits at commas, spaces, and tabs, reads a double-quoted attribute without its quotes, and reads the text inside braces, such as `{.ignore}`, as a class or a key and not as an attribute.

### 6.5. Feature Documentation Checker

| Property | Value |
| --- | --- |
| Script and recipe | `check-feature-docs` |
| Rule | Section 7.8 of the writing guide |
| Reads | For each workspace member with a library target, its features as `cargo metadata --no-deps --offline` reports them, and the `# Features` section of the `//!` crate-level documentation at the top of its library root |
| Reports | A missing `# Features` section in any library, including a library that has no features, a feature, other than `default`, that the section does not name in a code span, and a code span in the section that looks like a feature name, meaning lowercase letters, digits, `_`, `+`, and `-`, but names no feature of the package |

`cargo metadata` also reports the feature that an optional dependency defines when no feature refers to that dependency with `dep:`. With no paths, the checker checks the workspace of the git repository that contains the current directory.

### 6.6. Prose in API Documentation

`scripts/check-prose` applies to the `///` and `//!` comments of `.rs` files the rules that it applies to Markdown (Section 8 of the writing guide). It reads each run of comments that documents one item as one Markdown document, and it reports each finding at its line in the Rust file.

### 6.7. Moving a Rule to Enforced

TOOL-17. The change that lands a custom checker MUST do all of these in the same change, as Section 3.5 of the writing guide and Section 16 of the coding standard require for a rule that a tool can check:

- Rewrite the "Checked by" statement of the section of the writing guide that the checker enforces to name the checker.
- Add the checker to the table of tools in Section 4.8 of the coding standard.

A document that still calls an enforced rule a judgement rule sends a reviewer to check by hand what a tool checks, which Hard Rule 4 of `AGENTS.md` forbids. A change that extends `scripts/check-prose` also updates Section 8 of the writing guide, which describes what the script checks.

### 6.8. Workflow Pin Checker

| Property | Value |
| --- | --- |
| Script and recipe | `check-workflow-pins` |
| Rule | TOOL-20, the `pull_request_target` part of TOOL-22, and the top-level part of TOOL-19 (Section 7.2) |
| Reads | Every `.yml` and `.yaml` file under `.github/workflows/`, and every `action.yml` and `action.yaml` file under `.github/actions/`. A file named `action.yml` or `action.yaml` is read as a composite action, and any other file as a workflow |
| Reports | In every workflow and composite action, a `uses:` whose reference is not a full 40-character lowercase hexadecimal commit SHA. In every workflow, also the `pull_request_target` event under the top-level `on:` key, a workflow without a top-level `permissions:` key or with an empty one, and a top-level permission other than `read` or `none` |

A local action, whose reference starts with `./`, needs no commit SHA. A `docker://` reference passes only when it is pinned by an `@sha256:` digest.

The checker reads each file line by line and does not use a YAML parser. Its usage text states the forms that it does not read, such as a `uses:` inside a flow mapping, and a workflow written in such a form depends on review.

### 6.9. Document Reference Checker

| Property | Value |
| --- | --- |
| Script and recipe | `check-doc-references` |
| Rule | Section 7.1 of the writing guide, and Hard Rule 15 of `AGENTS.md`, for the citations that a tool can recognize |
| Reads | The project documents, which are the Markdown files under `docs/`, at any depth, tracked or not ignored. Then the whole text of each checked file, which with no paths is every `.rs`, `.toml`, `.yml`, `.yaml`, and `.json` file, the `justfile` at the root, and every file under `scripts/` except the checker's own self-test cases |
| Reports | The path of a project document, its file name alone, a directory under `docs/` that holds one, a section citation, and a rule identifier that a project document defines |

The checker counts these forms as a citation:

- A document path, such as `docs/design/tooling.md`, its file name alone, such as `tooling.md`, and a directory under `docs/` that holds a document, such as `docs/design/`. The directory `docs/` alone is not reported. A match must not continue a longer name.
- The word "Section" or "Sections" in any case, followed by whitespace and a number such as `3` or `3.1`. The checker reports every section citation, also one of an external document, because it cannot tell which document a number belongs to.
- A rule identifier: a prefix that a project document defines, a hyphen, and a number, such as `TOOL-14`. A match must stand alone, so `XTOOL-14`, `TOOL-14x`, and `docs/TOOL-14` are not reported.

The checker keeps no list of prefixes by hand. An identifier is a run of capital letters and digits that starts with a letter, which is its prefix, then a hyphen and a number. On every run, the checker learns the prefix of each identifier that a project document defines in one of these two forms, outside fenced code blocks:

- The identifier alone in the first cell of a table row, such as `| TQ-4 | ... |`.
- A label that starts a paragraph, on a line that follows a blank line, with a full stop and a space after it, such as `CLI-7. ` or, in bold, `**LINT-1.** `.

A list item, a label inside a sentence, and a citation such as `[IR-8]` define no prefix. An identifier whose prefix no document defines, such as `UTF-8`, `SHA-256`, or `RUSTSEC-2026-0441`, is not reported.

The checker exits with status 2 before it checks any file when it runs outside a git repository, when a project document cannot be read, when the repository has no project document, or when no project document defines a rule identifier. The last two errors keep a change in the layout of the documents from turning the check off silently.

Wording about the history of the project is beyond what the checker reads, so it stays a judgement rule.

## 7. Continuous Integration

### 7.1. Workflows and Jobs

`.github/workflows/ci.yml` checks the code, and `.github/workflows/release-archives.yml` builds and tests the release archives. `ci.yml` runs on every push to `main`, on every push to a branch that matches `feature/**`, and on every pull request. A push of a feature branch is how a branch is verified before it merges (Section 14.7). The `pull_request` trigger stays for pull requests from forks (Section 7.2).

Nothing cancels a run of `ci.yml` on `main`, so every commit on `main` keeps its own result. For any other git reference, a new push cancels the earlier run for that reference.

TOOL-18. A workflow MUST run every check through a `just` recipe and MUST NOT run a check command directly. CI then runs the same commands as the development container, so a check that fails in one place has the same command to reproduce it in the other, except a failure that only macOS or Windows shows. Steps that only prepare a runner, such as installing a tool, are not checks.

Every job of `ci.yml` except `platforms` runs on the hosted runner `ubuntu-latest`, Linux x86_64:

| Job | Runs |
| --- | --- |
| `check` | `just check` |
| `ci-only` | `just check-features` and `just check-msrv`, as a matrix of the two recipes |
| `coverage` | `just coverage`, then the upload of `target/lcov.info` as the artifact `coverage-lcov`, which GitHub keeps for 14 days |
| `platforms` | `just check-clippy`, `just check-doctest`, and `just test --no-fail-fast`, as a matrix of the three recipes and the runners `macos-latest` and `windows-latest`, and `just check-clippy-no-debug-assertions` on `windows-latest` only. When a recipe fails, the PNG files under `target/tmp` are uploaded as an artifact, which GitHub keeps for 14 days |

The job `coverage` sets no threshold, so the report informs a reviewer and does not gate a merge. The uploaded report is the only result of the job.

`release-archives.yml` starts only by hand, with `workflow_dispatch`, and has two jobs:

| Job | Runs |
| --- | --- |
| `build` | `just release-archive` on `ubuntu-22.04`, `macos-latest`, and `windows-latest`, then the upload of each archive with its checksum, which GitHub keeps for 14 days |
| `test` | `just test-release-archive` on `ubuntu-22.04`, `ubuntu-latest`, `macos-15`, and `windows-2022`, each with the archive for its system. On Linux, it runs under Xvfb, a virtual X11 display |

CI installs the tools on each runner, because no container image is published for CI to run in. Each job installs only the tools that its recipes need, by one of these routes:

- The stable Rust toolchain, through rustup, which the hosted runners provide.
- actionlint, through an inline step that verifies the downloaded archive against the checksums file of the same release before it extracts the archive.
- Every other tool, through the action `taiki-e/install-action`, which verifies the SHA-256 checksum of each prebuilt binary against the manifest that it carries. The workflow sets `fallback: none`, so the action fails instead of installing a tool by a route that its manifest does not cover.

Every job except `test` compiles `escher-gui`. Each of them on Linux therefore first installs the system packages `libfontconfig1-dev` and `pkg-config` with apt, which verifies packages against the signed index of the distribution. On Linux, `test` installs fontconfig, the X11 libraries that the window needs, Xvfb, and `x11-utils`, which holds `xwininfo` and `xprop`, in the same way. The macOS and Windows jobs install no system package.

Each route installs the latest version that it provides, as the container image does. A tool in CI can therefore have a different version from the same tool in the development container, and a check can pass in one and fail in the other until both have the same version.

The workflows cache nothing, so no file is restored from a cache. The checkout step sets `persist-credentials: false`, so the token is not left in the git configuration of the runner for later steps.

### 7.2. Workflow Security

TOOL-19. A workflow MUST grant its token read access to the repository contents only, at the level of the workflow, and a job that needs more MUST request the extra permission on that job alone. A compromised step can use every permission that the token holds.

`check-workflow-pins` checks the top-level permissions (Section 6.8). Whether a job that requests more needs it is a judgement rule.

TOOL-20. A workflow MUST reference every action, including the actions that GitHub publishes, by a full commit SHA and never by a tag or a branch. The owner of an action can move a tag or a branch to different code, which then runs in every later job without any change to this repository. `check-workflow-pins` enforces this rule.

TOOL-21. A workflow step that downloads a file MUST verify it against a SHA-256 checksum that the upstream publishes and MUST stop the job before the file is used when the checksum differs, as Hard Rule 7 of `AGENTS.md` requires.

A step that installs tools through an action MUST use an action that verifies each download in this way, pinned by commit SHA (TOOL-20), which also pins the manifest of versions and checksums that the action carries. The step MUST configure the action to fail instead of installing by a route that it does not verify.

A file restored from a cache MUST be verified in the same way as a fresh download.

These requirements hold because a tampered file that is not verified runs with the permissions of the job, and a cache can hold a file that an earlier, compromised run stored.

When the upstream publishes no checksum, the step SHOULD record in the workflow the checksum of the file that the agent verified when it wrote the step. A later change in the served file is then detected, even though the first file is trusted on first use.

Whether each step meets TOOL-21 is a judgement rule, because no tool can tell from a workflow which step downloads a file.

TOOL-22. A workflow MUST NOT use the `pull_request_target` event, read a secret, or publish a crate. The workflows need no secret to check code, and a workflow that holds a secret while it runs the code of a pull request exposes that secret to the author of the pull request.

`check-workflow-pins` reports the `pull_request_target` event. The rest of TOOL-22 is a judgement rule.

GitHub gives a run for a pull request from a fork a read-only token and no secrets, so the code of the pull request can neither write to the repository nor read a secret. A push needs write access to the repository, so the push triggers add no way for an outside author to run code in CI.

## 8. Dependency Policy

The file `deny.toml` configures cargo-deny, which Section 4.8 of the coding standard lists with what it owns.

TOOL-24. The licence allow-list of `deny.toml` MUST start with `GPL-3.0-or-later` alone. An agent MUST add any other licence only in the change that adds the first dependency under it, after confirming that the licence is compatible with GPL-3.0-or-later. A licence that no dependency uses widens what a later dependency can bring in without any check failing.

TOOL-25. Every path dependency between workspace members MUST carry a version, and `deny.toml` MUST set `wildcards = "deny"` and `allow-wildcard-paths = false` in its `[bans]` table, because Cargo refuses to package or publish a crate whose path dependency has no version, so without the check a missing version surfaces only at the release. The value `true` is no alternative (Section 4.8 of the coding standard).

TOOL-26. `deny.toml` MUST make the check fail on every security advisory that applies to a dependency that some target or Cargo feature uses, on every duplicate version of a crate, and on every crate from a source other than crates.io, because a policy that only warns enforces nothing. An agent MAY record an exception only for one advisory or one duplicate, with a reason in `deny.toml`.

A duplicate or an unmaintained crate that no change to the workspace can remove is the expected case for an exception. An exception for a duplicate version has the form `skip = [{ crate = "name@version", reason = "..." }]` in the `[bans]` table. Every entry of the `skip` list covers a duplicate that Slint or `astro-float-num` brings. An exception for an advisory has the form `ignore = [{ id = "...", reason = "..." }]` in the `[advisories]` table. Every entry of the `ignore` list covers a crate that Slint brings. All of them are unmaintained crates except `RUSTSEC-2026-0724`, a denial of service in zbus, which the owner accepted because Escher loses at most the changes of the desktop settings on Linux.

TOOL-31. `deny.toml` MUST set `unused-allowed-license = "deny"` in its `[licenses]` table and `unused-ignored-advisory = "deny"` in its `[advisories]` table, because without them cargo-deny only warns about an unused entry, and the lists that TOOL-24 and TOOL-26 keep minimal then grow without any check failing. The `[advisories]` table MUST also set `unmaintained = "all"` and `unsound = "all"`, because the default scope depends on the version of cargo-deny. That of 0.22 leaves out indirect dependencies, so an advisory on one would pass in silence.

cargo-deny leaves dev-dependencies out of the licence check and the duplicate check by default. `deny.toml` sets `include-dev = true` and `multiple-versions-include-dev = true`, so that TOOL-24 and TOOL-26 hold for every dependency. The check covers the dependency graph of every target and every Cargo feature, so a list can cover crates that a build on Linux does not compile.

The allow-list holds `GPL-3.0-or-later` and these licences, each compatible with it as the Free Software Foundation's licence list states [FSF-LIST]:

| Licence | Why it is in the list | Compatibility |
| --- | --- | --- |
| `Apache-2.0` | It satisfies every `MIT OR Apache-2.0` expression | Compatible with version 3 of the GNU GPL |
| `MIT` | `strsim`, which the `clap` feature `suggestions` brings, and the dev-dependency `astro-float-num` carry `MIT` alone | Compatible with the GNU GPL. The list names it the Expat licence |
| `Unicode-3.0` | `unicode-ident` carries `(MIT OR Apache-2.0) AND Unicode-3.0` | Compatible with all versions of the GNU GPL |
| `GPL-3.0-only` | Slint offers it beside two licences of its own, which the list does not allow | Version 3 of the GNU GPL itself. Section 3.1 of `docs/design/roadmap.md` states what it means for the application |
| `BSD-2-Clause` | `arrayref`, through Slint | Compatible with the GNU GPL. The list names it the FreeBSD license |
| `BSD-3-Clause` | `tiny-skia` and `tiny-skia-path`, through Slint | Compatible with the GNU GPL. The list names it the Modified BSD license |
| `Zlib` | `foldhash` and `slotmap`, through Slint | Compatible with the GNU GPL. The list names it the License of ZLib |
| `ISC` | `libloading`, through Slint | Compatible with the GNU GPL |
| `BSL-1.0` | `clipboard-win` and `error-code`, which Slint uses on Windows only | Compatible with the GNU GPL. The list names it the Boost Software License |

`Cargo.lock` holds `flate2` at version 1.1.9. `png` depends on `flate2` and on `miniz_oxide`, and the newest version of `flate2` brings a second version of `miniz_oxide`, which fails the duplicate check of TOOL-26.

A plain `cargo update` moves `flate2` to its newest version and brings the duplicate back. This command, which no recipe wraps, restores the pin:

```sh
cargo update -p flate2 --precise 1.1.9
```

Section 9 of `docs/design/render.md` states why the crate keeps the pin, and its Section 12.3 keeps a `skip` entry in `deny.toml` as the alternative for the owner to decide.

### 8.1. Licence Texts in the Release Archives

`scripts/collect-licences` writes `LICENCES-CRATES.txt`, which lists every crate from crates.io that Cargo links into the two programs for the target, with its licence expression, and then gives their licence texts. Build dependencies and procedural macros, which only run during the build, are left out. Equal texts appear once.

The script takes the licence and notice files at the root of each crate, the whole of a licence folder there, and the copyright notices inside Wayland protocol files, from which code is generated. It skips files whose name starts with `LicenseRef-`, because they are the licences that Slint offers beside the GPL, under which Escher uses it. A crate that needs anything else has an entry in `packaging/licences/packages.json` for one exact version, with these keys:

| Key | Names |
| --- | --- |
| `add` | Texts from `packaging/licences/`, for a crate that ships none or lacks one for a part of its contents |
| `nested` | Licence files deeper in the crate, which the script includes |
| `ignored` | Licence files deeper in the crate, which the script leaves out, each with the reason |

The script exits with status 1 in these cases:

- A linked crate has no licence file at its root or in a licence folder there, and none under `add`.
- A crate holds a nested licence file that `packages.json` does not name, or lacks one that it names.
- `packages.json` names another version of a linked crate than the linked one.

`just check-licences` runs it for all three targets, so a dependency update that causes one of these failures fails `just check`.

The script cannot tell when a part of a crate, such as an embedded font, has a licence of its own but no licence file that points to it. An agent checks that by hand for each new crate.

The project does not use cargo-about for this. In a trial, version 0.9.3 gave a generic text without the copyright line for crates that ship a licence file, such as `libm`, `dpi`, and the `windows` crates.

An agent that has to add a text takes it from the upstream repository of the crate at the version in `Cargo.lock`, stores it in `packaging/licences/`, and names it in `packages.json`. After an update of such a crate, it compares the text with the upstream one before it changes the version there.

## 9. Publishing Readiness

This section defines how the repository is kept ready to publish a crate. Whether a crate is published is outside this document.

TOOL-4. The `[workspace.package]` table MUST declare the `license` field as the SPDX licence identifier `GPL-3.0-or-later`, the `rust-version` field as `1.99`, the `repository` field as the address of the repository on GitHub, and the `readme` field as the root `README.md`. Every member MUST inherit these fields from the workspace instead of setting its own, because a member with its own value can disagree with the licence that cargo-deny checks and with the MSRV that Clippy reads.

TOOL-5. An agent MUST NOT change `rust-version` except in a change whose stated purpose is to raise it, and that change updates TOOL-4, `README.md`, and Technology Decisions of `AGENTS.md`. The MSRV is a promise to users (DEP-4 of the coding standard), and a raise hidden in another change breaks their builds without notice.

TOOL-27. Every published crate MUST carry the metadata fields that the row of `clippy::cargo_common_metadata` in Section 4.5 of the coding standard lists, inheriting those that TOOL-4 places in `[workspace.package]` and setting `description`, `keywords`, and `categories` itself. Every member that is never published MUST set `publish = false`, because Clippy reports a missing field on every member that does not set `publish = false`, so the check fails until the metadata is complete.

Packaging one crate that depends on a member that is not published yet fails, while `cargo package --workspace` succeeds.

## 10. Container Image Requirements

TOOL-28. An agent MUST make each change to the container image in the repository that defines it. The first change in this repository after an image rebuild that adds or removes a tool MUST update the status of the tool in Section 4.8 of the coding standard. A document that calls an installed tool missing leaves its rules as judgement rules that a reviewer checks by hand. A document that calls a missing tool installed leads an agent to build on it.

TOOL-29. The container image MUST provide these, because the recipes of Section 3.2 run them:

- Every tool that Section 4.8 of the coding standard lists.
- The stable toolchain as the default, which is the only toolchain that the recipes use apart from that of `check-msrv` (DEP-4 of the coding standard).
- The component llvm-tools of the stable toolchain, which cargo llvm-cov needs.
- `pkg-config` and the development files of fontconfig, which the build of `escher-gui` needs.
- GitHub's Secure Shell (SSH) host keys in the user's known hosts file, so that git can verify GitHub when it pushes.

The image is not required to provide a toolchain for the declared `rust-version` (Section 14.3).

## 12. Open Questions

Each row is a question that this document leaves open. The design document in the third column answers it, and the change that answers it removes the row.

An assumption to confirm takes a row here too, and the section that relies on it cites its identifier. An identifier is never reused, so the next question takes TQ-12 and the next assumption TA-11.

| Identifier | Question | Owning design document |
| --- | --- | --- |
| TQ-4 | How is a release carried out: which recipe publishes, in which order the crates are published, and where the crates.io token is kept outside the repository? | This document |
| TQ-6 | How does each published crate carry the text of its licence, which the GPL requires to accompany the work, given that Cargo does not package the root `LICENSE` when a manifest sets only the `license` field? | This document |
| TA-10 | Windows 10 is the lowest version on which the programs run, because the Rust standard library needs it. No source was read | This document, Section 14.3 |
| TQ-11 | Some tests are split or use small inputs for a reason that does not apply, because the owner withdrew `DEC-5` of `docs/design/architecture.md`. They are the single cases of Section 10.1 of `docs/design/group.md`, the integration test of `escher-domain` that checks the side order of `22` alone, one case of its test of the side orders of the spherical domains, and the integration tests of `escher-cli` that run one signature or one argument order of a table test on their own. They stay because they cost nothing. Should they be merged into their table tests? | `docs/design/group.md`, `docs/design/domain.md`, and `docs/design/cli.md` |

## 13. Security Considerations

These risks remain after the rules of Sections 6 to 8:

- A new dependency's build script and procedural macros run on the first build that includes them, with the permissions of the developer or the job, before any reviewer has read them. cargo-deny finds only vulnerabilities that are already published.
- A checksum that comes from the same host as the file, as that of actionlint does, proves integrity but not origin, so an attacker who controls that host can replace both.
- CI installs the latest version of each tool, so a new release of a tool runs in CI before anyone here has reviewed it.
- A pinned commit of an action, with the checksum manifest that it carries, is as trustworthy as the review it received when it was pinned.
- `check-deny` fetches the advisory database on every run, so a tampered database could hide an advisory.
- `scripts/check-commit-message` and the external tools that the recipes run print their output without the escaping of Section 6.1.

## 14. Operational Considerations

### 14.2. Environment Variables

This table lists every environment variable that the recipes, the hooks, or the checks read, except two variables of the snapshot library `insta`, which Section 8.2 of `docs/design/cli.md` covers with the behaviour of the others.

| Variable | Read by | Default and behaviour when unset |
| --- | --- | --- |
| `CARGO_BUILD_WARNINGS` | Cargo, in the commands of Section 4.8 of the coding standard | The recipes set it to `deny` for those commands. Outside them it is unset, and Cargo reports warnings without failing. |
| `CLAUDE_PROJECT_DIR` | The hook in `.claude/settings.json` | Set by Claude Code. The hook does not run outside it. |
| `CI` | `insta`, in the snapshot tests that `test` and `coverage` run | Not CI. A failing snapshot test then writes a `.snap.new` file beside the committed snapshot, for review with `cargo insta review`. In CI, it writes no file. |
| `INSTA_UPDATE` | `insta` | `auto`, as the row of `CI` describes. No recipe or workflow sets it. |
| `INSTA_FORCE_PASS` | `insta` | False. No recipe, hook, or workflow sets it (CLI-12 of `docs/design/cli.md`). |
| `INSTA_WORKSPACE_ROOT` | `insta` | `insta` finds the workspace root with `cargo metadata`, through the `cargo` that `CARGO` names. |
| `ESCHER_UPDATE_GOLDEN` | The golden image tests of `escher-render` | Unset. A golden image test compares its rendering with the committed file. Only the recipe `update-golden` sets it, to `1`, and the test then writes its rendering over the committed file (Section 14.9). |
| `SLINT_BACKEND` | `escher-gui`, which the recipe `gui` starts | Unset. The application then takes the renderer that Section 10 of `docs/design/gui.md` names. |
| `XDG_STATE_HOME` and `HOME`, or `LOCALAPPDATA` on Windows | `escher-gui`, which the recipe `gui` starts | They give the recovery folder, as Section 6.8.1 of `docs/design/gui.md` describes. `test-release-archive` sets them to a temporary folder. |
| `ESCHER_TEST_RECOVERY_FOLDER` | The window tests of `escher-gui` | Unset. Only one test sets it, for the second program that it starts and kills. |
| `CARGO_HOME` | `release-archive` | `~/.cargo`. The recipe replaces this path in the programs, so that they do not name a folder of the machine that built them. |
| `CARGO_TARGET_DIR` | `release-archive` | `target`. The recipe takes the built programs from there. The archives always go to `target/release-archives/`. |
| `CARGO_ENCODED_RUSTFLAGS` | Cargo, in `release-archive` | The recipe sets it for its build, so `RUSTFLAGS` has no effect there. |
| `DISPLAY` and `WAYLAND_DISPLAY` | `test-release-archive` on Linux | They name the display of the window. When `WAYLAND_DISPLAY` is set, the script says that it did not check the name and the icon of the window, because Wayland does not show them to other programs. |
| `MACOSX_DEPLOYMENT_TARGET` | The build of `release-archive` on macOS | The recipe always sets it to `11.0`, and also writes it into `Info.plist`. |

### 14.3. Platforms and Minimum Supported Rust Version

`just check` runs on Linux x86_64, in the development container and in CI. CI also runs Clippy, the doctests, and the tests on macOS with Apple silicon and on Windows (Section 7.1). Nothing runs on an Intel Mac.

The release archives (Section 14.10) are meant for these systems:

| Archive | Lowest system | Basis | Tested on |
| --- | --- | --- | --- |
| Linux x86_64 | A distribution with glibc 2.35 | The build runs on Ubuntu 22.04, which has this version | Ubuntu 22.04 and `ubuntu-latest`, under X11 only |
| macOS on Apple silicon | macOS 11.0 | `MACOSX_DEPLOYMENT_TARGET` | macOS 15 |
| Windows x86_64 | Windows 10 | An assumption (TA-10) | Windows Server 2022 |

On Linux, the window loads fontconfig and the libraries of X11 or Wayland and of xkbcommon from the system when it starts, and `libdbus-1` for the file dialogs (Section 10 of `docs/design/gui.md`). A desktop usually has them. The Windows programs link the C runtime statically, so that they do not need the Visual C++ runtime.

Nobody has verified these:

- Windows 10 and 11, and a Windows system without the Visual C++ runtime.
- macOS 11 to 14.
- Wayland, with the program of the archive, and whether a desktop shows the icon once `share/` is copied (Section 14.10). Only a locally built release program was tried, on a headless sway, where its window had the application id `escher-gui`.
- How the icon looks in Finder, the Dock, Explorer, and the Windows taskbar.
- Starting the programs from Finder or Explorer, the file dialogs, and what Gatekeeper and SmartScreen do with a downloaded archive.

cargo hack always uses the rustup toolchain named exactly like `rust-version` (TOOL-4), and installs it with rustup when it is missing, even when the installed stable toolchain is a later patch release. The first run of `check-msrv` on a machine therefore downloads a toolchain and needs network access.

The root `.gitattributes` makes git check out every text file with LF line endings, whatever the `core.autocrlf` setting of the clone, because CRLF line endings break a script or a recipe that reads a file line by line.

### 14.4. Failing Checks

A failing recipe prints what is wrong. This table lists the failures that need more than fixing what the output names:

| Recipe | A failure means | What the developer does |
| --- | --- | --- |
| `check-fmt`, `check-toml` | A file is not formatted. `check-fmt` and `fmt` also fail when `git ls-files` fails or lists no Rust file | Runs `just fmt`. For a failed listing, runs the recipe inside the git checkout of the repository |
| `check-clippy`, `check-clippy-no-debug-assertions`, `check-doc`, `check-doctest` | A lint fired, or a doctest failed | Follows Section 4.4 of the coding standard and the lint's row in Section 4.5 |
| `check-deny` | The exit status is the sum of 1 for advisories, 2 for bans, 4 for licences, and 8 for sources | Replaces or upgrades the dependency, or records an exception that TOOL-24 or TOOL-26 permits |
| A custom checker | Exit status 1 is a broken rule at each reported `path:line`. Exit status 2 is a file that cannot be read or a broken setup (Section 6.1) | For status 1, fixes the text as the rule that Section 6 names requires. For status 2, fixes the file or the setup that the message names |
| `check-doc-references` | As for every custom checker. Exit status 2 can also mean that no document defines a rule identifier (Section 6.9) | For status 1, removes the citation and states what the code needs on its own terms. For status 2, restores the documents under `docs/` |
| The self-test of a checker | A case gave a different output or exit status from the expected one | Fixes the checker, or, when the change to its behaviour is intended, the expected files of the case |
| `check-typos` | typos found a spelling mistake | Fixes the word, or accepts a correct word in `typos.toml` (TOOL-30) |
| `check-features`, `check-msrv` | A feature combination does not compile, or the code needs a newer toolchain than `rust-version` | Fixes the code, or raises `rust-version` under TOOL-5 |
| `check-licences` | Exit status 1 is a licence text that is missing or not accounted for in `packages.json`. Exit status 2 is a failure of cargo, such as a download without network access, or a file that cannot be read | For status 1, follows Section 8.1. For status 2, fixes what the message names |
| `pack-release-archive-self-test` | Packing a folder twice gave different archives, or a symbolic link was packed | Fixes `scripts/pack-release-archive` |
| `test-archive-icon-self-test` | A line that starts with `FAIL packaging/icon` means that the committed icon files do not match each other. Any other `FAIL` line means that `scripts/test-archive-icon` crashed or gave the wrong exit status | For the icon files, runs `just app-icon`. Otherwise, fixes `scripts/test-archive-icon` |
| `release-archive` | The build failed, the licence texts are incomplete as for `check-licences`, the toolchain lacks the licence file of the standard library, or no archive is defined for the system | For the licence texts, follows the row of `check-licences`. For the toolchain, installs the one that rustup provides |

Clippy can report a `clippy::cargo_common_metadata` warning again after the manifest has been fixed, because it replays its cached result until a source file of the crate changes. The developer then updates the modification time of a source file of the crate, or cleans the build output of the crate, and runs the check again.

A check that passes in the development container and fails in CI, or the reverse, can come from a difference in tool versions (Section 7.1). The developer compares the version in the log of the job with the version in the container before changing the code.

A job that GitHub cancelled before any step ran, with the annotation "The job was not acquired by Runner of type hosted even after multiple attempts", did not fail because of the change. Neither did a macOS job that was cancelled in the queue because no runner was free. The developer reruns only that job and judges the change by the result of the rerun.

### 14.6. Network Access

`just check` needs network access. `check-deny` fetches the advisory database from <https://github.com/RustSec/advisory-db> on every run, and fails with exit status 1 when it cannot. With a database already cached, `cargo deny --offline check` works without network access. `check-licences` reads the crates of all three release targets, so Cargo downloads those that the machine does not have yet.

### 14.7. Verifying and Merging a Branch

The project opens no pull requests, so a push of the branch is what runs CI on it. The agent follows these steps:

1. It pushes the branch with a plain push, which starts one run for the last commit of the branch.
2. It reads the run for that exact commit from the run itself, with these commands, in which `<branch>` and `<id>` are placeholders. The first prints the identifier, status, conclusion, and commit of the latest run of `ci.yml` for the branch, and the second prints each job of the run with its conclusion:

   ```sh
   gh run list --workflow ci.yml --branch <branch> --limit 1 --json databaseId,status,conclusion,headSha
   gh run view <id> --json jobs
   ```

3. It runs `just merge <branch>` only when the run's `headSha` is the last commit of the branch, its conclusion is `success`, and every job succeeded.

The agent never reads the exit status of a command whose output is piped into another program. The exit status of a pipeline is the status of its last program, so it says nothing about the run, and a merge that relies on it can put a failing commit on `main`. A job cancelled for lack of a runner is rerun, as Section 14.4 states, and the merge waits for the rerun.

`just merge` builds the message of the squashed commit from every commit of the branch. A branch with several work-in-progress commits is therefore merged through a fresh branch, which rewrites no pushed history.

The agent creates the fresh branch from `main` with the identical tree of the verified branch as one commit with the final message, and runs `just merge` on it. The fresh branch holds the tree that CI verified only when the verified branch contains the current `main`.

With this procedure, the branch that was pushed for CI stays on `origin`, because `just merge` deletes only the branch that it merges. Its local branch and worktree count as squash-merged once `main` holds its tree, so `just worktree-prune` removes them.

### 14.8. Copyrighted Source Material

The directory `references/` at the root of the repository holds copyrighted source material, such as the papers and books that a subject-matter reference under `docs/research/` cites. `.gitignore` ignores it, and nothing in it is ever committed, because the repository has no right to redistribute that material.

### 14.9. Updating Golden Images

A golden image test that fails under `test` writes the rendered image and an image of the differences under the directory that `CARGO_TARGET_TMPDIR` names, inside `target/` (Section 8.4 of `docs/design/render.md`). For a failure on macOS or Windows, both are in the artifact of the job (Section 7.1). All systems compare with the same committed files, so an image that fails on one system only is no reason to update them. The developer follows these steps:

1. Opens the rendered image and the difference image, and decides whether the change to the image is intended.
2. When it is not intended, fixes the code and runs `just test` again.
3. When it is intended, runs `just update-golden` and inspects the new files.
4. Runs `just test`, which compares with the new files, and commits the changed PNG files with the change that caused them, saying in the commit message why the images changed.

The developer never edits a golden file by hand and never sets `ESCHER_UPDATE_GOLDEN` in another recipe, a hook, or a workflow (TEST-14 of the coding standard).

### 14.10. Release Archives

A release archive holds both programs for one system and the licence texts: `LICENSE.txt` of Escher, `LICENCES-CRATES.txt` (Section 8.1), and `LICENCES-RUST.html` of the Rust standard library. `SOURCE.txt` gives the address of the source code and the time of the commit that was built, but not the commit itself. The archive is a `.zip` file for Windows and a `.tar.gz` file otherwise, with its SHA-256 checksum in a file beside it.

The icon lies in a different place for each system:

- Linux: `share/icons/hicolor/`, in eight sizes, beside the desktop file `share/applications/escher-gui.desktop`. For an entry in the menu of the desktop, the user copies `share` into `~/.local/` and puts `escher-gui` on `PATH`.
- macOS: `Contents/Resources/escher.icns` in the bundle `Escher.app`, which is the window application.
- Windows: inside `escher-gui.exe`, with version information. `escher.exe` has neither.

The files in `packaging/icon/` are committed, so a build does not draw them. `just app-icon` draws them again after a change to `crates/escher-scene/examples/app_icon.rs`. No check compares them with the example.

`just release-archive` leaves the folder that it packed in `target/release-archives/`. Until the folder is complete, its name ends in `.partial`. After a change in the complete folder, such as signing a program, this command packs it again and replaces the archive and its checksum. The next `just release-archive` for the same version and system deletes the folder, with everything signed in it:

```sh
just pack-release-archive target/release-archives/<folder>
```

The entries of an archive are sorted and carry the time in `SOURCE.txt`, so packing an unchanged folder again gives an equal archive. No job builds an archive twice to compare the programs in it.

No program is signed with a key. `Escher.app` has only an ad hoc signature, because macOS on Apple silicon runs only signed code [APPLE-ADHOC]. Section 3.1 of `docs/design/roadmap.md` covers signing.

## 15. References

- [APPLE-ADHOC] Apple, release notes of macOS 11.0.1 on universal apps, title and date not recorded, accessed December 2026, <https://developer.apple.com/documentation/macos-release-notes/macos-big-sur-11_0_1-universal-apps-release-notes>.
- [FSF-LIST] Free Software Foundation, "Various Licenses and Comments about Them", section "GPL-Compatible Free Software Licenses", <https://www.gnu.org/licenses/license-list.html>.
- [RFC2119] Bradner, S., "Key words for use in RFCs to Indicate Requirement Levels", BCP 14, RFC 2119, March 1997, <https://www.rfc-editor.org/info/rfc2119>.
- [RFC8174] Leiba, B., "Ambiguity of Uppercase vs Lowercase in RFC 2119 Key Words", BCP 14, RFC 8174, May 2017, <https://www.rfc-editor.org/info/rfc8174>.
