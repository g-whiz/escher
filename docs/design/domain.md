# Domain Design

| Field | Value |
| --- | --- |
| Status | Living document |
| Date | 2026-12-24 |
| Applies to | `crates/escher-domain` |

## 1. Scope

This document specifies the crate `escher-domain`, which builds the fundamental domain of an orbifold signature as a polygon in the linear model, with a wall, a pairing isometry, and a partner for each side, and verifies it numerically. It covers the supported signatures, their shape parameters, the constructions, the measurements, the six checks of the verification, the side presentation, the accuracy, and the errors. A wrong normal, angle, or pairing gives an image that looks plausible, so the crate checks its own result.

These topics belong to other documents:

- The formulas and tolerances of the geometry functions: `docs/design/geometry.md`.
- What `escher info` prints for a domain and for `--check`: `docs/design/cli.md`.
- Words, relators, presentations, and coset enumeration: `docs/design/group.md`.
- The fold, its tolerance, the view, and the colouring: `docs/design/render.md`.

## 2. Requirements Language

Best Current Practice (BCP) 14 defines the key words in this section.

The key words "MUST", "MUST NOT", "REQUIRED", "SHALL", "SHALL NOT", "SHOULD", "SHOULD NOT", "RECOMMENDED", "NOT RECOMMENDED", "MAY", and "OPTIONAL" in this document are to be interpreted as described in BCP 14 [RFC2119] [RFC8174] when, and only when, they appear in all capitals, as shown here.

### 2.1. Terminology

This document uses the terms linear model, fundamental domain, tile, side, wall, covector, pairing isometry, and reference arithmetic of Section 2.1 of `docs/design/architecture.md`. It cites these documents by short names:

| Document | Short name |
| --- | --- |
| `docs/design/architecture.md` | the architecture |
| `docs/design/poc-plan.md` | the plan |
| `docs/design/geometry.md` | the geometry design |
| `docs/design/signature.md` | the signature design |
| `docs/design/cli.md` | the command-line design |
| `docs/design/group.md` | the group design |
| `docs/research/geometry-models.md` | the geometry reference |
| `docs/research/fundamental-domains.md` | the domain reference |
| `docs/research/orbifold-notation.md` | the notation reference |
| `docs/rust-coding-standards.md` | the coding standard |

A function written as `hyperbolic::name`, `euclidean::name`, or `spherical::name` is the function of that name in that module of `escher-geometry`.

It adds these terms:

- supported signature: A signature that meets the predicate of Section 4.
- reflection signature: A supported signature with one boundary, no cone point, no handle, and no cross-cap, such as `*732`. Its domain is a reflection domain, every side of which is a mirror.
- rotation signature: A supported signature with cone points only, such as `732`. Its domain is a double.
- starred signature: For a rotation signature, the reflection signature with a star before the same orders, so `*732` for `732`.
- generating domain: The reflection domain $F$ of the starred signature, from which the double of a rotation signature is built.
- double: The union $D = F \cup R_1(F)$ of the generating domain and its image under the reflection $R_1$ in the wall of its side 1 (Section 6.8).
- kite: The double of a triangle, with four vertices.
- wallpaper signature: One of the nine Euclidean signatures `o`, `**`, `xx`, `*x`, `22*`, `22x`, `2*22`, `4*2`, and `3*3`. A wallpaper domain is the domain of one (Section 6.13).
- the ten domains: The nine wallpaper domains and the domain of `2222` at every value of `skew`.
- spherical group signature: One of the spherical signatures `n*` and `nx` with $n \ge 2$, `2*n` with $n \ge 2$, `3*2`, `*`, `x`, and `1`. A spherical group domain is the domain of one (Section 6.16).
- spherical kite: The domain of `3*2`, `2*n`, or `n*`, which is the kite of a spherical double with one pair of its sides turned into mirrors.
- lune: The intersection of two distinct, nonopposite hemispheres of $S^2$, with two vertices and the same angle at both ([RAT], p. 51, Section 11.3 of the geometry reference). The lune of order 1 is a hemisphere whose two sides lie on one great circle.
- whole sphere: The domain of `1`, with no side, no vertex, and no corner.
- polygon: The compact hyperbolic reflection polygon of a signature `*p1...pn` with 4 to 8 corners (Section 6.10). A triangle is not a polygon in this sense.
- corner $j$: For a reflection signature, the corner of the canonical signature at index $j$ of `boundaries()[0].corner_orders()`, with the order $n_j$ and the angle $\alpha_j = \pi/n_j$. For a rotation signature, the corner of its starred signature at that index.
- $m$: The number of sides of a domain, which is also its number of vertices.
- flat vertex: A vertex at which two sides on one wall meet at the angle $\pi$.
- copies: The number of corners of $F$ that a vertex of a double joins, 2 for the two vertices on the doubled wall and 1 for every other vertex. Every vertex of another domain stores the copies 1.
- rotary reflection: A rotation of the sphere about an axis composed with the reflection in the plane through the centre of the sphere perpendicular to that axis. The antipodal map is its case with the rotation through $\pi$ (item 33 of Section 15.1 of the geometry reference).
- glide reflection: A reflection in a line composed with a translation along that line (Section 12 of the geometry reference).
- half-turn: The rotation through $\pi$ about a point.
- vertex cycle: The sequence of vertices that the side pairings carry into one another, as Section 4.1 of the domain reference defines it after Definition 11 of [SOLOMYAK2020].
- state: A pair $(v, d)$ of a vertex $v$ and a direction $d$, which is $+$ or $-$, that the walk of DOM-55 visits.
- cycle order: The order that every vertex of a vertex cycle stores, which is the order $m_c$ of its cycle relator.
- chain: A vertex cycle whose walk passes a mirror, so that it visits some of its vertices in both directions.
- census: The counts of the elements of a finite group of isometries of the sphere by kind, which DOM-64 asserts.
- feature: An element of the cyclic list that Section 6.10 cuts: a corner, a corner pair, or a slice. A feature stands for the arc of consecutive vertices $[\mathrm{first}(f) .. \mathrm{last}(f)]$, with indexes modulo $n$.
- corner pair: Two consecutive corners of order 2 that Section 6.10 replaces by one feature, which stands for the mirror side between their two right angles, with its length as a shape parameter.
- slice: A cut of the polygon along the common perpendicular of two of its sides, with its length as a shape parameter.
- sheet: A generalized triangle of three features that the cuts of Section 6.10 produce.
- gap: The segment of a sheet between two consecutive features. It lies on one side of the polygon.
- double-double number: An unevaluated sum $h + l$ of two `f64` values with $\lvert l \rvert \le \frac{1}{2} \mathrm{ulp}(h)$, which carries about 106 bits of significand.
- guard: The verification that `build_with` runs on a built domain before it returns it (DOM-44, DOM-54, and DOM-60).
- origin: `ORIGIN` of the module of the geometry, $(0, 0, 1)$.
- shape parameter: A named real number that selects one domain of a signature whose domains form a family (Section 6.6).
- setting: A name and a value in a `ShapeParameters`.
- corner frame: The frame of corner $j$, in which vertex $j$ is `hyperbolic::ORIGIN`.
- check: One numeric condition that `verify()` evaluates, with a residual and a tolerance.
- residual: The non-negative number that a check computes, which is 0 for an exact domain, and infinity when a structural condition fails or when the computation gives no finite number. It is never NaN.
- tolerance: The largest residual for which a check passes.
- side presentation: The presentation that `side_presentation()` returns, with one generator for each side (Section 5.4).

## 3. Public Surface

### 3.1. Items

DOM-1. The crate MUST export exactly the items of this section from its root, each through one path, and MUST give no type a public field, because a public field or a constructor other than `build` and `build_with` lets a caller build a domain that breaks the invariants of Section 3.2, and the renderer folds into the domain without checking them (API-10 of the coding standard).

```rust
pub struct FundamentalDomain { /* private */ }
// derives Clone, Debug, PartialEq
impl FundamentalDomain {
    pub fn build(signature: &escher_signature::Signature) -> Result<Self>;
    pub fn build_with(signature: &escher_signature::Signature, parameters: &ShapeParameters) -> Result<Self>;
    #[must_use] pub fn geometry(&self) -> escher_signature::Geometry;
    #[must_use] pub fn sides(&self) -> &[Side];
    #[must_use] pub fn vertices(&self) -> &[glam::DVec3];
    #[must_use] pub fn centre(&self) -> glam::DVec3;
    #[must_use] pub fn side_lengths(&self) -> Vec<f64>;
    #[must_use] pub fn corner_angles(&self) -> Vec<f64>;
    #[must_use] pub fn area(&self) -> f64;
    #[must_use] pub fn reverses_orientation(&self) -> bool;
    #[must_use] pub fn verify(&self) -> Verification;
    pub fn side_presentation(&self) -> Result<escher_group::Presentation>;
}

pub struct Side { /* private */ }
// derives Clone, Copy, Debug, PartialEq
impl Side {
    #[must_use] pub fn normal(self) -> glam::DVec3;
    #[must_use] pub fn covector(self) -> glam::DVec3;
    #[must_use] pub fn pairing(self) -> glam::DMat3;
    #[must_use] pub fn partner(self) -> usize;
    #[must_use] pub fn kind(self) -> PairingKind;
    #[must_use] pub fn orientation(self) -> Orientation;
}

#[non_exhaustive]
pub enum PairingKind { Mirror, Rotation, Translation, GlideReflection, RotaryReflection }
// derives Clone, Copy, Debug, PartialEq, Eq, Hash

#[expect(clippy::exhaustive_enums, reason = "an isometry either preserves or reverses orientation")]
pub enum Orientation { Preserving, Reversing }
// derives Clone, Copy, Debug, PartialEq, Eq, Hash

pub struct Verification { /* private */ }
// derives Clone, Debug, PartialEq
impl Verification {
    #[must_use] pub fn isometries(&self) -> Check;
    #[must_use] pub fn pairings(&self) -> Check;
    #[must_use] pub fn walls(&self) -> Check;
    #[must_use] pub fn relators(&self) -> Check;
    #[must_use] pub fn angles(&self) -> Check;
    #[must_use] pub fn area(&self) -> Check;
    #[must_use] pub fn passed(&self) -> bool;
}

pub struct Check { /* private */ }
// derives Clone, Copy, Debug, PartialEq
impl Check {
    #[must_use] pub fn residual(self) -> f64;
    #[must_use] pub fn tolerance(self) -> f64;
    #[must_use] pub fn passed(self) -> bool;
}

pub struct Error { /* private */ }
// derives Clone, Debug, PartialEq, Eq. Implements Display and std::error::Error by hand (Section 10.1)
impl Error {
    #[must_use] pub fn kind(&self) -> ErrorKind;
}

#[must_use] pub fn parameters(signature: &escher_signature::Signature) -> Vec<ParameterSpec>;

#[expect(clippy::exhaustive_enums, reason = "a program that shows the parameters needs a label and a scale for each kind, so a new kind must stop its build")]
pub enum ParameterKind { Aspect, Skew, CornerPair(u8), Slice(u8) }
// derives Clone, Copy, Debug, PartialEq, Eq, Hash

pub struct ParameterSpec { /* private */ }
// derives Clone, Debug, PartialEq
impl ParameterSpec {
    #[must_use] pub fn name(&self) -> &str;
    #[must_use] pub fn kind(&self) -> ParameterKind;
    #[must_use] pub fn minimum(&self) -> f64;
    #[must_use] pub fn maximum(&self) -> f64;
    #[must_use] pub fn default_value(&self) -> f64;
}

pub struct ShapeParameters { /* private map from name to value */ }
// derives Clone, Debug, Default, PartialEq
impl ShapeParameters {
    #[must_use] pub fn new() -> Self;
    pub fn set(&mut self, name: impl Into<String>, value: f64) -> Option<f64>;
}

#[non_exhaustive]
pub enum ErrorKind { UnsupportedSignature, LimitExceeded, Numerical, UnknownParameter, ParameterOutOfRange, InvalidPairing }
// derives Clone, Copy, Debug, PartialEq, Eq, Hash

pub type Result<T> = core::result::Result<T, Error>;
```

The crate re-exports neither `glam` nor `escher-group` (API-10 of the coding standard). A caller that names one of their types declares the crate itself.

### 3.2. Meaning and Invariants

Each item guarantees its invariant by construction, so no caller checks it:

| Item | Invariant |
| --- | --- |
| `build` | Equal to `build_with` with an empty `ShapeParameters` |
| `build_with` | Returns a domain exactly for a supported signature within the limits of Section 4, with valid settings (Section 6.6), whose built domain passes its guard where it has one. Returns an `Error` otherwise and never panics |
| `sides()` | $m$ sides in the order of Section 5.1. None for the whole sphere |
| `vertices()` | As many as the sides, counterclockwise (Section 5.2). A Euclidean vertex is $(x, y, 1)$, and the last coordinate of a spherical one may be zero or negative. A caller does not renormalize a vertex (Section 9.1) |
| `centre()` | The centre of `DEC-12`, strictly inside every wall. It lies within $10^{-9}$ of the origin for a hyperbolic domain and within the bounds of Sections 9.4 and 9.5 for a Euclidean or spherical one. It is exactly the origin for a lune, the whole sphere, `2222`, and every wallpaper domain other than a kite. The centre of a double, a wallpaper kite, or a spherical kite is bit for bit that of the generating domain. It is not the mean of the vertices of a double or of `2*22` |
| `Side::normal` | The outward unit normal of the wall. For a Euclidean domain it is $(a_1, a_2, 0)$, and for a spherical one the great-circle normal |
| `Side::covector` | `hyperbolic::covector(normal)`, the line covector $(a_1, a_2, -t)$, or the normal itself |
| `Side::pairing` | The isometry $P_j$ that maps the neighbouring copy across side $j$ onto the domain (Section 5.3) |
| `Side::partner` | The index of the side onto which $P_j$ maps side $j$. It is $j$ itself exactly for a mirror |
| `Side::orientation` | `Reversing` for a mirror, a glide reflection, and a rotary reflection, and `Preserving` for a rotation or a translation |
| `side_lengths()`, `corner_angles()`, `area()` | Measured from the stored values (Section 7), as plain `f64` values, so that `escher-cli` needs neither `glam` nor `escher-geometry` |
| `reverses_orientation()` | True exactly when some side is `Reversing`, which is when the group has a reversal parity colouring. It does not say that every side is a mirror |
| `verify()` | Pure and never panics (DOM-8) |
| `side_presentation()` | Pure and never panics. Returns `InvalidPairing` for a domain whose sides give no presentation (DOM-35), which no domain that `build_with` returns does |
| `Check::passed` | `residual() <= tolerance()`, so an infinite residual fails |
| `parameters` | Total. The shape parameters of a signature in a fixed order (Section 6.6), and an empty list for a signature that is unsupported or over a limit |
| `ParameterSpec` | `minimum() <= default_value() <= maximum()`, each finite. The name is the plain name of Section 5.6 of the architecture. The number in `CornerPair` and `Slice` is the one in the name, from 1 |
| `ShapeParameters` | Holds each name at most once. `set` returns the value that it replaces and checks nothing, because `build_with` validates |

`PairingKind` has a variant for each kind that `escher info` names. In the Euclidean plane, an orientation-reversing isometry other than a reflection is a glide reflection (item 32 of Section 15.1 of the geometry reference). On the sphere it is a rotary reflection (item 33 of that section), so the two have separate names (`DEC-57` of the architecture).

Each domain stores a private `Closure`, which selects the rules of checks 4 and 5 (Section 8.2):

- `PerVertex`: Every reflection domain, every double other than `2222`, and the domains of `*` and `1`.
- `DoubleByCycles`: `2222`, at every value of `skew`.
- `Cycles`: The wallpaper domains, the spherical kites, and the domains of `nx` and `x`.

The domain stores the geometry, the corner orders with their copies, the area of the signature for a hyperbolic or spherical domain, and the sides, vertices, and centre. It does not store the signature.

### 3.3. Source Layout

| Module | Contents |
| --- | --- |
| `error` | The error types |
| `domain` | `FundamentalDomain`, `Side`, the measurements, and the one guard, `FundamentalDomain::guarded` |
| `triangle` | The predicate and the limits of Section 4, and the construction of Section 6.1 |
| `polygon` | The Euclidean triangle and the rectangle of Section 6.5, not the polygons of Section 6.10 |
| `double` | The double of Section 6.8 and the compensated product of DOM-25 |
| `sheets`, `walk` | The combinatorics and the lengths of Section 6.10, and its walk, placement, and double-double arithmetic |
| `spherical` | The constructions of Sections 6.7 and 6.16 |
| `kite` | The builder of the kites with a mirror pair, for Sections 6.13 and 6.16 |
| `wallpaper` | The construction of Section 6.13 |
| `parameters` | The shape parameters and their validation |
| `verify` | The checks of Section 8, and the classification of the sides, the corner pairs, and the walk of the cycles that check 4 and `side_presentation()` share |
| `presentation` | `side_presentation()` |

A `match` on `PairingKind`, on the shape of a signature, or on a group enum has no wildcard arm, so that a new variant fails to compile until each rule covers it.

## 4. Supported Signatures

DOM-2. `FundamentalDomain::build` MUST construct a domain only for a signature that meets the predicate of this section, subject to the limits below, and MUST return `UnsupportedSignature` for every other valid signature without a panic, because a caller that receives a domain for a signature outside the construction folds into a polygon that does not tile, and a panic stops the caller's whole program (ERR-5 of the coding standard).

The geometry is the exact rational classification of `escher-signature`, so no floating-point comparison decides support. A reflection or rotation signature has no handle and no cross-cap, and at least two orders, each finite. The orders are the corner orders of its one boundary, or its cone orders when it has no boundary. A rotation signature has the generating domain of its starred signature:

| Orders | Geometry | Reflection signatures | Domain |
| --- | --- | --- | --- |
| 3 | Hyperbolic | `*pqr` with $1/p + 1/q + 1/r < 1$ | The triangle of Section 6.1 |
| 4 or more | Hyperbolic | `*p1...pn` | The polygon of Section 6.10 |
| 3 | Euclidean | `*632`, `*442`, and `*333` | The triangle of Section 6.5 |
| 4 | Euclidean | `*2222` | The rectangle of Section 6.5 |
| 3 | Spherical | `*332`, `*432`, `*532`, and `*n22` with $n \ge 2$ | The triangle of Section 6.7 |
| 2, equal | Spherical | `*nn` with $n \ge 2$ | The lune of Section 6.7 |

A wallpaper or a spherical group signature is one whose geometry and structure equal one row of this table exactly:

| Signature | Geometry | `handles()` | `crosscaps()` | `cone_orders()` | Corner orders of each boundary |
| --- | --- | --- | --- | --- | --- |
| `o` | Euclidean | 1 | 0 | None | No boundary |
| `**` | Euclidean | 0 | 0 | None | Two boundaries, each with no corner |
| `xx` | Euclidean | 0 | 2 | None | No boundary |
| `*x` | Euclidean | 0 | 1 | None | One, with no corner |
| `22*` | Euclidean | 0 | 0 | 2, 2 | One, with no corner |
| `22x` | Euclidean | 0 | 1 | 2, 2 | No boundary |
| `2*22` | Euclidean | 0 | 0 | 2 | 2, 2 |
| `4*2` | Euclidean | 0 | 0 | 4 | 2 |
| `3*3` | Euclidean | 0 | 0 | 3 | 3 |
| `n*`, $n \ge 2$ | Spherical | 0 | 0 | $n$ | One, with no corner |
| `nx`, $n \ge 2$ | Spherical | 0 | 1 | $n$ | No boundary |
| `2*n`, $n \ge 2$ | Spherical | 0 | 0 | 2 | $n$ |
| `3*2` | Spherical | 0 | 0 | 3 | 2 |
| `*` | Spherical | 0 | 0 | None | One, with no corner |
| `x` | Spherical | 0 | 1 | None | No boundary |
| `1` | Spherical | 0 | 0 | None | No boundary |

`escher-signature` omits an order of 1, so a spelling such as `2*1` reaches `2*`, which is `n*` at $n = 2$, and it rejects the bad orbifolds.

Every Euclidean signature is supported: the 17 of Table II of [CH] and [TH] 13.3.6 (Section 9.5 of the domain reference). Every spherical signature is supported: the 14 families of Table III of [CH] (Section 9.6 of the domain reference), with `*`, `x`, and `1` as the members at $n = 1$. For a hyperbolic signature of one boundary with four or more finite corners, Example 6.5.3 of [DAVIS2008] gives a convex realization (Section 9.4 of the domain reference), so the hyperbolic case needs no further condition. The hyperbolic signatures that mix cone points with a boundary, such as `4*3`, those with a handle, a cross-cap, or several boundaries, the ideal corners, and the friezes are unsupported. A general non-compact signature stays so throughout the proof of concept (`DEC-19`).

DOM-3. `build` MUST return `LimitExceeded` for a supported signature with a corner or cone order above 100, and MUST apply the predicate of this section first, because the accuracy of Section 9 is established only up to that order, and the cost of `verify()` grows with it. The limit is the owner's decision `DEC-69` of the architecture. It applies to every class except `2*n`.

DOM-63. `build` MUST return `LimitExceeded` for `2*n` with $n$ above 50, and MUST apply this limit in place of the limit of DOM-3, because the base of `2*n` is the double of `*(2n)22` (DOM-58), whose corner of order $2n$ is within the limit of DOM-3 only for $n$ up to 50. It is `DEC-59` of the architecture.

DOM-38. `build` MUST return `LimitExceeded` for a supported signature with more than eight orders, and MUST apply this limit after the predicate and before the limit of DOM-3, because the accuracy and the margins of Sections 8.4 and 9.7 are measured only for polygons with up to eight corners, and beyond that the margins can fall below 8 even for an exact construction.

## 5. Sides, Vertices, and Pairings

### 5.1. Index Convention

The corners follow the canonical form of the signature (step 4 of Section 7.2 of the signature design). For a triangle $n_0 \ge n_1 \ge n_2$, so vertex 0 has the smallest angle. For four or more corners the order is cyclic and starts with the largest order, and is not in general descending.

DOM-4. The crate MUST number the vertices and sides of a reflection domain by this convention, those of a double by the convention of Section 6.8 (DOM-24), those of a wallpaper domain by the table of Section 6.13 (DOM-50), and those of a spherical group domain by the table of Section 6.16 (DOM-58), because `escher-cli` prints the angles in vertex order and the side lengths in side order, and the renderer records the side index of every fold step, so a second numbering gives two readings of one printed value:

- Vertex $j$ is the common point of side $j$ and side $j + 1$, with indexes modulo $m$. So side $j$ joins vertex $j - 1$ and vertex $j$.
- For a reflection domain, vertex $j$ is corner $j$, with the order $n_j$, and its relator is $(P_j P_{j+1})^{n_j}$. The domain of `*` follows this rule with $n_j = 1$.

### 5.2. Orientation and Outward Normals

The vertices are counterclockwise. For a hyperbolic domain, this is the sign of the planar cross product in the Klein model, where every wall is a straight chord. The same product in the Poincare disk can be negative for a convex domain, because the disk draws the walls as arcs. For a Euclidean domain it is the cross product in the plane, and for a spherical one the order as seen from outside the sphere, so $(V_0 \times V_1) \cdot V_2 > 0$ for a triangle. The placement of a lune fixes its orientation (Section 6.7).

The normal of each side points outward (Section 5.2 of the architecture). A point $x$ is inside the domain where `side(covector, x)` is at most 0 for every side.

### 5.3. Pairings

Side $j$ carries the isometry $P_j$ that maps the neighbouring copy of the domain across side $j$ onto the domain (Section 5.3 of the architecture). The pairing of the partner is the inverse (item 1 of Section 4.8 of the domain reference and Condition 3.2 (d) of [EPSTEIN-PETRONIO1994]).

For a mirror side, $P_j$ is the reflection in its wall, and the side is its own partner: `hyperbolic::reflection(normal)` from equation (6.6) of [DAVIS], `euclidean::reflection(covector)` from equation (4.1.1) of [RAT] and equation 6.3 of [DAVIS], or `spherical::reflection(normal)` from equation (6.4) of [DAVIS] (Sections 7.4 and 12 of the geometry reference).

With $p$ the partner of side $i$, an orientation-preserving pairing exchanges the endpoints: $P_i V_{i-1} = V_p$ and $P_i V_i = V_{p-1}$. A reversing one keeps their order: $P_i V_{i-1} = V_{p-1}$ and $P_i V_i = V_p$. A mirror is the reversing case with $p = i$.

### 5.4. Side Presentation

`side_presentation()` reads a presentation of the group from the sides of the domain: the pairing relators together with the cycle relators (item 7 of Section 4.8 of the domain reference). It returns a `Presentation` of `escher-group`, whose words, text, and validation the group design specifies.

DOM-32. `side_presentation()` MUST give the presentation one generator for each side, in side order, named `s` followed by the side index in decimal from 0, such as `s0`, and the generator of side $i$ MUST stand for $P_i^{-1}$, the element whose image of the domain is the neighbouring copy across side $i$, with a word read left to right as the product left to right, because the renderer records the fold as a sequence of side indexes, and a colouring that reads that sequence as a word needs the side index, the generator, and the order of the product to agree.

DOM-33. For a domain whose every side is a mirror, the relators MUST be $s_j^2$ for each side $j$ in side order, followed by $(s_j s_{j+1})^{n_j}$ for each corner $j$ in corner order, with indexes modulo $m$, because these are the Coxeter relators of the reflection polygon (Theorem 6.4.3 of [DAVIS2008], Section 4.4 of [MASKIT2001], and Proposition 13.3.1(iii) of [TH], in Sections 4.4 and 4.5 of the domain reference and Section 9.4 of the notation reference), and a fixed order makes the text of `escher info` reproducible.

DOM-34. For a domain with no mirror side, the relators MUST be the pair relator $s_i s_p$ for each side $i$ whose partner $p$ is larger than $i$, in increasing order of $i$, followed by one cycle relator for each vertex cycle, in the order in which the walk of DOM-55 starts the cycles. The base of a cycle relator MUST be the generators of the sides that the walk applies, in the order in which it applies them, and its exponent the cycle order, because check 4 evaluates the same walk, and the presentation is the pairing relators together with the cycle relators (Theorem 12 (3) of [SOLOMYAK2020], Theorem 6.14 (iii) of [SERIES2013], and Theorem 4.14 of [EPSTEIN-PETRONIO1994], in Sections 4.1, 4.2, 4.8, and 4.9 of the domain reference).

DOM-52. For a domain with both a mirror side and a paired side, the relators MUST be, for each side $i$ in increasing order, $s_i^2$ when side $i$ is a mirror and the pair relator $s_i s_p$ when its partner $p$ is larger than $i$, followed by the cycle relators of DOM-34, because these are again the pairing relators together with the cycle relators, and Theorem 4.14 of [EPSTEIN-PETRONIO1994] puts no condition on the orientation of a pairing (Section 4.9 of the domain reference). The letter of a mirror can occur twice in one base, because the walk visits a mirror in both directions.

No source read states the cycle relators as words in this convention, which is `UNV-32` (Section 14). A reversed base, and the convention in which the generator of side $i$ stands for $P_i$, present isomorphic groups, so only a numeric evaluation of the words distinguishes them (DOM-36). The function reduces no relator. These examples show the texts:

| Signature | Relators |
| --- | --- |
| `*532` | `s0^2, s1^2, s2^2, (s0 s1)^5, (s1 s2)^3, (s2 s0)^2` |
| `2222` | `s0 s1, s2 s5, s3 s4, s1^2, (s2 s0)^2, (s3 s5)^2, s4^2` |
| `**` | `s0 s2, s1^2, s3^2, s1 s0 s1 s2, s3 s2 s3 s0` |
| `3x` | `s0 s1, (s1 s1)^3` |

DOM-35. `side_presentation()` MUST return an `Error` of the kind `InvalidPairing`, and MUST NOT panic, for the first of these conditions that holds, because such a domain has no side presentation of this section, and `escher info` prints the result for any signature that it reads:

1. The number of corners differs from the number of sides.
2. The domain has more than 256 sides, whose indexes above 255 have no letter of `escher-group`.
3. For a domain that is not all mirrors, a walk of DOM-55 does not return to its start state within $2m$ steps, the vertices of a cycle differ in order, or the cycle copies of a double do not sum to 2.
4. `Relator::new` or `Presentation::new` of `escher-group` rejects a relator or the presentation.

DOM-37. The crate MUST keep the numbering of the sides of every domain that `build_with` returns, and a change that renumbers the sides of a built domain MUST be treated as a change of the public contract of the crate, because the id of a colouring ranks its coset table (GRP-37 of the group design), whose columns follow the generators in side order, so a renumbering renames ids without an error, and a user who rendered `--colouring 3a` then gets another picture under the same id. The numbering depends only on the canonical signature and never on a setting.

## 6. Construction

### 6.1. Algorithm

DOM-5. `build_with` MUST construct a hyperbolic reflection triangle by the steps of this section, a polygon by the steps of Section 6.10, a Euclidean domain by the steps of Section 6.5, a spherical one by the steps of Section 6.7, the domain of a rotation signature by the steps of Section 6.8, a wallpaper domain and the shear of `2222` by the steps of Section 6.13, and a spherical group domain by the steps of Section 6.16, each in its order, because the accuracy of Section 9 and the margins of Section 8.4 are measured for exactly these steps, and another order of the same operations gives other rounding errors that no test measures.

Let $n_0 \ge n_1 \ge n_2$ be the corner orders and $\alpha_j = \pi / n_j$:

1. Return the error of DOM-18, if one applies. Compute the area of the signature as `PI` times the numerator of `area_over_pi()` divided by its denominator. Convert each to `f64` by splitting the integer into its upper and lower 32 bits and adding the two parts, which rounds once and needs no limit on its size and no `as` cast.
2. Compute each $\alpha_j$ as `PI / f64::from(n_j)`, and its sine and cosine.
3. Compute two side lengths by the law of cosines solved for a side:
   - $X_a = \dfrac{\cos\alpha_1 + \cos\alpha_2 \cos\alpha_0}{\sin\alpha_2 \sin\alpha_0}$ and $L_a = \operatorname{arcosh} X_a$, the length of side 0, from vertex 2 to vertex 0.
   - $X_b = \dfrac{\cos\alpha_0 + \cos\alpha_2 \cos\alpha_1}{\sin\alpha_2 \sin\alpha_1}$ and $L_b = \operatorname{arcosh} X_b$, the length of side 2, from vertex 1 to vertex 2.
4. Place the triangle in the standard position:
   - $W_2 =$ `hyperbolic::ORIGIN`.
   - $W_0 =$ `hyperbolic::boost(L_a) * hyperbolic::ORIGIN`.
   - $W_1 =$ `hyperbolic::rotation(alpha_2) * (hyperbolic::boost(L_b) * hyperbolic::ORIGIN)`.
5. Compute $c =$ `hyperbolic::normalize_point(W_0 + W_1 + W_2)` and $M =$ `hyperbolic::inverse(hyperbolic::translation(c))`.
6. Compute each vertex $V_j = M W_j$, and do not renormalize it (DOM-10).
7. For each side $j$, with indexes modulo 3, compute $u =$ `hyperbolic::wall_through(V_{j-1}, V_j)`, and negate $u$ if `hyperbolic::side(hyperbolic::covector(u), V_{j+1})` is positive. Side $j$ gets the normal $u$, the covector `hyperbolic::covector(u)`, the pairing `hyperbolic::reflection(u)`, the partner $j$, the kind `Mirror`, and the orientation `Reversing`.
8. Compute the centre as `hyperbolic::normalize_point(V_0 + V_1 + V_2)`.
9. Return `Numerical` if a call of step 5, 7, or 8 returned an error, if any stored number is not finite, or if the side value at the opposite vertex is not strictly negative after the orientation.

DOM-6. The construction and the measurements MUST NOT use a relation between the inner product of two normals and the corner angle, except for the corner angle of a domain with two vertices, as DOM-20 states, because the only such relation in the research is stated with inward normals in the conventions of [RAT] (Section 7.4 of the geometry reference), and its form with the outward normals of this project is part of `UNV-26`.

### 6.2. Source of Each Step

| Step | Statement used | Source |
| --- | --- | --- |
| 1, 3, 4 | A hyperbolic triangle with the angles $\pi/n_j$ exists when they sum to less than $\pi$, is unique up to congruence, and gives a discrete reflection group | Example 6.5.3 of [DAVIS2008] (Section 9.1 of the domain reference), and Fact 3 of [CFKP] (Section 10.1 of the geometry reference) |
| 2 | A corner of order $n$ has the angle $\pi/n$ | The hypotheses of Theorem 6.4.3 of [DAVIS2008] (Section 4.5 of the domain reference) |
| 3 | $\cosh c = (\cos\alpha\cos\beta + \cos\gamma)/(\sin\alpha\sin\beta)$ with $c$ opposite $\gamma$, at curvature $-1$ | [BEA] Section 7.12, p. 148, and [RAT] Theorem 3.5.4, p. 86 (Section 10.2 of the geometry reference) |
| 5, 8 | The centre is the normalized sum of the finite vertices | `DEC-12`, a choice of the architecture |
| 7 | The wall through two points is the unit spacelike vector orthogonal to both | Equation (6.6) of [DAVIS] (Section 7.4 of the geometry reference). The formula of `hyperbolic::wall_through` rests on `UNV-26` |

### 6.3. Placement

The final position moves the centre of `DEC-12` to the origin, because the owner decided on one canonical view centred on the domain (Section 10.1 of the architecture). It also keeps the walls close to the origin, which keeps the entries of the pairings small.

The double of a rotation signature leaves its generating domain in place and takes its centre. The owner decided that the canonical view of a rotation signature is the view of its starred signature, so that `732` and `*732` show the same tiling in the same place (Section 10.1 of the architecture).

### 6.4. Theorems That Make the Triangle a Fundamental Domain

This document adds no proof. `verify()` evaluates the hypotheses that a computed domain can miss, which the checklist of Section 4.8 of the domain reference collects, and Section 8.2 names the condition of each check:

| Statement | Source |
| --- | --- |
| The reflections in the faces of a simple convex polytope in $H^n$, $E^n$, or $S^n$, whose dihedral angles are $\pi/m_{ij}$ where two faces meet, generate a discrete group, isomorphic to the Coxeter group, and the polytope is a strict fundamental domain for it | Theorem 6.4.3 of [DAVIS2008], p. 83 (Sections 4.5 and 9.6 of the domain reference, which applies it to compact polygons only) |
| The group of a triangle has the presentation $\langle r_1, r_2, r_3 : r_i^2 = (r_i r_j)^{m} = 1 \rangle$ with the orders of the corners | Section 4.4 of [MASKIT2001], p. 276 (Section 4.4 of the domain reference) |
| For one polygon whose pairings are all reflections, the only condition to check is that the angles have the form $\pi/m$ | [EPSTEIN-PETRONIO1994], pp. 161 and 166, stated as remarks (Section 4.9 of the domain reference) |

### 6.5. Euclidean Construction

Let $\alpha_j = \pi / n_j$ for the corner orders $n_0 \ge n_1 \ge n_2$ of a triangle, and let $a$ be the validated value of `aspect` for the rectangle:

1. Return the error of DOM-18, if one applies. For a triangle, compute each $\alpha_j$ as `PI / f64::from(n_j)`, and $l = \sin\alpha_0 / \sin\alpha_1$.
2. Place the polygon in the standard position:
   - For a triangle: $W_2 =$ `euclidean::ORIGIN`, $W_0 = (1, 0, 1)$, and $W_1 =$ `euclidean::rotation(alpha_2) * (l, 0, 1)`.
   - For the rectangle: $w = \sqrt{a}$ and $h = 1 / w$, and $W_0 = (w/2, -h/2, 1)$, $W_1 = (w/2, h/2, 1)$, $W_2 = (-w/2, h/2, 1)$, and $W_3 = (-w/2, -h/2, 1)$.
3. Compute $s = W_0 + \dots + W_{m-1}$ and the mean $g = s / s_3$.
4. Compute each vertex $V_j =$ `euclidean::translation((-g_1, -g_2, 1)) * W_j`.
5. Compute the centre as the sum of the $V_j$ divided by its last coordinate.
6. For each side $j$, with indexes modulo $m$, compute $c =$ `euclidean::wall_through(V_{j-1}, V_j)`, and negate $c$ if `euclidean::side(c, centre)` is positive. Side $j$ gets the normal $(c_1, c_2, 0)$, the covector $c$, the pairing `euclidean::reflection(c)`, the partner $j$, the kind `Mirror`, and the orientation `Reversing`.
7. Return `Numerical` if a call of step 6 returned an error, if any stored number is not finite, or if the side value at the centre is not strictly negative for every side.

The triangle has side 0 of length 1. The rectangle has the area 1, with side 0 at the bottom and side 1 on the right (`DEC-17`). These statements support the steps:

| Step | Statement used | Source |
| --- | --- | --- |
| 1, 2 | The triangle with the angles $\pi/n_j$ exists for exactly the three triples, and is determined up to similarity by its angles | Example 6.5.2 of [DAVIS2008], and Section 7.2 of [RAT], pp. 277 and 279 (Section 9.1 of the domain reference) |
| 1, 2 | The vertices $W_j$ of the triangle | No source. `UNV-28`, the candidate of item 26 of Section 15.1 of the geometry reference. Checks 3 and 5 test it on every build, and a test compares the walls with the three lines of SymmHub's code |
| 2 | The reflections in the sides of a rectangle generate the group `*2222` | Example 13.1.3 of [TH], p. 298, and [CH], p. 252 (Section 9.4 of the notation reference), and Example 6.5.2 of [DAVIS2008] |
| 2 | The rectangles form a family of one parameter | [VONGAGERN2009], p. 7 (Section 9.5 of the domain reference), and [CBG], p. 41 (Section 10.2 of the notation reference). Whether the count includes the scale is `UNV-10` |
| 6 | The line through two vertices | No source (item 24 of Section 15.1 of the geometry reference) |

### 6.6. Shape Parameter and Validation

| Name | Signatures | Minimum | Maximum | Default | Meaning |
| --- | --- | --- | --- | --- | --- |
| `aspect` | `*2222`, `2222`, `o`, `**`, `xx`, `*x`, `22*`, `22x`, and `2*22` | 0.125 | 8 | 1 | The width $w$ divided by the height $h$ of the rectangle $F$ of Section 6.5. For `2222`, $F$ is the generating rectangle, so the double is $2 \cdot$ `aspect` times as wide as it is high. For `o`, the length of its first lattice vector divided by the height of its second |
| `skew` | `o` and `2222` | -0.5 | 0.5 | 0 | The first coordinate of the second lattice vector divided by the length of the first lattice vector, positive when the second vector leans right |
| `cornerpair<k>.length` | `*p1...pn` with 4 to 8 corners | 0.5 | 3.5 | DOM-45 | The length of the mirror side between the two right angles of the $k$-th corner pair |
| `slice<i>.length` | `*p1...pn` with 4 to 8 corners | 0.5 | 3.5 | DOM-45 | The length of the common perpendicular of the two sides just outside the arc that the $i$-th slice cuts off, which are side $\mathrm{first}(y)$ and side $\mathrm{last}(x) + 1$ for the two features $y$ and $x$ that the cut of the slice removes (Section 6.10) |

Every other signature has no parameter. The lengths are hyperbolic lengths at the curvature $-1$, and a polygon has $n - 3$ of them. That a slice length has this meaning is a reader's inference (`UNV-27`), which the tests confirm.

DOM-53. `parameters` MUST give `o` and `2222` the parameters `aspect` and then `skew`, MUST give `*2222`, `**`, `xx`, `*x`, `22*`, `22x`, and `2*22` the one parameter `aspect`, and MUST give `4*2` and `3*3` none, with the ranges and defaults of the table above, and the numbering of the sides of each of the ten domains MUST NOT depend on the value of either parameter. For `2222`, `build_with` MUST return the domain of Section 6.8 bit for bit when `skew` is exactly 0, which includes $-0.0$, and MUST apply the shear of Section 6.13 only when it is not. The reasons are that `escher info` prints the parameters in this order, that a numbering that changed with a setting would rename the colouring ids without an error (DOM-37), and that the golden images of `2222` at `skew` 0 must not change.

The lattice vectors are $(w, 0)$ and $(\mathrm{skew} \cdot w, h)$ for `o`, and $(2w, 0)$ and $(2 \, \mathrm{skew} \cdot w, 2h)$ for `2222`. A shift of the second lattice vector by a whole first vector gives the same lattice, so the range of `skew` reaches every lattice of the family at a given `aspect` (`UNV-33`). The convention is `DEC-52` of the architecture. The design asserts no count of parameters, so `deformation_dimension()` of `escher-signature` stays as the signature design states (`UNV-10`).

DOM-18. `build_with` MUST check in this order, and MUST return the first error that applies, because `escher-cli` prints the error of a combination of a signature and settings, and its snapshots fix which kind each combination gives:

1. The predicate of Section 4, else `UnsupportedSignature`.
2. The limit of eight orders of DOM-38, and then the limit of DOM-3, or for `2*n` that of DOM-63, else `LimitExceeded`.
3. Every name of a setting is equal, byte for byte, to the name of a `ParameterSpec` of the signature, else `UnknownParameter`.
4. Every value is finite and within the closed range of its `ParameterSpec`, else `ParameterOutOfRange`.
5. A parameter without a setting takes its default value.

The construction and its guard run after these steps and can return `Numerical`.

DOM-45. `parameters` MUST give a polygon the parameters `cornerpair<k>.length` for its corner pairs, numbered from 1 in the order of the scan of step 2 of Section 6.10, followed by `slice<i>.length` for its slices, numbered from 1 in the order of the cuts of step 3, each with the closed range 0.5 to 3.5 and the default of the steps below, because a name or an order that depended on anything but the canonical signature would give one orbifold two sets of names (SIG-9 of the signature design). The default MUST be computed by these steps, with $\theta_j = \pi / n_j$:

1. Find the inradius $d$ by bisection from $g(d) = \pi$, with $g(t) = \sum_j \arcsin\big(\cos(\theta_j/2) / \cosh t\big)$, equations (7.16.2) and (7.16.3) of [BEA]. Start from the bracket $[0, t_1]$, with $t_1$ the first of $1, 2, 4, \dots$ at which $g(t_1) < \pi$, because $g$ is continuous and decreasing and $g(0) > \pi$ for these angles (proof of Theorem 7.16.2 of [BEA]). Bisect until the midpoint equals an endpoint of the bracket, at most 200 times.
2. Compute $\alpha_j = \arcsin\big(\cos(\theta_j/2) / \cosh d\big)$ for each corner.
3. Place vertex $j$ at the distance $\rho_j$ from the origin, with $\cosh \rho_j = \cot\alpha_j \cot(\theta_j/2)$, at the direction $\varphi_j$, with $\varphi_0 = 0$ and $\varphi_j = \varphi_{j-1} + \alpha_{j-1} + \alpha_j$, as `hyperbolic::rotation(phi_j) * (hyperbolic::boost(rho_j) * hyperbolic::ORIGIN)`.
4. Take the default of a corner pair as `hyperbolic::distance` between its two vertices, and the default of a slice as $\operatorname{arcosh} \lvert \langle u_a, u_b \rangle \rvert$ for the unit normals $u_a$ and $u_b$ of the two sides of its meaning, from `hyperbolic::wall_through` and the form of `escher-geometry`.
5. Round each default to three decimals as `(x * 1000.0).round() / 1000.0`, and clamp it to the range 0.5 to 3.5. A default that is NaN becomes the minimum 0.5, which keeps `parameters` total.

The default shape is the polygon with an inscribed circle of the proof of Theorem 7.16.2 of [BEA] (Sections 9.4 and 9.4.2 of the domain reference), up to the rounding. It is the regular polygon when the orders are equal, so `*3333` has the default 1.317, which is $\operatorname{arcosh} 2$ rounded. The rounding lets `escher-cli` print a default without digits that depend on the last bits. The relation of step 3 applies Theorem 7.11.3 (ii) of [BEA] to the right triangle of its Figure 7.16.1, and the relation of step 4 is Theorem 3.2.8 of [RAT] with equation (3.2.7), p. 73. Both applications are candidate statements (items 29 and 30 of Section 15.1 of the geometry reference).

### 6.7. Spherical Construction

After DOM-18, compute the area of the signature as step 1 of Section 6.1 does. For a triangle, with $n_0 \ge n_1 \ge n_2$ and $\alpha_j = \pi / n_j$:

1. Compute each $\alpha_j$ as `PI / f64::from(n_j)`, and its sine and cosine.
2. Compute $X_a$ and $X_b$ by the expressions of step 3 of Section 6.1, which are here the cosines of sides 0 and 2, and $L_a = \arccos X_a$ and $L_b = \arccos X_b$ on the argument clamped to $[-1, 1]$.
3. Place the triangle in the standard position: $W_2 =$ `spherical::ORIGIN`, $W_0 =$ `spherical::boost(L_a) * spherical::ORIGIN`, and $W_1 =$ `spherical::rotation(alpha_2) * (spherical::boost(L_b) * spherical::ORIGIN)`.
4. Compute $c =$ `spherical::normalize_point(W_0 + W_1 + W_2)`, $M =$ `spherical::inverse(spherical::translation(c))`, and each vertex $V_j = M W_j$, with no renormalization.
5. For each side $j$, with indexes modulo 3, compute $u =$ `spherical::wall_through(V_{j-1}, V_j)`, and negate $u$ if `spherical::side(u, V_{j+1})` is positive. Side $j$ gets the normal $u$, the covector $u$, the pairing `spherical::reflection(u)`, the partner $j$, the kind `Mirror`, and the orientation `Reversing`.
6. Compute the centre as `spherical::normalize_point(V_0 + V_1 + V_2)`.
7. Return `Numerical` under the conditions of step 9 of Section 6.1.

For a lune of the order $n$, with $\theta = \pi / n$:

1. Compute $\theta$ as `PI / f64::from(n)`, and $(s, c)$ as `(theta / 2.0).sin_cos()`. For $n = 1$, which only the domains of `*` and `x` reach, set $s = 1$ and $c = 0$ exactly instead.
2. Set $V_0 = (0, 1, 0)$, $V_1 = (0, -1, 0)$, and the centre `spherical::ORIGIN`. The rule of `DEC-12` gives the zero vector for two antipodal vertices, so this centre is a choice of this design.
3. Side 0 gets the normal $(c, 0, -s)$ and side 1 the normal $(-c, 0, -s)$. Each side gets its normal as its covector, the pairing `spherical::reflection(normal)`, the partner $j$, the kind `Mirror`, and the orientation `Reversing`.
4. Return `Numerical` if any stored number is not finite, or if the side value at the centre is not strictly negative for both sides.

These statements support the steps:

| Statement used | Source |
| --- | --- |
| The second law of cosines, $\cos c = (\cos\alpha \cos\beta + \cos\gamma)/(\sin\alpha \sin\beta)$ with $c$ opposite $\gamma$ | [RAT], Theorem 2.5.4, p. 51 (Section 11.3 of the geometry reference) |
| The triangle exists for these triples and is determined up to congruence by its angles | Example 6.5.1 and the sentence of Example 6.5.3 of [DAVIS2008] (Section 9.1 of the domain reference) |
| The great circle through two vertices | [RAT], Section 2.1 (Section 11.1 of the geometry reference) |
| The two sides of the lune meet at the angle $\theta$ at each vertex | The definition of a lune and of its angle, [RAT], p. 51. That the outward normals of step 3 give this angle has no source (item 28 of Section 15.1 of the geometry reference, part of `UNV-26`) |
| The two reflections of the lune generate a group of order $2n$, and the lune is a strict fundamental domain for it | No source. `UNV-29` (item 9 of Section 13.3 of the domain reference), which DOM-22 tests |

### 6.8. Rotation Construction

DOM-23. `build_with` MUST build the domain of a rotation signature as the double $D = F \cup R_1(F)$ of the generating domain $F$ across the wall of its side 1, MUST leave $F$ where Sections 6.1 to 6.10 place it, and MUST give the double the centre of $F$, except that `2222` with `skew` other than 0 is the shear of that double by Section 6.13 (DOM-53), because the owner decided that `732` and `*732` show the same tiling in the same place (Section 6.3), the border oracle of `escher-render` compares the two images in one view, and the measurements of Sections 8.4 and 9.6 cover this wall and this placement only.

Let $F$ have the $n$ vertices $V_0, \dots, V_{n-1}$ with the corner orders $n_0, \dots, n_{n-1}$, and the sides $S_j$ from $V_{j-1}$ to $V_j$, with indexes modulo $n$, each with its normal $u_j$, its covector $c_j$, and its reflection $R_j$. After DOM-18, compute the area of the rotation signature as step 1 of Section 6.1 does, and then:

1. Build $F$ by the construction of the starred signature, for `2222` with the validated value of `aspect`, and for `p1...pn` at the default shape (DOM-47). Return its error, if it returned one.
2. Set the $2n - 2$ vertices of $D$:
   - $W_0 = V_0$ and $W_{n-1} = V_1$.
   - $W_k = R_1 V_{n-k}$ for $k$ from 1 to $n - 2$, as the plain product of the matrix and the vector, with no renormalization (DOM-10).
   - $W_{n-1+k} = V_{1+k}$ for $k$ from 1 to $n - 2$.
3. Set side $T_k$ of $D$, from $W_{k-1}$ to $W_k$, with indexes modulo $2n - 2$:
   - $T_0$ is $S_0$, and $T_k$ for $k$ from $n$ to $2n - 3$ is $S_{k - n + 2}$, each with the normal and the covector of $F$, bit for bit.
   - $T_k$ for $k$ from 1 to $n - 1$ is the image of $S_j$ with $j = (n + 1 - k) \bmod n$. Its normal is $R_1 u_j$. Its covector is `hyperbolic::covector` of that normal for a hyperbolic domain, the normal itself for a spherical domain, and $R_1^{T} c_j$ for a Euclidean domain, whose normal is then $(c'_1, c'_2, 0)$ for that covector $c'$.
4. Give side $k$ the partner $(2n - 1 - k) \bmod (2n - 2)$.
5. Give each side its pairing by DOM-25 and the orientation `Preserving`. Give a side of a hyperbolic double the kind `Rotation` when it is $S_j$ or the image of $S_j$ with $j$ equal to 0 or 2, the two sides whose walls meet the wall of side 1 at $V_0$ and $V_1$, and the kind `Translation` for every other $j$. This rests on the statement of Section 14 that the walls of two sides of a polygon that are not adjacent do not meet, which check 2 tests on every build. Give a side of a Euclidean or spherical double the kind `Translation` when its pairing passes the translation test of DOM-27, and `Rotation` otherwise.
6. Give vertex $W_0$ the order $n_0$ and the copies 2, vertex $W_{n-1}$ the order $n_1$ and the copies 2, and every other vertex the order of the vertex of $F$ that it is or that it is the image of, and the copies 1.
7. Give $D$ the centre of $F$, bit for bit.
8. Return `Numerical` if any stored number is not finite, or if the side value of the centre is not strictly negative for every side.

The steps give these classes. $V_j'$ is $R_1 V_j$:

| Class | $n$ | Vertices of $D$ | Side pairs and kinds | Flat vertices | Vertex cycles |
| --- | --- | --- | --- | --- | --- |
| Kite | 3 | $V_0$, $V_2'$, $V_1$, $V_2$ | 0 and 1, 2 and 3, by rotation | $W_2$ when $n_1 = 2$, so for `n22`, and also $W_0$ for `222` | $\{W_0\}$, $\{W_2\}$, $\{W_1, W_3\}$ |
| Double of the rectangle | 4 | $V_0$, $V_3'$, $V_2'$, $V_1$, $V_2$, $V_3$ | 0 and 1 by rotation, 2 and 5 by translation, 3 and 4 by rotation | $W_0$ and $W_3$ | $\{W_0\}$, $\{W_3\}$, $\{W_1, W_5\}$, $\{W_2, W_4\}$ |
| Double of the lune | 2 | $V_0$, $V_1$ | 0 and 1, by rotation | Both, for `22` | $\{W_0\}$, $\{W_1\}$ |
| Double of a polygon | 4 to 8 | $V_0$, $V_{n-1}'$, ..., $V_2'$, $V_1$, $V_2$, ..., $V_{n-1}$ | $k$ and $(2n - 1 - k) \bmod (2n - 2)$. The pair 0 and 1 and the pair $n - 1$ and $n$ by rotation, and every other pair by translation | $W_{n-1}$ when $n_1 = 2$, and also $W_0$ when every order is 2 | $\{W_0\}$, $\{W_{n-1}\}$, and $\{W_{n-j}, W_{n+j-2}\}$ for $j$ from 2 to $n - 1$ |

The choice of side 1 is a proposed default (item 19 of Section 15.3), because `DEC-11` leaves the wall to this document. SymmHub's `getGroup_KLM` also doubles the triangle across one side (Section 7.2.7 of `docs/research/symmhub.md`).

DOM-24. The vertices, the sides, and the partners of a double MUST follow steps 2 to 4 of this section, because the renderer records the side index of every fold step, `escher-cli` prints the angles and the side lengths in this order, and check 4 finds the vertex cycles by walking these partners.

DOM-25. The pairing of a side of a double that is $S_j$ MUST be $R_1 R_j$, and that of a side that is the image of $S_j$ MUST be $R_j R_1$, each the compensated product of the two reflections that $F$ stores: every entry MUST be the compensated dot product of a row and a column of the two `f64` matrices, with error-free products by a fused multiply-add and a compensated sum of the three products and their errors, because with plain products a fold near a corner of order 1000 failed to converge on a prototype (Section 6.8 of `docs/design/render.md`).

Compensated arithmetic does not guarantee correct rounding. The tests establish it for the doubles of Section 9.6, and bound the error of the few entries that miss it for the doubles of polygons (Section 15.1). The compensation does not reduce the isometry defect of a pairing in general.

DOM-26. Where the wall of a side $S_j$ meets the wall of side 1 at a corner of order 2, at $V_0$ or $V_1$, the double MUST keep $S_j$ and its image as two sides that are partners of each other and meet at a flat vertex, and MUST NOT make any side its own partner, because Theorem 12 of [SOLOMYAK2020] requires that no side is paired with itself (Section 4.1 of the domain reference), and check 2 treats a side that is its own partner as a mirror. The same rule holds for a side of a wallpaper domain that a half-turn about its midpoint maps onto itself, which `22*` and `2*22` split at the centre of the half-turn.

DOM-47. `build_with` MUST build the domain of a rotation signature `p1...pn` with four to eight orders as the double of this section of the polygon of its starred signature at the default shape of DOM-45, and `parameters` MUST give it no parameter, because the research has no source for parameters of `p1...pn` beyond the lengths of the polygon (Section 9.4.2 of the domain reference), and a parameter that moved only part of a larger family, without its twists, would be misleading to name. The guard of DOM-44 runs on the double alone. It is `DEC-50` of the architecture, which records that a later construction with parameters of its own would renumber the sides (DOM-37).

### 6.9. Theorems That Make the Double a Fundamental Domain

| Statement | Source | Status |
| --- | --- | --- |
| A convex hyperbolic polygon with finitely many sides, with side pairings in $PSL_2(\mathbb R)$, no side paired with itself, and every elliptic cycle meeting $m \cdot \mathrm{sum}(E) = 2\pi$, is a fundamental domain of the Fuchsian group that its pairings generate, which the cycle relators present | Theorem 12 and Definition 11 of [SOLOMYAK2020] (Section 4.1 of the domain reference), and Theorem 6.14 with condition (a) of [SERIES2013] (Section 4.2) | Sourced, hyperbolic |
| For the Euclidean plane and the sphere, Pairing, Connected, Cyclic, and Finite give a discrete group with the cell as a fundamental domain, whatever the orientation of the pairings | Theorem 4.14 with (k) of [EPSTEIN-PETRONIO1994] (Section 4.9 of the domain reference), and Theorem 13.5.3 of [RATCLIFFE] with its completeness hypothesis (Section 4.10) | Sourced. Whether the theorems admit a lune is `UNV-29` and `UNV-30` |
| The product of the pairings along a vertex cycle is a rotation through the angle sum of the cycle, of the form $2\pi/m$, and two mirrors at a corner give $2\theta = 2\pi/m$ | Conditions 3.7, 3.10, and 3.13, Lemma 3.12, and Example 3.15 of [EPSTEIN-PETRONIO1994], and item 3 of Section 4.8 of the domain reference | Sourced |
| A side fixed by a half-turn may be split at the fixed point, with a new vertex of the angle $\pi$ | Section 1 of [VOIGHT2009], slide 22 of [SOLOMYAK2020], and Definition 6.1 of [SERIES2013] (item 2 of Section 4.8 and Section 4.3 of the domain reference) | Sourced. Permitted and not required |
| A convex cell is a convex polyhedron whose proper faces may have been subdivided | Definition 2.8 of [EPSTEIN-PETRONIO1994] (Section 4.9 of the domain reference) | Sourced. That it admits flat vertices is `UNV-31` |
| The rotation triangle group has generators that are products of two reflections, $a_1 = r_2 r_3$ and $a_2 = r_3 r_1$ | Sections 4.4 and 5.9 of [MASKIT2001] (Sections 4.4, 7.6, and 9.1 of the domain reference) | Sourced, hyperbolic |
| The fundamental cells of p3, p4, and p6 consist of two copies of the triangles of p3m1, p4m, and p6m | [VONGAGERN2009] pp. 7 and 12 (Section 9.5 of the domain reference) | Sourced, Euclidean, with hyperbolic relatives |
| The group of the double has the rotation signature | No statement in orbifold notation (gap G10 of Section 13.2 of the domain reference) | `UNV-22` |
| The double of the lune of the angle $\pi/n$ is a fundamental domain of the cyclic group of order $n$ | None (item 10 of Section 13.3 of the domain reference) | `UNV-30` |
| The double of a convex reflection polygon across one wall is convex, with the vertex cycles of the table of Section 6.8 | None (item 11 of Section 13.3 of the domain reference) | `UNV-31` |

### 6.10. Polygon Construction

Let $n$ be the number of corners, from 4 to 8, $n_0, \dots, n_{n-1}$ the corner orders in the canonical order, $\alpha_j = \pi / n_j$, and the lengths the validated values of the parameters. Indexes of vertices and sides are modulo $n$:

1. Return the error of DOM-18, if one applies, and compute the area of the signature as step 1 of Section 6.1 does.
2. Features. Scan the corners from $j = 0$. When $n_j = 2$, $j + 1 < n$, and $n_{j+1} = 2$, append the corner pair $k$, numbered from 1 in the order of the scan, with $\mathrm{first} = j$ and $\mathrm{last} = j + 1$, and continue at $j + 2$. Otherwise append the corner $j$, with $\mathrm{first} = \mathrm{last} = j$, and continue at $j + 1$. The scan does not wrap around.
3. Cuts. Let $L$ be the list of step 2. While $L$ has more than three features, let $x$ be its last feature and $y$ the one before it, and remove both. Create the slice $i$, numbered from 1 in the order of the cuts. Record the sheet $(y, x, \bar s_i)$, in which $\bar s_i$ is the slice $i$ standing for the complementary arc $[\mathrm{last}(x) + 1 .. \mathrm{first}(y) - 1]$, and put at the front of $L$ the slice $i$ standing for the arc $[\mathrm{first}(y) .. \mathrm{last}(x)]$. When three features remain, record them in the order of $L$ as the root sheet.
4. For each sheet and each two consecutive features $f$ and $g$ in its cyclic order, require $\mathrm{last}(f) + 1 \equiv \mathrm{first}(g) \pmod n$. The gap between $f$ and $g$ then lies on side $\mathrm{last}(f) + 1$.
5. Gaps. For each sheet and each two consecutive features $f$ and $g$, with $h$ the third feature, give each feature its pair $(c, s)$: $(\cos\alpha, \sin\alpha)$ for a corner of the angle $\alpha$, and $(\cosh \ell, \sinh \ell)$ for a corner pair or a slice of the length $\ell$. Compute $X = (c_f c_g + c_h) / (s_f s_g)$, and the gap as `X.acosh()` when $f$ and $g$ are both corners or both not corners, and as `X.asinh()` otherwise. Every sheet gets all three of its gaps.
6. Side lengths. Give side $\mathrm{last}$ of each corner pair the value of its parameter. Give every other side $j$ the sum of the gaps that lie on it, over the sheets in the order in which step 3 recorded them and over the gaps of a sheet in the order of step 4.
7. Walk, in double-double arithmetic. Let $F$ be the identity and $V_0 =$ `hyperbolic::ORIGIN`. For $j$ from 1 to $n - 1$, set $F \leftarrow F \, B(L_j)$, take the third column of $F$ as $V_j$, and set $F \leftarrow F \, R(\pi - \alpha_j)$. $B(L)$ is the matrix of `hyperbolic::boost(L)` and $R(\beta)$ that of `hyperbolic::rotation(beta)`, with each entry a double-double number. Side 0 is never set. It closes the polygon.
8. Placement, in double-double arithmetic. Compute $c = \sum_j V_j$, normalize it to the hyperboloid by dividing it by $\sqrt{-\langle c, c \rangle}$, and compute $M$ as the inverse of the translation $T$ that maps the origin to $c = (x, y, t)$. Write $T$ in closed form, with the rows $(1 + x^2/(1 + t), xy/(1 + t), x)$, $(xy/(1 + t), 1 + y^2/(1 + t), y)$, and $(x, y, t)$, and take $M$ as $T$ with the off-diagonal entries of its last row and its last column negated. Set $W_j = M V_j$. With $(x, y)$ the first two coordinates of $W_0$ and $r = \sqrt{x^2 + y^2}$, apply to every $W_j$ the rotation about the origin whose cosine is $x / r$ and whose sine is $-y / r$, which puts $W_0$ on the positive first axis.
9. Round each coordinate of each $W_j$ once to the nearest `f64`, and store the result as vertex $V_j$. Do not renormalize it (DOM-10).
10. Compute the centre as `hyperbolic::normalize_point` of the sum of the stored vertices.
11. For each side $j$, compute $u =$ `hyperbolic::wall_through(V_{j-1}, V_j)`, and negate $u$ if `hyperbolic::side(hyperbolic::covector(u), centre)` is positive. Set the side as step 7 of Section 6.1 does.
12. Return `Numerical` if any of these holds:
    - The condition of step 4 fails, a gap lies on the side of a corner pair, or another side gets no gap.
    - A gap or a side length is not finite or not positive.
    - In step 8 or 9, $-\langle c, c \rangle$, the time coordinate of the normalized centre, or $r$ is not positive, or a stored vertex is not finite.
    - A call of step 10 or 11 returned an error, or the side value at the centre is not strictly negative for every side.
13. Return `Numerical` unless the guard of DOM-44 passes. For the rotation signature `p1...pn`, `build_with` doubles the polygon of step 12 by Section 6.8 and runs the guard on the double instead.

For `*3333`, the features are the corners $c_0$ to $c_3$, and the sheets are $(c_2, c_3, \bar s_1)$ with $\bar s_1 = [0 .. 1]$, and then the root $(s_1, c_0, c_1)$ with $s_1 = [2 .. 3]$.

DOM-39. The construction MUST derive the features, the cuts, and the sheets from the canonical corner orders by steps 2 to 4, MUST record each cut sheet as $(y, x, \bar s_i)$ with $\bar s_i$ standing for the complementary arc, and MUST return `Numerical` when a gap fails the condition of step 4, because the side on which a gap lies follows from that order alone, and a sheet in another order, such as $(x, y, s)$, the order in which the features leave the list, puts its gaps on the wrong sides, so the polygon does not close.

DOM-40. The construction MUST keep the three features of every sheet in their counterclockwise cyclic order, and MAY start a sheet at any of its features, but MUST NOT exchange two features of a sheet, because an exchange reverses the sheet and puts the corners of the polygon in another cyclic order. That is the defect of SymmHub's code (Section 6.8 of `docs/research/symmhub.md`).

DOM-41. The gaps MUST be computed by the one function of step 5 for every two consecutive features of every sheet, with its two branches, and the length of a side MUST be the value of its corner pair or the sum of the gaps on it by step 6, because the walk needs the length of every side, and a closing gap computed in any other form would rest on no statement of the research. The function is the generalized law of cosines of SymmHub's `edgeLength` (Section 8.7 of the domain reference). SymmHub computes only two gaps of each sheet and lays out the third by its turtle (Section 6.4.1 of `docs/research/symmhub.md`).

DOM-42. The walk of step 7 and the placement of step 8 MUST compute every entry of every factor matrix and every product in double-double arithmetic, and MUST round each coordinate of each vertex to `f64` once, after the placement, because an `f64` walk fails `verify()` for many shapes, through the rounding of the factor matrices and not of their products. Neither renormalizing the frames or vertices nor a second `f64` walk from the placed frame removes the error.

The lengths $L_j$ stay `f64` values, because a change of a length keeps each factor an isometry. The arithmetic is that of [QD], which no author of this design read (Section 14), on the error-free sum and product that DOM-25 also uses. These functions are not in [QD] or need a stated form:

- $\cosh L$ and $\sinh L$ of an `f64` length $L$: reduce $L$ by $k \ln 2$, with $k$ rounded to an integer, scale the remainder by $2^{-10}$, sum the Taylor series of $e^{r} - 1$ to the 12th power, and undo the scaling with 10 steps of $t \leftarrow 2t + t^2$, which keeps $e^{r} - 1$ free of cancellation. Multiply $e^{r}$ by $2^k$ to get $e^L$. Then $\cosh L = (e^L + e^{-L})/2$ and $\sinh L = (e^L - 1)(1 + e^{-L})/2$. A length that is not finite or whose absolute value is above 700 gives NaN.
- $\cos\alpha$ and $\sin\alpha$ of $\alpha = \pi/n_j$: one Taylor series of each with 22 terms and no argument reduction, because $\alpha \le \pi/2$. The rotation of step 7 uses $\cos(\pi - \alpha) = -\cos\alpha$ and $\sin(\pi - \alpha) = \sin\alpha$.

Each double-double function MUST match the reference arithmetic of Section 12.2 within the bound that its test sets (TEST-13 of the coding standard), because the rounding of the factors is what makes an `f64` walk fail.

DOM-43. The construction MUST place the polygon with its centre at the origin and vertex 0 on the positive first axis by step 8, MUST number its vertices and sides by DOM-4, and MUST make this numbering depend only on the canonical signature and never on the values of the parameters, because the colouring ids depend on the numbering (DOM-37). The placement of vertex 0 makes the orientation of the polygon in the canonical view predictable for the artist. It is `DEC-49` of the architecture.

DOM-44. `build_with` MUST return `Numerical` for a polygon, and for the double of a polygon, unless `verify().passed()` holds for the built domain, because `escher render` folds into a domain without calling `verify()`, the construction rests on unverified statements (Section 14), and a shape that the arithmetic cannot build within the tolerances would otherwise reach the renderer as a wrong polygon. The guard runs all six checks, because polygons exist that pass checks 3 and 5 alone and fail another check.

A refusal by the guard is the documented outcome for a shape too extreme to build accurately, and not a defect of the crate. The exact polygon rounded once to `f64` fails for about the same share of settings, by checks 1 and 2. The triangles, the other Euclidean and spherical reflection domains, and their doubles have no guard, because they pass every check over their measured ranges and a guard would double the cost of `escher info --check`.

### 6.11. Theorems That Make the Polygon a Fundamental Domain

Theorem 6.4.3 of [DAVIS2008] of Section 6.4 applies to each polygon that the guard passes, whatever the sheet formulas computed. The unverified statements bear on how the polygon is found: a wrong formula can make a build fail the guard, or make a parameter mean something other than Section 6.6 states, and it cannot produce a wrong group.

| Statement | Source | Status |
| --- | --- | --- |
| A convex polygon with the angles $\pi/m_j$ in a given order exists when $\sum_j 1/m_j < n - 2$ | Example 6.5.3 of [DAVIS2008], and Theorem 7.16.2 of [BEA], p. 155 (Sections 9.4 and 9.4.2 of the domain reference) | Sourced, existence only |
| The structures of the polygon orbifold are parametrized by the lengths of the cuts into generalized triangles, with one cut omitted and an edge length as a parameter where two corners of order 2 meet | [TH] p. 316 (Sections 9.4 and 9.4.2 of the domain reference) | Sourced. That the slices and corner pairs of Section 6.10 are these cuts and edge lengths is `UNV-7` (item 12 of Section 13.3 of the domain reference) |
| The deformation space of a disc with $l$ corner reflectors has the dimension $l - 3$ | Corollary 13.3.7 of [TH], p. 318, with a reader's substitution (Section 9.4 of the domain reference) | Sourced, dimension only |
| The $\operatorname{arcosh}$ branch of the gap function has the form of the formulas of the triangle, the quadrilateral with two right angles, the pentagon with four right angles, and the right-angled hexagon | Theorems 3.5.4, 3.5.7, 3.5.11, and 3.5.13 of [RATCLIFFE] (Section 8.7 of the domain reference) | The correspondence is a reader's reading, part of `UNV-6` |
| The $\operatorname{arsinh}$ branch of the gap function, including the closing gaps of the sheets with one or two corners | None (gap G3 of Section 13.2 of the domain reference) | `UNV-6`, which includes the pentagon relation of `UNV-12` |
| Every sheet exists and closes for lengths in the range, and the gaps at the end of a slice lie on one geodesic | None (items 13 and 14 of Section 13.3 of the domain reference) | `UNV-27` |

### 6.13. Wallpaper Construction

Let $a$ be the validated value of `aspect`, $k$ that of `skew`, $w = \sqrt{a}$, and $h = 1/w$. $F$ is the rectangle of `*2222` of Section 6.5 at $a$, bit for bit, with the vertices $W_0$ to $W_3$. Where a mirror line or a glide axis can be horizontal or vertical, it is vertical.

DOM-50. `build_with` MUST give each of the ten domains the vertices, the sides, the partners, the kinds, the orientations, and the vertex orders of this table, with the numbering that it states, because the colouring ids depend on the numbering (DOM-37), the renderer reads the partner, the orientation, and the pairing of every side, `escher info` prints the kind of each pair, and check 4 walks the cycles from the partners and compares them with the stored orders:

| Signature | Vertices $V_0, \dots, V_{m-1}$ | Sides | Vertex cycles, with their orders |
| --- | --- | --- | --- |
| `o` | With $A = (w, 0)$ and $B = (k w, h)$: $V_0 = (A - B)/2$, $V_1 = (A + B)/2$, $V_2 = (B - A)/2$, $V_3 = -(A + B)/2$ | 0 and 2 by translation, $P_0$ by $+B$ and $P_2$ by $-B$. 1 and 3 by translation, $P_1$ by $-A$ and $P_3$ by $+A$ | $\{V_0, V_1, V_2, V_3\}$, order 1 |
| `**` | $W_0$ to $W_3$ | 1 and 3 mirrors. 0 and 2 by translation, $P_0$ by $(0, +h)$ and $P_2$ by $(0, -h)$ | Chains $\{V_0, V_1\}$ and $\{V_2, V_3\}$, order 1 |
| `xx` | $W_0$ to $W_3$ | 0 and 2 by glide reflection, $P_0(x, y) = (-x, y + h)$ and $P_2(x, y) = (-x, y - h)$. 1 and 3 by translation, $P_1$ by $(-w, 0)$ and $P_3$ by $(+w, 0)$ | $\{V_0, V_1, V_2, V_3\}$, order 1 |
| `*x` | $W_0$ to $W_3$ | 1 and 3 mirrors. 0 and 2 by the glide reflections of `xx` | Chains $\{V_0, V_2\}$ and $\{V_1, V_3\}$, order 1 |
| `22x` | $W_0$ to $W_3$ | 0 and 2 by the glide reflections of `xx`. 1 and 3 by glide reflection, $P_1(x, y) = (x - w, -y)$ and $P_3(x, y) = (x + w, -y)$ | $\{V_0, V_2\}$ and $\{V_1, V_3\}$, order 2 |
| `22*` | $V_0 = (0, -h/2)$, $V_1 = W_0$, $V_2 = W_1$, $V_3 = (0, h/2)$, $V_4 = W_2$, $V_5 = W_3$ | 0 and 1 by the half-turn about $V_0$. 3 and 4 by the half-turn about $V_3$. 2 and 5 mirrors | $\{V_0\}$ and $\{V_3\}$, order 2. Chains $\{V_1, V_5\}$ and $\{V_2, V_4\}$, order 1 |
| `2*22` | $V_0 = (0, -h/2)$, $V_1 = W_0$, $V_2 = W_1$, $V_3 = W_2$, $V_4 = W_3$ | 0 and 1 by the half-turn about $V_0$. 2, 3, and 4 mirrors | $\{V_0\}$, order 2. The corners $\{V_2\}$ and $\{V_3\}$, order 2. Chain $\{V_1, V_4\}$, order 1 |
| `4*2` | The four vertices of the kite of `442` | 0 and 1 mirrors. 2 and 3 by the rotation through a quarter turn about vertex 2 | The corner $\{V_0\}$, order 2. $\{V_2\}$, order 4. Chain $\{V_1, V_3\}$, order 1 |
| `3*3` | The four vertices of the kite of `632` | 0 and 1 mirrors. 2 and 3 by the rotation through a third of a turn about vertex 2 | The corner $\{V_0\}$, order 3. $\{V_2\}$, order 3. Chain $\{V_1, V_3\}$, order 1 |
| `2222` | The six vertices of Section 6.8, each mapped by the shear $(x, y) \mapsto (x + (k a) y, y)$ | As in Section 6.8: 0 and 1 by the half-turn about $V_0$, 3 and 4 by the half-turn about $V_3$, 2 and 5 by translation, $P_2$ by $(-2w, 0)$ and $P_5$ by $(+2w, 0)$ | $\{V_0\}$, $\{V_3\}$, $\{V_1, V_5\}$, and $\{V_2, V_4\}$, each of order 2 |

The kind of a pair is that of its pairing, with `Rotation` for a half-turn, and a mirror is its own partner. $V_0$ and $V_3$ of `22*` and `2222` and $V_0$ of `2*22` are flat vertices. The construction runs these steps:

1. Return the error of DOM-18, if one applies.
2. Build the base: the rectangle $F$ for `**`, `xx`, `*x`, `22x`, `22*`, and `2*22`, the kite of `442` or `632` by Section 6.8 for `4*2` and `3*3`, or for `2222` the double of Section 6.8 at $a$.
3. Set the vertices of the table. For `o`, compute $A$ and $B$ in `f64`, and each vertex as a sum or difference of $A$ and $B$ multiplied by 0.5.
4. Set the walls. A side of $F$ or of a kite, and each half of a split side of $F$, keeps the normal and the covector of the base, bit for bit. For `o`, compute each covector as `euclidean::wall_through(V_{j-1}, V_j)`, negate it when its side value at `euclidean::ORIGIN` is positive, and take the normal $(c_1, c_2, 0)$.
5. Set the pairings, the partners, the kinds, and the orientations of the table, each pairing by DOM-51.
6. Give each vertex the order of its cycle and the copies 1, and give the domain the centre `euclidean::ORIGIN`. A kite keeps the centre of its double. Its corner orders are read from the orders $c_0$ and $c_2$ of the double as $[c_0/2, 1, c_2, 1]$.
7. For `2222` with $k$ not 0, map each vertex of the double by the shear, computed as `(k * a).mul_add(y, x)`. Compute each wall by `euclidean::wall_through` of the sheared vertices, oriented as in step 4, and set the pairings by DOM-51, with the centres of the half-turns at the sheared $V_0$ and $V_3$ and the translations of the exact length $2w$. A translation vector taken from the sheared vertices can differ from $2w$ in the last place. Everything else stays as Section 6.8 sets it, with the centre `euclidean::ORIGIN`.
8. Return `Numerical` if a call of step 4 or 7 returned an error, if any stored number is not finite, or if the side value at the centre is not strictly negative for every side.
9. Return `Numerical` unless the guard of DOM-54 passes.

DOM-51. `build_with` MUST build each pairing of the ten domains in this way, and MUST NOT build a half-turn from `euclidean::rotation`, because exact entries keep the residuals of checks 1 to 4 at the rounding of the vertices and walls alone, the tests of `escher-render` compare images exactly where every value is dyadic, and the sine of `euclidean::rotation(PI)` is not 0:

- Mirror: `euclidean::reflection` of the stored covector of the side. This includes both mirror sides of a kite, so that the reflection term of check 3 is exactly 0.
- Translation: `euclidean::translation` of the vector of the table.
- Glide reflection: the product of `euclidean::translation(v)` and `euclidean::reflection(c)`, in that order, for the vector $v$ of the table and the covector $c$ of the axis through the origin, $(1, 0, 0)$ for sides 0 and 2, and $(0, 1, 0)$ for sides 1 and 3 of `22x`. The product is exact in `f64`.
- Half-turn about its centre $(c_x, c_y)$, the vertex that the side shares with its partner: the matrix with the rows $(-1, 0, 2c_x)$, $(0, -1, 2c_y)$, and $(0, 0, 1)$, computed as the compensated product of the reflections of the covectors $(0, 1, -c_y)$ and $(1, 0, -c_x)$ of the horizontal and the vertical line through the centre. Every entry is exact. The half-turn takes no covector from the wall of its side, because the offset of a sheared wall can differ from $-c_y$ in the last place.
- Kite: sides 2 and 3 keep the pairings $R_2 R_1$ and $R_1 R_2$ of the double, bit for bit.

DOM-54. `build_with` MUST return `Numerical` for each of the ten domains, including `2222` at every value of `skew`, unless `verify().passed()` holds for the built domain, because `escher render` folds into a domain without calling `verify()`, the constructions rest on `UNV-11` and `UNV-33` of the plan, and a wrong domain would otherwise reach the renderer. It is `DEC-53` of the architecture. No setting in range is known to fail it.

The rectangular domains keep the area 1, and every side lies on a line of the grid of `*2222` at the same `aspect`. A parallelogram for `o` and a shear for `2222` keep the number of sides and map each side onto a side at every value of `skew`, which DOM-37 needs. With one fill colour, `4*2` gives the image of `442` and `3*3` that of `632` (`DEC-55` of the architecture).

### 6.14. Theorems That Make the Wallpaper Domains Fundamental Domains

The theorems of the second and third rows of the table of Section 6.9 apply, and `verify()` checks their hypotheses on every build. These statements bear on the ten domains in particular:

| Statement | Source | Status |
| --- | --- | --- |
| The torus `o` is a parallelogram with opposite sides identified by translations | [CH] p. 250, and Exercise 9.5(1) of [RATCLIFFE], p. 399 (Section 9.5.2 of the domain reference) | Sourced |
| The Klein bottle `xx` is a square glued by the translation $z \mapsto z + 1$ and the glide reflection $z \mapsto -\bar z + 1 + i$ | [RATCLIFFE] p. 399 (Section 9.5.2 of the domain reference) | Sourced. That the domain of `xx` is this square after centring and scaling is a reader's comparison |
| The orbifolds of `*x` and `2*22` from strips and squares of `*2222` | [CH] pp. 249 to 251 (Section 9.5.2 of the domain reference) | Sourced as orbifolds, with no polygon and no pairings as formulas |
| The kite reflected in its axis as the cell of `4*2` and `3*3` | [VONGAGERN2009] p. 12 (Section 9.5.2 of the domain reference) | Sourced as a shape. The pairings as formulas have no source |
| `2222` as two rectangles with half-turns | Example 13.1.4 of [TH] (Section 9.5.2 of the domain reference) | Sourced at `skew` 0. The sheared domain has no source |
| The domains of `**`, `22*`, and `22x` with their pairings, the pairings of `*x`, `2*22`, `4*2`, and `3*3` as formulas, and each shear with the range of `skew` | None (items 17 and 18 of Section 13.3 of the domain reference) | `UNV-33` |
| The group that the pairings of each domain generate has its signature | None in orbifold notation | `UNV-11` |
| The product of the reflections in two lines through the origin at the angle $\theta$ is the rotation through $2\theta$ | Example 3.1.2 of [DAVIS] (Section 12 of the geometry reference) | Sourced for lines through the origin. For a half-turn about another point, item 31 of Section 15.1 of the geometry reference |

### 6.16. Spherical Group Construction

Each domain reuses a construction of Section 6.7 or 6.8 and keeps its placement.

DOM-58. `build_with` MUST give each spherical group domain the base, the vertices, the sides, the partners, the kinds, the orientations, the vertex orders, and the closure of this table, with the numbering that it states, for the reasons of DOM-50. $W_0$ to $W_3$ are the vertices of the kite of the double, with $W_0$ the corner of the largest order of the generating triangle and $W_2$ its second corner. $V_0$ and $V_1$ are the vertices of the lune:

| Signature | Base | Sides | Vertex cycles, with their orders | Stored orders | Closure |
| --- | --- | --- | --- | --- | --- |
| `3*2` | The kite of `432` | 0 and 1 mirrors. 2 and 3 by the rotation through $2\pi/3$ about $W_2$ | The corner $\{W_0\}$ between the mirrors, order 2. $\{W_2\}$, order 3. Chain $\{W_1, W_3\}$, order 1 | $[2, 1, 3, 1]$ | `Cycles` |
| `2*n` | The kite of `(2n)22` | 0 and 1 mirrors. 2 and 3 by the half-turn about the flat vertex $W_2$ | The corner $\{W_0\}$, order $n$. $\{W_2\}$, order 2. Chain $\{W_1, W_3\}$, order 1 | $[n, 1, 2, 1]$ | `Cycles` |
| `n*` | The kite of `n22` | 0 and 1 by the rotation through $2\pi/n$ about $W_0$. 2 and 3 mirrors, which meet at the flat vertex $W_2$ | $\{W_0\}$, order $n$. Chain $\{W_1, W_3\}$, order 1. The flat corner $\{W_2\}$ between the two mirrors, order 1 | $[n, 1, 1, 1]$ | `Cycles` |
| `nx` | The lune of `*nn` | 0 and 1 by rotary reflection | $\{V_0, V_1\}$, order $n$ | $[n, n]$ | `Cycles` |
| `x` | The lune of order 1 | 0 and 1 by the antipodal map | $\{V_0, V_1\}$, order 1 | $[1, 1]$ | `Cycles` |
| `*` | The lune of order 1 | 0 and 1 mirrors | The corners $\{V_0\}$ and $\{V_1\}$, order 1 | $[1, 1]$ | `PerVertex` |
| `1` | None | None | None | None | `PerVertex` |

The kind of a pair is `Rotation` for a rotation or a half-turn, and `RotaryReflection` for a rotary reflection, which includes the antipodal map. The two mirror sides of `n*` lie on one great circle only up to rounding, while the two sides of `*` and of `x` are one wall bit for bit. The flat vertex $W_2$ of `n*` splits the equator at a point that the group does not fix, so its position is a choice of this design, which `verify()` does not check and the renderer never reads. The construction runs these steps:

1. Return the error of DOM-18, if one applies, and compute the area of the signature as step 1 of Section 6.1 does.
2. Build the base of the table. For `1`, build nothing.
3. For a kite, turn sides 0 and 1, or for `n*` sides 2 and 3, into mirrors with the pairing of DOM-59. Everything else, including the walls of the mirrors, is that of the double, bit for bit. The corners have the copies 1 and, with $c_0$ and $c_2$ the orders of corners 0 and 2 of the double, the orders $[c_0/2, 1, c_2, 1]$, or for `n*` $[c_0, 1, 1, 1]$.
4. For `nx` and `x`, keep the vertices, the normals, the covectors, and the centre of the lune bit for bit, and give side $i$ the pairing of DOM-59, the partner $1 - i$, the kind `RotaryReflection`, and the orientation `Reversing`.
5. For `*`, keep the lune of order 1 with its mirror sides.
6. For `1`, build a domain with the geometry `Spherical`, no side, no vertex, no corner, the centre `spherical::ORIGIN`, and the area of the signature, $4\pi$.
7. Give the domain the closure of the table.
8. Return `Numerical` if a call of `escher-geometry` returned an error, if any stored number is not finite, or if the side value at the centre is not strictly negative for every side.
9. Return `Numerical` unless the guard of DOM-60 passes, for every domain other than that of `*`.

DOM-59. `build_with` MUST build each pairing of a spherical group domain in this way, because the kept entries keep the accuracy that Sections 9.5 and 9.6 measure for the bases, an exact product adds no rounding, and the exact pairings of `x` and `*` make the byte equalities of `escher-render` exact:

- Mirror: `spherical::reflection` of the normal that the side stores, so that the reflection term of check 3 is exactly 0.
- Kept pairing of a kite: the compensated product of DOM-25, bit for bit that of the double.
- Rotary reflection of `nx` and `x`: $P_i = H R_i$, with $H = \operatorname{diag}(-1, -1, 1)$ and $R_i$ the reflection that the lune stores for side $i$, computed by negating rows 0 and 1 of $R_i$. For `x` this gives $-I$, the antipodal map, exactly.
- `*`: the pairing of each side is $\operatorname{diag}(1, 1, -1)$ exactly.

DOM-60. `build_with` MUST return `Numerical` for the domains of `3*2`, `2*n`, `n*`, `nx`, `x`, and `1` unless `verify().passed()` holds for the built domain, because `escher render` folds into a domain without calling `verify()`, the constructions rest on `UNV-34` of the plan, and a wrong domain would otherwise reach the renderer. The domain of `*` is a lune with mirror sides, so it stays unguarded like every lune of `*nn`. It is `DEC-60` of the architecture. No order in range is known to fail it.

The unsplit equator side of SymmHub's `2*n` is its own partner, which DOM-26 forbids, so this design uses the kite of `(2n)22`. `n*` keeps four sides, because a triangle with one mirror side cannot be measured by the law of cosines at $n = 2$, where that side has the length $\pi$. `*` and `x` have two sides, because every check and the renderer assume as many vertices as sides (`DEC-62` of the architecture).

### 6.17. Theorems That Make the Spherical Group Domains Fundamental Domains

The theorems of the second, third, and fifth rows of the table of Section 6.9 apply, and `verify()` checks their hypotheses on every build. The hypotheses hold vacuously for the domain with no side. These statements bear on the spherical group domains in particular:

| Statement | Source | Status |
| --- | --- | --- |
| The 14 spherical families and their orders $2/\chi$ | Table III of [CH] and [TH] 13.3.6, and Table 4.1 of [CBG] (Section 9.6 of the domain reference) | Sourced |
| The coincidences `2*1 = 2*` and `*11 = 1* = *` of the infinite series | The Appendix of [CH], pp. 256 to 257 (Section 9.6.2 of the domain reference) | Sourced |
| The presentation of `n*`, $1 = \alpha^N = P^2$ and $\alpha P = P \alpha$ | [CBG] p. 130 (Section 9.6.2 of the domain reference) | Sourced. A picture of the domain only, [CBG] p. 56 |
| The orbifold of `2*n` and `3*2` as a disk with one cone point in the interior and one kaleidoscopic point on the boundary | [CBG] pp. 129 and 187 (Section 9.6.2 of the domain reference) | Sourced as an orbifold, with no formula of the presentation and no polygon |
| The orbifold of `*` is a hemisphere | [CH] p. 248 (Section 9.6.2 of the domain reference) | Sourced as an orbifold. The two sides are a choice of this design |
| The domains with their pairings and vertex cycles, the pairings $H R_i$, the walk of DOM-55 on a lune with reversing pairings, the groups that the pairings generate, and their census. No source read covers the orbifold `nx` | None (Sections 4.7 and 9.6.2 and items 19 and 20 of Section 13.3 of the domain reference) | `UNV-34` |
| Every orientation-reversing isometry of the sphere is a rotary reflection | [RAT] Theorem 5.4.2 in matrix form, which names no rotary reflection (Section 11.1 of the geometry reference) | Item 33 of Section 15.1 of the geometry reference |

## 7. Measurements

The crate measures each quantity from the stored vertices, so that `verify()` and `escher-cli` see the same numbers. `side_lengths()` returns `distance(V_{j-1}, V_j)` of the geometry for each side $j$. The angles and the area depend on the domain, and each arccosine argument is clamped to $[-1, 1]$:

| Domain | Angle at a vertex | Area |
| --- | --- | --- |
| Hyperbolic triangle | The first law of cosines, $\arccos\big((\cosh a \cosh b - \cosh c) / (\sinh a \sinh b)\big)$, with $c$ the length opposite the vertex ([BEA] Section 7.12, p. 148, and [RAT] Theorem 3.5.3, p. 86, Section 10.2 of the geometry reference) | $\pi - \sum_j \theta_j$ (Section 10.1 of the geometry reference) |
| Spherical triangle | $\arccos\big((\cos c - \cos a \cos b) / (\sin a \sin b)\big)$ ([RAT], Theorem 2.5.3, p. 50, Section 11.3 of the geometry reference) | $\sum_j \theta_j - \pi$ ([RAT], Theorem 2.5.5, p. 51) |
| Four vertices, hyperbolic or spherical | DOM-29 | DOM-29 |
| Five or more vertices, hyperbolic | DOM-46 | $(m - 2)\pi - \sum_j \theta_j$ (Theorem 7.15.1 of [BEA], p. 153, Section 10.1 of the geometry reference) |
| Two vertices, spherical | DOM-20, one angle $\theta_0$ for both vertices | $2\theta_0$ ([RAT], p. 51) |
| Any Euclidean domain | The arccosine of the dot product of $V_{j+1} - V_j$ and $V_{j-1} - V_j$ divided by the product of their lengths (equation (1.3.3) of [RAT], Section 12 of the geometry reference) | $\frac{1}{2} \left\lvert \sum_j (x_j y_{j+1} - x_{j+1} y_j) \right\rvert$, with no source (item 25 of Section 15.1 of the geometry reference) |
| The whole sphere | None | $4\pi$, as `4.0 * PI` |

A domain with a number of vertices that no row covers, which only private access builds, gives NaN.

DOM-29. For a hyperbolic or spherical domain with four vertices, `corner_angles()` MUST split it along the diagonal from vertex 0 to vertex 2, which for a kite lies on the doubled wall, into the triangles $(W_0, W_1, W_2)$ and $(W_0, W_2, W_3)$, measure the angles of each triangle by the first law of cosines of its geometry, and return the angle of $W_1$ and of $W_3$ from its one triangle and the angle of $W_0$ and of $W_2$ as the sum of its two angles, and `area()` MUST return the sum of the areas of the two triangles, because DOM-6 forbids angles from normals for a domain whose vertices determine its sides, and the sourced laws measure triangles only.

DOM-46. For a hyperbolic domain with five or more vertices, `corner_angles()` MUST measure the angle at vertex $j$ in its corner frame, as $\theta_j = \operatorname{atan2}(\lvert a_1 b_2 - a_2 b_1 \rvert, a_1 b_1 + a_2 b_2)$ for the first two coordinates $a$ of $T V_{j+1}$ and $b$ of $T V_{j-1}$, with $T =$ `hyperbolic::inverse(hyperbolic::translation(V_j))`, at every vertex, including a vertex with the copies 2 of a double, and `area()` MUST return $(m - 2)\pi - \sum_j \theta_j$, because the corner frame stays well conditioned at a flat vertex, where the law of cosines in the triangle of the two neighbours gives a residual above the tolerance of check 5.

DOM-20. `corner_angles()` MUST measure the angle of a domain with two vertices from the normals $u_0$ and $u_1$ of its two sides: for a lune, which includes the domains of `nx`, `x`, and `*`, as $\arccos(-u_0 \cdot u_1)$, and for the double of a lune as $\operatorname{atan2}(\lvert u_0 \times u_1 \rvert, -u_0 \cdot u_1)$. It MUST NOT use a relation between normals and angles for any other domain. The two antipodal vertices determine neither side, so DOM-6 cannot apply. The double uses `atan2`, because its angle is $\pi$ for `22`, where the arccosine magnifies an error in the last place of the normals to above the tolerance of checks 5 and 6. The lune keeps the arccosine, so that its values stay bit for bit (DOM-30). The code chooses the form by the kind of side 0, `atan2` for `Rotation`.

The relation between the normals and the angle has no source (item 28 of Section 15.1 of the geometry reference). Check 4 and the certificates of DOM-22 test the same angle without it.

## 8. Verification

### 8.1. Report Types

`verify()` returns a `Verification` that holds one `Check` for each of the six checks. It has one accessor for each check and no enum of checks, so a caller needs no wildcard arm. A check passes when its residual (Section 2.1) is at most its tolerance, so an infinite residual fails.

DOM-7. `verify()` MUST compute every check of Section 8.2 on every call and MUST report each one separately, because `escher info --check` prints the result of each check, and a verification that stops at the first failure hides whether the other conditions hold.

DOM-8. `verify()` MUST be pure, MUST NOT panic for any domain, and MUST NOT renormalize any stored value, because it runs on domains that tests corrupt on purpose, and a renormalized value would hide the defect that the check exists to find.

### 8.2. Checks

Every check runs on the stored values in the final position, unless it names another frame. Checks 2 to 6 each first require at least one side, as many vertices and corners as sides, and every vertex to have finite coordinates and a positive last coordinate, and their residual is infinity when any of these fails. DOM-21 and DOM-62 state the exceptions for the sphere. "Relative" means divided by the last coordinate of the target point, and for a spherical domain nothing is divided. `side`, `reflection`, and `isometry_defect` are those of the module of the geometry:

1. **Isometries.** The largest `isometry_defect(pairing)` over the sides. Condition: Theorem 10.1 of [CFKP], or [RAT], Theorem 1.3.5 or 2.1.3 (Sections 6.1, 11.1, and 12 of the geometry reference).
2. **Pairings.** Infinity unless every structural condition holds, and otherwise the largest of the numeric parts. Conditions: items 1 and 2 of Section 4.8 of the domain reference, Condition 3.2 (a) to (d) of [EPSTEIN-PETRONIO1994] (Section 4.9), and the hypothesis of Theorem 12 of [SOLOMYAK2020] that no side is paired with itself.
   - Structural: `partner(partner(i)) == i` for every side.
   - Structural: with $c$ the stored centre, `side(covector_i, c)` is negative for every side $i$, and `side(covector_partner(i), P_i c)` is positive.
   - Structural: the terms of DOM-27.
   - Numeric: the largest absolute entry of $P_i P_{\text{partner}(i)} - I$.
   - Numeric, endpoint term: with $p$ the partner of side $i$, the largest relative coordinate error of $P_i V_{i-1} - V_p$ and $P_i V_i - V_{p-1}$ for the kinds `Rotation` and `Translation`, and of $P_i V_{i-1} - V_{p-1}$ and $P_i V_i - V_p$ for the kinds `Mirror`, `GlideReflection`, and `RotaryReflection`.
   - Numeric, wall term, for a side that is not a mirror: the largest absolute coordinate of $P_i^{T} c_p + c_i$, for the covectors $c_i$ and $c_p$. The endpoint terms alone also pass a pairing that maps the two endpoints but not the wall, such as the half-turn about the axis through the two vertices of the double of a lune.
3. **Walls.** The largest of these values over the sides. Condition: a wall is a unit normal stored with its covector (Sections 2.1 and 5.2 of the architecture), it contains the points of its side, the pairing of a mirror is the reflection in it, and the polygon is convex (Definition 2.1 of [EPSTEIN-PETRONIO1994], and `UNV-31` for a double).
   - The relative absolute value of `side(covector_j, E)` for $E = V_{j-1}$ and $E = V_j$.
   - For a side of the kind `Mirror`, the largest absolute entry of the pairing minus the reflection of its stored wall.
   - The largest absolute coordinate of the difference between the stored covector and the covector of the stored normal. For a Euclidean domain it is that of `normal_j - (c_1, c_2, 0)`, and also $\lvert c_1^2 + c_2^2 - 1 \rvert$. For a spherical domain it is that of `covector_j - normal_j`, and also $\lvert \text{normal}_j \cdot \text{normal}_j - 1 \rvert$.
   - The convexity term: the largest of 0 and the relative `side(covector_j, V_k)`, over every vertex $V_k$ of the domain.
   - For a spherical domain, $\lvert V \cdot V - 1 \rvert$ for each vertex, and for a domain with two vertices the largest absolute coordinate of $V_0 + V_1$, because both sides of a lune have the side value 0 at every point of the second axis.
4. **Relators.** For a domain with a side that is not a mirror, the walk of DOM-55. For a domain whose sides are all mirrors, let $C = P_j P_{j+1}$ for each corner $j$. For a hyperbolic domain, take $C$ in the corner frame as $F^{-1} P_j P_{j+1} F$ with $F =$ `hyperbolic::translation(V_j)`. Compute $C^{n_j}$ by $n_j - 1$ successive multiplications. The residual is the largest absolute entry of $C^{n_j} - I$ divided by $n_j$, over the corners. Condition: item 4 of Section 4.8 of the domain reference, the presentation of Section 4.4 of [MASKIT2001], and the local group of a corner reflector of [TH], Proposition 13.3.1(iii), p. 308 (Section 9.4 of the notation reference).
5. **Angles.** The largest $\lvert \theta_k - c_k \pi/n_k \rvert$, with $\theta_k$ of Section 7, $n_k$ the stored order, and $c_k$ the copies, or the cycle rule of DOM-56. The residual is infinity when the angle sum of a triangle, or of either triangle of a four-vertex domain, is not below $\pi$ in the hyperbolic plane or not above $\pi$ on the sphere, or when $\sum_k \theta_k$ of five or more hyperbolic vertices is not below $(m - 2)\pi$. Condition: items 3 and 4 of Section 4.8 of the domain reference, Section 10.1 of the geometry reference, [RAT], Theorem 2.5.1, p. 50, and Theorem 7.16.2 of [BEA].
6. **Area.** The absolute difference between `area()` and the stored area of the signature, and for a Euclidean domain $\lvert (m - 2)\pi - \sum_k \theta_k \rvert$. Condition: the area $2\pi\lvert\chi\rvert$ of an orbifold ([TH] 13.3.5, p. 312, Section 7.3 of the notation reference).

Check 6 is a consistency check, not an independent test of the geometry. It guards against a disagreement between this crate and `escher-signature`, and for five or more vertices it is the sum of the angle errors, so it can bind the guard. Item 4 of Section 15.3 asks the owner whether to keep it.

Check 4 uses the corner frame, because the powers of the pairings in the domain frame lose too much accuracy near the order 1000. It also passes for an angle of $k\pi/n_j$, which check 5 excludes. Check 5 uses only the vertices, and checks 2, 3, and 4 tie the walls and the pairings to them. At a flat vertex of a Euclidean domain its arccosine is ill-conditioned, so a small tilt of a wall can pass check 5, and checks 2 and 3 carry that case.

DOM-21. For a spherical domain, the precondition of checks 2 to 6 MUST require each vertex to be finite and not the zero vector, and MUST NOT require a positive last coordinate, because both vertices of a lune lie on the plane $x_3 = 0$, and the precondition of the other geometries would give every lune an infinite residual.

DOM-27. Check 2 MUST fail structurally unless the kind, the partner, the orientation, the pairing, and the geometry of every side agree by this table, and the sign of the determinant of the pairing is positive for `Preserving` and negative for `Reversing`, because the renderer reads the partner, the orientation, and the pairing of a side and never its kind, so a contradicted kind would go undetected and `escher info` would print a false one:

| Kind | Partner | Orientation | Geometry | Translation test |
| --- | --- | --- | --- | --- |
| `Mirror` | Itself | `Reversing` | Any | Fails |
| `Rotation` | Another side | `Preserving` | Any | Fails |
| `Translation` | Another side | `Preserving` | Any | Holds |
| `GlideReflection` | Another side | `Reversing` | Not spherical | Fails |
| `RotaryReflection` | Another side | `Reversing` | Spherical | Fails |

The translation test holds when the domain is Euclidean and each entry of the upper-left 2 by 2 block of the pairing is within $10^{-9}$ of the identity, or when the domain is hyperbolic and the determinant of the pairing is positive and its trace is above 3. It never holds for a spherical domain. A hyperbolic isometry that preserves orientation has the trace $1 + 2\cosh \ell$ when it is a translation by the length $\ell$, and a trace in $[-1, 3)$ when it is a rotation, which Section 14 records as unverified. The trace alone would admit a long glide reflection.

DOM-61. Check 2 MUST treat a side of the kind `RotaryReflection` as it treats a side of the kind `GlideReflection`, except for the plane rule of the table of DOM-27, because a rotary reflection of the lune of `nx` also maps its side onto its partner with the endpoints in the same order, and only the plane rule keeps a false label on `x` from passing. The plane rule is `DEC-57` of the architecture.

DOM-28. Check 4 of a domain with a side that is not a mirror MUST walk the vertex cycles by the state walk of DOM-55 and evaluate the relator of each cycle, and check 4 of a domain whose sides are all mirrors MUST evaluate the corner relators, because the corner relator $(P_j P_{j+1})^{n_j}$ holds between two mirrors, while a cycle that meets a paired side has the relator of its walk.

DOM-55. The walk of the vertex cycles MUST run over the states $(v, d)$ of a vertex $v$ and a direction $d$ of $+$ or $-$, by the steps and the table below, with the structural limit of $2m$ steps for each cycle and the structural conditions below, because one walk then covers every domain with a paired side, and the relators of the presentation and the check describe the same cycles. From the state $(v, +)$ the next side is $s = (v + 1) \bmod m$, and from $(v, -)$ it is $s = v$. The walk applies $g \leftarrow P_s g$, and with $p$ the partner of $s$ it moves to the state of this table, with indexes modulo $m$:

| $P_s$ | From $(v, +)$ | From $(v, -)$ |
| --- | --- | --- |
| Orientation `Preserving` | $(p, +)$ | $(p - 1, -)$ |
| Orientation `Reversing`, which includes a mirror with $p = s$ | $(p - 1, -)$ | $(p, +)$ |

The walk starts at $(v, +)$ for $v = 0, 1, \dots, m - 1$ in order, skips a start state that an earlier cycle visited, and repeats the step until the state is the start state again. It marks each visited state and its flip $(v, -d)$ as visited, because the reversed walk of a cycle gives the inverse relator. The residual is the largest numeric part over the cycles, or infinity when a structural condition fails:

- Structural: every vertex of the cycle stores the same order, the cycle order $m_c$. Every domain without the closure `Cycles` also requires the copies of the distinct vertices of the cycle to sum to 2, which catches wrong copies of a double.
- Numeric: the largest relative coordinate of $g V_{\text{start}} - V_{\text{start}}$ (Condition 3.10 of [EPSTEIN-PETRONIO1994]).
- Numeric: the largest absolute entry of $C^{m_c} - I$ divided by $m_c$, with $C^{m_c}$ by $m_c - 1$ successive multiplications, where $C = F^{-1} g F$ in the corner frame of $V_{\text{start}}$ for a hyperbolic domain, and otherwise $C = g$.

For a domain whose pairings all preserve orientation, the walk is that of Definition 11 of [SOLOMYAK2020]. With a reversing pairing it follows the cycle of Conditions 3.7, 3.10, and 3.13 and Lemma 3.12 of [EPSTEIN-PETRONIO1994] (Section 4.9 of the domain reference). The table of directions and the limit of $2m$ steps are this design's reading of those conditions (Section 14).

DOM-56. Check 5 of a domain with the closure `Cycles` or `DoubleByCycles` MUST use the cycle rule: its residual is the largest, over the cycles of DOM-55, of the absolute difference between the angle sum over the states of the cycle and $2\pi / m_c$, where a state $(v, d)$ adds the angle $\theta_v$ of its vertex. The residual is infinity when the walk fails structurally. Check 5 of every other domain MUST be per vertex, with the copies. The reasons are that the angle at a vertex of a sheared `2222`, of `o`, or of a chain is not a fixed fraction of $\pi$ by its order, while the angle sum of each cycle is $2\pi / m_c$ by Lemma 3.12 and Condition 3.13 of [EPSTEIN-PETRONIO1994], and that the other domains keep their residuals bit for bit. A chain counts each vertex that it visits in both directions twice, so the chain $\{V_0, V_1\}$ of `**` has the angle sum $4 \cdot \pi/2 = 2\pi$. A spherical kite keeps the condition of check 5 on its two triangles. At `skew` 0 the two rules give the same residuals for `2222`, and a unit test MUST confirm that equality, because DOM-53 keeps that domain bit for bit.

DOM-62. `verify()` MUST give a spherical domain with no side, no vertex, and no corner the residual 0 in checks 2 to 5, whose conditions hold vacuously, and MUST compute check 6 as for every spherical domain, while a hyperbolic or Euclidean domain with no side MUST keep the infinite residuals of checks 2 to 6. `side_presentation()` MUST give the spherical one the presentation with no generator and no relator. The reason is that the whole sphere of `1` is the one domain without a side that `build_with` returns (`DEC-58` of the architecture), while a domain of another geometry without a side can come only from a defect.

DOM-49. Check 4 of a hyperbolic domain with five or more vertices MUST be evaluated in the double-double arithmetic of Section 6.10, from the stored `f64` values: the products of the pairings, the fixed-point term $g V - V$, the corner frame as the translation in closed form of step 8 of Section 6.10 of the normalized vertex, with the inverse that negates the entries that mix the time coordinate with a space coordinate, and the power by $m_c - 1$ successive multiplications. Each entry of a residual MUST be rounded to `f64` once, before the division by the order. Check 4 of every other domain MUST stay in `f64` arithmetic. The reason is that the product of two pairings with large entries, for walls far from the centre, cancels to a rotation with small entries, and the corner frame and the power amplify the rounding of that product, so in `f64` the check fails correct doubles with ordinary orders. The other domains keep their residuals bit for bit (DOM-30).

### 8.4. Tolerances

DOM-9. Checks 1, 2, 3, 5, and 6 MUST use the tolerance $10^{-9}$ and check 4 the tolerance $2 \times 10^{-6}$, for every geometry and every class of domain, because `escher info --check` prints the tolerance with a failed check, and the margins under these tolerances are what make a pass meaningful at every supported order.

The margin of a check is its tolerance divided by its largest residual over an input set. The tolerance of check 4 was sized for triples near the order 1000, where $10^{-6}$ left a margin below 8 and $10^{-5}$ would not separate an order from the next (item 2 of Section 15.3). One tolerance for the other five checks keeps the output uniform. The tolerances separate an order from its neighbour at the limit of DOM-3, so a change MUST NOT raise a tolerance to restore a margin. When a later measurement finds a margin below 8, the change depends on the class. For a polygon, it narrows the claim of this section. For one of the ten domains, it narrows the range of `aspect` or `skew` or changes the construction. For a spherical group domain, it narrows the limits of Section 4 or changes the construction.

This design claims a margin of at least 8 for every check, as TEST-13 of the coding standard requires, for these domains:

- Every supported hyperbolic triangle. A sweep outside the repository over every supported triple supports the claim, and the tests hold its worst triples.
- The ten domains on the grid of Section 9.8 and at the random settings of the tests.
- The spherical group domains over the whole range of Section 4. The domains of `*`, `x`, and `1` have the residual 0.
- The polygons at the default shape with four to eight corners and orders up to 12, and with four to six corners and a corner of order 100.
- The doubles of polygons with four to eight orders from 2 to 12.

The same tolerances hold unchanged for the hyperbolic kites, the Euclidean and spherical reflection domains, and the doubles of those domains. The tests assert that each passes every check over their sets, and print its margins without asserting them. The test sets do not hold every polygon of the fourth claim. The design claims no margin for a polygon with seven or eight corners and a corner of order 100, for a double of a polygon with an order above 12, or for a setting other than the default. Such a domain either passes every check or gives `Numerical` (DOM-44).

The guard refuses a double through the storage of its pairings in `f64`, and not through the arithmetic of check 4: the rounding error of a pairing with large entries is large against the small rotation to which a cycle cancels. Every known refusal of a double at the default shape has an order above the limit of DOM-3. The owner decided to keep the refusal path without a test that reaches it (`DEC-69` of the architecture).

DOM-30. The stored values of a reflection domain and the residuals of its checks MUST NOT depend on the code that builds and checks the doubles, the polygons, the wallpaper domains, and the spherical group domains, because the golden images of `escher-render` compare reflection domains byte for byte, and the generating domain of each double must equal the reflection domain of its starred signature bit for bit.

## 9. Numerical Robustness

### 9.1. Renormalization

DOM-10. The construction MUST NOT renormalize the vertices after step 6 of Section 6.1, after step 4 of Section 6.5, in step 2 of Section 6.8, or after step 9 of Section 6.10, because a renormalized vertex lies on the hyperboloid but far from the true corner.

A vertex therefore leaves the hyperboloid by a small amount, which is largest near the order limit. The wall through two vertices depends only on the plane that they span, so the normals are not affected.

### 9.3. Accuracy over the Supported Range

DOM-11. The values that `build_with` returns MUST lie within the bounds of the table of their class in Sections 9.3 to 9.9 of the values of the exact polygon in the final position, because the renderer and `escher info` use them without a check.

The tests assert each bound against the reference arithmetic of Section 12.2, with a margin of at least 8 (TEST-13 of the coding standard), on the set that each section names, except where a row names another comparison. Lengths and areas are at curvature $-1$, and angles are in radians. This table holds for the hyperbolic triangles:

| Quantity | Measure | Orders up to 12 | $(100, 3, 2)$ | Every supported triple |
| --- | --- | --- | --- | --- |
| Vertex | Largest coordinate error divided by the largest coordinate | $10^{-13}$ | $10^{-14}$ | $10^{-8}$ |
| Normal | Largest coordinate error | $10^{-13}$ | $4 \times 10^{-15}$ | $10^{-8}$ |
| Side length | Absolute error | $10^{-13}$ | $2 \times 10^{-14}$ | $10^{-8}$ |
| Centre | Largest coordinate distance from `hyperbolic::ORIGIN` | $10^{-13}$ | $10^{-14}$ | $10^{-9}$ |
| Corner angle | Absolute error | $10^{-9}$ | $2 \times 10^{-14}$ | $10^{-9}$ |
| Area | Absolute error | $10^{-9}$ | $10^{-14}$ | $10^{-9}$ |

No measurement covers the vertices, normals, and side lengths of every supported triple. The last column rests on the set of triples of the tests, which is every hyperbolic triple with orders up to 12 and 25 named triples with a larger order, and on a reference sweep of a sample outside the repository. The centre and check 1 rest only on end-to-end measurements, because the tests of the geometry design do not measure `normalize_point` on the sums of these vertices or `isometry_defect` on the pairings (its Section 8.4).

### 9.4. Accuracy of the Euclidean Domains

The set is the three triangles, and the rectangle at `aspect` 1, 1.618, 4, 0.125, and 8 and at 64 values spaced logarithmically from 0.125 to 8:

| Quantity | Measure | Bound |
| --- | --- | --- |
| Vertex | Largest coordinate error | $2 \times 10^{-15}$ |
| Covector | Largest coordinate error | $2 \times 10^{-15}$ |
| Pairing | Largest entry error | $4 \times 10^{-15}$ |
| Side length | Absolute error | $4 \times 10^{-15}$ |
| Corner angle | Absolute error | $2 \times 10^{-15}$ |
| Area | Absolute error, against the area of the reference polygon | $2 \times 10^{-15}$ |
| Centre | Largest coordinate distance from `euclidean::ORIGIN` | $10^{-15}$ |
| Aspect of the rectangle | Relative error of the length of side 0 divided by that of side 1, against `aspect` | $4 \times 10^{-15}$ |
| SymmHub lines | Largest coordinate error of each wall of a triangle against its line of SymmHub, up to sign | $2 \times 10^{-15}$ |

At `aspect` 1 and 4, every operation of the construction of the rectangle is exact in IEEE 754 arithmetic.

### 9.5. Accuracy of the Spherical Domains

The set is `*332`, `*432`, `*532`, `*222`, and `*n22` and `*nn` for $n$ = 2, 3, 5, 12, 99, and 100. The vertices and the centre of a lune are exact:

| Quantity | Measure | Bound |
| --- | --- | --- |
| Vertex | Largest coordinate error | $4 \times 10^{-14}$ |
| Normal | Largest coordinate error | $2 \times 10^{-14}$ |
| Side length | Absolute error | $4 \times 10^{-14}$ |
| Centre | Largest coordinate error against the reference centre | $2 \times 10^{-15}$ |
| Corner angle | Absolute error against $\pi/n_j$ | $2 \times 10^{-14}$ |
| Area | Absolute error against $2\pi\chi$ | $4 \times 10^{-14}$ |

### 9.6. Accuracy of the Rotation Domains

The values that a double takes from its generating domain have the accuracy of Sections 9.3 to 9.5. The set is the doubles of the sets of those sections. This table bounds what the doubling adds. The pairing row compares with the product of the two `f64` reflections that the domain stores, because DOM-25 computes that product:

| Quantity | Measure | Hyperbolic kites | Euclidean doubles | Spherical doubles |
| --- | --- | --- | --- | --- |
| Image vertex | Largest coordinate error, relative to the largest coordinate for a hyperbolic domain | $2 \times 10^{-11}$ | $10^{-14}$ | $4 \times 10^{-14}$ |
| Image normal or covector | Largest coordinate error of the normal of a hyperbolic or spherical double, and of the covector of a Euclidean double | $4 \times 10^{-11}$ | $10^{-14}$ | $2 \times 10^{-14}$ |
| Pairing | Largest entry error against the product, in the reference arithmetic, of the two stored reflections | $2 \times 10^{-14}$ | $10^{-15}$ | $10^{-15}$ |
| Isometry defect of a pairing | The value of the isometry check of the geometry | $2 \times 10^{-12}$ | $4 \times 10^{-15}$ | $2 \times 10^{-14}$ |
| Side length | Absolute error | $10^{-11}$ | $10^{-14}$ | $4 \times 10^{-14}$ |
| Corner angle | Absolute error against the copies times $\pi$ divided by the order | $10^{-12}$ | $4 \times 10^{-15}$ | $10^{-13}$ |
| Flat vertex | Absolute error of the angle against $\pi$ | Not applicable | $10^{-15}$ | $10^{-13}$ |
| Area | Absolute error against the area of the signature, or for a Euclidean double against the area of the reference polygon | $10^{-12}$ | $2 \times 10^{-15}$ | $4 \times 10^{-14}$ |

### 9.7. Accuracy of the Polygons and Their Doubles

The tests measure the first column on the named polygons of `tests/domain/shared.rs`, with orders up to 100, at the default shape, at each parameter alone at 0.5, 1, 2, 3, and 3.5, and at 32 random settings, without the settings that the guard refuses. The named polygons with orders up to 12 have the second column, because polygons with a corner of order 100 set the bounds of the first. The third column holds for the doubles of the named polygons:

| Quantity | Measure | Polygons at every setting | Polygons with orders up to 12 at the default shape | Doubles of polygons |
| --- | --- | --- | --- | --- |
| Vertex | Largest coordinate error, relative to the largest coordinate | $10^{-12}$ | $10^{-13}$ | $4 \times 10^{-13}$ |
| Normal | Largest coordinate error | $2 \times 10^{-9}$ | $4 \times 10^{-13}$ | $10^{-11}$ |
| Side length | Absolute error | $10^{-11}$ | $4 \times 10^{-13}$ | $10^{-11}$ |
| Closing side | Absolute error of the distance from vertex $n - 1$ to vertex 0 against the length of side 0 of step 6 of Section 6.10, in the reference | $4 \times 10^{-12}$ | Not applicable | Not applicable |
| Centre | Largest coordinate distance from `hyperbolic::ORIGIN` | $10^{-15}$ | $10^{-15}$ | $10^{-15}$ |
| Corner angle | Absolute error against the copies times $\pi$ divided by the order | $2 \times 10^{-11}$ | $10^{-13}$ | $4 \times 10^{-12}$ |
| Flat vertex | Absolute error of the angle against $\pi$ | Not applicable | Not applicable | $10^{-13}$ |
| Area | Absolute error against the area of the signature | $2 \times 10^{-11}$ | $10^{-13}$ | $10^{-11}$ |

The double-double walk does not limit this accuracy. The margins of checks 1 and 2 at extreme shapes come from storing a polygon with vertices far from the centre in `f64`.

### 9.8. Accuracy of the Wallpaper Domains

The set is the grid of `aspect` in $\{0.125, 0.3, 1, 1.618, 4, 8\}$, by `skew` in $\{-0.5, -0.3, 0, 0.25, 0.5\}$ for `o` and `2222`, with each kite once. `2222` and the kites have columns of their own, because their larger errors would hide a loss of accuracy on the other domains:

| Quantity | Measure | `o`, `**`, `xx`, `*x`, `22*`, `22x`, and `2*22` | `2222` at every value of `skew` | `4*2` and `3*3` |
| --- | --- | --- | --- | --- |
| Vertex | Largest coordinate error | $4 \times 10^{-15}$ | $10^{-14}$ | $10^{-15}$ |
| Covector | Largest coordinate error | $2 \times 10^{-15}$ | $10^{-14}$ | $4 \times 10^{-15}$ |
| Pairing | Largest entry error | $4 \times 10^{-15}$ | $10^{-14}$ | $10^{-14}$ |
| Side length | Absolute error | $4 \times 10^{-15}$ | $10^{-14}$ | $10^{-15}$ |
| Angle sum of a cycle | Absolute error against $2\pi/m_c$ | $10^{-14}$ | $10^{-14}$ | $2 \times 10^{-15}$ |
| Area | Absolute error against 1, against 2 for `2222`, or against the area of the reference kite | $10^{-15}$ | $10^{-15}$ | $10^{-15}$ |
| Shear vertex | Largest coordinate error of a sheared domain | $2 \times 10^{-15}$, `o` only | $4 \times 10^{-15}$ | Not applicable |
| Shear area | Absolute error of a sheared domain | $10^{-15}$, `o` only | $10^{-15}$ | Not applicable |

On this grid, `corner_angles()` gives exactly `core::f64::consts::PI` at every flat vertex of `22*`, `2*22`, and `2222`.

### 9.9. Accuracy of the Spherical Group Domains

The kites are `3*2`, `n*`, and `2*n`, and the lune groups are `x`, `*`, `1`, and `nx`. The set takes $n$ from 2 to 12 and at 100, or at 50 for `2*n`. Over `nx`, the largest entry of $P_0 P_1 - I$ is at most $4 \times 10^{-15}$:

| Quantity | Measure | Kites | Lune groups |
| --- | --- | --- | --- |
| Vertex | Largest coordinate error | $4 \times 10^{-14}$ | Exact |
| Normal | Largest coordinate error | $2 \times 10^{-14}$ | $10^{-15}$ |
| Pairing | Largest entry error | $4 \times 10^{-14}$ | $2 \times 10^{-15}$ |
| Side length | Absolute error | $4 \times 10^{-14}$ | $10^{-15}$ |
| Angle sum of a cycle | Absolute error against $2\pi/m_c$ | $2 \times 10^{-13}$ | $4 \times 10^{-14}$ |
| Flat vertex | Absolute error of the angle against $\pi$ | $10^{-13}$ | $10^{-15}$, for `x` and `*` |
| Area | Absolute error against the area of the signature | $2 \times 10^{-14}$ | $4 \times 10^{-14}$ |
| Centre | Equality with the centre of the built double, or with `spherical::ORIGIN` for the lune groups | Exact | Exact |

## 10. Errors

### 10.1. Structure

DOM-12. The crate MUST implement `Error` as ERR-1 of the coding standard requires, as an opaque struct that carries the operation that failed, with `kind()` returning a `Copy`, `#[non_exhaustive]` `ErrorKind`, because callers match on the kind, never on the text.

`Error` holds the operation as a `&'static str` and a private detail enum with one variant for each cause, from which `kind()` computes the kind. `Display` and `std::error::Error` are written by hand, because a derived `source()` can return only a field of `Error`. `source()` returns the `escher-geometry` error that caused a `Numerical` error, or the `escher-group` error that rejected a relator or a presentation, and `None` otherwise.

`Numerical` and `InvalidPairing` are errors and not panics, because a panic would stop `escher info`, although no supported signature is known to produce them other than through the guard of DOM-44.

### 10.2. Kinds and Text

DOM-13. `Display` for `Error` MUST be `cannot derive side presentation: ` for the kind `InvalidPairing` and `cannot build fundamental domain: ` for every other kind, followed by the text of this table, because `escher-cli` prints it and its snapshots fix it. `escher-cli` replaces the texts of `UnknownParameter` and `ParameterOutOfRange` with a diagnostic of its own (Section 6.8 of `docs/design/cli.md`). The numbers, the names, and the canonical string of the signature vary with the input:

| Kind | When | Text after the prefix |
| --- | --- | --- |
| `UnsupportedSignature` | The predicate of Section 4 fails | `the signature 4*3 is not supported` |
| `LimitExceeded` | DOM-38 | `the signature has 9 orders, more than 8` |
| `LimitExceeded` | DOM-3, with the largest order | `order 101 is larger than 100` |
| `LimitExceeded` | DOM-63 | `order 51 is larger than 50` |
| `UnknownParameter` | Step 3 of DOM-18 | `the signature *632 has no shape parameter with one of the given names` |
| `ParameterOutOfRange` | Step 4 of DOM-18 | `the parameter aspect is outside its range of 0.125 to 8` |
| `Numerical` | A degenerate step of a construction | `the construction is numerically degenerate` |
| `Numerical` | DOM-44, for a polygon | `the shape is too extreme to build accurately` |
| `Numerical` | DOM-44, for the double of a polygon | `the side pairings of the domain cannot be stored accurately enough` |
| `Numerical` | DOM-54 | `the wallpaper domain fails its verification` |
| `Numerical` | DOM-60 | `the spherical domain fails its verification` |
| `InvalidPairing` | Condition 1 of DOM-35 | `the domain has a different number of corners than of sides` |
| `InvalidPairing` | Condition 2 of DOM-35 | `the domain has more than 256 sides` |
| `InvalidPairing` | A walk that does not close | `the side pairings do not close a vertex cycle` |
| `InvalidPairing` | A cycle with unequal orders, or copies that do not sum to 2 | `a vertex cycle joins corners of different orders` |
| `InvalidPairing` | Condition 4 of DOM-35 | `the side relators do not form a presentation` |

The texts contain no name or value of a setting, because a caller's text may hold any character. The recovery from a refused polygon is a length nearer its default.

## 12. Testing

### 12.1. Tests

| Layer | Oracle | What it catches |
| --- | --- | --- |
| Reference arithmetic | The independent construction of Section 12.2, equations 24 and 29 of [HT] for the regular polygons, and SymmHub's lines for the Euclidean triangles | A wrong formula, a wrong placement, and a loss of accuracy |
| Checks and margins | The six checks on every set, with the margins that Section 8.4 claims | A construction that drifts toward its tolerance |
| Property tests | Random signatures and settings either build and pass `verify()`, or return the documented error | A panic or a failure on an input that no table names |
| Table and bit-for-bit tests | The tables of Sections 6.8, 6.13, and 6.16, and the equalities of DOM-25, DOM-30, DOM-53, and DOM-59 | A renumbering, a wrong pairing, and a change that moves the values of an existing class |
| Certificates of the groups | An enumeration of the group from the pairings, with the covering of sample points (DOM-22, DOM-31, DOM-57, and DOM-64) | A domain of the wrong group, which `verify()` and the enumeration of the presentation do not catch |
| Presentation tests | Coset enumeration against `group_order()` and the colouring counts of the Conway presentation, and DOM-36 | A dropped or wrong cycle relator. A dropped mirror relator changes no count, so only the relator text catches it |
| Defects | Domains corrupted through private access, each of which fails exactly the expected checks | A check that misses a defect, a path that panics, and a changed error text |

The fold of the certificates is a private copy of the rule of `escher-render` (Section 5.3 of `docs/design/render.md`), so a change of the fold tolerance there MUST change the copy, or the certificates test another rule.

DOM-14. A test MUST NOT take an expected value from Table 2 of [HT], because the table and equation 29 disagree for $\{7, 3\}$ (item 23 of Section 15.1 of the geometry reference), and a test built on the wrong one passes a wrong domain or fails a correct one.

DOM-22. The exhaustive certificates, one over the orders up to 12 and one at the order limit, MUST cover every lune of their sets and MUST stay while `UNV-29` is open, because these tests are the only evidence that the two reflections of a lune generate a group of order $2n$ whose copies of the lune cover the sphere.

DOM-31. The exhaustive certificates of DOM-22 MUST cover every spherical double of their sets, `332`, `432`, `532`, `n22`, and `nn`, and MUST stay while `UNV-22` or `UNV-30` is open, because they are the only evidence on the sphere for the group of a double.

DOM-36. The test "Relators evaluate" MUST cover every domain of its sets, hyperbolic, Euclidean, and spherical, reflection, rotation, and wallpaper, and the test "Long cycle word" MUST exist, and both MUST stay while `UNV-32` is open, because a reversed relator or the opposite convention presents a group of the same order, which no enumeration detects. On the built domains the reversed words give the same residuals, so only "Long cycle word", on a hexagon built through private access whose vertex cycle visits three sides, fixes the convention of DOM-32.

DOM-48. The tests of the polygons MUST include a test of the meaning of each length parameter, a comparison of the walk with SymmHub's welded layout, a comparison of the closing side with its sum of gaps, and identities that share no formula with Section 6.10: the angles $\pi/n_j$ and the area $-2\pi\chi$ measured from the reference vertices, and the tangency of the inscribed polygon, because the reference of Section 12.2 follows the steps of Section 6.10 and so shares their unverified formulas (`UNV-6`, `UNV-7`, and `UNV-27`).

DOM-57. The tests "Wallpaper certificate" and "Equal counts" MUST cover each of the ten domains and MUST stay while `UNV-11` of the plan is open, and the certificate MUST assert the point group and the glide reflections whose axes are not mirror lines, because the counts alone cannot show the group. They are equal for `o` and `xx`, for example.

DOM-64. The tests "Spherical certificate", "Spherical certificate at the limit", "Census defects", "Spherical side orders", and "Spherical counts" MUST cover every spherical group domain of their sets and MUST stay while `UNV-34` of the plan is open. The certificate MUST assert the order by the breadth-first closure, the exactly-once tiling of the sample, and the census of each group: the rotations, the reversing elements, the reflections, the presence of $-I$, and the axes by order and by whether they lie on a mirror plane. The census MUST NOT be left out, because neither `verify()` nor the order nor the presentation tells `n*` from `2*(n/2)`, `nx` from `*nn` and from `(2n)(2n)`, or `2*n` from `(2n)*`.

### 12.2. Reference Arithmetic

The test module `reference` rebuilds every domain in 256-bit arithmetic, on top of the test support crate `escher-reference` (Section 7.1 of the architecture), and compares as Section 10.2 of the geometry design states. It takes another path than the crate: it computes the standard position without the inverse functions, finds walls without cross products, reflects the values of a double componentwise, writes each pairing of the ten domains and of the spherical group domains from its definition, and measures the distance between two walls by a search. For a polygon it follows the steps of Section 6.10, which is why DOM-48 adds identities.

DOM-15. The reference module MUST share no code with `escher-domain`, `escher-geometry`, or `glam`, because a formula that the crate and its test share passes the test whether or not it is correct (Section 7 of the architecture).

## 13. Dependencies

DOM-17. The crate MUST declare only the dependencies of this section, each from one entry in the `[workspace.dependencies]` table of the root `Cargo.toml`, because each further dependency adds build time, licence obligations, and supply-chain risk, and a version declared twice can diverge (DEP-2 of the coding standard).

| Dependency | Kind | Why |
| --- | --- | --- |
| `escher-signature` | Normal, public | `Signature` and `Geometry` |
| `escher-geometry` | Normal | The linear model |
| `escher-group` | Normal, public | The type `Presentation`, and `enumerate` in the tests |
| `glam` | Normal, public | `DVec3` and `DMat3` (`DEC-4`) |
| `thiserror` | Normal | The `Display` of the private detail of the error |
| `proptest` | Dev | The property tests |
| `astro-float-num` | Dev | The reference arithmetic, for the reason of Section 11 of the geometry design |
| `escher-reference` | Dev | The shared core of the reference arithmetic, and the signature strategies of the property tests |

A breaking change of a public dependency is a breaking change of this crate (DEP-3 of the coding standard and Section 3.5 of the architecture).

## 14. Unverified Statements

PLAN-3 of the plan requires this list. Each row names an unverified statement of Section 7 of the plan that the code relies on, or a candidate statement of a reference without a label there, and what the code does about it. A source or a Lean proof closes each one unless the row says otherwise:

| Label | What the code relies on | Relied on in | What the code does |
| --- | --- | --- | --- |
| `UNV-1` | The termination of the fold, for the images of the centre in the certificate tests and on the spherical group domains | 12.1 | Asserts termination for those images only. `docs/design/render.md` owns the fold of the renderer |
| `UNV-2` | The termination of the fold with the rotation pairings of a spherical double, on the ten domains, and on the spherical group domains | 12.1 | Asserts it for the points of the certificate tests only. The wallpaper certificate finds images by enumeration and not by the fold. Section 5.3 of `docs/design/render.md` owns the fold (RND-45) |
| `UNV-6` | The gap function of step 5 of Section 6.10: its $\operatorname{arsinh}$ branch, the closing gap of each sheet, and the correspondence of its $\operatorname{arcosh}$ branch with the formulas of Section 9.3 of the domain reference | 6.10, 6.11 | The guard of DOM-44 verifies every returned polygon, and the tests of DOM-48 test the gaps numerically. [DEATON1993] does not close it. Formula Glossary 2.2 to 2.4 of [BUSER] or a Lean proof would |
| `UNV-7` | That the slices and corner pairs of Section 6.10 are the cuts and edge lengths of [TH] p. 316, and SymmHub's order of the cuts | 6.6, 6.10, 6.11 | The names and the order of the parameters follow SymmHub's cuts (DOM-45). A wrong reading changes what a parameter means and not the group. [DEATON1993] does not close the order of the cuts (Section 8.15 of the domain reference). A project convention for the order, and a source or a Lean proof for the meaning, would |
| `UNV-10` | Whether the one parameter of `*2222`, and the two of `2222`, include the scale | 6.5, 6.6 | Fixes the scale by the area 1, asserts no count of parameters, and leaves `deformation_dimension()` as the signature design states |
| `UNV-11` | That the group that the pairings of each of the ten domains generate has the signature of the domain | 6.13, 6.14 | The guard of DOM-54 verifies the hypotheses of Theorem 4.14 of [EPSTEIN-PETRONIO1994] on every build, and the tests of DOM-57 check the group numerically |
| `UNV-19` | The steps of the coset enumeration of `escher-group`, in the presentation tests only | 12.1 | Section 13 of the group design states how `escher-group` relies on it. A wrong relator would still fail the evaluation of the relators |
| `UNV-20` | The text `1` of the trivial signature, which `escher-signature` parses and this crate builds as the whole sphere | 4, 6.16 | The tests assert the domain and the presentation of the whole sphere, and not the reading of the text |
| `UNV-22` | That the group that the pairings of a double generate has the rotation signature (gap G10 of the domain reference) | 6.8, 6.9 | Check 6 compares the area with that of the rotation signature, and the exhaustive certificates enumerate exactly `group_order()` elements on the sphere (DOM-31) |
| `UNV-25` | The correct rounding of the reference crate, in tests only | 12.2 | Uses 256 bits, and the self-check of `escher-reference` (Section 7.1 of the architecture). One comparison with MPFR closes it (item 3 of Section 15.3) |
| `UNV-26` | The wall normals of `hyperbolic::wall_through`, the Euclidean reflection as a matrix, and the angle of a lune and of its double from its outward normals. Nothing from its part on the relation between normals and the corner angle elsewhere (DOM-6) | 5.3, 6.1, 6.2, 6.7, 7 | Compares every normal with the reference, and checks 1 to 4 test each wall and pairing against the vertices. Check 4 and the exhaustive certificates test the angle of a lune |
| `UNV-27` | That every sheet exists and closes for the lengths of the range, that the gaps at a slice end lie on one geodesic, the coordinates of the family, the range 0.5 to 3.5, and the default shape | 6.6, 6.10, 6.11 | The guard refuses a polygon that does not close or is not convex. The tests measure the collinearity and the tangency of the inscribed polygon in the reference arithmetic. [DEATON1993] does not close it |
| `UNV-28` | The vertices of the Euclidean triangle of steps 1 and 2 of Section 6.5, the candidate of item 26 of Section 15.1 of the geometry reference | 6.5 | Checks 3 and 5 test each vertex and angle on every build, and a test compares the walls with SymmHub's three lines |
| `UNV-29` | That the lune is a strict fundamental domain of the group of its two reflections, of order $2n$, and that a lune is a cell of the polygon theorems, which the domains of `nx`, `x`, and `*` also rely on | 6.7, 6.16 | The exhaustive certificates (DOM-22 and DOM-64) |
| `UNV-30` | That the double of a lune is a fundamental domain of the cyclic group of order $n$, and that a lune is a cell of the polygon theorems | 6.8, 6.9 | The exhaustive certificates (DOM-31) |
| `UNV-31` | That the double of a convex reflection polygon across one wall is convex with the vertex cycles of the table of Section 6.8, and that Definition 2.8 of [EPSTEIN-PETRONIO1994] admits flat vertices and a mirror side split at a flat vertex | 6.8, 6.9, 6.16 | The convexity term of check 3, the walk of check 4, and check 5 run on every `verify()` |
| `UNV-32` | The cycle relators as words in the convention of DOM-32, with their bases in walk order, including the chains, whose walk applies a mirror twice | 5.4, 8.2 | The tests of DOM-36 evaluate the words numerically, and the presentation tests compare the orders on the sphere and the colouring counts with the Conway presentation |
| `UNV-33` | The domains of `**`, `22*`, and `22x` with their pairings, the pairings of `*x`, `2*22`, `4*2`, and `3*3` as formulas, the shear of `o` and `2222` with the range of `skew`, and the cycles of the table of DOM-50 | 6.6, 6.13, 6.14 | The guard of DOM-54 verifies every built domain, and the tests of DOM-57 check the group |
| `UNV-34` | The domains of `3*2`, `2*n`, `n*`, `nx`, `x`, `*`, and `1` with their pairings and vertex cycles, the pairings $H R_i$, the group that the pairings generate, the walk of DOM-55 on a lune with reversing pairings, and the values of the census | 6.16, 6.17 | The guard of DOM-60 verifies every built domain other than that of `*`, and the tests of DOM-64 check the order, the census, and the exactly-once tiling |
| None | The line through two vertices as a normalized cross product, and the area of a polygon from its vertices (items 24 and 25 of Section 15.1 of the geometry reference) | 6.5, 7 | Check 3 tests each line. The area test uses the same formula in the reference, so it checks the arithmetic and not the formula |
| None | That `spherical::translation` maps the origin to the sphere point of its target, in step 4 of the spherical triangle | 6.7 | Section 13.1 of the geometry design records it. The tests compare every vertex and the centre with the reference, which centres without it |
| None | That the angles of a Euclidean polygon with $m$ vertices sum to $(m - 2)\pi$, which check 6 reads | 8.2 | Reports the residual as a consistency check only |
| None | The method of Section 6.10, which reads a cut sheet as $(y, x, \bar s_i)$ and walks the boundary with each side the sum of its gaps, a reader's construction supported by numeric evidence only | 6.10 | The guard verifies every returned polygon, step 4 of Section 6.10 turns a gap on the wrong side into `Numerical`, and the tests compare the walk with the welded layout in the reference arithmetic |
| None | The placement of the inscribed polygon from Theorem 7.11.3 (ii) of [BEA], and the distance $\operatorname{arcosh} \lvert \langle u, v \rangle \rvert$ between two walls (items 29 and 30 of Section 15.1 of the geometry reference) | 6.6 | Only the defaults of DOM-45 rest on it. The tests check the angles and the tangency of the inscribed polygon, and the default of a slice against the distance between its walls found without the relation |
| None | The closed form of the smallest hyperbolic cosine of the distance from a point of one wall to the other wall, in the reference of Section 12.2, in tests only | 12.2 | Its distances agree with the relation of item 30 and with the slice lengths, which is numeric evidence only |
| None | That the angle in the corner frame of DOM-46 is the hyperbolic angle at the vertex | 7 | Check 4 tests the corner relators from the pairings alone, and the tests compare each angle with the reference |
| None | That the double-double functions of DOM-42 meet their bounds for every input of the range, and that the double-double operations follow [QD], which no author of this design read | 6.10 | The guard verifies every polygon, so a function that misses its bound gives `Numerical` or a polygon that passes every check. The code relies on the measured bounds of its tests and not on [QD]. A reading of [QD] would close the second part |
| None | That the walls of two non-adjacent sides of a compact hyperbolic polygon with corner angles of at most $\pi/2$ do not meet, a result attributed to Vinberg, and that an orientation-preserving hyperbolic isometry is a translation exactly when its trace is above 3 | 6.8, 8.2 | Check 2 requires the kind of every side to agree with the translation test on every build, so a pair of walls that met would fail check 2 and the guard would refuse the double |
| None | The table of directions of the state walk of DOM-55 and its limit of $2m$ steps, and the cycle rule of check 5 with a corner between two mirrors counted twice | 8.2 | Check 4 tests every cycle that the walk finds, and on the doubles the walk equals the walk of Definition 11 of [SOLOMYAK2020] |
| None | The identity that relates the cycles, the pairs, and the mirrors of a wallpaper domain to its Euler characteristic | 12.1 | A test asserts it on the ten domains as a consistency check only |
| None | The expected values of the wallpaper certificate: the orders of the point groups, and which groups have a glide reflection whose axis is not a mirror line | 12.1 | Control domains of known groups classify correctly. A source that tabulates them would close it |
| None | The half-turn about a point as the product of the reflections in two perpendicular lines through it, and the glide reflection as a translation along its axis composed with the reflection in the axis (items 31 and 32 of Section 15.1 of the geometry reference) | 6.13 | Checks 1 and 2 test each pairing, and the tests compare each entry with the reference, which builds each pairing from its definition |
| None | That the words $s_j s_{j+1}$ of the corners generate the subgroup of index 2 of the orientation-preserving elements | 12.1 | The test asserts the index only |
| None | That every orientation-reversing isometry of the sphere is a rotary reflection (item 33 of Section 15.1 of the geometry reference) | 3.2 | The kind is a label that the renderer never reads, and check 2 ties it to the orientation, the determinant, and the plane (DOM-61) |

## 15. Assumptions and Points for the Owner

### 15.1. Assumptions

These readings of this design rest on no sentence of a source. Each names what checks it:

- The triangle placed by the two sides $L_a$ and $L_b$ with the included angle $\alpha_2$ has the angles $\alpha_0$, $\alpha_1$, and $\alpha_2$, in the hyperbolic plane and on the sphere. The research states uniqueness given the three angles only. Checks 4 and 5 and the reference tests check it.
- The first law of cosines of Section 10.2 of the geometry reference may be solved for the angle, which no source prints. The reference tests compare the angles with $\pi/n_j$.
- The normalized sum of the vertices lies strictly inside the triangle, and the centre of the generating domain strictly inside its double. Check 2 fails if either does not.
- A power of a matrix is the identity exactly when the same power of its conjugate is, which lets check 4 use the corner frame. A reference test checks it.
- Side 0, side 1, and side 2 are the Latin reflections $P$, $Q$, and $R$ of step 3 of Section 9.1 of the notation reference, and its fourth reflection $S$ is $P$ again for a triangle and side 3 for the rectangle. The relators that the checks use do not depend on this reading.
- `hyperbolic::translation(c)` maps `hyperbolic::ORIGIN` to $c$, an assumption that Section 13.1 of the geometry design records.
- The angle at vertex 0 or 2 of a domain with four vertices is the sum of the angles of its two triangles there, and its area is the sum of their areas (DOM-29). Check 5 and the reference tests check it.
- The image of a wall under $R_1$ has the normal $R_1 u$, which is outward for the image side, and in the Euclidean plane the covector $R_1^{T} c$ (step 3 of Section 6.8). Checks 2 and 3 and the reference tests check it.
- For the unit normals of the double of a lune, $\operatorname{atan2}(\lvert u_0 \times u_1 \rvert, -u_0 \cdot u_1)$ is the same angle as $\arccos(-u_0 \cdot u_1)$ (DOM-20). Checks 4 and 5 and the exhaustive certificates check it.
- The wall term of check 2, $P_i^{T} c_p + c_i$, is 0 when $P_i$ carries the wall of side $i$ onto the wall of its partner $p$ with the domain on opposite sides. A defect test and every double check it.
- The compensated product of DOM-25 is correctly rounded for every entry of every pairing of a double other than a double of a polygon. The tests assert it for the doubles of Section 9.6 only. For the doubles of polygons it fails for a few entries, and the tests assert a bound on their error. A proof for the entries of products of two reflections, or a test over every supported double, would close it.
- A canonical rotation signature lists its cone orders in descending order, so the orders of a rotation signature are the corner orders of its starred signature in the same order, and that starred signature is canonical (Section 7.2 of the signature design). The tests check it.
- In the corner frame of a vertex, the angle between the first two coordinates of its two neighbours is the hyperbolic angle at the vertex (DOM-46). This reads the conformality of the disk at its origin and its diameters as geodesics ([CFKP], p. 80, Section 3.1 of the geometry reference) through the disk map. Check 4 and the reference tests check it.
- The area of a double with a flat vertex is $(m - 2)\pi$ minus its angle sum with that vertex counted with the angle $\pi$, although such a vertex is not one in the sense of Theorem 7.15.1 of [BEA]. The reference tests check it.
- A closed walk whose vertices all lie inside or on every wall of its sides, with angles in $(0, \pi]$ and an angle sum below $(m - 2)\pi$, bounds a simple convex polygon. The guard reads checks 3 and 5 this way. The reference tests compare every vertex.
- The closed form of the translation in step 8 of Section 6.10 equals the product $R(\varphi) \, B(\rho) \, R(-\varphi)$ of `hyperbolic::translation`, with the stated inverse. The guard and the tests of the centre and of vertex 0 check it.
- The shear $(x, y) \mapsto (x + k a y, y)$ keeps the horizontal sides of `2222` horizontal, so its sheared half-turns are half-turns about the sheared centres, and its flat vertices stay flat. Checks 2, 4, and 5 check it on every build.
- The whole sphere with no side satisfies the hypotheses of the polygon theorems vacuously, so it is a fundamental domain of the trivial group (DOM-62). The certificate checks that its closure has one element.
- The kite of `n22` with the mirrors on sides 2 and 3 is the domain of `n*`, and the kite of `(2n)22` with the mirrors on sides 0 and 1 the domain of `2*n`, and not the other way round. The census of DOM-64 tells them apart.

### 15.3. Points for the Owner

None of these blocks the crate. Each item states the default in use until the owner decides, and the alternative. An item keeps its number, because other documents cite it.

Item 1. The tests use `astro-float-num` in place of the `astro-float` of `DEC-3` (item 1 of Section 13.3 of the geometry design).

Item 2. The tolerance $2 \times 10^{-6}$ of check 4 is sized for triples near the order 1000 (Section 8.4). A smaller tolerance, or a higher order limit, needs new measurements of every margin, and a limit above 1000 also a better conditioned construction of the far walls, which the research does not source.

Item 3. `UNV-25` stays open until the owner decides whether the comparison with MPFR that the geometry design records closes it (item 2 of its Section 13.3).

Item 4. Check 6 stays, with the tolerance $10^{-9}$, although it detects nothing that check 5 does not apart from a disagreement with `escher-signature`. The alternatives are to drop it, to measure the area by an independent formula, which needs a source, or for a polygon the tolerance $m \cdot 10^{-9}$, which would refuse fewer settings.

Item 6. The Euclidean triangle is built from the candidate of `UNV-28` and certified on each build. The alternative is to build only `*2222` until a source closes the candidate.

Item 7. The units of the Euclidean domains (`DEC-17`): side 0 of a triangle has the length 1, and the rectangle the area 1, so `aspect` and its reciprocal give the same rectangle turned a quarter turn, except for `2222`. The alternative is the height 1 and the width `aspect`.

Item 8. The range of `aspect` is 0.125 to 8 with the default 1. No source gives another range.

Item 9. `area()` of a Euclidean domain uses a formula that no source states (Section 7). The alternative is no area for a Euclidean domain, which removes the line `Domain area` of `escher info`.

Item 14. The lune of `*nn` rests on `UNV-29` and its double on `UNV-30`, each certified by tests. The alternative is to leave `*nn` and `nn` unsupported until a source closes the statements.

Item 19. The doubled wall (`DEC-11`) is that of side 1. The alternative is side 2, which was less accurate at orders above the limit of DOM-3.

Item 20. A translation has its own kind. The alternative is one kind for every orientation-preserving pairing, which would call a translation a rotation.

Item 21. `reverses_orientation()` is an accessor. The alternative is that each caller scans `sides()`.

Item 23. The pairings of a double are compensated products (DOM-25). The alternatives are plain products, or a fold that applies the reflections of the generating domain and needs no rotation pairing.

Item 24. `aspect` of `2222` is that of the generating rectangle, so the double has the area 2. The alternative is a double with the area 1 and `aspect` as the ratio of its own sides.

Item 27. The image vertices and normals of a double are plain products, and the margin of its vertices against the tolerance of the fold is claimed for the sets of Sections 9.6 and 9.7 only. The alternative is correctly rounded products, whose effect no test measures.

Item 29. The side presentation has one generator for each side (`DEC-36`), so a colouring finds the generator of a fold step by its side index. The alternative is one generator for each pair, which halves the columns of the coset tables of a double.

Item 30. `side_presentation()` returns a `Result` (DOM-35). The alternative is an infallible function, which would have to invent a presentation or panic for a corrupted domain.

Item 32. The generator names start at `s0` (`DEC-34`). The alternative is names from 1, which would differ from the side index that the renderer records and `escher info` prints.

Item 33. The doubles keep the condition that the copies of a cycle sum to 2 (DOM-55), so a cycle of three or more vertices passes it only when a vertex has 0 copies, which does not describe its angle. No built double has such a cycle. The alternative is to move the doubles to the cycle rule of DOM-56.

Item 34. The default shape of a polygon (`DEC-13` as amended) is the polygon with an inscribed circle, rounded to three decimals. The alternative is the regular shape where the orders are equal and the length 2 otherwise, for which the research has no formula.

Item 35. The parameter names (`DEC-47`) are `cornerpair<k>.length` and `slice<i>.length`, with the corner pairs first. The alternatives are `slice<i>.length` for every parameter, or `edge<k>.length` for a corner pair.

Item 36. The limit on the corners (`DEC-48`) is eight (DOM-38). The alternatives are 12 corners, or no limit below that of `escher-signature`, at which the margins fall below 8 and the presentation can exceed the limit of `escher-group`.

Item 37. The range of the lengths (`DEC-14` as amended) is 0.5 to 3.5, and the guard refuses some settings with seven and eight corners. The alternative is a bound on the size of the polygon in place of a box.

Item 38. The guard (`DEC-48`) verifies the polygons and their doubles inside `build_with` (DOM-44). The alternatives are a guard on every domain, which doubles the cost of `escher info --check`, or verification by the caller, which `escher render` does not do.

Item 39. The double of `p1...pn` (`DEC-50`) has the default shape and no parameter (DOM-47). The alternative is the lengths of its generating polygon, a partial set of the parameters of `p1...pn`.

Item 41. The design builds every polygon with seven or eight corners and a corner of order 100 that the guard passes, and claims no margin for it (Section 8.4). The alternatives are a limit of six corners for these signatures, side lengths in double-double arithmetic, which would help little, and a criterion below 8 for checks 1 and 2.

Item 43. The tile of `4*2` and `3*3` is the kite of `442` or `632` with sides 0 and 1 as mirrors. The alternative is SymmHub's right triangle, which has a mirror side through a vertex and no source for `3*3`.

Item 44. The rectangular groups use the rectangle $F$ of `*2222` with mirror lines and glide axes vertical. The alternatives are SymmHub's horizontal layout and tiles nested in the grid of `*2222`.

Item 45. The convention of `skew` (`DEC-52`) is that of Section 6.6, and the shear of the double of `2222` keeps its colouring ids. The alternative is a new tile for `2222`, which would rename them (DOM-37).

Item 47. The trivial group `1` (`DEC-58`) is built as the whole sphere with no side (DOM-62). The alternative is to leave `1` unsupported, which leaves `escher render 1` without an image.

Item 48. The limit of `2*n` (`DEC-59`) is 50 (DOM-63). The alternative is 100, which needs the accuracy of the spherical triangles established up to the order 200, or a new construction.

Item 49. `*` and `x` are lunes of order 1 with two sides and exact normals (`DEC-62`). The alternative is one side with no vertex, which every check and the renderer would have to accept.

Item 50. `n*` keeps the four sides of the kite of `n22` (`DEC-62`). The alternative is a triangle with one mirror side, whose measurement by the law of cosines breaks at $n = 2$.

## 16. Security Considerations

The signature and the settings are untrusted. DOM-3, DOM-38, DOM-63, and the ranges of Section 6.6 bound the cost of a call, and a change has to keep these bounds:

- `verify()`, and so a guard, costs at most about 300 matrix products for a triangle, a lune, a kite, or a spherical group domain, and 840 for a polygon of eight corners, whose check 4 uses double-double products. The powers of check 4 dominate, so the cost grows with the order and the number of corners.
- A domain has at most 14 sides, and its side presentation at most 16 relators, each base of at most six letters, with an exponent of at most 100.
- The bisection of DOM-45 stops after 200 steps, and the walk of a cycle after $2m$ steps, so a corrupted partner cannot make it loop.

The residual risk is a domain that is wrong by less than the tolerances of Section 8.4, which passes every check.

## 18. References

### 18.1. Normative References

- [RFC2119] Bradner, S., "Key words for use in RFCs to Indicate Requirement Levels", BCP 14, RFC 2119, March 1997, <https://www.rfc-editor.org/info/rfc2119>.
- [RFC8174] Leiba, B., "Ambiguity of Uppercase vs Lowercase in RFC 2119 Key Words", BCP 14, RFC 8174, May 2017, <https://www.rfc-editor.org/info/rfc8174>.

### 18.2. Informative References

The tags of the mathematical sources resolve to the reference sections of the research documents:

- [BEA], [CFKP], [DAVIS], [HT], and [RAT]: Section 16.1 of `docs/research/geometry-models.md`.
- [CBG], [CH], and [TH]: Section 13.1 of `docs/research/orbifold-notation.md`.
- [DAVIS2008], [DEATON1993], [EPSTEIN-PETRONIO1994], [MASKIT2001], [RATCLIFFE], [SERIES2013], [SOLOMYAK2020], [VOIGHT2009], and [VONGAGERN2009]: Section 14.1 of `docs/research/fundamental-domains.md`.
- [BUSER]: Section 14.3 of `docs/research/fundamental-domains.md`.

No research document lists this source, and no author of this design read it, so the entry rests on memory (Section 14):

- [QD] Hida, Y., Li, X. S., and Bailey, D. H., "Algorithms for Quad-Double Precision Floating Point Arithmetic", Proceedings of the 15th IEEE Symposium on Computer Arithmetic (ARITH-15), 2001, pp. 155-162. Not read.
