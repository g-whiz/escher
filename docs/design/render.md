# Render Design

| Field | Value |
| --- | --- |
| Status | Living document |
| Date | 2026-12-27 |
| Applies to | `crates/escher-render` |

## 1. Scope

This document specifies the crate `escher-render`, which turns every `FundamentalDomain` that `escher-domain` builds into 8-bit sRGB pixels. It draws a hyperbolic domain in the Poincare disk, the half-plane, the band, the Klein disk, or the ring, a Euclidean domain in the plane, and a spherical domain as a lit ball. It also draws the polygon masks and face masks on which a user paints, decodes PNG and JPEG images for fills, and encodes PNG files in memory. Section 4 of the domain design lists the domains with their limits.

A caller that renders, such as a user interface, needs Section 3.1 for the public interface, Section 3.2 for the bands of rows, Section 4.1 for the options, Sections 5.1, 5.8, 5.9, and 5.16 for the projections, Sections 5.34 and 5.38 for the view and its movements, Section 5.20 for the placement of an image, and Section 5.39 for what lies at a position.

The command line owns its options, the split into bands, and every file (the command-line design), and `escher-scene` the parsing of colours, the default colours, and the choice of a colouring or an arrangement (`docs/design/scene.md`). `escher-geometry` owns the isometries, the model maps, and the wall distances, `escher-domain` the domains, and `escher-group` the search of colourings and arrangements. Section 4 of `docs/design/roadmap.md` lists what comes later, such as analytic antialiasing.

## 2. Requirements Language

Best Current Practice (BCP) 14 defines the key words in this section.

The key words "MUST", "MUST NOT", "REQUIRED", "SHALL", "SHALL NOT", "SHOULD", "SHOULD NOT", "RECOMMENDED", "NOT RECOMMENDED", "MAY", and "OPTIONAL" in this document are to be interpreted as described in BCP 14 [RFC2119] [RFC8174] when, and only when, they appear in all capitals, as shown here.

### 2.1. Terminology

This document uses the terms of Section 2.2 of `docs/writing-documentation.md`, of Section 2.1 of `docs/design/architecture.md`, and of Section 2.1 of `docs/design/geometry.md`. It cites these documents by short names:

| Document | Short name |
| --- | --- |
| `docs/design/architecture.md` | the architecture |
| `docs/design/poc-plan.md` | the plan |
| `docs/design/geometry.md` | the geometry design |
| `docs/design/domain.md` | the domain design |
| `docs/design/cli.md` | the command-line design |
| `docs/design/group.md` | the group design |
| `docs/research/rendering.md` | the rendering reference |
| `docs/research/colourings.md` | the colourings reference |
| `docs/research/geometry-models.md` | the geometry reference |
| `docs/research/fundamental-domains.md` | the domain reference |
| `docs/research/rust-ecosystem.md` | the ecosystem survey |
| `docs/rust-coding-standards.md` | the coding standard |

A function written as `hyperbolic::name`, `euclidean::name`, or `spherical::name` is the function of that name in that module of `escher-geometry`.

Samples and views:

- band: A run of whole rows of the image, which `render_rows` fills. The hyperbolic model of the same name is always called the band model or named beside the other models.
- sample grid: The $n$ by $n$ grid of samples in each pixel, with $n$ the option `samples`.
- screen tangents: The vectors $T_1$ and $T_2$, the change of the point of the linear model for a step of one pixel along each axis of the screen. The fold carries them with the point.
- hyperbolic model: The variant of `HyperbolicModel` in which a hyperbolic domain is drawn (Section 5.16).
- viewing matrix: The rotation $V$ that turns the ball (Section 5.9).
- view: The part of the tiling that an image shows, with its turn and magnification. The public type `View` holds one.
- screen map: The private map from the screen position of a sample to its point of the linear model and its screen tangents.
- canonical view: The view of Section 5.1, 5.8, 5.9, or 5.16, by the geometry and the hyperbolic model, with the centre of the domain at the centre of the image and, on the ball, no viewing rotation (`DEC-12`, `DEC-76`).
- home view: `View::HOME`, which gives the canonical view.
- centre corner: The vertex $V_k$ that the option `centre` names by its position $k$ in `vertices()`, counted from 0.
- centred view: The canonical view composed with the placement isometry that maps the origin to the centre corner (Section 5.34).
- pan limit: The largest distance of the centre of a view from the origin that a movement of the view allows (Section 5.38).
- placed point: The point of a sample after the placement isometry, which enters the fold.
- outside sample: A sample of a hyperbolic domain whose model position or disk position the map to the hyperboloid rejects (Sections 5.2 and 5.16), or a sample on or outside the rim of the ball (Section 5.9).
- rim distance: The distance $(1 - \lvert z \rvert) / h$ in pixels from a sample at the ball position $z$ to the rim of the ball.

Fold and border:

- side value: The dot product $f_i = c_i \cdot x$ of the covector $c_i$ of side $i$ and the folded point $x$.
- point size: The quantity $\lambda(x)$: $x_3$ for a hyperbolic or Euclidean domain, and $\max_j \lvert x_j \rvert$ for a spherical domain.
- tolerance scale: $\sigma_i = \sum_j \lvert c_{ij} \rvert$ for the covector of side $i$.
- tolerance constant: The constant $\tau$ of the side test (Section 6.2).
- step, reversal: One application of a pairing by the fold, and a step whose pairing reverses orientation.
- parity: The number of reversals of a fold modulo 2.
- converged, unconverged: The two results of the fold (Section 5.3).
- side sequence: The indexes of the sides that one fold applies, in fold order.
- gradient size: The change $g_i$ of the side value per pixel (Section 5.4).
- half width: Half the border width, in the border unit.
- border unit, intrinsic unit: The unit of the border width, `BorderUnit::Pixels` or `BorderUnit::Intrinsic`. The intrinsic unit is the metric of curvature $-1$, the Euclidean unit of `DEC-17`, or the radian of the unit sphere.
- border sample: A converged sample that the border test of its fill and border unit places on a border (Sections 5.4, 5.17, and 5.26).
- radius band $k$: The disk positions with $\lvert z \rvert = 1 - 10^{-k}$, for $k$ from 1 to 6.
- range of accuracy: The samples for which Section 6 states bounds.

Domains:

- reflection domain: A domain whose every side has the kind `Mirror`.
- rotation domain: The double of a reflection domain that `escher-domain` builds for a signature without reflections, such as `732`. No side of it has the kind `Mirror`. `o`, `xx`, and a skewed `2222` are wallpaper domains instead.
- starred signature: The signature of the reflection domain of a rotation domain, such as `*732` for `732`.
- doubled wall: The wall of side 1 of the reflection domain, across which it is doubled.
- reflection polygon: The domain of a compact hyperbolic `*p1...pn` with 4 to 8 corners.
- wallpaper domain: The domain of `o`, `**`, `xx`, `*x`, `22*`, `22x`, `2*22`, `4*2`, or `3*3`, or of `2222` at any `skew`.
- rectangular groups: `**`, `xx`, `*x`, `22*`, `22x`, and `2*22`.
- spherical group domain: The domain of `3*2`, `2*n`, `n*`, `nx`, `*`, `x`, or `1`.
- rotary reflection: A rotation about an axis followed by the reflection in the plane through the centre perpendicular to it. The antipodal map is one. It reverses orientation.
- polygon, wallpaper, and spherical group domain set: The domains of `POLYGON_DOMAINS`, `WALLPAPER_DOMAINS`, and `SPHERICAL_GROUP_DOMAINS` in `crates/escher-render/tests/render/golden_images.rs`. The polygon domain set also holds the rotation domains of its polygons that the module lists.

Colourings and masks:

- side presentation, coset colour: The group presentation with one generator for each side, and the coset number that `colour_of` gives for a side sequence (GRP-38 of the group design).
- paint: The fill of one coset or picture, `Paint::Solid`, `Paint::Image`, or `Paint::Placed`. The last two are image fills.
- picture placement: The offset, angle, and scale by which `Paint::Placed` moves its image under the mask polygon or flat face polygon (Section 5.20).
- reversal parity colouring: The colouring with two colours in which side $i$ moves coset 0 exactly when it reverses orientation.
- mask polygon: The flat convex polygon $P$ that stands for the domain (Section 5.22). Edge $j$ runs from vertex $j - 1$ to vertex $j$ and stands for side $j$.
- mask map: The map $M$ from the domain onto its mask polygon (Section 5.23).
- mask placement: The scale and offset that put a flat polygon in an image (Section 5.19).
- meet: Edge $j$ of colour $a$ meets edge $p$ of colour $b$ when some tile of colour $a$ has, across its side $j$, a tile of colour $b$ whose side $p$ lies there, with $p$ the partner of $j$.
- seam class: A class of the smallest equivalence on the pairs (colour, side) under which two edges that meet are equivalent.
- code colour, mark: The border colour of a seam class, and the black part of a border at the marked end of an edge (Section 5.19).
- polygon mask: The image of one colour that `Masks` draws.

Wythoff constructions and whole faces:

- marks, active mirror: The three on or off values of a construction, one for each corner, and a side whose mark is on (Section 5.24).
- generator point $G$, perpendicular $q_j$, foot $F_j$: The points and walls of Section 5.24.
- face type: A corner of the triangle that has a face.
- regular construction: The marks `010` or `100` on `*pq2` with $p \ge q \ge 3$ (Section 5.29).
- construction with several face types: A construction that `Wythoff::new` accepts with two or three face types.
- reference face: The face $P$ centred at the face corner of a regular construction, or $P_k$ centred at vertex $k$ for each type.
- stabilizer: The group of the elements that map a reference face onto itself.
- arrangement: A colouring in whose coset table no stabilizer element other than the identity fixes a coset.
- picture: One orbit of the faces under an arrangement, all of whose faces show one painted image. The owner's terms "picture" and "arrangement" are these.
- edge pairing, meeting: For each edge of each picture, the picture and edge across it with the flag turned or mirrored, and one entry of that pairing.
- turned neighbour, mirrored neighbour: A neighbour whose picture is moved by an isometry that preserves or reverses orientation, as the masks show the pictures.
- flat face polygon: The regular polygon $Q$, or $Q_X$ for picture $X$, on which the user paints the picture.
- face mask map: The map from a face onto its flat face polygon (Section 5.31).
- face mask: The image that `WholeFace::render_mask`, `WholeFace::render_upright_mask`, `WholeFace::render_upright_mask_in`, or `WholeFaceFill::picture_mask` gives for one picture.
- arrangement placement: The placement of the flat polygons of an arrangement with several pictures at one shared scale (Section 5.37).

## 3. Public Surface

### 3.1. Items

RND-1. The crate MUST export exactly the items of this section from its root, each through one path, and MUST give no struct a public field, because a public field lets a caller build options or statistics that break the invariants of Section 3.2, and the renderer uses them without a check (API-10 of the coding standard).

This listing shows the public items with their signatures. Bodies, private fields, derives, and `#[must_use]` are omitted:

```rust
pub struct Colour;
impl Colour {
    pub const BLACK: Self;
    pub const WHITE: Self;
    pub fn from_srgb8(red: u8, green: u8, blue: u8) -> Self;
    pub fn to_srgb8(self) -> [u8; 3];
}

#[non_exhaustive]
pub enum Fill { One(Colour), Parity([Colour; 2]), Cosets(CosetFill), Wythoff(WythoffFill), WholeFace(WholeFaceFill) }

#[non_exhaustive]
pub enum Paint {
    Solid(Colour),
    Image(Image),
    Placed { image: Image, placement: PicturePlacement, backing: Option<Colour> },
}

pub struct PicturePlacement;
impl PicturePlacement {
    pub fn new(offset: DVec2, angle: f64, scale: f64) -> Result<Self>;
    pub fn nearest(offset: DVec2, angle: f64, scale: f64) -> Option<Self>;
    pub fn offset(self) -> DVec2;
    pub fn angle(self) -> f64;
    pub fn scale(self) -> f64;
    pub fn inverse(self) -> DAffine2;
}

pub struct CosetFill;
impl CosetFill {
    pub fn new(domain: &FundamentalDomain, colouring: Colouring, paints: Vec<Paint>) -> Result<Self>;
}

pub struct Wythoff;
impl Wythoff {
    pub fn new(domain: &FundamentalDomain, marks: [bool; 3]) -> Result<Self>;
    pub fn face_types(&self) -> u32;
}

pub struct WythoffFill;
impl WythoffFill {
    pub fn new(wythoff: Wythoff, colours: Vec<Colour>) -> Result<Self>;
}

pub struct WholeFace;
impl WholeFace {
    pub fn new(domain: &FundamentalDomain, wythoff: Wythoff) -> Result<Self>;
    pub fn presentation(&self) -> &Presentation;
    pub fn stabilizer(&self) -> &[Word];
    pub fn index(&self) -> u32;
    pub fn face_types(&self) -> &[FaceType];
    pub fn edges(&self, arrangement: &Colouring) -> Result<Vec<EdgeMeeting>>;
    pub fn render_mask(&self, arrangement: &Colouring, picture: u32, width: u32, height: u32) -> Result<Vec<u8>>;
    pub fn render_upright_mask(&self, picture: u32, width: u32, height: u32) -> Result<Vec<u8>>;
    pub fn render_upright_mask_in(&self, arrangement: &Colouring, picture: u32, width: u32, height: u32) -> Result<Vec<u8>>;
}

pub struct FaceType;
impl FaceType {
    pub fn corner(self) -> u32;
    pub fn order(self) -> u32;
    pub fn sides(self) -> u32;
}

pub struct EdgeMeeting;
impl EdgeMeeting {
    pub fn picture(self) -> u32;
    pub fn partner(self) -> u32;
    pub fn mirrored(self) -> bool;
}

pub struct WholeFaceFill;
impl WholeFaceFill {
    pub fn new(face: WholeFace, arrangement: Colouring, paints: Vec<Paint>) -> Result<Self>;
    pub fn upright(face: WholeFace, paints: Vec<Paint>) -> Result<Self>;
    pub fn upright_in(face: WholeFace, arrangement: Colouring, paints: Vec<Paint>) -> Result<Self>;
    pub fn picture_outline(&self, picture: u32, width: u32, height: u32) -> Option<Vec<DVec2>>;
    pub fn picture_fit(&self, picture: u32, width: u32, height: u32) -> Option<f64>;
    pub fn picture_mask(&self, picture: u32, width: u32, height: u32) -> Result<Mask>;
}

pub struct Image;
impl Image {
    pub fn from_rgba8(width: u32, height: u32, texels: &[u8]) -> Result<Self>;
    pub fn decode_png(reader: impl std::io::Read) -> Result<Self>;
    pub fn decode_jpeg(reader: impl std::io::Read + std::io::Seek) -> Result<Self>;
    pub fn width(&self) -> u32;
    pub fn height(&self) -> u32;
    pub fn texels(&self) -> &[u8];
}

pub struct PictureMap;
impl PictureMap {
    pub fn new(domain: &FundamentalDomain) -> Self;
    pub fn has_polygon(&self) -> bool;
    pub fn prepare(&self) -> Result<()>;
}

pub struct Masks;
impl Masks {
    pub fn new(domain: &FundamentalDomain, colouring: &Colouring) -> Result<Self>;
    pub fn count(&self) -> u32;
    pub fn render(&self, colour: u32, width: u32, height: u32) -> Result<Vec<u8>>;
    pub fn mask(&self, colour: u32, width: u32, height: u32) -> Result<Mask>;
}

pub struct Mask;
impl Mask {
    pub fn render_rows(&self, first_row: u32, pixels: &mut [u8]) -> Result<()>;
}

#[non_exhaustive]
pub enum Shading { Phong, Flat }

#[non_exhaustive]
pub enum HyperbolicModel {
    Disk,
    HalfPlane,
    Band,
    Klein,
    Ring { side: Option<u32>, repeats: Option<NonZeroU8> },
}

pub struct Ring;
impl Ring {
    pub fn closing_sides(domain: &FundamentalDomain, fill: &Fill) -> Result<Vec<u32>>;
    pub fn side(self) -> u32;
    pub fn repeats(self) -> NonZeroU8;
    pub fn closing_length(self) -> f64;
}

#[non_exhaustive]
pub enum BorderUnit { Pixels, Intrinsic }

pub struct View;
impl View {
    pub const HOME: Self;
    pub fn new(centre: DVec3, turn: f64, zoom: f64) -> Result<Self>;
    pub fn centre(self) -> DVec3;
    pub fn turn(self) -> f64;
    pub fn zoom(self) -> f64;
}

pub struct RenderOptions;
impl RenderOptions {
    pub fn builder(fill: Fill) -> RenderOptionsBuilder;
    pub fn width(&self) -> u32;
    pub fn height(&self) -> u32;
}

pub struct RenderOptionsBuilder;
impl RenderOptionsBuilder {
    pub fn size(self, width: u32, height: u32) -> Self;
    pub fn samples(self, grid: u32) -> Self;
    pub fn border_width(self, width: f64) -> Self;
    pub fn border_unit(self, unit: BorderUnit) -> Self;
    pub fn border_colour(self, colour: Colour) -> Self;
    pub fn background(self, colour: Colour) -> Self;
    pub fn max_folds(self, cap: u32) -> Self;
    pub fn rotation(self, yaw: f64, pitch: f64, roll: f64) -> Self;
    pub fn light(self, direction: DVec3) -> Self;
    pub fn shading(self, shading: Shading) -> Self;
    pub fn model(self, model: HyperbolicModel) -> Self;
    pub fn centre(self, corner: u32) -> Self;
    pub fn view(self, view: View) -> Self;
    pub fn build(self) -> Result<RenderOptions>;
}

pub struct Renderer;
impl Renderer {
    pub fn new(domain: &FundamentalDomain, options: RenderOptions) -> Result<Self>;
    pub fn with_picture_map(domain: &FundamentalDomain, options: RenderOptions, map: &PictureMap) -> Result<Self>;
    pub fn render_rows(&self, first_row: u32, pixels: &mut [u8]) -> Result<RenderStats>;
    pub fn render(&self) -> (Vec<u8>, RenderStats);
    pub fn dragged(&self, view: View, from: DVec2, to: DVec2) -> Option<View>;
    pub fn zoomed(&self, view: View, at: DVec2, factor: f64) -> Option<View>;
    pub fn turned(&self, view: View, angle: f64) -> Option<View>;
    pub fn within_pan_limit(&self, view: View) -> Option<View>;
    pub fn shows(&self, view: View, at: DVec2) -> bool;
    pub fn ring(&self) -> Option<Ring>;
    pub fn locate(&self, position: DVec2, width: u32, height: u32) -> Option<Location>;
    pub fn picture_outline(&self, colour: u32, width: u32, height: u32) -> Option<Vec<DVec2>>;
    pub fn is_picture_map_ready(&self) -> bool;
    pub fn tile_rows(&self, tile: Tile, first_row: u32, coverage: &mut [u8]) -> Result<()>;
}

pub struct Location;
impl Location {
    pub fn colour(self) -> u32;
    pub fn picture(self) -> Option<DVec2>;
    pub fn tile(self) -> Option<Tile>;
}

pub struct Tile;

pub struct RenderStats;
impl RenderStats {
    pub fn samples(self) -> u64;
    pub fn outside(self) -> u64;
    pub fn folds(self) -> u64;
    pub fn largest_fold(self) -> u32;
    pub fn unconverged(self) -> u64;
    pub fn merged(self, other: Self) -> Self;
}

pub struct Fold;
impl Fold {
    pub fn point(self) -> DVec3;
    pub fn steps(self) -> u32;
    pub fn reversals(self) -> u32;
    pub fn converged(self) -> bool;
}

pub fn fold(domain: &FundamentalDomain, point: DVec3, max_folds: u32, visit: impl FnMut(usize)) -> Fold;

pub fn encode_png(width: u32, height: u32, pixels: &[u8]) -> Result<Vec<u8>>;
pub fn encode_compact_png(width: u32, height: u32, pixels: &[u8], layout: PixelLayout, chunk: SrgbChunk) -> Result<Vec<u8>>;

#[non_exhaustive]
pub enum PixelLayout { Rgb, Rgba }

#[non_exhaustive]
pub enum SrgbChunk { Written, Omitted }

pub struct Error;
impl Error {
    pub fn kind(&self) -> ErrorKind;
}

#[non_exhaustive]
pub enum ErrorKind { InvalidOption, LimitExceeded, RingNotClosed, RingTooLong, InvalidBuffer, Encoding, Decoding, Numerical }

pub type Result<T> = core::result::Result<T, Error>;
```

`DVec2` and `DVec3` are the `glam` types of `DEC-4`, and `FundamentalDomain`, `Colouring`, `Presentation`, and `Word` come from `escher-domain` and `escher-group`. The crate re-exports none of these crates, so a caller declares each that it names.

`Fill` is not `Copy`. The clones of an `Image` share its texels through an `Arc`, so a caller can build a new `Renderer` for each view from a clone of the fill without copying them. The Wythoff and whole-face fills keep their construction in a `Box`, because it is much larger than the other variants. An image exists only as a paint of a coset fill or a whole-face fill (`DEC-91`, `DEC-68`).

`Wythoff` and `WholeFace` are types apart from their fills, because a caller needs the number of face types to choose default colours, and the presentation, stabilizer words, and index to search the arrangements, before it can build a fill (`DEC-115`).

### 3.2. Meaning and Invariants

RND-2. The crate MUST NOT start a thread, because the caller chooses the parallelism and splits the image into bands of rows (CONC-4 of the coding standard, `DEC-21`), and a thread that the caller cannot see escapes its control of time and memory.

RND-3. The colour of each pixel MUST depend only on the domain, the options, and the position of the pixel, and MUST NOT depend on the band that contains it or on any other sample, because the caller renders bands in parallel in any order and expects the same bytes for every split. The fold of a pixel is therefore never seeded from a neighbouring pixel.

RND-94. A change made for another caller, such as the GUI, MUST NOT change any byte that `escher render` or `escher render-masks` writes, because the golden images and the users of the command line rely on them.

`Renderer::render_rows(first_row, pixels)` renders the band that starts at `first_row` into the buffer of the caller:

- The buffer holds 8-bit sRGB, 3 bytes for each pixel, red first, and the top row first.
- Its length is a positive multiple of $3W$, and the band lies inside the image. Otherwise the call returns `InvalidBuffer`.
- It takes `&self`, so several threads can render bands of one `Renderer` at the same time. `RenderStats::merged` adds their statistics.
- `render` renders the whole image on the calling thread. Its bytes equal the concatenation of `render_rows` over any split into bands.

A `Renderer` keeps no reference to its domain. Every public type is `Send`, `Sync`, and `'static` (CONC-1 of the coding standard). Every constructor checks its input and never panics, so no caller checks an invariant of a built value.

`Renderer::new` checks the centre corner first (RND-80), then the centre of the view (RND-88), and then the fill against the domain (RND-41, RND-68, RND-76). `Renderer::with_picture_map` also checks that the map was built for an equal domain, before the mask polygon of an image fill. A ring is checked last (RND-98). Every other combination of options and domain is valid.

This table states what the signatures do not show:

| Item | Meaning |
| --- | --- |
| `Colour` | An opaque colour in linear light, each channel finite and in $[0, 1]$. `to_srgb8(from_srgb8(r, g, b))` is `[r, g, b]` for every byte value |
| `Shading::Flat` | Leaves each colour unchanged, so the ball is a flat disk |
| `RenderStats::samples` | Every sample, including outside samples |
| `RenderStats::folds` | The sum of the steps over the samples that are not outside samples. Sums saturate at the largest value |
| `RenderStats::outside` | The outside samples |
| `RenderStats::largest_fold` | The largest number of steps of one fold. `merged` takes the larger of the two |
| `RenderStats::unconverged` | At most `samples() - outside()` |
| `fold` | Takes the same decisions as the renderer for the same point and cap, and calls `visit` with the index of each side that it applies, in order |
| `Fold::point` | The folded point, not normalized. Finite with a positive point size when `converged()` is true. For a spherical domain it is read as its ray |
| `Image` | From 1 to 16384 texels on each side. `Debug` writes only its size |
| `PictureMap` | The mask polygon and the mask map of one domain, for a caller that builds many renderers of it. `new` does not compute the map. The first use does, on its own thread, and clones share the result, even an error. No thread waits for another: threads that need the map at the same time each compute it, and the first result stays |
| `PictureMap::has_polygon` | Whether the domain has a mask polygon, without computing the map |
| `PictureMap::prepare` | Computes the map now, so that a caller can choose the thread that takes the time and learns whether it fails |
| `Renderer::with_picture_map` | The renderer of `new`, with the same bytes, from a map that the caller holds |
| `Renderer::is_picture_map_ready` | Whether `locate` and `picture_outline` answer without computing the map. It is also `true` after a failed computation, and when the domain has no mask polygon or the fill needs no map |
| `Masks::count` | The colour count of the colouring. `Masks::render` and `Masks::mask` take a colour below it |
| `Masks::render`, `WholeFace::render_mask`, `WholeFace::render_upright_mask`, `WholeFace::render_upright_mask_in` | A buffer in the layout of `Renderer::render_rows`, with a fixed 4 by 4 sample grid |
| `Mask` | One mask at one size, from `Masks::mask` or `WholeFaceFill::picture_mask`, for a caller that draws on several threads or lets a user cancel. `Mask::render_rows` takes a band under the rules of `Renderer::render_rows`, and the bands of a mask of `Masks::mask` join to the buffer of `Masks::render` |
| `Wythoff::face_types` | 1, 2, or 3. `WythoffFill::new` takes one colour for each, in the order of the corners |
| `WholeFace::stabilizer` | The stabilizer words other than the identity, in the order of step 6 of Section 5.29. With several face types, those of each type in turn (Section 5.35) |
| `WholeFace::index` | The least index $2n$, or $L$ of Section 5.35. An arrangement has a colour count that is a multiple of it |
| `WholeFace::edges` | One `EdgeMeeting` for each edge of each picture, by picture and then by edge |
| `EdgeMeeting::picture`, `partner` | The picture across the edge, 0 for A, and its edge that lies there |
| `WholeFaceFill::new` | Takes one paint for each picture, in the order of the picture numbers (Sections 5.30 and 5.36) |
| `WholeFaceFill::upright` | Takes one paint for each face type, in the order of `face_types()`. The number of a picture is the position of its type there (Section 5.44) |
| `WholeFaceFill::upright_in` | Takes one paint for each picture of the arrangement, as `WholeFaceFill::new` does (Section 5.44) |

The number of pictures of an arrangement is the sum over `face_types()` of the colour count divided by twice the order of each type.

### 3.3. Source Layout

The crate has these private modules, each a file under `src/`:

- `lib.rs`: The crate documentation and the re-exports. Under `#[cfg(test)]` it loads `reference.rs`, `golden_images.rs`, and `triangle_map.rs` of `tests/render/` through `#[path]`, so that the unit tests share them with the integration tests.
- `error.rs`: `Error`, `ErrorKind`, `Result`, and the private detail enum.
- `colour.rs`: `Colour`, `Fill`, `Paint`, `CosetFill` with its checks, and the sRGB transfer function with its table.
- `image.rs`: `Image`, its limits, the decoding of PNG, the mask and arrangement placements, the centre and unit of a picture, and the bilinear sampling.
- `image/jpeg.rs`: The decoding of JPEG, and the turning of a photo by its orientation.
- `image/segments.rs`: The reader that passes only the needed segments of a JPEG stream to the decoder.
- `texture.rs`: `PicturePlacement` with its limits, the resolved paint, and the value of an image fill at a flat point.
- `location.rs`: `Location`, `Tile` with its comparison, and the carrying of a marked point to its place in the tiling.
- `mask.rs`: `Masks`, `Mask`, the rules of the mask polygon, the radial map, the choice between the two mask maps, the seam classes, and the private function that draws every mask.
- `mirror_tile.rs`: The tile with only mirror sides from which a domain or its double is built, and the unfolding of its corners.
- `conformal.rs`: The conformal map of a hyperbolic domain (Section 5.40), with one module under `conformal/` for each part: the tile, the boundary problem, the flat angles, the derivative, the table, and complex numbers.
- `picture_map.rs`: `PictureMap`.
- `wythoff.rs`: `Wythoff`, `WythoffFill`, and the face of a sample.
- `whole_face.rs`: `WholeFace`, `FaceType`, `EdgeMeeting`, `WholeFaceFill`, the reading of an arrangement, and the picture of a sample.
- `upright.rs`: The turn of an upright picture (Section 5.44).
- `options.rs`: The options with their defaults and limits.
- `fold.rs`: `Fold`, `fold`, and the one private fold.
- `view.rs`: `View`, its limits, and its placement isometry.
- `screen.rs`: The private screen map, the movements of a view, and the pan limits.
- `ring.rs`: `Ring`, and the search for the repeat of a ring.
- `renderer.rs`: `Renderer`, `RenderStats`, the marked points of the tiles, the border tests, the shading, and the colour of a sample and of a pixel.
- `encode.rs`: `encode_png`, `encode_compact_png`, `PixelLayout`, and `SrgbChunk`.

### 3.4. Items Outside This Surface

These items stay private or belong to other crates:

- The screen map and the placement isometry, because the options and `View` carry everything that a caller can change about the view.
- The values of the mask map and the sampler of an image fill (`DEC-88`). A caller can hold the map as a `PictureMap` but cannot evaluate it. `picture_outline` gives the outline of the mask polygon or flat face polygon on a picture (Section 5.39).
- The generator point, the perpendiculars, and the picture point. `locate` gives the face type and the image position at a position of the screen (Section 5.39).
- The search of colourings and arrangements, their ids, and default colours, which belong to `escher-group` and `escher-scene`.

`fold` is public so that the integration tests can read the side sequence.

## 4. Options

### 4.1. Defaults and Limits

RND-4. `RenderOptionsBuilder::build` MUST return `InvalidOption` or `LimitExceeded` for each value outside the column "Accepted" of this table, and the builder MUST start from the column "Default", because the input comes from a user, the limits bound the memory of an image, and the command line relies on these defaults:

| Option | Unit | Default | Accepted | Kind outside the accepted values |
| --- | --- | --- | --- | --- |
| `size` | Pixels | 512 by 512 | Width and height from 1 to 16384 each, and at most $2^{26}$ pixels | `InvalidOption` for 0, `LimitExceeded` above a limit |
| `samples` | Samples along each axis of a pixel | 4 | 1 to 16 | `InvalidOption` for 0, `LimitExceeded` above 16 |
| `border_width` | The full width of the band around each wall, in the border unit | 1 (`DEC-79`) | A finite number from 0 to 1024 (`DEC-78`) | `InvalidOption` for a negative or non-finite number, `LimitExceeded` above 1024 |
| `border_unit` | `BorderUnit` | `BorderUnit::Pixels` | Any | None |
| `border_colour` | `Colour` | `Colour::BLACK` | Any | None |
| `background` | `Colour` | `Colour::WHITE` | Any | None |
| `max_folds` | Steps | 1500 | 0 to 100000 | `LimitExceeded` above 100000 |
| `rotation` | Radians, as the yaw, the pitch, and the roll | 0, 0, 0 | Three finite numbers | `InvalidOption` |
| `light` | A direction in the coordinates of the screen of Section 5.9 | $(-1, 1, 2)$ | Three finite components, not all zero | `InvalidOption` |
| `shading` | `Shading` | `Shading::Phong` | Any | None |
| `model` | `HyperbolicModel` | `HyperbolicModel::Disk` | Any | None |
| `centre` | A position in `vertices()` of the domain, counted from 0 | None, the canonical view | Any `u32` | None from `build`. `Renderer::new` checks it (RND-80) |
| `view` | `View` | None, the canonical view | Any `View`, without the option `centre` and with a `rotation` of 0, because the options would name two views | `InvalidOption`. `Renderer::new` checks the centre of the view (RND-88) |
| `fill` | `Fill` | None, given to `builder` | Any | None |

`build` checks the options in the order of the rows and reports the first that fails. `Masks::render`, `Masks::mask`, `WholeFace::render_mask`, `WholeFaceFill::picture_mask`, and the three constructors of `Image` check their sizes against the row `size`.

A border width of 0 draws no border, and an unconverged sample still takes the border colour. `rotation`, `light`, and `shading` are checked for every domain and have an effect only on a spherical one. `model` has an effect only on a hyperbolic domain (`DEC-77`).

`build` normalizes the light direction by dividing it by its largest absolute component and then by the length of the result, so that no accepted direction overflows or underflows.

The defaults are those of `DEC-7` and `DEC-16`, and the owner kept the cap of 1500 (`DEC-69`).

### 4.2. Colours

RND-5. The crate MUST take every colour as 8-bit sRGB through `Colour::from_srgb8` and MUST NOT parse colour text, because `escher-scene` owns the one parser of colour text, for the reason of SCN-1 of `docs/design/scene.md`.

`Fill` has no default, so the library states no default fill colour.

## 5. Rendering a Sample

The screen map takes each sample to a point of the linear model with two screen tangents. These projections do this, chosen by the geometry and the hyperbolic model:

| Projection | Section |
| --- | --- |
| The Poincare disk | 5.1 and 5.2 |
| The half-plane, the band, and the Klein disk | 5.16 |
| The ring | 5.41 |
| The bent band and the star, which are planned | 5.42 and 5.43 |
| The Euclidean plane | 5.8 |
| The ball | 5.9, with the shading of Section 5.10 |

These sections give the scales $h$ and $g$ at the zoom 1. The zoom of a `View` divides them, and a centre corner or a `View` then moves the point (Section 5.34). Every later step is the same for every view: the fold (Section 5.3), the border test (Section 5.4, 5.17, or 5.26), the colour of the sample (Section 5.5), and the mean of the samples (Section 5.6).

RND-23. `Renderer::new` MUST choose the projection from `geometry()` of the domain, and for a hyperbolic domain from the option `model`, because the fold and the border test accept the walls of any domain, and a domain drawn through the projection of another geometry gives a plausible but wrong image without an error. The choice is a `match` with no wildcard arm (TYPE-7 of the coding standard).

### 5.1. Screen to Disk

Pixel $(i, j)$ has column $i$ from 0 to $W - 1$, counted from the left, and row $j$ from 0 to $H - 1$, counted from the top. Sample $(a, b)$ of the pixel, with $a$ and $b$ from 0 to $n - 1$, lies at the screen position

$$p = \left(i + \frac{a + 1/2}{n}, \ j + \frac{b + 1/2}{n}\right)$$

in pixels. The disk scale $h$, the length of one pixel in disk units, and the disk position of the sample are

$$h = \frac{2}{(1 - 2m)\min(W, H)}, \qquad z = \left(\left(p_1 - \frac{W}{2}\right) h, \ \left(\frac{H}{2} - p_2\right) h\right)$$

with the margin $m = 1/32$. The unit disk is centred and spans $(1 - 2m)$ times the shorter side of the image. The second axis of $z$ points up.

RND-6. The renderer MUST place the samples and compute the disk position by the formulas of this section, because the golden images and the snapshots of `escher-cli` fix the position of every sample, and another placement changes every image.

The grid follows the 4 by 4 grid of [NS] (Section 7.3 of the rendering reference). The value of the margin is a choice of this design.

### 5.2. Disk to Hyperboloid

The renderer maps $z$ to the point $x =$ `hyperbolic::from_disk(z)`. When `from_disk` returns `None`, the sample is an outside sample (GEO-9 of the geometry design). The canonical view applies no isometry, because the domain design places the centre of the domain at `hyperbolic::ORIGIN` (Section 6.3 of the domain design).

The screen tangents are the partial derivatives of that map in $z_1$ and $z_2$, times $h$. With $d = 1 - \lvert z \rvert^2$, computed as `from_disk` computes it, they are

$$T_1 = h\left(\frac{2}{d} + \frac{4 z_1^2}{d^2}, \ \frac{4 z_1 z_2}{d^2}, \ \frac{4 z_1}{d^2}\right), \qquad T_2 = h\left(\frac{4 z_1 z_2}{d^2}, \ \frac{2}{d} + \frac{4 z_2^2}{d^2}, \ \frac{4 z_2}{d^2}\right)$$

The map is equation (4.5.2) of [RAT], p. 127 (Section 4.2 of the geometry reference). No reference states these derivatives (Section 10).

### 5.3. Fold

RND-7. The renderer and `fold` MUST fold a point by the steps of this section, in this order, with one private implementation that both call, because the tests read the side sequence through `fold` and the images come from the renderer, and two implementations could take different decisions for the same point.

The fold takes a vector $x$, the cap $N$, and, inside the renderer, the screen tangents $T_1$ and $T_2$. For each side $i$, in the order of `FundamentalDomain::sides()`, it reads the covector $c_i$, the pairing $P_i$, and the orientation, and computes once the tolerance scale $\sigma_i$:

1. Set the step count and the reversal count to 0.
2. If a coordinate of $x$ is not finite, or the point size $\lambda(x)$ is not positive, stop as unconverged.
3. For each side $i$ in index order, compute $s_i = c_i \cdot x$. If $s_i$ is NaN, stop as unconverged. If $s_i > \tau \sigma_i \lambda(x)$, side $i$ is violated, so go to step 5 with the first violated side.
4. No side is violated. Stop as converged.
5. If the step count equals $N$, stop as unconverged.
6. Replace $x$ by $P_i x$, and inside the renderer replace $T_1$ by $P_i T_1$ and $T_2$ by $P_i T_2$. Add 1 to the step count, add 1 to the reversal count when the orientation of side $i$ is `Reversing`, and call `visit(i)`. Go to step 2.

The fold returns the vector $x$ as it stands at the stop, with the two counts and whether it converged. A point inside the domain returns unchanged, bit for bit, in zero steps. The fold computes the dot product itself and calls no side test of `escher-geometry`, so the tolerance belongs to this crate.

RND-26. The fold MUST read the point size at steps 2 and 3 in place of the last coordinate. For a hyperbolic or Euclidean domain it MUST compute the threshold of step 3 as the product of $\tau$, $\sigma_i$, and $x_3$, taken from left to right, because any other order of operations can change a decision and with it an image. A point of the sphere whose last coordinate is not positive is a valid point, so the sphere needs a point size of its own.

RND-8. The fold MUST NOT renormalize the point or the screen tangents, at any step or at the stop, because renormalization rounds the point by a factor that is noise near the limit circle, changes which sides the fold applies, and can produce infinite coordinates. The decisions of step 3 do not need it, because both sides of the comparison scale with $x$ (Section 6.1).

The loop follows steps 2 to 5 of Section 4.1 of the rendering reference, from [SYMMHUB] and [VGRG]. Theorem 6.4.3 of [DAVIS] makes each reflection triangle, rectangle, and convex reflection polygon a strict fundamental domain of its reflections (Section 4.2 of the rendering reference and Section 4.5 of the domain reference). Termination is `UNV-1` and `UNV-2`, and the behaviour on a wall is `UNV-3`.

Two sides can lie on one wall and meet at a vertex of angle $\pi$. A point outside such a wall violates both, and the fold applies the first in index order. The two generators are equal in the group and the orientations agree, so the coset colour and the parity do not depend on the choice.

### 5.4. Border

RND-9. With `BorderUnit::Pixels`, the renderer MUST mark a converged sample as a border sample exactly when, for some side $i$ of the domain, the expression `!(f_i.abs() >= half_width * g_i)` is true, with $f_i$ the side value at the folded point and $g_i$ the gradient size, because this is the border estimate of `DEC-28`, and the negated comparison makes a NaN side value or a NaN or infinite gradient size give a border sample rather than a fill colour.

The gradient size of side $i$ is

$$g_i = \sqrt{(c_i \cdot T_1)^2 + (c_i \cdot T_2)^2}$$

with $T_1$ and $T_2$ the screen tangents after the fold. $\lvert f_i \rvert / g_i$ estimates the distance in pixels from the sample to the wall of side $i$ in its tile. A common scale of the folded point and its tangents leaves the condition unchanged, so neither needs normalization.

The form follows Quilez, `abs(v)/length(g)`, and Skia (Section 7.1 of the rendering reference). Its use through a chain of folds is `UNV-15`.

A sample exactly half the width from a wall is not a border sample. For `*2222` with `aspect` 1 or 4 in a 512 by 512 image with one sample per pixel, every wall lies on a boundary between pixels, so a border of width 1 does not show. With two or more samples along each axis it shows.

### 5.5. Colour of a Sample

RND-10. The renderer MUST give each sample the colour of the first row of this table that applies, because an unconverged sample carries no reliable tile and must not take a fill colour (Section 4.9 of the rendering reference):

| Case | Colour |
| --- | --- |
| Outside sample | The background, unshaded |
| Unconverged | The border colour (`DEC-7`) |
| Border sample | The border colour |
| `Fill::One(c)` | $c$ |
| `Fill::Parity([c_0, c_1])` | $c_0$ for an even parity and $c_1$ for an odd parity |
| `Fill::Cosets(fill)` | The paint at the index of the coset colour (RND-37): its colour, or the value of its image (Section 5.20) |
| `Fill::Wythoff(fill)` | The colour of the face type (Sections 5.25 and 5.27) |
| `Fill::WholeFace(fill)` | The value of the picture (Sections 5.31, 5.37, and 5.44) |

With `Fill::Wythoff` and `Fill::WholeFace`, Section 5.26 decides the border samples. On the ball, every sample that is not an outside sample is then shaded (Section 5.10).

The parity colouring rests on `UNV-18`, with the flip parity of [ZUCKER] and [NS] and the two colours of [SYMMHUB] as precedents (Section 4.6 of the rendering reference).

### 5.6. Pixel and Image

The colour of a pixel is the mean of its $n^2$ samples in linear light, each channel separately, after the shading. `Colour::to_srgb8` encodes it with the sRGB transfer function, clamps the result to the range 0 to 1, and rounds $255$ times it to the nearest integer. `Colour::from_srgb8` decodes each byte divided by 255.

RND-11. The crate MUST implement the sRGB transfer function as Section 7.5 of the rendering reference states it, in both directions, and MUST NOT take a constant of the function from any other place, because a constant that differs from the source shifts every colour of every image in a way that a human would not notice.

A `Renderer` holds a table that replaces most calls of the power function, which take a large part of the time at one sample for each pixel. The masks call `encode`, the direct form, for every channel. The table works in these steps:

1. For each byte $b$ from 1 to 255, `Renderer::new` computes the threshold at which the encoded value rounds up to $b$, by decoding $(b - 1/2)/255$.
2. It divides $[0, 1]$ into 4096 equal cells, each of which holds the byte at its start. One more cell holds the byte of 1.
3. To encode a value, the renderer compares it with the next threshold after the start of its cell. A cell holds at most one. For a value within $10^{-9}$ of that threshold, outside $[0, 1]$, or NaN, it calls `encode` instead.

RND-90. The table MUST give the byte of `encode` for every input, because another byte would change a committed image.

RND-12. `encode_png` MUST write an RGB image of bit depth 8 with the sRGB chunk and no gAMA or cHRM chunk, and MUST return the file as bytes in memory, because a viewer that lacks the sRGB chunk may show the pixels in another colour space, and the library leaves every file to the command line. The sRGB chunk names the perceptual rendering intent. The PNG specification recommends a gAMA chunk beside the sRGB chunk, and leaving it out is a choice of this design.

`encode_compact_png` compresses more and filters no row, for images with flat colours. It takes RGB or RGBA pixels. Only two examples use it: `app_icon` of `escher-scene` for the icon, with the sRGB chunk, and `window_image` of `escher-gui` for the image of the window, without it. The caller chooses the chunk, so that the committed image of the window, which has none, keeps its bytes.

### 5.8. Euclidean Domains

For a Euclidean domain, a point is $(x_1, x_2, 1)$ or a positive multiple of it. The covector of side $i$ is $c_i = (a_1, a_2, -t)$ for the wall $a_1 x_1 + a_2 x_2 = t$ with $a_1^2 + a_2^2 = 1$, and the last row of each pairing is $(0, 0, 1)$ (Section 6.6 of the geometry design).

The plane scale and the plane position of a sample at the screen position $p$ of Section 5.1 are

$$g = \frac{S}{\min(W, H)}, \qquad z = \left(\left(p_1 - \frac{W}{2}\right) g, \ \left(\frac{H}{2} - p_2\right) g\right)$$

with $S = 8$. The point is $x = (z_1, z_2, 1)$, and the screen tangents are $T_1 = (g, 0, 0)$ and $T_2 = (0, g, 0)$. The shorter side of the image spans 8 units of the plane, and the tiling fills the image with no margin and no outside sample. With the units of `DEC-17`, side 0 of a triangle has length 1 and the rectangle of `*2222` has area 1.

RND-24. For a Euclidean domain, the renderer MUST compute the plane position, the point, and the screen tangents by the formulas of this section with $S = 8$, because the golden images and the snapshots of `escher-cli` fix the position of every sample, and another placement changes every image. $S$ is a power of two, so the plane scale is exact for an image whose shorter side is a power of two (Section 6.6).

### 5.9. Spherical Domains

For a spherical domain, a point is a vector of the unit sphere, or a positive multiple of it. The covector of a side is its unit normal, and each pairing is an orthogonal matrix. The domain design places the centre of the domain at $(0, 0, 1)$.

The view is an orthographic projection of the ball along the third axis, with the first axis to the right, the second axis up, and the third axis toward the viewer. The ball position $z$ and the scale $h$ of a sample are the disk position and the disk scale of Section 5.1. With $d = 1 - \lvert z \rvert^2$, computed with the operations of `hyperbolic::from_disk`:

- When $d > 0$ is false, which includes the rim and a NaN $d$, the sample is an outside sample.
- Otherwise, with $\zeta = \sqrt{d}$, the screen point and the screen tangents are

$$s = (z_1, z_2, \zeta), \qquad T_1 = h \left(1, \ 0, \ -\frac{z_1}{\zeta}\right), \qquad T_2 = h \left(0, \ 1, \ -\frac{z_2}{\zeta}\right)$$

- The point is $x = V^{\mathsf{T}} s$, and the tangents carried into the fold are $V^{\mathsf{T}} T_1$ and $V^{\mathsf{T}} T_2$.

The view shows the front hemisphere only. The lift is part of `UNV-16`, and no source states its tangents (Section 10).

The yaw $a$, the pitch $b$, and the roll $c$ turn the ball, while the viewer and the light stay fixed. The tiling point $x$ shows at the screen point $V x$, with

$$V = R_z(c) \, R_x(b) \, R_y(a)$$

Each factor takes its sine and cosine from one call of `f64::sin_cos`. The signs are defined by the motion on the screen:

| Factor | Matrix | A positive angle |
| --- | --- | --- |
| $R_y(a)$ | `spherical::boost(a)` | Moves the front of the ball to the right |
| $R_x(b)$ | The columns $(1, 0, 0)$, $(0, \cos b, -\sin b)$, and $(0, \sin b, \cos b)$ | Moves the front of the ball up |
| $R_z(c)$ | `spherical::rotation(c)` | Turns the image counterclockwise |

RND-27. For a spherical domain, the renderer MUST compute the ball position, $d$, the screen point, the screen tangents, the point, and the viewing matrix by the formulas of this section, because the golden images and the snapshots of `escher-cli` fix every sample, and another placement or lift changes every image.

RND-28. The viewing matrix MUST apply the yaw, the pitch, and the roll in that order about fixed axes of the screen, with the signs of the table, because the help text of `escher render` describes each angle by that motion. A pitch matrix corrected to a right-handed rotation about the first axis reverses the motion of a positive pitch.

The border estimate is first order, and the lift is not, so near the rim the estimate marks more samples, and a black border gives the ball a faint dark outline about one pixel wide. Near a vertex of large order $n$, tiles are narrower than a border in pixels, so the ball shows only border colour there. Both are accepted properties of this design.

### 5.10. Shading

With `Shading::Phong`, the renderer shades the colour of every sample of the ball that is not an outside sample, fill, border, and unconverged samples alike (`DEC-16`), before it averages the samples. The normal is the screen point, $N = s$, and $L$ is the normalized light direction in the same coordinates. The light is white and fixed to the viewer, and the view direction is $(0, 0, 1)$. The terms are

$$\delta = \max(N \cdot L, \ 0), \qquad \rho = \begin{cases} \max(2 (N \cdot L) N_3 - L_3, \ 0)^{\alpha} & \text{if } N \cdot L > 0 \\ 0 & \text{otherwise} \end{cases}$$

and each linear-light channel $c$ of the colour becomes

$$c' = c \, (k_a + k_d \, \delta) + k_s \, \rho \, (1 - c)$$

with $k_a = 0.25$, $k_d = 0.75$, $k_s = 0.25$, and $\alpha = 32$.

RND-29. For a spherical domain with `Shading::Phong`, the renderer MUST shade every sample that is not an outside sample by the formula and constants of this section before the samples of a pixel are averaged, and MUST compute the power by five squarings, because the golden images fix the shaded colours, and a transcendental function per sample would bring the platform mathematics library into every pixel. With `Shading::Flat` it MUST leave the colour unchanged, because that option asks for a flat disk.

The Phong model comes from [W-PHONG], a secondary source (Section 11.6 of the geometry reference), because [PHONG75] is unread (`UNV-16`). The constants, the comparisons with 0, and the factor $(1 - c)$, which keeps every channel in range without a clamp, are choices of this design.

### 5.11. Rotation Domains

A rotation domain is the double of the reflection domain of its starred signature (Section 6.8 of the domain design, DOM-23 to DOM-26). Every pairing preserves orientation. It has the centre of its reflection domain, so `732` and `*732` show the same tiling in the same place (`DEC-12`).

RND-31. The renderer and `fold` MUST fold a point of a rotation domain by the steps of Section 5.3, with the same tolerance constant and order of operations and no branch on the kind of a side, because the loop reads each pairing as a matrix and each orientation as a flag, and a second fold would be the second implementation that RND-7 forbids.

RND-32. A change to the support of rotation domains MUST NOT change any decision, colour, statistic, or golden file of a reflection domain, because `just update-golden` rewrites every golden file, so a changed image could enter the repository unnoticed. The rules that cite this reason (RND-39, RND-61, RND-70, RND-75, RND-79, and RND-87) protect the golden files of what they name in the same way.

RND-33. For a domain with no side whose orientation is `Reversing`, `Fill::Parity([c_0, c_1])` MUST give $c_0$ to every converged sample that is not a border sample, and `Renderer::new` MUST NOT refuse such a fill, because every fold of such a domain has an even parity, and refusing a fill that the library can draw is a choice of the command line (`DEC-32`).

RND-34. The border test MUST run over the sides of the domain only, so that the doubled wall inside a rotation domain draws no border, because a border there would draw the tiling of the reflection domain.

The border test measures the distance to the whole wall of a side, which is correct for a convex domain. That a double is convex is part of `UNV-31`. That it is a fundamental domain follows from Theorem 12 of [SOLOMYAK2020] and Theorem 6.14 of [SERIES2013] for the hyperbolic plane, under hypotheses that `UNV-30` and `UNV-31` cover (Sections 4.1, 4.2, 4.9, and 4.10 of the domain reference).

### 5.12. Coset Fill

A coset fill gives each tile the paint of its coset in a colouring of `escher-group`: a subgroup of finite index $k$ of the group that the side presentation presents. `escher-group` owns `colour_of`, the rule from a side sequence to a coset colour (GRP-37 and GRP-38 of the group design, `DEC-40`, `DEC-45`).

`CosetFill::new` checks these conditions, in this order:

1. The domain has a side presentation.
2. The coset table of the colouring has one generator for each side of the domain.
3. Every relator of the side presentation returns each coset of the colouring to itself.
4. The number of paints equals the colour count $k$.

RND-36. `CosetFill::new` MUST return `InvalidOption` for the first of these conditions that fails, because a colouring that breaks one belongs to another presentation, and a list of another length leaves a coset without a paint or a paint without a coset.

Condition 3 traces the base of each relator once from each coset and requires the exponent to be a multiple of the length of each cycle of that permutation, so its cost does not grow with the exponent.

RND-41. `Renderer::new` MUST return `InvalidOption` for a coset fill built for another side presentation than that of the domain, and for a coset fill with an image fill on a domain without a mask polygon (RND-63), because the colouring does not colour the tiles of that domain, and an image fill takes its value through the mask polygon. Apart from the centre corner (RND-80), the centre of the view (RND-88), the fills of another domain (RND-68, RND-76), and a mask map that cannot be computed (RND-63), it MUST give no other error, because every other combination of options is valid (Section 3.2). It compares side presentations and not domains, so `*2222` with another `aspect` shares every colouring.

RND-37. For `Fill::Cosets`, the renderer MUST give a converged sample that is not a border sample the paint of its coset colour, MUST compute the coset colour of the fold through `colour_of` only, and for a ring MUST then apply only the coset permutation of the repeat, which `CosetTable::image_by_sides` gives (Section 5.41), because a second trace in this crate could read the sequence in another order. RND-36 and RND-41 ensure that every side sequence has a coset colour, so the renderer has no fallback colour and states the invariant as an `expect` whose message starts with `internal error:`.

The domain itself takes coset colour 0. The first side of the sequence acts last in the element of the tile, so the coset cannot be carried forward through the fold as one number, and the renderer traces the sequence after the fold and the border test. A border sample runs no trace.

RND-38. For a coset fill or a whole-face fill, the renderer MUST record the side sequence of each rendered sample in a buffer that each call of `render_rows` or `render` allocates once, clears before each sample, and grows to at most the fold cap, with one byte for each side index, and MUST carry no value from one sample to the next, because the colour of a sample must depend only on its own fold (RND-3). With any other fill, a render records nothing. `locate` and `tile_rows` record the sequence for every fill, because it gives the tile (Section 5.39). Every built domain has a side presentation, and so at most 256 sides (DOM-35 of the domain design). An index therefore fits a byte, which the code states as an `expect`.

RND-39. A change to the coset fill MUST NOT change any decision, colour, or statistic of `Fill::One` or `Fill::Parity`, for the reason of RND-32.

On a rotation domain the pairings are not involutions, so a trace without the inversion of `colour_of` gives the mirror image of the correct colouring, which is also perfect. A test that checks only that the colouring is perfect passes with that defect.

The colouring `1a` gives the image of `Fill::One`, and the reversal parity colouring the image of `Fill::Parity`, byte for byte.

That the colouring by cosets is perfect is Lemma 2.1 of [FRETTLOH2008] for the triangle tilings $T_{p,q}$ under $G_{p,q}$ (Sections 4.1 and 4.2 of the colourings reference). For every other group, and for the reading of the side sequence and its trace, it is `UNV-17`.

### 5.13. Hyperbolic Reflection Polygons

The domain design builds the polygon of `*p1...pn` at any accepted shape, and the double of its default shape for `p1...pn` (Sections 6.8 and 6.10 of the domain design). The renderer needs no rule of its own for them. Vertex 0 lies on the positive first axis (`DEC-49`). That the built polygon has the corner orders of the signature rests on `UNV-6`, `UNV-7`, and `UNV-27`.

### 5.14. Wallpaper Domains

The sides of a wallpaper domain are mirrors, or are paired by translations, half-turns, the rotations of a kite, or glide reflections (Section 6.13 of the domain design). No step of the renderer reads the kind of a side.

RND-43. The renderer and `fold` MUST fold a point of a wallpaper domain by the steps of Section 5.3, with no branch on the kind of a side, and MUST count a step across a glide reflection as a reversal, because a fold that did not count it would give the parity fill the wrong coset of the orientation-preserving subgroup.

RND-44. The border test MUST run over every side of a wallpaper domain, mirror or paired, with one border width and one border colour, because a tile is a copy of the domain, so its whole boundary is drawn (`DEC-55`).

The canonical view puts the centre of the rectangle or parallelogram of the domain at the centre of the image, or for a kite the centre of its generating triangle (`DEC-12`). For `2222` this is the centre of its generating rectangle at every `skew`.

Tiles and borders of several groups coincide, so they share pictures at the same `aspect`:

- With `Fill::Parity`, `**` and `22*` give one image, and `*x`, `22x`, and `*2222` give one image.
- With `Fill::One`, the six rectangular groups give the image of `*2222`, `4*2` that of `442`, and `3*3` that of `632`.

A user tells these groups apart by their colourings by id. A golden image of the parity fill cannot tell them apart either, so each of the nine groups has a golden image of a colouring that no other of them gives.

That each domain is a fundamental domain follows from Theorem 4.14 of Epstein and Petronio, whose hypotheses `verify()` checks (Section 4.9 of the domain reference). That each construction gives the group of its signature is `UNV-11` and `UNV-33`.

### 5.15. Spherical Group Domains

Section 6.16 of the domain design builds these domains, whose sides are mirrors or are paired by rotations or rotary reflections. No step of the renderer reads the kind of a side.

RND-46. The renderer and `fold` MUST fold a point of a spherical group domain by the steps of Section 5.3, with no branch on the kind of a side, and MUST count a step across a rotary reflection, including the antipodal map, as a reversal, for the reason of RND-43.

RND-47. The border test MUST run over every side of a spherical group domain, mirror or paired, with one border width and one border colour, for the reason of RND-44 (`DEC-55`, `DEC-61`).

RND-49. For a domain with no side, which is the domain of `1`, `fold` MUST return every point that passes step 2 of Section 5.3 as converged in zero steps, the border test MUST mark no sample as a border sample, and `Renderer::new` MUST accept the domain with every fill that it accepts for another spherical domain, because the trivial group has one tile, the whole sphere, and an error or a special case would refuse a domain that the loop already draws (`DEC-58`).

The kites keep the placement of the doubles that they reuse, so `3*2` lies where `*432` lies, `2*n` where `*(2n)22` lies, and `n*` where `*n22` lies. The lunes of `nx` keep that of `*nn`, and the lune of order 1 and the domain of `1` have the centre $(0, 0, 1)$ (`DEC-12`).

In the canonical view, `*` and `x` show one tile, the front hemisphere, and `1` shows a plain shaded ball. Several groups share pictures:

- With `Fill::Parity`, `nx` gives the image of `*nn`, and `x` that of `*`.
- With `Fill::One`, `n*` gives the image of `n22`, `2*n` that of `(2n)22`, and `3*2` that of `432`.

No colouring is known whose picture tells `n*` from `n22` or `nx` from `*nn`. Only the orders 2, 3, and 5 of `n*` and 1, 3, and 5 of `nx` were tried. Therefore no test of this crate catches a domain of `n*` or `nx` built for the wrong group. The certificate of DOM-64 of the domain design carries that burden.

That each construction gives the group of its signature is `UNV-11` and `UNV-34`.

### 5.16. Hyperbolic Models

The option `model` chooses the hyperbolic model. Every model leads to the same point of the hyperboloid, with screen tangents of its own, so every later step runs unchanged.

RND-50. With `HyperbolicModel::Disk` at the canonical view, the renderer MUST compute the points and screen tangents of a hyperbolic domain by the operations of Sections 5.1 and 5.2 and no other, because another order of operations, such as a multiplication by an identity Jacobian, can move a sample across a border and change a committed image.

For the other models, the renderer maps each sample in these steps:

1. Compute the screen point $v = \left(\left(p_1 - \frac{W}{2}\right) h, \ \left(\frac{H}{2} - p_2\right) h\right)$ with the scale $h$ of the model in the table below.
2. Compute the model position $w$ from $v$ by the table.
3. Call `hyperbolic::disk_from_half_plane`, `disk_from_band`, or `disk_from_klein` on $w$, which returns the disk position $z$ and the model Jacobian $J$. On `None` the sample is an outside sample (GEO-28 of the geometry design).
4. Map $z$ to the point $x =$ `hyperbolic::from_disk(z)`. On `None` the sample is an outside sample.
5. Compute the screen tangents $T_k = h \left(J_{1k} D_1 + J_{2k} D_2\right)$ for $k$ of 1 and 2, where $D_1$ and $D_2$ are $T_1 / h$ and $T_2 / h$ of Section 5.2 at $z$.

The canonical view of each model is the owner's decision `DEC-76`:

| Model | Scale $h$ | Model position | Centre of the image | Edges of the image |
| --- | --- | --- | --- | --- |
| Disk | Section 5.1 | Section 5.1 | The centre of the disk | A margin $m$ on the shorter side |
| Half-plane | $2/H$ | $w = v + (0, 1)$ | The point $i$ | The real axis lies on the bottom edge |
| Band | $2/H$ | $w = v$ | The band position 0 | The lines $w_2 = \pm 1$ lie on the bottom and top edges |
| Klein | Section 5.1 | $w = v$ | The centre of the Klein disk | A margin $m$ on the shorter side |

The centre of the image is then the image of the centre of the disk in each of these models. At another zoom, the position $v$ is magnified about the centre of the image, so the edges of the model no longer lie on those of the image. A wider image shows more of the half-plane or the band along the first axis.

RND-51. For the half-plane, the band, and the Klein model, the renderer MUST compute each sample by the steps of this section, and MUST take the disk position and the model Jacobian from `escher-geometry` only, because a second copy of a model map could differ from the one that the tests of `escher-geometry` check.

RND-52. The fold, the border test, and the colour of a sample MUST NOT read the hyperbolic model, because the model changes only the point and the screen tangents with which a sample enters the fold, and a branch after the lift would give the borders of one model a rule of their own (`DEC-28`, `DEC-74`).

The model Jacobian carries the stretch of the model into the screen tangents, so the border estimate needs no scale factor, also in the Klein model, whose metric differs by direction (Section 3.1 of the geometry reference).

Sections 7.5 to 7.7 of the geometry design give the sources of the maps. The band map is `UNV-13`, and the owner chose the half-plane map (`DEC-75`). No source states the Jacobians or the tangents (Section 10).

### 5.17. Intrinsic Border

`BorderUnit::Intrinsic` draws a border whose width is a length in the geometry of the domain, for every geometry. The wall distance $d_i$ is `hyperbolic::wall_distance`, `euclidean::wall_distance`, or `spherical::wall_distance` of the covector $c_i$ and the folded point, which the renderer passes without normalizing it (GEO-32 of the geometry design, `DEC-80`). Section 5.6 of the geometry design gives the formulas and their sources (`UNV-14`).

RND-54. With `BorderUnit::Intrinsic`, the renderer MUST mark a converged sample as a border sample exactly when, for some side $i$ of the domain, the expression `!(d_i >= half_width)` is true, because the negated comparison makes a NaN wall distance give a border sample rather than a fill colour, as in RND-9. RND-34, RND-44, and RND-47 hold for this test too.

RND-55. With `BorderUnit::Pixels`, the renderer MUST compute every sample by the operations that it uses without the option, because a changed operation can move a sample across a border and change a committed image.

RND-56. The intrinsic border test MUST NOT read the hyperbolic model, the image size, the sample grid, or the screen tangents, because the intrinsic width is a property of the geometry, so a point is a border sample in every model and at every size, or in none, up to the rounding with which each model reaches it.

Where a tile is smaller than a pixel, such as near the limit circle, an intrinsic border is narrower than the spacing of the samples, so it breaks into separate samples or vanishes. Supersampling does not prevent this.

On a hyperbolic or spherical domain, the intrinsic unit calls an inverse hyperbolic sine or an arcsine of the platform mathematics library for each sample and side, and the band model a complex hyperbolic tangent for each sample. In every other case the library enters an image only through the domain, the viewing matrix, the placement isometry, the mask map, and the sRGB transfer function.

### 5.19. Polygon Masks

`Masks::render` draws the polygon mask of one colour: the mask polygon in white on black, with a border inside each edge in the code colour of that edge (`DEC-94`, `DEC-98`). Every mask of one colouring shows the same polygon in the same place.

The mask placement puts a flat polygon $P$ in an image of $W$ by $H$ pixels. With $S = \min(W, H)$, $m = 1/32$, and the bounding box of $P$ with the width $w_P$, the height $h_P$, and the centre $b$, a point $p$ of the plane of $P$ has the image position

$$q = \left(\frac{W}{2} + \sigma (p_1 - b_1), \ \frac{H}{2} - \sigma (p_2 - b_2)\right), \qquad \sigma = \min\left(\frac{W - 2mS}{w_P}, \ \frac{H - 2mS}{h_P}\right)$$

in pixels. The second axis of $P$ points up.

`Masks::new` finds the pairs of colours that occur across side $j$ from the coset table:

1. Start from the pair $(0, b_j)$ with $b_j$ = `colour_of(&[j])`, the colour of the neighbour of the domain across side $j$ (`UNV-17`).
2. Close the set of pairs under applying the column of each generator of the table to both members of a pair at once.

Each pair $(a, b)$ makes edge $j$ of colour $a$ meet edge $p$ of colour $b$, with $p$ the partner of $j$. Every edge of a seam class takes one code colour in every mask of the colouring, so the artwork along all of them must agree. A colouring whose subgroup is normal has at most two edges in each class.

The seam classes are numbered from 0 to $N - 1$ in the order of their first edge, by colour and then by side. With $h = 6s/N$, $k = \lfloor h \rfloor$, and $f = h - k$, the code colour of class $s$ has these values $v$, each stored as the 8-bit sRGB value $\mathrm{round}(255 v)$:

| $k$ | 0 | 1 | 2 | 3 | 4 | 5 |
| --- | --- | --- | --- | --- | --- | --- |
| Red, green, blue | $(1, f, 0)$ | $(1 - f, 1, 0)$ | $(0, 1, f)$ | $(0, 1 - f, 1)$ | $(f, 0, 1)$ | $(1, 0, 1 - f)$ |

For every $N$ up to 896, which is 64 colours times 14 sides, the code colours differ from each other and from black and white.

The marks show how edges meet, so that marked ends meet marked ends. The first edge of a class has its marked end at its start, vertex $j - 1$. An edge $p$ that edge $j$ meets takes its marked end at the vertex onto which $P_j$ maps the marked end of $j$. For the kinds `Rotation` and `Translation`, vertex $j - 1$ goes to vertex $p$. For `Mirror`, `GlideReflection`, and `RotaryReflection`, it goes to vertex $p - 1$. The other end goes to the other vertex (check 2 of Section 8.2 of the domain design). `Masks::new` carries the marked end in this way through the class. When the carrying reaches an edge with both ends, every edge of the class has a mark at both ends, and its artwork must match itself reversed (point 51 of Section 12.3).

For each sample, `Masks::render` takes these steps:

1. Compute the screen position by Section 5.1 and the point $p$ of the plane of $P$ by the inverse of the mask placement.
2. When $p$ lies strictly outside the line of some edge, the sample is black.
3. Otherwise take the edge $j$ whose line is nearest to $p$, the lowest index at a tie, at the distance $\delta_j$. When edge $j$ is one half of a split side, replace $j$ by the half that the rule below gives, and keep the distance. When $\sigma \delta_j < S/64$, the sample lies in the border of edge $j$. It is black when the foot of the perpendicular from $p$ to edge $j$ lies at most a quarter of the length of the edge from a marked end, and takes the code colour of edge $j$ otherwise.
4. Every other sample is white.

A mask always uses the 4 by 4 sample grid, and each pixel is the mean of Section 5.6. It runs no fold.

Two consecutive edges of $P$ are the halves of a split side when they run in the same direction and the sine of the turn between them is below $10^{-9}$ in absolute value. In `2*22`, for example, a half-turn splits a side at its midpoint. The lines of both halves are equally near up to rounding, so the position of $p$ along the side chooses the half. It is the second half when $p$ lies past the vertex between them by more than $10^{-9}$ of the length of the whole side, and the first half otherwise.

RND-58. `Masks::render` MUST compute each sample by the mask placement and the steps of this section, MUST give every edge of a seam class the same code colour and the marks of this section, and MUST read no render option, because an image fill reads its image through the same placement, the user matches the edges by their code colours and marks, and a mask that depended on the options of a later render would have to be painted again for each of them.

Two masks laid edge to edge with their marks together show the seam of the render, turned for a pairing that preserves orientation and mirrored for one that reverses it. Copies need not close up around a vertex (`DEC-94`).

### 5.20. Image Fills

An image fill is a texture on the domain. Its value at a folded point $x$ is the image sampled at the image position of $M(x)$ under the mask placement at the pixel size of the image (`DEC-88`), which a picture placement can move. Every tile of the colour shows the same picture, and a mirrored tile shows it mirrored (`DEC-66`). On the ball the value is shaded like every fill colour.

The value comes from these steps:

1. Compute $M(x)$ by Section 5.23. A step that gives the fallback gives it here.
2. Compute the image position $q$ of $M(x)$ by the mask placement at the width $W$ and the height $H$ of the image.
3. For `Paint::Placed`, replace $q$ by the position $q'$ of the picture placement below.
4. When a coordinate of $q$ is not finite, or $q$ lies outside $[0, W] \times [0, H]$, give the fallback, which is the backing colour $b$: the `backing` of a `Paint::Placed` that has one, and the background otherwise (`DEC-89`).
5. Otherwise, sample the image bilinearly at $q$.

A `PicturePlacement` moves the image under the flat polygon, which stays where it is:

| Value | Meaning | Default | Accepted |
| --- | --- | --- | --- |
| `offset` | The shift $d$ to the right and down on the mask, in units of the shorter side of the image | $(0, 0)$ | Each coordinate from -10 to 10 |
| `angle` | The clockwise turn $\alpha$ on the mask about the centre of the image, in radians | 0 | Any finite number |
| `scale` | The magnification $s$ about the centre of the image | 1 | 0.05 to 20 |

`PicturePlacement::new` refuses any other value. `PicturePlacement::nearest` moves each coordinate of the offset and the scale to the nearest accepted value, for a placement that a person drags. It returns `None` when a value is NaN or the angle is not finite.

With the centre $k = (W/2, H/2)$ and the shorter side $S = \min(W, H)$, the position is by definition

$$q' = k + \frac{1}{s} R(-\alpha) \, (q - k - S d), \qquad R(\alpha) = \begin{pmatrix} \cos \alpha & -\sin \alpha \\ \sin \alpha & \cos \alpha \end{pmatrix}$$

The mask placement keeps the polygon inside the image, so at the default placement the image covers the whole tile. The offset is relative to the size of the image, so an image of the same shape and another size keeps its place. `PicturePlacement::inverse` returns this map from $q$ to $q'$ for positions relative to $k$ in units of $S$.

Texel $(u, v)$, counted from the top left, has its centre at $(u + 1/2, \ v + 1/2)$. Its value is its colour $l$ in linear light composited over the backing colour, $t = \omega l + (1 - \omega) b$, with $\omega$ the alpha byte divided by 255. With $a = q_1 - 1/2$, $u_0 = \lfloor a \rfloor$, $f = a - u_0$, and $v_0$ and $e$ formed in the same way from $q_2$, the value is

$$(1 - f)(1 - e) \, t_{u_0 v_0} + f (1 - e) \, t_{u_1 v_0} + (1 - f) e \, t_{u_0 v_1} + f e \, t_{u_1 v_1}$$

with $u_1 = u_0 + 1$ and $v_1 = v_0 + 1$, each index clamped to the texels of the image.

RND-59. The value of an image fill MUST come from the steps of this section, from the folded point, the paint of its colour, and the background only, and MUST NOT depend on the hyperbolic model, the viewing rotation, the size of the render, the sample grid, or the border, because the texture is fixed to the domain, and an image painted over a mask fills the tiles as the mask shows only then.

RND-60. The sampling MUST interpolate in linear light the texels composited over the backing colour, MUST give that colour as the fallback, and MUST return a finite colour with each channel in $[0, 1]$ for every folded point, because the crate averages samples in linear light, and a value outside that range breaks the invariant of `Colour`.

RND-61. A change to the image fills MUST NOT change any decision, colour, or statistic of a coset fill of solid paints, for the reason of RND-32.

RND-91. `Paint::Image` MUST read the image at $q$ with no product with a default placement, for the reason of RND-81.

The renderer computes no level of detail, so where a tile is much smaller than the image, the samples alias it. An image of any size works, because the polygon is placed at that size. A domain with other shape parameters than those of the masks can have another mask polygon, so the painted images then no longer match.

Folding the point and sampling an image there follows SymmHub, and the mirrored lookup follows Nelson and Zucker (Section 10 of the rendering reference).

### 5.21. Image Decoding

`Image::decode_png` reads one PNG image from the reader that the caller gives, so the crate opens no file. It accepts every colour type at a bit depth of 8 or less, interlaced or not. Each texel holds 8-bit red, green, blue, and alpha: indexed colour and lower bit depths are expanded, greyscale fills three equal channels, a tRNS chunk becomes alpha, and an image with neither takes the alpha 255. The samples are read as sRGB whatever colour chunk the file holds, and only the default image of an animated PNG is read. An image with 16 bits per channel is refused (`DEC-90`).

`Image::texels` gives these bytes row by row from the top, with the colours not multiplied by the alpha, so that a caller can show the image outside a tiling. `Image::from_rgba8` makes an image from bytes in the same layout, for a picture that the caller draws itself. It checks the size first and then the number of bytes.

`decode_png` takes these steps, in this order:

1. Read the width, the height, and the bit depth from the header.
2. Check each side, then the number of pixels, both against the row `size` of Section 4.1 through the function that `build` uses, and then the bit depth, at most 8 (`DEC-92`). `png` refuses a side of 0 at step 1, so that call gives `Decoding`.
3. Allocate the texels and decode the image.

RND-62. `Image::decode_png` MUST make the checks of step 2 before it allocates a buffer whose size depends on the width or the height, MUST return `LimitExceeded` for an image over a limit and `Decoding` for one with 16 bits per channel and for a stream that cannot be read or is not a valid PNG image, and MUST NOT panic, because the file is untrusted, and a header that names a large image would otherwise make the crate allocate that memory before any check.

The crate bounds the working memory of the decoder besides the texels at $2^{24}$ bytes through `png::Limits`. The bound limits no image size. Text and colour profile chunks of any length are skipped, because the crate tells `png` to ignore them. An Exif chunk larger than the bound gives `LimitExceeded` with the text of the memory limit, one of at most half the bound decodes, and one between them does either, depending on `png` (Section 12.1).

`Image::decode_jpeg` reads one JPEG image with 8 bits per channel, baseline or progressive, in greyscale, colour, or CMYK. It reads the samples as sRGB, ignores a colour profile as `decode_png` does, and gives every texel the alpha 255. It turns or mirrors the image by the orientation in the first Exif segment, because a camera stores a photo as its sensor lies. The size of the `Image` is that of the upright photo. Damaged Exif data counts as no orientation, because the picture itself is still good.

RND-95. `Image::decode_jpeg` MUST check the size and the bit depth from the header, by the limits of step 2, and then the length of the stream, before it allocates a buffer for the pixels, MUST return `LimitExceeded` for an image over a limit and `Decoding` for every other failure, and MUST NOT panic, for the reason of RND-62.

A stream with fewer bytes than the number of pixels divided by 1024, rounded down, counts as damaged, so a short file that names a large image costs no memory. That every valid file has at least that many is `UNV-59`.

These images are refused as not supported, with texts of their own, because such a file is not damaged:

- Lossless, hierarchical, and arithmetic-coded images.
- Images with two or more than four channels.
- Images with a subsampling that the decoder cannot combine: a channel has the horizontal factor 3, or a vertical factor above 1 that is smaller than the largest vertical factor of the image.
- Images whose header lacks the height, and images of more than 100 scans.

Comments and application data that neither the colours nor the orientation need, such as colour profiles, do not reach the decoder, also between scans, so their length costs no memory.

A stream that ends before the end marker, and a scan that the decoder finds damaged, are refused. `decode_jpeg` decodes the scans in the strict mode of `zune-jpeg`, because the decoder otherwise accepts some files that end early and returns a partial image.

Two limits remain. The colours of a CMYK image are approximate, because no profile converts them. JPEG has no checksum, so damage that still decodes gives a wrong picture and no error. For example, an image in several scans that lacks part of its data but still has its end marker can open with those parts missing.

### 5.22. Mask Polygon

The mask polygon $P$ of a domain with $m$ sides has $m$ vertices $P_0, \ldots, P_{m-1}$, counterclockwise. The owner decided that a mask is a flat polygon (`DEC-93`) and that masks laid edge to edge show the true seam (`DEC-94`), so the two edges of a pair of sides need equal lengths.

The first of these rules that applies gives $P$ (`DEC-95`):

1. Euclidean domain: $P_j$ is the plane position of vertex $V_j$, so $P$ is the domain itself.
2. Hyperbolic domain: $P$ is the image of the domain under the conformal map, with the flat angles of Section 5.40. An outline fixes only its size, turn, and position. For a triangle or the double of one, the outline is the polygon that rule 3 or 4 gives. For any other domain it is the Klein outline, whose vertex $j$ is the Klein position $(y_1/y_3, \ y_2/y_3)$ of $y = T V_j$, from equation (6.1.2) of [RAT] (Section 4.2 of the geometry reference), with $T$ = `hyperbolic::inverse(hyperbolic::translation(C))` for the centre $C$ of Section 5.23.
3. Spherical domain with three sides, all mirrors: the flat triangle of the angle rule below.
4. Spherical double of a reflection triangle $F$, with four sides $m = 2n - 2$ for $n = 3$: the vertices $V_0, V_1, V_2$ of $F$ are the vertices $W_0, W_2, W_3$ of the domain. The flat triangle $P_F$ of $F$ comes from rule 3, with the corner angles of $F$ at $V_0$ and $V_1$ taken as half those of the domain at $W_0$ and $W_{n-1}$, and the angle at $V_2$ as that at $W_n$. $P$ takes $P_F$ at the vertices $W_0$ and $W_{n-1}$ to $W_{2n-3}$, and the reflection of vertex $n - k$ of $P_F$ in the line of its edge 1 at vertex $W_k$ for $k$ from 1 to $n - 2$ (Section 6.8 of the domain design).

The angle rule gives the flat triangle of a triangle with the corner orders $n_0 \ge n_1 \ge n_2$ and the corner angles $\alpha_j = \pi / n_j$. The owner decided to keep the right angle where there is one, then the angle of the next smallest order, and to adjust the last corner (`DEC-94`):

| Case | $\beta_0$ | $\beta_1$ | $\beta_2$ |
| --- | --- | --- | --- |
| $n_2 = 2$ and $n_1 \ge 3$ | $\pi - \alpha_1 - \alpha_2$ | $\alpha_1$ | $\alpha_2$ |
| $n_1 = n_2 = 2$, the spherical `*n22` | $\alpha_0$ | $\pi - \alpha_0 - \alpha_2$ | $\alpha_2$ |
| $n_2 \ge 3$ | $\alpha_0$ | $\alpha_1$ | $\pi - \alpha_0 - \alpha_1$ |

The triangle has $P_2$ at the origin, $P_0 = (1, 0)$, and $P_1$ at the distance $\sin \beta_0 / \sin \beta_1$ from $P_2$ in the direction at the angle $\beta_2$ from the first axis. A triangle with an angle $\beta_j \le 0$ has no flat triangle, which happens only for `*222`.

No rule applies to these domains, which have no mask polygon (`DEC-96`):

- The domains with fewer than three sides: those of `*nn`, `nn`, `nx`, `*`, `x`, and `1`.
- `*222`, `222`, and `2*`.

Rule 4 covers the spherical group domains of `3*2`, every `2*n`, and `n*` with $n \ge 3$, and the kites of `n22` with $n \ge 3$.

RND-63. `Masks::new` and every `Renderer` that needs them MUST take the mask polygon and the mask map from one computation, that of `PictureMap`, by the rules of this section, because the masks and the image fills of one domain must use one polygon for a painted image to fill the tiles as the mask shows. `Masks::new`, and a constructor of `Renderer` for an image fill, MUST refuse with `InvalidOption` a domain to which no rule applies, or whose centre $C$ or Klein outline cannot be computed, and with `Numerical` a domain whose mask map cannot be computed (Section 7.2).

These two compute the map at once. For `Fill::One`, `Fill::Parity`, and a coset fill of solid paints, `locate` and `picture_outline` compute it when they first need it (Section 5.39), so a plain render does not pay for it.

### 5.23. Mask Map

The mask map $M$ carries each point of the domain to a point of its mask polygon, and each side onto its edge, so that two edges that a pairing glues read a point of the seam alike. For a hyperbolic domain it is the conformal map of Section 5.40. This section specifies the map of the other domains, a radial map in a chart in which the walls are straight lines (`DEC-97`). That map is a continuous bijection that sends each side onto its edge in proportion to the distance along the side. On the sphere it is not smooth.

It uses these points, of which the renderer also needs $C$ for a hyperbolic domain (Sections 5.22 and 5.39):

- The centre $C$: the vertex sum of the domain, normalized with `normalize_point` of the geometry, or for a Euclidean domain the mean of its vertices. It is not `centre()`, so that the chart of the sphere holds every vertex of a kite.
- The flat centre $C'$: the mean of the vertices of $P$.
- The chart position $\hat{y}$ of a vector $y$: $y / y_3$ for a Euclidean domain, and $y / (C \cdot y)$ for a spherical domain.

The value at a folded point $x$ comes from these steps:

1. Compute $\hat{x}$ and $\hat{C}$. Give the fallback of Section 5.20 when $x_3 > 0$, or for a spherical domain $C \cdot x > 0$, is false, or when $\hat{x}$ is not finite.
2. When $\hat{x} = \hat{C}$, $M(x) = C'$.
3. With $r = \hat{x} - \hat{C}$, take the exit side $j$: the first side, in index order, with $\operatorname{turn}(\hat{V}_{j-1} - \hat{C}, r) \ge 0$ and $\operatorname{turn}(r, \hat{V}_j - \hat{C}) > 0$, where $\operatorname{turn}(a, b)$ is $a_1 b_2 - a_2 b_1$ for a Euclidean domain and $C \cdot (a \times b)$ for a spherical domain. When no side meets both conditions, give the fallback. Compute $e_j = c_j \cdot r$, give the fallback unless $e_j > 0$, and set $t^* = -(c_j \cdot \hat{C}) / e_j$.
4. Compute the boundary point $\hat{B} = \hat{C} + t^* r$. Normalize it to $B$ with `normalize_point` for a spherical domain, and give the fallback when that fails. For a Euclidean domain, $B = \hat{B}$.
5. Compute the fraction $\lambda = d(V_{j-1}, B) / d(V_{j-1}, V_j)$ with the function `distance` of the geometry, clamped to $[0, 1]$, and the flat boundary point $B' = P_{j-1} + \lambda (P_j - P_{j-1})$.
6. $M(x) = C' + (B' - C') / t^*$.

Step 3 takes the side by its sector of the chart, and not by the least value of $-(c_k \cdot \hat{C}) / (c_k \cdot r)$, because two sides on one wall have equal values.

RND-64. The renderer MUST compute the mask map by the steps of this section, or of Section 5.40 for a hyperbolic domain, from the domain only, because an image painted over a mask fills the tiles as the masks show only when every render of the domain uses the same map.

A point at a subnormal distance from $\hat{C}$ can reach the fallback of step 3 or 4. A folded point just outside the domain, within the tolerance of the fold, maps just outside $P$, which the margin of the placement keeps inside the image. `spherical::distance` loses accuracy for close points (Section 5.5 of the geometry design), so $M$ is less accurate near a vertex of a spherical domain. For a Euclidean domain, $M$ is the identity up to rounding.

### 5.24. Wythoff Construction

A Wythoff fill draws the faces of a Wythoff construction on a reflection triangle in place of its tiles (`DEC-68`). The construction follows Section 10 of the colourings reference.

Vertex $k$ is corner $k$ with the order $n_k$, and $n_0 \ge n_1 \ge n_2$. Side $j$ joins vertices $j - 1$ and $j$, with indexes modulo 3. Mark $k$ names the side opposite corner $k$, which is side $k + 2$, so side $j$ is active when mark $j + 1$ is on. Corner $k$ lies on sides $k$ and $k + 1$ (`DEC-99`).

`Wythoff::new` takes these steps, in this order:

1. Refuse a domain that does not have exactly three sides, each of kind `Mirror` (`DEC-107`).
2. Read the corner order $n_k$ as the integer nearest to $\pi / \alpha_k$, with $\alpha_k$ from `corner_angles()`.
3. Apply the face rule to each corner $k$, with $a_k$ the number of active sides through it. With $a_k = 0$ the corner has no face. With $a_k = 1$ its face has $n_k$ sides, and with $a_k = 2$ it has $2 n_k$ sides. A face of 2 sides is a digon, which drops out (`DEC-102`). The face types are the corners with a face, in the order of the corners.
4. Refuse marks that give no face type: every mark off, on `*n22` only mark 0 on, and on `*222` any one mark on.
5. Compute the generator point $G$ from the covectors $c_j$, which `escher-domain` stores for unit normals, by the number of active sides (`DEC-101`):
   - One active side $j$: $G = V_{j+1}$, the vertex opposite it.
   - Two active sides $a$ and $b$, with side $i$ inactive: $G$ = `wall_meet(c_i, c_a - c_b)`.
   - Three active sides: $G$ = `wall_meet(c_0 - c_1, c_1 - c_2)`.
   - On the sphere, negate the result of `wall_meet` when its dot product with the centre of the domain is negative.
6. For each active side $j$, compute the image $P_j G$, the perpendicular $q_j$ as the covector of `wall_through(G, P_j G)`, through `hyperbolic::covector` for a hyperbolic domain, and the foot $F_j$ = `wall_meet(c_j, q_j)`, negated on the sphere as in step 5.
7. For each corner $k$ with a face and each active side $j$ through it, record the sign $s_{kj}$ of $q_j \cdot V_k$.
8. Return `Numerical` if a call of step 5 or 6 returned an error, or if a value of step 7 is zero or not finite. No construction that steps 1 and 4 accept is expected to reach this, and one that does is a defect of the crate.

RND-65. `Wythoff::new` MUST build the construction by the steps of this section only, MUST refuse with `InvalidOption` at the first of steps 1 and 4 that refuses, and MUST return `Numerical` at step 8, because the faces, the borders, and the colours of one construction must rest on one generator point, and a point that misses a mirror by more than the rounding moves every edge of the tiling.

The edges of the tiling join $G$ to its images $P_j G$, so the segment from $G$ to $F_j$ is half an edge. For `*pq2` with $p \ge q \ge 3$, the marks `010` give the regular tiling $\{p, q\}$ and `100` its dual $\{q, p\}$. Section 5.28 gives the sources.

### 5.25. Face of a Sample

The renderer finds the face type of a converged sample from its folded point $x$ in these steps:

1. For each corner $k$ with a face, in the order of the corners, corner $k$ matches when no active side $j$ through it gives $s_{kj} (q_j \cdot x) < 0$.
2. The face type is the first corner that matches, or the last corner with a face when none does.

RND-66. With `Fill::Wythoff` and `Fill::WholeFace`, the renderer MUST find the face type of each sample by the steps of this section, through one private function of `wythoff.rs`, because the colour and the border of a sample both read the face type, and two computations could give one sample the colour of one face and the border of another.

That the perpendiculars cut the triangle into one region for each face is `UNV-39`. Under it, a sample that no corner matches lies within rounding of an edge of the tiling.

### 5.26. Borders of the Faces

With `Fill::Wythoff` and `Fill::WholeFace`, the borders lie on the edges of the faces (`DEC-104`). A converged sample with the face type $k$ is a border sample exactly when, for some active side $j$ through corner $k$:

- With `BorderUnit::Pixels`: `!(f.abs() >= half_width * g)` is true, with $f$ and $g$ the side value and the gradient size of Section 5.4 for $q_j$ in place of $c_i$.
- With `BorderUnit::Intrinsic`: `!(d_j >= half_width)` is true, with $d_j$ the `wall_distance` of $q_j$ and $x$.

RND-67. With `Fill::Wythoff` and `Fill::WholeFace`, the renderer MUST mark a border sample by the condition of this section, over the active sides through the corner of its face type only, and MUST NOT evaluate RND-9 or RND-54 over the sides of the domain, because the mirrors of the triangle cross the faces, and a border on one would draw the triangles that the construction hides.

The perpendicular of side $j$ separates the faces of the two corners of side $j$ and beyond $G$ crosses the region of the third corner, where it is no edge, so the test leaves it out there. RND-52 and RND-56 hold for this test.

### 5.27. Face Colours

A Wythoff fill holds one solid colour for each face type, in the order of the corners (`DEC-105`). It takes no image fill (`DEC-68`).

RND-68. `Renderer::new` MUST refuse with `InvalidOption` a `Fill::Wythoff` whose construction holds other covectors than the sides of its domain, compared bit for bit, and the renderer MUST give a converged sample that is not a border sample the colour of its face type, because a construction of another domain would place the faces of one triangle on the tiles of another.

RND-70. A change to the Wythoff fill MUST NOT change any decision, colour, or statistic of `Fill::One`, `Fill::Parity`, or `Fill::Cosets`, or any polygon mask, for the reason of RND-32.

### 5.28. Sources of the Wythoff Steps

| Section | Statement | Source |
| --- | --- | --- |
| 5.24 | The marks name the active mirrors, and the generator point lies on the other sides | [CBGS2008], p. 389, and [SCHULTE2016] (Section 10.2 of the colourings reference) |
| 5.24 | The generator points, the face rule, and the edges | [CLM1954] and [HAREL1993] for the sphere (Sections 10.1 and 10.2 of the colourings reference). `UNV-38` and `UNV-40` for the other planes |
| 5.24 | `010` gives $\{p, q\}$ and `100` its dual for `*pq2` | [CLM1954], p. 406 for the sphere and Table 8, p. 438 for the Euclidean plane (Section 10.3 of the colourings reference). `UNV-37` and `UNV-38` for the hyperbolic plane |
| 5.25 | The perpendiculars cut the triangle into the regions of the faces | `UNV-39`, which only two shaders by one author support (Section 10.6.3 of the colourings reference) |
| 5.26 | The border estimate on a perpendicular, and the distance to it | `UNV-15` and `UNV-14`, as for the sides |

### 5.29. Whole Faces

A whole-face fill puts a picture on every face of a tiling, turned or mirrored as an arrangement says (`DEC-110` to `DEC-113`), or upright (Section 5.44). An arrangement can use one picture for every face or several (`DEC-124`). The user paints each picture on its face mask, and nothing inside it has to be symmetric.

`WholeFace::new` accepts the regular constructions (`DEC-120`), which this section and Sections 5.30 to 5.32 treat, and the constructions with two or three face types, which Section 5.35 treats (`DEC-140`). A regular construction has exactly one face type, at a corner $c$ with one active side through it and $n_c \ge 3$, on a triangle whose corner 2 has the order 2 and whose corner $g = 1 - c$ has an order of at least 3. These are the marks `010`, with $c = 0$, and `100`, with $c = 1$, on `*pq2` with $p \ge q \ge 3$. Every other construction with one face type is refused, such as the dihedral tilings of `*n22` that the proposal `DEC-81` keeps out (point 58 of Section 12.3).

These are the parts of a regular construction:

- The face corner $c$ with the order $n = n_c$. The generator point is vertex $g$, a vertex of the tiling.
- The vertex mirror $v$: side 1, through vertices $c$ and $g$.
- The centre mirror $m$: the side through vertices $c$ and 2, side 0 for $c = 0$ and side 2 for $c = 1$.
- The edge side $e$: the side opposite vertex $c$, side 2 for $c = 0$ and side 0 for $c = 1$. It carries half an edge of the face, whose midpoint is vertex 2.
- The reference face $P$: the face centred at vertex $c$, which holds the whole domain.

`WholeFace::new` takes these steps, in this order:

1. Refuse a construction whose covectors differ from those of the sides of the domain, compared bit for bit.
2. For a construction with two or three face types, take the steps of Section 5.35 instead. Refuse a construction with one face type that is not regular.
3. Name $c$, $n$, $g$, $v$, $m$, and $e$.
4. Build the side presentation with `side_presentation()`, in which $s_j$ stands for side $j$, and refuse a domain without one.
5. Compute the angle $\psi$, the flat face polygon $Q$, and the flat reflections $A_m$ and $A_v$ of Section 5.31.
6. List the $2n$ stabilizer elements as the words $(s_m s_v)^j$ and $(s_m s_v)^j s_m$ for $j$ from 0 to $n - 1$, in the order of $j$, the rotation word before the reflection word, with the flat matrix $A_w$ of each word $w$. The first word is the identity.
7. Take as $\rho$ the one of $s_m s_v$ and $s_v s_m$ whose flat matrix carries the midpoint of edge 0 of $Q$ nearer to that of edge 1, $s_m s_v$ on a tie, and form for each edge $i$ the edge word $r_i = \rho^i \, s_e \, \rho^{-i}$, with $\rho^{-1}$ the other word.
8. Build the face mask map of Section 5.31. When it cannot be built, refuse nothing, and every picture sample gives the fallback.

Edge $i$ of the reference face is the image under $\rho^i$ of edge 0, the edge that holds side $e$, and $r_i$ is the reflection in its wall. That the $2n$ words are the stabilizer, and that the reference face is the union of the images of the domain under them, is `UNV-44`.

RND-71. `WholeFace::new` MUST build the whole face by the steps of this section, MUST refuse with `InvalidOption` at the first of steps 1, 2, and 4 that refuses, and MUST accept every regular construction of a domain that has a side presentation, because the stabilizer words, the edge words, and the flat polygon must rest on one numbering of the sides and edges, which `escher-scene` passes to the search of the arrangements (`DEC-115`).

### 5.30. Arrangements and Edge Pairing

An arrangement of a regular construction has a colour count $2nm$ and $m$ pictures, one for each orbit of its subgroup $K$ on the faces (`UNV-41` to `UNV-43`). $K$ may hold reflections and glide reflections (`DEC-112`). `escher-scene` finds the arrangements with `free_classes_of_index` of `escher-group`, from `presentation()`, `stabilizer()`, and the colour count (GRP-45 of the group design).

`WholeFace::edges`, `WholeFace::render_mask`, and `WholeFaceFill::new` check an arrangement in this order:

1. Conditions 2 and 3 of `CosetFill::new` hold (Section 5.12).
2. The colour count is a positive multiple of $2n$.
3. The picture steps below reach no coset twice.

The pictures come from these steps (`DEC-125`), where `trace(a, w)` is the coset that the word $w$ reaches from coset $a$:

1. Traverse the coset table breadth first from coset 0. At each coset, read the columns in order, generator $k$ and then its inverse for $k$ from 0. The reach word of coset 0 is empty. The reach word of a coset first reached from coset $a$ through the letter $x$ is that of $a$ followed by $x$.
2. Picture A starts at coset 0. Each further picture starts at the first coset in the order of the traversal that no earlier picture holds, its reference coset $c_X$ with the reach word $u_X$. Its reference face is $u_X P$.
3. The base word $h_X$ is $u_X$ when $u_X$ has an even number of letters, and $u_X s_m$ otherwise. The base coset is $b_X$ = `trace(0, h_X)`.
4. The cosets of picture $X$ are the traces from $b_X$ of the $2n$ words $w$ of step 6 of Section 5.29, and the stabilizer element of the coset `trace(b_X, w)` is the pair of $X$ and $w$.

A sample of the face $gP$ shows the picture of the coset `trace(0, g)`. That the pictures are the orbits is `UNV-51`, and that $h_X$ preserves orientation and carries $P$ onto the reference face of $X$ is part of `UNV-52`.

The edge pairing comes from these steps, for each picture $X$ and each edge $i$ from 0 to $n - 1$:

1. Compute $a$ = `trace(b_X, r_i)`.
2. Take its stabilizer element, the picture $Y$ and the word $w$.
3. The partner is the edge $j$ of $Y$ whose midpoint is nearest to the image under $A_w$ of the midpoint of edge $i$ of $Q$.
4. The neighbour is mirrored when $\det A_w = 1$ and turned when $\det A_w = -1$.

Edge $i$ of picture $X$ is written $Xi$, such as `B2`. An edge can meet an edge of its own picture, itself included. With base words of even length, the flag says how the mask of $Y$ lies against the mask of $X$. That the steps give the meetings of the tiling, as an involution with the same flag at both ends, is `UNV-45` for one picture, with Lemma 0.2 of [YUNCKEN2003] for the arrangements with no mirrored neighbour (Section 5.9.2 of the colourings reference), and `UNV-52` for several.

RND-72. The three operations MUST check an arrangement by the three checks of this section, in their order, and MUST compute the stabilizer elements and the edge pairing by the steps of this section, through one private function of `whole_face.rs`, because the pairing that `info` prints, the face mask, and the picture of each sample must rest on one reading of the coset table.

RND-77. The three operations MUST read the pictures by the picture steps of this section only, through the function of RND-72, MUST name them A, B, C, and so on in that order, and MUST take every base word of even length, because the listing of `info`, the masks, and the render must give one arrangement the same pictures and edge numbers, and the flags compare the masks as painted only under such base words.

`Colouring` guarantees a complete, standard coset table (Section 3.2 of the group design), so every trace reaches a coset and the pictures reach every coset. The code states both as an `expect` with an `internal error:` message.

### 5.31. Picture of a Sample

The flat face polygon $Q$ is the regular $n$-gon with the vertices $Q_k = (\cos \varphi_k, \ \sin \varphi_k)$, $\varphi_k = \psi + (2k + 1)\pi/n$, for $k$ from 0 to $n - 1$. Edge $i$ runs from $Q_{i-1}$ to $Q_i$, so the midpoint of edge 0 lies at the angle $\psi$ from the first axis (`DEC-117`).

The angle $\psi$ turns $Q$ so that a picture appears the same way up at the centre of the reference face in the default view as on its face mask (`DEC-122`). The default view is the canonical view of the Poincare disk, of the plane, or of the ball with the viewing rotation 0, whatever the options say, so a face mask depends on no view option and does not follow the centre corner (`DEC-132`). $\psi$ is `mu.y.atan2(mu.x)` for the vector $\mu$ of this table, and $-\pi/2$ when $\mu$ is zero:

| Geometry | $\mu$ |
| --- | --- |
| Euclidean | $(V_{2,1} - V_{c,1}, \ V_{2,2} - V_{c,2})$ |
| Hyperbolic | `hyperbolic::to_disk(T_c V_2)`, with $T_c$ = `hyperbolic::inverse(hyperbolic::translation(V_c))` |
| Spherical | $(w_1, w_2)$, with $w = V_2 - (V_c \cdot V_2) V_c$ |

Each picture $X$ has its own polygon $Q_X$ (`DEC-125`). With $H_X$ the product of the pairing matrices of the letters of $h_X$, in the order of the word, $\psi_X$ is the angle of the same table with $H_X V_c$ in place of $V_c$ and $H_X V_2$ in place of $V_2$. $Q_X$ is the polygon with $\psi_X$ in place of $\psi$, so $Q_X = R_X Q$ for the rotation $R_X$ by $\psi_X - \psi$ about the origin. For picture A, $H_A$ and $R_A$ are the identity.

In the plane and the disk, each picture appears the same way up at the centre of its reference face. On the ball this holds for picture A only. Another picture keeps the direction toward its edge 0, but can appear turned or squashed on its reference face, or lie on the far side of the ball (point 62 of Section 12.3).

Let $M_0$ be the midpoint of edge 0, and $G'$ the vertex of $Q$ that stands for the generator point, $Q_{n-1}$ for $c = 0$ and $Q_0$ for $c = 1$. $A_m$ is the reflection in the line through the origin and $M_0$, and $A_v$ that in the line through the origin and $G'$, each the matrix $2 d d^{\mathsf{T}} - I$ for the unit direction $d$ of its line. The flat matrix of a word $w = t_1 \cdots t_k$ is $A_w = A_{t_1} \cdots A_{t_k}$.

The face mask map $M_F$ carries a point of the domain to a point of $Q$ by one projection of the whole face from its centre (`DEC-116`):

1. Compute $y = T_c x$, with $T_c$ the inverse of the translation that takes $(0, 0, 1)$ to $V_c$. Give the fallback when $y_3 > 0$ is false. In the plane, $y_3 = 1$.
2. $\pi(y) = (y_1 / y_3, \ y_2 / y_3)$, which is the map to the Klein model or the central projection of the sphere (Sections 4.2 and 11.7 of the geometry reference).
3. $M_F(x) = B \, \pi(y)$, with $B$ the rotation and scaling that carries $\pi(T_c V_2)$ to $M_0$.

On the sphere, the map cannot be built when $V_2$, the midpoint of edge 0 of the reference face, lies outside the open half-sphere about $V_c$. This is the only such case.

The projection takes geodesics to straight lines (Sections 3.1 and 11.7 of the geometry reference), and in the plane $M_F$ is a similarity. That it takes a hyperbolic or spherical reference face onto $Q$, and each stabilizer element $w$ to $A_w$, is `UNV-57`.

The value of a converged sample that is not a border sample comes from these steps:

1. Compute the coset $a$ = `trace(c, w)` for the side sequence as the word $w = s_{i_1} \cdots s_{i_k}$. The start coset $c$ is 0, except in a ring (Section 5.41). This is the forward trace, and not the reversed trace of inverse columns of `colour_of`.
2. Take the stabilizer element of $a$, the picture $X$ and the word $w_a$, with its flat matrix, which `WholeFaceFill::new` computes once for each coset.
3. Compute $M_F(x)$. Its fallback, or a whole face without a face mask map, gives the backing colour $b$ of Section 5.20 here, and the background for a solid paint.
4. The picture point is $q = R_X A_{w_a} M_F(x)$, a point of $Q_X$.
5. Take the paint of picture $X$: its colour, or the value that steps 2 to 5 of Section 5.20 give for the flat point $q$, with the placement of $Q_X$ of Section 5.32 at the size of the image.

RND-59 and RND-60 hold for this value. The picture is whole on each face: it neither splits, doubles, nor bends at the mirrors through the centre of the face. It also continues across an edge as the masks laid edge to edge show, for which the two faces must read their common edge alike (`UNV-58`). That the steps give the right point of the picture is `UNV-46` for one picture and `UNV-53` for several.

RND-73. With `Fill::WholeFace`, the renderer MUST compute the value of each sample by the steps of this section, of Section 5.37, or of Section 5.44, from the folded point, the side sequence, the start coset, the fill, and in a ring its line only, through one private function of `whole_face.rs`, which takes the turn of an upright picture from `upright.rs`, because a picture that the render read through another map would not continue across the edges as the face mask shows.

RND-78. `WholeFaceFill::new` and `WholeFace::render_mask` MUST compute $\psi_X$ from the base word of the picture and from the geometry, the vertices, and the pairings that `WholeFace::new` copied from the domain, reading no render option, and the fill MUST read the image of picture $X$ only through the placement of $Q_X$ of Section 5.32, because the mask and the render must turn a picture by one angle for it to appear the same way up on both.

### 5.32. Face Mask

`WholeFace::render_mask` draws the face mask of one picture $X$ as Section 5.19 draws a polygon mask, with $Q_X$ in place of the mask polygon and through the same private function (`DEC-118`). The number of pictures selects the placement (`DEC-144`): the mask placement for one picture, and the arrangement placement of Section 5.37 for several, at one scale $\sigma_A$, so that every edge of every mask of the arrangement has one length in pixels. The placement is that of the render, so an image painted over a face mask lines up.

`WholeFaceFill::picture_mask` gives this mask with a larger polygon, for a caller that places each picture at its fit (`picture_fit`, Section 5.39). It divides the scale of the placement by the fit, or by 0.05, the least scale of a picture placement, where the fit is less. The border and the tick keep their depth in pixels. An image painted over this mask lines up when its picture placement has that divisor as its scale, no offset, and no angle.

The two edges of a meeting form one class, also across two pictures, and an edge paired with itself forms a class of its own (`DEC-111`, `DEC-124`). The edges are ordered by picture and then by number, and the classes take the code colours of Section 5.19 in the order of their least edge.

The marks follow the carrying of Section 5.19. The least edge $Xi$ of a class has its marked end at its start, vertex $i - 1$. Its partner $Yj$ has its marked end at its end, vertex $j$, when the neighbour is turned, and at its start, vertex $j - 1$, when it is mirrored. An edge paired with itself has one mark for a mirrored neighbour, and marks at both ends for a turned one, because its artwork must then match itself turned about the midpoint.

A black tick marks edge 0, from which a user counts the edges counterclockwise to place the numbers that `info --wythoff` prints (`DEC-123`). With $d = S/64$, the depth of the border, $\ell$ the length of edge 0 in pixels, and $\sigma$ the scale of the placement, a sample that lies inside the polygon is in the tick when $\sigma \delta_0 < 4d$ and the foot of its perpendicular to edge 0 lies at most $w/2$ pixels from the midpoint of edge 0, with $w = \min(d, \ \ell/4)$. The tick covers no mark. The render reads only the user's image, so a tick that the user keeps shows on every face.

RND-74. `WholeFace::render_mask` and the masks of `WholeFaceFill::picture_mask` MUST draw each sample by the placement that this section gives for each and the steps of Section 5.19, with the classes and marks of this section, MUST draw the tick after the border and the marks, and MUST read no render option, because the user matches edges by code colours and marks, lays the masks of `render_mask` edge to edge in an image editor, which needs edges of one length (`DEC-93`), and paints over a placement that the render has to share.

RND-75. A change to the whole-face fill MUST NOT change any decision, colour, or statistic of the other fills, or any polygon mask, for the reason of RND-32.

RND-76. `Renderer::new` MUST refuse with `InvalidOption` a `Fill::WholeFace` whose construction holds other covectors than the sides of its domain, compared bit for bit, because the picture of a face rests on the side sequence of the fold in the domain of the arrangement.

RND-79. A change to the support of several pictures MUST NOT change any result or face mask of an arrangement with one picture (`DEC-124`), or anything of the other fills or of `Masks`, for the reason of RND-32.

### 5.34. Placement of the View

One of two options moves the canonical view.

The option `centre` names the centre corner $V_k$, entry $k$ of `vertices()` (`DEC-130`, `DEC-131`, `DEC-134`). Its position is that of the corner angle on the line `Corner angles in degrees` of `escher info`, counted from 0. A flat vertex of angle $\pi$ is a corner too. The centred view shows $V_k$ where the canonical view shows the centre of the domain.

The option `view` holds a `View` with these values:

| Value | Meaning | In `View::HOME` | Accepted |
| --- | --- | --- | --- |
| `centre` | The tiling point at the centre of the image, as a vector of the linear model | $(0, 0, 1)$ | A positive multiple of a point of the geometry, within distance 7 of the origin in the hyperbolic plane and 65 in the Euclidean plane |
| `turn` | The counterclockwise turn of the picture about the centre of the image, in radians | 0 | Any finite number |
| `zoom` | The magnification about the centre of the image | 1 | 0.25 to 64 |

`View::HOME` fits every geometry. Any other centre belongs to one geometry, so a caller resets the view when the geometry changes. The limits do not depend on the image, so a stored view is valid at every size, in every shape, and in every hyperbolic model.

RND-88. `View::new` MUST return `InvalidOption` for a turn or a zoom outside this table, and `Renderer::new` MUST return it for a centre outside the table, after the check of RND-80 and before the checks of the fill, because the samples around a centre farther out can take a wrong tile, and only `Renderer::new` knows the geometry.

RND-80. `Renderer::new` MUST return `InvalidOption` when $k$ is not below the number of vertices of the domain, which includes every position on the domain of `1`, and MUST make this check before the checks of the fill, because a picture drawn in another view than the one that the user named would hide the mistake.

`Renderer::new` builds the placement isometry once (`DEC-135`). Let $T(x)$ and $R(\varphi)$ be the matrices that `translation` and `rotation` of the module of `escher-geometry` for the geometry give for the point $x$ and the angle $\varphi$. The isometry is $P = T(V_k)$ for a centre corner, and for a `View` with the centre $c$ and the turn $\theta$

$$P = T(c) \, R(-\theta)$$

| Geometry | Where the renderer applies $P$ |
| --- | --- |
| Hyperbolic, in every model except the ring (RND-99) | $P x$, $P T_1$, and $P T_2$, after the lift of Section 5.2 or step 5 of Section 5.16 |
| Euclidean | $P x$, $P T_1$, and $P T_2$, after Section 5.8 |
| Spherical | In Section 5.9, $P V^{\mathsf{T}}$, computed once, takes the place of $V^{\mathsf{T}}$ for a centre corner, and $P$ alone for a `View` |

The design adds no further turn about a centre corner. On the ball, the placement brings the corner to the front, and the viewing rotation then turns the ball. The light does not move.

The sources of the form of $P$ are in the geometry reference: Section 6.1 and equation 13 of [HT] in Section 7.1 for the hyperbolic plane, Section 12 for the Euclidean plane, and Section 11.1 for the matrices of the sphere.

RND-81. Without a centre corner, and with no `View` or one whose normalized centre is exactly the origin and whose turn is exactly 0, the renderer MUST compute every sample by the operations of the canonical view, and MUST NOT multiply by an identity placement, because an extra product can move a sample across a border and change a committed image, and the image of the home view would then differ from that of `escher render`. No test can detect every such product, so a reviewer checks this rule by reading the code.

RND-82. With a centre corner or a `View`, the renderer MUST apply the placement isometry to the point and to both screen tangents as the table states, after the lift and before the fold, and the fold, the border test, the fills, and the shading MUST NOT read the centre corner or the `View`, because every view draws the same tiling, and a later branch would give a moved picture a rule of its own (`DEC-136`).

The domain itself stays at the origin, because its walls and pairings are most accurate there (Section 6.3 of the domain design).

### 5.35. Several Face Types

One arrangement serves every kind of polygon, so that every edge matches, and a kind can need several pictures (`DEC-137`). This section extends Sections 5.29 to 5.32 to these constructions, with the marks in the order of the corners (`DEC-140`):

| Triangles | Two face types | Three face types |
| --- | --- | --- |
| `*pq2` with $p \ge q \ge 3$ | `001`, `101`, `011` | `110`, `111` |
| `*pqr` with $r \ge 3$ | `100`, `010`, `001` | `110`, `101`, `011`, `111` |
| `*n22` with $n \ge 3$ | `110`, `101` | `111` |
| `*222` | None | `111` |

In the coset table of an arrangement, no element other than the identity of the stabilizer of any type fixes a coset (`UNV-49`). An arrangement of index $t$ has $t / (2 n_k)$ pictures of the type at a corner of order $n_k$ (`UNV-50`), so $t$ is a multiple of the least common multiple $L$ of the $2 n_k$, which `WholeFace::index` returns.

Each face type at corner $k$, with $a_k$ active sides through it, has these parts, with side indexes modulo 3 (`DEC-141`):

- The number of sides $N_k$: $n_k$ when $a_k = 1$, and $2 n_k$ when $a_k = 2$.
- The centre mirror $m_k$ and the vertex mirror $v_k$: when $a_k = 1$, $m_k$ is the active side through corner $k$ and $v_k$ the other one. When $a_k = 2$, $m_k$ is side $k + 1$ and $v_k$ is side $k$.
- The stabilizer words: those of step 6 of Section 5.29 with $m_k$, $v_k$, and $n_k$ (`UNV-47`).
- The region $R_k$, the part of the domain that the face holds: when $a_k = 1$, the triangle $V_k$, $F_{m_k}$, $G$, and when $a_k = 2$, the quadrilateral $V_k$, $F_{k+1}$, $G$, $F_k$. The reference face $P_k$ is the union of its $2 n_k$ images (`UNV-48`).
- The domain edges: the segment from $G$ to $F_{m_k}$ is half of edge 0 of $P_k$, and when $a_k = 2$, the segment from $G$ to $F_{v_k}$ is half of edge 1. The edges are numbered counterclockwise.
- The flat face polygon $Q_k$: the regular $N_k$-gon of Section 5.31 at the angle $\psi_k$, with the circumradius $1 / (2 \sin(\pi / N_k))$, so that every edge of every $Q_k$ has the length 1.
- The flat points: the midpoints $M_0$ and $M_1$ of edges 0 and 1 of $Q_k$, and the vertex $G'$ that stands for $G$, which is $Q_0$ when $m_k$ is side $k + 1$ and $Q_{N_k - 1}$ when $m_k$ is side $k$.
- The flat reflections: $A_{m_k}$ in the line through the origin and $M_0$, and $A_{v_k}$ in the line through the origin and $G'$ when $a_k = 1$, or $M_1$ when $a_k = 2$.
- The angle $\psi_k$ and the face mask map $M_k$: those of Section 5.31 with $V_k$ in place of $V_c$ and the foot $F_{m_k}$, normalized with `normalize_point` for a hyperbolic or spherical domain, in place of $V_2$. For a picture $X$ of the type, $\psi_X$ takes $H_X V_k$ and $H_X F_{m_k}$, and $R_X$ is the rotation by $\psi_X - \psi_k$.

For a regular construction these parts are those of Sections 5.29 and 5.31, whose flat polygon has the circumradius 1.

`WholeFace::new` takes these steps after step 1 of Section 5.29:

1. Build the side presentation, and refuse a domain without one.
2. For each face type, in the order of the corners, compute the parts above. When a face mask map cannot be built, refuse nothing, and every picture sample of that type gives the fallback.
3. Compute $L$.

`WholeFace::stabilizer` returns the words of every type other than the identity, one type after the other. A reflection in a side through two corners with a face appears twice, which changes no result of the search.

RND-84. For a construction with two or three face types, `WholeFace::new` MUST build the whole face by the steps and parts of this section, MUST refuse only at step 1 of Section 5.29 and at step 1 of this section, and MUST accept every such construction of a domain that has a side presentation, because the stabilizer words of the search, the edges that `info` prints, and the polygons that the masks and the render share must rest on one naming of each type.

### 5.36. Pictures and Meetings of Several Face Types

`WholeFace::edges`, `WholeFace::render_mask`, and `WholeFaceFill::new` check an arrangement in this order:

1. Check 1 of Section 5.30.
2. The colour count is a positive multiple of $L$.
3. For each face type in turn, the picture steps reach no coset twice within that type.

The table is traversed once by step 1 of the picture steps of Section 5.30. Steps 2 to 4 then run for each type in the order of the corners, with its stabilizer words and $s_{m_k}$ in place of $s_m$. Every coset therefore has one stabilizer element for each type (`UNV-54`).

A picture is named by the position of its corner and its letter within the type, such as `1B`, and edge 2 of it is `1B2`. The pictures are numbered from 0 over all types, by corner and then by letter. `WholeFace::render_mask`, `EdgeMeeting::picture`, and the paints of `WholeFaceFill::new` use that number (`DEC-141`, `DEC-144`).

The meetings come from these steps, for each picture $X$ of the type at corner $k$ and each edge $i$ from 0 to $N_k - 1$ (`DEC-142`). A midpoint is always found as the nearest one:

1. Take the first stabilizer word $w$ of the type whose $A_w$ carries the midpoint of a domain edge $d$ to that of edge $i$ of $Q_k$, with $d = 0$ tried before $d = 1$ for each word.
2. Compute $a$ = `trace(b_X, w)`. Domain edge $d$ lies on the perpendicular of side $j$, which is $m_k$ for $d = 0$ and $v_k$ for $d = 1$. Let $c$ be the other corner of side $j$.
3. When corner $c$ has a face: take the stabilizer element of $a$ for the type at $c$, the picture $Y$ and the word $w'$. Take $d'$ = 0 when $j$ is the centre mirror of that type and 1 when it is its vertex mirror. Set $\sigma = 1$.
4. When corner $c$ has no face: let $e$ be the other side through $c$. Take the stabilizer element of `trace(a, s_e)` for the type at $k$, the picture $Y$ and the word $w'$. Take $d' = d$ and set $\sigma = -1$. Such a corner has the order 2 and one active side, and the step relies on the perpendicular of side $j$ lying on side $e$ there.
5. The partner is the edge $p$ of $Y$ onto whose midpoint $A_{w'}$ carries the midpoint of edge $d'$.
6. The neighbour is turned when $\det A_w \cdot \det A_{w'} \cdot \sigma = 1$, and mirrored when it is $-1$.

That these are the meetings of the tiling, as an involution with the same flag at both ends, is `UNV-55`. The classes, code colours, marks, and tick follow Section 5.32 over the pictures of every type.

RND-85. For a construction with several face types, the three operations MUST check an arrangement, read and number its pictures, and compute its meetings by the steps of this section only, through the private function of RND-72, because the listing of `info`, the masks, the items of `--colours`, and the render must give one arrangement the same pictures and meetings.

### 5.37. Picture of a Sample of Several Face Types

The value of a converged sample that is not a border sample comes from these steps:

1. Take the face type of the sample from the face that RND-66 gave for its border, with its corner $k$.
2. Compute the coset $a$ of the forward trace (step 1 of Section 5.31).
3. Take the stabilizer element of $a$ for that type, the picture $X$ and the word $w_a$, with its flat matrix.
4. Compute $M_k(x)$. Its fallback, or a type without a face mask map, gives the colour of step 3 of Section 5.31.
5. The picture point is $q = R_X A_{w_a} M_k(x)$, a point of $Q_X = R_X Q_k$.
6. Take the paint of picture $X$ at $q$ as step 5 of Section 5.31 does.

That the steps give the right point of the picture is `UNV-56`.

The arrangement placement puts the polygons of every arrangement with more than one picture, of a regular construction too, in images of $W$ by $H$ pixels (`DEC-144`):

1. For each picture $X$ of every type, compute the scale $\sigma_X$ of the mask placement of $Q_X$, already turned by $\psi_X$, at $W$ by $H$.
2. $\sigma_A$ is the least $\sigma_X$.
3. Picture $X$ takes the formula of Section 5.19 with $\sigma_A$ in place of $\sigma$ and the centre of the bounding box of $Q_X$ as $b$.

A square beside dodecagons is a small square in a large black image (point 65 of Section 12.3).

In the plane and the disk, each picture appears the same way up at the centre of its reference face. On the ball, only the direction toward edge 0 agrees, for every picture (point 67 of Section 12.3).

RND-86. For a construction with several face types, the renderer MUST compute the value of each sample by the steps of this section, `WholeFaceFill::new` and `WholeFace::render_mask` MUST turn the polygon of each picture by $\psi_X$ of Section 5.35 only, and they MUST place it by the arrangement placement, because the face type, the picture, and the border of a sample must come from one decision, and the mask and the render of a picture must share one turn and one placement.

RND-87. A change to the support of several face types MUST NOT change any listing, id, edge pairing, decision, colour, statistic, or face mask of a regular construction, except where the arrangement placement places several pictures, or anything of the other fills or of `Masks`, for the reason of RND-32. For a regular construction, `WholeFace` MUST keep the steps of Sections 5.29 to 5.32 for the same reason.

### 5.38. Movements of the View

The renderer turns pointer movements into views, because it owns the screen map:

| Method of `Renderer` | Result |
| --- | --- |
| `dragged(view, from, to)` | The view in which the tiling point that `view` shows at `from` is at `to` |
| `zoomed(view, at, factor)` | `view` with its zoom multiplied by `factor` and clamped to its range, and the tiling point at `at` kept in place |
| `turned(view, angle)` | `view` with `angle` added to `turn` |
| `within_pan_limit(view)` | `view` itself when its centre lies inside the pan limit, and otherwise `view` with its centre moved inside it under RND-89 |

A position is in pixels from the top left corner of the image, as $p$ in Section 5.1. Each method starts from the `View` that the caller gives. It reads the size and the hyperbolic model of the options but not their view, so one renderer serves a whole drag.

Let $P$ be the placement isometry of `view`, and let $A$ and $B$ be the points to which the screen map lifts `from` and `to` at the zoom of `view`, before the placement. The new placement is $P' = P M$, where the movement $M$ is an isometry with $M B = A$. Many isometries meet that condition, and the choice decides how much the picture turns under the pointer:

| Projection | Movement $M$ |
| --- | --- |
| Euclidean plane | The translation by $A - B$ |
| Poincare and Klein disk | $T(C)$, with $C$ the point of the disk position $c$ below |
| Half-plane | $w \mapsto s w + t$, with $s = a_2 / b_2$ and $t = a_1 - s b_1$ for the half-plane positions $a$ and $b$ of $A$ and $B$ |
| Band | $T(A) \, T(B)^{-1}$ |
| Ball | $(2 N N^{\mathsf{T}} - I)(2 B B^{\mathsf{T}} - I)$ for $N = (A + B) / \lvert A + B \rvert$, the least rotation from $B$ to $A$ |

In the disk, with the disk positions $a$ and $b$ of $A$ and $B$ as complex numbers and $q = a - b$,

$$c = \frac{q + a b \bar{q}}{1 - \lvert a b \rvert^2}$$

solves $(b + c)/(1 + \bar{c} b) = a$, the translation of [HT], equation 18, applied to $b$. The rule of the band would hold the point too, but it visibly turns the picture near the rim of the disk and in the half-plane.

The new view keeps $c' = P' O$, normalized, for the origin $O$, and the angle $\theta'$ for which $T(c')^{-1} P' = R(-\theta')$. Storing the centre and the angle keeps rounding errors from collecting over many movements. In the half-plane, a drag changes the stored turn, although the picture only slides and scales. There and in the band, `turned` is a hyperbolic rotation about the centre of the view, so the picture does not turn rigidly. In hyperbolic and spherical geometry, a drag along a loop can leave the picture turned.

`zoomed` applies the same movement, with $A$ and $B$ lifted from `at` under the old and the new zoom. When the movement cannot be computed, such as for a position outside the model at either zoom, it magnifies about the centre of the image.

The pan limits keep the samples inside the range of accuracy of Section 6.4. They depend on the width $W$, the height $H$, and the zoom $z$:

| Geometry or model | Pan limit |
| --- | --- |
| Hyperbolic, every model except the ring, which has none (Section 5.41) | 7. Samples within distance 7.5 of the centre then stay accurate, and in the disk the rest is a ring about a thousandth of the radius wide |
| Band, in addition | $14.5 - \pi W / (2 H z)$ |
| Euclidean | 65 less half the diagonal of the visible part of the plane |
| Spherical | None |

Where a limit would be negative it is 0, which allows only the origin.

RND-89. `dragged` MUST return no view whose centre lies beyond the pan limit and farther from the origin than that of the given view, and `zoomed` and `within_pan_limit` MUST move a centre beyond the limit at the zoom of the result straight toward the origin to $10^{-9}$ inside the limit, or to the origin when the limit is smaller than that, because samples beyond a limit can take a wrong tile, and zooming out would otherwise stick. The margin keeps rounding from making `Renderer::new` refuse the centre. `dragged` does not clamp, and `Renderer::new` and `turned` apply no pan limit. A view can therefore lie beyond the limit after a change of the image size or the model, which a caller corrects with `within_pan_limit`.

All four methods return `None` for a view that `Renderer::new` refuses. Besides that:

- `dragged` returns `None` when `from` or `to` lies outside the model or the ball, when the new centre cannot be computed, and under RND-89.
- `zoomed` returns `None` only for a factor that is not finite and positive.
- `turned` returns `None` when the new turn is not finite.

`Renderer::shows(view, at)` says whether an image of `view` shows the tiling at `at`, instead of the background around the model or the ball. It uses the lift of `locate` (Section 5.39) and, like the movements, ignores the view of the options. It is `false` for a view that `Renderer::new` refuses. A caller uses it to explain a `None` of `dragged`: when `shows` is `true` for both positions, neither lies outside, so the drag reached the pan limit or its new centre cannot be computed.

### 5.39. Locations and Tiles

`Renderer::locate(position, width, height)` says what the image shows at a position in pixels, as in Section 5.38. The size is that of an image, which need not be a paint of the fill. The result is `None` outside the model or the ball and where the fold does not converge, and otherwise a `Location`:

| Part of `Location` | Meaning |
| --- | --- |
| `colour` | The index of the paint or colour: the coset of a coset fill, the picture of a whole-face fill, the face type of a Wythoff fill, the parity for `Fill::Parity`, and 0 for `Fill::One` |
| `picture` | The image position $q$ of Section 5.20 before any picture placement, as $(q - k) / S$. `None` for a Wythoff fill, for a domain without a mask polygon, where the map gives its fallback or cannot be computed, and when a side of the given size is 0 |
| `tile` | The `Tile` at the position: a copy of the domain, or a face for a Wythoff or whole-face fill. `None` only for a copy of a domain without a mask polygon |

`Renderer::picture_outline(colour, width, height)` gives the vertices of the mask polygon or flat face polygon of the paint with the index `colour`, in the unit and from the origin of `Location::picture`, before any picture placement. Edge $j$ runs from vertex $j - 1$ to vertex $j$, numbered as in the masks. The result is `None` for an index at or above the number of paints, for a Wythoff fill, for a domain without a mask polygon, and when a side of the given size is 0. A whole face without a face mask map still has an outline, although `locate` gives no `picture` there.

Two methods of `WholeFaceFill` need no renderer, so that a caller can place a picture before it draws. Both return `None` for a picture that the arrangement does not have and when a side of the given size is 0:

- `picture_outline(picture, width, height)` gives the outline that the renderer gives for a whole-face fill.
- `picture_fit(picture, width, height)` gives the scale of a picture placement at which the image just covers the polygon of the picture, with the margin of a mask. Without it, the one scale $\sigma_A$ of Section 5.37 follows the largest polygon of the arrangement, and a small polygon shows only the middle of its image. The fit is $\sigma_A$ divided by the least $\sigma_X$ of the polygons with as many sides as that of the picture, so the largest of these decides for all of them. It is at most 1, and 1 for every picture of a regular construction.

`Renderer::tile_rows(tile, first_row, coverage)` writes one byte for each pixel of a band of whole rows: 1 when `locate` at the centre of the pixel gives `tile`, and 0 otherwise. It returns `InvalidBuffer` under the conditions of `render_rows`, with $W$ bytes for each row.

RND-92. `locate` and `tile_rows` MUST use the screen map, placement, fold, and mask map or face mask map of a rendered sample, and MUST ignore the borders, because a second path could select another tile than the one that the user sees, and a position on a border needs the tile below it.

A `Tile` holds the place in the tiling of one marked point $m$: the centre $C$ of Section 5.23 for a copy of the domain, and the face corner for a face, so all parts of one face give one `Tile`. For the side sequence $i_1, \ldots, i_k$, that place is $g_{i_1}^{-1} \cdots g_{i_k}^{-1} m$, with the pairing of the partner side as each inverse. It does not depend on the view or the image size, nor on the model unless that is a ring, so a `Tile` stays valid when they change.

A ring shows each tile once in every repeat. The renderer of a ring therefore moves the marked point by whole closing lengths along the line of the ring to the repeat around the first axis. Tiles that lie a closing length apart then count as one tile, and `tile_rows` marks it in all $k$ repeats, also for a tile that another model gave.

Two tiles are equal when their marked points $x$ and $y$ are less than $10^{-3}$ apart. With $d = x - y$, the distance is $\lvert d \rvert$ in the plane and on the sphere, and in the hyperbolic plane

$$2 \operatorname{arsinh}\left(\tfrac{1}{2} \sqrt{\max(d \ast d, 0)}\right)$$

with $\ast$ the Minkowski form, as `hdist` of [HR] computes it (Section 13.4 of the geometry reference). The maximum is an addition of this design, because rounding can make $d \ast d$ slightly negative for equal tiles. The comparison means something only for two tiles of one domain that are both copies of it or both faces of one construction, inside the range of accuracy (Section 6.4).

RND-93. The renderer MUST NOT compare tiles with `hyperbolic::distance`, because its rounding error far from the origin exceeds the tolerance, and equal tiles would count as different.

### 5.40. Conformal Map of a Hyperbolic Domain

The mask map of a hyperbolic domain is conformal, so a small part of a picture is turned and scaled on the tile but not sheared, except at the corners (`DEC-97`). Section 8.6 of the rendering reference gives the theory and its sources.

The map is computed on one tile with $n$ corners and only mirror sides. For a reflection domain, the tile is the domain. For a double, it is the reflection polygon that the double is built from, with the corners $W_0$ and $W_{n-1}$ to $W_{2n-3}$ and half the angle of the domain at $W_0$ and $W_{n-1}$. A point beyond the doubled wall takes the value of its mirror image, reflected in the line through the flat corners 0 and 1.

The position $z$ is that of the Poincare disk after the translation that moves the normalized vertex sum of the tile to the origin. Corner $k$ lies at $v_k$ and has the order $n_k$, the hyperbolic angle $\alpha_k = \pi / n_k$, and the flat angle $\beta_k$. The map $f$ has the derivative

$$\log f'(z) = \sum_k \left(\frac{\beta_k}{\alpha_k} - 1\right) \log \zeta_k(z) + g(z), \qquad \zeta_k(z) = \frac{1}{v_k} \cdot \frac{v_k - z}{1 - \overline{v_k} z}$$

The sum gives each corner its flat angle, and $g$ makes the sides straight:

- $g$ is a polynomial with 5 complex coefficients plus one term $a_p w_p / (z - p)$ for each pole $p$ outside the tile, with $w_p = 1 - \lvert p \rvert^2$.
- The poles lie at the hyperbolic distance 1.2 from the tile, at most 0.8 apart around a corner and $0.8 / 0.75$ apart along a side, measured on the curve at that distance.
- The coefficients are the least-squares solution, by Householder reflections with a damping of $10^{-10}$, of the condition that the image of each side has one direction. That direction turns by $\pi - \beta_k$ at corner $k$. A side of length $L$ has $\lceil 7 L \rceil + 14$ sample points, denser toward its ends.

The solution is linear in the flat angles, so it is computed once for each corner and once for the constant part. No source gives these constants or their accuracy (`UNV-64`).

The flat angles follow these rules (`DEC-95`):

1. Every tile takes the most even angles, which give the least sum of two terms. The first is the variance of $\log\left(\lvert f'(z) \rvert (1 - \lvert z \rvert^2) / 2\right)$, the logarithm of the scale from the tile to the mask, over 7 by 7 sample points for each side. The points of side $j$ are $r \, (\hat{v}_{j-1} + s \, (\hat{v}_j - \hat{v}_{j-1}))$ in the Klein disk, with $\hat{v}$ the Klein positions of the corners and $r$ and $s$ from $1/14$ to $13/14$ in steps of $1/7$, weighted by the hyperbolic area that they stand for. The second is one thousandth of the sum of the squared exterior angles of the whole mask polygon. Without it, the outline can leap while a slider moves. The tests allow the outline to move by at most 1.5 % of its extent for a slider step of 0.01.
2. The exterior angles $\pi - \beta_k$ of the tile sum to $2\pi$, and each is at least 0.1. On the doubled wall, it is at least $\pi/2 + 0.05$, so that the angle of the whole mask polygon stays below $\pi$, and exactly $\pi/2$ at a corner of order 2, where the outline of the double is straight.
3. For each set of corners that can be fixed at their bounds, the other angles are solved, and the solution with the least sum that keeps every bound is taken (`UNV-65`).

RND-96. The renderer MUST compute the map with the constants and rules of this section, the sample points of rule 1 included, because another value can move the mask polygon, and pictures painted over earlier masks then no longer fit. For example, a finer grid of sample points gives other angles at sharp corners.

The turn, the scale, and the shift that put the flat corners closest to the outline of Section 5.22, by least squares, complete the map, and $P$ takes the placed flat corners. Before that, the neighbour of a straight corner of a double is moved along the direction of the doubled wall until the two edges at the straight corner form one line, because the error of the map would otherwise leave a slight bend.

Where $\beta_k > \alpha_k$, the picture is enlarged more and more toward the corner. The enlargement has no limit (`DEC-97`), so beside a corner of high order, a tiny part of the picture covers much of the tile. On a rotation domain, such as that of `(40)222`, painted colours therefore do not meet close to that corner. On a reflection domain they do, because both sides of a mirror show the same point of the picture.

The renderer reads $f$ from a table, built with the map, so that a sample costs one search and one polynomial. The table divides a square around the corners, with a margin of 0.01, into quarters until each part has one of these forms:

| Form | Value | Where |
| --- | --- | --- |
| Cell | A Taylor polynomial of $f$ with 8 coefficients | The half diagonal is at most 0.3 of the distance from the centre of the cell to the nearest corner or the unit circle, estimated from below. The half side is at most 1/14 of the side of the square |
| Corner | $f(v_k) + \zeta_k^{\beta_k / \alpha_k}$ times a polynomial in $\zeta_k^{n_k}$ with 8 coefficients | Within the reach $\lvert \zeta_k \rvert < \rho_k \min\left(10^{-6 / (8 n_k)}, \ 0.9\right)$, with $\rho_k$ the least of $\lvert \zeta_k \rvert$ at the other corners and on the unit circle, where it is $1 / \lvert v_k \rvert$. The half side is at most 1/30 of the side of the square |
| Outside | The fallback of Section 5.20 | Parts that do not touch the tile, and parts with a half side of at most $10^{-6}$ that fit neither form |

Each part gives $f$ up to a constant. The parts are joined one after another, starting from the part at the origin, so that two neighbours agree at one point of their shared edge: the one of 8 probe points that lies deepest inside the tile. The deepest joints are used first. A cell that stays without a joint counts as outside. When a corner does, or when the origin lies in no part, the map fails.

The cells need $f'$ a little outside the tile. There, the point is reflected back into the tile in its sides, at most 400 times, and the derivative is reflected in the matching edges.

A folded point with $x_3 \le 0$ or a coordinate that is not finite also gives the fallback. The map is least accurate at sharp corners and at the ends of the ranges of the shape parameters, where the mask polygon can also have very short edges. The tests allow the two sides of a seam to differ by at most $2 \times 10^{-5}$ of the size of the mask polygon.

### 5.41. Ring

`HyperbolicModel::Ring` bends the band into a ring, whose outer and inner circles are the edges of the band. It has two parameters, `side` of the type `Option<u32>` and `repeats` of the type `Option<NonZeroU8>`, and `None` means automatic:

| Parameter | Meaning | Accepted | Default |
| --- | --- | --- | --- |
| `side` | The side of the domain whose line becomes the middle of the band | An index of `sides()` | Automatic: the lowest index among the sides whose closing length is within $10^{-6}$ of the shortest. On `*732`, all three lengths are equal except for rounding, which must not choose the side |
| `repeats` | The number $k$ of repeats around the ring | 1 to 255, the range of its type | Automatic: the $k$ with $kP$ nearest to 12, and at least 1. The hole has $e^{-4\pi/(kP)}$ times the radius of the ring, which is 0.35 at $kP = 12$. A repeat with $P > 12$ makes it larger, up to about half |

The ring closes only when its repeat is a translation along that line that preserves the tiling, the colours, and the pictures. `Renderer::new` looks for it in these steps for the given side, or for every side:

1. Start at the middle of the side with the normal of its line and the point on the line, and move the point along the line in steps of a quarter of the side. After each step, fold a point that lies slightly inside the domain beside the line, carry the normal and the point along, and append the applied sides to a word. Put the point back onto the line of the normal, so that rounding does not collect.
2. When the normal is again that of the side and the direction is the first one, with an even number of reversals, the word names a candidate $T$. Compute $T$ as the product of the pairings, and its length $L$ from $\operatorname{tr} T = 1 + 2 \cosh L$ for the 3 by 3 matrix. Stop without a result beyond a length of 14.
3. For a coset fill or a whole-face fill with an arrangement, also from `WholeFaceFill::upright_in`, trace the word of $T^{-1}$ from every coset of the table. $j$ is the least power that returns every coset to itself. For every other fill, $j = 1$, because a translation preserves the parity and the face types.
4. The closing length is $jL$, and its period along the band is $P = 2jL/\pi$. The plain repeat $L$ has the period $p = 2L/\pi$, so the ring holds $kj$ plain repeats.

RND-97. `Renderer::new` MUST accept a ring only when all of these hold, because the ring would otherwise show a seam, or its samples would lie outside the range of accuracy:

- $T$ preserves orientation and carries the line of the side onto itself in the same direction. Each coordinate of the carried normal in the frame of the side differs from the exact one by at most $\min(64 \varepsilon e^{L + 2d}, 10^{-3})$, with $d$ the distance of the farthest vertex from the origin.
- The length that the walk covered agrees with $L$ within the same bound.
- $T^j$ fixes every coset.
- $jL/2$ plus the distance of the first corner of the side from the origin is at most 14.5.

The first bound grows with the rounding of the walk, which a fixed bound such as $10^{-8}$ would not. Its largest value stays far below the difference between the lines of two different sides. The tests check that with a factor of 8, and that an eighth of the first term gives the same repeats.

RND-98. When no side gives a ring, or the given one does not, `Renderer::new` MUST NOT draw a ring with a seam (`DEC-147`), because the artist could find the seam only in the finished picture. It MUST return one of these kinds, so that a front end suggests only what can help:

| Kind | When | What can help |
| --- | --- | --- |
| `RingNotClosed` | The tiling repeats along at least one of the sides tried within the limits of RND-97, but its colours or pictures do not | Another colouring or arrangement, or another side when one was given |
| `RingTooLong` | The tiling itself does not repeat within the limits along any side tried, whatever its colours are | Another side when one was given and the tiling repeats within the limits along some side, and otherwise another model |
| `InvalidOption` | The domain does not have the given side | A side of the domain |

`Ring::closing_sides` returns every side around which `Renderer::new` draws a ring of the fill, in ascending order, or the error with which it refuses the automatic ring. Both use one search, so a front end offers exactly the sides that the renderer accepts, as long as the renderer accepts the fill in another model. For a domain that is not hyperbolic, the list is empty. A fill of another domain gives `InvalidOption`.

A signature can have a ring in one colouring and none in another.

The first corner of side $i$ is vertex $i - 1$, as `sides()` numbers them. `Renderer::ring` returns the side, the number of repeats, and the closing length in use, and `None` when the renderer draws no ring.

The ring has the scale and the margin of the disk. A sample is mapped in these steps:

1. Turn the screen point $v$ of Section 5.16 by $2\pi s/(kjL) - \pi/2 - \theta$, with the turn $\theta$ of the `View` and the signed distance $s$ along the line from its point nearest to the origin to the first corner of the side. The first corner is then at the top of the ring at the turn 0.
2. Call `hyperbolic::disk_from_ring` with the plain period $p$ and $kj$ repeats (Section 7.8 of the geometry design), which also returns the number $r$ of the plain repeat. On `None` the sample is an outside sample.
3. Follow steps 4 and 5 of Section 5.16.
4. Apply the orientation-preserving isometry that takes the first axis of the disk to the line of the side and the centre of the disk to the point of the line nearest to the origin, with the domain toward the outer circle. The samples then stay as near the origin as the line allows. An isometry that reverses the orientation would mirror the tiling.
5. With $m = r \bmod j$, a coset fill takes the coset colour of the fold through the permutation of $T^m$, and a whole-face fill with an arrangement starts the trace of Section 5.31 at the coset `trace(0, T^m)`. The result is that of the word of $T$ put $m$ times before the side sequence, so the colours of the plain repeats follow each other as in the unbroken tiling. `Renderer::new` computes the permutations once.

RND-99. For a ring, the renderer MUST ignore the centre of the `View` and MUST NOT apply the placement of Section 5.34, because any other place of the tiling opens the ring. A centre corner has no effect either. The centre stays in the `View`, so the disk shows the same place again.

A movement of Section 5.38 changes only the turn and the zoom of a ring:

- `dragged` adds the angle that the pointer sweeps about the centre of the image. The point under the pointer follows only around the ring. It returns `None` when either position lies in the hole or outside the ring.
- `zoomed` magnifies about the centre of the image and does not hold the point at `at`.
- `within_pan_limit` returns the given view.

The model Jacobian carries the scale factor of the ring into the screen tangents, as in Section 5.16, so borders and antialiasing need no rule of their own. RND-52 and RND-53 hold for this model too.

The tests compare the colours with the unbroken line in the reference, the ring with itself turned by one repeat, and the tiles and pictures on both sides of every cut between plain repeats. They also move the cut, check the repeats of every side against the reference, and check both refusals.

### 5.42. Bent Band and Star

This section is planned for the milestone `H4` of Section 3.2 of `docs/design/roadmap.md`. Both models use the map of Section 7.9 of the geometry design:

| Model | Parameter | Accepted | Default | Directions of the arms |
| --- | --- | --- | --- | --- |
| `HyperbolicModel::BentBand` | The angle $\alpha$ between the arms, in whole degrees | 30 to 180 | 90 | $\alpha/2$ to either side of straight down |
| `HyperbolicModel::Star` | The number $n$ of arms | 3 to 8 | 5 | Equally spaced, with the first one straight up |

Both variants also have the length $\ell$ of the arms, a whole number from 5 to 11 with the default 8 (`DEC-157`). It is the hyperbolic distance of every tip from the centre of the view, where the arms meet.

All arms have the same width, and neither the widths nor the spacing of a star is an option (`DEC-149`, `DEC-154`). Whole degrees and lengths keep `HyperbolicModel` comparable and hashable. At 180 degrees the bent band is the band of Section 5.16 at another scale, apart from its ends.

The models show only the part of the plane within the distance $\ell$ of the centre of the view, so each arm ends in a rounded tip that cuts through the tiles (`DEC-156`). The background fills the rest of the image.

At the zoom 1, the bounding box of the whole shape, tips included, is centred in the image and as large as a margin of $m \min(W, H)$ on every side allows, with the $m$ of the disk. With the centre $c$ and the size $(b_1, b_2)$ of the box in model units, the scale is

$$h = \max\left(\frac{b_1}{W - 2m\min(W, H)}, \ \frac{b_2}{H - 2m\min(W, H)}\right)$$

`Renderer::new` finds the box by sampling the outline of the shape, because no closed form is known. The outline is the image of the circle with the radius $\rho = \tanh(\ell/2)$. For each arm $i$, the samples are $z = \rho \bar{a}_i e^{\mathrm{i}\varphi}$ with $\varphi = (1 - \rho) \sinh t$, for $t$ in equal steps of at most 0.01 on both sides of 0, up to halfway to the next arm. This spacing puts most samples at the tips, where the outline bends most.

The zoom magnifies about the centre of the image, which is the centre of the box. The point $f(0)$, where the centre of the view lies, is elsewhere in the image for the bent band below 180 degrees and for a star with an odd number of arms.

Because the whole shape fits the image, longer arms also look thinner. This table gives the limiting width of an arm, $\pi$ model units, as a share of the height of an image of 16 by 9 at the zoom 1:

| Arms | $\ell = 5$ | $\ell = 8$ | $\ell = 11$ |
| --- | --- | --- | --- |
| 3 | 32 percent | 21 percent | 16 percent |
| 5 | 22 percent | 15 percent | 12 percent |
| 8 | 15 percent | 11 percent | 9 percent |

At the length 5, each arm of a star stands out from the notch beside it by 1.0 to 1.4 times this width, and each arm of a bent band of 30 degrees by about three quarters of it.

A sample is mapped in these steps:

1. Compute $w = v + c$, with $v$ from step 1 of Section 5.16 at that scale, and call `StarMap::locate`.
2. `Outside` gives an outside sample, and `Undecided` an unconverged one. `Inside` with $2 \operatorname{Re} u - \lvert u \rvert^2 < 1/\cosh^2(\ell/2)$ lies beyond the distance $\ell$ and gives an outside sample too.
3. For every other sample, compute the point $x$ with `StarMap::point` and the screen tangents by step 5 of Section 5.16, with $1 - \lvert z \rvert^2$ from $u$.
4. Apply the placement of Section 5.34.

RND-100. The renderer MUST count an `Undecided` sample as unconverged and MUST NOT draw it as background, because the count in the statistics is the only sign of a failure of the inverse, for which no proof exists (`UNV-68`).

The tiling looks symmetric in the shape only in some places. `View::start(domain, model, corner)` returns such a view. It puts a corner of the domain at the centre, and turns the tiling so that the side from this corner to the next one in the order of `vertices()` runs along the first arm of a star, or along the line halfway between the arms of a bent band. Without a given corner, it takes the first corner of this list whose distance from the origin is at most 3.5, with $n = 2$ for the bent band. This is the pan limit below at the greatest length, so the start view does not change with the length. Within a row, a larger order comes first, and then a lower position:

1. The order is a multiple of $n$. A turn of the tiling by $360/n$ degrees then maps every arm of a star onto the next.
2. Twice the order is a multiple of $n$. On a reflection domain, every arm of a star then runs along a mirror.
3. Any other corner.

On a reflection domain, the picture is then a mirror image of itself without its colours, because the side lies on a mirror. For example, a star with 7 arms on `*732` starts at the corner of order 7, and one with 3 or 6 arms at the corner of order 3. When no corner is near enough, and for every other model or geometry, the result is `View::HOME`. For a given corner that does not exist or lies beyond the pan limit, it is `None`.

The movements of Section 5.38 slide the tiling through the shape, which stays in place (`DEC-151`):

- `dragged` and `zoomed` use the movement of the disk with the disk positions of `from` and `to`.
- `turned` is a hyperbolic rotation about the centre of the view, as in the band, so the shape does not turn. The milestone `H5` adds `Renderer::turn_centre(view)`, which returns the position in the image about which `turned` turns: that of $f(0)$ in these models, and the centre of the image in every other one.

The pan limit is the lesser of 7 and $14.5 - \ell$, for every number of arms, image size, and zoom. It limits the distance of the point at $f(0)$ from the origin, so a sample lies at most 14.5 from the origin, which is the end of the range of accuracy. Longer arms therefore leave less room to drag. In distances between the centres of neighbouring heptagons of `*732`, the pattern can move from the origin by about six in every direction at the lengths 5 to 8, and by about three at the length 11. There, a drag stops after a few tiles, and the window says so (Section 7.4 of `docs/design/gui.md`).

RND-101. In these models, the renderer MUST meet the bounds of Section 6.4 for every sample that it draws in a view within the pan limit, because the artist would otherwise drag wrong tiles into the arms. For a view beyond the limit, it MUST only return without a panic and give each sample a colour of Section 5.5.

The tests compare each pixel with the forward map in the reference, also at the pan limit in a wide image, for every number of arms at the lengths 5, 8, and 11. They count unconverged samples, check that the drawn shape is centred with the margin in wide and tall images, check the symmetry of a start view, and hold the tiling point of a drag.

`StarMap::locate` takes most of the time of a sample, but its result does not depend on the placement or the colours. The milestone `H5` therefore adds `StarGrid`, which holds the result of steps 1 and 2 for every sample of an image, for one model, image size, number of samples, and zoom. A renderer that gets a grid starts at step 3, so a drag or a turn needs no inverse, and every position has still passed the check of GEO-35.

```rust
impl Renderer {
    pub fn star_rows(&self, first_row: u32, rows: u32) -> Result<StarGrid>;
    pub fn with_star_grid(self, grid: StarGrid) -> Result<Self>;
}
impl StarGrid {
    pub fn join(bands: Vec<StarGrid>) -> Result<StarGrid>;
}
```

The caller makes a grid from bands of rows, so it can use several threads and stop between two bands, as for `render_rows` (RND-2). `star_rows` returns the grid of one band, and `InvalidOption` for a renderer of another model. `join` puts the bands of a whole image together in any order. The caller builds each renderer as before, with `Renderer::with_picture_map`, and then gives it the grid. Clones of a grid share its content, so a new renderer for each frame copies nothing.

RND-103. The renderer MUST draw the same image with a `StarGrid` as without one, and `with_star_grid` MUST return `InvalidOption` for a grid that lacks rows or belongs to another model, value of the model, image size, number of samples, or zoom, because a stale grid would draw tiles in wrong places without any error.

### 5.43. Long Arms

This section is planned for the milestone `H6` of Section 3.2 of `docs/design/roadmap.md`, which waits for a source or a proof of the colour rule in step 4. It allows arms longer than the greatest length of Section 5.42, and that milestone chooses the new range. `StarMap::locate` keeps the digits of a position along an arm in $u$, but the point $x$ and the fold lose them again as $x$ grows. This section moves each point near the origin before it computes $x$:

1. For each arm, `Renderer::new` starts with the frame $F_0 = P$, the placement of Section 5.34. It multiplies the frame on the right by the translation of length 5 from the centre of the disk along the arm, folds the result into the domain, and keeps it as the next frame $F_m$ with the word of all sides applied so far. It stops when the frames cover the length of the arm.
2. A sample with the value $u$ has $h = u/(2 - u)$. With $m = \max(0, \lfloor -\ln \lvert h \rvert / 5 \rfloor)$, it moves back along the arm to $h' = e^{5m} h$ and $u' = 2h'/(1 + h')$.
3. The renderer computes the point and the tangents from $u'$ and applies $F_m$ in place of the placement.
4. The word of $F_m$ stands before the side sequence of the fold, and its reversals add to those of the fold.

RND-102. The renderer MUST NOT convert $u$ or $u'$ to $z$ before step 3, because a sample far along an arm would then lose its place in the tiling (item 15 of Section 13.1 of the rendering reference).

Two neighbouring frames differ by an element of the group up to rounding near the origin, so the picture continues from one stretch of an arm to the next. Far along an arm, all of it can differ from the exact tiling, because the direction of the arm is itself rounded. This design accepts that difference, because the picture has no seam. No source states either claim.

### 5.44. Upright Pictures

`WholeFaceFill::upright` puts one picture on every face of a type and needs no arrangement (`DEC-161`, `DEC-163`). `WholeFaceFill::upright_in` takes from an arrangement only which picture each face shows (`DEC-166`). In both, each face shows its picture unmirrored, in the one of its $N_k$ turns that is nearest to upright. The edges of neighbours do not match in general. The pictures are fixed to the tiling, so a drag moves them along.

Upright is carried by parallel transport along the straight line from the centre of the first face, the reference face of the first face type in the order of the corners. Let $S$ be the inverse of the translation that takes $(0, 0, 1)$ to that centre.

For a converged sample that is not a border sample, with the folded point $x$, the side sequence $i_1, \ldots, i_n$, and the face type at corner $k$ from Section 5.25, the renderer takes these steps:

1. Carry the centre $V_k$ of the reference face out to the face of the sample: apply the pairing matrices of $i_n, \ldots, i_1$ in this order, and then $S$. This gives $C$. Carry the centre $V$ of the first face home to the reference face of the type: apply the pairing matrices of $i_1, \ldots, i_n$ in this order. This gives $H$.
2. Let $\operatorname{ang}$ be the angle from the first axis of the first two coordinates of a vector, $T$ the translation of Section 5.34, $F_{m_k}$ the midpoint of edge 0 (Section 5.35), and $s$ be $1$ for a side sequence of even length and $-1$ otherwise. Then
   $$\theta = \operatorname{ang}(C) + s \left( \operatorname{ang}(T(V_k)^{-1} F_{m_k}) - \operatorname{ang}(T(V_k)^{-1} H) - \pi \right)$$
   When $C$ lies within $10^{-6}$ of the third axis, $C$ has no usable direction. The point $F_{m_k}$ is then carried out as $V_k$ is, which gives $F$, and $\theta$ is the angle of $(F_1, F_2)$, or of $(F_1, -F_2)$ when $C_3 < 0$. The second case is the opposite face on the ball, to which no single line leads.
3. $\theta_k$ is $\theta$ for the empty side sequence. With $\beta = 2\pi / N_k$ and the tie margin $\eta = 10^{-6}$, the turn is
   $$t = \beta \left\lceil \frac{\theta - \theta_k}{\beta} - \frac12 - \eta \right\rceil$$
4. The picture point is $q = R(\theta_k + t) \, D \, R(-\psi_k) \, M_k(x)$, with $D$ the reflection in the first axis for a side sequence of odd length and the identity otherwise. It is a point of $Q_k$ turned to the angle $\theta_k$.
5. Take the paint of the picture at $q$ as step 5 of Section 5.31 does. The picture is that of the face type, or with `upright_in` the one that Sections 5.31 and 5.37 find in the arrangement. The fallback of $M_k(x)$ is that of Section 5.31.

Many faces lie exactly halfway between two turns, and the margin gives all of them the turn on the same side. The margin can be a constant because step 2 measures the turn of the face at the reference face. A difference of two points far from the origin would lose the angle to rounding.

A ring uses another direction as upright, because the rule above cuts pictures where the plain repeats meet. Upright points from the line of the ring to its outer circle. Let $\nu$ be the normal of the line on the side of the outer circle, carried home as $V$ is in step 1. Then
$$\theta = \frac{\pi}{2} + s \left( \operatorname{ang}(T(V_k)^{-1} F_{m_k}) - \operatorname{ang}(T(V_k)^{-1} \nu) \right)$$
takes the place of step 2. $\theta_k$ keeps its value without a ring, because the masks do not depend on the model. A translation along the line does not change $\theta$, so the turns never keep a ring from closing. With `upright`, $j = 1$ in step 3 of Section 5.41 and no permutation is needed. With `upright_in`, that step traces the table of the arrangement, because the pictures have to match where the ring closes.

RND-104. The renderer MUST compute the turn of an upright picture by the steps of this section from the side sequence, the domain, and in a ring its line, and MUST NOT read the `View`, the centre corner, or the image size, because all samples of one face must agree on its turn, and a drag would otherwise turn pictures.

The masks are those of Section 5.32 with these polygons, at the placement for as many pictures as the fill has. A picture of `upright_in` has the polygon $Q_k$ of its face type, turned to $\theta_k$. Because no edges are paired, every border is grey, (128, 128, 128) in 8-bit sRGB, without marks and without a tick. `WholeFace::render_upright_mask` and `WholeFace::render_upright_mask_in` draw the masks that match `escher render`, and `WholeFaceFill::picture_mask` the one for a caller that uses the fit.

RND-105. The support of upright pictures MUST NOT change any result of the other fills or any mask of an arrangement, for the reason of RND-32.

That all samples of one face give the same turn is `UNV-70`.

## 6. Numerical Behaviour

The tests hold the bounds that this section names, measured against the reference arithmetic of Section 8.3. The tests print the measured values.

### 6.1. Scale and Renormalization

The side test compares $c_i \cdot x$ with $\tau \sigma_i \lambda(x)$, and both scale with $x$, so the fold decides on the ray of $x$ and needs no renormalization (`DEC-31`). A point scaled by $2^k$ gives exactly the same decisions while no product or sum of the side test or the pairing underflows or overflows.

`fold` states its accuracy for a spherical domain only for a vector whose largest absolute coordinate is at least $10^{-300}$, which keeps the coordinates above the subnormal range. It folds a smaller vector without rescaling it. The renderer passes only points of length about 1.

### 6.2. Tolerance of the Side Test

RND-13. The tolerance constant $\tau$ MUST be a positive private constant, and the side test MUST use $\tau \sigma_i \lambda(x)$ as its threshold, because a point exactly on a wall or at a vertex of the domain otherwise takes steps between walls that it lies on, and the threshold must scale with the point.

$\tau$ is $4 \times 10^{-15}$, a choice of this design, for every geometry and every kind of domain. It is not a bound on the rounding error of the side test, which grows by orders of magnitude toward the limit circle.

Every vertex $v$ of each tested domain folds in zero steps, so the largest ratio $s_i(v) / (\sigma_i \lambda(v))$ is at most $\tau$. For the reflection triangles, rectangles, and lunes and for the wallpaper and spherical group domains, 8 times that ratio is at most $\tau$ too. The rotation domains and the doubles of the reflection polygons miss that factor (point 35 of Section 12.3), and the tests do not assert it for the polygons. Another value of $\tau$ moves the decisions of the hyperbolic fold and changes the golden images.

### 6.3. Non-Finite Values

A non-finite value gives an unconverged fold, a border sample, or an outside sample, never a fill colour:

| Value | Result |
| --- | --- |
| A non-finite coordinate, or a point size that is not positive, of the input or after a step | Unconverged |
| A side value that is NaN | Unconverged |
| A side value that overflows to an infinity for a finite point | Compared as a number. Step 2 then checks the point after the step |
| A NaN $f_i$ or $g_i$, or an infinite $g_i$ with a finite $f_i$ | Border sample |
| An infinite $f_i$ with a finite $g_i$ | Not a border sample by side $i$ |
| A NaN disk position or ball position | Outside sample |

RND-14. `fold`, the renderer, and the movements of Section 5.38 MUST NOT panic for any input, including any `f64` bit pattern of a point, a view, or a position, and any domain that `build` or `build_with` returns, because a panic stops the caller's whole program (ERR-5 of the coding standard).

### 6.4. Range of Accuracy

The range of accuracy depends on the domain and the view:

| Domain or view | Range of accuracy | Section |
| --- | --- | --- |
| Hyperbolic | Disk positions with $\lvert z \rvert \le 1 - 10^{-6}$, a hyperbolic distance of about 14.5 from the centre (Section 4.7 of the rendering reference) | 6.4 |
| Euclidean | Plane positions within distance 65 of the origin | 6.6 |
| Spherical | Vectors of largest coordinate at least $10^{-300}$ whose fold converges | 6.7 |
| Rotation domain | That of its geometry, except near some vertices of large order | 6.8 |
| Reflection polygon and its double | As hyperbolic, for the shapes of the polygon domain set only | 6.9 |
| Wallpaper domain | As Euclidean, for the settings of the wallpaper domain set only | 6.10 |
| Spherical group domain | As spherical, for the spherical group domain set only | 6.11 |
| Another hyperbolic model | The samples whose disk position lies in the range | 6.12 |
| Centre corner or `View` | The samples whose placed point lies in the range, with the distances measured from the origin and not from the centre of the image | 6.13 |

RND-15, RND-25, and RND-30 cover the reflection triangles, rectangles, and lunes. Sections 6.8 to 6.11 state the bounds of the other domains.

RND-15. For a hyperbolic domain, the renderer and `fold` MUST meet the bounds of the tests in each radius band from 1 to 6, and for a disk position beyond the range of accuracy MUST only return without a panic and report the fold as converged or unconverged, because a promise beyond the measured range would be false for many samples.

Beyond the range, the fold in double precision applies other sides than a 256-bit fold for many samples, and from about $1 - 10^{-8}$ outward `from_disk` returns vectors that are not points, which never converge (`UNV-4`).

The tests bound the folded point against the replay of its side sequence, the number of folds whose side sequence differs from that of a 256-bit fold, the screen tangents, and the number of samples that the border estimate classifies otherwise than a distance form.

### 6.6. Euclidean Domains

The error of the folded point grows faster than linearly with the distance from the origin, because both the coordinates and the step count grow. The last coordinate stays exactly 1, because the last row of every pairing is exactly $(0, 0, 1)$.

For `*2222` with `aspect` 1 or 4, an image whose sides are powers of two, and a sample grid of 1, 2, 4, 8, or 16, every value of the construction, the view, the fold, and the border estimate is a dyadic rational that `f64` holds exactly. The image then does not depend on the platform, and the periodicity tests assert exact equality. A change of $S$ or of the placement of these domains breaks this.

RND-25. For a Euclidean domain, the renderer and `fold` MUST meet the bounds of the tests for plane positions within distance 65 of the origin, and beyond it MUST only return without a panic and report the fold as converged or unconverged, because samples far away reach the fold cap, and a promise there would be false.

The canonical view of an image whose longer side is at most 16 times its shorter side lies within the range. In a more elongated image, samples beyond it can reach the cap and take the border colour.

### 6.7. Spherical Domains

A fold of `*n22` or `*nn` takes up to about $n$ steps, so its error grows with $n$. Near the rim, $d = 1 - \lvert z \rvert^2$ cancels, the screen tangents grow as $1/\zeta$, and the border estimate degrades. One sample spacing there covers a long arc, so the limb aliases.

RND-30. For a spherical domain, `fold` MUST meet the bounds of the tests for every vector whose largest absolute coordinate is at least $10^{-300}$ and whose fold converges, the renderer MUST meet them for every ball position inside the rim whose fold converges, and the border estimate MUST meet its bounds at the rim distances 120, 24, 8, 4, 2, 1, and 0.5 pixels of a 512 by 512 image. Beyond these limits both MUST only return without a panic, and the renderer MUST give the sample a colour of Section 5.5, because a promise there would be unsupported or false.

The fold of a finite group need not stop within the cap for every point: near a vertex of very high order it can stay unconverged (`UNV-1`). Such a sample takes the border colour, which a sample on a vertex shows anyway. No bound from the group order enters the code.

### 6.8. Rotation Domains

The defect of a pairing from an isometry adds up where a fold applies two sides in turn for hundreds of steps, as near the rim of the disk. The domain design therefore computes the pairings as compensated products (DOM-25), because plain `f64` products let such a fold drift off the hyperboloid.

RND-35. For a rotation domain, the renderer and `fold` MUST meet the bounds of the tests in its range of accuracy, and beyond it MUST only return without a panic and report the fold as converged or unconverged, because the bounds of the reflection domains do not hold for a double. For a hyperbolic rotation domain whose corner orders are all near 100, such as that of `(100)(100)(100)`, the range excludes the points within a hyperbolic distance of $10^{-8}$ of a vertex, because the fold of such a point can still lie outside a side after the default cap.

### 6.9. Reflection Polygons

The normals of a polygon grow with the distance of a side from the centre, and the settings, which are untrusted, change the walls. A wide shape may therefore fold less accurately than a triangle.

RND-42. For a reflection polygon and its double, the renderer and `fold` MUST meet the bounds of the tests for the shapes of the polygon domain set in each radius band from 1 to 6, and for every other shape and beyond the range of accuracy MUST only return without a panic and report the fold as converged or unconverged, because a bound measured on some shapes would be false for others.

### 6.10. Wallpaper Domains

The step count and the error of the fold depend on `aspect` and `skew`, which are untrusted. For the rectangular groups with `aspect` 1 or 4, the exactness of Section 6.6 holds too, because their translations, half-turns, and glide reflections have exact entries (DOM-51 of the domain design). It does not hold for a slanted side or a kite.

RND-45. For a wallpaper domain, the renderer and `fold` MUST meet the bounds of the tests for the settings of the wallpaper domain set at plane positions within distance 65 of the origin, and for every other setting and beyond that distance MUST only return without a panic and report the fold as converged or unconverged, because a bound measured on some settings would be false for others. For a wallpaper domain, RND-45 takes the place of RND-25.

The tests also hold a step bound for each group at distance 65, with a small margin, because 8 times the largest count of `o` exceeds the default cap. A change that moves one fold decision can break it (point 41 of Section 12.3).

### 6.11. Spherical Group Domains

The error grows with $n$, as for `*n22` and `*nn`. The domain of `1` takes no step, so its fold is exact.

RND-48. For a spherical group domain, `fold` and the renderer MUST meet the bounds of the tests on the spherical group domain set, for the inputs of RND-30 whose fold converges. For every other domain, and for a fold that does not converge, they MUST only return without a panic and report the fold as converged or unconverged, because the step count and the error grow with $n$, and no source proves that the fold terminates for these domains. RND-48 takes the place of RND-30 except for the border estimate.

The tests hold a step bound for each family on the set: $\lfloor n/2 \rfloor + 2$ for `n*`, $n + 1$ for `nx`, $n + 2$ for `2*n`, 7 for `3*2`, 2 for `*` and `x`, and 0 for `1`. Its margin is at most one step (point 44 of Section 12.3).

### 6.12. Hyperbolic Models

The fold and the border estimate of a sample are those of the sample of the disk with the same disk position, up to the rounding of the model map and its Jacobian (Section 8.7 of the geometry design).

RND-53. In the half-plane, the band, and the Klein model, the renderer MUST meet the bounds of Section 6.4, and of Section 6.9 for a reflection polygon and its double, for every sample whose disk position lies in the range of accuracy, and the bound of the tests on the screen tangents of each model on its input set, and for every other sample MUST only return without a panic and give a colour of Section 5.5, because the views of the half-plane and the band hold samples, such as those next to the real axis, far beyond that range.

The bound on the tangents is the largest for the Klein model, whose Jacobian loses accuracy as $1/(1 - \lvert w \rvert^2)$ near the unit circle.

### 6.13. Moved Views

A centre corner or a `View` moves the samples relative to the domain, and not the fold. It adds the rounding of one product with the placement matrix to the point and to each tangent, which no test bounds on its own.

The tests bound by how many pixels a movement misses the tiling point that it holds. For the band, the bound holds on the views of the tests only, and a zoom of another view can miss the point by more.

RND-83. With a centre corner or a `View`, the renderer MUST meet the bounds of Section 6 for every sample whose placed point lies in the range of accuracy of its domain, and for every other sample MUST only return without a panic and give a colour of Section 5.5, because the bounds are measured on points relative to the domain.

## 7. Errors

### 7.1. Structure

RND-17. The crate MUST implement `Error` as ERR-1 of the coding standard requires, as an opaque struct that carries the operation that failed, with `kind()` returning a `Copy`, `#[non_exhaustive]` `ErrorKind`, because callers match on the kind, never on the text.

`Error` holds the operation as a `&'static str` and a private detail enum with one variant for each cause. `kind()` computes the kind from the detail with a `match` that has no wildcard arm (TYPE-7 of the coding standard). `source()` returns the error of `png`, `zune-jpeg`, `escher-domain`, or `escher-geometry` that caused the failure, where one did, and the `std::io::Error` of the reader when the decoding of an image cannot read its input. A JPEG image that is valid but not supported has no source. No type of a dependency appears in the public surface of the error (ERR-2). `Error` derives only `Debug`, because the errors of `png` are neither `Clone` nor `PartialEq`.

### 7.2. Kinds and Text

RND-18. `Display` for `Error` MUST be `cannot `, the operation, `: `, and the text of the detail that `src/error.rs` holds, because `escher-cli` prints it after `caused by: ` and its snapshots fix it. A text is in lower case apart from names, has no trailing punctuation, and does not repeat the text of the `source()` error.

| Kind | Operation | When |
| --- | --- | --- |
| `InvalidOption`, `LimitExceeded` | `build render options` | A value outside the accepted values of Section 4.1 |
| `InvalidOption` | `build view` | A turn or a zoom outside the table of Section 5.34 (RND-88) |
| `InvalidOption` | `build coset fill` | A condition of Section 5.12 fails |
| `InvalidOption` | `build renderer` | A centre corner that the domain does not have (RND-80), a centre of the view outside the table of Section 5.34 (RND-88), a fill of another domain or side presentation (RND-41, RND-68, RND-76), a `PictureMap` of another domain, an image fill on a domain without a mask polygon (RND-41), or a side of a ring that the domain does not have (RND-98) |
| `RingNotClosed`, `RingTooLong` | `build renderer` | The two refusals of a ring (RND-98) |
| `Numerical` | `build renderer`, `build masks`, `compute picture map` | The mask map cannot be computed (RND-63). The text names one of three causes: a value that is not finite, a corner in no joined part of the map (Section 5.40), or corners that give no centre or no side |
| `InvalidOption` | `compute picture map` | `PictureMap::prepare` on a domain without a mask polygon |
| `InvalidOption` | `build picture placement` | A value outside the table of Section 5.20 |
| `InvalidBuffer` | `render rows`, `find tile rows` | A buffer that does not hold whole rows, or a band outside the image (Sections 3.2 and 5.39) |
| `InvalidBuffer` | `encode image` | A width or a height of 0, or a buffer whose length is not $3WH$ |
| `Encoding` | `encode image` | `png` reports an error |
| `InvalidOption` | `build masks` | A condition 1 to 3 of Section 5.12 fails, and then a domain without a mask polygon (RND-63) |
| `InvalidOption`, `LimitExceeded` | `render mask` | A colour at or above `count()`, and then a size outside Section 4.1 |
| `InvalidBuffer` | `render mask` | A band of `Mask::render_rows` that breaks the rules of Section 3.2, for a face mask too |
| `InvalidOption`, `LimitExceeded` | `build image` | A size outside Section 4.1 |
| `InvalidBuffer` | `build image` | A buffer whose length is not $4WH$ |
| `LimitExceeded` | `decode image` | A size of the header above a limit of Section 4.1, or the memory limit of the decoder (Section 5.21) |
| `Decoding` | `decode image` | More than 8 bits per channel, a kind of JPEG that is not supported (Section 5.21), an error of the reader, or a stream that is not a valid image of its format |
| `InvalidOption` | `build Wythoff construction` | Step 1 or 4 of Section 5.24 refuses |
| `Numerical` | `build Wythoff construction` | Step 8 of Section 5.24 |
| `InvalidOption` | `build Wythoff fill` | The number of colours differs from the number of face types |
| `InvalidOption` | `build whole face` | Step 1, 2, or 4 of Section 5.29, or step 1 of Section 5.35, refuses |
| `InvalidOption` | `read edge pairing`, `render face mask`, `build whole-face fill` | A check of Section 5.30 or 5.36 fails |
| `InvalidOption`, `LimitExceeded` | `render face mask` | After those checks, a picture at or above the number of pictures, and then a size outside Section 4.1 |
| `InvalidOption` | `build whole-face fill` | After those checks, another number of paints than the arrangement has pictures, or for `WholeFaceFill::upright` than there are face types |

No text names a path or the id of a colouring or arrangement, because the crate gets neither, and the command line names them in its own diagnostic. `fold` returns no error and reports a failure as an unconverged result.

## 8. Testing

### 8.1. Tests

The unit tests sit beside the code and read private items. The integration tests form one binary, `crates/escher-render/tests/render/main.rs`. The module `golden_images` holds the domain sets, the golden configurations, and the helpers that both use, and the module `reference` the reference arithmetic. Each test that asserts a bound names its input set and prints its largest value (TEST-13 of the coding standard). A bound on a measured count $c$ is the larger of $8c$ and 8.

The tests form these layers:

| Layer | Oracle | What it catches |
| --- | --- | --- |
| Reference replay | The replay of a side sequence and an independent 256-bit fold, and the reference forms of the lifts, tangents, transfer function, and shading | A wrong formula, a lost digit, and a fold decision that moves |
| Fold properties | The result itself: inside, idempotent, unchanged by a power of two, and no panic for any input | A fold that does not stop inside the domain, renormalizes, panics, or miscounts reversals |
| Pairing and exact permutation | The fold and the coset colour of a point and of its image under a pairing | A wrong pairing, orientation flag, or parity, and a trace in the wrong order or without the inversion |
| Valid neighbours | The colours of sampled tiles that share a side | A validity test of `escher-group` that disagrees with the picture (`UNV-35`) |
| Border oracles | Distance forms, changes of tile between neighbouring pixels, and a brute-force search on the ball | A wrong gradient, tangents not carried through a step, and a border on the wrong wall |
| Models and intrinsic borders | The parity and the wall distances of each pixel through the reference model maps | A view that puts a pixel in another tile, and a border that depends on the model or the size |
| Group invariance | The image moved by an element of the group | A wrong view, pairing, or group |
| Exact equalities | Images that must have equal bytes, such as every split into bands and the equal pictures of Sections 5.12, 5.14, and 5.15 | A colour that depends on its band, and a fill that changes another |
| Conformal map | Hypergeometric functions for the triangles, their doubles, and the regular and rhombic tiles. For the other tiles, the properties of the map itself: straight edges, equal reading of paired edges, angles, no gap, and no fold | A wrong corner exponent, a side that is not carried onto its edge, a hole in the table, and flat angles that are not the most even ones |
| Masks and image fills | The mask polygon and the radial map with its inverse in the reference, and the masks laid edge to edge | A wrong polygon rule, a map that is not one to one, a wrong mark, a border of the wrong half of a split side, and a seam that does not match the masks |
| Placed images | The image of `Paint::Image` for the default placement, and that of an image whose texels were moved for quarter turns and shifts by whole texels, each up to one stored step. Discs at the positions that the formula of Section 5.20 gives, and the colours on both sides of an edge at the points where the masks join | A wrong direction, unit, or order of the placement, a backing outside the tiles, and a seam that differs from the masks |
| Locations and tiles | The rendered pixel at the same position, the regions that the drawn borders enclose, the number of basic tiles in each polygon, the same point after a drag, the distance of two tiles in the reference, the outline at border points and, with the fit, against the margin of a mask, and the masks on both sides of an edge | A second path from the screen to the tiling, a tile that is split, merged, or lost when the view moves, an outline that differs from the tile or the mask, and a wrong fit |
| Decoding | Images and malformed streams that the tests write | A wrong expansion or orientation, a check after the allocation, and a panic |
| Wythoff constructions | The face rule and the regions of the faces in the reference, on whole images | A wrong face rule or generator point, and a face or border on the wrong side |
| Exchanged corners | The mirror image of the tiling before the marks of two corners of equal order are exchanged, pixel by pixel | A pair of marks that contradicts `UNV-60`. The test is evidence for that statement and no proof |
| Whole faces, with one and several face types | A walk over the faces and the projection of a whole face in the reference, orbits computed from the coset table without the code of the crate, and arrangements worked by hand | A wrong stabilizer, picture, meeting, or flag, a picture split, doubled, or turned, and a mask at a scale of its own |
| Upright pictures | The turn at several samples of one face, in each geometry and at several distances, and in a ring for each line. The nearest turn computed in the reference. In the plane, the image of the arrangement by translations. In every model, the mask of each picture and its direction at the centres of the faces | A picture split by a tie or by a cut, a mirrored picture, a turn that is not the nearest, and a picture turned against its mask |
| Centred views | The position of the corner and of the centre in the reference | A placement on the fold side, by the inverse, or in the wrong order with the viewing rotation |
| Views and movements | The held point at the pointer after a drag or a zoom, the character of each movement, the bytes of the canonical view, the image of a centre corner, and the same view moved near the origin by a group element | A wrong movement, order of factors, sign, or model map, a needless product, and a pan limit that is too wide |
| sRGB table | `encode`, near every threshold and cell end and on random inputs | A changed output byte |
| Golden images | Section 8.4 | A change of any pixel beyond the allowance |
| Perturbation | Golden images rendered with every input moved by one unit in the last place | An image that depends on the last bit of the platform mathematics library |
| Failure paths | The kinds of Section 7.2 and the texts of `src/error.rs` | A missing check, a wrong order of checks, and a changed text |

Section 7 of the plan names these groups of tests as the checks of its unverified statements. "Valid neighbours" is the layer above, and the others belong to the layers of the Wythoff constructions and the whole faces:

| Group | Oracle | What it catches |
| --- | --- | --- |
| "Face rule" | The table of faces of the colourings reference, and the distinct images of $G$ about each corner | A wrong face type or number of sides |
| "Generator point" | The distances of $G$ and the feet from the sides in the reference | A generator point off a mirror or at unequal distances |
| "Face regions" | The sign tests of Section 5.25 in the reference, at random points | A sample assigned to the wrong corner |
| "Faces around a centre" | Points on a circle about each corner with a face, which must all take its face type | A face that does not surround its centre |
| "Face oracle" | Whole images against the segments from $G$ to the feet | A change of face away from an edge, and a wrong face |
| "Known faces" | The pixel of a rendered image at a point between each corner and $G$ | A face type with the colour of another |
| "Stabilizer" | The matrices of the $2n$ words in the reference, and sample points of the face | A wrong stabilizer word, and a face that its images do not cover once |
| "Face maps" | One projection of the whole face in the reference, the corners and edge midpoints of the flat polygon, and the two face types on one edge | A map that misses the flat polygon or bends at a mirror, and an edge that its two faces read differently |
| "Edge pairing" | The involution with equal flags at both ends, and the vertex condition of [YUNCKEN2003] where no neighbour is mirrored | A pairing read from the wrong coset |
| "Pairing geometry" | The element across each edge as a matrix in the reference, by the centre and the midpoint that it maps and by its determinant | A wrong partner or flag |
| "Picture orbits" | The orbits of the cosets under the two mirrors, computed from the table | A wrong picture, base word, or number of pictures |
| "Whole picture" | Whole images against a walk over the faces, and the handedness of the painted discs | A picture split, doubled, missing, or mirrored against its flag |
| "Face seams" | The values on both sides of each edge against the images of the pictures, and the marks on the masks | A picture that does not continue across an edge, and a mark at the wrong end |
| "Checkerboard" | The coset fill with 2 colours that colours the squares of `*442` as a checkerboard | Two pictures on the wrong faces |
| "Upright pictures" | The directions of two painted features, measured on the rendered reference face of each picture | A picture turned against its mask |
| "Type pictures" | As "Picture orbits", for each face type | A picture of one type numbered or based wrongly |
| "Several worked by hand" | One arrangement of `*442` with `111`, with its pictures and meetings worked by hand | A wrong reading of the coset table |
| "Type meetings" | The involution, and the type across each edge from the face rule | An edge that meets the wrong face type |
| "Meeting geometry" | As "Pairing geometry", for several face types | A wrong partner or flag between two types |
| "Several whole picture" | As "Whole picture", with its handedness check, for several face types | A picture of the wrong type, or one split or mirrored |
| "Known translation fill" | The lattice of translations of `*442` with `111`, with no coset table and no face mask map | An error that the crate and the walk over the faces share |
| "Several seams" | As "Face seams", with the edge lengths on the masks | A seam that differs from the masks, and a mask at a scale of its own |
| "Several upright pictures" | As "Upright pictures", in the plane and the disk | A picture of several types turned against its mask |

No test checks the direction of a picture other than A on the ball, and no test of this crate tells `n*` from `n22` or `nx` from `*nn`.

A border oracle runs at an odd image size where a mirror can fall exactly on a boundary between pixels, because rounding then decides which neighbouring pixel is a border pixel. A border mask of the ball is rendered with `Shading::Flat`, because shading turns a black border grey near the highlight.

### 8.3. Reference Arithmetic

RND-19. The reference module MUST share no code with `escher-render`, `escher-domain`, or `escher-geometry`, because a formula that the crate and its test share passes the test whether or not it is correct (Section 7 of the architecture).

The module `reference` writes each formula componentwise in 256-bit arithmetic, on the shared core of `escher-reference`. It reads the exact `f64` inputs, pairings, and covectors of the domain through the accessors of `Side`, and compares results in the reference type.

### 8.4. Golden Images

The golden images are PNG files under `crates/escher-render/tests/render/golden/`, rendered at 192 by 192 pixels with a 4 by 4 grid. `golden_images` holds their configurations.

RND-20. The golden-image test MUST decode the committed file with `png`, convert both images to linear light through a table from the reference transfer function, and pass only when at most 16 pixels differ, each in each channel by at most one sample weight $1/n^2$ plus the linear-light size of one 8-bit step at the larger of the two stored values, because a sample that crosses a border on another platform moves the stored value by an amount that depends on the colours, so a limit in stored units would be too loose for dark values and too tight for bright ones. A deliberate defect changes hundreds of pixels, so 16 hides none.

A change that adds a golden image follows these rules:

- The image adds coverage that no other golden image gives.
- The file name writes the canonical signature with its characters joined by hyphens, followed by the setting or the id. A Wythoff fill ends with its marks as three digits, and a whole-face fill or face mask with its marks and the id of its arrangement. A reflection domain writes no star. Any other domain writes `*` as `s` and takes the prefix `rot-`, `wp-`, or `sg-`. A sheared `2222` keeps `rot-`.
- Before that prefix, a coset image takes `cos-`, a polygon mask `mask-`, an image fill `img-`, a Wythoff fill `wy-`, a whole-face fill `wf-`, and a face mask `fmask-`.
- An image in another hyperbolic model ends with the value of `--model`, and one with the intrinsic unit then with `-intrinsic`. A mask ends with its colour, and a face mask of a picture other than A with the number of its picture, from 1 for B.
- A coset image shows a valid colouring and names it by its id under `ColouringSet::ValidClasses` (GRP-37 of the group design), because that is the id that a user passes to the command line. One of a wallpaper group takes the first id, by colour count and then in id order, whose generator columns differ for every two sides with different pairing matrices, so that a renumbering of the sides changes the image as far as the group allows.
- A change of the ids renames and regenerates the images in the same change.

With `ESCHER_UPDATE_GOLDEN` set to exactly `1`, the test writes each rendered image over its committed file and does not compare. Otherwise, a differing image writes `actual-<name>.png` and `difference-<name>.png` under the directory that `CARGO_TARGET_TMPDIR` names, and the test reports every image that failed. Section 14.9 of `docs/design/tooling.md` gives the procedure.

## 9. Dependencies

RND-22. The crate MUST declare only the dependencies of this section, each from one entry in the `[workspace.dependencies]` table of the root `Cargo.toml`, because each further dependency adds build time, licence obligations, and supply-chain risk, and a version declared twice can diverge (DEP-2 of the coding standard).

| Dependency | Kind | Why |
| --- | --- | --- |
| `escher-domain` | Normal, public | `FundamentalDomain` and its sides |
| `escher-geometry` | Normal | The model maps, the isometries of the views, and the wall distances |
| `escher-group` | Normal, public | `Colouring`, `Presentation`, `Word`, and `colour_of` |
| `escher-signature` | Normal | `Geometry`, by which `Renderer::new` chooses the projection |
| `glam` | Normal, public | `DVec2` and `DVec3` (`DEC-4`) |
| `num-complex` | Normal | The complex numbers of the conformal map (`DEC-4`) |
| `png` | Normal | Encoding and decoding of PNG |
| `zune-jpeg` | Normal | Decoding of JPEG (`DEC-146`) |
| `thiserror` | Normal | The `Display` of the private detail of the error |
| `proptest`, `astro-float-num`, `escher-reference` | Dev | The property tests and the reference arithmetic |

RND-40. The crate MUST take every colouring, colour count, generator, and coset colour from `escher-group` only, because a second copy of the coset table or of the trace in this crate could diverge from the one that the tests of `escher-group` check.

The newest resolution of `png` brings two versions of `miniz_oxide`, which fails the ban on duplicates of cargo-deny. `Cargo.lock` therefore holds `flate2` at 1.1.9. A plain `cargo update` loses the pin, and Section 8 of `docs/design/tooling.md` gives the command that restores it. The crate has no colour crate (`DEC-29`) and no Cargo feature.

## 10. Unverified Statements

PLAN-3 of the plan requires this list. Each row names a statement that the code relies on and that no source establishes. Section 7 of the plan holds the labelled statements in full.

| Label | What the code relies on | Relied on in |
| --- | --- | --- |
| `UNV-1` | The fold terminates for the reflection domains and for `*`. Near a vertex of very high order it can fail to stop within the cap | 5.3, 5.20, 5.25, 6.4, 6.6 to 6.8 |
| `UNV-2` | The fold terminates for pairings that are not reflections. No argument exists for the kites or the spherical group domains | 5.11, 5.14, 5.15, 5.20, 6.8, 6.10, 6.11 |
| `UNV-3` | The behaviour of a point on or near a wall | 5.3, 5.25, 6.2 |
| `UNV-4` | The growth of the fold count and the limits of precision near the limit circle | 6.4 |
| `UNV-6`, `UNV-7`, `UNV-27` | The construction, the default shape, and the parameter ranges of a reflection polygon | 5.13 |
| `UNV-11` | Each wallpaper and spherical group domain gives the group of its signature | 5.14, 5.15 |
| `UNV-13` | The map from the band to the disk | 5.16 |
| `UNV-14` | The wall distances on the hyperboloid and the sphere | 5.17, 5.26, 8.1 |
| `UNV-15` | The gradient form of the border estimate through a chain of folds, in every model, for sides and perpendiculars | 5.4, 5.16, 5.26 |
| `UNV-16` | The lift onto the ball, and the Phong model, whose primary paper is unread | 5.9, 5.10 |
| `UNV-17` | The colouring by cosets is perfect beyond Frettloh's triangle tilings, the side sequence gives the element of the tile, and `colour_of` gives its coset | 5.12, 5.19, 5.31, 5.39 |
| `UNV-18` | The parity colouring is that of the two cosets of the orientation-preserving subgroup | 5.5, 5.14, 5.15 |
| `UNV-19` | The steps of the low-index search, in the tests only | 5.12 |
| `UNV-25` | The correct rounding of the reference crate, in the tests only | 8.3 |
| `UNV-26`, `UNV-28` | The Euclidean reflection as a matrix, the angle of a lune, and the vertices of the Euclidean triangle | 5.8, 5.9 |
| `UNV-29` | The lune is a strict fundamental domain of its two reflections | 5.9 |
| `UNV-30` | The lune double is a fundamental domain of the cyclic group | 5.11 |
| `UNV-31` | The double of a convex reflection polygon is convex with the stated vertex cycles | 5.11, 5.13 |
| `UNV-32` | The cycle relators of the side presentation as words | 5.12, 12.1 |
| `UNV-33`, `UNV-34` | The pairings and domains of the wallpaper and spherical groups that no source states | 5.14, 5.15 |
| `UNV-35` | No two tiles that share a side have one colour exactly when no side generator fixes coset 0, in the tests only | 8.1, 8.4 |
| `UNV-37` | The regular tiling $\{p, q\}$ of a hyperbolic `*pq2` has the corner of order $q$ at a vertex | 5.24, 5.29 |
| `UNV-38` | The face rule and the edges on a Euclidean or hyperbolic triangle | 5.24, 5.35 |
| `UNV-39` | The perpendiculars cut the triangle into one region for each corner with a face | 5.25 to 5.27, 5.35 |
| `UNV-40` | The generator point of a Euclidean or hyperbolic construction is the unique point on the inactive mirrors at equal distance from the active ones | 5.24 |
| `UNV-41`, `UNV-42`, `UNV-43` | A colouring in whose table no stabilizer element other than the identity fixes a coset maps no face onto itself, and an index of $2nm$ gives $m$ orbits | 5.30 |
| `UNV-44` | The stabilizer of the reference face is the group of order $2n$ of its two mirrors, and the face is the union of the images of the domain under it. No test checks that no other element fixes the face | 5.29, 5.30, 5.31, 5.39 |
| `UNV-45` | The edge pairing for one picture, with its flags, is that of the tiling, and an involution | 5.30, 5.32 |
| `UNV-46` | The picture point of a sample for one picture | 5.31 |
| `UNV-47`, `UNV-48` | As `UNV-44`, for the face of each type and its region | 5.35 to 5.37, 5.39 |
| `UNV-49`, `UNV-50` | As `UNV-41`, for several face types, with $t / (2 n_k)$ pictures of each type | 5.35, 5.36 |
| `UNV-51` | The pictures are the orbits of the stabilizer on the cosets, each of $2n$ cosets | 5.30, 5.31 |
| `UNV-52` | A base word of even length preserves orientation and carries $P$ onto the reference face of its picture, and the meetings between pictures, with their flags, are those of the tiling | 5.30, 5.32 |
| `UNV-53` | The picture point of a sample for several pictures | 5.31 |
| `UNV-54`, `UNV-55`, `UNV-56` | As `UNV-51`, `UNV-52`, and `UNV-53`, for several face types | 5.36, 5.37 |
| `UNV-57` | The projection of a hyperbolic or spherical face from its centre is its flat face polygon, and takes the stabilizer to the flat matrices | 5.31, 5.35 |
| `UNV-58` | Two hyperbolic or spherical faces that share an edge read it alike | 5.31, 5.32, 5.37 |
| `UNV-70` | All samples of one face give an upright picture the same turn | 5.44 |
| `UNV-59` | A valid JPEG file has at least one byte for each 1024 pixels, rounded down | 5.21 |
| `UNV-61`, `UNV-62` | Under the conformal map, two paired edges of a double read a point of the seam alike, and a picture crosses the seam without a bend | 5.19, 5.23, 5.40 |
| `UNV-63` | The nearest singularity of the conformal map around a corner, on which the reach of the cells and the corner series rests | 5.40 |
| `UNV-64` | The accuracy of the conformal map | 5.40 |
| `UNV-66`, `UNV-69` | The ring closes with a translation that fixes every coset, and the search finds that translation. RND-97 checks each one | 5.41 |
| `UNV-67`, `UNV-68` | The map of the bent band and the star is one-to-one, and its inverse and outside test are right. The renderer relies on the checks of `StarMap::locate` | 5.42, 5.43 |
| This design | The trace of a translation of length $L$ on the hyperboloid is $1 + 2 \cosh L$ | 5.41 |
| This design | The tiling has the stated symmetries about the corner of `View::start`, and the samples of the outline give the bounding box of the drawn shape to well within the margin. | 5.42 |
| This design | The movement along an arm by a factor of $h$, the continuity between two frames, and the word of a frame before the side sequence, which also rests on `UNV-17` | 5.43 |
| `UNV-65` | The most even flat angles exist, are unique, and give a convex polygon, and the search over the sets of fixed corners finds them. No source gives the term that keeps the outline from leaping | 5.40 |
| This design | The screen tangents of Sections 5.2, 5.9, and 5.16 are the partial derivatives of their maps, times $h$ | 5.2, 5.9, 5.16 |
| This design | For a Euclidean domain, the side value at a point with last coordinate 1 is the distance to the wall | 5.8, 5.17, 8.1 |
| This design | The wall of a side in the Klein model is the chord on which $c_i \cdot (s_1, s_2, 1) = 0$, and the mirrors of `*2222` are the lines of the grid of its rectangle, in the tests only | 8.1 |
| This design | Each mask polygon that `UNV-65` does not cover is convex, and each one is counterclockwise, with equal lengths for the two edges of a pair of sides | 5.22 |
| This design | The centre $C$ lies strictly inside every side and $C'$ strictly inside $P$, each vertex of a spherical domain with a mask polygon has $C \cdot V_j > 0$, each ray from either centre meets the boundary once, and the sector of step 3 gives the exit side, for the radial map | 5.23 |
| This design | The radial map is a continuous bijection onto the mask polygon, proportional along each side | 5.19, 5.20, 5.23 |
| This design | The closure gives exactly the pairs of colours that occur across a side, a normal subgroup gives at most two edges in a class, the carrying puts marked ends together, and the code colours differ for $N$ up to 896 | 5.19 |
| This design | The corner order is the integer nearest to $\pi$ over the corner angle, step 5 of Section 5.24 gives a point at equal distance from the active sides, steps 5 to 7 succeed, and each active side has a corner with a face | 5.24, 5.26 |
| This design | The conditions of Section 5.29 select exactly the regular constructions, and the table of Section 5.35 lists exactly those with two or three face types | 5.29, 5.35 |
| This design | The flat matrices of the stabilizer words differ pairwise | 5.29, 5.35 |
| This design | $F_{m_k}$ is the midpoint of edge 0 of $P_k$ | 5.35 |
| This design | $\mu$ is the image in the default view of the tangent toward the midpoint of edge 0, so a picture appears the same way up as Sections 5.31 and 5.37 state | 5.31, 5.37 |
| This design | Masks laid edge to edge with their marks together show the seam of the render | 5.19, 5.32, 5.37 |
| This design | The centred view shows the corner at the centre of the image with no added turn, and draws the same tiling | 5.34 |
| This design | The functions `translation` map the origin to the given point (Section 13.1 of the geometry design), and every orientation-preserving isometry of the sphere has the form $T(c) R(-\theta)$, which the geometry reference states for the two planes only | 5.34, 5.38 |
| This design | The rotation of the Euclidean plane about a point, for which Section 12 of the geometry reference has a secondary source only, [W-EUCLISO] | 5.34 |
| This design | The closed form of $c$ in the disk, solved from equation 18 of [HT], and that the movement of the half-plane carries $b$ to $a$. That the latter is an isometry is Theorem 7.4.1 of [BEA] (Section 6.3 of the geometry reference) | 5.38 |
| This design | The product of the two half-turns of the ball is the least rotation from $B$ to $A$ | 5.38 |
| This design | The band shows points at a distance of up to $\pi W / (2 H z)$ along its axis | 5.38 |
| This design | A placement moves an image under the flat polygon only, so the tiles meet across their edges as the masks show. The tests compare the image positions, the mask marks, and the colours on both sides of an edge | 5.20 |
| This design | The chord form of the hyperbolic distance, which rests on the code of [HR] only, and that no two neighbouring tiles of a supported domain have marked points within the tolerance. The tests check both on their input sets | 5.39 |
| This design | No cell of the sRGB table holds two thresholds, and the byte of `encode` changes only within $10^{-9}$ of a computed threshold | 5.6 |
| This design | The bounds of the tests and the golden allowance hold on platforms other than those on which CI runs the tests (Section 14.3 of `docs/design/tooling.md`). They were measured on Linux x86-64 | 6, 8.4 |
| Rendering reference | The constants of the sRGB transfer function, which rest on secondary sources, and the rounding of an encoder (items 22, 23, and 25 of Section 13.1 of the rendering reference) | 5.6 |

Averaging in linear light is a choice of the architecture that no source supports.

## 12. Assumptions and Points for the Owner

### 12.1. Assumptions

These readings rest on no source, and a change that breaks one breaks the behaviour that names it:

- No operation of the construction, the view, the fold, or the border estimate rounds in the cases that Sections 6.6 and 6.10 call exact.
- In the platform mathematics library, `f64::sin_cos` of 0 gives exactly 0 and 1, and `powf` of exactly 1 gives 1. Exact tests rely on both.
- A pairing, a placement, and $V^{\mathsf{T}}$ are linear on the vectors of the linear model, so applying them to the screen tangents gives the tangents of the moved point (Sections 5.3 and 5.34).
- The side presentation of each built domain presents its group, so its colourings are those of the tiling (Section 5.12).
- A double is the union of its generating domain and its mirror image (DOM-23 of the domain design), and the domains of `3*2`, `2*n`, and `n*` have the vertices and sides of the kite on which they are built, so rule 4 of Section 5.22 reads their angles correctly.
- `png` 0.18.1 charges the chunk that it reads, one output row, and a palette against the bound of Section 5.21, and does not charge the copy of an Exif chunk that it keeps. A version that charges otherwise can change which Exif chunks decode. The size check of RND-62 bounds the texels whatever `png` does.

### 12.3. Points for the Owner

Each point is open and states the default in use. The points keep their numbers, because other documents cite them:

Point 1. Renormalization (`DEC-31`, Section 6.1). The fold renormalizes nothing. The alternative changes decisions near the limit circle.

Point 2. Unconverged samples (`DEC-7`, Section 5.5) take the border colour. The alternative is a colour of their own, such as the background.

Point 7. The `flate2` pin (Section 9) is lost on a plain `cargo update`. The alternative is a `skip` entry for `miniz_oxide` 0.8 in `deny.toml`, an exception to the policy of Section 8 of `docs/design/tooling.md`.

Point 13. The Euclidean view (`DEC-12`, Section 5.8) spans 8 units with no margin. The alternatives are a span that shows a fixed number of tiles, or one that depends on the size of the domain.

Point 14. The ball view (`DEC-12`, Section 5.9) shows the front hemisphere with the margin of the disk. The alternatives are a view of the back, or a margin of its own.

Point 18. `*2222` with `aspect` 1 or 4 shows no border at one sample per pixel (Section 5.4). The alternative is a span $S$ that keeps the walls off the pixel boundaries, which loses the exact periodicity of these cases.

Point 24. The viewing rotation (`DEC-16`, Section 5.9) is a yaw, a pitch, and a roll about fixed axes of the screen. The alternative is a rotation, a tilt, and a second rotation.

Point 25. The light (`DEC-16`, Section 5.10) is white, fixed to the viewer, and comes from $(-1, 1, 2)$. The alternatives are a light fixed to the ball, or another default direction.

Point 26. The material constants (`DEC-16`, Section 5.10) have no option. The alternative is an option for each.

Point 27. The specular term (`DEC-16`, Section 5.10) never clips a channel. The alternatives are the clamped form of the Phong model, or constants with $k_a + k_d + k_s \le 1$, which dim every colour.

Point 28. Borders and unconverged samples are shaded like fills (`DEC-16`, Section 5.10), so a black border shows a grey highlight. The alternatives are unshaded borders, or shading the averaged pixel.

Point 29. The options of the ball have no effect on another geometry (Section 4.1). The alternative is an error.

Point 30. The dark outline at the rim (Section 5.9) is accepted. The alternative is a fade or a cutoff of the border near the rim.

Point 31. Around a vertex of a large order, the ball shows only border colour (Section 5.9). The alternative is a warning when every sample is a border sample.

Point 33. The range of accuracy of the border estimate on the ball (Section 6.7) is every measured rim distance. The alternative is a largest share of differing samples, such as 1 percent, which would end the range a few pixels from the rim.

Point 34. `fold` does not rescale a small vector on the sphere (Section 6.1). The alternative multiplies the point and the tangents once by $2^{1000}$ below a threshold such as $2^{-900}$, so `Fold::point` then returns the rescaled vector.

Point 35. The margin of $\tau$ at the vertices of the rotation domains and of the doubles of the reflection polygons (Section 6.2) is below the factor 8. The alternatives are a larger $\tau$ with new golden images, or image vertices and covectors that the domain design rounds more accurately.

Point 37. `Fill::Parity` gives one colour on a rotation domain with no error (`DEC-32`, Section 5.11). The alternative is an error kind of the library.

Point 40. Mirror sides are drawn like paired sides (`DEC-55`, Section 5.14), so several groups share their default picture. The alternative draws mirror sides with another width or colour, which changes the image of every reflection domain and rotation domain, or adds an option.

Point 41. The bounds of the wallpaper domains (Section 6.10) hold for the measured settings only, and the step bounds have small margins. The alternatives are a bound that grows with the elongation of the domain, which no measurement supports, or wider margins, which give a weaker check.

Point 42. The default view of `*`, `x`, and `1` (`DEC-61`, Section 5.15) shows one tile or a plain ball. The alternative is a tilted default view for these three signatures.

Point 43. No picture is known to tell `n*` from `n22` or `nx` from `*nn` (`DEC-61`, Section 5.15). The alternative of point 40 would give them pictures of their own.

Point 44. The step bounds of the spherical group domains (Section 6.11) have a margin of at most one step. The alternatives are the cap as the bound, which checks only convergence, or a wider margin.

Point 46. The fallback of an image fill without a `backing` (`DEC-89`, Section 5.20) is the background. The alternatives are the nearest edge texel, or the solid colour that the colour would have without the image.

Point 47. The alpha of such an image fill (`DEC-89`, Section 5.20) is composited over the background. The alternative composites over the default colour of the coset.

Point 51. A seam class whose carrying reaches an edge with both ends shows marks at both ends (`DEC-98`, Section 5.19), which asks for artwork that matches itself reversed. The alternatives are to refuse such a colouring, or a mark of another form that tells the two directions apart.

Point 56. An edge paired with itself by a turned neighbour has marks at both ends (`DEC-118`, Section 5.32). The alternative is a mark of another form.

Point 57. The search gives one arrangement for each class of subgroups (`DEC-115`, Section 5.30). No source read states how the pictures of two conjugate arrangements relate. The alternative lists every subgroup.

Point 58. The constructions with one face type on `*n22` are refused (`DEC-120`, Section 5.29), because the proposal `DEC-81` keeps `*n22` out of the regular tilings. The alternative accepts them.

Point 60. The order and the reference faces of the pictures (`DEC-125`, Section 5.30) come from a breadth-first traversal, so the reference faces lie near $P$. The alternative chooses them by their position in the default view.

Point 61. A base word of odd length gets the centre mirror appended (`DEC-125`, Section 5.30). The alternative paints the mask of such a picture mirrored, which `UNV-52` does not cover.

Point 62. On the ball, a picture other than A can appear turned or squashed on its reference face, or lie on the far side (Section 5.31). The alternative takes as the reference face of each picture the face of its orbit nearest the viewer.

Point 63. The centred view adds no turn (`DEC-135`, Section 5.34). The alternative turns the picture about the corner, such as to put a side on the first axis, which needs a rule for each kind of domain.

Point 64. On the ball, the centring comes before the viewing rotation (`DEC-135`, Section 5.34), so `--rotation` turns the centred ball. The alternative applies the rotation first, so the corner always faces the viewer.

Point 65. Every mask that `WholeFace::render_mask` draws for an arrangement with several pictures has one scale (`DEC-144`, Sections 5.32 and 5.37). One alternative fits each mask to its own image, so the user scales masks to lay them together. The other applies the one scale to several face types only.

Point 66. The centre mirror of a face with $2n$ sides is side $k + 1$ (`DEC-141`, Section 5.35). The alternative takes side $k$, which numbers the edges from the other kind.

Point 67. The pictures of several face types keep on the ball only the direction toward edge 0 (Section 5.37). The alternative is that of point 62.

Point 68. The constructions with several face types on `*n22` and `*222` are accepted (`DEC-140`, Section 5.35), while those with one face type stay refused (point 58). The alternative refuses them too.

## 13. Security Considerations

The options, the views, the domain settings, and every image stream are untrusted. The library reads no environment variable and keeps no state between calls. The limits of Section 4.1 bound the memory of one image, about 201 MB for the largest render. These costs stay unbounded, so a caller with untrusted input or a deadline sets limits of its own:

- Time. With every option at its limit, an image whose samples do not converge takes about $1.7 \times 10^{15}$ steps.
- The number of image fills. The texels of one image take up to $2^{28}$ bytes, and a fill holds one image for each colour or picture. They stay in memory until the last clone is dropped.
- The length of an image stream. A long stream of skipped chunks, or a reader that blocks, holds the caller until it ends.

The size limit also bounds the memory for decoding a JPEG image, but several scans need much more than one, because the decoder keeps values for every sample of every channel until the last scan. For an image of $2^{26}$ pixels with four channels, the measured peak of the process was 1284 MiB in several sequential scans, 772 MiB for a progressive image, and 260 MiB in one scan, each with the 256 MiB of the texels. A turn by 90 degrees takes a second copy of the texels, but only after the decoder is freed.

## 15. References

### 15.1. Normative References

- [RFC2119] Bradner, S., "Key words for use in RFCs to Indicate Requirement Levels", BCP 14, RFC 2119, March 1997, <https://www.rfc-editor.org/info/rfc2119>.
- [RFC8174] Leiba, B., "Ambiguity of Uppercase vs Lowercase in RFC 2119 Key Words", BCP 14, RFC 8174, May 2017, <https://www.rfc-editor.org/info/rfc8174>.

### 15.2. Informative References

The tags of the mathematical and software sources resolve to the reference sections of the research documents:

- [CBGS2008], [CLM1954], [FRETTLOH2008], [HAREL1993], [SCHULTE2016], [YUNCKEN2003]: Section 15 of `docs/research/colourings.md`.
- [DAVIS], [NS], [SYMMHUB], [VGRG], [ZUCKER]: Section 14 of `docs/research/rendering.md`.
- [PHONG75]: Section 16.4 of `docs/research/geometry-models.md`.
- [BEA], [HR], [HT], [RAT]: Section 16.1 of `docs/research/geometry-models.md`.
- [SERIES2013], [SOLOMYAK2020]: Section 14.1 of `docs/research/fundamental-domains.md`.
- [W-EUCLISO], [W-PHONG]: Section 16.3 of `docs/research/geometry-models.md`.
