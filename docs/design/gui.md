# GUI Design

| Field | Value |
| --- | --- |
| Status | Living document |
| Date | 2026-12-23 |
| Applies to | The first iteration of the GUI application of Escher: the crate `escher-gui`, and the change to `escher-scene` that it needs |

## 1. Scope

This document specifies the first iteration of the graphical user interface (GUI) of Escher, which runs on Linux and renders on the central processing unit (CPU). A part marked with a milestone of Section 12, such as (G5), is planned. When the mark is on a heading, it covers the whole section. Every other part exists.

The core has these parts, and Section 12 lists the later steps:

- Choice of a symmetry.
- View control: pan, zoom, rotation, turning the sphere, and the hyperbolic models.
- Plain and picture fills on the basic tiles (G5), and whole pictures on the polygons of a regular tiling (G6).
- Placing pictures by dragging (G5).
- PNG export (G7).

Painting in Escher, dragging tile edges, animation, and rendering on the graphics processing unit (GPU) belong to later phases of `docs/design/roadmap.md`.

`docs/design/render.md` specifies the renderer, and `docs/design/scene.md` the defaults and the choice of colourings and arrangements that the GUI shares with the command-line tool. This document states only what the GUI adds. The change that builds a planned part removes its mark, and moves what belongs to another crate into the design document of that crate (Hard Rule 1 of `AGENTS.md`).

## 2. Requirements Language

Best Current Practice (BCP) 14 defines the key words in this section.

The key words "MUST", "MUST NOT", "REQUIRED", "SHALL", "SHALL NOT", "SHOULD", "SHOULD NOT", "RECOMMENDED", "NOT RECOMMENDED", "MAY", and "OPTIONAL" in this document are to be interpreted as described in BCP 14 [RFC2119] [RFC8174] when, and only when, they appear in all capitals, as shown here.

The labels GUI-1 to GUI-8 and GUI-17 are withdrawn and are not reused.

### 2.1. Terminology

- basic tiles: The copies of the fundamental domain.
- polygons: The faces of a regular tiling, such as the heptagons of $\{7, 3\}$, each made of several basic tiles.
- tile: A basic tile or a polygon, whichever the artist fills.
- slot: One colour of the current colouring, or one picture of the current arrangement, with its plain colour, its optional picture, and the placement of that picture. Slots are named A, B, and so on, in the order of the colours or pictures.
- picture: An image that the artist opens to fill the tiles of a slot.
- canvas: The middle part of the window, which holds the picture area.
- picture area: The rectangle on the canvas that shows the tiling. It has the shape of the exported image.
- document: The value that holds the state of the application (Section 6).
- edited tile: The one tile, chosen by a click, on which a drag moves the picture of its slot.
- fast pass: The rendering of a frame with one sample for each pixel.
- full pass: The rendering of a frame with a grid of 4 by 4 samples for each pixel.

The terms view, home view, screen map, pan limit, picture placement, mask polygon, mask placement, mask map, face mask map, coset fill, Wythoff fill, whole-face fill, flat face polygon, arrangement, and regular construction are those of `docs/design/render.md`.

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

The crate `escher-gui` holds the window, the application state, the threads, and the file dialogs (G5). Its binary of the same name only calls `run` of the library target. The library also exports `App`, the window with its state and threads, so that the tests can drive the window without the binary. Section 3.1 of `docs/design/architecture.md` gives the dependencies between the crates, and Section 10 of this document covers the external crates.

When the window cannot open, a thread cannot start, or the event loop fails later, `run` writes the reason to standard error and returns a failure status, because no window is left to show it. `ErrorKind` names these causes `Window`, `Threads`, and `EventLoop`.

Milestone G6 adds the default arrangement of Section 6.3 to `escher-scene`, although only the GUI uses it.

## 6. State

The application state is one document, which holds everything that a picture depends on:

| Part | Contents | Default |
| --- | --- | --- |
| Symmetry | The signature and its shape parameters. The parameters have their defaults until G11 | `*642`, with the default parameters |
| Tiles | The basic tiles with a colouring, or the polygons of a regular construction, `010` or `100`, with an arrangement (G6) | The basic tiles with the default colouring of SCN-5 of `docs/design/scene.md`. For polygons, the default arrangement of Section 6.3 |
| Slots (G5) | For each: a plain colour, an optional picture, and its placement | The default colours, no picture |
| Look | The border width and colour, the background, and the light and shading of the ball. They are fixed at the defaults until G8 | Border 2 thousandths of the shorter side of the picture area, in black, with the other defaults of `escher render` |
| View | `View` and the hyperbolic model | The home view, in the Poincare disk |
| Page (G7) | The shape of the picture area, and the size and samples of the export. Until G7, the picture area fills the canvas | The shape of the window (Section 9) |

From G5, the GUI passes each picture as a `Paint::Placed` with the plain colour of its slot as the `backing` (Section 5.20 of `docs/design/render.md`).

Each frame works on its own copy of the parts that it needs, together with the pixel size of the picture area. The copy is cheap, because the domain is shared. From G5, the pictures are shared in the same way, and each search and export (G7) also works on its own copy. The interface state, such as a running drag, the size of the window, and the edited tile (G5), is not part of the document.

GUI-9. The GUI MUST give the border width relative to the shorter side of the picture area and convert it to pixels for each render, because a width fixed in pixels would look thinner in a large export than on the canvas.

### 6.1. What Each Change Rebuilds

| Change | Rebuilt |
| --- | --- |
| View, model, window size, page (G7) | The renderer |
| Plain colour, picture, placement (G5) | The fill and the renderer |
| Border, background, light (G8) | The render options and the renderer |
| Tiles (G6) | The colouring or the arrangement, by a search where it needs one, then the fill and the renderer |
| Shape parameter (G11) | The domain, the coset fill on it with the same colouring id, and the renderer |
| Symmetry | Everything |

### 6.2. Change of Symmetry

On a change of symmetry:

1. The view returns to the home view, because the present centre shows nothing meaningful in another tiling, and the renderer can refuse it in another geometry. The hyperbolic model stays for the next hyperbolic symmetry.
2. The shape parameters and the colouring take their defaults. The choice between basic tiles and polygons (G6) stays where the new symmetry offers the same construction (Section 6.3), and returns to the basic tiles otherwise. A thumbnail (G8) sets it.
3. (G5) Each new slot takes the colour, picture, and placement of the slot with the same letter. A slot without a predecessor starts with its default colour and no picture.
4. (G5) A picture without a place stays in the slot list, greyed, with the reason. This happens to slots beyond the new number, and to every picture on a domain without a mask polygon (Section 5.22 of `docs/design/render.md`). It returns when a later choice has a place for it.

A change between basic tiles and polygons within one symmetry (G6) follows steps 3 and 4 and keeps the view. A picture that finishes decoding (G5) after a change goes to the slot letter that it was opened for, greyed when that slot is gone.

GUI-10. From G5, a change of symmetry or tiles MUST NOT discard a picture or its placement, because the artist tries many symmetries with one picture and would otherwise have to open and place it again. Only removing or replacing a picture discards it.

### 6.3. Default Arrangement (G6)

The polygons are available on `*pq2` with $p \ge q \ge 3$, as $\{p, q\}$ and, when $p > q$, its dual $\{q, p\}$, each only when its polygon has at most 32 sides. One picture on a polygon with $n$ sides needs the index $2n$, and the index limit of a regular construction is 64 (Section 6.1 of `docs/design/scene.md`). The default arrangement comes from these steps:

1. Search the arrangements with 1 picture, then with 2, and so on to the index limit, and stop at the first number of pictures that has any. When none has any, or a search stops at its work limit first, there is no default arrangement, and Section 7.4 applies.
2. Among these, prefer the ones in which every neighbour is turned and none is mirrored, by the flags of `WholeFace::edges`.
3. Take the lowest id.

The first step asks the artist for as few pictures as possible: one for $\{7, 3\}$ and $\{6, 4\}$, and three for $\{3, 7\}$. The second keeps lettering and figures from appearing mirrored where the tiling allows it. The third only makes the choice repeatable.

## 7. Window

The window has the canvas in the middle and these parts around it:

- Left panel: the signature field with example signatures, the symmetry thumbnails (G8), and a short list of pointer and key actions.
- Right panel (G5): the slot list, with the source panel below it.
- Toolbar above: Open picture (G5), Home, Model, Look (G8), and Export (G7).
- Status line below: the signature, the geometry, the number of colours, the zoom, and messages.

The side panels have a fixed width.

At the first start, the canvas shows the default symmetry in its default colours. From G5, the hint "Click a tile to choose it, then open a picture" stays until the first picture is opened.

### 7.1. Controls of the Core

| Control | Behaviour |
| --- | --- |
| Signature field | Takes any supported signature in orbifold notation, ignores spaces around it, and applies it on Enter |
| Home | Returns to the home view. Disabled while the view is the home view |
| Model | Poincare disk, half-plane, band, or Klein disk. Shown for a hyperbolic symmetry only |
| Symmetry thumbnails (G8) | One group each for the plane, the sphere, and the hyperbolic plane. A click applies the symmetry |
| Pictures on (G6) | "Basic tiles", or the polygons by name, such as "Heptagons {7,3}" and "Triangles {3,7}". Shown where polygons are available (Section 6.3) |
| Slot list (G5) | One row for each slot, with its letter, swatch, and thumbnail. A click selects the slot |
| Colour editor (G5) | The twelve default colours, sliders for hue, saturation, and value, and a `#rrggbb` field |
| Open picture (G5) | Opens a PNG file for the selected slot, or for slot A when none is selected. A field beside the button takes a typed path. A replaced picture keeps the placement of the slot |
| Remove picture (G5) | Returns the slot to its plain colour |
| Source panel (G5) | The picture of the selected slot with the outline of its polygon over it, fields for the offset, angle, and scale, and a reset button |
| Look (G8) | Border width from 0 to 20 thousandths, border colour, background colour, and shading on or off for the ball |
| Export (G7) | Opens the export panel (Section 9) |

Each group of thumbnails (G8) has a row of tilings, which fill the polygons, and below it the signatures, which fill the basic tiles:

| Group | Tilings | Signatures |
| --- | --- | --- |
| Plane | $\{4,4\}$, $\{6,3\}$, $\{3,6\}$ | All 17 groups |
| Sphere | $\{3,3\}$, $\{4,3\}$, $\{3,4\}$, $\{5,3\}$, $\{3,5\}$ | `*332`, `*432`, `*532`, `332`, `432`, `532`, `3*2`, `*522`, `522`, `2*5`, `*55`, `55`, `5*`, `5x` |
| Hyperbolic plane | $\{7,3\}$, $\{8,3\}$, $\{5,4\}$, $\{6,4\}$, $\{4,6\}$, $\{3,7\}$ | `*732`, `*642`, `*542`, `*433`, `*443`, `732`, `642`, `433`, `*2223`, `*3333`, `3333`, `*22222` |

The thumbnail of a signature shows the parity colouring where it needs no search, and one colour with borders otherwise. That of a tiling shows its polygons in one colour with borders. The render thread draws the thumbnails after the first frame of the canvas. The name is printed below each one, and a mark shows the symmetries that take no pictures.

### 7.2. Pointer and Keyboard

From G5, a click on the canvas selects the slot of the tile under the pointer, which is `Location::colour`, and makes that tile the edited tile. If the slot has a picture, the tile is outlined. A change of symmetry, tiles, or shape ends the editing, because that tile no longer exists.

| Action | Effect |
| --- | --- |
| Drag | Pans the view, or turns the ball |
| Drag with the middle button | Pans. From G5, it also pans on the edited tile, as does a drag with Space held |
| Drag with the right button | Turns the view by the angle that the pointer sweeps about the middle of the picture area |
| Wheel | Zooms at the pointer, by a factor of 1.1 for each step |
| Arrow keys | Pan by a tenth of the shorter side of the picture area |
| `+`, `-`, `[`, `]` | Zoom in and out at the middle, and turn the view by 5 degrees either way |
| `Home` | Home view |
| `Escape` | Ends a running drag and restores the view from before the press. From G5, it otherwise ends the editing of the tile |
| `Tab` | Hides or shows the panels |
| Drag the edited tile, when its slot has a picture (G5) | Moves the picture, in every copy at once |
| Shift while dragging a picture (G5) | Moves it along one axis of the picture only |
| Ctrl and wheel (G5) | Scales the picture of the edited tile about its centre, by 1.05 for each step |
| Shift and wheel (G5) | Turns the picture of the edited tile, by 5 degrees for each step |
| Arrow keys, when the slot of the edited tile has a picture (G5) | Move the picture by a hundredth of its shorter side |
| `Ctrl+O` (G5), `Ctrl+E` (G7) | Open a picture, and export |

The keys act while the canvas has the focus, which a press on it gives. A press becomes a drag after 4 logical pixels of movement. Until then it is a click. A second button pressed during a drag starts no other drag. The release of any button ends the drag, because Slint may not report the release of the others after it.

The GUI moves the view through `dragged`, `zoomed`, and `turned` of `Renderer` (Section 5.38 of `docs/design/render.md`), and keeps the last view when one of them returns `None`. A pan starts from the view and the pointer position at the start of the gesture. A turn, the wheel, and the keys start from the view in the document, so that quick steps add up before the next frame appears. The home action also undoes the turn that a drag along a loop can leave.

The frame on screen keeps its renderer, which serves these methods, `shows`, and `locate` (G5). The window converts each pointer position to the pixels of that frame, which can have half the size of the picture area (Section 8.1), so the result matches what the artist sees. After a change of symmetry, neither the pointer nor the keys move the view until the first frame of the new tiling is on screen.

When the view, the model, or the window size changes during a drag, such as by the wheel, the gesture starts again at the present pointer position and from the new view.

A change of the model or the window size can leave the view beyond the pan limit. The render thread then draws the view that `Renderer::within_pan_limit` returns, and the document takes that view when the frame arrives, unless its own view has changed since the request.

During a picture drag (G5), the GUI converts the pointer movement to a change of the `offset` with the derivative of `Location::picture` (Section 5.39 of `docs/design/render.md`) at the start of the drag. It takes that derivative by differences over half a pixel inside the tile. The drag can then leave the tile and continue without a jump. The picture follows the pointer exactly in the plane, and to first order elsewhere. When the tile is too small for the differences, the drag pans.

The arrow keys and the turn of a picture (G5) act as seen on the edited tile, also when it is mirrored or turned. They take the same derivative at the pixel of the tile nearest to the mean of its visible pixels. An arrow key moves the picture along the derivative of its screen direction, and a turn takes the sign of the determinant. When no pixel of the tile is visible, they follow the axes of the mask, as if the tile were neither mirrored nor turned.

### 7.3. Source Panel (G5)

The source panel edits the same placement as the canvas, for exact work. It shows the whole picture at a fixed position, and over it the outline of the part that the tile shows. The outline is that of `Renderer::picture_outline` (Section 5.39 of `docs/design/render.md`) under the inverse of the picture placement, because the picture stays fixed in the panel. The outline follows these drags:

- A drag inside the outline moves the outline.
- A drag on a corner of the outline scales it about its centre.
- A drag outside the outline turns it about its centre.

The panel applies the inverse of these movements to the picture placement. The numeric fields show the placement itself, and a value outside the limits of Section 5.20 of `docs/design/render.md` returns to the nearest accepted one.

### 7.4. Errors and Waiting

| Situation | What the artist sees |
| --- | --- |
| The signature does not parse | A message under the field with the reason, and the wrong characters selected in the field. The message starts with the position of the first of them, unless the whole text is wrong |
| The signature is valid, but its tiling cannot be built | A message under the field that names the signature, and says that Escher cannot draw it yet or gives the reason |
| The search for the default colouring stops at its limit | The tiles in one colour, and the reason in the status line until the next symmetry |
| The view reaches a pan limit | "The view cannot move further." in the status line, with a link to the home view, until the artist next moves the view |
| A frame cannot be drawn | A message in the status line with the reason, until a frame succeeds |
| The picture cannot be read, is not a PNG file, or is over a limit (G5) | A message with the file name and the reason |
| The symmetry takes no pictures (G5) | A note in the slot list, and Open picture is disabled |
| A search runs on the search thread (G6 or G10) | The canvas of Section 8.2, and "Finding the colouring" or "Finding the arrangement" in the status line. The controls stay active |
| Such a search finds nothing or stops at its limit (G6 or G10) | The tiles in the plain colour of slot A, with the pictures greyed and the reason in the status line |
| An export fails (G7) | A message with the reason |

The pan limit message appears when `dragged` returns `None` and `shows` is `true` for both positions, so a pointer that leaves the disk or the ball during a drag causes no message. The status line shows one message at a time: the pan limit first, then a failed frame, then a stopped search. A new symmetry clears all three.

GUI-11. The GUI MUST leave the document as it was after an error, because the artist would otherwise lose work to a typing mistake. From G5, a search without a result also keeps every picture and placement in the document, and the greying is display only. Messages appear beside the control or in the status line, and no error opens a dialog that blocks the window.

## 8. Threads

The application has these threads:

| Thread | Work |
| --- | --- |
| UI thread | The Slint event loop, and the only writer of the document |
| Render thread | Builds domains, searches the default colouring, takes render requests, and renders the rows on its own rayon pool with one thread fewer than the machine has, and at least one |
| Search thread (G6 or G10) | The searches for arrangements and for other colourings |
| File thread (G5) | The file dialogs and picture decoding |
| Export thread (G7) | One export at a time, on a second pool with half the threads of the machine, and at least one |

The search for the default colouring is short, so it needs no thread of its own. Domains stay on the render thread when the search thread is added, because a new symmetry would otherwise wait behind a search. Exports (G7) get a thread of their own, so that a long one does not block Open picture. The libraries start no threads, so the pools belong to `escher-gui` (RND-2).

GUI-12. The UI thread MUST NOT render, build a domain, search, or read or write a file, because each of these can take longer than a frame and would freeze the window.

### 8.1. Preview

1. Each change of the document or the window makes one render request. At most one request waits, and a newer one replaces it.
2. The render thread takes the request and finishes its fast pass, also when a newer request arrives. The canvas therefore keeps moving during a long drag.
3. When 140 milliseconds pass after the fast pass without new input, which is a request or a signature, it starts the full pass. From G5, it also computes the coverage of the edited tile with `Renderer::tile_rows`. The outline of the tile runs where the coverage changes between neighbouring pixels.
4. New input stops the full pass. The render thread checks for it before each row. When the input brings no new request, such as a signature that Escher cannot draw, the full pass starts again after another pause.

When the last fast pass took longer than 33 milliseconds, the next one renders at half the width and height, and Slint enlarges it. It never goes below half. The render thread returns to the full size when the time of the last pass predicts less than 25 milliseconds for it.

The fast pass draws a nonzero border at least 1.1 pixels wide, because one sample for each pixel can miss a border of one pixel entirely (Section 5.4 of `docs/design/render.md`).

From G5, while the view moves, the outline of the edited tile is hidden. While a picture moves, it stays, because the tile does not move.

GUI-13. The canvas MUST show complete frames only, because a frame with bands of two views looks torn.

The render thread fills a `SharedPixelBuffer` and leaves it for the UI thread in a mailbox, which holds one frame and replaces it by a newer one. The UI thread makes the `Image`, which cannot cross threads [SLINT-API]. Slint does not merge posted closures, so the render thread calls `Weak::upgrade_in_event_loop` only when the mailbox was empty.

A frame has the physical pixel size of the picture area, or half of it. The UI thread makes no request for an area with a side of 0, because an empty buffer causes a panic. From G7, the page keeps the last shape of the window without a side of 0.

Every typed signature carries a number. The UI thread drops a domain whose number is not the latest, and a frame of an earlier symmetry.

### 8.2. Searches

While the render thread builds a domain and searches its default colouring, the last tiling stays on the canvas.

The rest of this section is planned with the search thread, which G6 or G10 adds when the arrangement searches need it. A search cannot be cancelled. The search thread therefore runs one at a time, and holds one waiting request, which a newer one replaces. Every request carries a number, as a signature does.

Until such a search returns, the canvas shows the plain colour of slot A: on the basic tiles, or on the polygons through the Wythoff fill, which needs no search. The parity colouring appears at once where it needs none. The slot list fills in when the result is known. A result stays available for the session.

## 9. PNG Export (G7)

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
| `rfd` (G5) | Latest | Defaults off, with `xdg-portal`, which needs `libdbus-1` at run time | The open and save dialogs |
| `rayon` | As in the workspace | Default | The render pool, and the export pool (G7) |
| `glam` | As in the workspace | As in the workspace | Positions and the view of `escher-render` |
| `i-slint-backend-testing` | Exactly the version of `slint` | Default | Tests only |

The tilde pins Slint to 1.19, because the unreleased version after it moves `renderer-femtovg-wgpu` from wgpu 30, which slang-rust uses, to wgpu 31 (Section 16.3 of `docs/research/rust-ecosystem.md`).

The application selects the software renderer by default, because the canvas is a finished image and this renderer needs the least work on the UI thread. It chooses in code only when the environment variable `SLINT_BACKEND` is absent, because Slint reads that variable only for what the code leaves open. `renderer-femtovg-wgpu` is compiled in for the GPU phase.

The code of `slint::include_modules!()` fails lints of the workspace, though not `unsafe_code`. It sits in the private module `ui`, under the one lint exception for generated code that Section 4.4 of the coding standard describes. The crate exports only the component `MainWindow` from it. The lints that fire depend on the content of the `.slint` files. `build.rs` compiles with `with_debug_info(true)`, because the testing backend finds elements only then.

From G5, the desktop portal provides the file dialogs. `rfd` gives the same answer for a cancelled dialog and a missing portal, so the typed path is always offered. Files dropped from the desktop are not supported, because Slint may not deliver them on Linux.

Section 8 of `docs/design/tooling.md` covers the licences, the duplicate crates, and the unmaintained crates that Slint brings, and its Section 7.1 the system libraries of the build.

GUI-16. `just check` MUST pass without a display and a GPU (TOOL-8 of `docs/design/tooling.md`), so no test opens a window or creates a wgpu device.

The development container lacks `libXcursor`, so the application runs there on Wayland only until the container image gains it.

## 11. Tests

| Layer | Oracle | What it catches |
| --- | --- | --- |
| State tests, without a window | The rules of Sections 6.2, 7.2, and 7.4, and the table of Section 6.1 | A wrong movement of the view, stale parts, and, from G5, lost pictures |
| Preview schedule, with scripted requests and pass times in place of the renderer | The order and the kind of the passes of Section 8.1 | A starved preview, and a missing full pass |
| Single passes of the render thread, without a window | The size, the edges, and the borders of the image, and the view that the frame carries | A pass with the wrong samples or border, a full pass that new input does not stop, and a view beyond the pan limit |
| Window tests with `i-slint-backend-testing` | The canvas and the texts of the window after simulated input | A control that is connected wrongly, and a frame that never reaches the event loop |
| Default arrangement in `escher-scene` (G6) | The listing of `escher info` and the steps of Section 6.3 | A choice that needs more pictures or mirrors without need |
| Export (G7) | The bytes of the renderer for the same document, and the untouched target file after a cancel | A different view, and a damaged file |

The owner judges the look and the feel of dragging at the end of each milestone.

## 12. Milestones

Each milestone merges on its own.

| Milestone | Result | Needs |
| --- | --- | --- |
| G5 | Slots, plain colours, and pictures on the basic tiles, with `rfd` and the file thread, dragging, the source panel, and carrying over between symmetries | None |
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

G6 and G7 can run in parallel. The owner's order decides which of G10, G11, and G12 starts first.

## 13. Unverified Statements

| Statement | Used in | Handling |
| --- | --- | --- |
| Panning without a limit: the view is moved back near the origin by a group element, whose word is then put before the side sequence of each sample so that the colour stays right. SymmHub does the first part (Section 4.8 of `rendering.md`), and no source read states the rule for the colour (`UNV-17`) | G15 | Not built until a source or a Lean proof covers it |
| Whether `renderer-femtovg-wgpu` stalls while the window is hidden | Section 10 | A test by hand before the GPU phase uses that renderer |

## 14. Security Considerations

The GUI reads no file before G5. From then on, a picture is an untrusted file. `Image::decode_png` bounds its size before it allocates memory (RND-62), and the GUI reads a picture through that function only. A picture at the limit takes 256 MiB of memory, and the GUI sets no bound on the total over all slots.

## 15. References

### 15.1. Normative References

- [RFC2119] Bradner, S., "Key words for use in RFCs to Indicate Requirement Levels", BCP 14, RFC 2119, March 1997, <https://www.rfc-editor.org/info/rfc2119>.
- [RFC8174] Leiba, B., "Ambiguity of Uppercase vs Lowercase in RFC 2119 Key Words", BCP 14, RFC 8174, May 2017, <https://www.rfc-editor.org/info/rfc8174>.

### 15.2. Informative References

- [SLINT-API] docs.rs, "slint 1.19.1", <https://docs.rs/slint/1.19.1/slint/>, accessed 2026-12-22.
