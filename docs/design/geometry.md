# Geometry Design

| Field | Value |
| --- | --- |
| Status | Living document |
| Date | 2026-12-26 |
| Applies to | `crates/escher-geometry` |

## 1. Scope

This document specifies the crate `escher-geometry`: points, walls, and isometries of the hyperbolic plane, the Euclidean plane, and the sphere over the double-precision types of `glam`, and the maps between the hyperbolic models and the Poincare disk. It gives the formula of each function with the convention of its source, its domain, and its accuracy. The crate is the one place where the conventions of Section 5 of the architecture become code.

These topics belong to other documents:

- The fundamental domain and its verification: `docs/design/domain.md`.
- The fold with its tolerance, the lift of a screen position onto the ball, the viewing rotation of the sphere, and the derivative of `from_disk`: `docs/design/render.md`.

## 2. Requirements Language

Best Current Practice (BCP) 14 defines the key words in this section.

The key words "MUST", "MUST NOT", "REQUIRED", "SHALL", "SHALL NOT", "SHOULD", "SHOULD NOT", "RECOMMENDED", "NOT RECOMMENDED", "MAY", and "OPTIONAL" in this document are to be interpreted as described in BCP 14 [RFC2119] [RFC8174] when, and only when, they appear in all capitals, as shown here.

### 2.1. Terminology

This document uses the terms of Section 2.3 of `docs/research/geometry-models.md`, such as model, geodesic, isometry, Lorentz matrix, and boost, and the terms linear model, model map, wall, covector, side, and reference arithmetic of Section 2.1 of `docs/design/architecture.md`. It cites `docs/research/geometry-models.md` as the reference, `docs/design/architecture.md` as the architecture, `docs/design/poc-plan.md` as the plan, and `docs/rust-coding-standards.md` as the coding standard. The citation tags of mathematical sources, such as [CFKP], are those of the reference.

It adds these terms:

- form: The Minkowski bilinear form $\langle x, y \rangle = x_1 y_1 + x_2 y_2 - x_3 y_3$ of Section 5.1 of the architecture, which is $x \ast y$ of [CFKP].
- time coordinate: The coordinate with the negative sign in the form. In this crate it is the last coordinate, `.z` of a `DVec3`.
- hyperboloid: The set $\lbrace x : \langle x, x \rangle = -1, \ x_3 > 0 \rbrace$.
- point: A `DVec3` that lies on the hyperboloid up to rounding.
- unit normal: A `DVec3` $u$ with $\langle u, u \rangle = 1$ up to rounding, which represents the wall $\lbrace x : \langle x, u \rangle = 0 \rbrace$.
- isometry: A `DMat3` that meets the two conditions of Section 6.2, up to rounding.
- disk position: A `DVec2` in the open unit disk, a point of the Poincare disk model.
- half-plane position: A `DVec2` $w = (w_1, w_2)$ with $w_2 > 0$, read as the complex number $w_1 + i w_2$ of the upper half-plane model.
- band position: A `DVec2` $w$ with $\lvert w_2 \rvert < 1$, read as the complex number $w_1 + i w_2$ of the band model in the strip of Section 5.10 of the architecture.
- Klein position: A `DVec2` $s$ with $\lvert s \rvert < 1$, a point of the Klein disk model.
- model position: A half-plane position, a band position, or a Klein position.
- Jacobian: For a map from a model position to a disk position, the `DMat2` whose column $k$ is the partial derivative of the disk position in the coordinate $k$ of the model position. For a map that is holomorphic in $w$ with the complex derivative $c = a + ib$, its columns are $(a, b)$ and $(-b, a)$.
- Euclidean point: A `DVec3` $(x, y, 1)$, a point of the Euclidean plane as the affine plane $x_3 = 1$.
- line covector: A `DVec3` $(a_1, a_2, -t)$ with $a_1^2 + a_2^2 = 1$ up to rounding, which represents the line $P(a, t) = \lbrace p : a \cdot p = t \rbrace$ of Section 12 of the reference.
- Euclidean isometry: A `DMat3` whose last row is $(0, 0, 1)$ and whose upper-left $2 \times 2$ block is orthogonal, up to rounding.
- sphere point: A `DVec3` $x$ with $x \cdot x = 1$ up to rounding, a point of the unit sphere $S^2$. Its last coordinate may have any sign.
- great-circle normal: A sphere point $u$, which represents the great circle $\lbrace x : u \cdot x = 0 \rbrace$. It is its own covector.
- spherical isometry: A `DMat3` $M$ with $M^t M = I$ up to rounding, of determinant $1$ or $-1$.
- $J$: The matrix $\operatorname{diag}(1, 1, -1)$ of the form.
- $\varepsilon$: `f64::EPSILON`, which is $2^{-52}$.
- reference value: A value computed in the reference arithmetic of Section 10.2 from the exact `f64` values of the inputs, and of the result where the quantity names it.
- $\kappa$: For a vector $x$, the reference value of $x_3^2 / (-\langle x, x \rangle)$.
- $K$: For two points $a$ and $b$, the reference value of $a_3 b_3 / \sinh d$, where $d$ is $\operatorname{arcosh}(\max(1, -\langle a, b \rangle))$ of their exact `f64` values.
- $\sigma_i$: For a vector $u$, its covector $c$, and a vector $x$, the reference value of $\lvert x_i \rvert + 2 \lvert u_i \rvert \sum_j \lvert c_j x_j \rvert$, the sum of the absolute values of the terms of coordinate $i$ of `reflection(u) * x`.
- $L$: For two covectors $c$ and $e$, the reference value of $\lvert c \rvert \lvert e \rvert / \lvert c \times e \rvert$, with Euclidean lengths.
- $\mu$: For a matrix, the largest absolute value of its entries.
- $g$: For a product of matrices, the product of the values $\mu$ of its factors.
- total function: A function that returns a value for every `f64` input, without a panic. Outside its stated domain the value is unspecified.

## 3. Public Surface

### 3.1. Items

GEO-1. The crate MUST export exactly the items of this section, each through one path, and MUST define no vector or matrix type of its own, because `DEC-4` makes the `glam` types the representation of every crate, and a second path or type lets two crates disagree on what a point is (API-10 of the coding standard).

```rust
// crate root: escher_geometry
pub mod euclidean;
pub mod hyperbolic;
pub mod spherical;

pub struct Error { /* private */ }
// derives Clone, Debug, PartialEq, Eq, and std::error::Error and Display through thiserror
impl Error {
    #[must_use] pub fn kind(&self) -> ErrorKind;
}

#[non_exhaustive]
pub enum ErrorKind { NotAPoint, DegenerateWall, InvalidArms }
// derives Clone, Copy, Debug, PartialEq, Eq, Hash

pub type Result<T> = core::result::Result<T, Error>;

// escher_geometry::hyperbolic
use core::num::NonZeroU32;
use glam::{DMat2, DMat3, DVec2, DVec3};

pub const ORIGIN: DVec3;

#[must_use] pub fn form(x: DVec3, y: DVec3) -> f64;
#[must_use] pub fn covector(normal: DVec3) -> DVec3;
#[must_use] pub fn side(covector: DVec3, point: DVec3) -> f64;
pub fn normalize_point(vector: DVec3) -> Result<DVec3>;
#[must_use] pub fn distance(first: DVec3, second: DVec3) -> f64;
#[must_use] pub fn wall_distance(covector: DVec3, point: DVec3) -> f64;
pub fn wall_through(first: DVec3, second: DVec3) -> Result<DVec3>;
pub fn wall_meet(first: DVec3, second: DVec3) -> Result<DVec3>;
#[must_use] pub fn boost(length: f64) -> DMat3;
#[must_use] pub fn rotation(angle: f64) -> DMat3;
#[must_use] pub fn translation(target: DVec3) -> DMat3;
#[must_use] pub fn reflection(normal: DVec3) -> DMat3;
#[must_use] pub fn inverse(isometry: DMat3) -> DMat3;
#[must_use] pub fn isometry_defect(matrix: DMat3) -> f64;
#[must_use] pub fn to_disk(point: DVec3) -> DVec2;
#[must_use] pub fn from_disk(position: DVec2) -> Option<DVec3>;
#[must_use] pub fn disk_from_half_plane(position: DVec2) -> Option<(DVec2, DMat2)>;
#[must_use] pub fn disk_from_band(position: DVec2) -> Option<(DVec2, DMat2)>;
#[must_use] pub fn disk_from_klein(position: DVec2) -> Option<(DVec2, DMat2)>;
#[must_use] pub fn disk_from_ring(position: DVec2, period: f64, repeats: NonZeroU32) -> Option<(DVec2, DMat2, u32)>;

pub struct StarMap { /* private */ }
// derives Clone, Debug, PartialEq
impl StarMap {
    pub fn new(directions: &[f64]) -> Result<Self>;
    #[must_use] pub fn position(&self, arm: usize, u: DVec2) -> Option<DVec2>;
    #[must_use] pub fn point(&self, arm: usize, u: DVec2) -> Option<DVec3>;
    #[must_use] pub fn locate(&self, position: DVec2) -> StarPosition;
}

pub enum StarPosition {
    Inside { arm: usize, u: DVec2, jacobian: DMat2 },
    Outside,
    Undecided,
}
// derives Clone, Copy, Debug, PartialEq

// escher_geometry::euclidean
use glam::{DMat3, DVec3};

pub const ORIGIN: DVec3;

#[must_use] pub fn side(covector: DVec3, point: DVec3) -> f64;
#[must_use] pub fn wall_distance(covector: DVec3, point: DVec3) -> f64;
pub fn wall_through(first: DVec3, second: DVec3) -> Result<DVec3>;
pub fn wall_meet(first: DVec3, second: DVec3) -> Result<DVec3>;
#[must_use] pub fn reflection(covector: DVec3) -> DMat3;
#[must_use] pub fn rotation(angle: f64) -> DMat3;
#[must_use] pub fn translation(target: DVec3) -> DMat3;
#[must_use] pub fn distance(first: DVec3, second: DVec3) -> f64;
#[must_use] pub fn isometry_defect(matrix: DMat3) -> f64;

// escher_geometry::spherical
use glam::{DMat3, DVec3};

pub const ORIGIN: DVec3;

#[must_use] pub fn side(covector: DVec3, point: DVec3) -> f64;
pub fn normalize_point(vector: DVec3) -> Result<DVec3>;
#[must_use] pub fn distance(first: DVec3, second: DVec3) -> f64;
#[must_use] pub fn wall_distance(covector: DVec3, point: DVec3) -> f64;
pub fn wall_through(first: DVec3, second: DVec3) -> Result<DVec3>;
pub fn wall_meet(first: DVec3, second: DVec3) -> Result<DVec3>;
#[must_use] pub fn boost(angle: f64) -> DMat3;
#[must_use] pub fn rotation(angle: f64) -> DMat3;
#[must_use] pub fn translation(target: DVec3) -> DMat3;
#[must_use] pub fn reflection(normal: DVec3) -> DMat3;
#[must_use] pub fn inverse(isometry: DMat3) -> DMat3;
#[must_use] pub fn isometry_defect(matrix: DMat3) -> f64;
```

### 3.2. Meaning and Invariants

A `DVec3` carries no proof that it is a point, so each function states its domain. `ORIGIN` of every module is $C_0 = (0, 0, 1)$ of [KC24], p. 3:

| Function | Domain | Result |
| --- | --- | --- |
| `form` | Any vectors | Total |
| `covector` | Any vector | Total and exact |
| `side` | A covector and a point of the module | Total. Positive means outside a wall whose normal is outward (Section 5.2 of the architecture) |
| `hyperbolic::normalize_point` | $-\langle x, x \rangle$ positive and finite, and $x_3 > 0$ | A point, or `NotAPoint` |
| `spherical::normalize_point` | $v \cdot v$ positive and finite | A sphere point, or `NotAPoint` |
| `distance` | Two points of the module | Total. At least 0, and at most $\pi$ on the sphere, or NaN for a NaN input |
| `wall_distance` | The covector of a wall and a vector on the ray of a point, or in `euclidean` a Euclidean point | Total. At least 0, and at most $\pi/2$ on the sphere, or NaN for a NaN input |
| `wall_through` | Two distinct points, which on the sphere are not antipodal | A unit normal, a line covector, or a great-circle normal, with no stated orientation, or `DegenerateWall` |
| `wall_meet` | Any two covectors, at any scale | A point of both walls, or `DegenerateWall` when they meet in no point. On the sphere it is one of two antipodal points, and the caller chooses |
| `boost`, `rotation` | Any finite length or angle | An isometry of the module |
| `hyperbolic::translation` | A point. Its last coordinate is not read | An isometry that maps `ORIGIN` to the point with the spatial coordinates of the target |
| `euclidean::translation` | Any finite target. Its last coordinate is not read | The translation that maps `ORIGIN` to $(t_1, t_2, 1)$ |
| `spherical::translation` | Any finite target. All three coordinates are read | An isometry that maps `ORIGIN` to the sphere point on the ray of the target, and the identity for a zero vector |
| `reflection` | A unit normal, a line covector, or a great-circle normal. It is not checked | An isometry of determinant $-1$ |
| `inverse` | An isometry of the module | Total and exact |
| `isometry_defect` | Any matrix | Total. 0 for an exact isometry, and `f64::INFINITY` for the failures of Sections 6.2, 6.6, and 6.7 |
| `to_disk` | A point | Total |
| `from_disk`, `disk_from_<model>` | Any position | `Some` inside the model, and `None` otherwise (Section 7) |
| `StarMap::new` | 2 to 8 finite directions in radians, any two of them at least $10^{-5}$ apart. Their order numbers the arms from 0 | The map of Section 7.9, or `InvalidArms` |
| `StarMap::position`, `StarMap::point` | An arm of the map and a value $u$ of a point of the plane | The picture position, or the point of the hyperboloid. `None` for any other input, and when a coordinate of the result is too large for an `f64` |
| `StarMap::locate` | Any position | The point that the position shows, `Outside`, or `Undecided` (Section 7.9) |

GEO-2. Every function of the crate MUST return without a panic for every input, including NaN, infinities, and subnormal values, because the inputs derive from untrusted signatures and options, and a panic stops the caller's whole program (ERR-5 of the coding standard). A total function MAY return any value for an input outside its domain, including NaN.

### 3.4. Modules of the Geometries

Besides the private module `error`, each geometry has one module, `hyperbolic`, `euclidean`, or `spherical`. A module uses the name of `hyperbolic` for the same operation, so that a caller changes only the module path, and it holds only the functions that a caller needs. There is no trait over the modules, because no caller is generic over the geometry (SIMP-1 of the coding standard), and no `Geometry` enum, because `escher-signature` holds it (`DEC-26`).

A map between the hyperboloid and a model is named `to_<model>` or `from_<model>`, and a map from another planar model to the disk `disk_from_<model>`. A caller reaches the hyperboloid from any planar model through the disk, so the loss of digits near the limit circle occurs in one function (Section 7.3). The bent band and the star have the type `StarMap` in place of a function, because their map depends on constants of the arms that every sample reuses. `StarMap::position` is the only map from the disk to another planar model, for the outline of the shape (Section 5.42 of `docs/design/render.md`). No caller needs another one.

## 4. Conventions

### 4.1. Types and Storage

- Vectors are columns, and `matrix * vector` applies the isometry to the vector. `DMat3::from_cols(c0, c1, c2)` takes the images of the three basis vectors.
- Composition is the `glam` product `a * b`, which applies `b` first (Section 6.1 of the reference, [CFKP] Theorem 10.2). The crate adds no `compose` function.

GEO-3. The crate MUST evaluate every formula in the conventions of Sections 5.1 and 5.2 of the architecture, with the time coordinate last, the form of Section 2.1, and outward normals in the module `hyperbolic`, the conventions of Section 4.5 in the module `euclidean`, and those of Section 4.6 in the module `spherical`, and MUST NOT expose a function in another convention, because a caller cannot see the convention of a `DVec3`, and a value in the wrong convention gives a wrong image without any error.

### 4.2. Bilinear Form, Covector, and Side Test

`form` computes the form as the sum of its three products in the order of Section 2.1. It is the case $n = 2$ of $x \ast y$ of [CFKP], Section 3, p. 64 (Section 2.2 of the reference).

`covector(u)` returns $J u = (u_1, u_2, -u_3)$, so that `covector(u).dot(x)` is $\langle x, u \rangle$. `side(c, x)` is `c.dot(x)` in every module and applies no tolerance. A domain stores the covector of each side, so the fold spends one dot product for each side test.

### 4.3. Units

A length is the full hyperbolic distance in the metric of curvature $-1$, and an angle is in radians (Section 5.5 of the architecture). No function uses the half distance of $SL(2, \mathbb{R})$ and $SU(1,1)$ matrices (Section 2.4 of the reference). In the module `euclidean`, a length is in the unit of the caller's coordinates.

### 4.4. Sources and Their Conventions

The reference gives every formula in the convention of its source and converts none. The module `hyperbolic` uses a formula in one of three ways:

1. The source states it with the time coordinate last, and the crate evaluates it as printed. This covers the form, the distance, the normalization except its sign rule, the boost, the rotation, the inverse, the isometry conditions, and both disk maps.
2. The source states it through the form only, and the crate evaluates it with the project's form. This covers the reflection and rests on an assumption (Section 13.1).
3. The source states it only with the time coordinate first, or not on the hyperboloid at all. This covers the wall through two points, the distance to a wall, the point where two walls meet, and the translation. Each rests on an entry of Section 12 or 13.1, and a test covers the property that the code relies on.

[RAT] states a transfer rule between its two conventions at the start of its Section 4.5 (Section 2.4 of the reference). This design applies it to no formula, because the reference restates no single result in the time-last form.

### 4.5. The Euclidean Plane

The module `euclidean` represents the Euclidean plane as the affine plane $x_3 = 1$ of Section 5.1 of the architecture, so that the fold and the border test of `escher-render` run unchanged:

- A line is the line covector $c = (a_1, a_2, -t)$ of $P(a, t)$, with the unit normal $a$ of [RAT], Section 4.1, p. 105 (Section 12 of the reference). For a Euclidean point $x$ of $p$, $c \cdot x = a \cdot p - t$.
- A tangent vector is $(v_1, v_2, 0)$.
- An isometry is the block matrix $\begin{pmatrix} A & b \\ 0 & 1 \end{pmatrix}$ with $A$ orthogonal, which maps $(p, 1)$ to $(Ap + b, 1)$. [RAT], Theorem 1.3.5, p. 19, states that the isometries of the plane are the maps $p \mapsto b + Ap$, and the block form rests on [W-AFFINE], a secondary source (Section 12 of the reference).

GEO-20. Every Euclidean isometry that the module `euclidean` returns MUST have the last row $(0, 0, 1)$ exactly, because the fold of `escher-render` keeps the last coordinate of a Euclidean point at exactly 1 only when every pairing has that row, and a drifting last coordinate changes the side value of every later step.

### 4.6. The Sphere

The module `spherical` represents the sphere as the unit sphere $S^2$ with the dot product, as [KC24], p. 3, treats it (Section 11.1 of the reference):

- A point is a sphere point, with no condition on the sign of a coordinate.
- A wall is a great circle, the intersection of $S^2$ with a plane through the origin ([RAT], p. 39). Its side value at $x$ is $u \cdot x$, so the covector of a great-circle normal $u$ is $u$ itself.
- An isometry is an orthogonal matrix ([RAT], Theorem 2.1.3, p. 38, and [KC24], p. 3).
- A length is the spherical distance of [RAT], equation (2.1.6), the angle between the two points in radians.

## 5. Points and Walls

### 5.1. Normalization

`hyperbolic::normalize_point` returns the point on the ray of a timelike vector with a positive last coordinate:

$$\operatorname{normalize}(x) = \frac{x}{\sqrt{-\langle x, x \rangle}}$$

Sources: `normalize` of [HR], `VectorNormalize` of [CS] (Section 8.4 of the reference, P-code), and `mid` of [KC24], p. 3 (Section 6.1 of the reference). The function computes $q = -\langle x, x \rangle$ with `form` and returns `NotAPoint` unless $q > 0$, $q$ is finite, and $x_3 > 0$. Each comparison is written so that NaN fails it, such as `q > 0.0` and not `!(q <= 0.0)`.

GEO-4. `hyperbolic::normalize_point` MUST return `NotAPoint` for a vector that is spacelike, null, of non-positive last coordinate, infinite, NaN, or such that $q$ underflows or overflows, and MUST NOT flip the sign of a vector with a negative last coordinate, as [HR] does, because such a vector is a symptom of an error upstream, and a silent flip would turn it into a valid point on the wrong side of the construction.

### 5.2. Distance

`hyperbolic::distance` computes this formula, from $a \ast b = -\cosh d(a, b)$ ([CFKP], Lemma, p. 83, P, Section 3.1 of the reference):

$$d(x, y) = \operatorname{arcosh}\left(\max\left(1, -\langle x, y \rangle\right)\right)$$

With $c = -\langle x, y \rangle$, the function clamps with `if c >= 1.0 || c.is_nan() { c } else { 1.0 }`. It does not use `f64::max`, which returns the other operand when one is NaN.

GEO-5. `hyperbolic::distance` MUST return a number of at least 0 for two points, and NaN for a NaN input, because a NaN from rounding would poison every later comparison, while a NaN input must stay visible.

`distance(x, x)` can be positive by rounding, by an amount that grows with $x_3$ (Section 8.4). The inverse hyperbolic cosine is ill-conditioned near 1, and the rounding error of the form grows with $x_3 y_3$, so the function loses accuracy for close points and for points far from `ORIGIN`. By measurement and with no source, an absolute error $\delta$ in the argument gives an error of about $\delta / \sinh d$ when $\delta$ is small against $\sinh^2 d$, and of at most $\sqrt{2\delta}$ everywhere, which is why the bound of Section 8.4 has two forms. The forms for close points, such as equation 2 of [KC24], need polar input (Section 3.2 of the reference), so the crate keeps one form.

### 5.3. Wall Through Two Points

`hyperbolic::wall_through(a, b)` returns a unit normal $u$ of the wall that contains $a$ and $b$, with these three properties:

$$\langle u, a \rangle = 0, \qquad \langle u, b \rangle = 0, \qquad \langle u, u \rangle = 1$$

They come from the geodesic as an intersection with a two-dimensional linear subspace ([CFKP], p. 80, P, Section 3.1 of the reference) and from the normal of [DAVIS] (6.6), "a unit spacelike vector orthogonal to H" (Section 7.4 of the reference).

The crate computes $w = J(a \times b)$, which is `covector(a.cross(b))`, and returns $u = w / \sqrt{\langle w, w \rangle}$, or `DegenerateWall` unless $\langle w, w \rangle$ is positive and finite. The formula is the time-last counterpart of the Lorentzian cross product of [RAT], equation (3.2.4), p. 64, which no source states in this form (`UNV-26`), so the tests check the three properties on the result.

GEO-6. `hyperbolic::wall_through` MUST return either a finite vector or `DegenerateWall`, and on the ranges of its rows of Section 8.4 the vector MUST have the three properties of this section within those rows, because a caller builds a pairing isometry from the result, and a vector that is not a unit normal gives a matrix that is not an isometry.

Outside the ranges of its rows, each `wall_through` has no stated accuracy and may return `DegenerateWall` for two distinct points.

No `wall_through` states an orientation. Swapping the arguments negates the result exactly, and a caller orients it with `side` from a point that it knows to lie inside.

### 5.4. Euclidean Points and Lines

`euclidean::distance(p, q)` computes `(p.x - q.x).hypot(p.y - q.y)`, the distance of [RAT], equation (1.3.4), p. 14 (Section 12 of the reference).

`euclidean::wall_through(p, q)` returns a line covector $c$ of the line through $p$ and $q$, with these three properties:

$$c \cdot p = 0, \qquad c \cdot q = 0, \qquad c_1^2 + c_2^2 = 1$$

It computes $w = p \times q$ and $n = w_1^2 + w_2^2$, and returns $w / \sqrt{n}$ when $n$ is positive and finite and that result is finite, and `DegenerateWall` otherwise. The squares are not scaled, so two distinct, finite points also give this error when $n$ underflows or overflows. The function returns the covector and not a unit normal, because the offset $t$ of the line is not a function of its normal. No source states the formula (item 24 of Section 15.1 of the reference), so the tests check the three properties on the result.

GEO-21. `euclidean::wall_through` MUST return either a finite vector or `DegenerateWall` for every input, and on the range of its rows of Section 8.5 the vector MUST have the three properties of this section within those rows, because a caller builds a pairing from the result with `euclidean::reflection`, and a covector whose direction part is not a unit vector gives a matrix that is not an isometry.

### 5.5. Spherical Points and Great Circles

`spherical::normalize_point(v)` computes $q = v \cdot v$ and returns $v / \sqrt{q}$ when $q > 0$ and $q$ is finite, and `NotAPoint` otherwise, with comparisons that NaN fails.

GEO-23. `spherical::normalize_point` MUST return `NotAPoint` for a vector whose computed $v \cdot v$ is not positive and finite, and MUST NOT put a condition on the sign of any coordinate, because a sphere point may lie in either hemisphere, while a vector of no finite length is a symptom of an error upstream.

`spherical::distance(x, y)` returns $\arccos$ of $x \cdot y$ clamped to $[-1, 1]$ with `clamp`, which keeps NaN. It is $\arccos g^+(x, y)$ of [KC24], p. 3, and $d_S(x, y)$ of [RAT], equation (2.1.6), p. 37 (Section 11.1 of the reference). The arccosine is ill-conditioned near 0 and $\pi$, so the function loses accuracy for close and for nearly antipodal points, and `distance(x, x)` can be positive by rounding.

GEO-24. `spherical::distance` MUST return a number in $[0, \pi]$ when $x \cdot y$ is not NaN, and NaN otherwise, because a caller compares the result with $\pi$ and with tolerances, and a value outside that range from rounding would fail a correct comparison.

`spherical::wall_through(a, b)` returns a great-circle normal $u$ of the great circle that contains $a$ and $b$, with these three properties:

$$u \cdot a = 0, \qquad u \cdot b = 0, \qquad u \cdot u = 1$$

It computes $w = a \times b$ and $n = w \cdot w$, and returns $w / \sqrt{n}$ when $n$ is positive and finite and that result is finite, and `DegenerateWall` otherwise. The properties come from [RAT], Section 2.1 (Section 11.1 of the reference): equations (2.1.2) to (2.1.4), and the unique great circle through two linearly independent points, p. 39. Two equal points and two exactly antipodal points give $w = 0$ exactly and so the error. For two points that are close or nearly antipodal, the result carries a relative error that grows as $\varepsilon / \sin d$.

GEO-25. `spherical::wall_through` MUST return either a finite vector or `DegenerateWall` for every input, and on the range of its rows of Section 8.6 the vector MUST have the three properties of this section within those rows, because a caller builds a pairing from the result with `spherical::reflection`, and a vector that is not of unit length gives a matrix that is not orthogonal.

### 5.6. Distance to a Wall

`wall_distance(c, x)` returns the distance from a point to a wall in the metric of its module. `escher-render` calls it with the folded point of a sample and the covector of each side, to draw a border of intrinsic width (Section 5.17 of `docs/design/render.md`). The value is the distance to the whole wall, not to a segment of it.

| Module | Formula | Source | Status |
| --- | --- | --- | --- |
| `hyperbolic` | $d = \operatorname{arsinh}\left(\lvert c \cdot x \rvert / \sqrt{-\langle x, x \rangle}\right)$ | [RAT], equation (3.2.8) and Theorem 3.2.12, p. 75, with the time coordinate first (P, Section 9.3 of the reference) | `UNV-14` (Section 12) |
| `euclidean` | $d = \lvert c \cdot x \rvert$ | None. [RAT], Section 4.1, p. 105, defines $P(a, t)$ and its reflection only (Section 12 of the reference) | Unverified (Section 12) |
| `spherical` | $d = \arcsin \min\left(1, \ \lvert c \cdot x \rvert / \sqrt{x \cdot x}\right)$ | The candidate of item 10 of Section 13.1 of `docs/research/rendering.md`, from the formula $d = R(90^\circ - \alpha)$ of a secondary source that its Section 9.4 cites | `UNV-14` (Section 12) |

The hyperbolic function computes $q = -\langle x, x \rangle$ with `form`, then $s = \lvert c \cdot x \rvert / \sqrt{q}$, and returns `s.asinh()`. The spherical function clamps $s = \lvert c \cdot x \rvert / \sqrt{x \cdot x}$ with `if s > 1.0 { 1.0 } else { s }` and returns `s.asin()`. The arcsine is ill-conditioned near 1, so it loses accuracy near a pole of the great circle. The renderer compares the distance with half a border width, which is small. The Euclidean function does not divide by $x_3$, because GEO-20 keeps it at exactly 1.

GEO-31. Each function `wall_distance` MUST return a number of at least 0 for an input in its domain, and at most $\pi/2$ in the module `spherical`, and NaN for an input with a NaN coordinate, and `spherical::wall_distance` MUST clamp with a comparison that NaN fails, because `escher-render` compares the result with half the border width and draws a sample with a NaN distance as a border sample, so a NaN from rounding would draw a border where none is, while a NaN input must stay visible.

GEO-32. `hyperbolic::wall_distance` and `spherical::wall_distance` MUST divide the side value by $\sqrt{-\langle x, x \rangle}$ or $\sqrt{x \cdot x}$ of the vector that they are given, and MUST NOT assume a vector of length 1, because `escher-render` passes the folded point, which the fold does not renormalize (`DEC-80` and Section 9.3 of the architecture), so its length can differ from 1 by the rounding of each step.

### 5.7. Point Where Two Walls Meet

`wall_meet(c, e)` returns a point that lies on the walls of the covectors $c$ and $e$. `escher-render` calls it to place the generator point and the feet of a Wythoff construction (Section 5.24 of `docs/design/render.md`).

Each module computes $w = c \times e$, which is orthogonal to both factors under the dot product ([RAT], equation (2.1.3), Section 11.1 of the reference), so every multiple of $w$ has the side value 0 for both walls. The covectors may have any scale. The modules differ in how they pick the point on the line of $w$:

| Module | Result | `DegenerateWall` when |
| --- | --- | --- |
| `hyperbolic` | `normalize_point(w)`, or `normalize_point(-w)` when the first gives `NotAPoint` | Both give `NotAPoint`, as for two equal walls, two walls that do not meet, and a NaN or infinite coordinate |
| `euclidean` | $w / w_3$ | $w_3$ is 0, as for two parallel lines, or the result is not finite |
| `spherical` | `normalize_point(w)`, one of the two antipodal points of the two great circles | `normalize_point(w)` gives `NotAPoint`, as for two equal or antipodal normals |

No source read states these formulas in the convention of this crate (Section 12), so the tests check the two side values and the norm of the result.

GEO-33. Each function `wall_meet` MUST return either a point of its geometry or `DegenerateWall` for every input, and on the range of its row of Sections 8.4 to 8.6 the point MUST have the side value 0 for both covectors within that row, because `escher-render` builds the generator point of a Wythoff construction and the ends of its edges from the result, and a point off a wall moves every border and face of the tiling.

## 6. Isometries

### 6.1. Composition and Inverse

A matrix $M$ that induces an isometry of the hyperboloid has the inverse $M^{-1} = J M^t J$ ([CFKP], Theorem 10.1, P, Section 6.1 of the reference). `hyperbolic::inverse` computes it as the transpose with the four entries that have exactly one index equal to 3 negated, which rounds nothing.

GEO-7. `hyperbolic::inverse` MUST compute $J M^t J$ and MUST NOT compute a general matrix inverse, because the general inverse divides by a determinant and rounds every entry (`MatrixGeometricInverse` of [CS], Section 8.4 of the reference).

### 6.2. Isometry Defect

[CFKP], Theorem 10.1, states that $M$ induces an isometry of the hyperboloid if and only if two conditions hold (Section 6.1 of the reference):

1. $m_i \ast m_j = e_i \ast e_j$ for the columns $m_i$ of $M$ and the standard basis vectors $e_i$.
2. The last entry of the last column is positive.

`hyperbolic::isometry_defect` measures the first condition and checks the second. It applies no tolerance:

$$\operatorname{defect}(M) = \max_{1 \le i \le j \le 3} \left\lvert \langle m_i, m_j \rangle - J_{ij} \right\rvert$$

GEO-8. `hyperbolic::isometry_defect` MUST return `f64::INFINITY` when condition 2 fails or any difference in the maximum is NaN, because a caller compares the result with a tolerance, and a NaN compares false with every tolerance and would otherwise pass a check written as "defect greater than tolerance fails".

### 6.3. Boost and Rotation

[KC24], p. 3, gives these maps with the time coordinate last (P, Section 6.1 of the reference):

$$T^\alpha(x) = (x_1 \cosh \alpha + x_3 \sinh \alpha, \ x_2, \ x_3 \cosh \alpha + x_1 \sinh \alpha)$$

$$R^\alpha(x) = (x_1 \cos \alpha - x_2 \sin \alpha, \ x_2 \cos \alpha + x_1 \sin \alpha, \ x_3)$$

`hyperbolic::boost` returns the matrix of $T^\alpha$, a boost along the first axis by the full distance $\alpha$. `rotation` returns the matrix of $R^\alpha$ from one call of `sin_cos`. It turns $e_1$ towards $e_2$, which is counterclockwise for a positive angle. `boost` overflows to infinite entries for $\lvert \alpha \rvert$ above about 710.5.

### 6.4. Translation

`hyperbolic::translation(t)` returns an isometry that maps `ORIGIN` to the point $p$ of the hyperboloid whose spatial coordinates are $(t_1, t_2)$:

$$\operatorname{translation}(t) = R^{\varphi} \, T^{\rho} \, R^{-\varphi}, \qquad \rho = \operatorname{arsinh} \sqrt{t_1^2 + t_2^2}, \qquad \varphi = \operatorname{atan2}(t_2, t_1)$$

The polar parameters come from the linear representation of [KC24], which stores a point at distance $x$ and angle $\alpha$ from $C_0$ as $(\cos\alpha \sinh x, \sin\alpha \sinh x, \cosh x)$ (Section 8.3 of the reference).

GEO-10. `hyperbolic::translation` MUST compute the polar radius as $\operatorname{arsinh}$ of $\sqrt{t_1^2 + t_2^2}$ with `hypot` and MUST NOT read $t_3$, because the inverse hyperbolic cosine of a last coordinate near 1 loses about half its digits, and `hypot` neither overflows nor underflows in the square.

The design relies only on two properties: the result is a product of the isometries of Section 6.3, and it maps `ORIGIN` to $p$. The second is an assumption (Section 13.1). The design does not claim that the result is the translation along the geodesic from `ORIGIN` to $p$.

### 6.5. Reflection

[DAVIS], equation (6.6), gives the reflection in the hyperplane $H$ with the unit normal $u$ (P, Section 7.4 of the reference):

$$r_H(x) = x - 2 \langle u, x \rangle u$$

`hyperbolic::reflection(u)` returns the matrix whose column $j$ is $e_j - 2 c_j u$, where $c$ is `covector(u)`. The research does not record the position of the time coordinate in [DAVIS], so evaluating the expression with the project's form is an assumption (Section 13.1).

### 6.6. Euclidean Isometries

| Function | Matrix, as its columns | Source |
| --- | --- | --- |
| `euclidean::reflection(c)` | Column $j$ is $e_j - 2 c_j u$ with $u = (c_1, c_2, 0)$, the matrix of $x \mapsto x - 2 (c \cdot x) u$ | The reflection $\rho(x) = x + 2(t - a \cdot x) a$ in $P(a, t)$ of [RAT], equation (4.1.1), p. 105, and equation 6.3 of [DAVIS] (Sections 7.4 and 12 of the reference). Its form as a matrix on the plane $x_3 = 1$ is part of `UNV-26` |
| `euclidean::rotation(angle)` | The matrix of `hyperbolic::rotation`, bit for bit | [RAT], Theorem 1.3.5, with $b = 0$, and the block form of [W-AFFINE] |
| `euclidean::translation(t)` | $(1, 0, 0)$, $(0, 1, 0)$, and $(t_1, t_2, 1)$, exact | [RAT], Theorem 1.3.5, with $A = I$, and the block form of [W-AFFINE] |

`euclidean::reflection` computes column $j$ as $e_j - (c_1 \cdot 2c_j, \ c_2 \cdot 2c_j, \ 0)$ with a literal 0 as the last entry, because $2c_j$ overflows to infinity for a large finite $c_j$, and $0 \cdot \infty$ is NaN (GEO-20).

`euclidean::isometry_defect(m)` returns, with $A$ the upper-left $2 \times 2$ block of $m$, the largest of the absolute entries of $A^t A - I$ with $i \le j$, and of $\lvert m_{31} \rvert$, $\lvert m_{32} \rvert$, and $\lvert m_{33} - 1 \rvert$.

GEO-22. `euclidean::isometry_defect` MUST return `f64::INFINITY` when an entry of the matrix is not finite or the result is NaN, for the reason of GEO-8, and because a non-finite translation entry, which the maximum does not read, would otherwise pass a matrix that maps every point to a non-finite one.

### 6.7. Spherical Isometries

| Function | Matrix, as its columns | Source |
| --- | --- | --- |
| `spherical::boost(angle)` | $(\cos\alpha, 0, -\sin\alpha)$, $(0, 1, 0)$, and $(\sin\alpha, 0, \cos\alpha)$, from one call of `sin_cos` | $T^\alpha$ of [KC24], p. 3, as printed (Section 11.1 of the reference) |
| `spherical::rotation(angle)` | The matrix of `hyperbolic::rotation`, bit for bit | $R^\alpha$ of [KC24], p. 3, which the sphere shares with the hyperboloid |
| `spherical::translation(t)` | `rotation(phi) * boost(rho) * rotation(-phi)`, with $\rho = \operatorname{atan2}(\sqrt{t_1^2 + t_2^2}, t_3)$, the square root computed with `hypot`, or $\rho = 0$ when all three coordinates are zero, and $\varphi = \operatorname{atan2}(t_2, t_1)$, or $\varphi = 0$ when $t_1$ and $t_2$ are zero | No source. Item 27 of Section 15.1 of the reference, and Section 13.1 |
| `spherical::reflection(u)` | Column $j$ is $e_j - 2 u_j u$, the matrix of $x \mapsto x - 2 (u \cdot x) u$ | Equation (6.4) of [DAVIS], p. 75 (Section 7.4 of the reference) |
| `spherical::inverse(m)` | The transpose $m^t$ | The isometries are the orthogonal transformations ([RAT], Theorem 2.1.3, p. 38) |

The zero cases of `spherical::translation` exist because `atan2(+0, -0)` is $\pi$, so without them a zero vector with a last coordinate of $-0$ would give a half-turn. The polar angle comes from `atan2` and not from $\arccos t_3$, which is ill-conditioned near $t_3 = \pm 1$. The design relies only on the product and on the image of `ORIGIN`.

`spherical::isometry_defect(m)` returns the largest of $\lvert m_i \cdot m_j - \delta_{ij} \rvert$ over the columns with $i \le j$. It accepts a determinant of $-1$, as a reflection has.

GEO-26. `spherical::isometry_defect` MUST return `f64::INFINITY` when an entry of the matrix is not finite or the result is NaN, for the reasons of GEO-8 and GEO-22.

GEO-27. `spherical::inverse` MUST return the transpose and MUST NOT compute a general matrix inverse, for the reason of GEO-7.

## 7. Disk Map

### 7.1. Hyperboloid to Disk

[KC24], p. 3, the composition $\beta \circ \delta$ of [CFKP], [RAT] equation (4.5.3), p. 127, and [DUN86], p. 147, give the same formula with the time coordinate last (P, Section 4.2 of the reference):

$$\operatorname{to\_disk}(x) = \left(\frac{x_1}{x_3 + 1}, \frac{x_2}{x_3 + 1}\right)$$

On the hyperboloid $x_3 \ge 1$, so the sum does not cancel.

### 7.2. Disk to Hyperboloid

[RAT], equation (4.5.2), p. 127, and [DUN86], p. 147, give the inverse map with the time coordinate last (P, Section 4.2 of the reference):

$$\operatorname{from\_disk}(z) = \left(\frac{2 z_1}{1 - \lvert z \rvert^2}, \frac{2 z_2}{1 - \lvert z \rvert^2}, \frac{1 + \lvert z \rvert^2}{1 - \lvert z \rvert^2}\right)$$

`from_disk` computes `s = z.length_squared()` and `d = 1.0 - s`, returns `None` unless `d > 0.0`, and divides $2 z_1$, $2 z_2$, and $1 + s$ by $d$.

GEO-9. `from_disk` MUST return `None` exactly when the computed $1 - \lvert z \rvert^2$ is not positive, including for NaN, because a position on or outside the unit circle is outside the model, which a renderer treats as background (step 5.2 of Section 4.1 of the architecture), and a point computed from it would be infinite or on the wrong sheet.

### 7.3. Boundary and Precision

The smallest positive value of $d = 1 - s$ is about $1.1 \times 10^{-16}$, so no result of `from_disk` overflows. Near the limit circle, the computed $d$ carries an absolute error of about $\varepsilon$, so each coordinate of the result carries a relative error of about $\varepsilon / (1 - \lvert z \rvert^2)$. No reformulation avoids this, because the input carries the lost digits.

A point at distance $r$ from the centre lies at $1 - \Theta(e^{-r})$ in the disk ([KC24], Section 8.3 of the reference). Beyond a distance of about 38, `to_disk` returns a radius within rounding of 1, which `from_disk` can reject. These limits are part of `UNV-4`, and the renderer measures their effect on an image.

### 7.4. Maps From Other Models

The renderer maps each sample of the upper half-plane, the band, or the Klein disk to the disk and then to the hyperboloid with `from_disk` (Section 5.16 of `docs/design/render.md`). Each of the three functions tests whether its position lies in the model, and returns the disk position with the Jacobian of the map, which the renderer multiplies into its screen tangents so that the border estimate sees the stretch of each model.

GEO-28. `disk_from_half_plane`, `disk_from_band`, and `disk_from_klein` MUST each return `None` exactly when the test of its section fails, which every NaN or infinite coordinate fails, and `Some` otherwise, because the renderer draws `None` as background, and the formula of a map can give a disk position inside the disk for a position outside its model, such as the band formula, which gives the centre of the disk for $(0, 4)$.

GEO-29. Each of the three functions MUST return, with the disk position, the Jacobian of its formula at the same input, with column $k$ the partial derivative in coordinate $k$, because the renderer builds its screen tangents from it, and a wrong Jacobian draws borders of the wrong width without any error.

GEO-30. The three functions MUST use the formulas of Sections 7.5 to 7.7, with the half-plane map $\eta$ of [RAT] and the band constant $\pi/4$, and no other convention, because the canonical views and the golden images of `escher-render` fix where each tile appears, and another convention turns or scales every image without any error (`DEC-75` and Section 5.10 of the architecture).

No source states the three Jacobians (Section 12). A position inside a model can give a disk position on the unit circle after rounding, or one that is not finite, near an edge of the model or far from its centre. The function returns it, because it lies in the model, and `from_disk` then returns `None` for it.

### 7.5. Half-Plane to Disk

[RAT], Exercise 4.4.4, p. 126, gives the "standard transformation" $\eta$ from $U^2$ to $B^2$ (P, stated as an exercise), and [W-METRIC] gives the same formula (S, Section 4.3 of the reference):

$$\operatorname{disk\_from\_half\_plane}(w) = \eta(w) = \frac{i w + 1}{w + i}$$

[RAT], p. 124, defines $\eta$ as the reflection in the boundary followed by the reflection in the sphere $S(e_n, \sqrt{2})$. The owner chose this map so that the picture of the half-plane sits the same way up as the picture of the disk (`DEC-75` of the architecture). Its orientation is part of the contract of the function, and no source states it (Section 12): a position directly above $i$ maps to the positive second axis, and a position beside $i$ at the same height, on the side of the positive real axis, maps to a disk position with a positive first coordinate.

The test is $w_2 > 0$ with both coordinates finite. The Jacobian is that of the complex derivative

$$c = \frac{-2}{(w + i)^2}$$

which this design states (Section 12). [BEA], Section 7.2, p. 131, shows that its own map $f(z) = (z - i)/(z + i)$ meets the scale relation $\frac{2 \lvert f'(z) \rvert}{1 - \lvert f(z) \rvert^2} = \frac{1}{\operatorname{Im} z}$ (P, Section 4.3 of the reference), and this design states that $\eta$ meets it too. The function computes $q = w + i$ once as a `num-complex` value. Its modulus is above 1 on the model, so the division cancels nothing.

### 7.6. Band to Disk

The band is the strip $\lvert \operatorname{Im} w \rvert < 1$ with the constant $4/\pi$ of Section 5.10 of the architecture. Only the code of [SYMMHUB] states the map to the disk, `band2disc` in `lib/shaders/complex.glsl.mjs`, lines 77 to 82 (P-code, Section 5.1 of the reference), which is `UNV-13`:

$$\operatorname{disk\_from\_band}(w) = \tanh\left(\frac{\pi w}{4}\right)$$

The test is $\lvert w_2 \rvert < 1$ with $w_1$ finite. The Jacobian is that of the complex derivative

$$c = \frac{\pi}{4}\left(1 - z^2\right), \qquad z = \tanh\left(\frac{\pi w}{4}\right)$$

which this design states (Section 12). Its modulus is the scale factor of [SYMMHUB], lines 94 to 100 of the same file. The function computes $z$ with `Complex::tanh` of `num-complex`, and $c$ from that $z$. Far along the band, $1 - z^2$ cancels, so the Jacobian there carries an absolute error of a few $\varepsilon$, which is a large relative error where $\lvert c \rvert$ is small.

### 7.7. Klein to Disk

The composition $\beta \circ \gamma$ of the connecting maps of [CFKP], p. 71, gives the map from the Klein model to the disk (P, Section 4.2 of the reference):

$$\operatorname{disk\_from\_klein}(s) = \frac{s}{1 + \sqrt{1 - \lvert s \rvert^2}}$$

[BEA], p. 128, states the inverse $s = 2u/(1 + \lvert u \rvert^2)$ (P). The function computes `d = 1.0 - s.length_squared()`, returns `None` unless `d > 0.0`, and then computes $r = \sqrt{d}$ and $s / (1 + r)$. The Jacobian is

$$J_{jk} = \frac{\delta_{jk}}{1 + r} + \frac{s_j s_k}{r (1 + r)^2}$$

which this design states (Section 12). Near the unit circle, $d$ cancels as in `from_disk`, so $r$ carries a relative error of about $\varepsilon / d$, and the Jacobian grows like $1/r$.

### 7.8. Ring to Disk

The function `disk_from_ring(position, period, repeats)` takes a ring position $\zeta$, the period $p$ of a repeat along the band, and the number $n$ of repeats around the ring. It returns the disk position, the Jacobian, and the number $r$ of the repeat that contains $\zeta$, from 0 for the one around the positive first axis, counterclockwise to $n - 1$. The renderer passes the plain repeat of the tiling, which can be shorter than the repeat of its colours, and uses $r$ to tell the colours apart (Section 5.41 of `docs/design/render.md`). The map is `RingToBand` of Nelson's code (Section 8.4 of `docs/research/rendering.md`), followed by the band map of Section 7.6. The function computes it in these steps:

1. Return `None` when a coordinate is not finite or $\zeta$ is 0.
2. $t = n \arg(\zeta) / (2\pi)$, $r = \operatorname{round}(t) \bmod n$, and $w_1 = p (t - \operatorname{round}(t))$.
3. $w_2 = -\frac{np}{2\pi} \ln \lvert \zeta \rvert - 1$.
4. Pass $w$ to `disk_from_band`, which returns `None` outside the ring.
5. Multiply the Jacobian by that of the complex derivative $-\frac{inp}{2\pi \zeta}$.

GEO-34. `disk_from_ring` MUST reduce $w_1$ modulo $p$ before it calls `disk_from_band`, because the hyperbolic tangent loses the point at a large $\lvert w_1 \rvert$, and a ring with many repeats would then show a seam (item 28 of Section 13.1 of `docs/research/rendering.md`).

GEO-28 to GEO-30 hold for this function too. The caller answers for $p$: the function cannot know whether the tiling has that period.

### 7.9. Bent Band and Star

The type `StarMap` holds the directions of 2 to 8 arms of equal width. With $a_i$ the conjugate of the unit complex number in the direction of arm $i$, the map from the disk to the picture is

$$f(z) = -\sum_i \bar a_i \log(1 - a_i z)$$

which is the map of item 30 of Section 13.1 of `docs/research/rendering.md` with every $c_i = 1$. Each arm has the limiting width $\pi$. Two arms give the bent band.

`StarMap::locate` inverts $f$ at a picture position $w$ and returns one of these results:

- `Inside`: The arm $i$, the value $u = 1 - a_i z$, and the Jacobian of $z$ in $w$, which is that of the complex derivative $1/f'(z)$.
- `Outside`: The certificate of item 36 was found. That no disk position then has the image $w$ is unproven (`UNV-68`).
- `Undecided`: Neither of the two was confirmed.

It works in these steps, whose formulas are in items 15, 36, and 37 of the same section:

1. Start from the arm whose direction is nearest to that of $w$, with the asymptotic guess for this arm, or with $z = w / n$ for $n$ arms, moved into the disk, where $w$ is not far enough along the arm.
2. Improve $s = \log u$ with Halley's method, a third-order form of Newton's method, with a limit on each step. When an iterate leaves the disk, go to step 3. When the method stalls, go to step 4. When it converges, go to step 5.
3. Look for the outside certificate of item 36. Start at the angle of the last iterate, moved outwards, when it lies far along an arm, and otherwise at the direction of $w$. In both cases, the start is at most halfway to the next arm. Reduce the angle to $[-\pi, \pi]$ before each evaluation. When the certificate exists, return `Outside`. Otherwise, go to step 4.
4. Follow the path of item 37. When it reaches $\mu = 0$ inside the disk, repeat step 2 from there, and return `Undecided` if that does not converge. When the path reaches the unit circle, look for the certificate there and return `Outside`. When there is none, or a correction fails, try again with a shorter step in $\mu$, and return `Undecided` when the steps become too short or too many.
5. Return `Inside` with the last $i$ and $u$, whose residual step 2 has checked under GEO-35.

During the steps, the search changes to another arm $j$ when $\lvert 1 - a_j z \rvert^2 < 0.9 \lvert u \rvert^2$. The factor keeps it from switching back and forth between two arms at nearly the same distance, so the returned arm is the nearest one or nearly so.

GEO-35. `StarMap::locate` MUST return `Inside` only when $2 \operatorname{Re} u - \lvert u \rvert^2 > 0$, $\lvert \operatorname{Im} s \rvert < \pi/2$ for the $s$ of the search, and $\lvert f(z) - w \rvert \le 64 \varepsilon (1 + \lvert w \rvert)$, and `Outside` only with the certificate, because no source states that the inverse finds the right point, and a wrong root would draw a wrong tile without any error. Without the condition on $s$, the search can drift to another branch of the logarithm, where the computed residual is tiny although $f(z)$ misses $w$ by $2\pi$. Every other outcome is `Undecided`, and so is a position with a coordinate that is not finite or with a length $\lvert w \rvert$ that overflows.

GEO-36. `StarMap::locate` MUST return $i$ and $u$, and MUST NOT return $z$ in their place, because $z$ loses the position along a long arm, and the caller could not recover it (the table of item 15).

Each call searches from scratch. It takes no start from the previous sample of the same pixel, because the window does not need the time that this would save, and a start from another pixel would break RND-3 of `docs/design/render.md`.

The limits on the steps of every search make each call end. The caller gets the point of the hyperboloid from `StarMap::point`, which computes $1 - \lvert z \rvert^2$ as $2 \operatorname{Re} u - \lvert u \rvert^2$ in the formula of Section 7.2.

The tests compare the forward map, the round trip, and the Jacobian with the reference arithmetic along the arms and near the edges. They also check `Inside` and `Outside` on both sides of the edge and against a winding number of the boundary, and require that no tested position up to 100 from the centre of the picture is `Undecided`. Section 8.7 states the accuracy.

## 8. Numerical Robustness

### 8.1. Input Outside a Domain

Only `normalize_point`, `wall_through`, `wall_meet`, `from_disk`, `disk_from_<model>`, and the functions of `StarMap` check their input, because each returns a value that a caller stores and builds on. The other functions evaluate their formula for input outside their domain, because a check would cost time in the fold.

### 8.3. Normalization Policy

GEO-11. Every function other than the two functions `normalize_point`, the three functions `wall_through`, and the three functions `wall_meet` MUST NOT divide its result by a norm, because where and how often a point or matrix is renormalized is the caller's policy, such as the fold, which renormalizes nothing (Section 9.3 of the architecture), and a hidden renormalization moves a point that the caller relies on, such as a vertex of a domain.

GEO-11 does not apply to the two functions of GEO-32, which divide a side value and return a distance. The crate has no function that renormalizes a matrix, such as `fixmatrix` of [HR] (Section 8.4 of the reference).

### 8.4. Accuracy

GEO-12. Each function MUST meet the accuracy of this table, and of the tables of Sections 8.5 to 8.7, over the stated range of inputs, because `docs/design/domain.md` sets its own tolerances on top of these, and a function that is less accurate than stated makes a correct domain fail its verification.

Each constant is at least 8 times the largest error that the tests measure against the reference arithmetic, as TEST-13 of the coding standard requires. The measurements hold on Linux, where the `f64` methods of Rust call the transcendental functions of the C library. The tables guarantee nothing outside their ranges. Functions without a module name are those of `hyperbolic`:

| Function | Range of inputs | Accuracy |
| --- | --- | --- |
| `form` | Points within distance 20 of `ORIGIN`, each multiplied by a factor in $[0.5, 2]$ | Absolute error at most $16\varepsilon \sum_i \lvert x_i y_i \rvert$ |
| `side`, triangles | The covectors $c$ of the walls of the triangles $(7, 3, 2)$, $(100, 3, 2)$, $(100, 100, 100)$, $(98, 95, 88)$, $(100, 89, 87)$, $(100, 98, 95)$, $(99, 98, 87)$, $(99, 4, 4)$, $(93, 4, 3)$, and $(100, 7, 6)$ of `docs/design/domain.md`, with each vertex and the centre of the triangle as $x$ | Absolute error at most $8\varepsilon \sum_i \lvert c_i x_i \rvert$ |
| `side`, general | Walls at distance up to 10 from `ORIGIN`, and points $x$ within distance 10 | Absolute error at most $16\varepsilon \sum_i \lvert c_i x_i \rvert$ |
| `normalize_point` | A point within distance 15 of `ORIGIN`, rounded to `f64` and multiplied by a factor in $[0.5, 2]$ | Each coordinate within $16\varepsilon \kappa \, \hat{x}_3$ of the reference value $\hat{x}$ of $x / \sqrt{-\langle x, x \rangle}$ |
| `distance` | $x$ within distance 10 of `ORIGIN`, and $y$ at a distance from $10^{-8}$ to 20 from $x$ | Within $\min(64\varepsilon (x_3 y_3 / \sinh d + d), \ 16\sqrt{\varepsilon \, x_3 y_3})$ of the reference value $d$ of $\operatorname{arcosh}(\max(1, -\langle x, y \rangle))$. Within $16\sqrt{\varepsilon \, x_3 y_3}$ when $d = 0$ |
| `distance(x, x)` | Points within distance 20 of `ORIGIN` | At least 0 and at most $32\sqrt{\varepsilon} \, x_3$ |
| `wall_distance` | Walls at distance up to 10 from `ORIGIN`. Points within distance 10 of `ORIGIN`, and points at an offset of $10^{-12}$ to 1 on either side of a point of the wall at a parameter from $-3$ to 3 along it, each multiplied by a factor in $[0.5, 2]$. Also the inputs of the row `side`, triangles | Within $32\varepsilon \left(\sum_i \lvert c_i x_i \rvert / \sqrt{q} + \sum_i x_i^2 / q\right)$ of the reference value of $\operatorname{arsinh}\left(\lvert c \cdot x \rvert / \sqrt{q}\right)$, with $q$ the reference value of $-\langle x, x \rangle$ |
| `wall_through`, orthogonality, close points | $a$ within distance 10 of `ORIGIN`, and $b$ at a distance from $10^{-5}$ to 5 from $a$ | $\lvert \langle u, a \rangle \rvert$ and $\lvert \langle u, b \rangle \rvert$ each at most $256\varepsilon K \max(a_3, b_3)$, as reference values from the exact `f64` values of $u$, $a$, and $b$. At most 136 of the 10,000 random cases of the test give `DegenerateWall` |
| `wall_through`, orthogonality, near `ORIGIN` | $a$ and $b$ within distance 3 of `ORIGIN` and at least 0.1 apart | The quantity of the row above, at most $32\varepsilon K \max(a_3, b_3)$ |
| `wall_through`, norm | The ranges of the two rows above | $\lvert \langle u, u \rangle - 1 \rvert$ at most $64\varepsilon K$, as a reference value |
| `wall_meet` | Covectors of two walls through one point within distance 10 of `ORIGIN`, or the difference of two such covectors, each multiplied by a factor in $[0.5, 2]$ | $\lvert c \cdot x \rvert$ at most $8 \varepsilon L \lvert c \rvert \lvert x \rvert$, and $\lvert e \cdot x \rvert$ at most $8 \varepsilon L \lvert e \rvert \lvert x \rvert$, as reference values from the exact `f64` values of $c$, $e$, and the result $x$, with Euclidean lengths |
| `boost` | $\lvert l \rvert \le 700$ | Each entry within a relative error of $16\varepsilon$ of the reference value of $\cosh l$ or $\sinh l$. The other five entries are exactly 0 or 1 |
| `rotation` | Angles of absolute value up to 1000 | Each entry within $10^{-14}$ of its reference value. The other five entries are exactly 0 or 1 |
| `translation` | Targets $t$ with $r$, the reference value of $\rho$ of Section 6.4, from 0.1 to 709, and the targets $(0, 0, 1)$, $(10^{-300}, 0, 1)$, and $(5 \times 10^{-324}, 0, 1)$ | Each coordinate of `translation(t) * ORIGIN` within $8\varepsilon (1 + r) \, p_3$ of the point $p$ of Section 6.4, and for the three listed targets also within $\varepsilon \lvert p_i \rvert$ |
| `translation`, off the axis | Targets $t$ with $r$ from 0.1 to 700, and points $x$ within distance 3 of `ORIGIN` | Each coordinate of `translation(t) * x` within $16\varepsilon (1 + r) \cosh r \, x_3$ of the reference value of $R^{\varphi} T^{\rho} R^{-\varphi} x$ |
| `translation`, isometry | Targets $t$ with $r$ from 0.1 to 350 | `isometry_defect(translation(t))` at most $512\varepsilon g^2$, with $g = \cosh r$ |
| `translation`, inverse | Targets $t$ with $r$ from 0.1 to 350 | Each coordinate of `inverse(translation(t)) * t` within $16\varepsilon (1 + r) \, t_3^2$ of `ORIGIN` |
| `reflection` | Unit normals $u$ of walls at distance up to 10 from `ORIGIN`. Points $x$ within distance 3 of `ORIGIN`, and points near the wall as in the row `wall_distance` | Each coordinate of `reflection(u) * x` within $16\varepsilon \sigma_i$ of the reference value of $x - 2\langle u, x \rangle u$ |
| `reflection`, normal | The unit normals of the row above | Each coordinate of `reflection(u) * u` within $32\varepsilon \lvert u_i \rvert (1 + 2\sum_j u_j^2)$ of $-u_i$ |
| `inverse` | Any matrix | Exact relative to the input, and `inverse(inverse(m))` is bit for bit $m$ |
| `inverse`, product | Products $m$ of one to three factors, each a boost of length at most 2, a rotation, or the reflection in the wall through two points within distance 3 of `ORIGIN` | Each entry of `inverse(m) * m` within $10^{-11} \mu^2$ of the identity |
| `isometry_defect` | The products of the row above | At most $10^{-11} \mu^2$ |
| `isometry_defect`, longer boosts | The products of the row above, with boosts of length at most 5 | At most $512\varepsilon g^2$ |
| `to_disk` | Points within distance 38 of `ORIGIN` | Each coordinate within $8\varepsilon$ times the absolute value of its reference value |
| `from_disk` | Positions $z$ with $1 - \lvert z \rvert$ from $10^{-12}$ to 1 | Each coordinate within a relative error of $8\varepsilon / (1 - \lvert z \rvert^2)$ |
| `from_disk` then `to_disk` | The positions of the row above | Each coordinate within $8\varepsilon$ absolute |
| `to_disk` then `from_disk` | Points within distance 12 of `ORIGIN` | Each coordinate within $32\varepsilon \, x_3^2$ absolute |

These points explain the ranges:

- `normalize_point` has no stated accuracy beyond distance 15, where it may return `NotAPoint` for the vector of a point, because the computed $q$ of a rounded point can be non-positive.
- `wall_through` has no stated accuracy for points less than $10^{-5}$ apart, because the largest error there grew with each new sample. It returns a finite vector or `DegenerateWall`.
- The first form of the bound of `distance` carries the term $d$, because without it the margin fell below 8 for points about 10 from `ORIGIN`.
- `rotation` accepts any finite angle, but the 256-bit reference cannot reduce a larger one accurately enough to test it.
- The vertices of the triangles of `docs/design/domain.md` leave the hyperboloid by a small amount near the order limit, outside some of these ranges (Section 9.1 of that document). The tests hold `side`, `distance`, `wall_through`, `translation`, and `reflection` to their rows on such triangles. They do not measure `normalize_point` on the sums of their vertices, or `isometry_defect` on their pairings.
- The renderer applies `from_disk` and the pairings outside these ranges, up to the rim of the disk, and states its own end-to-end bounds (Section 6.4 of `docs/design/render.md`).

### 8.5. Accuracy of the Module `euclidean`

A point "within 64" is a Euclidean point at a distance of at most 64 from `euclidean::ORIGIN`. Each quantity is a reference value from the exact `f64` values, and $\lvert p \rvert$ and $\lvert q \rvert$ are the lengths of the first two coordinates:

| Function | Range of inputs | Accuracy |
| --- | --- | --- |
| `euclidean::reflection` | Line covectors with $\lvert t \rvert \le 64$, and points within 64 | Each coordinate of `euclidean::reflection(c) * x` within $16\varepsilon \sigma_i$ of $\rho$ of [RAT] (4.1.1), with $u = (c_1, c_2, 0)$ |
| `euclidean::reflection`, isometry | The covectors of the row above | `euclidean::isometry_defect(euclidean::reflection(c))` at most $32\varepsilon$ |
| `euclidean::wall_through`, orthogonality | Pairs of points within 64, from 0.1 to 128 apart | $\lvert c \cdot p \rvert$ and $\lvert c \cdot q \rvert$ each at most $8\varepsilon (1 + \lvert p \rvert + \lvert q \rvert + \lvert p \rvert \lvert q \rvert / \lvert p - q \rvert)$ |
| `euclidean::wall_through`, norm | The pairs of the row above | $\lvert c_1^2 + c_2^2 - 1 \rvert$ at most $32\varepsilon$ |
| `euclidean::distance` | The pairs of the row above | A relative error of at most $16\varepsilon$ against $\lvert p - q \rvert$ |
| `euclidean::wall_distance` | The covectors and points of the row `euclidean::reflection` | Within $8\varepsilon \sum_i \lvert c_i x_i \rvert$ of the reference value of $\lvert c \cdot x \rvert$ |
| `euclidean::wall_meet` | Covectors of two lines through one point within 64, or the difference of two such covectors, each multiplied by a factor in $[0.5, 2]$ | The bound of the row `wall_meet` of Section 8.4 |

The row `rotation` of Section 8.4 states the accuracy of `euclidean::rotation` and of `spherical::rotation`.

### 8.6. Accuracy of the Module `spherical`

$d$ is the reference value of $\arccos(x \cdot y)$ for the exact inputs, and $\sigma_i$ is that of Section 2.1 with the covector $c = u$. Sphere points and great-circle normals are drawn uniformly on the sphere and rounded to `f64`, unless a row restricts them:

| Function | Range of inputs | Accuracy |
| --- | --- | --- |
| `spherical::side` | Great-circle normals $u$ and sphere points $x$, and the normals, vertices, and centres of the spherical domains of `docs/design/domain.md` | Absolute error at most $16\varepsilon \sum_i \lvert u_i x_i \rvert$ |
| `spherical::normalize_point` | Sphere points multiplied by a factor in $[0.5, 2]$, and sums of two and of three sphere points that are at least $10^{-3}$ from the zero vector | Each coordinate within $16\varepsilon$ of the reference value of $v / \sqrt{v \cdot v}$ |
| `spherical::distance` | Pairs at a distance from $10^{-3}$ to $\pi - 10^{-3}$ | Within $16\varepsilon / \sin d$ of $d$ |
| `spherical::distance(x, x)` | Sphere points | At least 0 and at most $32\sqrt{\varepsilon}$ |
| `spherical::wall_distance` | Points at a distance from $10^{-12}$ to $\pi/2 - 10^{-3}$ from the great circle on either side, each multiplied by a factor in $[0.5, 2]$. Also the inputs of the spherical domains of the row `spherical::side` | Within $32\varepsilon / \cos d$ of the reference value $d$ of $\arcsin\left(\lvert u \cdot x \rvert / \sqrt{x \cdot x}\right)$ |
| `spherical::wall_through`, orthogonality | The pairs of the row `spherical::distance` | $\lvert u \cdot a \rvert$ and $\lvert u \cdot b \rvert$ each at most $8\varepsilon / \sin d$ |
| `spherical::wall_through`, norm | The pairs of the row `spherical::distance` | $\lvert u \cdot u - 1 \rvert$ at most $32\varepsilon$ |
| `spherical::wall_meet` | Two great-circle normals through one sphere point, or the difference of two such normals, each multiplied by a factor in $[0.5, 2]$ | The bound of the row `wall_meet` of Section 8.4 |
| `spherical::boost` | Angles of absolute value up to 1000 | Each entry within $10^{-14}$ of the reference value of $\cos\alpha$ or $\pm\sin\alpha$. The other five entries are exactly 0 or 1 |
| `spherical::translation` | Sphere points $t$, including those near `spherical::ORIGIN` and its negation | Each coordinate of `translation(t) * ORIGIN` within $16\varepsilon$ of the reference value of $t / \lvert t \rvert$ |
| `spherical::translation`, off the axis | The targets of the row above, and sphere points $x$ | Each coordinate of `translation(t) * x` within $32\varepsilon$ of the reference value of $R^{\varphi} T^{\rho} R^{-\varphi} x$ |
| `spherical::translation`, isometry | The targets of the row `spherical::translation` | `spherical::isometry_defect(translation(t))` at most $32\varepsilon$ |
| `spherical::reflection` | Great-circle normals $u$, and sphere points $x$, including points at an offset of $10^{-12}$ to 1 on either side of the great circle | Each coordinate of `reflection(u) * x` within $16\varepsilon \sigma_i$ of the reference value of $x - 2 (u \cdot x) u$ |
| `spherical::reflection`, isometry | Great-circle normals | `spherical::isometry_defect(reflection(u))` at most $64\varepsilon$ |
| `spherical::isometry_defect` | Products of one to three factors, each a boost or a rotation by an angle in $[-10, 10]$, or a reflection in the great circle through a pair of the row `spherical::distance` | At most $128\varepsilon$ |
| `spherical::inverse` | Any matrix | Exact relative to the input, and `inverse(inverse(m))` is bit for bit $m$ |

`spherical::wall_through` has no stated accuracy for two points less than $10^{-3}$ apart or less than $10^{-3}$ from antipodal, and `spherical::wall_distance` none for a point less than $10^{-3}$ from a pole of its great circle.

### 8.7. Accuracy of the Model Maps

GEO-12 applies to each row, because the renderer builds the point and the screen tangents of every sample of a model from these results. The range of every row is the model set: the images in each model of the disk positions $z$ with $1 - \lvert z \rvert$ from $10^{-6}$ to 1, the range of accuracy of the renderer (Section 6.4 of `docs/design/render.md`). $m$ is the largest absolute entry of the reference Jacobian:

| Function | Accuracy |
| --- | --- |
| `disk_from_half_plane`, position | Each coordinate within $16\varepsilon$ of the reference value of $(i w + 1)/(w + i)$ |
| `disk_from_half_plane`, Jacobian | Each entry within $32\varepsilon m$ of its reference value |
| `disk_from_band`, position | Each coordinate within $16\varepsilon$ of the reference value of $\tanh(\pi w / 4)$ |
| `disk_from_band`, Jacobian | Each entry within $32\varepsilon$ of its reference value, an absolute bound, because $1 - z^2$ cancels where $\lvert c \rvert$ is small |
| `disk_from_klein`, position | Each coordinate within $8\varepsilon / \sqrt{1 - \lvert s \rvert^2}$ of the reference value of Section 7.7 |
| `disk_from_klein`, Jacobian | Each entry within $16\varepsilon m / (1 - \lvert s \rvert^2)$ of its reference value |
| Round trip, each of the three maps | The disk position that the function returns, within $16\varepsilon / (1 - \lvert z \rvert)$ of the disk position $z$ from which the model position was computed |

`disk_from_ring` has a range of its own: 1 to 40 repeats, a period from 0.2 to 9, and $\lvert w_2 \rvert \le 0.99$. There, each coordinate of the position lies within $10^{-12}$ of its reference value, and each entry of the Jacobian within $10^{-10} m$.

`StarMap` has the range of Section 5.42 of `docs/design/render.md`: stars of 3 to 8 equally spaced arms and bent bands at whole angles from 30 to 180 degrees, with the points up to the distance 11 from the centre. `locate` gets the rounded picture position $w$ of a disk position $z$ and returns $i$ and $u$, which give the disk position $z'$. All quantities are reference values: $q = 1 + \lvert f(z) \rvert$, $\delta = 1 - \lvert z \rvert^2$, $\delta' = 1 - \lvert z' \rvert^2$, and the scale factor $\lambda = 2/(\delta \lvert f'(z) \rvert)$. The Jacobian is written as its complex derivative $c$:

| Result | Accuracy |
| --- | --- |
| `StarMap::position` | For $i$ and $u$, within $32\varepsilon q$ of $f(z')$ |
| `StarMap::locate`, residual | $\lvert f(z') - w \rvert$ at most $64\varepsilon q$ |
| `StarMap::point` | For $i$ and $u$, each coordinate within $32\varepsilon \, x_3 \lvert u \rvert / \delta'$ of the reference value of the point $x$ of $z'$ |
| `StarMap::locate`, distance | $z'$ at most the hyperbolic distance $64\varepsilon q \lambda$ from $z$ |
| `StarMap::locate`, Jacobian | $\lvert c f'(z) - 1 \rvert$ at most $32\varepsilon (1 + q \lambda)$ |
| `StarMap::locate`, scale factor | $2 \lvert c \rvert / \delta'$ within a relative error of $64\varepsilon (1 + q \lambda)$ of $\lambda$ |

The renderer reaches model positions outside the model set and states its own bounds there (Section 6.12 of `docs/design/render.md`).

## 9. Errors

### 9.1. Structure

GEO-13. The crate MUST implement `Error` as ERR-1 of the coding standard requires, as an opaque struct that carries the operation that failed, with `kind()` returning a `Copy`, `#[non_exhaustive]` `ErrorKind`, because callers match on the kind, never on the text.

`Error` holds the operation as a `&'static str` and a private detail enum, from which `kind()` computes the kind. No error has a source, and no `glam` type and no input value appears in it (ERR-2 of the coding standard). `from_disk` and `disk_from_<model>` return an `Option` and not a `Result`, because a position outside the model is a normal outcome of every image. `StarMap::locate` returns a `StarPosition` for the same reason.

### 9.2. Kinds and Text

GEO-14. `Display` for `Error` MUST be the text of this table, because `escher-domain` carries the error as the `source()` of its own, and `escher-cli` prints that chain.

| Kind | Returned by | `Display` text |
| --- | --- | --- |
| `NotAPoint` | `hyperbolic::normalize_point` | `cannot normalize point: the vector is not timelike with a positive last coordinate` |
| `NotAPoint` | `spherical::normalize_point` | `cannot normalize point: the vector has no finite, positive length` |
| `DegenerateWall` | Each `wall_through` | `cannot find wall through two points: the points do not span a wall` |
| `DegenerateWall` | Each `wall_meet` | `cannot find point where two walls meet: the walls do not meet in a point` |
| `InvalidArms` | `StarMap::new` | `cannot make map of star: the arms do not have 2 to 8 finite directions at least 1e-5 radians apart` |

## 10. Testing

### 10.1. Tests

| Layer | Oracle | What it catches |
| --- | --- | --- |
| Reference arithmetic | Each row of Sections 8.4 to 8.7 against Section 10.2. "Walls meet" evaluates the two side values and the norm of each `wall_meet`. "Distance by minimization" compares each formula of Section 5.6 with the smallest distance from the point to the points of the wall. Central differences check each Jacobian | A wrong formula or convention, a lost digit, a wrong Jacobian, and a distance form that is not the distance to the wall |
| Property tests and sweeps | Relations that hold in exact arithmetic, such as involutions, preserved forms and distances, products of reflections, round trips, and the scale relations of Sections 7.5 and 7.6 | A formula that holds on the reference inputs but breaks a law elsewhere in its range |
| Exact cases | Values that IEEE 754 arithmetic gives exactly, and the orientation of each model map | A wrong sign, a wrong constant, and a special case that rounds |
| Failure paths and any input | The errors and `None` results of Sections 5, 7, and 9.2, and GEO-2 on arbitrary bit patterns | A missing check, a panic, and a changed text |

The tolerance for a point of a wall in the property tests carries a term in $K \max(a_3, b_3)$, because the points lie on the wall only to within the error of `wall_through`.

### 10.2. Reference Arithmetic

The reference arithmetic uses `astro-float-num` (Section 11) at 256 bits, rounding to nearest with ties to even. The shared core, with the complex arithmetic and the maps of the models and their inverses, comes from the test support crate `escher-reference` (Section 7.1 of the architecture).

GEO-15. The test module `reference` MUST implement each formula componentwise from the reference, in the high-precision type, and MUST call no function of this crate and none of `glam`, because shared code would share a transcription error with the code under test.

- Precision: the largest amplification of an error is about $5 \times 10^{11}$, of $1 / (1 - \lvert z \rvert^2)$ at radius $1 - 10^{-12}$, which leaves more than 60 correct digits.
- Comparison: `astro-float-num` has no public conversion to `f64`, so a test converts each `f64` result into the high-precision type, which is exact, and compares there.
- Model maps: `escher-reference` maps a disk position $\zeta$ to the half-plane by $(\zeta + i)/(i \zeta + 1)$ of [W-MOBIUS] (S, Section 4.3 of the reference), to the band by $\frac{4}{\pi} \operatorname{artanh} \zeta$ of [B2] and [B3], evaluated as $\frac{2}{\pi}\left(\log(1 + \zeta) - \log(1 - \zeta)\right)$ by the rule of [B1] (P, Section 5.1 of the reference), and to the Klein model by $2\zeta/(1 + \lvert \zeta \rvert^2)$ of [BEA], p. 128 (P).
- Minimization: a reference isometry carries the standard wall of the normal $(1, 0, 0)$, whose points are $(0, \sinh s, \cosh s)$, $(0, s, 1)$, or $(0, \sin s, \cos s)$. The test scans a quantity that increases with the distance over $s$, refines it by golden-section search, and computes the distance only there. It uses neither the formula under test nor any function of this crate.

## 11. Dependencies

GEO-18. The crate MUST declare `glam`, `thiserror`, and `num-complex` as its only normal dependencies, MUST NOT re-export `glam` or `num-complex`, and MUST NOT put a type of `num-complex` in a public signature, because each further dependency adds build time, licence obligations, and supply-chain risk (DEP-2 of the coding standard), a re-export would be a second path to the `glam` types (API-10), and a `num-complex` type in a signature would make it a public dependency with the obligations of DEP-3.

| Dependency | Kind | Features | Why |
| --- | --- | --- | --- |
| `glam` | Normal, public | `default-features = false`, with `std` and `float-types` | The vector and matrix types (`DEC-4`). The default features add integer and size types, which nothing uses |
| `thiserror` | Normal | Default | Derives `Display` and `std::error::Error` |
| `num-complex` | Normal, private | `default-features = false`, with `std` | The complex arithmetic of Section 7 and the complex hyperbolic tangent of Section 7.6. A hand-written tangent needs a formula that no research document states |
| `proptest` | Dev | The workspace entry | The property tests |
| `astro-float-num` | Dev | `default-features = false`, with `std` | The reference arithmetic |
| `escher-reference` | Dev | None | The shared core of the reference arithmetic |

`glam` is a public dependency under DEP-3 of the coding standard, with the consequences that Section 3.5 of the architecture states. With these features it computes `dot`, `cross`, and matrix products with plain multiplications and additions, with no fused multiply-add, which the exact cases rely on.

`DEC-3` names the crate `astro-float`. This design uses `astro-float-num`, the number crate of the same project, because the macro crate of `astro-float` pulls `syn` 1, which the dependency policy rejects as a duplicate (TOOL-26 of `docs/design/tooling.md`). The root `Cargo.toml` builds `astro-float-num` with `opt-level = 3` in the `dev` profile, because the reference tests are slow without it.

## 12. Unverified Statements

PLAN-3 of the plan requires this list. Each row names an unverified statement of Section 7 of the plan that the code relies on, or a statement without a label there:

| Label | What the code relies on | Relied on in | What the code does |
| --- | --- | --- | --- |
| `UNV-26` | The normal through two points with the time coordinate last, $w = J(a \times b)$, where [RAT] states the Lorentzian cross product with the time coordinate first (Section 7.4 of the reference). Also the Euclidean reflection of [RAT] (4.1.1) as a matrix on the plane $x_3 = 1$. The part of `UNV-26` on normals and the corner angle is not used here | 5.3, 6.6 | Uses the formula of the normal only to compute a candidate. The tests check the three properties of Section 5.3 on the result, and compare the Euclidean reflection of points with (4.1.1) |
| None | The line through two points as a normalized cross product, item 24 of Section 15.1 of the reference | 5.4 | Uses the formula only to compute a candidate. The tests check the three properties of Section 5.4 on the result |
| This design | The point where two walls meet as the cross product of their covectors, normalized onto the hyperboloid or the sphere or divided by its last coordinate | 5.7 | Uses the formula only to compute a candidate. "Walls meet" checks the side values and the norm of the result |
| `UNV-25` | Correct rounding of the reference-arithmetic crate, in tests only | 10.2 | Works at 256 bits against tolerances of a few multiples of $\varepsilon$, so a wrong last bit of the reference cannot change a verdict. The self-check of `escher-reference` checks the precision and rounding arguments. Item 2 of Section 13.3 asks the owner whether a comparison with the MPFR library closes it |
| `UNV-4` | The precision of the disk map near the limit circle, and of the band and Klein maps near the edges of their models | 7.3, 7.6, 7.7, 8.4, 8.7 | States each loss and bounds it on the range of its row. The renderer measures the effect on an image |
| `UNV-13` | The map from the band to the disk, $\tanh(\pi w / 4)$, which only the code of [SYMMHUB] states (item 14 of Section 13.1 of `docs/research/rendering.md`). The other parts of the label are the choice of the half-plane map, which the owner made in `DEC-75`, and the band metric, which is not used | 7.6 | The round trip of Section 8.7 checks it against the forward map of [B2] and [B3], and the modulus of its Jacobian against the scale factor of [SYMMHUB] |
| `UNV-66` | The map of the ring and its period | 7.8 | Reduces modulo the period. The tests compare the formula with the reference arithmetic, and those of `escher-render` check the seam |
| `UNV-67`, `UNV-68` | The map of the bent band and the star is one-to-one with the stated arms, and its inverse, the outside certificate, and the path find the right answer | 7.9 | GEO-35 checks each result. The numerical checks of items 15, 30, 36, and 37 of Section 13.1 of `docs/research/rendering.md` found no counterexample beyond rounding at the edge. If the map were not one-to-one, a position could still give the wrong one of two points |
| `UNV-14` | The distance from a point to a wall on the hyperboloid as $\operatorname{arsinh}\left(\lvert \langle x, u \rangle \rvert / \sqrt{-\langle x, x \rangle}\right)$ for a unit normal $u$, with the time coordinate last, which equation (3.2.8) of [RAT] states with the time coordinate first and the norms of both vectors (item 3 of Section 15.1 of the reference). It also reads the norm $\lvert\lvert\lvert x \rvert\rvert\rvert$ of [RAT] as $\sqrt{-\langle x, x \rangle}$, which neither research document defines. The distance to a great circle as $\arcsin\left(\lvert u \cdot x \rvert / \sqrt{x \cdot x}\right)$, which item 10 of Section 13.1 of `docs/research/rendering.md` states for unit vectors. The form in the disk of item 8 of that section is not used | 5.6 | "Distance by minimization" checks both formulas, and the unit test `intrinsic_border_of_the_imaginary_axis_is_the_wedge_of_its_equidistant_curves` of `escher-render` compares the hyperbolic border with equation (7.20.3) of [BEA] |
| This design | The distance from a Euclidean point $p$ to the line $P(a, t)$ as $\lvert a \cdot p - t \rvert$ | 5.6 | "Distance by minimization" checks it |
| This design | The minimization of Section 10.2: the curves are the whole standard wall of each module, a reference isometry carries a wall with its normal or covector, each quantity that the scan minimizes increases with the distance, and the scan with its refinement finds the minimum, in the tests only | 10.2 | The comparison checks the minimization and each formula together, so it pins a formula only together with this statement |
| This design | The Jacobians of Sections 7.5 to 7.7, as derivatives of their formulas, and the columns $(a, b)$ and $(-b, a)$ of the Jacobian of a holomorphic map with the complex derivative $a + ib$ | 2.1, 7.5, 7.6, 7.7 | The tests compare each Jacobian with central differences, and the moduli with the scale factor of [SYMMHUB] and the relation of the next row |
| This design | That $\eta$ meets the scale relation $\frac{2 \lvert c \rvert}{1 - \lvert \eta(w) \rvert^2} = \frac{1}{w_2}$, which [BEA] states for its own map $(w - i)/(w + i)$ | 7.5 | The property tests assert the relation on the model set |
| This design | The orientation of $\eta$ that Section 7.5 states | 7.5 | A unit test asserts both cases |
| This design | That $(\zeta + i)/(i \zeta + 1)$ of [W-MOBIUS], whose direction the reference does not record, is the inverse of $\eta$, in the tests only | 10.2 | The reference tests also compare `disk_from_half_plane` with $\eta$ directly, so a round trip that fails while that comparison passes shows a wrong inverse |
| This design | The formulas of the reference arithmetic for the complex functions of the band, in the tests only: $\sinh(x + iy) = \sinh x \cos y + i \cosh x \sin y$, $\cosh(x + iy) = \cosh x \cos y + i \sinh x \sin y$, $\tanh$ as their quotient, and $\log w = \frac{1}{2} \ln \lvert w \rvert^2 + i \arctan(w_2 / w_1)$ for $w_1 > 0$ | 8.7, 10.2 | The tests compare the tangent of `num-complex` with the reference tangent and run the round trip through the reference logarithm, so a wrong formula on either side fails |

## 13. Assumptions and Points for the Owner

### 13.1. Assumptions

These readings of this design rest on no sentence of a source. A reference test checks each:

- The reflection of [DAVIS] (6.6) holds with the time-last form of this project. A reading of [DAVIS] that records its convention would settle it.
- `hyperbolic::translation(t)` maps `ORIGIN` to the point with the spatial coordinates of $t$. The reference states the product $R(\varphi) T(\theta) R(-\varphi)$ only in the $SU(1,1)$ form of [HT], equation 16, with the half distance (Section 7.2 of the reference). A source that states the composition on the hyperboloid would settle it.
- `spherical::translation(t)` maps `spherical::ORIGIN` to the sphere point on the ray of $t$. [KC24] states the factors and not their product on the sphere (item 27 of Section 15.1 of the reference). A source that states the composition on the sphere, or a Lean proof, would settle it.

### 13.3. Points for the Owner

None of these blocks the crate. Each states what the design does until the owner decides, and the alternative:

1. `astro-float-num` in place of the `astro-float` of `DEC-3` (Section 11). The alternative is a `skip` entry for `syn` 1 in `deny.toml`, which TOOL-26 of `docs/design/tooling.md` allows with a reason.
2. The comparison for `UNV-25`. The design treats one comparison of six values with the MPFR library, called through its C interface from outside the repository, as the comparison that the plan asks for. If the owner requires another tool, such as `rug`, `UNV-25` stays open.
3. The derivative of `from_disk` stays in `escher-render` (Section 5.2 of `docs/design/render.md`), so that the images of the disk keep their bytes. The alternative is a function of this crate.
4. `wall_through` states no accuracy for points less than $10^{-5}$ apart (Section 8.4). The alternative is a form for close points, if a caller needs one.
5. `astro-float-num` is built with `opt-level = 3` in the `dev` profile (Section 11). The alternative is to build it unoptimized.
6. The Euclidean plane is the affine plane $x_3 = 1$ (Section 4.5). The alternative is a `DVec2` point with a `DMat2` and `DVec2` pair for an isometry, which needs a second fold, side type, and border test.
7. The module `euclidean` has no `form`, `inverse`, or `normalize_point`. The alternative is every name of `hyperbolic` that has a Euclidean counterpart.
8. `euclidean::wall_through` uses a formula without a source and tests the result (Section 5.4). The alternative is to wait for a source or a Lean proof, which would block the Euclidean domains.
9. The sphere is unit vectors with orthogonal matrices (Section 4.6). The alternative is unit quaternions for the isometries (Section 11.1 of the reference), which needs a second fold.
10. The module `spherical` has no `form`, `covector`, model map, or rotation about a general axis. The alternative is every name of `hyperbolic` that has a spherical counterpart, or a public rotation about any axis.
11. $T^\alpha$ of [KC24] is named `boost` on the sphere too, so that a construction changes only the module path. The alternative is a name without the hyperbolic sense, such as `shift`.

## 16. References

### 16.1. Normative References

- [RFC2119] Bradner, S., "Key words for use in RFCs to Indicate Requirement Levels", BCP 14, RFC 2119, March 1997, <https://www.rfc-editor.org/info/rfc2119>.
- [RFC8174] Leiba, B., "Ambiguity of Uppercase vs Lowercase in RFC 2119 Key Words", BCP 14, RFC 8174, May 2017, <https://www.rfc-editor.org/info/rfc8174>.

### 16.2. Informative References

The tags [B1], [B2], [B3], [BEA], [CFKP], [CS], [DAVIS], [DUN86], [HR], [HT], [KC24], [RAT], and [SYMMHUB] resolve to Section 16.1 of `docs/research/geometry-models.md`, and [W-AFFINE], [W-METRIC], and [W-MOBIUS] to its Section 16.3.
