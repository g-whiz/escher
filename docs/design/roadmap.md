# Roadmap Design

| Field | Value |
| --- | --- |
| Status | Living document |
| Date | 2026-12-27 |
| Applies to | The development of Escher after the proof of concept: its releases, workstreams, research, and the closing of unverified statements |

## 1. Scope

This document orders the work after the proof of concept, states what each release and workstream depends on and which research it starts from, and records the owner's decisions for that work. It designs none of it: each release gets its design in the design documents.

The owner's goal is a tool in which an artist draws a motif on one or more fundamental domains, sees it replicated live over the tiling, reshapes the tiles, animates parameters, and renders the result as raster images. The tool is first for the owner, who will use it to make art, and then for the public.

These topics are out of scope, by the owner's decision:

- Vector output, and any rendering path that generates tiles forward. All rendering is raster and happens per pixel. Vector graphics are only an input, as one medium of a motif (Section 3.4).
- Tilings without a symmetry group, such as aperiodic tilings, for now, because in the owner's words they "don't fit with the orbifold idea".
- Research on integrations with external tools (Section 3.4).

`docs/design/architecture.md` owns the decisions `DEC-n`, and `docs/design/poc-plan.md` the milestone labels, the research prerequisites `RP-n`, and the unverified statements `UNV-n`. Research documents are cited by file name, and each is in `docs/research/`.

## 2. Requirements Language

Best Current Practice (BCP) 14 defines the key words in this section.

The key words "MUST", "MUST NOT", "REQUIRED", "SHALL", "SHALL NOT", "SHOULD", "SHOULD NOT", "RECOMMENDED", "NOT RECOMMENDED", "MAY", and "OPTIONAL" in this document are to be interpreted as described in BCP 14 [RFC2119] [RFC8174] when, and only when, they appear in all capitals, as shown here.

### 2.1. Terminology

- release: A set of new abilities that ships to artists together, with a place in the order of Section 3. Its number is that place and not a version number.
- workstream: A unit of work that no single release contains, listed in Section 4.
- survey: A research document that maps a topic and is not an implementation reference, such as `export-and-animation.md`.
- deep-research item: A research task that turns a survey, or part of one, into a subject-matter reference, or adds to a subject-matter reference what it lacks for a design (Section 5).
- owner's decision: A statement that the owner made. A table marks it "Owner".
- proposal: A statement that the owner has not decided. A table marks it "Proposal", and prose says "the planning proposes".
- motif: The artwork that the user draws on one or more fundamental domains and that the tiling replicates. How many domains the user draws on depends on the chosen subgroup.
- colour sampler: The owner's abstraction of a motif, a source of colours for the points of a fundamental domain.
- medium: A kind of content from which a colour sampler takes its colours, such as an image or a video.
- truncated tiling: A tiling whose polygons have their corners cut off, so that new polygons appear where the corners were. A slider sets how much is cut off.

## 3. Releases

On 2026-12-24 the owner decided that Escher grows in several releases. Release 1 is the present window application with its graphical user interface (GUI), finished, and it comes before motif authoring, tile reshaping, and truncated tilings. It renders on the central processing unit (CPU) and does not wait for the graphics processing unit (GPU). The bent band, ring, and star models of the hyperbolic plane come immediately after release 1, before everything else. Animation comes "later down the roadmap", video after PNG stills, and Android and iOS after the first release.

Everything else about the order, the contents, and the dependencies is a proposal, unless the table marks it "Owner".

| Release | What an artist can newly do | Depends on | Basis |
| --- | --- | --- | --- |
| 1. The window | Download Escher for Linux, macOS, or Windows, and make, save, and export tilings with their own pictures | The missing parts of Section 3.1 | Owner |
| 2. Hyperbolic models | Show a hyperbolic tiling as a bent band, a ring, or a star | Release 1 | Owner |
| 3. Live rendering | See the full picture at once while moving the view, a picture, or a slider | Release 2 | Owner |
| 4. Motifs | Draw on the tiles in Escher, across several tiles if they like, and fill tiles with patterns that Escher computes | Release 1 | Owner for the contents, proposal for the place |
| 5. Shapes | Drag the edges of a tile, reshape more symmetries, and cut off the corners of the polygons with a slider | Release 1, `M15` for some of the symmetries, and the deformation and truncation references | Owner for reshaping and truncated tilings, proposal for the place and the joint release |
| 6. Animation | Let shapes, colours, and pictures change over time | Release 3 and the animation reference | Owner for the contents, proposal for the place |
| 7. Video | Save the result as a video, and fill tiles with a video | Releases 4 and 6 | Owner for the contents, proposal for the place |

Section 5 lists the references. A release whose dependency is missing waits, and no release works around a missing dependency.

Every release needs these before it ships, the first two by the owner's decision and the last as a proposal:

- The owner's explicit go-ahead, without which nothing is published.
- From release 2 on, that it opens the project files of every earlier release (Section 6 of `docs/design/project.md`).
- Passing checks on Linux, macOS, and Windows, which every release supports.

### 3.1. Release 1: The Window

This release has the window application of `docs/design/gui.md` and, as the planning proposes, the command-line tool. By the owner's decision, it ships as binaries for Linux, macOS, and Windows on the releases page of the repository on GitHub, and in no store for now.

The owner also decided these points on 2026-12-25:

- Release 1 has the version number 1.0.0, which `escher-cli` and `escher-gui` carry. By the planning, not by the owner, the library crates share the version 0.1.0, because those that expose `glam` types have to stay below 1.0 (Section 3.5 of `docs/design/architecture.md`).
- It ships for Linux x86_64, Windows x86_64, and macOS on Apple silicon only.
- It has an icon, three birds on blue, which the owner chose from suggestions on 2026-12-26.
- The bundle identifier on macOS is `ca.0rchard.escher`, from the owner's domain `0rchard.ca`, whose first character is the digit zero.
- The owner has a signing key and does the signing, outside the workflows, which read no secret (TOOL-22 of `docs/design/tooling.md`). Section 14.10 of that document says how to pack an archive again after signing a program in it.

The archives and their licence texts exist. These parts are still missing:

| Missing | What is known |
| --- | --- |
| How a user checks a signature, and where the public key is published | Nothing is decided |
| The changes to `README.md` | Listed below this table |
| Trying the archives and the window by hand | Section 14.3 of `docs/design/tooling.md` lists what nobody has verified. On macOS and Windows, nobody has used a real mouse or trackpad or a high-resolution screen either |

`README.md` stays as it is until the release, which changes these statements in it:

- Status: that Escher is a proof of concept, that no binary is published, and that everything can change in any commit.
- Requirements: that Escher supports Linux only, that nobody has used the window on macOS and Windows, and what building needs, which a download does not.
- Getting Started and Command-Line Tool: the build commands and the path of the built tool, which a download replaces, and the quoting of signatures, which is explained for POSIX shells only.
- Saving Your Work: that a new version may refuse a project of an older one, and the recovery folder, which is given for Linux only.

A signature with a key that Apple or Microsoft does not know does not stop the warnings of macOS and Windows [APPLE-OPEN] [MS-SMARTSCREEN], and Smart App Control of Windows 11 can block the program [MS-SAC]. With such a key, `README.md` also has to explain how to open Escher, after a test on both systems.

The owner accepted Slint under `GPL-3.0-only`. Section 16.2 of `rust-ecosystem.md` infers from the GNU FAQ that the combined application is then effectively distributed under GPL version 3, while Escher's own source keeps its `-or-later` grant, and its Section 21 lists this as unverified.

If the library crates are published (Section 3.9), the planning proposes `cargo semver-checks` on them.

### 3.2. Release 2: Hyperbolic Models

This release adds the bent band, ring, and star models to the disk, half-plane, straight band, and Klein models. `AGENTS.md` says which of them exist.

The renderer needs the inverse of each map to find the point of the plane under each pixel. The ring has a published inverse. The bent band and the star have none, so Escher computes theirs numerically. That these maps and the inverse are right rests on numerical evidence and no proof (`UNV-66` to `UNV-68`), and the code checks each result of the inverse. The search for the closing of a ring has no source either (`UNV-69`).

The owner decided `DEC-147`, `DEC-149`, `DEC-151`, and `DEC-156` for these models. The planning proposes the defaults `DEC-148`, `DEC-150`, `DEC-152` to `DEC-155`, and `DEC-157` to `DEC-159`, and these milestones, each of which merges by itself:

| Milestone | Result | Design | Needs |
| --- | --- | --- | --- |
| `H3` | The map of the bent band and the star with its inverse, as a library function without a visible change, and the measurements that settle its tolerance and its speed | Section 7.9 of `docs/design/geometry.md` | None |
| `H4` | The bent band and the star, with a length of the arms, in the renderer and in `escher render` | Section 5.42 of `docs/design/render.md` and Section 4.6 of `docs/design/cli.md` | `H3` |
| `H5` | Both in the window, with `StarGrid` for dragging, and version 3 of the project file | Section 7.5 of `docs/design/gui.md`, Section 5.42 of `docs/design/render.md`, and Section 6.1 of `docs/design/project.md` | `H4` |
| `H6` | Arms longer than the range of `DEC-157`. Release 2 can ship without it | Section 5.43 of `docs/design/render.md` | A source or a proof of its colour rule, as `G15` of `docs/design/gui.md` |

### 3.3. Release 3: Live Rendering

This release renders on the GPU with wgpu and Slang shaders, through the crates `slango` and `slang-slint` of the sibling project slang-rust. That much is the owner's decision. Version 1.0.0 of both crates is on crates.io, as of 2026-12-25.

Section 16.4 of `rust-ecosystem.md` recommends Slint with its feature `unstable-wgpu-30` and wgpu 30.0.2. Section 16.3 records that this feature "may be removed or changed in future minor releases". A survey's recommendation is not a decision.

The planning proposes these points:

- The CPU renderer stays the reference that GPU output is compared against, and the release ships only when the two agree within a tolerance that the design states.
- The precision design starts from Section 4.8 of `rendering.md` and Section 9.5 of `symmhub.md`. A group element computed in double precision on the CPU moves the view near the domain, so that only a small offset is evaluated in single precision on the GPU.
- Every test that needs a GPU is tagged (TEST-3 of `docs/rust-coding-standards.md`) and stays out of `just check` (TOOL-8 of `docs/design/tooling.md`).
- The backend abstraction between the CPU and GPU renderers is introduced in this release, because a second backend exists only here (SIMP-2 of the coding standard).

### 3.4. Release 4: Motifs

This release starts with drawing on a tile inside Escher, seen live over the whole tiling. The user draws the motif on one or more fundamental domains, depending on the chosen subgroup. All of this is the owner's decision.

The planning proposes that the renderer folds each pixel into the fundamental domain and that the colour sampler gives the colour from the folded point and the coset of the tile. It also proposes that the image fills of `M22` (`DEC-66`) and `M24` (`DEC-110`) are the first form of the image medium.

The owner listed seven media: hand-drawn raster, vector graphics, images, videos, procedural graphics, AI-generated graphics or style transfer, and a composite of these. Each arrives at its own stage, and how each integrates into Escher is still to be explored. After the images that exist, the owner puts drawing first, which is hand-drawn raster, and then procedural graphics, which are the patterns that Escher computes. Section 10 of `rendering.md` surveys pattern fills, such as SymmHub's sampling of an image in a pattern box and Farris's wave functions.

The planning proposes that release 4 delivers the sampler with these three media, and that the others follow in this order: vector graphics, video in release 7 (Section 3.7), AI-generated graphics or style transfer, and composites.

The owner named integrations with external tools as a possibility for some media, such as a Krita plugin for hand-painted graphics, a ComfyUI integration for AI, and a vector editor. Whether such an integration is worth its cost is undecided.

### 3.5. Release 5: Shapes

This release lets the user reshape the tiles interactively by applying orbifold deformations, which is the owner's decision. The sliders of Section 6.5 of `docs/design/gui.md` already drive the shape parameters that exist. The planning proposes two further parts:

- Dragging the edges of a tile on the canvas.
- Shape parameters for the signatures that have a deformation but no parameter yet, such as the rotation signatures of the reflection polygons (`DEC-50` of `docs/design/architecture.md`), with the twists of its `DEC-14`. The parameters of these rotation signatures need `M15` (Section 4.1).

Section 10 of `orbifold-notation.md` and Section 6 of `fundamental-domains.md` give the deformation dimensions, the Fenchel-Nielsen coordinates, and which cuts carry a twist.

The release also lets the user make truncated tilings (Section 2.1), which is the owner's decision.

The planning proposes to build them by the Wythoff construction with a movable generator point. In a reflection triangle, the position of the generator point selects the regular, truncated, rectified, and other uniform forms of the family (Sections 10.1 to 10.3 of `colourings.md`), and the slider moves that point.

With this construction, the work starts from Section 10 of `colourings.md`, whose Section 10.7 gives the status of each part. The face rule at a corner of the triangle has primary sources for the sphere only, and the classification of each pixel into a face has none (items 10 and 11 of Section 14.1). Item 12 of that section records the construction beyond triangles as open.

### 3.6. Release 6: Animation

This release adds a keyframing system, which is the owner's decision. The owner wants "pretty much anything that can be animatable" to be animatable, and names deformation parameters, raster frames, vector animations, and procedural parameters.

The first way to configure a parameter that is a function of time is a mathematical expression, written as a Slang function. For a video, the parameter is the frame number.

### 3.7. Release 7: Video

This release writes the result as video and takes video as a medium of a motif (Section 3.4). The planning proposes to deliver both together, because both need frames over time, which release 6 introduces. Section 4.4 of `export-and-animation.md` surveys the export of frames and their encoding.

### 3.8. Releases Without a Number

By the owner's decision, release 1 ships with a limit on how far a hyperbolic view can move. Moving without a limit (`G15` of `docs/design/gui.md`) comes in a later release, once its colour rule has a source or a proof.

Android and iOS get a release of their own after release 1. No research document covers these platforms, and a deep-research item for them is a proposal.

The owner names other outputs as a possibility after video, with the examples of a self-contained demo program and a module for a tool such as TouchDesigner. Which outputs Escher produces is undecided. The planning proposes that a self-contained program starts from the shader export reference of Section 5.

### 3.9. Points for the Owner

| Question | Recommendation |
| --- | --- |
| Should release 1 also contain the command-line tool? | Yes, because it exists and is tested |
| Should the building blocks of Escher (the library crates) be published for other programmers with release 1? | No. Artists do not need them, and publishing them makes later changes harder |
| When do more symmetries and smoother borders come (Section 4.1)? The first step, `M15`, changes the numbering behind saved colour patterns for some symmetries. If it comes after release 1, older projects with those symmetries need a conversion | `M15` with release 5, which needs it, and the others after that. Doing `M15` before release 1 saves the conversion, but release 1 then waits for mathematics that is still unverified |
| When do more tilings by polygons come (Section 4.2)? | With release 5, whose truncated tilings use the same construction |
| When do Android and iOS come? | Decide after release 3, because phones and tablets need fast drawing most |

## 4. Workstreams

These items are not tied to one release. Each is a proposal unless the table marks it "Owner", and the dependencies in the third column are always proposals.

| Workstream | Starts from | Dependency | Basis |
| --- | --- | --- | --- |
| View control: rotation, shift, and zoom, beyond the view centred on a corner of the domain (`DEC-130`) | Sections 5.34 and 5.38 of `docs/design/render.md` for the renderer, and Section 7.2 of `docs/design/gui.md` for the GUI. Options of `escher render` for it are not designed | None | Owner |
| The Gans and hemisphere models of the hyperbolic plane | Item 16 of Section 13.1 of `rendering.md`, and item 6 of Section 15.1 of `geometry-models.md` | None | Proposal |
| Colourings of the faces of truncated tilings, for which a source covers only the perfect colourings of the regular and Laves tilings (Frettloh's lemmas) | Sections 5.2 to 5.5 and 10.7 of `colourings.md`, and item 5 of its Section 14.1 | The truncated tilings of release 5 | Proposal |
| Further colourings: larger colour counts and classification of two-colourings | Items 8, 9, and 6 of Section 14.1 of `colourings.md` | None | Proposal |
| Names of each group in other notations. `DEC-20` governs which names `info` shows | Item 11 of Section 12 of `orbifold-notation.md` | A primary source for the open parts of item 11, such as the names of the friezes | Proposal |
| Selecting a tiling by another notation than the orbifold signature, such as a Schlafli symbol | None named | None | Owner, as one to consider |
| A machine-readable form of the info output | `DEC-23` | None | Proposal |
| The milestones `M14` to `M18` | Section 4.1 | Section 4.1 | Owner for the move (`DEC-64`), proposal for their order |
| Wythoff constructions beyond their first version `M23` | Section 4.2 | None | Owner (`DEC-68`) |
| Colourings of the polygons in which equal pictures never touch and which no arrangement gives, for example for the heptagons of `*732`, whose arrangements within the index limit give none. Their pictures would stand upright | Item 58 of Section 14.1 of `colourings.md`, for the arrangements only. Which such colourings exist is not established, and a search is still to be found | Upright pictures (Section 5.44 of `docs/design/render.md`) | Proposal |
| Mask polygons and image fills for the domains that have no mask polygon, which Section 5.22 of `docs/design/render.md` lists | None named | None | Owner for the deferral (`DEC-96`) |
| Rendering of the general non-compact signatures, which Section 2.1 of `docs/design/architecture.md` defines | The deep-research item of Section 5 | `M18` | Owner (`DEC-19`) |
| Code cleanups that reviews found and that break no rule of the repository, listed below this table | None named | None | Proposal |
| Procedural textures from the simulation of partial differential equations (PDEs), built with the features of the application and not a core feature | Sections 4 and 10.2 of `pdes-on-orbifolds.md`, and Section 10 of `rendering.md`, which records SymmHub's reaction-diffusion simulation | Release 4 with procedural graphics as a medium, and the PDE reference of Section 5 | Owner for the item and that it is not a core feature, proposal for the dependencies |

The code cleanups are:

- The integer conversions of the form `try_from(..).unwrap_or(..)` in test code, among them `letter` of `crates/escher-render/tests/render/golden_images.rs`, and those outside test code whose failure no input, caller, or environment can cause.
- The private names `Kind` and `kinds` of `crates/escher-render/src/whole_face.rs` for what its API calls a face type.
- The branches of the test helper `face_stabilizers` of `crates/escher-group/tests/group/common.rs` that no test reaches.

### 4.1. Milestones Moved Out of the Proof of Concept

The owner moved these milestones out of the proof of concept (`DEC-64`) and has not ordered them among themselves or among the releases of Section 3. The planning proposes that `M15`, `M16`, and `M17` run in that order, because each builds on the one before, that `M18` follows `M16`, and that `M14` depends on none of the others.

`M15` renumbers the sides of some domains, which changes the meaning of stored colourings (PRJ-5 of `docs/design/project.md`). After release 1, its design therefore has to say how the project files of earlier releases keep their colourings.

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

- A movable generator point, which Section 3.5 proposes for truncated tilings.
- Group colourings of the faces, the workstream on colourings of the faces of truncated tilings in the table of Section 4.
- The construction beyond triangles, which item 12 of Section 14.1 of `colourings.md` records as open.
- Wythoff constructions on the rotation signatures, such as `732`, which `M23` refuses (`DEC-107`), raised by the owner on 2026-11-23.

## 5. Deep Research

Each item below produces a subject-matter reference that follows Section 3.7 of the writing guide, or extends one, and the design cites the reference and not the survey. The owner asked for an item for each topic that the research only surveyed. A deep-research query leaves the machine, so it holds only generic questions, such as a library, a version, or a published result, and never project code.

The planning proposes this rule, and the last two columns of the table are proposals too. A design of a release or workstream that the table names MUST NOT start before its deep-research item has produced or extended a reference, because the design would rest on claims that no one has checked.

| Topic | Basis | Research sections to start from | What the reference must settle first |
| --- | --- | --- | --- |
| Animation, for release 6 | Owner for the item, proposal for its link to release 6 | Section 4 of `export-and-animation.md` | Seamless loops, interpolation between isometries, band scrolling, deformation of a group, morphing between geometries, and frame timing (items 5 to 10 of Section 8.1) |
| Shader export, for the other outputs of Section 3.8 | Owner for the item, proposal for its link to these outputs | Section 5 of `export-and-animation.md` | Fold bounds and single precision near the limit circle, Slang's loop and precision behaviour on its targets, and the published hyperbolic shaders (items 11 to 13 of Section 8.1) |
| PDEs on orbifolds, for procedural textures | Owner for the item, proposal for its link to the PDE workstream of Section 4 | Sections 4 and 10 of `pdes-on-orbifolds.md` | The error of symmetrization, ghost cells across glide-reflection and hyperbolic pairings, smoothness at a cone point, and a sourced time-step bound (items 1, 3, 4, and 2 of Section 10.2) |
| General non-compact signatures | Proposal, following `DEC-19` | Section 7 of `fundamental-domains.md` for Maskit's cusps, its Section 4.7 with gaps G1 and G6, item 15 of Section 12 of `orbifold-notation.md`, and item 3 of Section 13.1 of `rendering.md` | A construction of the fundamental domain and its side pairings for each such signature, the open points of the polygon theorem at ideal points (`UNV-5`), the geometry and parameters of these signatures (`UNV-21`), and the fold at ideal vertices (`UNV-23`) |
| Orbifold deformations, for release 5 | Proposal | Section 10 of `orbifold-notation.md`, Section 6 of `fundamental-domains.md`, and Section 4.2 of `export-and-animation.md` | The deformations of the Euclidean signatures and whether their counts include the scale (item 7 of Section 12 of `orbifold-notation.md`), and the twists, which Deaton's thesis states, with a caveat on its numbering of the cuts (Section 6.3 and gap G4 of `fundamental-domains.md`) |
| Truncated tilings, by the construction that Section 3.5 proposes, for release 5 | Proposal | Section 10 of `colourings.md` | Primary sources for the construction, the faces that each position of the generator point produces, the classification of each pixel into a face, and the construction beyond triangles (Section 10.7 and items 10 to 12 of Section 14.1) |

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

### 9.2. Informative References

- [APPLE-OPEN] Apple, support page on opening apps safely, title not recorded, 2026-05-27, <https://support.apple.com/en-us/102445>.
- [MS-SAC] Microsoft, overview of Smart App Control, title not recorded, 2026-10-06, <https://learn.microsoft.com/en-us/windows/apps/develop/smart-app-control/overview>.
- [MS-SMARTSCREEN] Microsoft, page on SmartScreen reputation, title not recorded, 2026-08-17, <https://learn.microsoft.com/en-us/windows/apps/package-and-deploy/smartscreen-reputation>.
