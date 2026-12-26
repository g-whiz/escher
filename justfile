set positional-arguments
set shell := ["bash", "-euo", "pipefail", "-c"]


# List the available recipes
default:
    @just --list --unsorted

# Run every check: prose, shell, the self-tests of the checkers, spelling, TOML formatting, workflows, references to project documents, and the Rust checks
[group('checks')]
check: check-prose check-shell check-commit-message-self-test check-prose-self-test check-rust-comments-self-test check-doc-headings-self-test check-doctest-attributes-self-test check-feature-docs-self-test check-workflow-pins-self-test check-doc-references-self-test pack-release-archive-self-test test-archive-icon-self-test check-typos check-toml check-workflows check-workflow-pins check-doc-references check-rust

# Check the prose of Markdown files and of Rust documentation comments in the given files, or in every Markdown and Rust file when none are given
[group('checks')]
[no-cd]
[no-exit-message]
check-prose *paths:
    @python3 -I "{{ justfile_directory() }}/scripts/check-prose" "$@"

# Check that the prose checker reports exactly the expected findings on its fixtures
[group('checks')]
check-prose-self-test:
    @python3 -I scripts/self-test-checker check-prose

# Run shellcheck on every shell script and on the shell inside every recipe
[group('checks')]
check-shell:
    @scripts/check-shell

# Check a commit message file for attribution, non-ASCII text, and subject format
[group('checks')]
[no-cd]
[no-exit-message]
check-commit-message file:
    @python3 -I "{{ justfile_directory() }}/scripts/check-commit-message" "$1"

# Check that the commit message checker accepts a clean message and rejects attribution
[group('checks')]
check-commit-message-self-test:
    #!/usr/bin/env bash
    set -euo pipefail
    work="$(mktemp -d)"
    trap 'rm -rf -- "${work}"' EXIT
    printf 'Add the PNG renderer\n\nThe body says why.\n' >"${work}/good"
    printf 'Add the PNG renderer\n\nCo-Authored-By: Someone <someone@example.com>\n' >"${work}/bad"
    python3 -I scripts/check-commit-message "${work}/good"
    if python3 -I scripts/check-commit-message "${work}/bad" >/dev/null; then
        printf 'check-commit-message accepted an attribution line\n' >&2
        exit 1
    fi
    printf 'check-commit-message self-test passed\n'

# Check that Rust source holds only API documentation and safety comments, in the given files or in every Rust file when none are given
[group('checks')]
[no-cd]
[no-exit-message]
check-rust-comments *paths:
    @python3 -I "{{ justfile_directory() }}/scripts/check-rust-comments" "$@"

# Check that the Rust comment checker reports exactly the expected findings on its fixtures
[group('checks')]
check-rust-comments-self-test:
    @python3 -I scripts/self-test-checker check-rust-comments

# Check the names and order of the headings in item documentation, in the given files or in every Rust file when none are given
[group('checks')]
[no-cd]
[no-exit-message]
check-doc-headings *paths:
    @python3 -I "{{ justfile_directory() }}/scripts/check-doc-headings" "$@"

# Check that the heading checker reports exactly the expected findings on its fixtures
[group('checks')]
check-doc-headings-self-test:
    @python3 -I scripts/self-test-checker check-doc-headings

# Check that no documentation code block is marked ignore, in the given files or in every Rust file and README.md when none are given
[group('checks')]
[no-cd]
[no-exit-message]
check-doctest-attributes *paths:
    @python3 -I "{{ justfile_directory() }}/scripts/check-doctest-attributes" "$@"

# Check that the doctest attribute checker reports exactly the expected findings on its fixtures
[group('checks')]
check-doctest-attributes-self-test:
    @python3 -I scripts/self-test-checker check-doctest-attributes

# Check that crate-level documentation names every Cargo feature, for the given manifests or for the workspace when none are given
[group('checks')]
[no-cd]
[no-exit-message]
check-feature-docs *manifests:
    @python3 -I "{{ justfile_directory() }}/scripts/check-feature-docs" "$@"

# Check that the feature documentation checker reports exactly the expected findings on its fixtures
[group('checks')]
check-feature-docs-self-test:
    @python3 -I scripts/self-test-checker check-feature-docs

# Check every GitHub Actions workflow with actionlint
[group('checks')]
check-workflows:
    actionlint

# Check that every workflow and composite action pins each action to a full commit SHA, and that every workflow grants read access only and avoids pull_request_target, in the given files or in every one when none are given
[group('checks')]
[no-cd]
[no-exit-message]
check-workflow-pins *paths:
    @python3 -I "{{ justfile_directory() }}/scripts/check-workflow-pins" "$@"

# Check that the workflow pin checker reports exactly the expected findings on its fixtures
[group('checks')]
check-workflow-pins-self-test:
    @python3 -I scripts/self-test-checker check-workflow-pins

# Check that code and configuration cite no project document, section, or rule identifier, in the given files or in every Rust, TOML, YAML, and JSON file, the justfile, and every file under scripts/ except the cases of this checker when none are given
[group('checks')]
[no-cd]
[no-exit-message]
check-doc-references *paths:
    @python3 -I "{{ justfile_directory() }}/scripts/check-doc-references" "$@"

# Check that the document reference checker reports exactly the expected findings on its fixtures
[group('checks')]
check-doc-references-self-test:
    @python3 -I scripts/self-test-checker check-doc-references

# Install the pre-commit, commit-msg, and post-merge git hooks
[group('checks')]
hooks-install:
    pre-commit install

# Squash-merge BRANCH onto main from the main checkout, remove its worktree and branch, then push main
[group('git')]
merge BRANCH *ARGS:
    @scripts/merge-branch "$@"

# Remove the worktrees and branches that are already squash-merged into main
[group('git')]
worktree-prune:
    @scripts/worktree-prune

# Format the Rust code of the workspace, every Rust file that git tracks or does not ignore, which includes the files that a crate pulls in with include!, and every TOML file
[group('rust')]
fmt:
    #!/usr/bin/env bash
    set -euo pipefail
    listing="$(mktemp)"
    trap 'rm -f "${listing}"' EXIT
    if ! git ls-files -z --cached --others --exclude-standard -- '*.rs' >"${listing}"; then
        printf '%s\n' "fmt: git ls-files failed, so the Rust files that a crate pulls in with include! cannot be listed." >&2
        exit 1
    fi
    files=()
    while IFS= read -r -d '' file; do
        if [[ -f "${file}" ]]; then
            files+=("${file}")
        fi
    done <"${listing}"
    if [[ "${#files[@]}" -eq 0 ]]; then
        printf '%s\n' "fmt: git ls-files listed no Rust file, so the Rust files that a crate pulls in with include! cannot be listed." >&2
        exit 1
    fi
    cargo fmt --all -- "${files[@]}"
    taplo fmt

# Run the Rust checks: comments, headings, doctest attributes, feature documentation, formatting, unused and denied dependencies, licence texts, Clippy, documentation, doctests, and tests
[group('checks')]
check-rust: check-rust-comments check-doc-headings check-doctest-attributes check-feature-docs check-fmt check-unused-deps check-deny check-licences check-clippy check-doc check-doctest test

# Check that the Rust code of the workspace and every Rust file that git tracks or does not ignore, which includes the files that a crate pulls in with include!, is formatted
[group('checks')]
check-fmt:
    #!/usr/bin/env bash
    set -euo pipefail
    listing="$(mktemp)"
    trap 'rm -f "${listing}"' EXIT
    if ! git ls-files -z --cached --others --exclude-standard -- '*.rs' >"${listing}"; then
        printf '%s\n' "check-fmt: git ls-files failed, so the Rust files that a crate pulls in with include! cannot be listed." >&2
        exit 1
    fi
    files=()
    while IFS= read -r -d '' file; do
        if [[ -f "${file}" ]]; then
            files+=("${file}")
        fi
    done <"${listing}"
    if [[ "${#files[@]}" -eq 0 ]]; then
        printf '%s\n' "check-fmt: git ls-files listed no Rust file, so the Rust files that a crate pulls in with include! cannot be listed." >&2
        exit 1
    fi
    cargo fmt --all --check -- "${files[@]}"

# Run Clippy on every target and feature of the workspace, failing on any warning
[group('checks')]
check-clippy:
    CARGO_BUILD_WARNINGS=deny cargo clippy --workspace --all-targets --all-features

# Run Clippy on escher-gui without debug assertions, as in a release build, failing on any warning, which on Windows covers the code that replaces the console
[group('checks')]
check-clippy-no-debug-assertions:
    CARGO_PROFILE_DEV_DEBUG_ASSERTIONS=false CARGO_BUILD_WARNINGS=deny cargo clippy -p escher-gui --all-features

# Build the API documentation of the workspace, failing on any rustdoc warning
[group('checks')]
check-doc:
    CARGO_BUILD_WARNINGS=deny cargo doc --workspace --no-deps --all-features

# Run the doctests of the workspace
[group('checks')]
check-doctest:
    CARGO_BUILD_WARNINGS=deny cargo test --doc --workspace --all-features

# Run the tests of the workspace, passing any further arguments, such as --no-fail-fast, to cargo nextest run
[group('rust')]
test *args:
    CARGO_BUILD_WARNINGS=deny cargo nextest run --workspace --all-features --profile default --no-tests=warn "$@"

# Overwrite each committed golden PNG file with the image that its test renders, by running the golden-image test of escher-render with ESCHER_UPDATE_GOLDEN=1
[group('rust')]
update-golden:
    ESCHER_UPDATE_GOLDEN=1 CARGO_BUILD_WARNINGS=deny cargo nextest run -p escher-render --all-features --profile default --no-tests=warn -E 'test(=images::golden_images_match_the_committed_files)'

# Build escher in release mode and write into docs/images/ the image of each escher render command that the README shows
[group('rust')]
readme-images:
    scripts/readme-images

# Draw the window of escher-gui with four painted birds on its tiles into docs/images/window.png, which needs no display and takes its letters from the fonts of the system
[group('rust')]
readme-window:
    cargo run --release --locked -p escher-gui --example window_image -- docs/images/window.png

# Draw the icon of Escher into packaging/icon/, as PNG files and as the icon files of Windows and macOS
[group('rust')]
app-icon:
    cargo run --release --locked -p escher-scene --example app_icon -- packaging/icon

# Build the window application escher-gui in release mode and start it
[group('rust')]
gui:
    cargo run --release --locked -p escher-gui

# Check licences, security advisories, duplicate crates, and crate sources with cargo-deny, which needs network access
[group('checks')]
check-deny:
    cargo deny check

# Check that every crate in the release archives has its licence texts, for each of the three release targets, which needs network access and builds nothing
[group('checks')]
check-licences:
    #!/usr/bin/env bash
    set -euo pipefail
    work="$(mktemp -d)"
    trap 'rm -rf -- "${work}"' EXIT
    for target in x86_64-unknown-linux-gnu aarch64-apple-darwin x86_64-pc-windows-msvc; do
        python3 -I scripts/collect-licences "${target}" "${work}/${target}.txt" escher-cli escher-gui
    done

# Check that packing a folder twice gives equal archives, and that a symbolic link is refused
[group('checks')]
pack-release-archive-self-test:
    #!/usr/bin/env bash
    set -euo pipefail
    work="$(mktemp -d)"
    trap 'rm -rf -- "${work}"' EXIT
    for name in escher-linux-test escher-windows-test; do
        folder="${work}/${name}"
        mkdir "${folder}"
        printf 'Source time: 2026-01-02T03:04:05Z\n' >"${folder}/SOURCE.txt"
        printf 'program\n' >"${folder}/escher"
        python3 -I scripts/pack-release-archive "${folder}" >/dev/null
        cat "${folder}".*.sha256 >"${work}/first"
        touch -d 2001-01-01 "${folder}/escher"
        python3 -I scripts/pack-release-archive "${folder}" >/dev/null
        cmp "${work}/first" "${folder}".*.sha256
        ln -s escher "${folder}/link"
        if python3 -I scripts/pack-release-archive "${folder}" 2>/dev/null; then
            printf 'pack-release-archive accepted a symbolic link\n' >&2
            exit 1
        fi
    done
    printf 'pack-release-archive self-test passed\n'

# Check that the archive test refuses a missing or wrong icon or version, and that the committed icon files match each other
[group('checks')]
test-archive-icon-self-test:
    @python3 -I scripts/test-archive-icon-self-test

# Check every file of the repository for spelling mistakes
[group('checks')]
check-typos:
    typos

# Check that every TOML file is formatted
[group('checks')]
check-toml:
    taplo fmt --check

# Check the workspace for unused dependencies
[group('checks')]
check-unused-deps:
    cargo machete

# Check that every combination of Cargo features compiles, run by CI only
[group('checks')]
check-features:
    CARGO_BUILD_WARNINGS=deny cargo hack check --workspace --all-targets --feature-powerset

# Check that the workspace builds with the toolchain of its declared rust-version, run by CI only
[group('checks')]
check-msrv:
    CARGO_BUILD_WARNINGS=deny cargo hack check --workspace --all-targets --rust-version

# Write a test coverage report of every crate except the test support crate escher-reference to target/lcov.info, run by CI only
[group('rust')]
coverage:
    cargo llvm-cov nextest --workspace --exclude-from-report escher-reference --all-features --profile default --no-tests=warn --lcov --output-path target/lcov.info

# Build escher and escher-gui in release mode for the present system, and pack them with every licence text into target/release-archives/, beside the SHA-256 checksum of the archive
[group('release')]
release-archive:
    @scripts/release-archive

# Pack a folder of target/release-archives/ into its archive again, and write its SHA-256 checksum, for example after signing a program in it
[group('release')]
[no-cd]
pack-release-archive FOLDER:
    @python3 -I "{{ justfile_directory() }}/scripts/pack-release-archive" "$1"

# Check the SHA-256 checksum and the icon of a release archive, unpack it, run escher, and start escher-gui for some seconds, which needs a display
[group('release')]
[no-cd]
test-release-archive ARCHIVE:
    @"{{ justfile_directory() }}/scripts/test-release-archive" "$1"
