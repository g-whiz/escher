# GUI Design

| Field | Value |
| --- | --- |
| Status | Living document |
| Date | 2026-12-22 |
| Applies to | The first iteration of the GUI application of Escher: the planned crates `escher-gui` and `escher-scene`, and the changes to `escher-render` that they need |

## 1. Scope

This document specifies the first iteration of the graphical user interface (GUI) of Escher, which runs on Linux and renders on the central processing unit (CPU). The core has these parts, and Section 12 lists the later steps:

- Choice of a symmetry.
- Plain and picture fills on the basic tiles, and whole pictures on the polygons of a regular tiling.
- Placing pictures by dragging.
- View control: pan, zoom, rotation, turning the sphere, and the hyperbolic models.
- PNG export.

Painting in Escher, dragging tile edges, animation, and rendering on the graphics processing unit (GPU) belong to later phases of `docs/design/roadmap.md`.

`docs/design/render.md` specifies the renderer, and `docs/design/cli.md` the defaults that the GUI shares with the command-line tool. This document states only what changes. The change that builds each part moves its specification into the design document of its crate (Hard Rule 1 of `AGENTS.md`).

## 2. Requirements Language

Best Current Practice (BCP) 14 defines the key words in this section.

The key words "MUST", "MUST NOT", "REQUIRED", "SHALL", "SHALL NOT", "SHOULD", "SHOULD NOT", "RECOMMENDED", "NOT RECOMMENDED", "MAY", and "OPTIONAL" in this document are to be interpreted as described in BCP 14 [RFC2119] [RFC8174] when, and only when, they appear in all capitals, as shown here.

### 2.1. Terminology

- basic tiles: The copies of the fundamental domain.
- polygons: The faces of a regular tiling, such as the heptagons of $\{7, 3\}$, each made of several basic tiles.
- tile: A basic tile or a polygon, whichever the artist fills.
- slot: One colour of the current colouring, or one picture of the current arrangement, with its plain colour, its optional picture, and the placement of that picture. Slots are named A, B, and so on, in the order of the colours or pictures.
- picture: An image that the artist opens to fill the tiles of a slot.
- picture placement: The offset, angle, and scale of a picture relative to the mask polygon or the flat face polygon (Section 5.3).
- canvas: The middle part of the window, which holds the picture area.
- picture area: The rectangle on the canvas that shows the tiling. It has the shape of the exported image.
- document: The value that holds the state of the application (Section 6).
- edited tile: The one tile, chosen by a click, on which a drag moves the picture of its slot.
- home view: The canonical view of `docs/design/render.md`, with zoom 1.
- fast pass: The rendering of a frame with one sample for each pixel.
- full pass: The rendering of a frame with a grid of 4 by 4 samples for each pixel.

The terms mask polygon, mask placement, mask map, face mask map, coset fill, Wythoff fill, whole-face fill, flat face polygon, arrangement, and regular construction are those of `docs/design/render.md`.

## 3. Decisions

| Decision | Basis |
| --- | --- |
| Linux, Slint, and the CPU renderer first | Owner |
| The contents of the core, with whole pictures on polygons, and the order of the later steps from the choice of a colouring to mask export | Owner |
| The core takes PNG pictures only, and JPEG is a small later step | Owner |
| Each colour has its own picture, with no switch that puts one picture on every tile | Owner |
| A gap or a transparent part of a picture shows the plain colour of its slot in the GUI | Owner |
| Panning stops at a limit in the core, and panning without a limit is the last step | Owner |
| No reload of a picture when its file changes, automatic or by a button | Owner |
| Pictures and their placement carry over to a new symmetry where they fit, and extra tiles start with plain colours | Owner |
| Slint under `GPL-3.0-only`, with the licences and duplicate crates that it needs | Owner |
| Everything else in this document | Proposal |

## 4. Crates

| Planned crate | Kind | Contents |
| --- | --- | --- |
| `escher-scene` | Library | What the command-line tool and the GUI must decide in the same way |
| `escher-gui` | Binary `escher-gui` with a thin library target for its tests | The window, the application state, the threads, and the file dialogs |

`escher-scene` is a crate of its own because two binaries need the same defaults and ids, and a second copy would diverge. It takes these parts of `escher-cli`:

- The default colours, and the rule for more colours than there are defaults (CLI-44).
- The default colouring, `one`, `parity`, and an id, with the searches that resolve them (CLI-34, CLI-43, CLI-61).
- The construction of the coset fill, the Wythoff fill, and the whole-face fill from a colouring and a list of paints.
- The listing of arrangements, the names of their pictures, and the index limits (CLI-66, CLI-67, CLI-75).
- The parser of the colour text `#rgb` and `#rrggbb` (`DEC-29`). RND-5, which gives that parser to the command line, changes with it.

Milestone G6 adds the default arrangement of Section 6.3, which only the GUI uses.

Argument parsing, output text, and the thread pool stay in `escher-cli`. The move also removes the repeated index limit and the single-caller accessors that Section 4 of `docs/design/roadmap.md` lists.

GUI-1. `escher-scene` MUST return structured errors with an `ErrorKind` and the values involved, and MUST NOT name a command-line flag or a control, because each front end tells its user where to fix the input in its own terms. `escher-cli` maps each error to its present text.

GUI-2. The change that adds `escher-scene` MUST NOT change any output, exit status, error text, or snapshot of `escher-cli`, because a difference would show that the two copies disagree. Choosing a colouring and resolving it therefore stay two calls, so that errors keep their order, and `escher-cli` unwraps an error that `escher-scene` wraps, so that no `caused by` line is added.

`escher-scene` starts no threads and opens no files. It depends on `escher-signature`, `escher-group`, `escher-domain`, and `escher-render`. `escher-gui` depends on these five crates, on `escher-geometry`, and on the external crates of Section 10.

## 5. Changes to the Renderer

GUI-3. The changes of this section MUST NOT change any byte that `escher render` or `escher render-masks` writes, because the golden images and the users of the command line rely on them (RND-32).

### 5.1. View

`escher-render` gains a public type `View` and a builder option `view`, which is absent by default:

```rust
pub struct View {
    centre: DVec3,
    turn: f64,
    zoom: f64,
}
```

| Field | Meaning | Home | Accepted |
| --- | --- | --- | --- |
| `centre` | The tiling point at the middle of the image, in the linear model of the geometry | `ORIGIN` of the geometry | Within distance 7 of the origin in the hyperbolic plane and 65 in the plane, and any point of the sphere |
| `turn` | The counterclockwise turn of the picture about its middle, in radians | 0 | Any finite number |
| `zoom` | The magnification | 1 | 0.25 to 64 |

A value outside these limits, or a centre that cannot be normalized, gives the error kind `InvalidOption`. So does `view` together with the option `centre` or a nonzero `rotation`, because the options would name two different views. The limits do not depend on the image, so a stored view is valid at every size and shape. The size, the sample grid, and the hyperbolic model stay options of their own.

The texels of `Image` move behind an `Arc`, so that the GUI can build a new `Renderer` for each view from a clone of the fill without copying texels.

With the centre $c$ and the turn $\theta$, the placement isometry is

$$P = T(c) \, R(-\theta)$$

where $T$ is `translation` and $R$ is `rotation` of the module of `escher-geometry` for the geometry. $P$ takes the place of the placement isometry in the table of Section 5.34 of `docs/design/render.md`, and on the ball it takes the place of $V^{\mathsf{T}}$. RND-82 then applies unchanged. The zoom divides the scale $h$ or $g$ of the screen map, so it magnifies about the middle of the image.

GUI-4. When the centre is exactly the home centre and the turn is exactly 0, the renderer MUST omit the product with $P$, as RND-81 requires of the canonical view, so that an export at the home view equals the image of `escher render` with the same options.

The sources are in `docs/research/geometry-models.md`. For the hyperbolic plane, Section 6.1 gives the matrices and their product, and equation 13 of [HT] in Section 7.1 the general orientation-preserving isometry as a rotation and a translation. Section 12 gives the Euclidean form $\phi(x) = a + Ax$, and Section 11.1 the orthogonal matrices of the sphere.

### 5.2. Moving the View

The renderer turns pointer movements into views, because it owns the screen maps. Each method starts from the `View` that the caller gives, not from that of the renderer, and returns a new one, or none when the movement is not possible:

| Method of `Renderer` | Result |
| --- | --- |
| `dragged(view, from, to)` | The view in which the tiling point that `view` shows at the pixel position `from` is at `to` |
| `zoomed(view, at, factor)` | `view` at the new zoom, with the tiling point at `at` kept in place |
| `turned(view, angle)` | `view` with `angle` added to `turn` |

Let $P$ be the placement of `view`, and let $A$ and $B$ be the points that the screen map lifts from `from` and `to` at the zoom of `view`, before the placement. The new placement is $P' = P M$, where the movement $M$ is an isometry with $M B = A$. Many isometries meet that condition, and the choice decides how much the picture turns under the pointer:

| Model | Movement $M$ |
| --- | --- |
| Plane | $T(A) \, T(-B)$, the translation by $A - B$ |
| Poincare and Klein disk | $T(C)$ for the disk position $c$ below |
| Half-plane | $w \mapsto s w + t$, with $s = a_2 / b_2$ and $t = a_1 - s b_1$ for the half-plane positions $a$ and $b$ of $A$ and $B$ |
| Band | $T(A) \, T(B)^{-1}$ |
| Ball | $(2 N N^{\mathsf{T}} - I)(2 B B^{\mathsf{T}} - I)$ for $N = (A + B) / \lvert A + B \rvert$, the least rotation from $B$ to $A$ |

In the disk, with the disk positions $a$ and $b$ of $A$ and $B$ as complex numbers and $q = a - b$,

$$c = \frac{q + a b \bar{q}}{1 - \lvert a b \rvert^2}$$

solves $(b + c)/(1 + \bar{c} b) = a$, the translation of [HT], equation 18, applied to $b$. The rule $T(A) \, T(B)^{-1}$ would hold the point too, but it visibly turns the picture near the rim of the disk and in the half-plane.

The view keeps $c' = P' O$, normalized, for the origin $O$, and the angle $\theta'$ of the rotation $T(c')^{-1} P'$. For the half-plane, the angle comes from the images under $M$ of the origin and one other point, so $M$ needs no matrix. A drag in the half-plane changes the stored turn, although the picture only slides and scales, so no test expects the turn to stay constant. Storing the centre and the angle keeps rounding errors from collecting over many gestures.

A drag with any button starts from the view at the start of the gesture. The wheel and the keys start from the view in the document, so that quick steps add up before the next frame appears.

In the half-plane and the band, `turned` is a hyperbolic rotation about the centre of the view, so the picture does not turn rigidly. In hyperbolic and spherical geometry, a drag along a loop can leave the picture turned, which the home action undoes.

`zoomed` applies the same movement with $A$ and $B$ lifted from `at` under the old and the new zoom. When `at` lies outside the model at either zoom, it magnifies about the middle.

`dragged` returns none when `from` or `to` lies outside the model, or when the new centre cannot be normalized. The GUI then keeps the last view.

The pan limits keep the visible samples inside the range of accuracy of Section 6.4 of `docs/design/render.md`. They depend on the width $W$, the height $H$, and the zoom $z$ of the image:

| Geometry or model | Limit on the centre |
| --- | --- |
| Hyperbolic, every model | Distance at most 7 from the origin. Samples within distance 7.5 of the centre then stay accurate, and in the disk the rest is a ring about a thousandth of the radius wide |
| Band, in addition | Distance from the origin plus $\pi W / (2 H z)$ at most 14.5 |
| Euclidean | Distance from the origin plus half the visible diagonal at most 65 |
| Spherical | None |

Where the visible part alone exceeds the bound of 14.5 or 65, only the origin is allowed.

GUI-5. `dragged` MUST return no view that lies beyond a pan limit and farther from the origin than the given one, and `zoomed` MUST move a centre beyond a limit straight toward the origin to $10^{-9}$ inside the limit, because samples beyond a limit can take a wrong tile, and zooming out would otherwise stick. The margin keeps rounding from making `View` refuse the centre. No other operation applies these limits. A resize, a change of shape, a half-size pass, and an export draw any valid `View`.

### 5.3. Picture Placement

`Paint` gains a variant for a placed picture, with these values:

| Value | Meaning | Default | Accepted |
| --- | --- | --- | --- |
| `offset` | The shift $d$, in units of the shorter side of the picture, to the right and down | $(0, 0)$ | Each coordinate from -10 to 10 |
| `angle` | The turn $\alpha$ about the centre of the picture, clockwise on the mask | 0 | Any finite number |
| `scale` | The magnification $s$ | 1 | 0.05 to 20 |
| `backing` | The colour outside the picture, under its transparent parts, where the mask map gives its fallback, and on a whole face without a face mask map. In the last two cases, the existing paints keep the background (Section 5.31 of `docs/design/render.md`) | The background | Any colour |

Let $q$ be the image position that the mask placement or the arrangement placement gives today, for a picture of $W$ by $H$ pixels with the shorter side $S$ and the centre $k = (W/2, H/2)$. The renderer reads the picture at

$$q' = k + \frac{1}{s} R(-\alpha) \, (q - k - S d), \qquad R(\alpha) = \begin{pmatrix} \cos \alpha & -\sin \alpha \\ \sin \alpha & \cos \alpha \end{pmatrix}$$

This is a definition. At the default placement, the polygon lies inside the picture, so the picture covers the tile. The offset is relative to the picture size, so replacing a picture by one of another size keeps the framing. The GUI always passes the plain colour of the slot as `backing`, and the command line keeps the background.

GUI-6. `Paint::Image` MUST keep its present operations and background colour, with no product with a default placement, for the reason of RND-81. The new variant extends RND-59 and RND-60: its value depends on the folded point, the picture, its placement, and its backing only.

The placement moves the picture inside the mask polygon, or inside the flat face polygon $Q_X$ of a whole-face fill. The mask map does not change, so the picture still meets itself across the edges as the masks show, and a mirrored tile shows it mirrored.

### 5.4. From the Screen to the Tiling

`Renderer::locate(position, size)` takes a position in pixels and the size of a picture, and returns a `Location`, or none for a point outside the model or a fold that did not converge:

| Part of `Location` | Meaning |
| --- | --- |
| `colour` | The index of the paint of the tile, which is the slot. With a whole-face fill, it is the picture that Section 5.31 of `docs/design/render.md` finds |
| `picture` | The position $q$ before the picture placement, in units of the shorter side of the picture `size` that the caller gives, relative to its centre. None when the fill has no polygon |
| `tile` | An opaque `Tile` that identifies this copy of the domain or face. None when the domain has no mask polygon, as for `*55`, where the vertex sum behind $C$ can be zero |

GUI-7. `locate` MUST use the screen map, placement, fold, and mask map or face mask map of a rendered sample, because a second path could select another tile than the one that the artist sees. It ignores the borders, so a click on a border takes the tile below it.

A `Tile` holds the image $x$ in the tiling of one marked point: the centre $C$ of the mask map for a basic tile, and the face corner $V_c$ for a polygon, so every basic tile of one polygon gives the same `Tile`. Two tiles are equal when their marked points $x$ and $y$ are less than $10^{-3}$ apart. With $d = x - y$, the distance is $\lvert d \rvert$ in the plane and on the sphere, and in the hyperbolic plane

$$2 \operatorname{arsinh}\left(\tfrac{1}{2} \sqrt{\max(d \ast d, 0)}\right)$$

with $\ast$ the Minkowski form, as `hdist` of [HR] computes it (Section 13.4 of `geometry-models.md`). The maximum is an addition of this design, because rounding can make $d \ast d$ slightly negative for equal tiles.

GUI-17. The renderer MUST NOT compare tiles with `hyperbolic::distance`, because its rounding error far from the origin exceeds the tolerance, and equal tiles would count as different.

The tests check that no two neighbouring tiles of the supported domains come within the tolerance.

`Renderer::tile_rows(tile, first_row, coverage)` writes one byte for each pixel, which says whether the pixel centre lies in the tile. The GUI draws the outline of the edited tile from the changes between neighbouring pixels.

### 5.5. sRGB Encoding

A table replaces most calls of the power function, which take a large part of a fast pass:

1. For each byte $b$ from 1 to 255, compute the threshold where the encoded value rounds up to $b$, with the present decoding formula at $(b - 1/2)/255$ (Section 7.5 of `docs/research/rendering.md`).
2. Divide $[0, 1]$ into 4096 equal cells. Each cell holds the byte at its start and the threshold inside it, of which there is at most one.
3. To encode a value, compare it with the threshold of its cell. When it lies within $10^{-9}$ of the threshold, or outside $[0, 1)$, or is not a number, call the present function `encode` instead.

GUI-8. The table MUST give the byte of `encode` for every input, so that no output changes.

## 6. State

The application state is one document, which holds everything that a picture depends on:

| Part | Contents | Default |
| --- | --- | --- |
| Symmetry | The signature and its shape parameters | `*642`, with the default parameters |
| Tiles | The basic tiles with a colouring, or the polygons of a regular construction, `010` or `100`, with an arrangement | The basic tiles with the default colouring of CLI-34. For polygons, the default arrangement of Section 6.3 |
| Slots | For each: a plain colour, an optional picture, and its placement | The default colours, no picture |
| Look | The border width and colour, the background, and the light and shading of the ball | Border 2 thousandths of the shorter side of the picture area, in black, with the other defaults of `escher render` |
| View | `View` and the hyperbolic model | The home view, in the Poincare disk |
| Page | The shape of the picture area, and the size and samples of the export | The shape of the window (Section 9) |

The document is cheap to clone, because the pictures are shared, so each frame, search, and export works on its own clone. The interface state, such as the edited tile and the size of the window, is not part of it.

GUI-9. The GUI MUST give the border width relative to the shorter side of the picture area and convert it to pixels for each render, because a width fixed in pixels would look thinner in a large export than on the canvas.

### 6.1. What Each Change Rebuilds

| Change | Rebuilt |
| --- | --- |
| View, model, page, window size | The renderer |
| Plain colour, picture, placement | The fill and the renderer |
| Border, background, light | The render options and the renderer |
| Tiles | The colouring or the arrangement, by a search where it needs one, then the fill and the renderer |
| Shape parameter, in a later step | The domain, the coset fill on it with the same colouring id, and the renderer |
| Symmetry | Everything |

### 6.2. Change of Symmetry

On a change of symmetry:

1. The view returns home, because its centre means nothing in another tiling. The hyperbolic model stays for the next hyperbolic symmetry.
2. The shape parameters and the colouring take their defaults. The choice between basic tiles and polygons stays where the new symmetry offers the same construction (Section 6.3), and returns to the basic tiles otherwise. A thumbnail sets it.
3. Each new slot takes the colour, picture, and placement of the slot with the same letter. A slot without a predecessor starts with its default colour and no picture.
4. A picture without a place stays in the slot list, greyed, with the reason. This happens to slots beyond the new number, and to every picture on a domain without a mask polygon (Section 5.22 of `docs/design/render.md`). It returns when a later choice has a place for it.

A change between basic tiles and polygons within one symmetry follows steps 3 and 4 and keeps the view. A picture that finishes decoding after a change goes to the slot letter that it was opened for, greyed when that slot is gone.

GUI-10. A change of symmetry or tiles MUST NOT discard a picture or its placement, because the artist tries many symmetries with one picture and would otherwise have to open and place it again. Only removing or replacing a picture discards it.

### 6.3. Default Arrangement

The polygons are available on `*pq2` with $p \ge q \ge 3$, as $\{p, q\}$ and, when $p > q$, its dual $\{q, p\}$, each only when its polygon has at most 32 sides. One picture on a polygon with $n$ sides needs the index $2n$, and the index limit of a regular construction is 64 (CLI-75). The default arrangement comes from these steps:

1. Search the arrangements with 1 picture, then with 2, and so on to the index limit, and stop at the first number of pictures that has any. When none has any, or a search stops at its work limit first, there is no default arrangement, and Section 7.4 applies.
2. Among these, prefer the ones in which every neighbour is turned and none is mirrored, by the flags of `WholeFace::edges`.
3. Take the lowest id.

The first step asks the artist for as few pictures as possible: one for $\{7, 3\}$ and $\{6, 4\}$, and three for $\{3, 7\}$. The second keeps lettering and figures from appearing mirrored where the tiling allows it. The third only makes the choice repeatable.

## 7. Window

The window has the canvas in the middle and these parts around it:

- Left panel: the signature field, with the symmetry thumbnails below it.
- Right panel: the slot list, with the source panel below it.
- Toolbar above: Open picture, Home, Model, Look, and Export.
- Status line below: the signature, the geometry, the number of slots, the zoom, and messages.

The side panels have a fixed width.

At the first start, the canvas shows the default symmetry in its default colours. The hint "Click a tile to choose it, then open a picture" stays until the first picture is opened.

### 7.1. Controls of the Core

| Control | Behaviour |
| --- | --- |
| Symmetry thumbnails | One group each for the plane, the sphere, and the hyperbolic plane. A click applies the symmetry |
| Signature field | Takes any supported signature in orbifold notation, and applies it on Enter |
| Pictures on | "Basic tiles", or the polygons by name, such as "Heptagons {7,3}" and "Triangles {3,7}". Shown where polygons are available (Section 6.3) |
| Slot list | One row for each slot, with its letter, swatch, and thumbnail. A click selects the slot |
| Colour editor | The twelve default colours, sliders for hue, saturation, and value, and a `#rrggbb` field |
| Open picture | Opens a PNG file for the selected slot, or for slot A when none is selected. A field beside the button takes a typed path. A replaced picture keeps the placement of the slot |
| Remove picture | Returns the slot to its plain colour |
| Source panel | The picture of the selected slot with the outline of its polygon over it, fields for the offset, angle, and scale, and a reset button |
| Model | Poincare disk, half-plane, band, or Klein disk. Shown for a hyperbolic symmetry only |
| Look | Border width from 0 to 20 thousandths, border colour, background colour, and shading on or off for the ball |
| Export | Opens the export panel (Section 9) |

Each group has a row of tilings, which fill the polygons, and below it the signatures, which fill the basic tiles:

| Group | Tilings | Signatures |
| --- | --- | --- |
| Plane | $\{4,4\}$, $\{6,3\}$, $\{3,6\}$ | All 17 groups |
| Sphere | $\{3,3\}$, $\{4,3\}$, $\{3,4\}$, $\{5,3\}$, $\{3,5\}$ | `*332`, `*432`, `*532`, `332`, `432`, `532`, `3*2`, `*522`, `522`, `2*5`, `*55`, `55`, `5*`, `5x` |
| Hyperbolic plane | $\{7,3\}$, $\{8,3\}$, $\{5,4\}$, $\{6,4\}$, $\{4,6\}$, $\{3,7\}$ | `*732`, `*642`, `*542`, `*433`, `*443`, `732`, `642`, `433`, `*2223`, `*3333`, `3333`, `*22222` |

A signature shows the parity colouring where it needs no search, and one colour with borders otherwise. A tiling shows its polygons in one colour with borders. The render thread draws the thumbnails after the first frame of the canvas. The name is printed below each one, and a mark shows the symmetries that take no pictures.

### 7.2. Pointer and Keyboard

A click on the canvas selects the slot of the tile under the pointer and makes that tile the edited tile. If the slot has a picture, the tile is outlined. A change of symmetry, tiles, or shape ends the editing, because that tile no longer exists.

| Action | Effect |
| --- | --- |
| Drag the edited tile, when its slot has a picture | Moves the picture, in every copy at once |
| Drag anywhere else | Pans the view, or turns the ball |
| Drag with the middle button, or with Space held | Pans, also on the edited tile |
| Drag with the right button | Turns the view by the angle that the pointer sweeps about the middle of the picture area |
| Wheel | Zooms at the pointer, by a factor of 1.1 for each step |
| Ctrl and wheel | Scales the picture of the edited tile about its centre, by 1.05 for each step |
| Shift and wheel | Turns the picture of the edited tile, by 5 degrees for each step |
| Shift while dragging a picture | Moves it along one axis of the picture only |
| Arrow keys | Move the picture of the edited tile by a hundredth of its shorter side, or pan by a tenth of the picture area when no tile is edited or its slot has no picture |
| `+`, `-`, `[`, `]` | Zoom in and out at the middle, and turn the view by 5 degrees either way |
| `Home` | Home view |
| `Escape` | Cancels a running drag, or else ends the editing of the tile |
| `Ctrl+O`, `Ctrl+E`, `Tab` | Open a picture, export, and hide or show the panels |

A press becomes a drag after 4 logical pixels of movement. Until then it is a click.

During a picture drag, the GUI converts the pointer movement to a movement on the mask polygon or flat face polygon with the derivative of `Location::picture` at the start of the drag. It takes that derivative by differences over half a pixel inside the tile. The drag can then leave the tile and continue without a jump. The picture follows the pointer exactly in the plane, and to first order elsewhere. When the tile is too small for the differences, the drag pans.

The arrow keys and the turn of a picture act as seen on the edited tile, also when it is mirrored or turned. They take the same derivative at the pixel of the tile nearest to the mean of its visible pixels. An arrow key moves the picture along the derivative of its screen direction, and a turn takes the sign of the determinant. When no pixel of the tile is visible, they follow the axes of the mask, as if the tile were neither mirrored nor turned.

When the view changes during a drag, such as by the wheel, the gesture starts again at the present pointer position and from the new view. Each frame carries its scale, which converts pointer positions to its pixels, and its renderer, on which the GUI calls `locate`. Section 5.2 says from which view a movement starts.

### 7.3. Source Panel

The source panel edits the same placement as the canvas, for exact work. It shows the whole picture at a fixed position, and the outline of the mask polygon or flat face polygon over the part that the tile shows:

- A drag inside the outline moves the outline.
- A drag on a corner of the outline scales it about its centre.
- A drag outside the outline turns it about its centre.

The panel applies the inverse of these movements to the picture placement. The numeric fields show the placement itself, and a value outside the limits of Section 5.3 returns to the nearest accepted one.

### 7.4. Errors and Waiting

| Situation | What the artist sees |
| --- | --- |
| The signature does not parse | The message under the field, with the position of the first wrong character |
| The signature is valid but not supported | The message names the signature and says that Escher cannot draw it yet |
| The picture cannot be read, is not a PNG file, or is over a limit | A message with the file name and the reason |
| The symmetry takes no pictures | A note in the slot list, and Open picture is disabled |
| A search runs | The canvas of Section 8.2, and "Finding the colouring" or "Finding the arrangement" in the status line. The controls stay active |
| A search finds nothing or stops at its limit | The tiles in the plain colour of slot A, with the pictures greyed and the reason in the status line |
| The view reaches a pan limit | "The view cannot move further" in the status line, with a link to the home view |
| An export fails | A message with the reason |

GUI-11. The GUI MUST leave the document as it was after an error, because the artist would otherwise lose work to a typing mistake. A search without a result also keeps every picture and placement in the document, and the greying is display only. Messages appear beside the control or in the status line, and no error opens a dialog that blocks the window.

## 8. Threads

The application has these threads:

| Thread | Work |
| --- | --- |
| UI thread | The Slint event loop, and the only writer of the document |
| Render thread | Builds domains, takes render requests, and runs the bands of rows on its own rayon pool with one thread fewer than the machine has, and at least one |
| Search thread | The searches for colourings and arrangements |
| File thread | The file dialogs and picture decoding |
| Export thread | One export at a time, on a second pool with half the threads of the machine, and at least one |

Domains are built on the render thread, because a new symmetry would otherwise wait behind a search. Exports have a thread of their own, so that a long one does not block Open picture. The libraries start no threads, so the pools belong to `escher-gui` (RND-2).

GUI-12. The UI thread MUST NOT render, build a domain, search, or read or write a file, because each of these can take longer than a frame and would freeze the window.

### 8.1. Preview

1. Each change of the document or the window makes one render request. At most one request waits, and a newer one replaces it.
2. The render thread takes the request and finishes its fast pass, also when a newer request arrives. The canvas therefore keeps moving during a long drag.
3. When 140 milliseconds pass without a new request, it starts the full pass and computes the coverage of the edited tile.
4. A new request stops the full pass. The render thread checks for one before each band of 16 rows.

When the last fast pass took longer than 33 milliseconds, the next one renders at half the width and height, and Slint enlarges it. It never goes below half. The render thread returns to the full size when the time of the last pass predicts less than 25 milliseconds for it.

The fast pass draws a nonzero border at least 1.5 pixels wide, because one sample for each pixel can miss a border of one pixel entirely (Section 5.4 of `docs/design/render.md`).

While the view moves, the outline of the edited tile is hidden. While a picture moves, it stays, because the tile does not move.

GUI-13. The canvas MUST show complete frames only, because a frame with bands of two views looks torn.

The render thread fills a `SharedPixelBuffer` and sends it with `Weak::upgrade_in_event_loop`. The UI thread makes the `Image`, which cannot cross threads [SLINT-API]. Slint does not merge posted closures, so the render thread keeps at most one frame waiting there. It renders at the physical pixel size of the picture area, and skips a request with a side of 0, because an empty buffer causes a panic. The page keeps the last shape of the window without a side of 0.

### 8.2. Searches

A search cannot be cancelled. The search thread therefore runs one at a time, and holds one waiting request, which a newer one replaces. Every request carries a number, and the UI thread drops a result whose number is not the latest.

Until a search returns, the canvas shows the plain colour of slot A: on the basic tiles, or on the polygons through the Wythoff fill, which needs no search. The parity colouring appears at once where it needs none. The slot list fills in when the result is known. A result stays available for the session.

## 9. PNG Export

The export panel has these settings:

| Setting | Default | Accepted |
| --- | --- | --- |
| Shape | The shape of the window | The window, square, 4:3, 3:2, 16:9, each also upright, or the width and height typed separately |
| Longer side in pixels | 4096 | 1 to 16384, and at most $2^{26}$ pixels in total |
| Samples for each pixel | 4 by 4 | 1, 2, 4, 8, or 16 squared |

The picture area is the largest rectangle of the chosen shape that fits on the canvas. Every screen map scales with the size of the image, so the same `View` shows the same part of the tiling on the canvas and in the export.

GUI-14. An export MUST use the document, view, and model that the canvas shows when the artist starts it, at the size and samples of the panel, and MUST leave out the outline of the edited tile, because the artist exports what the canvas shows and the outline is a tool.

The panel takes the path from the save dialog or from a typed field, and asks before it replaces a file at a typed path. The dialog asks for its own. The export then runs in the background with a progress bar and a cancel button, and the artist can continue to work.

GUI-15. An export MUST write a temporary file in the target directory and rename it to the chosen name only when the image is complete, because a failed or cancelled export would otherwise destroy the file that it replaces.

## 10. Dependencies

| Crate | Version | Features | Purpose |
| --- | --- | --- | --- |
| `slint` | `~1.19` | Defaults off, with `std`, `compat-1-18`, `backend-winit`, `renderer-femtovg-wgpu`, and `renderer-software` | The user interface |
| `slint-build` | `~1.19` | Default | Compiles the `.slint` files in the build script |
| `rfd` | Latest | Defaults off, with `xdg-portal`, which needs `libdbus-1` at run time | The open and save dialogs |
| `rayon` | As in the workspace | Default | The render pools |
| `i-slint-backend-testing` | Exactly the version of `slint` | Default | Tests only |

The tilde pins Slint to 1.19, because the unreleased version after it moves `renderer-femtovg-wgpu` from wgpu 30, which slang-rust uses, to wgpu 31 (Section 16.3 of `docs/research/rust-ecosystem.md`).

The application selects the software renderer by default, because the canvas is a finished image and this renderer needs the least work on the UI thread. It chooses in code only when the environment variable `SLINT_BACKEND` is absent, because Slint reads that variable only for what the code leaves open. `renderer-femtovg-wgpu` is compiled in for the GPU phase.

The code of `slint::include_modules!()` fails lints of the workspace, though not `unsafe_code`. It goes into a private module `ui`, which re-exports only the component, with one `#[expect(..., reason = "...")]` on the module for the lints that fire. The list depends on the content of the `.slint` files. `build.rs` compiles with `with_debug_info(true)`, because the testing backend finds elements only then.

The desktop portal provides the file dialogs. `rfd` gives the same answer for a cancelled dialog and a missing portal, so the typed path is always offered. Files dropped from the desktop are not supported, because Slint may not deliver them on Linux.

The change that adds Slint also changes `deny.toml`, under TOOL-24, TOOL-26, and TOOL-31 of `docs/design/tooling.md`:

- It allows `GPL-3.0-only`, `BSD-2-Clause`, `BSD-3-Clause`, `Zlib`, `ISC`, and `BSL-1.0`. The last one comes from a target other than Linux, and cargo-deny checks all targets.
- It adds one `skip` entry with a reason for each duplicate that `just check-deny` reports, with no wildcard and no change to `multiple-versions`.

The same change records the system libraries of the build in `docs/design/tooling.md`.

GUI-16. `just check` MUST pass without a display and a GPU (TOOL-8), so no test opens a window or creates a wgpu device.

The development container lacks `libXcursor`, so the application runs there on Wayland only until the container image gains it.

## 11. Tests

| Layer | Oracle | What it catches |
| --- | --- | --- |
| `escher-scene` unit tests, and the snapshots of `escher-cli` | The snapshots as they are | A changed default, id, or message |
| View property tests in `escher-render` | The defining property: `locate` finds the same tiling point at `to` after a drag as at `from` before it, and at the pointer after a zoom. The rebuilt placement equals $P M$ | A wrong movement, order of factors, or model map |
| Default arrangement in `escher-scene` | The listing of `escher info` and the steps of Section 6.3 | A choice that needs more pictures or mirrors without need |
| View comparison | The home view against the canonical bytes, and a view centred on a corner against the option `centre` | A needless product, and another meaning of the centre |
| Picture placement | The default placement against `Paint::Image` up to rounding, and quarter turns and shifts against a picture whose texels were moved | A wrong direction or unit |
| `locate`, on basic tiles and polygons | The colour of a rendered pixel at the same position, border pixels left out | A second path from the screen to the tiling |
| sRGB table | `encode`, near every threshold and on random inputs | A changed output byte |
| State tests, without a window | The rules of Section 6.2 and the table of Section 6.1 | Lost pictures, and stale parts |
| Render and search threads, with a fake renderer and clock | The order of the frames and the dropped results | Old frames, torn frames, and a starved preview |
| Window tests with `i-slint-backend-testing` | The document after simulated input | A control that is connected wrongly |
| Export | The bytes of the renderer for the same document, and the untouched target file after a cancel | A different view, and a damaged file |

The owner judges the look and the feel of dragging at the end of each milestone from G3 on.

## 12. Milestones

Each milestone merges on its own.

| Milestone | Result | Needs |
| --- | --- | --- |
| G1 | `escher-scene` holds the logic that moves out of `escher-cli`, and `escher` works as before | None |
| G2 | `escher-render` has `View`, its movements, shared texels, and the sRGB table | None |
| G3 | `escher-gui` opens a window, takes a signature, shows the tiling with the preview of Section 8.1 without the coverage of the edited tile, and pans, zooms, turns, and switches the model. A test by hand shows whether `renderer-femtovg-wgpu` stalls when the window is hidden | G1, G2 |
| G4 | `escher-render` has picture placement, `locate`, and `tile_rows`, for basic tiles and polygons | G2 |
| G5 | Slots, plain colours, and pictures on the basic tiles, with `rfd` and the file thread, dragging, the source panel, and carrying over between symmetries | G3, G4 |
| G6 | Whole pictures on the polygons of a regular tiling, with the default arrangement added to `escher-scene` | G5 |
| G7 | PNG export with its panel and its thread | G5 |
| G8 | Thumbnails of the signatures and tilings, and the look panel. The core is complete | G6, G7 |
| G9 | JPEG pictures | G5 |
| G10 | Choice of a colouring and an arrangement, and tilings with several kinds of polygon | G8 |
| G11 | Shape sliders | G8 |
| G12 | Undo and redo | G8 |
| G13 | Project files, with a format designed in its own section first | G12 |
| G14 | Mask export | G10 |
| G15 | Panning without a limit | G8, and a source or proof for its colour rule (Section 13) |

Milestones whose needs are met can run in parallel: G1 with G2, G3 with G4, and G6 with G7. The owner's order decides which of G10, G11, and G12 starts first.

## 13. Unverified Statements

| Statement | Used in | Handling |
| --- | --- | --- |
| `hyperbolic::translation` and `spherical::translation` map the origin to the given point (Section 13.1 of `docs/design/geometry.md`, and item 27 of Section 15.1 of `geometry-models.md`) | 5.1, 5.2 | The existing reference tests check both |
| Every orientation-preserving isometry of the sphere is $T(c) R(-\theta)$. The reference states this form for the hyperbolic and the Euclidean plane only | 5.2 | The view tests |
| The closed form of $c$ for the disk, solved from equation 18 of [HT]. A prototype confirmed it on random pairs | 5.2 | The view tests |
| The movement $w \mapsto s w + t$ of the half-plane carries $b$ to $a$. That it is an isometry is Theorem 7.4.1 of [BEA] (Section 6.3 of `geometry-models.md`) | 5.2 | The view tests |
| The product of two half-turns on the sphere is the least rotation from $B$ to $A$ | 5.2 | The view tests check $M B = A$ and that $M$ fixes $A \times B$ |
| The band shows points at a distance of up to $\pi W / (2 H z)$ along its axis. A prototype measured wrong pixels without this limit | 5.2 | An accuracy test at the limit |
| The chord form of the hyperbolic distance rests on the code of [HR] only | 5.4 | A test against the reference arithmetic |
| The rotation of the plane about a point has a secondary source only [W-EUCLISO] in Section 12 of `geometry-models.md` | 5.1 | The view tests check it |
| The placement of a picture keeps the match across the edges that the masks show. The mask map is unchanged, and no source covers it | 5.3 | A golden image |
| Panning without a limit: the view is moved back near the origin by a group element, whose word is then put before the side sequence of each sample so that the colour stays right. SymmHub does the first part (Section 4.8 of `rendering.md`), and no source read states the rule for the colour (`UNV-17`) | G15 | Not built until a source or a Lean proof covers it |

## 14. Security Considerations

A picture is an untrusted file. `Image::decode_png` bounds its size before it allocates memory (RND-62), and the GUI reads a picture through that function only. A picture at the limit takes 256 MiB of memory, and the GUI sets no bound on the total over all slots.

## 15. References

### 15.1. Normative References

- [RFC2119] Bradner, S., "Key words for use in RFCs to Indicate Requirement Levels", BCP 14, RFC 2119, March 1997, <https://www.rfc-editor.org/info/rfc2119>.
- [RFC8174] Leiba, B., "Ambiguity of Uppercase vs Lowercase in RFC 2119 Key Words", BCP 14, RFC 8174, May 2017, <https://www.rfc-editor.org/info/rfc8174>.

### 15.2. Informative References

The tags [BEA], [HR], [HT], and [W-EUCLISO] are those of the reference list of `docs/research/geometry-models.md`.

- [SLINT-API] docs.rs, "slint 1.19.1", <https://docs.rs/slint/1.19.1/slint/>, accessed 2026-12-22.
