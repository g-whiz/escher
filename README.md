# Escher

[![CI](https://github.com/g-whiz/escher/actions/workflows/ci.yml/badge.svg)](https://github.com/g-whiz/escher/actions/workflows/ci.yml)

Escher is a command-line tool that renders symmetric tilings, like those in some works of M. C. Escher, into PNG images. You name a symmetry in Conway's orbifold notation, such as `*632`, and Escher draws its tiling in the Euclidean plane, on a shaded ball for a spherical symmetry, or in the Poincare disk or another model of the hyperbolic plane for a hyperbolic one. It also counts and lists the colourings of a tiling that respect its symmetry and give neighbouring tiles different colours, and draws any of them in colours that you choose. A second program, `escher-gui`, shows a tiling in a window, where you can pick a symmetry and a colouring from small images, put your own pictures on the tiles or on whole polygons, change the shape of the tiles, the view, the borders, and the background, save your work to continue it later, and export the tiling, or masks to paint your pictures over, as PNG images.

## Status

> [!WARNING]
> Escher is a proof of concept. No crate or binary is published, and the commands, options, and output can change in any commit.

## Crates

The workspace holds the command-line tool, the window application, seven libraries, and a test support crate. Every crate uses this README.

| Crate | Use it to |
| --- | --- |
| [escher-cli](https://github.com/g-whiz/escher/tree/main/crates/escher-cli) | Run the command-line tool `escher`, with its commands `info`, `render`, and `render-masks`. |
| [escher-gui](https://github.com/g-whiz/escher/tree/main/crates/escher-gui) | Fill the tiles of a signature, or the polygons that they form, with pictures and colours in a window, choose a colouring or an arrangement of the pictures, change the shape of the tiles, the view, the borders, and the background, undo and redo changes, save the work as a project file and open it again, and export the tiling, or masks to paint the pictures over, as PNG files. |
| [escher-project](https://github.com/g-whiz/escher/tree/main/crates/escher-project) | Save the symmetry, colours, pictures, and view of a tiling in a project file and read them back, as `escher-gui` does. |
| [escher-scene](https://github.com/g-whiz/escher/tree/main/crates/escher-scene) | Choose the default colours, colourings, and arrangements of a tiling and build its fills, in a program that lets a user pick them. |
| [escher-render](https://github.com/g-whiz/escher/tree/main/crates/escher-render) | Render the tiling of a fundamental domain into an image and encode it as a PNG file. |
| [escher-domain](https://github.com/g-whiz/escher/tree/main/crates/escher-domain) | Build and verify the fundamental domain of a signature and the side pairings of its group. |
| [escher-group](https://github.com/g-whiz/escher/tree/main/crates/escher-group) | Work with group presentations, run coset enumeration, and search for the colourings of a tiling. |
| [escher-signature](https://github.com/g-whiz/escher/tree/main/crates/escher-signature) | Parse an orbifold signature into its canonical form and classify it as spherical, Euclidean, or hyperbolic. |
| [escher-geometry](https://github.com/g-whiz/escher/tree/main/crates/escher-geometry) | Compute distances and isometries in the hyperbolic plane, in the Euclidean plane, and on the sphere. |
| [escher-reference](https://github.com/g-whiz/escher/tree/main/crates/escher-reference) | Compute high-precision reference values and generate signatures, for this project's own tests only. |

## Requirements

Building needs Rust 1.99 or later. The first build needs network access, because Cargo downloads the dependencies from crates.io.

Escher supports Linux only. Rendering runs on the CPU and needs no GPU.

The command-line tool needs no display. `escher-gui` needs a Wayland or X11 desktop. Building it also needs `pkg-config` and the development files of fontconfig, which Ubuntu provides in the packages `pkg-config` and `libfontconfig1-dev`.

## Getting Started

From the root of a clone, build the tool and print its help:

```sh
cargo build --release -p escher-cli
./target/release/escher --help
```

The help shows the three commands:

```text
Command-line program of Escher, a tool for symmetry-based graphics.

Usage: escher <COMMAND>

Commands:
  info          Print the canonical form, the geometry, and other properties of a signature in orbifold notation
  render        Render the tiling of a signature in orbifold notation and write it to a PNG file
  render-masks  Write one PNG mask for each colour of a colouring: the tile as a flat polygon in white, over which to paint the image fill of that colour for render, with each edge bordered in the same colour as every edge that it can meet in the tiling

Options:
  -h, --help     Print help
  -V, --version  Print version
```

The commands below call the tool `escher`. Add `target/release` of the clone to your `PATH`, or write `./target/release/escher` instead.

This command writes the tiling of `*632` to `tiling.png`, 512 by 512 pixels, and replaces the file if it exists. A POSIX shell treats `*`, `(`, and `)` as special characters, so put a signature that contains any of them in single quotes:

```sh
escher render '*632' -o tiling.png
```

![Teal and sand triangles with black borders tile the plane, with twelve meeting at each centre of order 6.](https://raw.githubusercontent.com/g-whiz/escher/main/docs/images/tiling.png)

From the root of a clone, this command builds the window application and opens its window:

```sh
cargo run --release -p escher-gui
```

The window opens with the tiling of `*642`. To see another one, click `Plane`, `Sphere`, or `Hyperbolic` on the left, and then one of the small images below. You can also type a signature in the field above, without quotes, and press Enter. Drag the tiling to move it, drag it with the right mouse button to turn it, and turn the mouse wheel to zoom.

To put a picture on the tiles:

1. Click a tile. An outline marks it, and the panel on the right selects its letter. All tiles with the same letter show the same picture.
2. Click `Open picture for A` in that panel, where `A` stands for the letter of the tile, and choose a PNG or JPEG file. You can also type the path of the file in the field below the button and press Enter.
3. Drag the outlined tile to move the picture on it. Hold Ctrl and turn the mouse wheel to resize the picture, or hold Shift and turn the wheel to turn it.

To put each picture on a whole polygon instead, click `Tiles` above the tiling before these steps. Choose the polygons under `Tiling`, and click `Close`. For `*642`, `Basic tiles` stands for the triangles that you see first, and `Hexagons {6,4}` and `Squares {4,6}` for polygons made of them, which then count as the tiles. The window shows `Finding the arrangement` until the polygons can take pictures. Other signatures offer other polygons, or have no such list.

Some entries of the list mix several kinds of polygon, such as `Hexagons and triangles` for `*632`. When you choose one, `Fill with` appears below the list, with two ways to fill the polygons:

- `Pictures` gives each kind its own pictures. One kind can need several, each with its own letter, and the panel for the pictures names the kind beside each letter.
- `Plain colours` gives each kind one colour. Your pictures leave the tiling, and come back when you choose `Pictures` again.

Some mixtures take plain colours only, most often because they would need too many different pictures. `Pictures` is then greyed out, with the reason below it.

To paint a picture that fits its tiles exactly, start from a mask, which shows the shape of the tile in white:

1. Choose the symmetry, the tiles, their pattern, and their shape first, because the masks belong to them.
2. Click `Export` above the tiling, and choose `Masks` under `Contents`.
3. Type a path such as `/tmp/mask.png`, or click `Choose file`. Then click `Export masks`. Escher writes one mask for each letter, such as `mask-A.png` and `mask-B.png`.
4. Paint over each mask in another program, also over its coloured borders. Borders of the same colour show which edges meet in the tiling. Do not crop or stretch the image.
5. Open each painted file as the picture of its letter. If you had moved, resized, or turned an earlier picture of that letter, click `Reset` in the panel for the pictures.

Most masks of the basic tiles of a hyperbolic symmetry, such as `*642` or `22222`, from an earlier version of Escher no longer fit, so export them again.

In a hyperbolic symmetry without a star and with a large number, such as `(40)222`, the colours that you paint do not quite meet close to the sharpest corner of a tile, where a tiny part of the picture covers much of the tile.

For a mixture of polygons, use these masks and not those of `escher render-masks`, in which a smaller polygon fills only the middle.

The panel for the pictures also shows the whole picture with the outline of the tile over it. You can drag the outline there, or type exact values below it. `Remove` takes the picture off the tiles.

To give the tiles of a letter a plain colour, click one of the colours at the bottom of the panel, or click `More` to mix your own. This colour also shows where a picture is transparent or does not cover the tile.

To spread the colours or pictures over the tiles in another pattern:

1. Click `Tiles` above the tiling. If the panel has the list `Tiling`, choose the tiles or polygons that you want to fill.
2. Click a number of colours or, for polygons, a number of pictures. Below each number, the panel shows how many patterns it has.
3. Point at a small image to see it larger, and click the one that you want. Your colours and pictures stay with their letters.

A number without any pattern is greyed out, and `too many` means that Escher cannot list them. If a number is not greyed out but has nothing below it, click it to search its patterns.

The small images of the patterns for polygons show a letter F in place of your pictures, so you can see how each pattern turns them. `mirrored` below an image means that some neighbouring polygons show their pictures as mirror images. In a hyperbolic tiling with many colours, some images look alike even when enlarged, so click them to compare the patterns on the large tiling.

The tiles of some symmetries, such as `*2222`, `o`, and `*3333`, can change their shape. For these, the button `Shape` appears above the tiling. Click it and move the sliders, or type a number beside one and press Enter. `Proportions` makes the tiles wider or taller, and `Slant` leans them to one side. `Side` and `Width`, with a number when there are several, stretch the tiles of a hyperbolic tiling. The pictures stay on their tiles, but a tile can then show another part of its picture. For a symmetry under `Plane`, the picture keeps its proportions. In a hyperbolic tiling, the shapes in a picture on the basic tiles keep their form, except right at the corners, and only their size changes from place to place. `Reset` brings back the shape that the symmetry starts with.

To change the width and the colour of the borders, the background, or the shading of a ball, click `Look` above the tiling. In this panel and in those for the tiles and the shape, `Close` brings the panel for the pictures back.

To take back a change, click `Undo` above the tiling or press Ctrl+Z. `Redo` or Ctrl+Shift+Z restores it.

To continue your work another day, save it as a project:

1. Click `Project` above the tiling, and then `Save as`, or press Ctrl+Shift+S.
2. Choose a folder and a name in the dialog. A name without an extension gets `.escher`. If no dialog appears, type the path in the field of the panel, such as `/home/me/fish.escher`, and click `Save as` again.
3. After more changes, press Ctrl+S or click `Save` to update the same file.

The title of the window shows the name of the project. A star before it, as in `*fish.escher`, means that some changes are not saved yet. If you then close the window or go to another project, Escher first asks whether to save or discard them.

To open the project again, press Ctrl+O, or click `Project` and then `Open`, and choose the file. `New` or Ctrl+N starts a new project.

A project is a single file that includes your pictures. You can move it or send it to someone else who has Escher, and it opens without the original picture files. Until the first release, a new version of Escher may refuse a project that an older version saved.

While you have unsaved changes, Escher writes a recovery copy of your work about once a minute, starting a minute after the first change. After a crash, Escher asks about the copy at the next start. Click `Recover` to go on with that work and then save it, `Delete` to remove the copy, or `Not now` to be asked again at the next start.

> [!NOTE]
> The pictures in a project are exact copies of your files. A photo can contain hidden data, such as the place where it was taken, and anyone who gets the project can read that data.
>
> A recovery copy contains the same pictures. Escher removes it when you save or discard your changes. After a crash, it stays until you click `Delete`, or click `Recover` and then save or discard the work. If Escher cannot recover a part of the work, it says so, and the copy stays until you click `Delete` at a later start. To delete all recovery copies yourself, close every Escher window and delete the folder `.local/state/escher/recovery`, which is in your home folder by default.

To export the tiling as a PNG file, click `Export` above the tiling. In the panel that opens, choose `Image` under `Contents` if it shows `Masks`. You can change the shape and the size of the image, whose longer side has 4096 pixels by default. Type the path of the file, such as `/tmp/tiling.png`, or click `Choose file`. A name without an extension gets `.png`. Then click `Export image`.

## Examples

Run each command in the directory where you want the images.

`escher info` prints the properties of a signature. This command inspects `*632`:

```sh
escher info '*632'
```

It prints the geometry, the shape of the fundamental domain, and how many colourings the tiling has for each number of colours up to 12:

```text
Signature: *632
Geometry: Euclidean
Euler characteristic: 0
Compact: yes
Regular tiling: {6,3}, dual {3,6}
Domain: 3 mirror sides
Corner angles in degrees: 30.000000, 60.000000, 90.000000
Side lengths: 1.000000, 1.154701, 0.577350
Domain area: 0.288675
Colourings: 39, complete to 12 colours
Colourings with 2 colours: 1
Colourings with 3 colours: 1
Colourings with 4 colours: 1
Colourings with 6 colours: 10
Colourings with 8 colours: 3
Colourings with 9 colours: 3
Colourings with 12 colours: 20
```

A hyperbolic signature renders in the Poincare disk by default. This command draws `*732` at 640 by 640 pixels:

```sh
escher render '*732' --size 640x640 -o disk.png
```

![Teal and sand triangles fill the Poincare disk and shrink toward its boundary circle.](https://raw.githubusercontent.com/g-whiz/escher/main/docs/images/disk.png)

`--model` draws a hyperbolic signature in the upper half-plane, the band, or the Klein disk instead. This command draws `*732` in the band:

```sh
escher render '*732' --model band -o band.png
```

![Teal and sand triangles fill the image and shrink toward its upper and lower edges.](https://raw.githubusercontent.com/g-whiz/escher/main/docs/images/band.png)

`--border-unit intrinsic` makes `--border-width` a length in the geometry of the tiling instead of a number of pixels, so the borders shrink with the tiles. This command draws `*732` with borders 0.05 wide in the hyperbolic metric:

```sh
escher render '*732' --border-unit intrinsic --border-width 0.05 -o intrinsic.png
```

![Teal and sand triangles fill the Poincare disk, with black borders that thin out with the triangles toward its edge.](https://raw.githubusercontent.com/g-whiz/escher/main/docs/images/intrinsic.png)

`--colourings` lists each colouring with its id, and `--max-colours` sets the largest number of colours, from 1 to 64. This command lists the colourings of `*642` with up to 4 colours:

```sh
escher info --colourings --max-colours 4 '*642'
```

After the properties and the counts, it prints one line for each colouring:

```text
Colouring: 2a, 2 colours, alias parity
Colouring: 4a, 4 colours
Colouring: 4b, 4 colours
Colouring: 4c, 4 colours
Colouring: 4d, 4 colours
Colouring: 4e, 4 colours
Colouring: 4f, 4 colours
Colouring: 4g, 4 colours
```

`--colouring` takes an id from this list, or `one` or `parity`. This command draws the colouring `4a` in the first four colours of a built-in list of 12:

```sh
escher render '*642' --colouring 4a -o four.png
```

![Triangles in the Poincare disk, coloured sand, teal, purple, and olive.](https://raw.githubusercontent.com/g-whiz/escher/main/docs/images/four.png)

`--colours` gives one colour for each colour of the colouring, as `#rgb` or `#rrggbb`. A colouring with more than 12 colours needs it. This command draws the same colouring in crimson, gold, navy, and sea green:

```sh
escher render '*642' --colouring 4a --colours '#dc143c,#ffd700,#000080,#2e8b57' -o four-colours.png
```

![The same four-colour tiling in crimson, gold, navy, and sea green.](https://raw.githubusercontent.com/g-whiz/escher/main/docs/images/four-colours.png)

`escher render-masks` writes one PNG mask for each colour of a colouring, to paint an image over. A mask shows the tile as a flat white polygon on black, with each edge bordered in the same colour as every edge that it can meet in the tiling. This command writes `mask-0.png` to `mask-3.png` for the colouring `4a`:

```sh
escher render-masks '*642' --colouring 4a -o mask.png
```

![A white triangle on black, with a green, a lime, and a red border, one on each edge, each black near one end.](https://raw.githubusercontent.com/g-whiz/escher/main/docs/images/mask-0.png)

An item `image:FILE` of `--colours` fills the tiles of its colour with a PNG image. To fill the tiles with your own design, paint over each mask in an image editor, then pass the painted files in the order of the colours. This command passes the unpainted masks instead, so the coloured borders show how the tiles meet:

```sh
escher render '*642' --colouring 4a --colours 'image:mask-0.png,image:mask-1.png,image:mask-2.png,image:mask-3.png' -o masked.png
```

![White triangles fill the Poincare disk, with coloured borders that meet across each shared edge.](https://raw.githubusercontent.com/g-whiz/escher/main/docs/images/masked.png)

On a reflection triangle, `--wythoff` draws the faces of a Wythoff construction in place of the triangles, with the borders on the edges of the faces. It takes three digits, one for each corner of the signature in the order that `escher info` prints. A `1` turns on the mirror opposite that corner, and a `0` leaves it off. This command draws the heptagons of `*732`, three at each vertex:

```sh
escher render '*732' --wythoff 010 -o heptagons.png
```

![Sand heptagons with black borders fill the Poincare disk, three at each vertex, and shrink toward its boundary circle.](https://raw.githubusercontent.com/g-whiz/escher/main/docs/images/heptagons.png)

Without `--centre`, the picture is centred on the fundamental domain. `--centre N` centres it on corner N of the domain instead. The corners are numbered from 0, in the order of the angles that `escher info` prints on its line `Corner angles in degrees`. For `*732`, corners 0, 1, and 2 have the orders 7, 3, and 2, so with `--wythoff 010`, `--centre 0` puts a heptagon at the centre, `--centre 1` a vertex where three heptagons meet, and `--centre 2` the middle of an edge. This command draws the heptagons above with one of them at the centre:

```sh
escher render '*732' --wythoff 010 --centre 0 -o centred.png
```

![Sand heptagons with black borders fill the Poincare disk, with one heptagon at its centre.](https://raw.githubusercontent.com/g-whiz/escher/main/docs/images/centred.png)

With more mirrors on, the tiling can have more than one face type. `--colours` gives one colour for each face type, in the order of the corners that have a face. This command turns on all three mirrors of `*632`:

```sh
escher render '*632' --wythoff 111 -o dodecagons.png
```

![Sand dodecagons, teal hexagons, and purple squares tile the plane, one of each at every vertex.](https://raw.githubusercontent.com/g-whiz/escher/main/docs/images/dodecagons.png)

On a regular tiling, such as the heptagons of `*732` above, `--arrangement` puts one picture of your own on every polygon. An arrangement is one way of doing this: a rule for which edge of a polygon meets which edge of its neighbour, and whether the neighbour shows the picture turned or mirrored. With `--wythoff`, `escher info` lists the arrangements of the tiling by id. This command lists those of the heptagons of `*732`:

```sh
escher info '*732' --wythoff 010
```

After the properties and the counts, it prints the number of arrangements and one line for each. A line pairs up the edges of a heptagon: `1 and 5 turned` means that edge 1 meets edge 5 of a neighbour that shows the picture turned, and `0 turned` means that edge 0 meets edge 0 of its neighbour. Edge 0 is the edge that the mask below marks with a black tick, and the other edges are numbered counterclockwise from it:

```text
Arrangements: 3
Arrangement: 14a, turned only, edges 0 turned, 1 and 5 turned, 2 turned, 3 and 4 turned, 6 turned
Arrangement: 14b, with mirrored neighbours, edges 0 turned, 1 and 4 turned, 2 and 3 mirrored, 5 and 6 turned
Arrangement: 14c, with mirrored neighbours, edges 0 turned, 1 and 3 mirrored, 2 and 6 mirrored, 4 and 5 turned
```

With `--wythoff` and `--arrangement`, `escher render-masks` writes the mask of one polygon to the output file: a flat white polygon on black with a coloured border on each edge. Edges with the same border colour meet in the tiling, and a black tick marks edge 0. This command writes the mask of `14a`:

```sh
escher render-masks '*732' --wythoff 010 --arrangement 14a -o heptagon.png
```

![A white heptagon on black, with a coloured border on each edge and a short black tick across the middle of the red edge at the left.](https://raw.githubusercontent.com/g-whiz/escher/main/docs/images/heptagon.png)

Paint any picture over the mask in an image editor. Nothing inside the polygon has to be symmetric. Then pass the painted file to `escher render` as one `image:FILE` item. In an image drawn without `--model`, `--rotation`, or `--centre`, the picture is the same way up as you painted it at the centre of one polygon, and the other polygons show it turned or mirrored as the arrangement says. This command passes the unpainted mask instead, so the borders and the tick show how the heptagons meet:

```sh
escher render '*732' --wythoff 010 --arrangement 14a --colours 'image:heptagon.png' -o heptagon-tiling.png
```

![White heptagons fill the Poincare disk, each with the coloured borders and the tick of the mask, turned so that borders of the same colour meet across every edge.](https://raw.githubusercontent.com/g-whiz/escher/main/docs/images/heptagon-tiling.png)

An arrangement can also use several pictures of your own, named A, B, and so on, with each polygon showing one of them. After the arrangements with one picture, `escher info` lists those with two pictures, then three, and so on, up to at most the value of `--max-colours`, so a lower value shortens the listing. For some tilings it lists none with one or two pictures: for the triangles of `*732` with `100`, the first arrangements that it lists have three. Each line of an arrangement with several pictures gives its number of pictures and writes each edge after the letter of its picture, so `A0 and B0 turned` means that edge 0 of a polygon with picture A meets edge 0 of a neighbour that shows picture B turned. This command lists the arrangements of the squares of `*442` with one and two pictures:

```sh
escher info '*442' --wythoff 010 --max-colours 2
```

Among the lines that it prints are the count of the arrangements with two pictures and the checkerboard `16ab`, in which each edge of A meets the same edge of B:

```text
Arrangements with 2 pictures: 29
Arrangement: 16ab, 2 pictures, turned only, edges A0 and B0 turned, A1 and B1 turned, A2 and B2 turned, A3 and B3 turned
```

For an arrangement with several pictures, `escher render-masks` writes one mask for each picture, numbered from 0 as the masks of a colouring are. Each mask has its own tick on its own edge 0, and on these masks each border turns black near one end of its edge. The border colours match across the masks, so edges with the same colour meet in the tiling, also when they belong to two pictures. You can lay the masks edge to edge, with the black ends together, to paint pictures that continue across them. This command writes `square-0.png` for A and `square-1.png` for B:

```sh
escher render-masks '*442' --wythoff 010 --arrangement 16ab -o square.png
```

![A white square on black, with a coloured border on each edge, each black near one end, and a short black tick across the middle of the red edge at the left.](https://raw.githubusercontent.com/g-whiz/escher/main/docs/images/square-0.png)

![The same square turned half a turn, with the tick across the middle of the red edge at the right and each border black near its other end.](https://raw.githubusercontent.com/g-whiz/escher/main/docs/images/square-1.png)

Paint one picture over each mask, then pass the painted files to `escher render`. `--colours` takes one item for each picture, in the order A, B, and so on. This command passes the unpainted masks instead, so the borders show how the squares meet. The mask of B is the mask of A turned a half turn, except that each border is black near the other end of its edge:

```sh
escher render '*442' --wythoff 010 --arrangement 16ab --colours 'image:square-0.png,image:square-1.png' -o squares.png
```

![A grid of white squares whose coloured borders meet across every edge, with ticks on both sides of each red edge.](https://raw.githubusercontent.com/g-whiz/escher/main/docs/images/squares.png)

On a tiling with several kinds of polygon, such as the octagons and squares of `*442` with `111`, one arrangement puts pictures on the polygons of every kind, and every edge matches. The pictures of each kind are named by the position of their corner, in the order that `escher info` prints, followed by a letter, such as `2B`. To use them, list the arrangements with `escher info` and `--wythoff`, write the masks of one arrangement with `escher render-masks`, paint a picture over each mask, and pass the painted files to `escher render` with one `--colours` item for each picture, in the order of the picture names. This command lists the arrangements of the octagons and squares of `*442`:

```sh
escher info '*442' --wythoff 111
```

Among the lines that it prints are the count of the arrangements with the fewest pictures and the line of `8b`, in which no neighbour is mirrored. The octagons at corners 0 and 1 have the pictures `0A` and `1A`, and the squares at corner 2 have `2A` and `2B`. Each edge is written after its picture name, so `0A1 and 2A0 turned` means that edge 1 of `0A` meets edge 0 of `2A`:

```text
Arrangements: 3
Arrangement: 8b, 4 pictures, 0A of 8 sides, 1A of 8 sides, 2A to 2B of 4 sides, turned only, edges 0A0 and 1A1 turned, 0A1 and 2A0 turned, 0A2 and 1A3 turned, 0A3 and 2B2 turned, 0A4 and 1A5 turned, 0A5 and 2A2 turned, 0A6 and 1A7 turned, 0A7 and 2B0 turned, 1A0 and 2A1 turned, 1A2 and 2B3 turned, 1A4 and 2A3 turned, 1A6 and 2B1 turned
```

`escher render-masks` names each mask by its picture name, and draws every mask of the arrangement at one scale, so the edges of the octagons and of the squares have the same length in pixels. This command writes `tile-0A.png`, `tile-1A.png`, `tile-2A.png`, and `tile-2B.png`:

```sh
escher render-masks '*442' --wythoff 111 --arrangement 8b -o tile.png
```

![A white octagon on black, with a coloured border on each edge and a short black tick across the middle of the red edge at the upper left.](https://raw.githubusercontent.com/g-whiz/escher/main/docs/images/tile-0A.png)

![A second white octagon with other border colours and the tick across the middle of the blue edge at the bottom.](https://raw.githubusercontent.com/g-whiz/escher/main/docs/images/tile-1A.png)

![A smaller white square in the middle of the black image, with a coloured border on each edge and the tick across the middle of the orange edge at the right.](https://raw.githubusercontent.com/g-whiz/escher/main/docs/images/tile-2A.png)

![The same smaller square with other border colours and the tick across the middle of the blue edge at the bottom.](https://raw.githubusercontent.com/g-whiz/escher/main/docs/images/tile-2B.png)

This command passes the four unpainted masks in the order of the picture names, so the borders show how the octagons and squares meet:

```sh
escher render '*442' --wythoff 111 --arrangement 8b --colours 'image:tile-0A.png,image:tile-1A.png,image:tile-2A.png,image:tile-2B.png' -o tiles.png
```

![White octagons and squares tile the plane, with coloured borders that meet across every edge.](https://raw.githubusercontent.com/g-whiz/escher/main/docs/images/tiles.png)

`escher info` prints one `Parameter` line for each shape parameter of a signature. For `*2222`, the line is:

```text
Parameter: aspect, range 0.125 to 8, default 1
```

`--set` sets a shape parameter as `NAME=VALUE`. This command draws `*2222` with rectangles whose sides are in the ratio 1.618:

```sh
escher render '*2222' --set aspect=1.618 -o rectangles.png
```

![A checkerboard of teal and sand rectangles, each 1.618 times as wide as it is tall.](https://raw.githubusercontent.com/g-whiz/escher/main/docs/images/rectangles.png)

A hyperbolic reflection polygon has one length parameter for each corner beyond three. This command lengthens the one slice of `*3333` from its default of 1.317, which changes the shape of each tile:

```sh
escher render '*3333' --set slice1.length=2.5 -o polygon.png
```

![Quadrilaterals in the Poincare disk, stretched into long bands.](https://raw.githubusercontent.com/g-whiz/escher/main/docs/images/polygon.png)

A spherical signature renders as a ball with Phong shading. `--rotation` turns the ball by three angles in degrees, `YAW,PITCH,ROLL`. This command turns the ball of `*532` 20 degrees to the right and 35 degrees up:

```sh
escher render '*532' --rotation 20,35,0 -o ball.png
```

![A shaded ball covered in teal and sand triangles, with a highlight at the upper left.](https://raw.githubusercontent.com/g-whiz/escher/main/docs/images/ball.png)

`escher render --help` lists the other options, which set the border width and colour, the background, the samples in each pixel, the number of threads, and the light and shading of the ball.

## Supported Signatures

`escher info` reports on any valid signature. `escher render` draws a signature only when Escher builds its fundamental domain, which the `Domain` line of `escher info` shows. This table lists the signatures with a fundamental domain:

| Geometry | Supported | Not supported yet |
| --- | --- | --- |
| Euclidean | All 17 wallpaper groups, such as `*632`, `o`, and `22x` | Friezes, which have an infinite order, such as `*22(inf)` |
| Spherical | Every spherical signature, such as `*532`, `3*2`, `5x`, and `1`, with orders up to 100, and up to 50 for `2*n` | Orders above these limits |
| Hyperbolic | Compact reflection triangles `*pqr` and their rotation signatures `pqr`, such as `*732` and `732`, and compact reflection polygons `*p1...pn` with 4 to 8 corners and their rotation signatures `p1...pn`, such as `*3333` and `3333`, with orders up to 100 | Every other hyperbolic signature, such as `3*4`, signatures with an infinite order, and signatures with more than 8 orders |

These signatures take shape parameters through `--set`:

- `o` and `2222` take `aspect` and `skew`.
- `*2222`, `**`, `xx`, `*x`, `22*`, `22x`, and `2*22` take `aspect`.
- A reflection polygon `*p1...pn` takes one length for each corner beyond three. Its rotation signature takes none.

## Documentation

The [command-line design](https://github.com/g-whiz/escher/blob/main/docs/design/cli.md) describes every command, option, output line, and exit status of `escher`. The [design documents](https://github.com/g-whiz/escher/tree/main/docs/design) describe each crate, the architecture, the plan, and the roadmap. The [research documents](https://github.com/g-whiz/escher/tree/main/docs/research) hold the mathematics behind the code, with its sources. Contributors read [AGENTS.md](https://github.com/g-whiz/escher/blob/main/AGENTS.md) for the rules of the repository.

## Licence

Escher is licensed under the GNU General Public License, version 3 or later, `GPL-3.0-or-later`. The [LICENSE](https://github.com/g-whiz/escher/blob/main/LICENSE) file holds the text.
