# Roadmap Design

| Field | Value |
| --- | --- |
| Status | Living document |
| Date | 2026-12-22 |
| Applies to | The development of Escher after the proof of concept: its phases, workstreams, research, and the closing of unverified statements |

## 1. Scope

This document orders the work after the proof of concept, states what each phase and workstream depends on and which research it starts from, and records the owner's decisions for that work. It designs none of it: each phase gets its own design document.

The owner's goal is a tool in which an artist draws a motif on one or more fundamental domains, sees it replicated live over the tiling, reshapes the tiles, animates parameters, and renders the result as raster images. The tool is first for the owner, who will use it to make art, and a public release follows at some point.

These topics are out of scope, by the owner's decision:

- Vector output, and any rendering path that generates tiles forward. All rendering is raster and happens per pixel. Vector graphics are only an input, as one medium of a motif (Section 3.3).
- Tilings without a symmetry group, such as aperiodic tilings, for now, because in the owner's words they "don't fit with the orbifold idea".
- Research on integrations with external tools (Section 3.3).

`docs/design/architecture.md` owns the decisions `DEC-n`, and `docs/design/poc-plan.md` the milestone labels, the research prerequisites `RP-n`, and the unverified statements `UNV-n`. Research documents are cited by file name, and each is in `docs/research/`.

## 2. Requirements Language

Best Current Practice (BCP) 14 defines the key words in this section.

The key words "MUST", "MUST NOT", "REQUIRED", "SHALL", "SHALL NOT", "SHOULD", "SHOULD NOT", "RECOMMENDED", "NOT RECOMMENDED", "MAY", and "OPTIONAL" in this document are to be interpreted as described in BCP 14 [RFC2119] [RFC8174] when, and only when, they appear in all capitals, as shown here.

### 2.1. Terminology

- phase: A unit of work that has a place in the order of Section 3.
- workstream: A unit of work that no single phase contains, listed in Section 4.
- survey: A research document that maps a topic and is not an implementation reference, such as `export-and-animation.md`.
- deep-research item: A research task that turns a survey, or part of one, into a subject-matter reference, or adds to a subject-matter reference what it lacks for a design (Section 5).
- owner's decision: A statement that the owner made. A table marks it "Owner".
- proposal: A statement that the owner has not decided. A table marks it "Proposal", and prose says "the planning proposes".
- motif: The artwork that the user draws on one or more fundamental domains and that the tiling replicates. How many domains the user draws on depends on the chosen subgroup.
- colour sampler: The owner's abstraction of a motif, a source of colours for the points of a fundamental domain.
- medium: A kind of content from which a colour sampler takes its colours, such as an image or a video.
- truncated tiling: The owner's "truncated versions of tilings", made with adjustable parameters. Section 3.5 records the proposed reading.

## 3. Phases

On 2026-12-22 the owner decided that the development application with a graphical user interface (GUI) is the next phase, and that its first iteration renders on the central processing unit (CPU). Live rendering on the graphics processing unit (GPU) follows once the GUI works. The first release follows the GUI, and the later release follows the first release. Results come as PNG stills first, then as video.

Every other position, and every dependency that the owner did not state, is a proposal.

| Order | Phase | Platforms | Depends on | Basis |
| --- | --- | --- | --- | --- |
| 1 | Development GUI application with Slint, rendering on the CPU | Linux | The proof of concept | Owner |
| 2 | Live rendering on the GPU | Linux | Phase 1, and the publication of `slango` and `slang-slint` | Owner |
| 3 | Motif authoring: the colour sampler and its first media | As released | Phase 1 | Owner for the phase, proposal for its position and dependency |
| 4 | Interactive tile reshaping by orbifold deformations | As released | Phase 1 and the deformation reference (Section 5) | Owner for the phase, proposal for its position and dependencies |
| 5 | Truncated tilings by adjustable parameters | As released | Phase 1 and the truncation reference (Section 5) | Owner for the phase, proposal for its reading, position, and dependencies |
| 6 | First release | Linux, macOS, and Windows | Phase 1 | Owner for the phase and for its order after phase 1, proposal for its order after phases 2 to 5 |
| 7 | Animation with keyframes and Slang expressions of time | As released | Phase 2 and the animation reference (Section 5) | Owner for the phase and for its order "later down the roadmap", proposal for its position among phases 3 to 6 and its dependencies |
| 8 | Video input and video output | As released | Phases 3 and 7 | Owner for video output after stills and for video as a medium, proposal for one phase and its dependencies |
| 9 | Other outputs | As released | Phase 8 and the shader export reference (Section 5) | Owner for the phase as a possibility after video, proposal for its dependencies |
| 10 | Later release | Adds Android and iOS | Phase 6 | Owner for the phase and for its order after phase 6, proposal for its order after phases 7 to 9 |

A phase whose dependency is missing waits, and no phase works around a missing dependency.

These points are open for the owner:

- Where the first release sits relative to phases 2 to 5. The table lists it after them, and its only dependency is phase 1.
- What "truncated versions of tilings" means (Section 3.5).
- The order of the media of a motif (Section 3.3).
- Where the milestones of Section 4.1 sit relative to the phases.
- Where the Wythoff constructions beyond their first version sit (Section 4.2).

### 3.1. Development GUI Application

This phase builds the Slint application on Linux, and its first iteration renders on the CPU, by the owner's decision. It therefore does not wait for the slang-rust crates. The planning proposes to use the CPU renderer of the proof of concept, with signature entry, an info panel, parameter sliders, a colouring picker, a model switch, and view control (Section 4).

Slint is offered under `GPL-3.0-only` among other licences. Section 16.2 of `rust-ecosystem.md` infers from the GNU FAQ that the combined application is then effectively distributed under GPL version 3, while Escher's own source keeps its `-or-later` grant, and Section 21 of the survey lists this as unverified. Adding Slint also adds its licence to `deny.toml` under TOOL-24 of `docs/design/tooling.md`.

### 3.2. Live Rendering

This phase renders on the GPU with wgpu and Slang shaders, through the crates `slango` and `slang-slint` of the sibling project slang-rust, once those crates are published. That much is the owner's decision.

Section 16.4 of `rust-ecosystem.md` recommends Slint 1.18.1 with its feature `unstable-wgpu-30` and wgpu 30.0.2. Section 16.3 records that this feature "may be removed or changed in future minor releases". A survey's recommendation is not a decision.

The planning proposes these points:

- The CPU renderer stays the reference that GPU output is compared against.
- The precision design starts from Section 4.8 of `rendering.md` and Section 9.5 of `symmhub.md`. A group element computed in double precision on the CPU moves the view near the domain, so that only a small offset is evaluated in single precision on the GPU.
- Every test that needs a GPU is tagged (TEST-3 of `docs/rust-coding-standards.md`) and stays out of `just check` (TOOL-8 of `docs/design/tooling.md`).
- The backend abstraction between the CPU and GPU renderers is introduced in this phase, because a second backend exists only here (SIMP-2 of the coding standard).

### 3.3. Motif Authoring

This phase lets the user draw a motif on one or more fundamental domains, depending on the chosen subgroup, and see it replicated live, which is the owner's decision. The planning proposes that the renderer folds each pixel into the fundamental domain and that the colour sampler gives the colour from the folded point and the coset of the tile. It also proposes that the image fills of `M22` (`DEC-66`) and `M24` (`DEC-110`) are the first form of the image medium.

The owner listed seven media: hand-drawn raster, vector graphics, images, videos, procedural graphics, AI-generated graphics or style transfer, and a composite of these. Each arrives at its own stage, the owner set no order among them, and how each integrates into Escher is still to be explored. Section 10 of `rendering.md` surveys pattern fills, such as SymmHub's sampling of an image in a pattern box and Farris's wave functions.

The planning proposes this order, from the least new machinery to the most: images, procedural graphics, hand-drawn raster, vector graphics, video, AI-generated graphics or style transfer, and composites. Phase 3 delivers the sampler with the first two, video arrives in phase 8 because it needs frames over time, and each other medium arrives as its own step.

The owner named integrations with external tools as a possibility for some media, such as a Krita plugin for hand-painted graphics, a ComfyUI integration for AI, and a vector editor. Whether such an integration is worth its cost is undecided.

### 3.4. Interactive Tile Reshaping

This phase lets the user reshape the tiles interactively by applying orbifold deformations, which is the owner's decision. The planning proposes that it drives the named shape parameters of each signature (Section 5.6 and `DEC-14` of `docs/design/architecture.md`) from the GUI and renders each change live.

Section 10 of `orbifold-notation.md` and Section 6 of `fundamental-domains.md` give the deformation dimensions, the Fenchel-Nielsen coordinates, and which cuts carry a twist.

### 3.5. Truncated Tilings

This phase lets the user make "truncated versions of tilings" with adjustable parameters, in the owner's words. The owner did not define "truncated".

The planning proposes to read it as the Wythoff construction with a movable generator point. In a reflection triangle, the position of the generator point selects the regular, truncated, rectified, and other uniform forms of the family (Sections 10.1 to 10.3 of `colourings.md`), and the adjustable parameter is that position. The owner confirms or replaces this reading before the design of the phase starts. Whether the work beyond `M23` (Section 4.2) is this phase is open.

On this reading, the phase starts from Section 10 of `colourings.md`, whose Section 10.7 gives the status of each part. The face rule at a corner of the triangle has primary sources for the sphere only, and the classification of each pixel into a face has none (items 10 and 11 of Section 14.1). Item 12 of that section records the construction beyond triangles as open.

### 3.6. First Release

This phase releases the application on Linux, macOS, and Windows. The planning proposes a continuous integration (CI) matrix over the three platforms, a release procedure, a way for each crate to carry its licence text, and `cargo semver-checks` on the library crates. The release procedure and the licence text are the open questions TQ-4 and TQ-6 of `docs/design/tooling.md`.

The library crates are published only with the owner's explicit go-ahead.

### 3.7. Animation

This phase adds a keyframing system, which is the owner's decision. The owner wants "pretty much anything that can be animatable" to be animatable, and names deformation parameters, raster frames, vector animations, and procedural parameters.

The first way to configure a parameter that is a function of time is a mathematical expression, written as a Slang function. For a video, the parameter is the frame number.

### 3.8. Video

This phase writes the result as video, which the owner placed after PNG stills, and takes video as a medium of a motif (Section 3.3). The planning proposes to deliver both in one phase, because both need frames over time, which phase 7 introduces. Section 4.4 of `export-and-animation.md` surveys the export of frames and their encoding.

### 3.9. Other Outputs

The owner names other outputs as a possibility after video, with the examples of a self-contained demo program and a module for a tool such as TouchDesigner. Which outputs Escher produces is undecided. The planning proposes that a self-contained program starts from the shader export reference of Section 5.

### 3.10. Later Release

This phase adds Android and iOS. No research document covers these platforms, and a deep-research item for them is a proposal.

## 4. Workstreams

These items are not tied to one phase. Each is a proposal unless the table marks it "Owner", and the dependencies in the third column are always proposals.

| Workstream | Starts from | Dependency | Basis |
| --- | --- | --- | --- |
| The star, ring, and bent band models of the hyperbolic plane | Section 8.4 and item 15 of Section 13.1 of `rendering.md`, and item 22 of Section 15.1 of `geometry-models.md`. No source gives the inverses of these maps | None | Owner |
| The Gans and hemisphere models, after the three above | Item 16 of Section 13.1 of `rendering.md`, and item 6 of Section 15.1 of `geometry-models.md` | None | Proposal |
| View control: rotation, shift, and zoom, beyond the view centred on a corner of the domain (`DEC-130`) | None named | The command line, then phase 1 | Owner |
| Colourings of the faces of truncated tilings, for which a source covers only the perfect colourings of the regular and Laves tilings (Frettloh's lemmas) | Sections 5.2 to 5.5 and 10.7 of `colourings.md`, and item 5 of its Section 14.1 | Phase 5 | Proposal |
| Further colourings: larger colour counts and classification of two-colourings | Items 8, 9, and 6 of Section 14.1 of `colourings.md` | None | Proposal |
| Names of each group in other notations. `DEC-20` governs which names `info` shows | Item 11 of Section 12 of `orbifold-notation.md` | A primary source for the open parts of item 11, such as the names of the friezes | Proposal |
| Selecting a tiling by another notation than the orbifold signature, such as a Schlafli symbol | None named | None | Owner, as one to consider |
| A machine-readable form of the info output | `DEC-23` | None | Proposal |
| The milestones `M14` to `M18` | Section 4.1 | Section 4.1 | Owner for the move (`DEC-64`), proposal for their order |
| Wythoff constructions beyond their first version `M23` | Section 4.2 | None | Owner (`DEC-68`) |
| Mask polygons and image fills for the domains that have no mask polygon, which Section 5.22 of `docs/design/render.md` lists | None named | None | Owner for the deferral (`DEC-96`) |
| Rendering of the general non-compact signatures, which Section 2.1 of `docs/design/architecture.md` defines | The deep-research item of Section 5 | `M18` | Owner (`DEC-19`) |
| Code cleanups that reviews found and that break no rule of the repository, listed below this table | None named | None | Proposal |
| Procedural textures from the simulation of partial differential equations (PDEs), built with the features of the application and not a core feature | Sections 4 and 10.2 of `pdes-on-orbifolds.md`, and Section 10 of `rendering.md`, which records SymmHub's reaction-diffusion simulation | Phase 3 with procedural graphics as a medium, and the PDE reference of Section 5 | Owner for the item and that it is not a core feature, proposal for the dependencies |

The code cleanups are:

- The integer conversions of the form `try_from(..).unwrap_or(..)` in test code, among them `letter` of `crates/escher-render/tests/render/golden_images.rs`, and those outside test code whose failure no input, caller, or environment can cause.
- The arrangement index limit of 84 that `crates/escher-cli/src/info.rs` repeats as a private constant beside the private constant of `escher-group`.
- The private names `Kind` and `kinds` of `crates/escher-render/src/whole_face.rs` for what its API calls a face type.
- The branches of the test helper `face_stabilizers` of `crates/escher-group/tests/group/common.rs` that no test reaches.
- The placeholder picture count of the error row of `find_arrangements` in `crates/escher-cli/src/info.rs`.
- The accessors `kinds` and `sides` of `Pictures` in `crates/escher-cli/src/render.rs`, with one caller each.

### 4.1. Milestones Moved Out of the Proof of Concept

The owner moved these milestones out of the proof of concept (`DEC-64`) and has not ordered them among themselves or among the phases of Section 3. The planning proposes that `M15`, `M16`, and `M17` run in that order, because each builds on the one before, that `M18` follows `M16`, and that `M14` depends on none of the others.

| Label | Goal | What it needs | Research prerequisite |
| --- | --- | --- | --- |
| `M14` | Analytic border antialiasing: one sample per pixel with analytic border coverage, through `--antialias analytic`, compared with supersampling in each geometry and model | A coverage ramp one pixel wide on the screen-distance estimate, in SymmHub's form (`rendering.md` 6.1, `symmhub.md` 11.1), and a policy where tiles are smaller than a pixel (`rendering.md` 7.4). It rests on `UNV-15` | None |
| `M15` | General hyperbolic signatures I: the SymmHub pipeline for genus 0 with one boundary, with cone points and mirrors, such as `4*3`, `2*23`, and `23*2`. It replaces the domains of the rotation signatures `p1...pn`, renumbers their sides, and so changes their colouring ids (`DEC-50`) | A port of SymmHub's normalization, atomization, unfolding, assembly, and generators (`fundamental-domains.md` 8, `symmhub.md` 6 and 8.1), with the layout and generators rebuilt from linear isometries, and the MIT notice of `DEC-18`. It rests on `UNV-2`, `UNV-6`, `UNV-7`, `UNV-9`, `UNV-11`, `UNV-24`, and `UNV-26` | `RP-3` |
| `M16` | General hyperbolic signatures II: handles, crosscaps, and several boundaries, such as `o2`, `oo`, `xxx`, `23x`, `2*x`, `**2`, and `o*` | Handle pairs with length and twist, caps as glide reflections, and bands (`fundamental-domains.md` 8.4 and 8.11, `symmhub.md` 6.7), after `M15`. It rests on `UNV-2`, `UNV-6` to `UNV-9`, and gap G15 of `fundamental-domains.md` | `RP-3` |
| `M17` | Robust reduction for general domains: every sample of a corpus of signatures, such as the catalogue of signatures in SymmHub's tutorials (`symmhub.md` 3.5), converges or is reported | An audit of the convexity and convergence of the domains of `M15` and `M16`, and if needed walls (`symmhub.md` 9.4) or reduction against a Dirichlet domain by Algorithm 4.3 of Voight, whose termination is sourced for Fuchsian groups only (`fundamental-domains.md` 10.1 to 10.3, `DEC-11`). It rests on `UNV-2`, and merges into `M15` and `M16` if the audit finds their domains convex | None |
| `M18` | Infinite-order points: the 7 friezes, and the triangle groups with ideal corners and their rotation subgroups, such as `*22(inf)` and `*23(inf)` | Maskit's triangles with ideal corners (`fundamental-domains.md` 4.4 and 7.6), SymmHub's ideal triangle (`geometry-models.md` 7.6.5), the polygon theorems for polygons with ideal vertices (`fundamental-domains.md` 4.7), and the frieze list (`orbifold-notation.md` 8.3), after `M16`. It rests on `UNV-5`, `UNV-21`, `UNV-23`, and `UNV-26` | `RP-4` |

The general non-compact signatures stay outside `M18` (`DEC-19`), because the research records no implementation for them: SymmHub's orbifold parser has no infinite order (`symmhub.md` 4.2). Section 9.8 of `fundamental-domains.md` records that no source read constructs a polygon for a signature that mixes cusps with mirrors or crosscaps.

### 4.2. Wythoff Constructions

This section keeps the work beyond the first version `M23` (`DEC-68`), which the owner has not ordered:

- A movable generator point, on the reading of truncated tilings of Section 3.5.
- Group colourings of the faces, the workstream on colourings of the faces of truncated tilings in the table of Section 4.
- The construction beyond triangles, which item 12 of Section 14.1 of `colourings.md` records as open.
- Wythoff constructions on the rotation signatures, such as `732`, which `M23` refuses (`DEC-107`), raised by the owner on 2026-11-23.

## 5. Deep Research

Each item below produces a subject-matter reference that follows Section 3.7 of the writing guide, or extends one, and the design cites the reference and not the survey. The owner asked for an item for each topic that the research only surveyed. A deep-research query leaves the machine, so it holds only generic questions, such as a library, a version, or a published result, and never project code.

The planning proposes this rule, and the last two columns of the table are proposals too. A design of a phase or workstream that the table names MUST NOT start before its deep-research item has produced or extended a reference, because the design would rest on claims that no one has checked.

| Topic | Basis | Research sections to start from | What the reference must settle first |
| --- | --- | --- | --- |
| Animation, for phase 7 | Owner for the item, proposal for its link to phase 7 | Section 4 of `export-and-animation.md` | Seamless loops, interpolation between isometries, band scrolling, deformation of a group, morphing between geometries, and frame timing (items 5 to 10 of Section 8.1) |
| Shader export, for the other outputs of phase 9 | Owner for the item, proposal for its link to phase 9 | Section 5 of `export-and-animation.md` | Fold bounds and single precision near the limit circle, Slang's loop and precision behaviour on its targets, and the published hyperbolic shaders (items 11 to 13 of Section 8.1) |
| PDEs on orbifolds, for procedural textures | Owner for the item, proposal for its link to the PDE workstream of Section 4 | Sections 4 and 10 of `pdes-on-orbifolds.md` | The error of symmetrization, ghost cells across glide-reflection and hyperbolic pairings, smoothness at a cone point, and a sourced time-step bound (items 1, 3, 4, and 2 of Section 10.2) |
| General non-compact signatures | Proposal, following `DEC-19` | Section 7 of `fundamental-domains.md` for Maskit's cusps, its Section 4.7 with gaps G1 and G6, item 15 of Section 12 of `orbifold-notation.md`, and item 3 of Section 13.1 of `rendering.md` | A construction of the fundamental domain and its side pairings for each such signature, the open points of the polygon theorem at ideal points (`UNV-5`), the geometry and parameters of these signatures (`UNV-21`), and the fold at ideal vertices (`UNV-23`) |
| Orbifold deformations, for phase 4 | Proposal | Section 10 of `orbifold-notation.md`, Section 6 of `fundamental-domains.md`, and Section 4.2 of `export-and-animation.md` | The deformations of the Euclidean signatures and whether their counts include the scale (item 7 of Section 12 of `orbifold-notation.md`), and the twists, which Deaton's thesis states, with a caveat on its numbering of the cuts (Section 6.3 and gap G4 of `fundamental-domains.md`) |
| Truncated tilings, on the reading of Section 3.5, for phase 5 | Proposal | Section 10 of `colourings.md` | Primary sources for the construction, the faces that each position of the generator point produces, the classification of each pixel into a face, and the construction beyond triangles (Section 10.7 and items 10 to 12 of Section 14.1) |

## 6. Closing Unverified Statements

### 6.1. Reading Requested Sources

The planning proposes that an agent reads each source of `docs/research/source-requests.md` as the owner supplies it in `references/`, high priority first. The change that reads a source updates every document that waits on it, and the affected rows of Section 7 of `docs/design/poc-plan.md`, which name the closing source of each statement.

No cited source states that the fold terminates or how many steps it takes (Section 4.7 of `rendering.md` and gap G5 of `fundamental-domains.md`), so `UNV-1` and `UNV-2` stay for the Lean workstream.

### 6.2. Lean Workstream

The owner decided that the Lean development is not part of the proof of concept. It starts after the requested sources have been read and begins with what the fold depends on.

The planning proposes that it covers only the statements that still have no source, in this order:

1. `UNV-1` and `UNV-2`, the termination of the fold.
2. `UNV-26` and `UNV-14`, the statements on the linear model and the distance to a geodesic and to a great circle.
3. `UNV-17`, the coset colourings. It is group-theoretic except for two statements about the fold: that the sides of a fold, read as a word, give the element that maps the domain onto the tile that the fold reaches, and the rule that turns those sides into a coset.

Section 17 of `rust-ecosystem.md` gives the inputs, among them the layout of a `lean/` directory (17.3) and what Mathlib lacks, which the development proves itself (17.4).

The Lean installer verifies no checksum, and the elan release publishes no checksum file (Section 17.2). The owner decided that the container image pins the elan release asset by the SHA-256 digest that GitHub exposes for it. That change is made in the repository that defines the image (TOOL-28 of `docs/design/tooling.md`), and no recipe runs Lean until the image provides it (TOOL-9).

## 9. References

### 9.1. Normative References

- [RFC2119] Bradner, S., "Key words for use in RFCs to Indicate Requirement Levels", BCP 14, RFC 2119, March 1997, <https://www.rfc-editor.org/info/rfc2119>.
- [RFC8174] Leiba, B., "Ambiguity of Uppercase vs Lowercase in RFC 2119 Key Words", BCP 14, RFC 8174, May 2017, <https://www.rfc-editor.org/info/rfc8174>.
