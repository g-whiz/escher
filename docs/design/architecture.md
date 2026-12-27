# Architecture Design

| Field | Value |
| --- | --- |
| Status | Living document |
| Date | 2026-12-27 |
| Applies to | The workspace crates, the conventions between them, and the decisions that bind them |

## 1. Scope

This document fixes, once, what the crate design documents share: the crate boundaries, the data flow between crates, the conventions, the testing strategy, and the decisions of the owner with the proposed defaults. The research documents often give one formula in several conventions, and two crates that pick different ones compile together and produce wrong images with no error.

These documents own the rest:

- `docs/design/signature.md`, `geometry.md`, `group.md`, `domain.md`, `render.md`, `scene.md`, `project.md`, `cli.md`, and `gui.md` specify one crate each (`DEC-1`).
- `docs/design/poc-plan.md` defines the milestone labels `M<n>` and the unverified statements `UNV-n`, and `docs/design/roadmap.md` the later releases.
- `docs/design/tooling.md` specifies the recipes, the continuous integration (CI) workflow, and the dependency policy.
- The subject-matter references under `docs/research/` state the mathematics.

## 2. Requirements Language

Best Current Practice (BCP) 14 defines the key words in this section.

The key words "MUST", "MUST NOT", "REQUIRED", "SHALL", "SHALL NOT", "SHOULD", "SHOULD NOT", "RECOMMENDED", "NOT RECOMMENDED", "MAY", and "OPTIONAL" in this document are to be interpreted as described in BCP 14 [RFC2119] [RFC8174] when, and only when, they appear in all capitals, as shown here.

### 2.1. Terminology

This document adds these terms to those of Section 2.2 of `docs/writing-documentation.md`:

- signature: A string in Conway's orbifold notation that names a planar symmetry group, such as `*732`, with the grammar of Section 3 of `docs/research/orbifold-notation.md`.
- canonical signature: The one form of a signature that `escher-signature` produces for every equivalent signature (`DEC-9`).
- general non-compact signature: A valid signature with an infinite order that is none of the 7 friezes, the triangle groups with ideal corners, and their rotation subgroups (`DEC-19`).
- geometry: One of spherical, Euclidean, and hyperbolic, as the sign of the Euler characteristic $\chi$ determines (Section 7.1 of `docs/research/orbifold-notation.md`).
- linear model: The representation of a geometry in which a point is a 3-vector, a wall is a unit normal, and an isometry is a 3x3 matrix (Section 5.1).
- model: A map of a geometry to the screen plane, such as the Poincare disk, the Klein disk, the upper half-plane, the band, or the lit ball for the sphere.
- model map: The map between the linear model and a model, in either direction.
- fundamental domain: A polygon $F$ whose images $gF$ under the group tile the geometry, together with the isometries that pair its sides.
- tile: One image $gF$ of the fundamental domain.
- side: One edge of the fundamental domain, which carries a wall, a pairing isometry, and a partner side.
- wall: The geodesic that contains a side, represented by a unit normal $u$.
- covector: The linear form $x \mapsto \langle x, u \rangle$ of a wall, in the bilinear form of its geometry.
- pairing isometry: The isometry $P_i$ of side $i$ that maps the neighbouring tile across that side onto the domain (Section 5.3).
- fold: The loop that maps a point into the fundamental domain by applying pairing isometries, and records the sequence of sides it applied.
- fold cap: The largest number of steps that the fold takes before it stops.
- sample: One point of the regular grid of points inside one pixel, whose colours are averaged into the colour of the pixel.
- colouring: An assignment of colours to tiles by the left cosets of a subgroup of finite index (Section 5.4).
- coset table: The table of the action of the generators on the cosets of a subgroup, in the standard form of GAP (Groups, Algorithms, Programming) (Section 7.2 of `docs/research/colourings.md`).
- low-index search: The search for the subgroups of index at most a bound, which give the colourings.
- reference arithmetic: An independent implementation of a formula in a high-precision floating-point type, used only in tests (Section 7).
- golden image: A small committed PNG image that a test compares with a fresh rendering (Section 7.2).
- unverified statement: A statement that the design relies on and that no cited source establishes, labelled `UNV-n` in `docs/design/poc-plan.md`.

## 3. Crates

### 3.1. Crate Table

The workspace has ten members under `crates/`. Every member inherits the workspace package fields and lints, sets `publish = false` (`DEC-22`), and declares no Cargo feature.

| Crate | Responsibility | Internal dependencies | External dependencies |
| --- | --- | --- | --- |
| `escher-signature` | Parse, validate, canonicalize, and classify a signature | None | `thiserror` |
| `escher-geometry` | Linear models and model maps | None | `glam` (`DEC-4`), `num-complex`, and `thiserror` |
| `escher-group` | Presentations, coset enumeration, low-index search, and colourings | `escher-signature` | `thiserror` |
| `escher-domain` | Build the fundamental domain of a signature with its shape parameters | `escher-signature`, `escher-geometry`, `escher-group` | `glam` and `thiserror` |
| `escher-render` | Turn a domain, a fill, and a view into pixels and a PNG file, and draw the masks of a colouring or an arrangement | `escher-geometry`, `escher-domain`, `escher-signature`, `escher-group` | `glam`, `num-complex`, `png`, `zune-jpeg`, and `thiserror` (`DEC-39`, `DEC-146`) |
| `escher-scene` | Choose the default colours, colourings, and arrangements and build the fills, for every front end | `escher-domain`, `escher-group`, `escher-render` | None |
| `escher-project` | Read and write project files | `escher-signature`, `escher-domain`, `escher-render`, `escher-group`, `escher-scene` | `glam`, `rawzip`, `serde`, and `serde_json` (Section 8 of `docs/design/project.md`) |
| `escher-cli` | The binary `escher`, with the commands `info`, `render`, and `render-masks` | `escher-signature`, `escher-domain`, `escher-render`, `escher-group`, `escher-scene` | `clap` with the derive API, `anyhow`, and `rayon` (`DEC-21`) |
| `escher-gui` | The window application, the binary `escher-gui` | `escher-signature`, `escher-domain`, `escher-render`, `escher-group`, `escher-scene`, `escher-project` | `glam`, `rayon`, `rfd`, `slint`, and, in the build script, `slint-build` and `winresource` (Section 10 of `docs/design/gui.md`) |
| `escher-reference` | The shared core of the reference arithmetic, the shared signature strategies, and file helpers, for tests only (Section 7.1) | None | `astro-float-num` and `proptest` |

The dev-dependencies are `insta`, `proptest`, `astro-float-num`, the reference-arithmetic crate of `DEC-3`, `i-slint-backend-testing`, `rawzip`, `allocation-counter`, `regex`, and `escher-reference`.

`escher-domain`, `escher-render`, `escher-project`, and `escher-gui` use the `glam` types that other crates of the workspace expose, so each declares `glam` itself, from the one entry in `[workspace.dependencies]` that DEP-2 of `docs/rust-coding-standards.md` requires.

### 3.2. Public Surface

Section 3 of each crate design document, and Section 4 of `gui.md`, specifies the public surface of the crate, and refines its names and signatures. These points bind more than one crate:

- `escher-signature`: `Signature` is valid by construction and in canonical form, and its `Error` carries the byte span of the offending input.
- `escher-geometry`: It has no vector or matrix type of its own (`DEC-4`), and one module per geometry, `hyperbolic`, `spherical`, and `euclidean`, of free functions over the `glam` types. The lift onto the ball of the sphere and its screen tangents are private to `escher-render`.
- `escher-group`: A search that stops at its budget or at a limit on what it stores returns a result complete to a lower colour count, and no error. `colour_of` maps a side sequence to a colour.
- `escher-domain`: `FundamentalDomain` holds its geometry, sides, vertices, and centre, and `verify()` evaluates numerically the checklist of Section 4.8 of `docs/research/fundamental-domains.md`. Each side holds its unit normal, covector, pairing isometry, partner side, pairing kind, and orientation. `side_presentation()` returns a `Result`. A `ParameterSpec` has a name, a kind, a range, and a default, and a unit from the first parameter that needs one. Ideal vertices are not part of it yet.
- `escher-render`: The type `View` is public. The screen map stays private. `PictureMap` lets a caller share one mask map between renderers without reading its values, and `picture_outline` gives the outline of the mask polygon on a picture (`DEC-88`). The `render_rows` of `Renderer` and of `Mask` render a band of rows into a buffer that the caller owns.
- `escher-cli`: The library target exposes only `run(args, stdout, stderr)` and its status type, so that most tests run the commands without starting a process.

### 3.3. Dependency Graph

The column "Internal dependencies" of Section 3.1 gives the edges, and the graph has no cycle.

`escher-reference` is only a dev-dependency (Section 7.1), so it adds no edge to the graph.

Every path dependency between members carries a version (TOOL-25 of `docs/design/tooling.md`).

### 3.4. The Geometry Enum

The enum `Geometry`, with the variants spherical, Euclidean, and hyperbolic, lives once, in `escher-signature`, as the result of the classification (`DEC-26`). `escher-geometry` needs no such enum, because it exposes one module per geometry.

### 3.5. Reasons for the Dependency Choices

`glam` types appear in the public signatures of `escher-geometry` and `escher-domain`, so DEP-3 of `docs/rust-coding-standards.md` makes `glam` a public dependency of both, and of every other library crate that puts a `glam` type in a public signature. For each such crate, DEP-3 requires these points, a cost that the owner accepts (`DEC-4`):

- The version of `glam` is part of the crate's own version.
- `glam` is below version 1.0, so the crate stays below version 1.0 for as long as it exposes `glam`.
- Every breaking upgrade of `glam` is a breaking change of the crate and is released as one.

No `glam` type appears in an `Error` or an `ErrorKind` (ERR-2), and no type of `num-complex`, `png`, or `zune-jpeg` appears in a public signature of a library crate.

`rayon` sits in the two applications, `escher-cli` and `escher-gui`, and the renderer exposes a row-band operation, because CONC-4 of `docs/rust-coding-standards.md` forbids a library to start threads that the caller cannot see.

## 4. Data Flow

### 4.1. To a PNG Image

The command `render` turns a signature into a PNG file in these steps:

1. `escher-signature` parses the signature string, validates it, and gives a `Signature` in canonical form.
2. `parameters` gives the parameter specifications of the signature. The `name=value` settings of the user override the defaults and are checked against each range.
3. `build` gives a `FundamentalDomain`. `verify()` runs in tests, behind `info --check`, and in `build_with` for the domains that `DEC-48`, `DEC-53`, and `DEC-60` guard.
4. When the user names a colouring by its id, `side_presentation()` and one run of the low-index search for the colour count of the id select one coset table (`DEC-44`). The colours of the user, or the first entries of the built-in palette, fill its cosets (`DEC-39`). The alias `one` needs no search, and neither does `parity` on a domain whose sides all reverse orientation. On another domain, `parity` and the default colouring run the search for 2 colours (`DEC-72`). `DEC-91` states how an image fill changes this step.
5. The renderer processes each sample of each pixel in these steps:
   1. It maps the screen position through the view to a position in the model.
   2. It maps the model position to a point of the linear model, or to "outside the model".
   3. It runs the fold. The fold finds the first side whose covector test is violated, applies the pairing matrix of that side, records the side, and stops at the fold cap. It does not renormalize the point (Section 9.3).
   4. For a colouring by cosets, it computes the coset from the recorded side sequence with `colour_of` (Section 5.4).
   5. It computes the screen distance to the nearest side (`DEC-28`), or with the intrinsic border unit the distance in the geometry.
   6. It chooses the fill colour or the border colour, with shading on the sphere. For an image fill, the fill colour is the image of its coset, sampled as `DEC-88` states.
6. The renderer averages the samples of each pixel in linear light, encodes the result as 8-bit sRGB (standard Red Green Blue), and writes it with the `png` crate with the sRGB chunk.

Averaging in linear light is a project convention that no research source backs.

These options replace parts of the steps, and the cited sections of `docs/design/render.md` specify them:

- `--wythoff`: Step 4 builds the Wythoff construction from the marks, with no search. In step 5, the perpendiculars of the construction take the place of the sides for the border, and the face type of the folded point gives the colour (Sections 5.24 to 5.27).
- `--arrangement`: Step 4 builds the whole face of each face type, and one run of `free_classes_of_index` at the index of the id lists the arrangements, among which the id selects one (`DEC-115`). With `upright`, no search runs, and Section 5.44 replaces the coset in the next step. In step 5, the coset of the forward trace of the side sequence names the picture and the stabilizer element that carry the folded point to a point of the flat face polygon, where the renderer samples the paint (Sections 5.29 to 5.31 and 5.35).
- `--centre`: In step 5.2, the view applies to the point and its screen tangents the translation that maps the origin to the named corner. The fold and every later step run unchanged (Section 5.34).

The command `render-masks` runs steps 1 to 3 and chooses the colouring or the arrangement as in step 4. `escher-render` then draws one mask for each colour or picture, and the command line writes each to its own file (`DEC-87`, `DEC-127`, `DEC-144`).

### 4.2. To the Information Output

The command `info` runs steps 1 to 3 of Section 4.1 with the default parameters, reads the side presentation of a built domain, runs the low-index search on it up to the maximum colour count, and renders no pixels. Section 5 of `docs/design/cli.md` specifies the lines that it prints.

## 5. Cross-Crate Conventions

Every crate follows the conventions of this section. A crate that departs from one of them computes with the same types as its neighbours and gives wrong results with no error, so a crate design document MUST NOT change a convention here except by a change to this document.

### 5.1. Linear Models and the Minkowski Form

The hyperbolic plane uses the Minkowski form with the time coordinate last:

$$\langle x, y \rangle = x_1 y_1 + x_2 y_2 - x_3 y_3$$

This is the case $n = 2$ of the form of [CFKP] (Section 2.2 of `docs/research/geometry-models.md`). The hyperboloid is $\lbrace x : \langle x, x \rangle = -1, \ x_3 > 0 \rbrace$ (Section 3.1 of the same document). The sphere is the unit sphere with the dot product, as [KC24] treats it (Section 11.1). The Euclidean plane is the affine plane $x_3 = 1$, which is a project convention with no research source.

A point is a `glam` `DVec3` with the time coordinate as its last component (`DEC-4`). The bilinear form of each geometry, the reflections of Section 5.2, and the side test are free functions of `escher-geometry` over the `glam` types.

Section 2.4 of `docs/research/geometry-models.md` records which sources put the time coordinate last. Formulas from the time-first sources [W-HYPERBOLOID], equation 1 of [HT], and [OBL] are not used unless the crate design document records them as unverified, because a conversion between conventions is a derivation that no source checks.

### 5.2. Walls, Normals, and the Side Test

A wall is a unit normal $u$, spacelike in the hyperbolic case, stored with its covector. A point $x$ is inside the domain where the covector of every side gives $\langle x, u \rangle \le 0$. Normals therefore point outward, and a positive value means that the point is outside that side. Section 9.2 adds the tolerance.

In the Euclidean plane a normal cannot carry the offset of its line, so the covector of the line $a_1 x_1 + a_2 x_2 = t$ with $a_1^2 + a_2^2 = 1$ is $(a_1, a_2, -t)$, its normal is $(a_1, a_2, 0)$, and the side test is the dot product of the covector with the point $(x_1, x_2, 1)$, with the same sign rule.

The reflection in the wall of $u$ is $x - 2 \langle x, u \rangle u$ in the spherical and hyperbolic cases, from equations (6.4) and (6.6) of [DAVIS] (Section 7.4 of `docs/research/geometry-models.md`). The Euclidean form, equation (6.3) of [DAVIS], uses a point $x_0$ of the wall. Its form as a matrix on the plane $x_3 = 1$ is part of `UNV-26`.

### 5.3. Sides, Pairings, and Generators

Side $i$ carries the isometry $P_i$ that maps the neighbouring copy of the domain across that side onto the domain. The abstract generator of side $i$ is the group element whose image of the domain is that neighbour, which is $P_i^{-1}$. A tile is $gF$.

A word in the generators is read left to right as the product left to right, so the word $s_a s_b$ is the group element $s_a s_b$, and evaluated as matrices it is the matrix product in that order. This is a convention of this document, and every crate that turns a word into an element, or an element into a word, follows it. No source read states the cycle relators of a domain as words in this convention, which is `UNV-32`.

### 5.4. Colourings

The tile $gF$ takes the colour of the left coset $gS$, as [FRETTLOH2008] p. 3 does (Sections 2.3 and 4.1 of `docs/research/colourings.md`). Each subgroup $S$ of finite index gives its own colouring, and the command line uses one valid colouring for each conjugacy class (`DEC-37`). A colouring is valid when no two tiles that share a side have the same colour (`DEC-65`). `escher-group` tests it as the condition that no side generator lies in $S$ (GRP-42 of `docs/design/group.md`), and that the two agree is `UNV-35`.

The coset tables of `escher-group` hold right cosets. For a fold that applies the sides $i_1, \ldots, i_n$ in that order, the colour of the sample is the number of the right coset $S g^{-1}$ with $g = s_{i_1} \cdots s_{i_n}$. GRP-38 of `docs/design/group.md` states the rule and its one implementation (`DEC-40`). Coset 0 is the colour of the fundamental domain itself. No source states the rule, so it is part of `UNV-17`.

### 5.5. Units

These units hold in every crate and on the command line:

- A width in pixels is in output pixels, not in samples.
- An intrinsic width is in the metric of curvature $-1$ (Section 2.2 of `docs/research/geometry-models.md`) or of the unit sphere.
- The Euclidean unit is the normalization length of the domain (`DEC-17`).
- Angles are in degrees on the command line and in radians inside the crates.
- A distance parameter of a matrix is the full distance. Section 2.4 of `docs/research/geometry-models.md` records that Lorentz matrices take the full distance and $SL(2, \mathbb{R})$ matrices half of it.

### 5.6. Parameter Names

A shape parameter is named `<cut-kind><index>.<quantity>`, such as `slice1.length`, `tube1.twist`, `handle1.length`, and `cap1.length`. The cut kinds are SymmHub's keys in lower case (Sections 8.4 and 8.13 of `docs/research/fundamental-domains.md`). The index counts from 1 within each cut kind. Euclidean parameters have plain names.

The hyperbolic reflection polygons have two cut kinds, both with the quantity `length` (`DEC-47`). DOM-45 of `docs/design/domain.md` states their order, ranges, and defaults:

| Cut kind | Example | What it names |
| --- | --- | --- |
| `cornerpair` | `cornerpair1.length` | A corner pair: two consecutive corners of order 2, and the mirror side between them, whose length the parameter sets |
| `slice` | `slice1.length` | A slice: a cut of the polygon, and the distance between the two walls that it joins, which the parameter sets |

The name `cornerpair` stays distinct from the cut kind of a pair of cone points, which SymmHub keys as `conePair`.

The Euclidean signatures have two plain parameters, `aspect` first and `skew` second. DOM-53 of `docs/design/domain.md` states their ranges and defaults:

| Name | Signatures | What it names |
| --- | --- | --- |
| `aspect` | `*2222`, `2222`, `o`, `**`, `xx`, `*x`, `22*`, `22x`, and `2*22` | The length of the base of the rectangle or parallelogram of the domain over its height. For `2222`, the `aspect` of the rectangle of `*2222` that its domain doubles |
| `skew` | `o` and `2222` | The first coordinate of the second lattice vector divided by the length of the first (`DEC-52`) |

`escher-domain` derives the names from the canonical signature only, so equivalent signatures give the same names. One twist unit applies to all cut kinds (`DEC-14`, `UNV-9`).

### 5.7. Colouring Identity

A colouring id is `<colour count><letter ordinal>`, such as `1a`, `2a`, and `3b`. GRP-37 of `docs/design/group.md` defines it as the rank of the standard coset table among the colourings that the command line uses, one for each conjugacy class (`DEC-43`, `DEC-71`). An id depends on the canonical signature and on the numbering of the sides of the domain, and never on parameter values, the search limit, or the budget. The numbering of the sides is therefore part of the contract of `escher-domain` (DOM-37 of `docs/design/domain.md`). Section 5.1 of `docs/design/scene.md` states the aliases `one` and `parity`.

### 5.8. Error Model

Each library crate except `escher-reference` has one `Error` with an `ErrorKind`, as ERR-1 to ERR-5 of `docs/rust-coding-standards.md` define. A valid signature whose class has no construction returns the kind "unsupported signature".

A general non-compact signature returns that kind throughout the proof of concept (`DEC-19`). `escher info` still parses and classifies it. `escher render` MUST print a diagnostic that names the signature and says that rendering it is not supported, and MUST exit with a non-zero status, so that a caller never mistakes a missing image for a rendered one.

The binary `escher` uses `anyhow`, prints the chain of sources, and draws the caret under the byte span by hand.

### 5.9. Determinism and Resource Limits

The crates use no random jitter, so two runs with the same input give identical output. Escher handles degenerate positions explicitly instead.

Each crate design document states, in its Security Considerations, its limits for untrusted input, such as the maximum order, the signature length, the image size, the fold cap, and the search budget. The crate returns an error when an input exceeds one.

### 5.10. Competing Conventions

This table records the pick for each topic on which the sources differ:

| Topic | Pick | Support |
| --- | --- | --- |
| Time coordinate | Last | Sections 2.4 and 14 of `docs/research/geometry-models.md` |
| Sign of the side test | Outward normals, a positive value is outside | Section 2.4 of `docs/research/symmhub.md`, Section 2.3 of `docs/research/rendering.md` |
| Cosets of a colouring | Left cosets, numbered through the right coset $S g^{-1}$ of the table (Section 5.4, `DEC-40`) | Sections 2.3 and 4.1 of `docs/research/colourings.md`. The numbering is `UNV-17` |
| Cosets of a coset table | Right cosets and a right action, with coset 0 the subgroup (`DEC-36`) | Section 7.21 of `docs/research/colourings.md` |
| Band | The strip $\lvert \operatorname{Im} w \rvert < 1$ with $w = \frac{4}{\pi} \operatorname{artanh} z$. [B1] prints $2/\pi$, which the research, and no source, calls inconsistent | Sections 5.1 and 14 of `docs/research/geometry-models.md`, Section 2.3 of `docs/research/rendering.md` |
| Disk and half-plane | The map $\eta(z) = (iz + 1)/(z + i)$ of [RAT], Exercise 4.4.4, p. 126, from the half-plane to the disk (`DEC-75`) | Sections 4.1 and 4.3 of `docs/research/geometry-models.md`, Section 2.3 of `docs/research/rendering.md` |
| Glyphs | `o` for a handle and `x` for a crosscap, never `o` for a crosscap | Sections 2.5 and 3.3 of `docs/research/orbifold-notation.md` |
| Reversal of a single boundary | The conditional rule of [CH] | Sections 2.5 and 4.1 of `docs/research/orbifold-notation.md` |
| Direction of commutator and conjugation | As [CH] gives them for the Conway presentation | Section 9.1 of `docs/research/orbifold-notation.md`, Section 2.5 of `docs/research/fundamental-domains.md` |
| Twist | One Escher convention | Section 12 and gap G11 in Section 13.2 of `docs/research/fundamental-domains.md`, where the research makes no recommendation |

## 7. Testing Strategy

### 7.1. Layers

The tests form these layers, in the order in which they catch defects:

1. Unit tests beside the code (TEST-1), with the failure paths and their error kinds (TEST-6).
2. Property tests with `proptest`, with the regression files committed (TEST-9).
3. `insta` snapshots of the information text and the diagnostics (TEST-2).
4. Reference arithmetic.
5. Domain certificates: `verify()` and the exhaustive check of a finite group, run over corpora of signatures and over random parameters.
6. Tables from the research, such as the Euclidean, spherical, and frieze signatures and Frettloh's tables.
7. Oracles that compare two independent computations: the border mask against tile identity, the same point across models, the borders of `pqr` inside the borders of `*pqr`, and the side presentation against the Conway presentation.
8. Golden images.
9. One integration-test binary per crate (TEST-10) and one smoke test of the binary `escher` as a process.

The reference arithmetic is an independent implementation, in a high-precision type and in test code only, of the few formulas that matter: the forms, the reflections, the constructions of the triangle and of the reflection polygon, the model maps, and the replay of a fold. It is not a generic instantiation of production code, so a transcription error is not shared between the code and its test. The design document of each crate that uses it gives the working precision and the tolerances that are part of a contract of the crate, and the tests hold every other tolerance (TEST-13).

The test support crate `escher-reference` holds the shared core of the reference arithmetic (`DEC-70`, TEST-15): the precision of 256 bits with rounding to nearest, ties to even, the scalar, vector, and matrix operations and the cross product, the constants and functions of the high-precision type, `normalize` onto the hyperboloid, the hyperbolic distance, complex arithmetic on pairs of the high-precision type, the reference maps from the half-plane, the band, and the Klein model to the disk and their inverses, with the complex hyperbolic tangent and the logarithm on the right half-plane that the band maps use, and `Worst`, which records the worst case of a bound. It also holds the signature strategies that the property tests of `escher-domain` and `escher-cli` share, `order` and `structured_text`, with the helper `order_text` that they use (Section 8.3.1 of `docs/design/cli.md`). For the tests of `escher-cli` and `escher-gui`, `link_file` makes a symbolic link, and `not_unicode` makes a name that is not valid Unicode. It depends only on `astro-float-num` and `proptest`, so it shares no code with the crates under test. Every other crate uses it only as a dev-dependency. Their tests import its items by name, with no re-export (API-10), and each crate keeps in `tests/<name>/reference.rs` only what it alone uses, with any methods that it adds to `Reference` in a crate-private extension trait (API-17).

Only tests call the crate, so it panics when a bound fails, has no error type, and is exempt from Section 5.8. Its unit tests compare its arithmetic with known values, which catches a wrong precision or rounding argument but does not establish correct rounding (`UNV-25`). It has no integration-test binary, and the recipe `coverage` leaves it out of the report.

### 7.2. Golden Image Tests

TEST-14 of `docs/rust-coding-standards.md` states the general rule for a golden image test (`DEC-6`). The golden image tests of the proof of concept take this form:

- A golden image is a small PNG file with fixed options, committed under `tests/<suite>/golden/` of its crate.
- The test compares the rendered image with the decoded golden file channel by channel, in linear light, because samples are averaged in linear light. It has two limits: the largest allowed difference, which is the weight of one sample in the sample grid plus the size of one 8-bit sRGB step at the stored value, and the number of pixels allowed to differ, which comes from a measurement that the test repeats and asserts (Section 8.4 of `docs/design/render.md`).
- On failure, the test writes the actual image and the difference image under the directory that `CARGO_TARGET_TMPDIR` names.
- Golden files change only through the recipe `update-golden` (Section 14.2 of `docs/design/tooling.md`).

## 8. Performance

This section is non-normative. The design expects the default image of a compact hyperbolic triangle group to render in about one second on all cores, at a cost proportional to pixels times samples times the mean number of folds times the number of sides. The second expectation is unmeasured.

The output of `--stats` is the measurement, read by hand. No test asserts a time.

Both applications parallelize over rows with `rayon` (Section 3.5). Two optimizations wait until a measurement asks for them: seeding the fold from the neighbouring pixel, which [VGRG] publishes (Section 4.1 of `docs/research/rendering.md`), and single instruction, multiple data (SIMD) code.

## 9. Numerical Robustness

### 9.1. Fold Cap

The number of folds has no upper bound in a hyperbolic group ([NS], Section 4.7 of `docs/research/rendering.md`), so the fold stops at a cap. `DEC-7` gives the default cap and the colour of a sample that reaches it.

### 9.2. Wall Tolerance

A side counts as violated only when its covector value exceeds a tolerance relative to the size of the coordinates. Tests cover points on walls and on vertices, because no source covers this behaviour (`UNV-3`).

### 9.3. Normalization

The fold does not renormalize the point, neither inside its loop nor after it (`DEC-31`), because renormalization inside the loop changes which sides the fold applies near the rim of the disk and can return infinite coordinates. Scaling the point by a power of two changes no side that the fold applies. Section 6.1 of `docs/design/render.md` states how the renderer decides on the point without normalizing it.

The renderer accumulates no matrix. It carries the vectors that the border estimate needs through the same pairings as the point. Long folds are tested against reference arithmetic, because [FWW], of which only the abstract was read, reports a growth of error in Lorentz products.

### 9.4. Limit Circle

A point at distance $d$ from the centre lies at $1 - \Theta(e^{-d})$ in the Poincare disk (Section 8.3 of `docs/research/geometry-models.md`). This is the research's reading of the exponent that [KC24] prints, and it is part of `UNV-4`. Samples outside the disk take the background. The rim is where samples reach the fold cap.

### 9.5. Ideal Vertices

No source establishes that the fold applies at an ideal vertex (item 3 of Section 13.1 of `docs/research/rendering.md`, `UNV-23`). The design expects samples near an ideal vertex not to converge, so they reach the fold cap and take the colour of Section 9.1.

### 9.6. General Position

The linear model uses unit normals and matrices, and no circles. The design therefore expects no counterpart of the circle close to a line that SymmHub's note on general position warns about (Section 15.2 of `docs/research/symmhub.md`). No source confirms this expectation.

## 10. Decisions

Each label `DEC-n` has one entry, in Section 10.1 when the owner decided it and in Section 10.2 when it is a proposal. A label with a part of each has an entry in both.

### 10.1. Decisions of the Owner

These decisions bind every design document until the owner changes them. Section 3 of `docs/design/roadmap.md` records those for the later releases, and Section 3 of `docs/design/gui.md` those for the window and its project files.

Goals of the proof of concept:

- The tool is a Linux command-line tool that renders PNG images of a symmetry given in orbifold notation, 512 by 512 pixels by default and configurable.
- It draws polygons with black borders, fills a representative set of them with colours that the user chooses, and has settings such as the border thickness.
- A separate information command reports how many polygons the representative set has, which is how many colours can be chosen, and whether the symmetry is spherical, Euclidean, or hyperbolic.
- Hyperbolic symmetries render in the Poincare disk first and by default, then in the half-plane, band, and Klein models, and after the proof of concept in other models, such as Vladimir Bulatov's star model.
- Spherical symmetries render with simple Phong shading.

Scope and staging:

- The proof of concept covers the set of signatures of `DEC-64`. The general hyperbolic signatures, including handles and crosscaps, come later by porting SymmHub's pipeline, which is under the MIT licence.
- The parser accepts parentheses for orders of 10 or more, and both the infinity sign and `(inf)`, and `info` classifies such signatures.
- Every signature has a default, most symmetric shape. `info` reports the number, names, and ranges of the free parameters, and `render` accepts `name=value` settings.

Image content:

- The polygons are copies of the fundamental domain. Colourings are coset colourings from subgroups of finite index, found by a low-index search that the project implements itself, because no Rust crate provides one.
- `info` reports the colourings up to a maximum colour count, 12 by default and changeable by an option, each with a short id. `render` takes a colouring id and a list of colours, with a built-in palette as the fallback.
- Borders have a width in screen pixels by default, and an intrinsic width in the metric of the geometry as an option.
- Antialiasing uses supersampling with a configurable grid first. Analytic smoothing is the roadmap item `M14`.
- The star, ring, and bent band models of the hyperbolic plane go to the roadmap.
- The sphere is a lit ball in orthographic projection with a single light, and its viewing rotation is adjustable on the command line.
- Each signature and model has one canonical view, centred on the fundamental domain, and a view centred on a corner (`DEC-130`). Other view control, which is rotation, shift, and zoom, is part of `escher-render` (Sections 5.34 and 5.38 of `docs/design/render.md`), and on the command line it is a roadmap item.
- The proof of concept fills each polygon with a solid colour for its coset, except for the image fills of `DEC-66` and `DEC-110`. The owner abstracts a later motif as a colour sampler (Section 3.4 of `docs/design/roadmap.md`), and the proof of concept defines no interface for one (`DEC-88`).

Engineering:

- The representation is the linear model: points are 3-vectors with a bilinear form per geometry, reflections are unit normals, and isometries are 3x3 matrices. Conformal circles and complex numbers appear only where a model map or the port of SymmHub needs them.
- The workspace has one crate per concern, each with its own design document.
- The dependencies are the picks of `docs/research/rust-ecosystem.md`, except that no colour crate is a dependency (`DEC-29`, `DEC-39`).
- Work proceeds on unverified statements. Each is flagged in its design document, tested numerically against high-precision reference arithmetic, and tracked until a source or a Lean proof closes it. No unverified statement blocks the proof of concept.
- Lean is not part of the proof of concept. It is a roadmap workstream that starts after the requested sources are read, beginning with what the fold depends on. The elan installer has no checksum verification, so it is pinned by the digest of its GitHub release asset.

Labelled decisions:

- `DEC-3`, reference arithmetic: astro-float, through its number crate `astro-float-num`, because it is pure Rust under the MIT licence and a native build of MPFR would rebuild in every CI job. One comparison against MPFR is to be recorded (`UNV-25`).
- `DEC-4`, linear algebra: the `glam` types `DVec2`, `DVec3`, and `DMat3`, and `num-complex`, with no vector or matrix type of the project's own, because much of the logic moves to Slang after the proof of concept.
- `DEC-5`, Miri: the project uses neither Miri nor the nightly toolchain, because the workspace denies `unsafe_code`. TEST-7 of `docs/rust-coding-standards.md` states the check for a crate that opts out of that denial. The Slang work does not use Miri here either, because the Slang library does that itself.
- `DEC-12`, view of a rotation signature: the canonical view of `pqr` is the view of its starred signature `*pqr`, centred on the original reflection domain, so that `732` and `*732` show the same tiling in the same place.
- `DEC-18`, MIT notice: ported SymmHub code carries its MIT notice in a notices file at the repository root and in a section of the crate-level documentation of each crate with ported code, from the first change that ports such code. That change records it in `AGENTS.md` and `docs/design/tooling.md`. `UNV-24` tracks the open licence question.
- `DEC-19`, completion: the general non-compact signatures are not part of the proof of concept and are a workstream of Section 4 of `docs/design/roadmap.md`, because the research records no implementation for them.
- `DEC-21`, threads: `rayon` in the binary. Miri reported undefined behaviour inside `crossbeam-epoch` 0.9.21, a dependency of `rayon`. The owner accepts this for the proof of concept and wants developer work kept minimal until a minimum viable product exists. No check of this repository looks for the behaviour. The option `--threads` is part of the design.
- `DEC-28`, border estimate: the gradient form. No source states this construction in the linear model (`UNV-15`).
- `DEC-29`, colour input: hexadecimal only, in the forms `#rgb` and `#rrggbb`, read by a small parser of the project, with no colour crate, because `palette` fails the ban on duplicate versions.
- `DEC-30`, existing output file: `escher render` replaces it without asking, with no `--overwrite` option.
- `DEC-37`, one colouring for each subgroup: every subgroup of finite index is its own colouring with its own id, every conjugate included. The command line counts, lists, and accepts one valid colouring for each conjugacy class, because the full list is too long to be useful. GRP-44 of `docs/design/group.md` states which one.
- `DEC-38`, the colourings in `info`: by default the number of colourings of each colour count, and with an option every colouring with its id.
- `DEC-39`, the palette: a fixed table of 12 colours in `escher-scene`, with no colour crate. A colouring with more colours needs `--colours`.
- `DEC-63`, order of the rest of the proof of concept: `M20`, `M12`, `M13`, `M21`, `M22`, `M23`, `M24`, the milestones of `DEC-114` with `M27` (`DEC-133`) after `M25`, and the completion audit `M19` last.
- `DEC-64`, deferral: `M14` to `M18` go to the roadmap with their labels. The completed proof of concept renders the 17 Euclidean groups, every spherical signature within the limits on its orders, and the compact hyperbolic reflection triangles and reflection polygons with 4 to 8 corners, with their rotation signatures.
- `DEC-65`, valid colourings: "A colouring is valid if and only if no adjacent polygons share a colour." Two polygons are adjacent when they share an edge. `info` and `render` use the valid colourings only, and the colouring with one colour stays available as an exception, as `one` or `1a`.
- `DEC-66`, polygon masks and image fills: `render-masks` writes, for an orbifold and a colouring, one PNG mask of one fundamental polygon for each colour. The user makes images from the masks and passes them as fills, for example `image:/path/to/file.png`. A tile that is a mirror image of the masked tile shows the image mirrored. Research into external tools is out of scope.
- `DEC-67`, Schlafli symbols in `info`: the symbol of the regular tiling of a signature and of its dual, for regular tilings only, such as `{7,3}` and `{3,7}` for `*732`, with no `--dual` option.
- `DEC-68`, Wythoff constructions: the first version, milestone `M23`, takes on or off marks on the mirrors and one solid colour for each face type (Section 5.24 of `docs/design/render.md`). Group colourings of the faces and the rest of the work beyond the first version stay in the roadmap (Section 4.2 of `docs/design/roadmap.md`).
- `DEC-69`, largest corner order: 100, and 50 for $n$ in `2*n`, because nobody uses higher orders and the tests at order 1000 took most of the test time. These parts sized for order 1000 stay as they are: the fold cap of `DEC-7`, the coset limit of `DEC-33`, the limit on expanded relator letters of `docs/design/group.md`, and in `docs/design/domain.md` the bounds of Section 9.3 and the refusal of a double by the guard of DOM-44, which no test reaches.
- `DEC-70`, test support crate: the reference arithmetic that the tests of `escher-geometry`, `escher-domain`, and `escher-render` share lives in one unpublished crate, which they use only as a dev-dependency. Section 7.1 describes that crate, `escher-reference`.
- `DEC-71`, ids of the valid colourings: the ids number the valid colourings of each colour count that the command line uses, with no gap, in the order of `DEC-43`.
- `DEC-72`, default colouring: the valid colouring with 2 colours when the domain has one, and one colour otherwise.
- `DEC-73`, counts in `info`: only the valid colourings are counted and listed. The colouring with one colour is neither, except for the domain of `1`, whose one tile has no neighbour.
- `DEC-75`, map from the half-plane to the disk: $\eta(z) = (iz + 1)/(z + i)$ of [RAT], Exercise 4.4.4, p. 126, so that the picture of the half-plane sits the same way up as the picture of the disk. The choice is part of `UNV-13`.
- `DEC-76`, canonical views of the other hyperbolic models: the image of the centre of the disk lies at the centre of the image, which is $i$ in the half-plane and 0 in the band and the Klein model. The Klein model has the scale and the margin of the disk. The band and the half-plane fill the image with no margin, with one model unit over half the image height, the edges of the band on the top and bottom edges of the image, and the real axis of the half-plane on the bottom edge.
- `DEC-77`, `--model` on a Euclidean or spherical signature: no effect and no diagnostic.
- `DEC-78`, limits of an intrinsic border width: those of a width in pixels, a finite number from 0 to 1024, in every geometry, with the same error kinds and texts.
- `DEC-79`, default border width: 1 with the pixel unit and 0.05 with the intrinsic unit, because an intrinsic width of 1 can cover whole tiles. `escher-render` keeps its one default of 1, and the command line passes 0.05.
- `DEC-92`, limits of an image fill: exactly the size limits of an output image, 16384 pixels on a side and $2^{26}$ pixels, checked from the header before the texels are allocated, with the same error texts. No budget of pixels is shared by the images of one render.
- `DEC-93`, flat masks: a mask shows the domain as a Euclidean polygon with straight edges. The design chooses the map from the domain, so that "when editing the fill images, I need to be able to use the masks to test that the domain fill images tile correctly across borders".
- `DEC-94`, details of the flat masks:
  1. On the sphere, a flat triangle keeps the right angle where there is one, then the angle of the next smallest corner order, and adjusts the last corner. `DEC-95` gives the outline of a hyperbolic tile.
  2. Only the edges must match. Copies laid edge to edge show the true seam, and they need not close up around a corner.
  3. The user learns what goes next to what from a colour-coded border on each edge of each mask, not from a printed table.
  4. `render-masks` writes one mask file for each colour.
- `DEC-95`, shape of the mask polygons: the owner accepts the thin flat triangles that the rules of Section 10.2 give for extreme domains. Every hyperbolic tile, triangles and doubles included, takes the outline on which the scale of the picture is the most even.
- `DEC-96`, domains without a mask polygon: `Masks::new` and `Renderer::new` with an image fill refuse them with the existing diagnostic (Section 5.22 of `docs/design/render.md`). A construction for them is deferred to the roadmap.
- `DEC-97`, map of a picture on a hyperbolic tile: conformal, because "Smoother round looks best" in the images that the owner compared. The enlargement at sharp corners has no limit.
- `DEC-98`, coloured borders: the edges that can meet share one code colour in every mask file, and a mark shows how they meet.
- `DEC-99`, marks on the command line: `--wythoff` takes three digits `0` or `1`, one for each corner in the order in which `escher info` prints the signature, and a `1` makes the mirror opposite that corner active.
- `DEC-105`, number of fills: `--colours` takes exactly one item for each face type.
- `DEC-107`, scope of the constructions: every domain with exactly three sides of kind `Mirror`, which is every reflection triangle in the three geometries. Every other signature is refused.
- `DEC-110`, whole-face image fills: the user paints a whole picture, with no forced symmetry, on a flat mask of each kind of polygon of a tiling, and the tool puts it on every polygon of that kind (`M24`, Section 5.29 of `docs/design/render.md`). The polygon masks and image fills of `DEC-66` stay.
- `DEC-111`, flow of the whole-face fills: `info` lists the arrangements of a tiling by id. A mask command, given the tiling and an arrangement id, writes one flat regular polygon, with coloured edge borders: edges that meet share a colour, the black mark shows direction, and an edge that meets itself gets a colour of its own. `render` puts the painted picture on every polygon, turned or mirrored as the arrangement says.
- `DEC-112`, mirrored arrangements: arrangements in which some neighbours are mirror-image copies are offered too.
- `DEC-113`, first scope of the whole-face fills: the regular tilings.
- `DEC-114`, later scope: the tilings with several pictures of one polygon and those with several kinds of polygon are the last milestones of the proof of concept, before `M19`.
- `DEC-116`, map of a whole picture: a hyperbolic or spherical polygon takes its picture through one projection of the whole polygon from its centre, even where this strongly enlarges the middle of the picture, as on a large polygon of the ball (Section 5.31 of `docs/design/render.md`). The alternative that the owner compared, a map of each triangle of the polygon on its own, bends the picture along the mirrors.
- `DEC-122`, orientation of the flat face polygon: it is turned so that what is painted on it appears the same way up on the reference face in the default view. The design, not the owner, fixes the default view of each geometry whatever the view options say: the Poincare disk, the plane view, and the ball with no rotation.
- `DEC-123`, tick of edge 0: the face mask marks edge 0 with a short black tick at its midpoint, so that the edge numbers that `info` prints can be placed on the mask.
- `DEC-124`, several pictures of one polygon: an arrangement can need several pictures. The user picks it by id, gets one mask for each picture, and passes that many images. An edge between two pictures shares a border colour across the two masks, and the arrangements with more pictures are listed beside those with one (Section 5.30 of `docs/design/render.md`).
- `DEC-129`, more than three pictures: "we can allow more than 3 pictures. it should be at least one per colour in the colouring, right?" So `render` and `render-masks` accept every number of pictures that the index limit of the search allows. This document reads the second sentence only as a likeness of pictures to colours, which `DEC-126` uses, and point 49 of Section 11.3 of `docs/design/cli.md` puts that reading to the owner.
- `DEC-130`, renders centred on a corner: an option `--centre` of `render` puts a corner of the domain at the centre of the picture, as a change of the view only. Without it, the picture is unchanged.
- `DEC-131`, a corner named by its position: the option names a corner by its position in the order in which `info` prints the corners, because two corners can have the same order, and the help text documents it clearly.
- `DEC-132`, face masks: they do not follow `--centre`, so the rule of `DEC-122` keeps the default view.
- `DEC-133`, milestone of the centred renders: a small milestone of its own, `M27` (Section 5.34 of `docs/design/render.md`).
- `DEC-137`, consistent arrangements of several face types: one subgroup arranges the faces of every type, so every edge matches, and a face type can need several pictures.
- `DEC-138`, search limit of the arrangements: "raise the limit, unless it makes testing / CI run for too long (refuse if so)", so that `*732` with `111` can be searched.
- `DEC-147`, closing of the ring, 2026-12-26: a tiling whose colours do not match where the ring closes is refused, with a hint to try another colouring (Section 5.41 of `docs/design/render.md`).
- `DEC-149`, arms of the star, 2026-12-26: a star has 3 to 8 arms, all equal. The owner chose "All equal" when shown this range (Section 5.42 of `docs/design/render.md`).
- `DEC-151`, dragging in the star and the bent band, 2026-12-26: dragging moves the pattern, and the shape stays in place (Section 5.42 of `docs/design/render.md`).
- `DEC-156`, ends of the arms of the star and the bent band, 2026-12-26: "Rounded arms are fine, but the arm length should be configurable". The arms end in rounded tips, and the user sets their length (Section 5.42 of `docs/design/render.md`).
- `DEC-161`, equal pictures side by side, 2026-12-27: "The only situation in which the same pictures can touch is when one chooses the number of pictures that correspond to the number of distinct polygons in the picture." Heptagons alone can take one picture, and pentagons with octagons two. With any other number, `DEC-65` therefore also holds for pictures on polygons (Sections 2.1 and 6.2 to 6.4 of `docs/design/scene.md`).
- `DEC-162`, previews of the arrangements, 2026-12-27: "I do not like the use of the F letters in the arrangement previews, it looks very weird. In general, for the arrangements, you should just show colorings" (GUI-27 of `docs/design/gui.md`). The owner answered "Looks good" to pictures of these previews and of upright pictures (`DEC-163`).

### 10.2. Proposed Defaults

Every entry of this table is a proposal of an agent. It holds until the owner changes it, and a design document that relies on it cites its label. Where a design document is cited, it states the detail.

| Label | Topic | Proposed default | Reason |
| --- | --- | --- | --- |
| `DEC-1` | Names | The crates of Section 3.1 and one design document for each | One crate per concern. Availability on crates.io is checked only before publication |
| `DEC-2` | Plan and roadmap | `docs/design/poc-plan.md` and `docs/design/roadmap.md`, as plans without status | Section 3.6 of `docs/writing-documentation.md` |
| `DEC-6` | Golden images | As Section 7.2, compared in linear light | Samples are averaged in linear light |
| `DEC-7` | Render defaults | A 4 by 4 sample grid, a black border 1 pixel wide, a fold cap of 1500, and samples at the cap in the border colour. An opaque white background, and no `transparent` background. `--output` is required. The default colouring is that of `DEC-72`, and the default fill colours are `#e9c46a` and `#2a9d8f` | Every fold of the canonical image of `*(100)32` converges within the cap, which was sized for order 1000 and kept by the owner (`DEC-69`) |
| `DEC-8` | Input text | Features in any order, but text with two readings is rejected, as are whitespace and the empty string. Upper-case `O` and `X` and the infinity sign are accepted. An order 1 is dropped, with `1` as the trivial group (Section 4.2 of `docs/design/signature.md`) | Only input whose meaning is unambiguous is accepted. `UNV-20` |
| `DEC-9` | Canonical form | The feature order of [CH], cone orders descending with an infinite order above every finite order, each boundary at its largest rotation, boundaries descending, and every handle turned into two crosscaps when a crosscap is present. Parentheses from order 10, and `(inf)` in output (Section 7 of `docs/design/signature.md`) | No primary source defines a canonical form (`UNV-20`) |
| `DEC-10` | Signatures with infinity | Hyperbolic when $\chi < 0$, a frieze when $\chi = 0$, and rejected when $\chi > 0$ | `UNV-21` |
| `DEC-11` | Domain drawn for general signatures | The assembled polygon, with a Dirichlet domain only if `M17` needs one. The rotation subgroups double the reflection domain of their starred signature across the wall of side 1 (DOM-23 of `docs/design/domain.md`) | The port of SymmHub produces the assembled polygon |
| `DEC-12` | Canonical view | The centre is the normalized sum of the finite vertices, or in the Euclidean plane their mean, with these exceptions: $(0, 0, 1)$ for the lunes of `*nn`, `nx`, `*`, and `x` and for `1`, whose sum of vertices is zero or empty, the centre of the generating domain for a rotation domain and for a kite, and the centre of the rectangle or parallelogram for the other wallpaper domains. The whole disk or ball shows, with a small margin on the shorter side. The Euclidean tiling fills the image, whose shorter side spans 8 units of `DEC-17` (Sections 5.8 to 5.15 of `docs/design/render.md`) | A span that is a power of two makes the pixel size exact at power-of-two image sizes. The owner decided the view of a rotation signature (Section 10.1) |
| `DEC-13` | Default shapes | Regular where the orders allow. Otherwise SymmHub's initial length 2 without its jitter, and twist 0. A hyperbolic reflection polygon with four or more corners takes the polygon with an inscribed circle from the proof of Theorem 7.16.2 of [BEA], with each default length rounded to three decimals and clamped to its range of `DEC-14` | Determinism (Section 5.9). Beardon's polygon is sourced and exists for every polygon signature |
| `DEC-14` | Parameters | Names as Section 5.6. Every twist is a fraction of its length in $[-0.5, 0.5]$. The lengths of a hyperbolic reflection polygon have the closed range 0.5 to 3.5, and other lengths start from SymmHub's 0.3 to 4. `aspect` has the range 0.125 to 8 and the default 1, and `skew` the range -0.5 to 0.5 and the default 0. `render` takes settings and `info` does not | No source gives the ranges. Outside 0.5 to 3.5, many settings with up to 8 corners fail `verify()`. SymmHub's twist units are inconsistent (`UNV-9`) |
| `DEC-15` | Search work | A budget on the work of the colouring search, with truncation reported, and ids as Section 5.7. The owner decided which colourings count (`DEC-37`, `DEC-65`) | The time of GAP's low-index search grows exponentially with the index (Section 7.7 of `docs/research/colourings.md`) |
| `DEC-16` | Sphere | The rotation is three angles in degrees, the yaw, the pitch, and the roll, about fixed axes of the screen in that order, default 0, 0, 0. One white directional light fixed to the viewer, with the default direction $(-1, 1, 2)$. Phong shading by default, or none, with $k_a = 0.25$, $k_d = 0.75$, $k_s = 0.25$, and $\alpha = 32$ and a specular term that cannot clip a channel. Borders and unconverged samples are shaded like fills, before the samples of a pixel are averaged (Section 5.10 of `docs/design/render.md`) | A choice with no source, within the owner's decision of a lit ball with one light |
| `DEC-17` | Euclidean intrinsic unit | The normalization length of the domain: side 0 of a reflection triangle, and of the kites and doubles built from one, has length 1, the rectangle of `*2222` and the wallpaper domains of `o`, `**`, `xx`, `*x`, `22*`, `22x`, and `2*22` have area 1, and the domain of `2222` has area 2. `skew` changes no area | A project convention. With area 1, the number of tiles in the view does not depend on `aspect` |
| `DEC-20` | Other notations in `info` | Omitted until a primary source is read | Item 11 of Section 12 of `docs/research/orbifold-notation.md` |
| `DEC-22` | Publication | `publish = false` on every crate through the proof of concept | Nothing is published without the owner's go-ahead (TOOL-27) |
| `DEC-23` | Information format | Text, covered by snapshots, and declared unstable. A machine-readable form is a roadmap item | A snapshot shows every change to the text for review |
| `DEC-24` | Bad orbifolds | `info` exits with a non-zero status and a diagnostic | A bad orbifold corresponds to no group (Section 7.2 of `docs/research/orbifold-notation.md`) |
| `DEC-25` | Orders | 32-bit integers, with checked exact rational arithmetic, and a value that does not fit rejected as an overflow (Section 8 of `docs/design/signature.md`) | An overflow becomes an error and no wrong value |
| `DEC-26` | `Geometry` enum | In `escher-signature` | Section 3.4 |
| `DEC-27` | Performance budget | As Section 8 | No published benchmark exists |
| `DEC-31` | Normalization in the fold | No renormalization of the point, inside the fold loop or after it | Section 9.3 |
| `DEC-32` | Domain without a valid colouring with 2 colours | It renders in one colour by default (`DEC-72`), and `parity` for it is an error of `escher render` (CLI-34 and CLI-35 of `docs/design/cli.md`, RND-33 of `docs/design/render.md`) | One colour for an explicit `parity` would hide that the requested colouring was not drawn |
| `DEC-33` | Coset enumeration | The Felsch strategy with a closing pass, and a limit that counts every coset that a run defines, with the default 16384 and the maximum 1048576 (Sections 6.3 and 7 of `docs/design/group.md`) | It meets the hypothesis of the termination theorems for a finite index, and the closing pass makes a table rest on a sourced statement and not on `UNV-19` |
| `DEC-34` | Generator names and relator text | ASCII names numbered by kind in the Conway presentation, such as `g1` and `r1`, and `s0` upward by side index in the side presentation (Sections 4.4 and 5.1 of `docs/design/group.md`, Section 5.4 of `docs/design/domain.md`) | ASCII names need no replacement of characters, and side names from 0 match the index that the fold records |
| `DEC-35` | `escher info --presentation` | The Conway presentation and, when a domain is built, the side presentation, each with the group order by coset enumeration only for a spherical signature whose order is at most the default coset limit, and no option for the limit (Section 5.7 of `docs/design/cli.md`) | Two independent readings of the group can be compared |
| `DEC-36` | Side generators and coset tables | One generator for each side of a domain, with a pair relator for each pair of paired sides. Coset tables over right cosets with a right action, with coset 0 the subgroup and the column of each generator followed by that of its inverse | A colouring finds the generator of a fold step by its side index alone, and every source read uses right cosets |
| `DEC-40` | Colour of a sample | The number of the right coset $S g^{-1}$, traced from coset 0 through the inverse column of each side of the fold in reverse order (GRP-38 of `docs/design/group.md`) | On a prototype, no other trace gave the right colouring on every class. No source states the rule (`UNV-17`) |
| `DEC-41` | Search | The procedures of the handbook of Holt, Eick, and O'Brien with every relator used for deductions, every deduction pushed, a check of every complete table, an undo trail, and no subgroup argument, with one table for each conjugacy class, expanded into its subgroups (Sections 7.10 to 7.13 of `docs/design/group.md`) | The table layout and the relator lists of the enumeration serve the search unchanged. The pruning is unproved (`UNV-19`) |
| `DEC-42` | Limits of the search | An index limit with the default 12 and the maximum 64, a budget counted in table reads with the default $2^{28}$ and the maximum $2^{36}$, and at most 65536 colourings and $2^{22}$ table entries stored by one call. Runs by index only when the one run stops. A stop at a limit is no error (Sections 7.12 and 7.14 of `docs/design/group.md`) | Steps give the same result on every machine |
| `DEC-43` | Ids | The rank among the colourings of one set and colour count, in the lexicographic order of their standard tables, in lower-case bijective base 26 with up to 4 letters, only for a colour count that the search completed (GRP-37 of `docs/design/group.md`) | An id is independent of the limit and the budget |
| `DEC-44` | Colouring of `render` | `--colouring <id>` runs one search of the colour count of the id with the default budget, with no option for the budget. The default colouring runs a search only on a domain whose sides do not all reverse orientation (CLI-34 and CLI-43 of `docs/design/cli.md`) | The search of one colour count alone fixes its ids |
| `DEC-45` | Coset fill | A coset fill in `escher-render`, which records the sides of each fold in a buffer of the sample and calls `colour_of` (RND-36 to RND-40 of `docs/design/render.md`) | The coset cannot be carried forward through the fold (GRP-38 of `docs/design/group.md`) |
| `DEC-46` | Construction of a hyperbolic reflection polygon | SymmHub's corner pairs, slices, and sheets, applied to the corner order of the canonical signature, with each sheet turned only by a cyclic rotation. One boundary walk in double-double arithmetic gives the vertices, each rounded once to `f64`, with no weld and no solve for closure (DOM-39 to DOM-43 of `docs/design/domain.md`) | A plain `f64` walk fails `verify()` for many settings. SymmHub's exchange of features puts the corners of some signatures in the wrong order |
| `DEC-47` | Parameters of a reflection polygon | `cornerpair<k>.length` and `slice<i>.length`, listed as the corner pairs in the order of the signature, then the slices in the order of the cuts, $n - 3$ for $n$ corners | SymmHub's keys in lower case, taken from the canonical signature |
| `DEC-48` | Guard and limits of a reflection polygon | `build_with` returns the error kind `Numerical` unless the built polygon, or the double of one, passes the whole of `verify()` (DOM-44 of `docs/design/domain.md`). A polygon has 4 to 8 corners, each of order up to 100 (`DEC-69`), and more are refused with `LimitExceeded` (DOM-38) | `escher render` does not call `verify()`, so a setting could otherwise render a wrong polygon unnoticed |
| `DEC-49` | Placement of a reflection polygon | The centre at the origin, and vertex 0 on the positive first axis | The orientation of the image depends only on the signature and its settings |
| `DEC-50` | Rotation signature of a reflection polygon | `p1...pn` with 4 to 8 orders is the double of the polygon of `*p1...pn` at its default shape across the wall of side 1, with no shape parameter. Its side numbering and colouring ids are provisional until `M15` replaces the construction | The parameters of `p1...pn` need the cuts of a sphere with cone points, which `M15` brings |
| `DEC-51` | Domains of the Euclidean groups | Domains of the project's own, with nothing ported from SymmHub: the rectangle of `*2222` for the rectangular groups, a parallelogram for `o`, the kites of `442` and `632` for `4*2` and `3*3`, and the sheared hexagon for `2222` (DOM-50 and DOM-51 of `docs/design/domain.md`) | SymmHub pairs a side with itself, which DOM-26 forbids. No source states the pairings (`UNV-33`) |
| `DEC-52` | Skew | The first coordinate of the second lattice vector divided by the length of the first, positive when the second vector leans right. The domain of `o` has the lattice vectors $(w, 0)$ and $(\mathrm{skew} \cdot w, h)$, and that of `2222` is its hexagon under the shear $(x, y) \mapsto (x + \mathrm{skew} \cdot \mathrm{aspect} \cdot y, \ y)$. This settles `UNV-9` for the Euclidean plane as a project convention | No source gives a skew convention (gap G11). A fraction has no unit, so its range does not change with `aspect` |
| `DEC-53` | Guard of the wallpaper domains | `build_with` returns each of the nine wallpaper domains and `2222` only when it passes the whole of `verify()`, and the error kind `Numerical` otherwise (DOM-54 of `docs/design/domain.md`) | The constructions rest on `UNV-11` and `UNV-33`, and `escher render` does not call `verify()` |
| `DEC-54` | Domain lines of `info` | The `Domain` line has one form for a domain of mirrors only, one for paired sides only, one for both, and `no sides` for `1`. Further lines list the mirror sides and the kind of each pair (CLI-32, CLI-51, and CLI-53 of `docs/design/cli.md`) | `reverses_orientation()` cannot tell mirrors from glide reflections |
| `DEC-55` | Borders of a wallpaper domain | Every side of a domain draws a border, mirror or paired, with the same width and colour, so several groups share a picture (RND-44 and Section 5.14 of `docs/design/render.md`) | A tile is a copy of the domain, so its whole boundary is drawn |
| `DEC-56` | Domains of the spherical groups | Domains of the project's own: the kites of the doubles of `432`, `(2n)22`, and `n22` for `3*2`, `2*n`, and `n*`, the lune of `*nn` for `nx`, the lune of order 1 for `*` and `x`, and a domain with no side for `1` (DOM-58 and DOM-59 of `docs/design/domain.md`) | They reuse existing constructions and their accuracy. No source states the pairings (`UNV-34`) |
| `DEC-57` | Orientation-reversing spherical pairing | The variant `PairingKind::RotaryReflection`, which covers the antipodal map. Check 2 accepts it only on a spherical domain and `GlideReflection` only off it (DOM-61 of `docs/design/domain.md`) | `escher info` would otherwise print a false name. That every such isometry is a rotary reflection is unverified (item 33 of Section 15.1 of `docs/research/geometry-models.md`) |
| `DEC-58` | The trivial group `1` | A domain with no side, no vertex, and no corner, with the centre $(0, 0, 1)$ and the stored area $4\pi$ (DOM-62 of `docs/design/domain.md`) | `DEC-64` needs every spherical signature to render |
| `DEC-59` | Limit of `2*n` | $n$ up to 50, with the error kind `LimitExceeded`, which carries the limit (DOM-63 of `docs/design/domain.md`) | Its kite comes from the double of `(2n)22`, whose corner order reaches 100 at $n = 50$ |
| `DEC-60` | Guard of the spherical groups | `build_with` returns the domain of `3*2`, `2*n`, `n*`, `nx`, `x`, or `1` only when it passes the whole of `verify()`, and the error kind `Numerical` otherwise. `*` stays unguarded, as every lune of `*nn` (DOM-60 of `docs/design/domain.md`) | As for `DEC-53`, with `UNV-34` |
| `DEC-61` | Pictures of the spherical groups | Shared pictures are accepted as under `DEC-55`. `*`, `x`, and `1` keep the canonical view of `DEC-12`, and `--rotation` turns the ball to show more (Section 5.15 of `docs/design/render.md`) | A tilted default view would give three domains a view rule of their own |
| `DEC-62` | Lunes of order 1 and the mirror side of `n*` | `*` and `x` take a hemisphere with two sides on one great circle, whose normals are both exactly $(0, 0, -1)$. `n*` takes four sides, with its mirror side split at a flat vertex (Section 6.16 of `docs/design/domain.md`) | Every check of `verify()` and the renderer assume as many vertices as sides |
| `DEC-74` | Other hyperbolic models | `escher-geometry` maps a position of the half-plane, the band, or the Klein model to the disk with the Jacobian of the map, and `escher-render` maps the disk to the hyperboloid. No map from the disk to another model exists outside the tests (Section 7.4 of `docs/design/geometry.md`, Section 5.16 of `docs/design/render.md`) | One map to the hyperboloid and one border estimate serve every model |
| `DEC-80` | Intrinsic distance of a folded point | `wall_distance` of `escher-geometry` reads a hyperbolic or spherical vector as its ray, so the renderer passes the folded point without renormalizing it (Section 5.6 of `docs/design/geometry.md`) | The fold renormalizes nothing (`DEC-31`). The time-last form of equation (3.2.8) of [RAT] off the hyperboloid is part of `UNV-14` |
| `DEC-81` | Signatures with a regular tiling | Exactly `*pq2` and `pq2` with finite $p \ge q \ge 3$, in all three geometries (Section 5.9 of `docs/design/cli.md`) | The source states the symmetry group of $\{p, q\}$ for $p, q \ge 3$ only (`UNV-37`) |
| `DEC-82` | Order and text of the Schlafli symbols | The value `{p,q}, dual {q,p}` with $p \ge q$, and `{p,p}, self-dual` when $p = q$ | The canonical form writes the larger order first, so a user predicts the symbols from the printed signature |
| `DEC-83` | Regular tiling line | The line `Regular tiling` follows `Deformation dimension`, appears with or without a domain, and comes from a private function of `escher-cli` | It depends on the signature alone, and the change stays in one crate |
| `DEC-87` | Names of the mask files | The stem of `--output`, `-`, the colour in decimal from 0 with no leading zero, and the extension, so `-o mask.png` gives `mask-0.png`. An existing file is replaced (CLI-58 and CLI-59 of `docs/design/cli.md`) | The number is the position of the colour in `--colours` |
| `DEC-88` | Meaning of an image fill | A texture on the domain: a sample of colour $c$ takes the image of $c$ at the point of the mask polygon to which the mask map of `DEC-97` carries its folded point. A caller can hold and share that map as a `PictureMap` but cannot evaluate it, `picture_outline` gives the outline of the mask polygon on a picture, and no general sampler interface exists (Sections 5.20 and 5.39 of `docs/design/render.md`) | The texture is the same in every model, size, rotation, and border |
| `DEC-89` | Sampling of an image fill | Bilinear interpolation in linear light of the texels composited over the background colour by their alpha, with no level of detail, and the background colour outside the image. A placed image can name another colour for both (Section 5.20 of `docs/design/render.md`) | Bilinear is the simplest filter, and the background reads as unpainted |
| `DEC-90` | Formats of an image | Every colour type of PNG at a bit depth of 8 or less, read as sRGB whatever the colour chunks say, and the default image of an animated PNG. An image with 16 bits per channel is refused. The window also takes JPEG with 8 bits per channel, turned upright by its Exif orientation. The limits are those of `DEC-92` (Section 5.21 of `docs/design/render.md`) | The existing dependency `png` decodes PNG, and no rule for reducing 16 bits is needed. Photos are mostly JPEG files |
| `DEC-91` | Fills that take an image | Only a paint of the coset fill. With an image item, the command line draws `one` and `1a` as the coset fill of `1a` of `ColouringSet::All`, and `parity` as that of `2a` (CLI-61 of `docs/design/cli.md`) | Only one kind of fill changes, and solid paints give the same bytes |
| `DEC-95` | Rules of the mask polygon | A Euclidean domain is its own mask polygon. A spherical reflection triangle takes a flat triangle that keeps two of its angles, and its double that triangle with its reflection in the edge of side 1. A hyperbolic domain takes the most even flat angles over 7 by 7 sample points for each side, with a small term that keeps the outline from leaping while a slider moves (Sections 5.22 and 5.40 of `docs/design/render.md`) | They keep the owner's angles on the sphere and the owner's even outline in the hyperbolic plane |
| `DEC-97` | Mask map | In the plane and on the sphere, a radial map from the centre of the domain to the mean of the vertices of the mask polygon, linear along each ray and along each edge (Section 5.23 of `docs/design/render.md`). Section 10.1 decides the map of a hyperbolic domain. `escher render` and the window use the same map, although most masks of basic hyperbolic tiles that were made with the earlier radial map no longer fit | The radial map is the identity on a Euclidean domain, and gives the seams that the masks need |
| `DEC-98` | Content of a mask | The parts that Section 10.1 leaves open: the border width, the hues, the margin, the form of the mark, and marks at both ends of every edge of a seam class when the marks reach one edge at both ends (Section 5.19 of `docs/design/render.md`) | They follow from the owner's decision |
| `DEC-100` | Option or command | The marks are an option of `render` and not a command of their own | Every other option of `render` applies unchanged |
| `DEC-101` | Generator point | The vertex opposite the one active side, or the meeting of walls of differences of covectors, through one function `wall_meet` of each module of `escher-geometry` (Section 5.24 of `docs/design/render.md`) | One cross product, with the same steps in the three geometries |
| `DEC-102` | Faces and face types | A face type is a corner with a face, the face rule of Section 10.2 of `docs/research/colourings.md` gives its number of sides, digons drop out, and marks that give no face are refused | One rule covers every triangle |
| `DEC-103` | Face of a sample | The first corner with a face for which the folded point lies on the side of the corner of each perpendicular of that corner, and the last corner with a face when none matches (Section 5.25 of `docs/design/render.md`) | One dot product for each perpendicular and no distance |
| `DEC-104` | Borders of the faces | The border estimate and the intrinsic distance apply to the perpendiculars that bound the face of a sample, and the sides of the triangle draw no border (Section 5.26 of `docs/design/render.md`) | `DEC-28` and `DEC-80` apply unchanged with another covector |
| `DEC-105` | Fills of the face types | The items of `--colours` in the order of the corners, the first default colours without `--colours`, and `--wythoff` with `--colouring` refused (Section 4.6 of `docs/design/cli.md`) | It follows the order of the marks, and a construction has no colouring to name |
| `DEC-108` | `info` and the constructions | `info` prints no line about the markings that a signature accepts, and with `--wythoff` it prints the arrangements (`DEC-119`) | The help of `--wythoff` and the line `Regular tiling` tell the user |
| `DEC-115` | Search of the arrangements | `free_classes_of_index` of `escher-group` takes the stabilizer words of a face and an index and keeps the class table of each class in which no word fixes a coset, with ids in the form of a colouring id (GRP-45 of `docs/design/group.md`). `escher-render` gives the words, and the command line runs the search | A filter in the caller stores every conjugate toward the stored limits, and `ValidClasses` drops arrangements that hold the reflection in a side |
| `DEC-116` | Picture of a sample | The face mask map at the folded point, which projects the whole polygon in the plane as well, followed by the flat matrix of the stabilizer element of the coset that the forward trace reaches (Section 5.31 of `docs/design/render.md`) | One trace and one table entry for each sample |
| `DEC-117` | Flat face polygon | A regular $n$-gon with the edges numbered counterclockwise, edge 0 holding the half edge of the domain, placed by the mask placement of `DEC-98` and turned as `DEC-122` states | One numbering for `010` and `100` |
| `DEC-118` | Face mask | A polygon mask of `DEC-98` of the flat face polygon, with one code colour for each pair of edges that meet and for each edge paired with itself, written by `render-masks` to `--output` itself (Section 5.32 of `docs/design/render.md`) | It reuses the drawing of the polygon masks |
| `DEC-119` | Command line of the whole-face fills | `--wythoff` on `info` lists the arrangements with their ids and edge pairings. `--arrangement` on `render` and `render-masks` takes an id or `upright` (`DEC-165`), only with `--wythoff` (Sections 4.6 and 5.10 of `docs/design/cli.md`) | It adds one option and reuses the marks, the id form, and the image items |
| `DEC-120` | Scope of a regular construction | `WholeFace::new` counts `010` and `100` on `*pq2` with $p \ge q \ge 3$ as the regular tilings and refuses every other construction with one face type, `*n22` included | It keeps to the range of `DEC-81` |
| `DEC-121` | Milestones after `M24` | `M25` for several pictures of one polygon, and `M26` for several kinds of polygon (Sections 5.30 and 5.35 of `docs/design/render.md`) | They lift different refusals |
| `DEC-125` | Reading the pictures | A picture is an orbit of the stabilizer on the cosets. Picture A holds coset 0, and each further picture starts at the first coset of a breadth-first traversal that the earlier ones do not hold. Each mask shows its reference face as the default view shows it (Sections 5.30 and 5.31 of `docs/design/render.md`) | It reads the pictures from the table that the search returns and keeps every mask unmirrored |
| `DEC-126` | Listing of several pictures | `info --wythoff` lists the valid arrangements (`DEC-165`) with $m$ pictures for $m$ from 1 up to the colour limit of `--max-colours` and the largest $m$ whose index $2nm$ is at most 64, one search for each $m$, and stops after the first search that stops at a limit. The number of an id is its index (Section 5.10 of `docs/design/cli.md`) | It adds no option and no limit, by the likeness of a picture to a colour (`DEC-129`) |
| `DEC-127` | Masks and images of several pictures | One face mask for each picture, named as the polygon masks with the number of the picture from 0, and one item of `--colours` for each picture in the order A, B, C. The code colours are taken over all pictures | It reuses the naming rule and the colour items |
| `DEC-128` | Diagnostics of several pictures | Every diagnostic of an id that does not exist names the number of pictures of the id (Sections 6.8 and 6.10 of `docs/design/cli.md`) | Every count in a diagnostic says which arrangements it counts |
| `DEC-134` | Positions of the corners | `--centre <N>` takes the position of a vertex from 0 in the order of `vertices()`, flat vertices included. A position that the domain does not have is refused (Section 5.34 of `docs/design/render.md`) | Each printed angle has exactly one position |
| `DEC-135` | Placement of the centred view | After the lift and before the fold, the view applies the translation of `escher-geometry` that maps the origin to the corner, with no further turn. The domain stays centred at the origin (Section 5.34 of `docs/design/render.md`) | The accuracy of the fold needs the domain at the origin |
| `DEC-136` | Combinations of `--centre` | It combines with every option of `render` and changes only the view. `render-masks` has no `--centre` (Section 6.8 of `docs/design/cli.md`) | The fills and the border tests read only the folded point and the carried tangents |
| `DEC-139` | Arrangement index limit | `free_classes_of_index` accepts an index from 1 to 84, and every other search, the colouring ids, `--max-colours`, and the arrangements of a regular construction keep 64. Section 5.26 of `docs/design/poc-plan.md` states the threshold for the rule of `DEC-138` | 84 is the least index of `*732` with `111` under `UNV-50`, and every other listing and id stays as it is |
| `DEC-140` | Several face types | `WholeFace::new` also accepts every construction with two or three face types on every reflection triangle, `*n22` and `*222` included. An arrangement is then a subgroup under which no element other than the identity maps a face of any type onto itself (Section 5.35 of `docs/design/render.md`) | One test of the construction, and no added limit |
| `DEC-141` | Pictures and edges of several face types | A picture is named by the position of its corner followed by its letter, such as `1B`, and the pictures are ordered by corner and then by letter, which is the order of the masks and of `--colours`. The edges of a face are numbered counterclockwise from the one whose midpoint is the foot on the centre mirror (Sections 5.35 to 5.37 of `docs/design/render.md`) | Every picture has a name that says its type |
| `DEC-142` | Meetings between face types | When the other corner of the active side of a half edge has a face, the neighbour is that face in the same copy of the triangle. Otherwise it is the face of the same type across the mirror (Section 5.36 of `docs/design/render.md`) | Every meeting comes from the coset table, with no new search |
| `DEC-143` | Listing of several face types | `info --wythoff` searches the least index $L$ always, and each further multiple of $L$ up to the arrangement index limit while the total number of pictures over all types is at most `--max-colours`. It stops after the first search that stops at a limit (Section 5.10 of `docs/design/cli.md`) | The total is the number of images that a user paints |
| `DEC-144` | Masks and scale of several pictures | With several face types, a mask file is named by its picture, such as `tile-1B.png` (CLI-76 of `docs/design/cli.md`). The flat polygons of all types have one edge length, and every mask of an arrangement with more than one picture, of a regular construction or not, takes one scale, the least at which a flat polygon fits its image (Section 5.37 of `docs/design/render.md`). The window takes one scale for each number of sides instead, for its pictures and its masks (GUI-36 and GUI-38 of `docs/design/gui.md`) | The user lays masks edge to edge in an image editor (`DEC-93`), which needs one edge length in pixels |
| `DEC-145` | Public surface of several face types | `free_classes_of_index` takes the index as a `u32`, `WholeFace::stabilizer` returns the words of every face type in order, `WholeFace::index` returns $L$, and `WholeFace::face_types` one `FaceType` for each type (Section 3.1 of `docs/design/render.md`). `ColouringId::parse_arrangement` reads an id with an index up to 84 | One search function keeps one ranking of the ids |
| `DEC-146` | Decoder of JPEG | `zune-jpeg`, called directly, with its processor-specific `unsafe` code switched off by an option of each call. The Cargo features alone do not switch it off, because Slint turns them on in a build of `escher-gui` | The file is untrusted, and Slint already brings the crate. The crate `image` wraps the same decoder, but reads the whole file into memory without a limit and accepts a file that ends early |
| `DEC-148` | Line and default of the ring | The ring uses the line of a side of the domain. The default is the side with the shortest repeat, and the number of repeats that brings the hole nearest to about a third of the width of the ring. A long repeat makes it larger (Section 5.41 of `docs/design/render.md`) | The hole stays visible, and the tiles near it stay large enough to see |
| `DEC-150` | Start view of the bent band and the star | A corner of the domain whose order fits the number of arms, at the centre, with a side along the first arm or halfway between the two arms (Section 5.42 of `docs/design/render.md`) | The tiling looks symmetric in the shape without any work by the artist |
| `DEC-152` | Inverse of the bent band and star map | A numerical inverse whose every result is checked, with a third result for a position that no check confirms (Section 7.9 of `docs/design/geometry.md`) | No source states an inverse |
| `DEC-153` | Long arms | Arms longer than the range of `DEC-157` wait for the colour rule that `G15` of `docs/design/gui.md` needs too (Section 5.43 of `docs/design/render.md`) | No source or proof of the rule exists |
| `DEC-154` | Default shapes of the bent band and the star | The bent band has two equal arms at an angle from 30 to 180 degrees, 90 by default. The arms of a star are equally spaced, and there are 5 by default (Section 5.42 of `docs/design/render.md`) | One control for each model |
| `DEC-155` | Dragging in the ring | Dragging turns the ring (Section 5.41 of `docs/design/render.md`) | Any other movement opens the ring |
| `DEC-157` | Length of the arms | One length for all arms, the hyperbolic distance from the point where they meet to their tips: 5 to 11 in whole steps, 8 by default (Section 5.42 of `docs/design/render.md`) | At 4, the arms of a bent band of 30 degrees would stand out by less than half their width. Above 11, less than about three tiles of `*732` of room to drag would remain. A step is about one such tile. 8 is the length in the pictures that the owner approved |
| `DEC-158` | Longer arms after a drag | The pattern moves back just as far as the new length requires, and returns when the arms get shorter again. A change of the length makes no undo step (GUI-48 of `docs/design/gui.md`) | The artist can try a length without losing the place, and a change of the model makes no undo step either |
| `DEC-159` | Place of the shape in the image | The whole bent band or star, tips included, is centred in the image and fits it (Section 5.42 of `docs/design/render.md`) | The shape is as large as the image allows at every length |
| `DEC-163` | One picture for each kind of polygon | Each picture stands in the turn nearest to upright and is never mirrored. This is always offered first, and it is the default for pictures on polygons (Section 5.44 of `docs/design/render.md`) | It needs no search, works for every tiling by polygons, and keeps lettering and figures readable. The edges of neighbours do not match in general |
| `DEC-164` | List of arrangements | The window lists each colouring of the polygons once. The arrangements with that colouring are its turnings, a second choice. Those with one picture for each kind are turnings of the entry of `DEC-163` (Section 6.4 of `docs/design/scene.md`) | With plain previews, the turnings of one colouring look the same |
| `DEC-165` | Command line of the arrangements | `info --wythoff` lists the valid arrangements only, with gaps in the ids. `--arrangement` still takes every id, and `upright` for `DEC-163`, which is the default of `render-masks` and of `render` with an image (Sections 4.6 and 5.10 of `docs/design/cli.md`) | Every id keeps its meaning |
| `DEC-166` | Upright pictures in every colouring | Each valid colouring with several pictures can also show them upright. The arrangement with its lowest id says which picture each polygon shows, and the rule of `DEC-163` gives the turn. This is the first turning and the default in the window. The command line writes it as `upright:16w` (Section 4.6 of `docs/design/cli.md`) | Pictures stay readable with any number of them. The edges of neighbours do not match in general, so the masks carry no edge marks |
| `DEC-167` | Names in the window | The colourings are "Colouring 1", "Colouring 2", and so on, and their turnings "Upright", "Turn 1", "Turn 2", and so on, without ids (Section 6.6 of `docs/design/gui.md`) | An id says nothing to an artist |

## 11. Security Considerations

SymmHub's code is untrusted. Agents read it as a reference and port it by hand, nothing in the build or the tests runs it, and ported code passes the same review and checks as any other code. Fixtures from GAP or `low_index` are generated outside the repository and committed as data.

A residual risk is a limit of Section 5.9 that is too high for the machine that runs the tool, which then runs out of memory before the limit applies.

## 12. Operational Considerations

The supported platform of the proof of concept is Linux. The crates render on the central processing unit (CPU) and need no graphics processing unit (GPU). Only the window of `escher-gui` needs a display.

## 13. References

### 13.1. Normative References

- [RFC2119] Bradner, S., "Key words for use in RFCs to Indicate Requirement Levels", BCP 14, RFC 2119, March 1997, <https://www.rfc-editor.org/info/rfc2119>.
- [RFC8174] Leiba, B., "Ambiguity of Uppercase vs Lowercase in RFC 2119 Key Words", BCP 14, RFC 8174, May 2017, <https://www.rfc-editor.org/info/rfc8174>.

### 13.2. Informative References

The tags of the mathematical sources resolve to the reference sections of the research documents:

- [B1], [BEA], [CFKP], [DAVIS], [HT], [KC24], and [RAT] resolve to Section 16.1 of `docs/research/geometry-models.md`, [FWW] and [OBL] to its Section 16.2, and [W-HYPERBOLOID] to its Section 16.3.
- [CH] resolves to Section 13.1 of `docs/research/orbifold-notation.md`.
- [FRETTLOH2008] resolves to Section 15 of `docs/research/colourings.md`.
- [NS] and [VGRG] resolve to Section 14 of `docs/research/rendering.md`.
