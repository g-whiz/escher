# GUI Design

| Field | Value |
| --- | --- |
| Status | Living document |
| Date | 2026-12-27 |
| Applies to | The first iteration of the GUI application of Escher, the crate `escher-gui` |

## 1. Scope

This document specifies the first iteration of the graphical user interface (GUI) of Escher for Linux, macOS, and Windows, which renders on the central processing unit (CPU). A part marked with a milestone of Section 12, such as (G15), is planned. Every other part exists.

The core has these parts, and Section 12 lists the later steps:

- Choice of a symmetry, by its signature or from thumbnails.
- View control: pan, zoom, rotation, turning the sphere, and the hyperbolic models.
- Plain and picture fills on the basic tiles and on the polygons that they form, in a colouring or an arrangement that the artist chooses.
- Placing pictures by dragging.
- The shape of the tiles, by sliders.
- The look: the border, the background, and the shading of the ball.
- Project files, to save the work and open it again, and recovery copies of unsaved work.
- PNG export, of the tiling and of masks on which the artist paints the pictures.

Painting in Escher, dragging tile edges, animation, and rendering on the graphics processing unit (GPU) belong to later releases (Section 3 of `docs/design/roadmap.md`).

`docs/design/render.md` specifies the renderer, and `docs/design/scene.md` the defaults and the choice of colourings and arrangements. This document states only what the GUI adds. The change that builds a planned part removes its mark, and moves what belongs to another crate into the design document of that crate (Hard Rule 1 of `AGENTS.md`).

## 2. Requirements Language

Best Current Practice (BCP) 14 defines the key words in this section.

The key words "MUST", "MUST NOT", "REQUIRED", "SHALL", "SHALL NOT", "SHOULD", "SHOULD NOT", "RECOMMENDED", "NOT RECOMMENDED", "MAY", and "OPTIONAL" in this document are to be interpreted as described in BCP 14 [RFC2119] [RFC8174] when, and only when, they appear in all capitals, as shown here.

The labels GUI-1 to GUI-8 and GUI-17 are withdrawn and are not reused.

### 2.1. Terminology

- basic tiles: The copies of the fundamental domain.
- polygons: The faces of a tiling that `PolygonTiling::all` lists (Section 6.3 of `docs/design/scene.md`), such as the heptagons of $\{7, 3\}$. One tiling can have several kinds.
- tile: A basic tile or a polygon, whichever the artist fills.
- slot: One colour of the current colouring, one picture of the current arrangement, or one kind of polygon in plain colours, with its plain colour, its optional picture, and the placement of that picture. Slots are named A, B, and so on, in the order of the colours, pictures, or kinds.
- picture: An image that the artist opens to fill the tiles of a slot.
- canvas: The middle part of the window, which holds the picture area.
- picture area: The rectangle on the canvas that shows the tiling. It has the shape of the exported image.
- document: The value that holds the state of the application (Section 6).
- artwork: The part of the document that undo restores: the symmetry, the tiles, all slots with the greyed ones, and the look.
- step: One action of the artist that changed the artwork (GUI-20).
- edited tile: The one tile, chosen by a click, on which a drag moves the picture of its slot.
- recovery copy: A project file that the window writes by itself while work is unsaved, so that the work survives a crash. The recovery folder holds these copies (Section 6.8).
- fast pass: The rendering of a frame with one sample for each pixel.
- full pass: The rendering of a frame with a grid of 4 by 4 samples for each pixel.

The terms view, home view, screen map, pan limit, picture placement, mask polygon, mask placement, mask map, face mask map, coset fill, Wythoff fill, whole-face fill, flat face polygon, arrangement, and regular construction are those of `docs/design/render.md`.

## 3. Decisions

| Decision | Basis |
| --- | --- |
| Linux, Slint, and the CPU renderer first | Owner |
| The contents of the core, with whole pictures on polygons, and the order of the later steps from the choice of a colouring to mask export | Owner |
| Pictures are PNG or JPEG files | Owner |
| Each colour has its own picture, with no switch that puts one picture on every tile | Owner |
| A gap or a transparent part of a picture shows the plain colour of its slot in the GUI | Owner |
| Panning stops at a limit, and panning without a limit (G15) comes later (Section 3.8 of `docs/design/roadmap.md`) | Owner |
| No reload of a picture when its file changes, automatic or by a button | Owner |
| Pictures and their placement carry over to a new symmetry where they fit, and extra tiles start with plain colours | Owner |
| Slint under `GPL-3.0-only`, with the licences and duplicate crates that it needs | Owner |
| At most 12 colours or pictures in the window (Section 6.6) | Owner |
| Previews in the default colours, and a larger one for the preview under the pointer (Section 6.6) | Owner |
| In the window, a picture on one of several kinds of polygon starts fitted to its own polygon, and not at the one scale of `DEC-144` (Section 6.3) | Owner |
| `Ctrl+O` opens a project, and `Ctrl+Shift+O` a picture | Owner |
| A project holds the original picture files with their metadata, and `README.md` warns about it | Owner |
| Moving, turning, or zooming the view does not make a project unsaved | Owner |
| Which older projects a new version opens (Section 6 of `docs/design/project.md`) | Owner |
| Automatic saving, so that a crash does not cost all the work since the last save (Section 6.8) | Owner |
| Everything else in this document, and the default arrangement of SCN-13 of `docs/design/scene.md` | Proposal |

## 4. Crates

The crate `escher-gui` holds the window, the application state, the threads, and the file dialogs. Its binary of the same name only calls `run` of the library target. The library also exports `App`, the window with its state and threads, so that the tests can drive the window without the binary. `App::new` takes the recovery folder, or `None` for no copies, and `run` passes the one that the exported function `recovery_folder` finds (Section 6.8.1). Section 3.1 of `docs/design/architecture.md` gives the dependencies between the crates, and Section 10 of this document covers the external crates.

When the window cannot open, a thread cannot start, or the event loop fails later, `run` writes the reason to standard error and returns a failure status, because no window is left to show it. On Windows, a build without debug assertions has no console, so `run` also shows the reason in a message box of the system (Section 13). `ErrorKind` names these causes `Window`, `Threads`, and `EventLoop`.

`escher-scene` lists the tilings by polygons, chooses their default arrangement, lists the colourings and the arrangements, and makes fills from one that a search has already found (Sections 5.1 and 6.3 of `docs/design/scene.md`). Only the GUI needs these, but that crate holds the rules for colours, colourings, and arrangements.

The crate `escher-project` reads and writes project files, as `docs/design/project.md` specifies. The window opens the file, decodes the pictures, and finds the colouring or the arrangement.

## 6. State

The application state is one document, which holds everything that the image on the canvas or in an export depends on, apart from the size of the window:

| Part | Contents | Default |
| --- | --- | --- |
| Symmetry | The signature and its shape parameters (Section 6.5) | `*642`, with the default parameters |
| Tiles | The basic tiles with a colouring, or the polygons of a tiling, in an arrangement or in plain colours (Section 6.6) | The basic tiles with the default colouring of SCN-5 of `docs/design/scene.md`. For polygons, Section 6.3 |
| Slots | For each: a plain colour, an optional picture, and its placement | The default colours, no picture |
| Look | The border width and colour, the background, and the shading of the ball. The direction of the light is fixed | Border 2 thousandths of the shorter side of the picture area, in black, with the other defaults of `escher render` |
| View | `View` and the hyperbolic model | The home view, in the Poincare disk |
| Page | The shape of the picture area, and the size and samples of the export | The shape of the canvas (Section 9) |

The GUI passes each picture as a `Paint::Placed` with the plain colour of its slot as the `backing` (Section 5.20 of `docs/design/render.md`).

Each frame works on its own copy of the parts that it needs, together with the pixel size of the picture area. The copy is cheap, because the domain and the pictures are shared. Each search and each export also works on its own copy. The interface state, such as a running drag, the size of the window, the selected slot, and the edited tile, is not part of the document.

GUI-9. The GUI MUST give the border width relative to the shorter side of the picture area and convert it to pixels for each render, because a width fixed in pixels would look thinner in a large export than on the canvas.

### 6.1. What Each Change Rebuilds

| Change | Rebuilt |
| --- | --- |
| View, model, window size, shape of the page, look, plain colour, picture, placement | The fill and the renderer |
| Tiles | The colouring or the arrangement, by a search where it needs one, then the fill and the renderer |
| Shape parameter | The domain and its `PictureMap` (Section 8.1), then the fill and the renderer. The colouring stays (Section 6.5) |
| Symmetry | Everything |

### 6.2. Change of Symmetry

On a change of symmetry:

1. The view returns to the home view, because the present centre shows nothing meaningful in another tiling, and the renderer can refuse it in another geometry. Undo and redo restore another view (GUI-19). The look stays, and the hyperbolic model stays for the next hyperbolic symmetry.
2. The shape parameters and the colouring take their defaults. Polygons stay chosen when the new symmetry has a tiling that stands for their marks (`stands_for`, Section 6.3 of `docs/design/scene.md`), and take their default fill (Section 6.3 of this document). Otherwise, the choice returns to the basic tiles. A thumbnail sets the choice instead.
3. Each new slot takes the colour, picture, and placement of the slot with the same letter. A slot without a predecessor starts with its default colour and no picture, or takes over the greyed slot with its letter (step 4), with its colour.
4. A picture without a place stays in the slot list, greyed, with the reason. The greying is display only. It happens to slots beyond the new number, and to every picture on a domain without a mask polygon (Section 5.22 of `docs/design/render.md`), on the basic tiles of a shape whose mask map cannot be computed (Section 8.1), or on polygons in plain colours, whether the artist chose these (Section 6.6) or no arrangement is known (Sections 6.3 and 8.2). It returns when a later choice or the result of the search has a place for it.

A change of tiles within one symmetry follows steps 3 and 4 and keeps the view. A picture that finishes decoding after such a change goes to the slot letter that it was opened for, greyed when that slot is gone.

GUI-10. A change of symmetry or tiles MUST NOT discard a picture or its placement, because the artist tries many symmetries with one picture and would otherwise have to open and place it again. Only removing or replacing a picture, undoing its opening, or another project (Section 6.7) takes it out of the slot list.

### 6.3. Default Fill of Polygons

The window offers the polygons of each tiling that `PolygonTiling::all` lists. Where `takes_pictures` is true, their default is the arrangement of `default_arrangement` (SCN-13 of `docs/design/scene.md`). Otherwise, it is one plain colour for each kind, and no search runs. The polygons also have these plain colours when the search finds no arrangement.

GUI-36. At a scale of 100 percent, a picture MUST be just large enough to cover its polygon with the margin of a mask, whatever other polygons the tiling has. The one scale of `DEC-144` follows the largest polygons, so a small polygon would otherwise show only the middle of its picture.

Every placement in the document counts from this size. The default placement, to which "Reset" in the source panel returns, is therefore 100 percent with no offset and no turn on every polygon.

For the renderer, the window multiplies the offset and the scale by the fit that `WholeFaceFill::picture_fit` gives (Section 5.39 of `docs/design/render.md`). It divides the outline and the derivative of Sections 7.2 and 7.3 by the fit. For basic tiles, the fit is 1. Two limits follow:

- Kinds with the same number of sides share one fit, so the smaller of them shows less of its picture.
- The least scale of the renderer, 5 percent, applies after the fit, so on a small polygon the artist cannot go down to 5 percent.

### 6.4. Undo and Redo

The window keeps a copy of the artwork and the view from before each step, which shares the domain, the polygons, and the pictures. Undo puts back the copy from before the last step, and redo returns to the state that the undo left. A new step discards the steps that could be redone. The history begins with the first symmetry after the start, so neither this symmetry nor an earlier change can be undone.

GUI-19. Undo and redo MUST restore the whole artwork and nothing else, except that the view returns with the symmetry. Movements of the view would otherwise bury the changes of the artwork, but a change of symmetry resets the view. The view therefore stays when both states have the same signature, and otherwise it is the one from the moment when the artist left the restored state.

The selected slot and the edited tile stay as they are, unless the restored state has another symmetry, other tiles, or no such slot. The rules of Sections 7 and 7.2 then apply as for any such change. Another shape ends only the editing.

After undo and redo, the fields show the restored artwork, and the messages about refused entries and pictures disappear, because no copy holds them. The signature field keeps the entered text while its request runs. The path field shows no part of the artwork, so it always keeps its text.

GUI-20. An action MUST make exactly one step when the artwork after it differs from the artwork before it, and no step otherwise, because each press of undo should take back one visible decision.

A typed value, a chosen colour, a removed picture, or other tiles are an action each. These actions last for some time:

| Action | From | To |
| --- | --- | --- |
| Drag of a picture, on the canvas or in the source panel | The press | The release, the end of the editing (Section 7.2), or `Escape`, which restores the placement |
| Change by a slider | Its first change | The release of the slider or its key, the loss of its focus, its disappearance, for example with its panel, or the next action |
| Run of wheel steps or arrow keys on one picture | The first of them | The next press on the canvas or the source panel, movement of the view, entry, or choice, or `Escape` |

Scaling, turning, and moving a picture are runs of their own. A picture or a symmetry that arrives and changes the artwork also ends the running action. If a drag or a slider change then goes on, the rest is a new action, and `Escape` takes a drag back only to the arrival.

Undo and redo first end a run. During a drag, also one of the view, they do nothing, because the change is not complete. During a slider change, their keys do nothing either, but a click on Undo ends the change first.

GUI-21. A result that arrives late MUST NOT bring back what was undone, because the artist does not control when it arrives.

An opened picture and a chosen symmetry make their step when they apply, because the artist can edit the artwork until then. A refused one therefore makes no step, and the steps that could be redone stay. For polygons, the choice is the step, and the result of the search is none. A restored state takes the result that the window knows (Section 8.2), and otherwise waits for the search.

GUI-24. While opened pictures or a chosen symmetry have not applied yet, undo MUST withdraw the latest of these requests and leave the artwork as it is, because the request would otherwise change the artwork right after the undo. Redo leaves the requests running, but withdraws an opening whose slot the restored state does not have.

GUI-22. The window MUST keep a removed or replaced picture as long as a step holds it, because undo has to work after the file has changed or gone. Section 14 covers the memory for this.

GUI-23. While the text in the focused field is not applied, the keys of undo and redo MUST act on that text and never on the artwork, not even a key that the field does not use, because the artist expects them to correct the typing. Once the text is applied, they act on the artwork.

The applied text is the last one that the window put there or accepted on Enter. An entered signature or path counts as applied while its request runs, so that undo can withdraw it. When the request is refused, or a path is withdrawn, the text in the field is no longer applied.

A field keeps the focus after Enter, so that the artist can try several values in it. When the focused field disappears or is disabled, the canvas takes the focus, so that the keys still work. The same holds for a slider, the box "Shaded ball", the Model list and the lists of the ring, the button "Shape", the buttons that start, answer, or cancel an export, and those of the project panel. The buttons that open a panel, and the link "Close" in it, always give the canvas the focus.

### 6.5. Shape

The shape is the set of values of the parameters that `parameters` of `escher-domain` lists for the signature (Section 6.6 of `docs/design/domain.md`). The shape panel has one row for each, in that order, with a slider and a number field. It takes the ranges and defaults from there and adds no limit. A signature has at most five parameters.

| Parameter | Name in the panel | Slider |
| --- | --- | --- |
| `aspect` | Proportions | Logarithmic, so that the default 1 is in the middle |
| `skew` | Slant | Linear |
| `cornerpair<k>.length` | Side k | Linear |
| `slice<i>.length` | Width i | Linear |

A name has no number when the panel has only one of its kind. Each row also shows the name of the parameter in small grey text, for users of the option `--set` of `escher render`. "Width" rests on the meaning that `UNV-27` leaves unverified.

Every value is rounded to three decimals, so the field shows all of it and `--set` can repeat the shape. A typed value outside the range moves to the nearest limit. The fields read a text and refuse it as those of Section 7.3 do. The link "Reset" returns all parameters to their defaults in one action.

A change of shape is not a change of symmetry. It keeps the view, the look, the tiles, the colouring, and the slots. The colouring needs no new search, because the numbering of the sides does not depend on the shape (DOM-37 of `docs/design/domain.md`). The placement of a picture keeps its numbers, which count from the fit of the picture to the mask polygon, so the tile can show another part of the picture. The editing ends, because a `Tile` is a point in the tiling of one domain and cannot be found again in another.

Each change builds the domain at once on the UI thread (GUI-12). The window then checks again whether the domain takes pictures. If it takes none, the pictures are greyed, as in step 4 of Section 6.2.

GUI-25. A shape that cannot be built MUST leave the last one in the document, because some values within the ranges fail for polygons with many corners or high orders, and the artist would otherwise lose the last good shape. When the slider change ends, in whatever way, the slider returns to the shape of the document. A refused text stays in its field until the next accepted value, reset, undo, or redo, or until a symmetry applies.

GUI-26. A click and a change of a placement, on the canvas or in the source panel, MUST NOT use the frame of an earlier shape, because they would find another tile or another part of the picture there. Such frames still appear, so the canvas keeps moving when drawing is slower than the slider. Until the frame of the present shape appears, a click does nothing, as after a change of tiles (Section 7.2). The placement fields stay in place meanwhile, so that the focus does not jump, and typed values apply at once, because they need no frame.

The shape is part of the artwork, so two shapes of one signature differ for undo, although the view stays (GUI-19). A new signature starts with its default shape. So does the present signature when the artist enters it again, which is one step if the shape was another one. A thumbnail of the present symmetry keeps the shape.

### 6.6. Choice of Tiles

The tiles panel shows small previews to choose from, because an artist chooses by looking and an id says nothing about the picture. The panel has two parts:

1. The list "Tiling", with "Basic tiles" and the tilings by polygons, each with its name, such as "Heptagons {7,3}", or "Heptagons and triangles" for several kinds. It is shown where polygons are available.
2. For the basic tiles, the numbers of colours and the colourings with the selected number. For several kinds of polygon, the choice "Fill with". For all polygons, the numbers of pictures and the arrangements with the selected number.

The numbers of colours go from 1 to 12, and those of pictures are the ones up to 12 that can occur, which `picture_counts` gives without a search (Section 6.3 of `docs/design/scene.md`). The limit of 12 is `MOST_DEFAULT_COLOURS` of `escher-scene`, the number of default colours (SCN-2 of that document). The searches allow more (Section 6.1 of that document and Section 7.12 of `docs/design/group.md`), and `escher render` draws more colours or pictures when the user gives them with `--colours`. Once the search of a number is complete, the number says how many colourings or arrangements it has, or is disabled when it has none.

The selected number is no part of the artwork. It is that of the present tiles when the panel opens and after each change of the tiles or the symmetry, also by undo, redo, or the result of a search for the canvas, so the panel shows what the canvas does. Hiding the side panels counts as closing the panel. Polygons in plain colours have no number, so the panel selects the lowest one that is not disabled. Each preview shows its id in small grey text, for users of `escher render`.

The colourings are those of `COLOURING_SET` and the one with a single colour. Every colouring takes pictures when the domain does.

"Fill with" offers two ways to fill a tiling with several kinds of polygon:

- "Plain colours": one colour for each kind, with one slot for each. This way takes no pictures, because the Wythoff fill takes none (Section 5.27 of `docs/design/render.md`).
- "Pictures": an arrangement, with one slot for each picture. One kind can need several pictures, and the least number follows from the tiling (Section 6.1 of `docs/design/scene.md`). For example, the hexagons and triangles of `*632` need at least 1 and 2, but all three kinds of `*732` together need 41, so only the plain colours remain there.

"Pictures" takes the arrangement that the polygons had before the plain colours, which the tiles keep, or else the default one. It is disabled, with the reason below it, when there is neither (Section 6.3). A click on a preview takes the arrangement shown, also from plain colours and while "Pictures" is disabled. The note says so once the panel has found an arrangement after the search for the default stopped or failed.

GUI-27. The preview of an arrangement MUST show a figure without symmetry, a letter F, in each polygon, because arrangements can differ only in how they turn and mirror a picture, which plain colours do not show. These previews are larger than those of colourings, so that the figure stays readable, and the word "mirrored" marks an arrangement with a mirrored neighbour. The preview of a colouring shows plain colours. All previews use the default colours, the home view, and the present shape and hyperbolic model, so a change of a slot or the view draws none again.

While the pointer is over a preview, a larger one appears beside the panel, over the canvas, because with many colours in the hyperbolic plane, neighbouring previews can differ only near the rim. It takes no pointer events, so it never comes between the pointer and the window. Where even the larger previews look alike, such as those of `8a` and `8b` of `*22222`, the artist tells the colourings apart by their ids and on the canvas.

GUI-28. A preview MUST appear only for a colouring or an arrangement that a search has found, and the choice MUST use that result. The choice then applies at once, and only the default arrangement of a tiling still makes the canvas wait (Section 8.2).

GUI-29. Within one symmetry, a slot beyond the present number MUST keep its plain colour as well as its picture, and both return with the slot, because the artist goes back and forth between numbers while choosing. This replaces the default colour of step 3 of Section 6.2 for a change of tiles, but not for a change of symmetry. A slot without a picture stays hidden meanwhile.

The colouring, the arrangement, or the choice of plain colours is part of the tiles, so each choice is one step (GUI-20), and a step holds the result of the search. The choice keeps the view and the shape. A tiling chosen in the first part takes its default colouring or fill, as does a new symmetry (Section 6.2). The present tiling, chosen again there or by its thumbnail, keeps the choice, but the present signature, entered again, returns to the default as its shape does (Section 6.5).

### 6.7. Projects

A project is the document in a file (`docs/design/project.md`). "New" returns to the state at the start of the application, without a name. "Open" replaces the document by that of a file. "Save" writes the document to the file of the project, and works as "Save as" while there is none. "Save as" writes it to a chosen file, which becomes the file of the project once the save is complete.

GUI-31. The window MUST treat a project as unsaved when its contents, as a file would hold them, differ from those last saved, opened, or started, without counting the centre, turn, and zoom of the view. Each movement of the view would otherwise ask the artist to save. A default arrangement counts as the same before and after its search, because the result is no action of the artist.

The window compares with a copy of the saved document, so undo back to the saved state clears the mark, and undo past it sets the mark again. A change of the hyperbolic model or the page also sets the mark, although undo does not take it back.

GUI-32. Before New, Open, or the closing of the window discards an unsaved project, the window MUST ask "Save", "Discard", or "Cancel", because the work cannot be recovered. For New and Open, it asks when the new document is ready, so a file that cannot be opened causes no question.

For this question, though not for the `*` in the title, a picture still being read and a symmetry still being built also count as unsaved work, except the first symmetry after the start. When nothing is unsaved any more, for example after an undo or when a picture cannot be read, the question goes away, and so does the action that asked it. Only a recovery (Section 6.8.3) goes on.

The window does one thing with project files at a time. It is always in exactly one of these stages:

- idle
- choosing a project, in the dialog of Open
- opening a project, or building the new one for New
- choosing a file, in the dialog of a save
- saving, also while it asks whether to close without waiting
- asking about unsaved work (GUI-32)
- asking to replace a file (GUI-18)
- asking about a recovery copy (Section 6.8.3)

The actions are New, Open, the closing of the window, "Save", and "Save as". The last two are the saves. These rules hold for them:

- A save takes the document at the click, and with it the typed path where Section 7.1 allows it. A "Save" without a typed path goes to the file that the project has when the save starts, or opens the file dialog when there is none.
- While a save runs, at most one more waits, with the newest document. A newer "Save" without a typed path keeps the target of the waiting save, and any other newer save replaces the waiting one.
- A "Save" that waits behind a "Save as" means the new file, so it never writes the old file of the project when the "Save as" does not complete.
- At most one New, Open, or closing waits for the saves, and the newest wins. A second closing asks "Close without saving" or "Wait". "Close without saving" cancels the save and hides the window at once, and Section 8 limits the wait for the thread. The file at the path stays whole.
- In any stage other than saving, a new action replaces the present one. A save keeps the New, Open, or closing that waits behind a question or behind the dialog of a save, so during the question of GUI-32 it is the answer "Save".
- While a file dialog is open, an action that would open another changes nothing, except that a save during the dialog of another save gives that save the newest document.
- An answer counts only in the stage that asked for it, and a late one changes nothing. For slightly over half a second after a question appears, changes, or goes away, its buttons and New, Open, "Save", and "Save as" in the panel are disabled, so that a click meant for something else does nothing. The window counts 11 ticks of 50 ms, and a stall counts as one tick at most, so a second click that waited during the stall does nothing either. The keys work at once. A picture dialog carries the number of its document, so its file never reaches another project.
- Closing the project panel, or opening another panel in its place, withdraws a question and drops what waits behind it, with two exceptions. For the question of a second closing, this counts as "Wait", and the closing still follows the save. When a recovery waits behind the question of GUI-32, the question about its copy returns, as after "Cancel". Hiding the side panels withdraws no question, and the toolbar then shows it.

What follows a save depends on its end:

| End | A save that waits | A New, Open, or closing that waits, once no save does |
| --- | --- | --- |
| Complete | Starts | Goes on, with the question of GUI-32 if work is unsaved |
| The file needs an agreement | A "Save" without a typed path gives the question of GUI-18 its document. Any other save starts without that question | Waits for the answer. After "Keep", it goes on as after a complete save |
| Failure, or no answer from the save dialog | Starts, except a "Save" behind a "Save as" to another file | The question of GUI-32 returns when the closing or a project that is ready waits and work is unsaved. When nothing is unsaved, a recovery that is ready goes on. Otherwise, the waiting action is dropped |
| "Cancel" | Is dropped | Is dropped |

- When a save failed or was skipped and nothing is unsaved, a closing does not go on. The window stays open with the reason, which the artist would otherwise never see.
- A project that was read before a save is read again after it, because the save can have changed its file.
- "Cancel" takes effect as for an export (Section 9), and comes too late once the sync is over. A cancelled save asks no question about replacing a file. An action clicked after "Cancel" waits as usual, and the cancelled end counts as a failure for it.

GUI-33. An opened project MUST replace the whole document at once, after the file is read, its pictures are decoded, its domain is built, and its search has ended. A project that is refused changes nothing (GUI-11). When its stored colouring or arrangement is not found, also an arrangement kept behind plain colours (Section 6.6), the project opens without a file. "Save" then works as "Save as", because a save to the same file would destroy the stored one (Section 5.2 of `docs/design/project.md`).

The artist can cancel an opening until the project is ready. A note then says so, as it does when a save or the closing of the window replaces the opening. Undo does not withdraw an opening, because the question of GUI-32 already protects the work. When a new or an opened project appears, it withdraws the openings of pictures and the symmetry that still run, so that nothing from the old project arrives in the new one.

GUI-34. New and Open MUST start a new undo history, because a step back into another project would need its name and its file too. Saving makes no step and keeps the history.

GUI-35. A save MUST follow the rules of an export for the file: the agreement of GUI-18, the temporary file of GUI-15, and steps 1 and 4 of Section 9. "Save" needs no new agreement while the file is the one that the window last opened or saved, with the same real path, length, and time of change, and on Unix also the same device and inode. Otherwise, another window or program has changed the file, and the question of GUI-18 comes first, unless the file is gone. "Save as" needs an agreement for every existing file, also for that of the project. Unlike an export, a save can start during a search, because the file can say that the default arrangement is chosen.

To save a picture, the window keeps the bytes of its file beside the pixels, from its opening until no slot, step, or saved copy holds it.

### 6.8. Recovery Copies

GUI-39. An automatic copy MUST go only to the recovery folder, because the file of the project changes only when the artist saves. An untitled project gets a copy too.

The copy is a whole project file in the format of `docs/design/project.md`, so one rename replaces it, the reader of project files checks it, and the artist can also open it by hand. Each copy writes all pictures again. Pictures in separate files would save that work, but would need a second format and a rule for deleting unused pictures.

#### 6.8.1. Folder

| Platform | Recovery folder |
| --- | --- |
| Linux | `escher/recovery` in `$XDG_STATE_HOME`, or in `~/.local/state` when the variable is unset, empty, or a relative path [XDG-BASEDIR] |
| macOS | `Escher/Recovery` in `~/Library/Application Support` [APPLE-FILES] |
| Windows | `Escher\Recovery` in `%LOCALAPPDATA%` [WIN-KNOWNFOLDER] |

When the path that the table needs, the home folder or `%LOCALAPPDATA%`, is unknown or not absolute, there is no folder, and the first copy that is due fails (GUI-43).

GUI-40. On Unix, the window MUST give the recovery folder mode 0700, also when it exists with another mode, and MUST create each file in it with mode 0600, because the photos in a copy can hold private data. On every system, it refuses a link or a file in place of the last folder, because a link could lead to a folder that others can read. On Windows, the window sets no permissions, and the folder and its files inherit those of `%LOCALAPPDATA%` (Section 13).

A window takes a number N, and creates the folder if it is missing, only when its first copy is due, unless "Recover" gave it a number before (Section 6.8.3). It then uses these files:

| File | Contents |
| --- | --- |
| `N.lock` | Nothing. The window holds an exclusive lock on it (`File::try_lock`) as long as it uses the number |
| `N.escher` | The recovery copy |
| `N.path` | The absolute path of the file of the project. It is missing for an untitled project, and for a path that is not valid text |
| `N.part` | The copy while it is written |

`N.lock` and `N.path` count only as regular files, so the window never opens a link or a pipe in their place.

GUI-41. A window MUST use the files of a number only while it holds the lock of that number, because it would otherwise take the copy of another open window for that of a crash. The system releases the lock when the file is closed [RUST-FILE], and so also when the program ends in a crash (Section 13). Lock files are never deleted, because two windows could then hold locks on different files of the same name.

A window takes the lowest number whose lock is free and which has no copy. It checks for a copy again once it holds the lock, because another window can have written one meanwhile. It passes over a number whose files it cannot use, so one bad number does not prevent a copy.

The start removes a leftover `N.part` when the lock is free, and without an `N.escher` also the `N.path` beside it. The window writes or removes `N.path` only while `N.escher` does not exist, and always before the first copy. When a copy is due while `N.escher` stands beside another path than that of the project, the window takes another number, writes the path and the new copy there, and only then removes the old copy. A copy therefore never stands beside the path of another project, even when a removal fails.

#### 6.8.2. Writing and Removing

In this section, work is unsaved in the sense of GUI-31. A movement of the view or a picture still being read therefore causes no copy.

- While work is unsaved, the first change that the last copy does not hold starts a wait of one minute. At its end, the window copies the document as it then is, also during a drag or a slide.
- The recovery thread writes the copy to `N.part`, syncs the file, and renames it to `N.escher`. Only the newest contents wait for the thread. On Unix, it also syncs the folder after a rename or a removal, so that a power failure does not undo it, and ignores a failure of this sync, because some file systems cannot sync a folder.
- When newer work is unsaved after a complete save, the window writes a new copy at once if a copy exists or is being written. Otherwise, a running wait goes on.
- The copy is removed when nothing is unsaved any more, for example after a save or an undo, and after "Discard", when the new document appears or the window closes.
- A removal also ends a running wait, and the next unsaved change starts a new one, also when a redo brings it back. It also cancels every write that waits or runs, so a late write never brings a removed copy back.
- A removal that fails is tried again after the next work of the thread, when the next wait starts, and at the closing.
- "Close without saving" (Section 6.7) keeps the copy, unless the save still completes within the wait for it and leaves nothing unsaved. Its question says that the changes since the last complete copy would be lost or, without one, those since the last complete save.

Only these cases, a change of the number (Sections 6.8.1 and 6.8.3), and the answer "Delete" remove a copy. A panic that ends the program leaves it in place.

GUI-42. Automatic copies MUST NOT be a stage of Section 6.7 or use the project thread, because they would then delay a save or an answer. Section 8 limits the wait for the recovery thread at the closing.

GUI-43. When a copy cannot be written or removed, the window MUST say so, with the reason, in the project panel or the toolbar, because the artist would otherwise rely on a copy that does not exist, or leave photos on the disk without knowing it. These messages have a line of their own below the other messages about the project, so neither hides the other:

| Message | Stays until |
| --- | --- |
| "Escher cannot keep a recovery copy: ..." | The newest copy succeeds, nothing is unsaved, or a whole project is recovered |
| "Escher cannot delete a recovery copy: ..." | The removal succeeds |
| "Escher cannot use the recovery copy 1.escher: ...", with the name of the copy | The window closes |

After a failed write, the last complete copy stays, and the window tries again after a further wait while work is unsaved. A folder that cannot be found, created, or used, a lock that fails with an error, and a document from which no project can be made are such failures too.

The third message names a copy that the search at the start could not check, for example because its lock file cannot be used. The window still offers the other copies. A copy whose lock another window holds causes no message.

When the search fails as a whole, for example because the folder cannot be listed, "Escher cannot look for recovery copies: ..." appears as any other message about the project.

#### 6.8.3. Recovery

At the start, the recovery thread looks for copies whose lock it can take, and releases each lock once the window no longer needs that copy. The project panel opens and asks about one copy at a time, the newest first. The question gives the file name of the project, or "an untitled project", and the age of the copy. With several copies, it also says which one it is, such as "(copy 2 of 3)". A copy with an unknown date, or one in the future, comes last and has no age. The canvas stays usable.

| Answer | Effect |
| --- | --- |
| "Recover" | Opens the copy. Once its project appears, the window asks about no other copy until the next start |
| "Delete" | Deletes the copy, then asks about the next one |
| "Not now" | Keeps the copy for the next start, then asks about the next one |

The question is a stage of Section 6.7 and follows its rules, with the buttons disabled again for each new copy. It appears only when the window is idle, so it waits for a running dialog, opening, or save. A new action during this question or during a recovery, or closing the panel at this question, counts as "Not now" for every copy that is left.

"Recover" is an opening (GUI-33), so work that the artist has already begun brings the question of GUI-32 first. These rules hold for the recovered project:

- It is unsaved until a save completes, whatever undo does. This is an exception to GUI-31, which counts an opened project as saved.
- It keeps the path in `N.path`. The window has not opened or saved that file itself, so "Save" asks the question of GUI-18 when the file exists (GUI-35). Without `N.path`, the project is untitled.
- The window goes on under the number of the copy, which now counts as its last copy. It then removes any copy under its earlier number and gives that number up.
- When the stored colouring or arrangement is not found, the project has no file (GUI-33). The window then writes a copy under a number of its own at once, and leaves the recovered copy as it is, so the next start asks about it again.

GUI-44. A copy that cannot be read MUST NOT stop the start and MUST stay until the artist deletes it, because another version of Escher may be able to read it. The window reads a copy only after "Recover". The question about this copy returns when that fails, with the reason, and when the artist cancels the recovery.

#### 6.8.4. Limits

These limits remain:

- A crash costs the work since the last copy, which is about a minute, or more while copies fail.
- The locks are advisory on Linux [FLOCK] and on macOS, where the standard library also uses `flock`, so they work only among windows of Escher. On a network folder, a lock may hold for one machine only, so a window on another machine could offer the copy of a window that is still open.
- A copy with its pictures stays in the folder without a time limit until the artist answers "Delete", or recovers it whole and then saves or discards the project. The note on hidden data in `README.md` says so and names the folder.
- A crash during a write leaves `N.part` with pictures until the next start.
- When the last copy cannot be removed before the program ends, or the removal outlasts the wait at the closing (Section 8), the next start asks a needless question.
- When a save gives the project another path and the program is killed between the first copy under the new number and the removal of the old one, the same work can stand under two numbers. The next start offers both.
- When a person or a cleaning tool deletes the lock file of an open window, a window that starts later offers the copy of the open one. When the artist answers "Delete" there, the open window keeps its work but does not notice that its copy is gone. Until a further change brings the next copy, a crash then costs the work since the last save.
- On Windows, or where the folder cannot be synced, a power failure can undo the last rename or removal. The folder then holds the previous copy, none, or one that was already removed.
- When something puts a folder in place of `N.part`, every later copy of that window under the same number fails with the message of GUI-43.
- The messages in the table of GUI-43 share one line in the toolbar, which cuts them when they are too long. The project panel shows them in full.

## 7. Window

The window has the canvas in the middle and these parts around it:

- Left panel: the signature field, the symmetry thumbnails, and a short list of pointer and key actions. Until the artist shows or hides this list, it is hidden while the window is low, to leave room for the thumbnails.
- Right panel: the slot list, and for the selected slot the controls that open and remove a picture, the source panel, and the colour editor. The panel scrolls when they do not fit. The look panel, the export panel (Section 9), the shape panel, the tiles panel, or the project panel takes its place while it is open, and opening one closes the others. Five rows of the shape panel then fit in the lowest window without scrolling.
- Title: the name of the project file, or "Untitled", with `*` before it while the project is unsaved.
- Toolbar above: Project, Undo, Redo, Home, Model, Tiles, Shape, Look, and Export.
- Status line below: the signature, the geometry, the number of colours, the zoom, and messages. For polygons, the tiling and, once it is known, the number of pictures replace the number of colours. Several kinds of polygon in plain colours show the number of colours after the tiling, except during a search.

The side panels have a fixed width. The window is at least 960 by 600 logical pixels.

The window sets its own icon, which X11 and Windows show. winit 0.30 ignores it on Wayland and macOS. On macOS, the icon comes from the application bundle. On Wayland, a desktop finds it through the desktop file whose name is the application id of the window, `escher-gui`, so the desktop file has to be installed there (Section 14.10 of `docs/design/tooling.md`).

At the start, the canvas shows the default symmetry in its default colours, and slot A is selected. Slot A is selected again when a new symmetry or new tiles have too few slots for the selected one, or when the artist removes the picture of a slot beyond the number of slots, so the right panel always has a slot to act on. Below the slot list, a hint names the next step, such as "Click a tile to choose it, then open a picture." while no slot has a picture.

### 7.1. Controls of the Core

| Control | Behaviour |
| --- | --- |
| Signature field | Takes any supported signature in orbifold notation, ignores spaces around it, and applies it on Enter. Once the symmetry applies, the field shows the canonical form, unless the artist has typed something else |
| Project | Opens the project panel, and shows the side panels when they are hidden. The panel has New, Open, Save, and Save as, a path field, because a file dialog can fail (Section 10), and the questions of Section 6.7. A name to save that has no extension gets `.escher` |
| Undo, Redo | Take back the last step, and restore it (Section 6.4). Each is disabled during a drag and when it has nothing to do. Undo also counts a running action that has changed something and a request that it can withdraw (GUI-24) |
| Home | Returns to the home view. Disabled while the view is the home view |
| Model | Poincare disk, half-plane, band, Klein disk, or ring (Section 7.5). Shown for a hyperbolic symmetry only |
| Shape | Opens the shape panel (Section 6.5), and shows the side panels when they are hidden. Shown only for a symmetry with shape parameters. The panel closes when the symmetry has none |
| Symmetry thumbnails | One tab each for the plane, the sphere, and the hyperbolic plane. A new symmetry opens its tab, and so does another project. A click applies the symmetry with the polygons or the basic tiles of the thumbnail. Within the present symmetry, it changes only the tiles |
| Tiles | Opens the tiles panel (Section 6.6), and shows the side panels when they are hidden |
| Slot list | One row for each slot, with its letter, swatch, and thumbnail, and the file name of its picture, the reason why the picture has no place, or "New picture not opened" after a refused file. The reason can be that a search still runs, that the polygons have plain colours, or "No place on this shape" (Section 8.1). For several kinds of polygon, the name of the kind stands beside the letter, with a number when two kinds have the same number of sides. A click selects the slot |
| Open picture | Opens a PNG or JPEG file for the selected slot through the file dialog. Disabled while a dialog is open, and when the slot has no place for a picture. During a search, the first slots count as places, one for each kind of polygon, because every arrangement has at least as many pictures |
| Path field | Opens the PNG or JPEG file at a typed path for the selected slot. It ignores spaces around the path and expands a leading `~/`, or `~\` on Windows, to the home directory. Disabled when the slot has no place for a picture, as for "Open picture" |
| Remove | Returns the slot to its plain colour and its placement to the default, clears the message of a refused picture, and discards an opening that still runs. Enabled when the slot has a picture or such a message. A replaced picture instead leaves its placement to the new one |
| Source panel | Sets the placement exactly, by drags and typed values, with a link that resets it (Section 7.3) |
| Colour editor | The twelve default colours, and behind the link "More", sliders for hue, saturation, and brightness and a field that takes the colours of SCN-1 of `docs/design/scene.md` and ignores spaces around them |
| Look | Opens the look panel, and shows the side panels when they are hidden. The panel sets the border width from 0, which draws no border, to 20 thousandths, the border colour, the background colour, and for a spherical symmetry the shading, on or off. Its colour editors work as the one above, but also offer neutral colours, in place of six of the default ones |
| Export | Opens the export panel (Section 9), and shows the side panels when they are hidden |

While the project panel is shown, Open, Save as, and a Save of a project without a file take the typed path out of the field. When there is none, or the panel is not shown, they open the file dialog.

When the action fails, the path returns to the field if the panel is shown, the field is still empty, and no other action has opened or saved that path in the meantime. After a failed opening, a Save does not take the returned path and opens the file dialog, until the artist edits the path or a Save as takes it.

Each tab has the tilings, which fill the polygons, and below them the signatures, which fill the basic tiles. The plane has all three regular tilings and all 17 groups, and the sphere has all five regular tilings. The other entries are a selection.

A thumbnail shows the default colouring of its signature or the default arrangement of its tiling, in the default colours. A mark shows the signatures that take no pictures.

### 7.2. Pointer and Keyboard

A click on the canvas selects the slot of the tile under the pointer, which is `Location::colour`, and makes that tile the edited tile. The tile is outlined with or without a picture, so the artist sees which tile an opened picture will fill. On a domain without a mask polygon, which takes no pictures, a click only selects the slot.

The editing ends with `Escape`, with a click in the picture area outside the tiling, and with the choice of another slot in the slot list, because the tile does not belong to that slot. It also ends with a change of symmetry, tiles, or shape, because the tile then no longer exists, and with the result of the search that the canvas waits for, because the tile can then belong to another slot.

| Action | Effect |
| --- | --- |
| Drag | Pans the view, or turns the ball |
| Drag with the middle button | Pans, also on the edited tile, as does a drag with Space held |
| Drag with the right button | Turns the view by the angle that the pointer sweeps about the middle of the picture area, or in the bent band and the star about the point where the arms meet (Section 7.5) |
| Wheel | Zooms at the pointer, by a factor of 1.1 for each step |
| Arrow keys | Pan by a tenth of the shorter side of the picture area |
| `+`, `-`, `[`, `]` | Zoom in and out at the middle, and turn the view by 5 degrees either way |
| `Home` | Home view |
| `Escape` | Ends a running drag and restores the view and the placement from before the press. Otherwise, it ends the editing of the tile |
| `Tab` | Hides or shows both side panels |
| Drag the edited tile, when its slot has a picture | Moves the picture, in every copy at once |
| Shift while dragging a picture | Moves it along one axis of the picture only |
| Ctrl and wheel | Scales the picture of the edited tile, by 1.05 for each step |
| Shift and wheel | Turns the picture of the edited tile, by 5 degrees for each step |
| Arrow keys, when the slot of the edited tile has a picture | Move the picture by a hundredth of its shorter side |
| `Ctrl+Z` | Undo |
| `Ctrl+Shift+Z`, `Ctrl+Y` | Redo |
| `Ctrl+N`, `Ctrl+O`, `Ctrl+S`, `Ctrl+Shift+S` | New, Open, Save, and Save as, for projects |
| `Ctrl+Shift+O` | Closes the panel that has taken the place of the slot list, which would hide the messages about the picture, and opens a picture |
| `Ctrl+E` | Opens the export panel |

On macOS, Slint reports the Command key as Ctrl, so Command replaces Ctrl in every row, and the list of actions in the window names `Cmd`. macOS also reports Shift and wheel as a sideways scroll (Section 13). On macOS only, the window therefore takes a purely sideways scroll with Shift and without Command as a turn of the wheel.

The wheel scales and turns a picture about the middle of the part that the tile takes from it, which is the mean of the corners of its polygon. The visible part then stays in place, while about the centre of the picture, which can lie far outside the tile, it would move away.

The keys act while the canvas has the focus, which a press on it or on the source panel gives. The keys of projects, `Ctrl+Shift+O`, and `Ctrl+E` belong to the whole window, and so do the keys of undo and redo, except while the focused field holds text that is not applied (GUI-23). A press becomes a drag after 4 logical pixels of movement. Until then it is a click. A second button pressed during a drag starts no other drag. The release of any button ends the drag, because Slint may not report the release of the others after it.

The GUI moves the view through `dragged`, `zoomed`, and `turned` of `Renderer` (Section 5.38 of `docs/design/render.md`), and keeps the last view when one of them returns `None`. A pan starts from the view and the pointer position at the start of the gesture. A turn, the wheel, and the keys start from the view in the document, so that quick steps add up before the next frame appears. The home action also undoes the turn that a drag along a loop can leave.

The frame on screen keeps its renderer, which serves these methods, `shows`, `locate`, and `picture_outline`. The window converts each pointer position to the pixels of that frame, which can have half the size of the picture area (Section 8.1), so the result matches what the artist sees. After a change of symmetry, neither the pointer nor the keys move the view until the first frame of the new tiling is on screen. After a change of tiles, or the result of the search for them, they still move the view, but a click does nothing until the next frame.

When the view, the model, or the size of the picture area changes during a drag, such as by the wheel, the gesture starts again at the present pointer position and from the new view. A picture drag starts again from the present placement in the same way, and takes a new derivative when the frame of the new view arrives. So does a picture drag that starts while the canvas still shows an older view.

A change of the model or the size of the picture area can leave the view beyond the pan limit. The render thread then draws the view that `Renderer::within_pan_limit` returns, and the document takes that view when the frame arrives, unless its own view or shape has changed since the request.

During a picture drag, the GUI converts the pointer movement to a change of the `offset` with the derivative of `Location::picture` (Section 5.39 of `docs/design/render.md`) at the start of the drag. It takes that derivative by differences over at most half a pixel inside the tile. The drag can then leave the tile and continue without a jump. The picture follows the pointer exactly in the plane, and to first order elsewhere. When the tile is too small for the differences, the drag pans.

The arrow keys and the turn of a picture act as seen on the edited tile, also when it is mirrored or turned. They take the same derivative at the pixel of the tile nearest to the mean of its visible pixels, and at the clicked pixel until the outline is known. An arrow key moves the picture along the derivative of its screen direction, and a turn takes the sign of the determinant. When no pixel of the tile is visible, they follow the axes of the mask, as if the tile were neither mirrored nor turned.

### 7.3. Source Panel

The source panel appears when the selected slot shows a picture. It edits the same placement as the canvas, for exact work. It shows the whole picture at a fixed position, with the outline of the part that the tile shows over it. The outline is that of `Renderer::picture_outline` (Section 5.39 of `docs/design/render.md`) under the inverse of the picture placement, divided by the fit of GUI-36. A drag inside the outline moves it, a drag on a corner scales it about its centre, and a drag outside it turns it about its centre.

The panel applies the inverse of these movements to the picture placement. The numeric fields show the placement itself, with the offset and the scale in percent and the angle in degrees. Every control that changes a placement takes the nearest accepted one from `PicturePlacement::nearest` (Section 5.20 of `docs/design/render.md`), so a drag stops at a limit and a typed value moves to it. The fields accept a decimal comma. A text that is not a number leaves the placement as it was and shows a message below the fields. Enter on the shown text changes nothing, because that text is rounded.

### 7.4. Errors and Waiting

| Situation | What the artist sees |
| --- | --- |
| The signature does not parse | A message under the field with the reason, and the wrong characters selected in the field. The message starts with the position of the first of them, unless the whole text is wrong |
| The signature is valid, but its tiling cannot be built | A message under the field that names the signature, and says that Escher cannot draw it yet or gives the reason |
| A shape cannot be built, or a typed value of it is not a number | The last shape, and a message with the reason in the shape panel, until the artist sets a shape that can be built, even the present one, or uses undo or redo, or the symmetry changes |
| The search for the default colouring stops at its limit | The tiles in one colour and the reason in the status line, until the artist chooses polygons or a colouring, even the present one |
| The view reaches a pan limit | "The view cannot move further." in the status line, with a link to the home view, until the view next changes or the artist chooses Home |
| A frame cannot be drawn | A message in the status line with the reason, until a frame succeeds |
| The ring does not close | The reason of GUI-45, or the hint of GUI-46 |
| The picture cannot be read, is not a PNG or JPEG file, is of a kind that Escher does not support, or is over a limit | A message below the path field with the file name and the reason, shown while the slot of the picture is selected, until the artist opens or removes a picture there, or uses undo or redo. A slot without a picture also loses the message when a change of symmetry removes the slot |
| A file dialog returns nothing to the action that opened it | A note that nothing was chosen, and that a path can be typed if no dialog appeared. It appears below the path field of the right panel, below the button that opened the dialog in the export panel, or, for a project, in the project panel or the toolbar |
| A file dialog returns a file after its action was replaced (Section 6.7) | A note that the file was not used, in the same place |
| An action on a project is refused because a file dialog is open (Section 6.7) | A note in the project panel or the toolbar that asks the artist to answer the open dialog or to type a path |
| The symmetry or the polygons take no pictures, or the artist chose plain colours for the polygons | A note below the slot list |
| The mask map of a shape cannot be computed (Section 8.1) | "Escher cannot place pictures on this shape. Change the shape or the symmetry to see them again." below the slot list |
| The chosen tiles wait for a search | The canvas of Section 8.2, and "Finding the arrangement" in the status line. The controls stay active, but no export can start (GUI-14), as a note in the export panel explains |
| Such a search fails, finds nothing, or stops at its limit | The polygons in one plain colour for each kind, with the pictures greyed. The status line gives the reason, and so does the tiles panel for several kinds. After a stopped search, it says that an arrangement may exist. This lasts until the artist chooses an arrangement or other tiles |
| A search for the tiles panel runs, stops at its limit, or fails | "Searching" at the number, "too many" there after a stopped search, and "failed" after a failed one. After a stopped or failed search, a selected number has no previews, but a note with the reason. The canvas does not change |
| A preview of the tiles panel cannot be drawn | "Not drawn" in its place. The colouring or the arrangement can still be chosen |
| The size of an export is not accepted | A message in the export panel with the reason. The export cannot start, and a refused width or height does not change the picture area |
| An export starts with a blank path | A message in the export panel that asks for the path |
| An export fails | A message with the file name and the reason, where Section 9 puts the messages of an export |
| A project cannot be read or written | A message with the file name and the reason in the project panel, or in the toolbar while the panel is closed or hidden. For a file of a newer version, it says that a newer Escher is needed |
| A project opens without its colouring or arrangement | The default one, or the plain colours when only the arrangement kept behind them is missing, and a message in the status line, until the tiles next change. The title is "Untitled", and a note in the project panel or the toolbar says that the file, or the recovery copy, stays as it was and that Save asks for a new one (GUI-33) |
| New, Open, or the closing of the window would discard an unsaved project | The question of GUI-32 in the project panel, which opens for it and shows hidden side panels. The window stays open until the answer |
| The question of GUI-32 goes away without an answer, except for a recovery | A note in the project panel or the toolbar with the reason, which asks the artist to click again |
| The artist closes the window again while it waits for a save | The question "Close without saving" or "Wait" (Section 6.7) in the project panel, which opens as for GUI-32 |
| A save is dropped, skipped, or cancelled, or "Keep" leaves work unsaved | A message in the project panel or the toolbar that says so |
| A recovery copy cannot be written, removed, or used, or the search for copies at the start fails | The message of GUI-43 |
| The start finds a recovery copy, or "Recover" fails | The question of Section 6.8.3 |

The pan limit message appears when `dragged` returns `None` and `shows` is `true` for both positions, so a pointer that leaves the disk or the ball during a drag causes no message. The status line shows one message at a time: the pan limit first, then a failed frame, then the reason or the hint of a ring that does not close (Section 7.5), then a project without its colouring or arrangement, then the message on the colouring of the basic tiles or on the arrangement of the polygons. A change of symmetry or tiles clears the first four, except the hint of GUI-46.

GUI-11. The GUI MUST leave the document as it was after an error, because the artist would otherwise lose work to a typing mistake. Messages appear beside the control, in the toolbar, or in the status line, and no error opens a dialog that blocks the window.

### 7.5. Ring, Bent Band, and Star

Everything about the bent band and the star in this section, with GUI-47 and GUI-48, is planned for the milestone `H5` of Section 3.2 of `docs/design/roadmap.md`. The Model list then gains "Bent band" and "Star" beside "Ring". While one of the three is chosen, its controls stand in a second row below the toolbar:

| Model | Control | Values |
| --- | --- | --- |
| Ring | Repeats around the ring | A list with "Automatic", which names the number in use while it is chosen, such as "Automatic (4)", and 1 to 24. A stored number above 24 is shown too |
| Ring | Layout of the ring | A list with "Automatic" and "Layout n" for each side n of the domain, counted from 1, whose line closes in the present colours and pictures. It is left out when fewer than two close |
| Bent band | Angle | A slider and a number field |
| Star | Arms | A list |
| Bent band, star | Ends of the arms | A list with "Off the edge" and "Rounded". Both models share the value |
| Bent band, star | Arm length | A slider with whole steps and a number field, only while the ends are rounded. Both models share the value |

Section 5.42 of `docs/design/render.md` gives the ranges and the defaults of the angle, the arms, the ends, and the arm length. These values belong to the hyperbolic model, so a change of one marks the project as unsaved and makes no undo step, as a change of the model does. They stay for the next time the artist chooses the model, but the project stores only those of the present model. A new or opened project resets the others.

GUI-45. While another model is chosen and no side of the present tiling closes in the present colours, the window MUST name the entry "Ring (not possible)", MUST keep the present model when the artist chooses it, and MUST then show the reason in the status line, because the artist would otherwise get an error in place of a picture. The render thread checks the sides after each change of the symmetry, the tiles, or the shape. Until its answer arrives, the entry is "Ring", and a ring that then does not close gets the hint of GUI-46. For `RingNotClosed`, the reason suggests another colouring or arrangement (`DEC-147`). For `RingTooLong`, it does not, because none can help (RND-98 of `docs/design/render.md`).

GUI-46. When a change of the symmetry, the tiles, or the shape leaves a chosen ring without a line that closes, the window MUST keep the change, the model, and the last picture, and MUST show a hint until a picture of the present state appears, because the artist may be on the way to a colouring or a shape that closes, and a model must not block a change of the artwork. The hint is the reason of GUI-45, and for `RingTooLong` it also suggests another model. The controls stay usable, so the artist can choose another model or colouring at once.

The hint stands in the status line and in a banner at the top edge of the canvas, and the last picture is pale while it shows. An opened project whose ring does not close has no last picture, so its canvas is empty under the banner.

When only the chosen line no longer closes, "Layout" returns to "Automatic". The line of an opened project stays stored until the project has an unsaved change, because opening alone must not make it unsaved.

GUI-49. The window MUST refuse an export of the tiling while the chosen ring does not close, because there is no picture of the present state to write. The export panel then shows the hint of GUI-46 and disables "Export image". An export of the masks stays possible, because they do not depend on the model.

A drag gives no new view while the pointer is in the hole or outside the ring. The ring then stays as it is, without a message. A drag that crosses the hole does not turn the ring by the crossing. It starts again where the pointer reaches the ring, as does a drag that began off the ring. After the pointer leaves the ring outwards and returns, the ring turns by the angle from the start of the drag.

When the artist chooses "Bent band" or "Star", or another number of arms, the view becomes the start view of `View::start` (Section 5.42 of `docs/design/render.md`). In these two models, "Home" returns to that view, and a view that is the start view stays so when the shape of the tiles changes. A change of the ends or of the arm length keeps the view.

GUI-48. When a change of the ends or of the arm length puts the view beyond the pan limit, the window MUST show the view that `Renderer::within_pan_limit` returns for the view from before the first such change, and MUST keep that earlier view until the artist moves the view or it changes for another reason, because the artist would otherwise lose the place by trying a longer arm. The pattern then slides back by at most 1 for each step of the slider, and returns to its place when the arms get shorter again. While the pattern is moved back, the status line says "Longer arms leave less room, so the pattern moved back." The project stores the view that is shown.

The actions of Section 7.2 that move the view act as follows:

| Action | Ring | Bent band and star |
| --- | --- | --- |
| Drag | Turns the ring | Slides the tiling through the shape |
| Drag with the right button, `[`, `]` | Turns the ring | Turns the tiling about the point where the arms meet, which `Renderer::turn_centre` returns, and the shape stays |
| Wheel, `+`, `-` | Zooms at the middle | Zooms at the pointer or the middle, together with the shape |
| Arrow keys | Left and right turn the ring by 5 degrees. Up and down do nothing | Slide the tiling |

For the bent band and the star, the half-size fast pass of Section 8.1 is not enough by itself, because the inverse of the map takes most of the time of a sample.

GUI-47. In these two models, the render thread MUST draw every fast pass at half the width and height from a `StarGrid` (Section 5.42 of `docs/design/render.md`), and MUST keep the grid until the model, one of its values, the size of the picture area, or the zoom changes, because the canvas would otherwise lag behind the pointer during a drag. A zoom step or a change of one of these values builds a new grid, so it is slower than a drag. While a slider moves, the canvas shows the last finished frame, and each new grid is for the newest value only (Section 8.1). The full pass uses no grid, because one for its 16 samples in each pixel would take too much memory.

The previews of the tiles panel show the Poincare disk while one of the three models is chosen, because a colouring that does not close has no ring, and the previews stay comparable.

The state tests of Section 11 cover each rule of this section, and the window tests cover the new controls.

## 8. Threads

The application has these threads:

| Thread | Work |
| --- | --- |
| UI thread | The Slint event loop, and the only writer of the document |
| Render thread | Builds the domains of new symmetries, searches the default colouring, takes render requests, draws the thumbnails and the previews of the tiles panel, and renders the rows on its own rayon pool with one thread fewer than the machine has, and at least one |
| Search thread | The searches for the arrangements of the canvas and for the tiles panel |
| File thread | Reads and decodes the pictures, in the order in which they were opened, and shrinks a copy of each for the panels. A newer opening for the same slot replaces one that the thread has not taken yet |
| Dialog thread | The file dialogs, one at a time |
| Export thread | One export at a time, from the check of the path to the finished file. It renders on a second pool with half the threads of the machine, and at least one |
| Project thread | One opening, New, or save at a time. An opening includes the pictures, the domain, and the search, so the document gets a complete result. A panic in an opening or a save counts as its failure, and the thread goes on, because the artist must still be able to save |
| Recovery thread | Looks for recovery copies at the start, then writes and removes the copy of this window and deletes those that the artist refuses (Section 6.8) |

The search for the default colouring is short, so it needs no thread of its own. Domains are not built on the search thread, because a new symmetry would otherwise wait behind a search. File dialogs and exports have threads of their own, so that neither an open dialog nor a long export blocks a typed path. The libraries start no threads, so the pools belong to `escher-gui` (RND-2).

A closing first waits for a save that the artist still wants, without a time limit (Section 6.7). Then the window hides, and the program cancels a running export and waits at most one second in all: for a save given up by "Close without saving", then for the recovery thread, and last for the export. In this time, the threads can complete or remove their files, and a stalled disk cannot keep the hidden program running for longer.

GUI-12. The UI thread MUST NOT render, build a domain, search, or read or write a file, because each of these can take longer than a frame and would freeze the window. The one exception is a new shape: building its domain and checking whether it has a mask polygon need no search and take well under a frame. The mask map is left to the render thread (Section 8.1).

### 8.1. Preview

1. Each change of the document, the window, or the edited tile makes one render request. At most one request waits, and a newer one replaces it.
2. The render thread takes the request and finishes its fast pass, also when a newer request arrives. The canvas therefore keeps moving during a long drag.
3. When 140 milliseconds pass after the fast pass without a new request, it starts the full pass. It first builds a signature that arrives during this pause.
4. A new request or a new signature stops the full pass. The render thread checks for both before each row. When no new request follows the signature, for example because Escher cannot draw it, the full pass starts again after another pause.
5. Thumbnails and the previews of the tiles panel wait until the full pass is complete, so they neither delay nor stop it.

When the last fast pass took longer than 33 milliseconds, the next one renders at half the width and height, and Slint enlarges it. It never goes below half. The render thread returns to the full size when the time of the last pass predicts less than 25 milliseconds for it.

The fast pass draws a nonzero border at least 1.1 pixels wide, because one sample for each pixel can miss a border of one pixel entirely (Section 5.4 of `docs/design/render.md`).

The render thread also computes the coverage of the edited tile with `Renderer::tile_rows`. The outline of the tile runs where the coverage changes between neighbouring pixels. The time of this step depends on whether the last frame before the request already shows its view, model, and size of the picture area:

- When it does, the step follows the fast pass. After a click that changes only the edited tile, the canvas needs no new frame, so the step comes at once and the outline answers the click.
- Otherwise, it comes after the pause, before the full pass, because it would delay the frames of a moving view.

While the view moves, the outline is hidden. While a picture moves, the outline stays and is not computed again, because the tile does not move. A new request or signature stops this step as it stops the full pass. Nothing stops the fast pass. A stopped step runs again before the next full pass at the latest.

Each symmetry holds one `PictureMap` for its shape, so the mask map is not computed again for each frame (Section 3.2 of `docs/design/render.md`). The render thread computes it before the first pass that fills the basic tiles with a picture, and the time does not count toward that of the pass. For basic tiles in plain colours, it computes the map after the first full pass that is not stopped, so that the first picture does not wait for it.

The UI thread neither computes the map nor waits for it. Until `Renderer::is_picture_map_ready` returns `true` for the present shape, the source panel keeps the last known outline of the same tiles, or stays hidden when there is none, and a drag or the mouse wheel does not move, resize, or turn a picture. A click on a tile does not need the map.

When the map cannot be computed, the tiles show the plain colours of their slots. Once such a frame of the present shape arrives, the window greys the pictures and gives the reason (Section 7.4), until the shape or the symmetry changes. It also forgets the last known outline, so the source panel returns only with the outline of another shape.

The render thread draws the thumbnails one at a time, after the first full pass and only while the canvas needs nothing. Any new work for the thread, also a new list of previews, stops the thumbnail in progress, which is drawn again later. Only the short building of its symmetry and its search run to their end. It also runs the searches for their colourings and arrangements, which are short for the tilings of the tabs. When the size of a thumbnail in physical pixels changes, it draws all of them again.

GUI-13. The canvas MUST show complete frames only, because a frame with bands of two views looks torn.

The render thread fills a `SharedPixelBuffer` and leaves it for the UI thread in a mailbox, which holds one frame and replaces it by a newer one. The UI thread makes the `Image`, which cannot cross threads [SLINT-API]. The other threads leave their results in the same mailbox. The mailbox keeps every picture, thumbnail, and preview until the UI thread takes it. Slint does not merge posted closures, so a thread calls `Weak::upgrade_in_event_loop` only when the mailbox was empty.

A frame has the physical pixel size of the picture area, or half of it. The UI thread makes no request for an area with a side of 0, because an empty buffer causes a panic. An export in the shape of the canvas takes the last shape without a side of 0.

Every signature that the render thread has to build, typed or from a thumbnail, and every opening of a picture carries a number from one sequence, so undo can find the latest request. A newer signature replaces the waiting one, and a newer opening the waiting one of its slot. The UI thread drops a domain, a picture, or a refusal whose number no longer waits, because it was replaced or withdrawn. The numbers are not part of a step. The UI thread also drops a frame or a failed frame of an earlier symmetry or of earlier tiles.

### 8.2. Searches

While the render thread builds a domain and searches its default colouring, the last tiling stays on the canvas.

The search for the default arrangement can take seconds, so the window has a state for the wait. A search cannot be cancelled, so the UI thread gives the search thread one tiling at a time. After each result, it asks for the polygons that are chosen then, unless their result is known. Polygons that the artist has left in the meantime therefore cost no search.

A result carries its tiling and no number, because it holds for that tiling whenever it arrives. The window keeps every result, also a failed one, until it closes, so neither a changed picture nor a return to the same polygons needs a new search.

Until the search returns, the canvas shows the polygons through the Wythoff fill, which needs no search, in the plain colours of the first slots, one for each kind. The slot list fills in when the result is known.

While the tiles panel is open, the search thread also searches the colourings of the basic tiles, or the arrangements of the present polygons, with one search for each number of the panel and the default `SearchBudget`. The UI thread hands it one search at a time and chooses the next in this order:

1. The default arrangement that the canvas waits for.
2. The number that is selected in the panel.
3. The other numbers, from the lowest, but none above a number whose search stopped at its limit. A stopped search takes about a second and returns nothing, and in the signatures measured, every higher number stopped too. A higher number is searched when the artist selects it, and shows no count until then.

GUI-30. A result for the panel MUST carry what was searched, which is the signature, the construction, and the number of colours or pictures, and MUST change only the panel and never the tiles of the document, because the artist can have chosen others meanwhile (GUI-21). Unlike a default arrangement, the window keeps these results only until the symmetry changes, because a list can hold thousands of colourings. They hold for every shape (Section 6.5). When the panel closes, no further search starts for it and no further preview is drawn.

The render thread draws the previews before the thumbnails and by the same rules (Section 8.1), but only those in the visible part of the panel and one more row, because a number can have thousands. The small previews come first, then the larger one under the pointer. Until that is drawn, the enlarged small one stands in for it. The window keeps the previews of both sizes for the items in this part and drops the others, which are drawn again when they are needed. A change of the shape or the hyperbolic model draws the visible ones again. The list itself has no limit.

## 9. PNG Export

The export panel has these settings:

| Setting | Default | Accepted |
| --- | --- | --- |
| Shape | "As the window", which is the shape of the canvas | The canvas, square, 4:3, 3:2, 16:9, the last three also upright, or the width and height typed separately |
| Longer side in pixels | 4096 | 1 to 16384, and at most $2^{26}$ pixels in total |
| Samples for each pixel | 4 by 4 | 1, 2, 4, 8, or 16 squared |

The picture area is the largest rectangle of the chosen shape that fits on the canvas, with grey around it. It keeps this shape after the panel closes. A typed width and height change it on Enter, when the field loses the focus, or when the export starts. Every screen map scales with the size of the image, so the same `View` shows the same part of the tiling on the canvas and in the export.

GUI-14. An export MUST use the document as it is when the artist starts it, at the size and samples of the panel, and MUST leave out the outline of the edited tile, because the artist exports the tiling on the canvas and the outline is a tool. It MUST NOT start while the chosen polygons wait for the result of a search, because the canvas then shows plain polygons and the file would lack the pictures. After a search without a result, it writes the plain polygons of the canvas. A view beyond the pan limit moves back as on the canvas (Section 7.2).

"Choose file" opens the save dialog, whose answer fills the path field. The artist can also type a path there, which the panel reads as the path field of a picture does (Section 7.1). "Export image" starts the export. A name without an extension gets `.png`, and any other extension stays.

GUI-18. An export MUST NOT replace a file without the agreement of the artist, because the old file cannot be recovered. The panel therefore asks "Replace" or "Keep" when the file exists, and names the real file when the path is a symbolic link. Each agreement holds for that one file and one export.

The answer of the save dialog counts as agreement only for the file that the dialog named. It does not count when no file existed as the dialog closed, when the name got `.png` afterwards, or when the path is a link.

The export runs in the background with a progress bar and a cancel button, and the artist can continue to edit the document. The question, the progress, and the result appear in the panel. While the panel is closed or hidden, they appear in the toolbar, with a link that cancels a running export. The artist answers the question in the panel, and closing the panel on it keeps the file.

An export takes these steps:

1. Check the path before the drawing starts, so that a wrong path costs no waiting. The check asks the question of GUI-18, and tests whether the folder takes a new file. It refuses a folder, any other target that is not a regular file, a link that cannot be followed, and a file that nobody may write, which step 4 would otherwise replace despite its protection.
2. Render the rows.
3. Encode the image in memory.
4. Write the temporary file of GUI-15 and sync it, then check the path again and give the file its name. When the path now leads to an existing file that step 1 did not accept, the export asks the question of GUI-18, and "Replace" starts a new export from step 1. When it leads to a different place without a file, the export fails.

GUI-15. An export MUST write a hidden temporary file in the target directory, named `.escher-PID-N.part` with the process number and a counter, and give it the chosen name only when the image is complete, because a failed or cancelled export would otherwise destroy the file that it replaces.

A rename puts the image in the place of an agreed file. A new file gets its name through a hard link instead, because a rename would replace a file that has taken the name in the meantime. Where hard links do not work, the export checks the name once more and renames.

On Windows, the rename fails while another program holds the file open and does not allow replacing it. The old file then stays as it is. Windows can also deny the rename because the artist may not replace the file, so the message names both causes and ends with the error of the system.

An export through a symbolic link replaces the file behind it and keeps the link. On Unix, only the artist can read the temporary file while an export replaces a file, because the old file may be private, and before the rename it takes the read, write, and execute bits of the old file, but not its special bits, owner, or access control list. On Windows, an export copies no permissions, so the new file has those of its folder (Section 13).

A cancel takes effect after the rows or the chunk of the file in progress, and during the encoding or the sync only when that step ends. Closing the window also cancels a running export, and Section 8 limits the wait for it.

### 9.1. Mask Export

A mask is a template for one picture: the flat polygon of a tile in white on black, with a border on each edge in the same colour as the edges that it meets (Sections 5.19 and 5.32 of `docs/design/render.md`). The artist exports the masks, paints over them in another program, and opens each painted file in its slot.

The choice "Contents" at the top of the export panel switches between "Image" and "Masks", except while an export runs. "Masks" replaces the settings of the image by these:

| Setting | Default | Accepted |
| --- | --- | --- |
| Side in pixels | 2048 | 1 to 8192, because a mask is square and has the limits of an image |
| Path | None. The save dialog suggests `mask.png` | As for an image, but the two paths are separate |

The side is a setting of the panel and no part of the document.

GUI-37. "Export masks" MUST write one mask for each slot that takes a picture, for the symmetry, shape, and colouring or arrangement on the canvas, because the colours of the edges match only among all masks of one colouring or arrangement. The look, the view, the pictures, their placements, and the settings of the image change no mask. The rules of GUI-14 on the start of an export and on a running search hold for masks too.

Each file has the name of CLI-58 of `docs/design/cli.md`, with the letter of the slot in place of the colour, because the window shows letters. `mask.png` thus gives `mask-A.png` and `mask-B.png`, and a single slot also gives `mask-A.png`.

GUI-38. A mask MUST show the polygon where the window reads the picture of that slot at the default placement, because the painting would otherwise miss the tile. The painted picture can have another size than the mask, but must keep its proportions.

For basic tiles and for polygons of one kind, this is the mask that `escher render-masks` draws at the same size.

For several kinds of polygon, the masks differ from those of `escher render-masks`. That command draws all polygons at one scale, so that all edges have the same length, and a small polygon fills only the middle of its mask. The window fits each picture to its polygon instead (GUI-36), so its masks have to show a small polygon larger. `WholeFaceFill::picture_mask` draws these masks (Section 5.32 of `docs/design/render.md`). Where the fit is less than 1, two consequences follow:

- The edges are longer than in the masks of the largest polygons, so the artist has to scale the masks to lay them edge to edge.
- A picture painted over such a mask appears too large in `escher render`, which keeps the one scale.

A slot keeps its placement when a picture is opened in it (Section 7.1). The message at the end of an export therefore says to choose "Reset" for each slot whose mask was written and whose placement was not the default at the start, also after a failure or a cancel partway.

The masks follow the steps and rules of an image export, with these differences:

- Step 1 checks the paths of all masks, and refuses two names that lead to the same file through symbolic links. One question of GUI-18 names every file that exists. "Replace" agrees to exactly these files, and "Keep" writes no mask. The answer of the save dialog never counts as agreement, because no mask has the name that it gives.
- Steps 2 and 3 draw and encode all masks, one at a time, before step 4 writes any, so a cancel or a failure until then changes no file. The progress bar counts masks.
- Step 4 checks all paths again before it writes the first file. GUI-15 holds for each file, but not for all of them together. When another program has taken a name and no mask is written yet, the question returns and names every existing file, also those already agreed to. Once a mask is written, a taken name stops the export, and that file is not replaced. After a failure or a cancel partway, the message names the masks that were written.

On a domain without a mask polygon, for the basic tiles of a shape without a mask map (Section 8.1), and for polygons in plain colours, the slots take no pictures. "Export masks" is then disabled, and the panel shows the note that stands below the slot list (Section 7.4).

## 10. Dependencies

| Crate | Version | Features | Purpose |
| --- | --- | --- | --- |
| `slint` | `~1.19` | Defaults off, with `std`, `compat-1-18`, `backend-winit`, `renderer-femtovg-wgpu`, and `renderer-software` | The user interface |
| `slint-build` | `~1.19` | Default | Compiles the `.slint` files in the build script |
| `winresource` | As in the workspace | Defaults off | Build script, only when both the host and the target are Windows. Puts the icon and the version into the program, where Explorer and the taskbar read them. It calls the resource compiler of the Windows SDK |
| `rfd` | As in the workspace | Defaults off, with `xdg-portal`, which loads `libdbus-1` at run time | The open and save dialogs, and the message box of Section 4 |
| `rayon` | As in the workspace | Default | The render pool and the export pool |
| `glam` | As in the workspace | As in the workspace | Positions and the view of `escher-render` |
| `i-slint-backend-testing` | Exactly the version of `slint` | Default | Tests only |
| `proptest`, `rawzip` | As in the workspace | As in the workspace | Tests only |

The tilde pins Slint to 1.19, because the unreleased version after it moves `renderer-femtovg-wgpu` from wgpu 30, which slang-rust uses, to wgpu 31 (Section 16.3 of `docs/research/rust-ecosystem.md`).

The application selects the software renderer by default, because the canvas is a finished image and this renderer needs the least work on the UI thread. It chooses in code only when the environment variable `SLINT_BACKEND` is absent, because Slint reads that variable only for what the code leaves open. `renderer-femtovg-wgpu` is compiled in for live rendering on the GPU.

The code of `slint::include_modules!()` fails lints of the workspace, though not `unsafe_code`. It sits in the private module `ui`, under the one lint exception for generated code that Section 4.4 of the coding standard describes. The crate exports only the component `MainWindow` from it. The lints that fire depend on the content of the `.slint` files. `build.rs` compiles with `with_debug_info(true)`, because the testing backend finds elements only then.

On macOS and Windows, `rfd` opens the file dialogs of the system (Section 13). On Linux, the desktop portal provides them, and `rfd` falls back to the program `zenity` when it cannot reach the portal. When both fail, `rfd` gives the same answer as for a cancelled dialog, so the typed path is always offered, and one note covers both cases (Section 7.4). Files dropped from the desktop are not supported, because Slint may not deliver them on Linux.

Section 8 of `docs/design/tooling.md` covers the licences, the duplicate crates, and the unmaintained crates that Slint brings, and its Section 7.1 the system libraries of the build.

GUI-16. `just check` MUST pass without a display and a GPU (TOOL-8 of `docs/design/tooling.md`), so no test opens a window or creates a wgpu device.

The development container lacks `libXcursor`, so the application runs there on Wayland only until the container image gains it.

## 11. Tests

| Layer | Oracle | What it catches |
| --- | --- | --- |
| State tests, without a window | The rules of Sections 6.2, 7.2, 7.4, and 8.2, and the table of Section 6.1 | A wrong movement of the view, stale parts, lost pictures or placements, and a search that is repeated or changes other tiles than its own |
| Undo and redo, without a window | The artwork before and after each kind of action, compared after undo and redo, with each late result arriving before and after an undo or a redo | A part that a step leaves out, an action with no step or two, an undone change that returns, a lost picture, and a view that moves without a change of symmetry |
| Changes of shape, without a window | The image of the domain that `build_with` gives for the same values, the artwork before and after, and the rules of Section 6.5 | A slide without a step or with two, a refused shape that applies, a changed colouring or view, and a click that uses the frame of an earlier shape |
| Choice of a colouring, without a window | Numbers of colourings and ids written by hand, the fill that `escher-scene` gives for the same id, the artwork before and after, and the rules of Sections 6.6 and 8.2, with results that arrive after another choice | A missing or wrong colouring, a choice without a step or with a second search, a late result that changes the tiles, and a lost colour or picture |
| Choice of an arrangement, without a window | As for a colouring, with numbers of arrangements written by hand and the fill of `whole_face_fill` for the same id | As for a colouring, a choice that is impossible after the search for the default failed, and one that the way through plain colours loses |
| The fit of GUI-36, without a window | The outline of each picture, which the renderer takes from the fill, and the least scale of the renderer | A picture that leaves a part of its polygon empty or shows only its middle, and a reset that does not return to the start |
| Previews of the tiles panel | The pixels of the figure turned and mirrored, the pixels of different arrangements, and the size of the larger preview | A figure that hides a turn or a mirror image, a missing "mirrored", and a larger preview that stays, covers the panel, or holds up the canvas |
| Picture drags, wheel steps, and arrow keys, without a window | The image positions that `Renderer::locate` gives before and after, on straight and mirrored tiles and, for drags, on polygons | A picture that does not follow the pointer, or moves or turns the wrong way on a mirrored tile |
| The outline of the edited tile, and the drawing commands and the movements of the outline in the source panel | Pixels, commands, and movements written by hand | A line at the wrong place, and a drag in the panel that moves the picture the wrong way |
| Reading of picture files | Files that the test writes, each wrong in one way | A damaged, large, or foreign file that is accepted, and a message without its reason |
| Preview schedule, with scripted requests and pass times in place of the renderer | The order and the kind of the passes of Section 8.1 | A starved preview, and a missing full pass |
| Single passes of the render thread, without a window | The size, the edges, and the borders of the image, and the view that the frame carries | A pass with the wrong samples or border, a full pass that new input does not stop, and a view beyond the pan limit |
| Every thumbnail, without a window | The geometry of its tab, its default colours with the ball drawn without shading, and a list of the signatures without pictures written by hand | A signature in the wrong tab, a tiling without an arrangement, and a missing mark |
| Window tests with `i-slint-backend-testing` | The canvas and the texts of the window after simulated input, and the keys of undo and redo in each field, before and after Enter | A control that is connected wrongly, a frame that never reaches the event loop, and a key that changes the artwork in place of the text |
| Export | The pixels of the renderer and of the canvas for the same document, and the files in the folder after a cancel, a failure, and each answer about an existing file | A different view, a file that is damaged or replaced without agreement, and a temporary file that is left behind |
| Placement of masks, for basic tiles, polygons of one kind, and every offered tiling with several kinds that takes pictures | The outline of the picture that the renderer gives at the default placement, compared with the edges of the polygon in the mask, and the bytes of `Masks::render` and `WholeFace::render_mask` where the fit is 1 | A painting that lands beside its tile or at another scale, and a mask in the wrong slot |
| Files of masks | File names written by hand, and the files in the folder after a cancel, a failure at each file, and each answer about existing files | A file that is replaced without agreement, a missing mask, and a message that names the wrong files |
| Projects, without a window | The document before the save and after the opening, the unsaved mark after each kind of change, undo, and redo, and the rules of Section 6.7, with changes that arrive during an opening or a save | A part that a project loses, a wrong mark, a project that applies in part, and a step into another project |
| The stages of Section 6.7, without a window | A simulated disk, after every short sequence of events and random longer ones | Lost work, a save or closing that is dropped without a message, and an old state of the file that counts as saved |
| Projects, in window tests | The title, and the document and the files after each answer to the questions, also when the window closes, and the disabled buttons after a stall of the window | Work that is lost without a question, and a file that is replaced without agreement, also after another window has changed it |
| Recovery copies in the stages, without a window | The simulated disk of the stages, with the end of the wait, a failed copy, a failed removal, a late report, and a crash as further events, and the rules of Section 6.8 | Unsaved work without a copy after the end of a wait, a message that goes away too early or stays, a copy that outlives a save or "Discard", a save that a copy delays, and a file of the project that a copy changes |
| Recovery folder, without a window | A folder of the test, also one with other permissions, one behind a link, one deleted meanwhile, and one with unusable numbers, an unusable lock file beside a copy, or a pipe in place of a file, a removal that fails, a panic during a write, two holders of locks in one process, and a holder that drops its lock without removing its copy, as a crash does | A copy taken from an open window, a wrong mode of the folder or a file, a path that belongs to another project, and a deleted copy after "Not now" |
| Recovery, in window tests | The document, the title, and the files after each answer and after a double click, with the simulated clock of the test backend, and the copy of a second program that the test kills | A lock that outlives its program, a question that is missing or stops the start, a recovered project that counts as saved, and a failure without a message or with several |

The owner judges the look and the feel of dragging at the end of each milestone.

## 12. Milestones

The milestone `H5` of Section 3.2 of `docs/design/roadmap.md` brings the bent band and the star of Section 7.5. One other milestone remains, and it comes in a release after the first.

| Milestone | Result | Needs |
| --- | --- | --- |
| G15 | Panning without a limit | A source or proof for its colour rule (Section 13) |

## 13. Unverified Statements

| Statement | Used in | Handling |
| --- | --- | --- |
| Panning without a limit: the view is moved back near the origin by a group element, whose word is then put before the side sequence of each sample so that the colour stays right. SymmHub does the first part (Section 4.8 of `rendering.md`), and no source read states the rule for the colour (`UNV-17`) | G15 | Not built until a source or a Lean proof covers it |
| That the system closes the files of a program that ends in a crash, and so releases its locks. No source read states it | GUI-41 | The design relies on it. A window test kills a second program and then takes its lock, which shows it on the systems of CI (Section 14.3 of `docs/design/tooling.md`) |
| That the recovery folder and its files inherit the permissions of `%LOCALAPPDATA%`. In one trial on a CI runner, `%LOCALAPPDATA%` gave access to the user, Administrators, and SYSTEM only. The trial did not observe a recovery folder | GUI-40 | The design relies on it, and no test checks it |
| That a file that a save or an export replaces on Windows takes the permissions of its folder. No source read states it | Section 9 | No test checks it |
| That on a Windows network share, a rename over a file that another program holds open fails even when that program allows replacing it. It failed in one trial on a CI runner, with a share of the same machine | Section 9 | The old file stays, with the message of Section 9. No test of the repository covers a share |
| That the file dialogs of macOS and Windows open, and that the save dialog asks before it accepts an existing file. The source of `rfd` 0.18.0 opens the dialogs of the system and sets no option for this question | Sections 9 and 10 | A test by hand before release 1 of `docs/design/roadmap.md`. A typed path needs no dialog |
| That the message box for a window that fails appears on Windows. Nobody has seen it on a real system | Section 4 | A test by hand before release 1 |
| That macOS reports Shift and wheel as a sideways scroll. No source read states it | Section 7.2 | A test by hand with a real mouse |
| Whether `renderer-femtovg-wgpu` stalls while the window is hidden | Section 10 | A test by hand before live rendering on the GPU uses that renderer |

## 14. Security Considerations

A picture is an untrusted file. The GUI decodes it only through `Image::decode_png` and `Image::decode_jpeg`, which bound its size before they allocate memory for the pixels (RND-62 and RND-95 of `docs/design/render.md`). Before that, it refuses a path that is not a regular file, and a file whose first bytes belong to neither format. The first bytes also choose the function, because an extension can be wrong or missing. A path on a stalled network mount, or a file that is swapped between the check and the opening, can still block all later openings. The window shows each control character and each character that changes the text direction in a file name as `?`, because such a name could mislead the artist. It also cuts the name of a picture after 200 characters, but keeps the whole name in the project. A picture at the limit takes 256 MiB of memory, and up to about 1.3 GiB while a JPEG file is decoded (Section 13 of `docs/design/render.md`). The GUI sets no bound on the total over all slots or over all steps, whose number has no limit. With the kept bytes of Section 6.7, a picture also takes the length of its file, for which there is no limit, so the window allocates only as the bytes arrive.

A project is an untrusted file too, and Sections 7 and 10 of `docs/design/project.md` cover its contents. As for a picture, the window refuses a path that is not a regular file.

An export always creates its temporary file (`OpenOptions` with `create_new`), so it never writes to a file or through a link that is already there. These limits remain, and a save of a project shares all of them. Section 6.8.4 gives those of recovery copies:

- An export trusts the save dialog to ask before it accepts an existing file. On Linux, whether the dialog asks depends on the desktop. For macOS and Windows, it is unverified (Section 13).
- An export recognizes the agreed file by its path, so it also replaces a file that another program has put there since the agreement. A "Save" without a new agreement makes the comparison of GUI-35 instead, which is weaker on systems other than Unix.
- Where hard links do not work, an export replaces a file that another program creates at a new name between the last check and the rename.
- A crash, a panic, a kill, or a failed deletion can leave the temporary file in the folder. So can closing the window during an export, or "Close without saving" during a save, when the export or the save outlasts the wait of Section 8. The window never removes such a file later, because it could belong to a save that still runs: the system uses process numbers again, and on a shared folder the process can run on another machine.

## 15. References

### 15.1. Normative References

- [RFC2119] Bradner, S., "Key words for use in RFCs to Indicate Requirement Levels", BCP 14, RFC 2119, March 1997, <https://www.rfc-editor.org/info/rfc2119>.
- [RFC8174] Leiba, B., "Ambiguity of Uppercase vs Lowercase in RFC 2119 Key Words", BCP 14, RFC 8174, May 2017, <https://www.rfc-editor.org/info/rfc8174>.

### 15.2. Informative References

- [APPLE-FILES] Apple, "File System Programming Guide", updated 2018-04-09, <https://developer.apple.com/library/archive/documentation/FileManagement/Conceptual/FileSystemProgrammingGuide/FileSystemOverview/FileSystemOverview.html>, accessed 2026-12-24.
- [FLOCK] Linux man-pages 6.20, "flock(2)", 2026-02-08, <https://man7.org/linux/man-pages/man2/flock.2.html>, accessed 2026-12-24.
- [RUST-FILE] The Rust standard library 1.101.0, "Struct `std::fs::File`", <https://doc.rust-lang.org/std/fs/struct.File.html>, accessed 2026-12-24.
- [SLINT-API] docs.rs, "slint 1.19.1", <https://docs.rs/slint/1.19.1/slint/>, accessed 2026-12-22.
- [WIN-KNOWNFOLDER] Microsoft, "KNOWNFOLDERID", updated 2022-04-07, <https://learn.microsoft.com/en-us/windows/win32/shell/knownfolderid>, accessed 2026-12-24.
- [XDG-BASEDIR] freedesktop.org, "XDG Base Directory Specification", version 0.8, 2021-05-08, <https://specifications.freedesktop.org/basedir/latest/>, accessed 2026-12-24.
