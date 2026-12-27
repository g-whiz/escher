# Escher

[![CI](https://github.com/g-whiz/escher/actions/workflows/ci.yml/badge.svg)](https://github.com/g-whiz/escher/actions/workflows/ci.yml)

Escher is an application for artists that makes symmetric tilings from your own pictures. You choose a symmetry, like those in some works of M. C. Escher, put your pictures on the tiles, and export the tiling as a PNG image. The tiling lies in the plane, on a ball, or in the hyperbolic plane, where the tiles shrink toward the edge of a disk.

![The window of Escher, with red, gold, teal, and white birds on the tiles of a hyperbolic tiling and one tile outlined.](https://raw.githubusercontent.com/g-whiz/escher/main/docs/images/window.png)

## Status

Version 1.0.0 is the first release of Escher. Automated tests start it on Linux, macOS, and Windows, but nobody has tried the download by hand on macOS or Windows yet, or the menu entry on Linux. The commands, options, and output of the command-line tool can change in a later version. The library crates are not published.

## Requirements

Escher is built for these systems:

- Linux on an Intel or AMD processor (x86_64), with glibc 2.35 or later, such as Ubuntu 22.04, and a Wayland or X11 desktop.
- macOS 11 or later on a Mac with Apple silicon, such as an M1. It does not run on an Intel Mac.
- Windows 10 or later on an Intel or AMD processor (x86_64).

There is no download for Linux on an ARM processor. Escher draws on the CPU and needs no GPU.

## Getting Started

### Downloading Escher

Open the [releases page](https://github.com/g-whiz/escher/releases), and download the file for your computer from the list `Assets` of the newest version:

| Computer | File |
| --- | --- |
| Linux | `escher-1.0.0-x86_64-unknown-linux-gnu.tar.gz` |
| Mac with Apple silicon | `escher-1.0.0-aarch64-apple-darwin.tar.gz` |
| Windows | `escher-1.0.0-x86_64-pc-windows-msvc.zip` |

Each file holds the window application, the [command-line tool](#command-line-tool), and the licence texts. Escher needs no installer.

### Opening Escher on Linux

Open a terminal, and run these commands to unpack Escher and open its window. The first one goes to the folder with the download, so change it if your browser saves files elsewhere:

```sh
cd ~/Downloads
tar -xzf escher-1.0.0-x86_64-unknown-linux-gnu.tar.gz
cd escher-1.0.0-x86_64-unknown-linux-gnu
./escher-gui
```

To add Escher with its icon to the menu of your desktop, close the window and run these commands in the same terminal. On a Wayland desktop, the window also needs them to show the icon:

```sh
mkdir -p ~/.local/bin
cp escher escher-gui ~/.local/bin/
cp -r share ~/.local/
```

Then log out and in again. The entry works only when `~/.local/bin` is on your `PATH`.

### Opening Escher on macOS

1. Double-click the download to unpack it, unless your browser has already done so, and open the new folder.
2. Double-click `Escher`, not `escher`, which is the command-line tool.

macOS can refuse to open a program that it does not know yet. If you downloaded Escher from the releases page above and want to open it anyway, open the privacy and security settings of your Mac after the first try, and click `Open Anyway`. The [instructions from Apple](https://support.apple.com/en-us/102445) show each step.

On macOS, press Cmd where this README says Ctrl.

### Opening Escher on Windows

1. Right-click the download, choose `Extract All`, and open the new folder, and the one inside it if there is one.
2. Double-click `escher-gui`, not `escher`, which is the command-line tool.

Windows can also warn about a program that it does not know yet. If you downloaded Escher from the releases page above and want to open it anyway, choose `Run anyway`. If the warning shows no such button, look for it under `More info`. On Windows 11, [Smart App Control](https://learn.microsoft.com/en-us/windows/apps/develop/smart-app-control/overview) can block such a program.

### Making Your First Tiling

The window opens with a hyperbolic tiling. To put your own picture on it and save the result as an image:

1. Click `Open picture for A` on the right, and choose a PNG or JPEG file. If no file dialog appears, type the path of the file in the field below the button and press Enter. Your picture appears on every tile with the letter A. The other tiles have the letter B and keep a plain colour until you give B a picture too.
2. Click one of the tiles with your picture. An outline marks it. Drag the tile to move the picture, or hold Ctrl and turn the mouse wheel to resize it.
3. Click `Export` above the tiling. Click `Choose file`, or type a path in an existing folder, such as `~/tiling.png`, where `~` stands for your home folder.
4. Click `Export image`.

### Checking the Download

This step is optional. It shows whether the download is complete and unchanged. Download the file with the same name and the ending `.sha256` into the same folder, and run the command for your system in a terminal there.

On Linux, this command prints `OK` after the name of the file:

```sh
sha256sum --check escher-1.0.0-x86_64-unknown-linux-gnu.tar.gz.sha256
```

On macOS, this command does the same:

```sh
shasum -a 256 --check escher-1.0.0-aarch64-apple-darwin.tar.gz.sha256
```

On Windows, this PowerShell command prints a long code, which has to match the one in the `.sha256` file. Capital and small letters count as the same:

```powershell
Get-FileHash escher-1.0.0-x86_64-pc-windows-msvc.zip
```

### Building From Source

You can also build Escher yourself. On Linux, this needs Rust 1.99 or later, which [rustup](https://rustup.rs) installs, and Git, a C compiler, `pkg-config`, and the development files of fontconfig. On Ubuntu, these are in the packages `git`, `build-essential`, `pkg-config`, and `libfontconfig1-dev`. On a Mac with Apple silicon and on Windows, it needs Rust, Git, and the usual developer tools of the system.

In a terminal, in the folder where you want the source code, run these commands to download it, build it, and open the window:

```sh
git clone https://github.com/g-whiz/escher.git
cd escher
cargo run --release -p escher-gui
```

The first build downloads other packages, takes about 7 minutes on a fast computer, and needs about 2 GB of disk space.

## Using the Window

### Choosing a Symmetry

Click `Plane`, `Sphere`, or `Hyperbolic` on the left, and then one of the small images below. A red mark on a small image, such as that of `*55`, means that the symmetry takes plain colours only.

Each symmetry has a short name in Conway's orbifold notation, its signature, such as `*642`. You can also type a signature in the field above the images and press Enter. [Supported Signatures](#supported-signatures) lists the ones that Escher draws.

The list `Mouse and keys` in the window shows how to move, turn, and zoom the tiling. After a click on the tiling, these keys work too:

| Key | Effect |
| --- | --- |
| Arrow keys | Move the picture of the outlined tile, or the view when no picture is outlined |
| `+` and `-` | Zoom |
| `[` and `]` | Turn the view |
| Home | Go back to the first view |
| Escape | Stop editing the outlined tile |

### Placing Pictures

All tiles with the same letter show the same picture. Click a tile to choose its letter, then open a picture in the panel on the right, and place it with the mouse. For exact work, use the outline that the panel shows over the whole picture: drag it, or type values below it.

Escher reads PNG and JPEG files with up to 16384 pixels on each side and 67 million pixels in total. It does not read images with 16 bits for each colour channel, so save such an image with 8 bits first.

The colours at the bottom of the panel, or `More`, give the tiles of a letter a plain colour. This colour also shows where a picture is transparent or does not cover the tile.

### Filling Whole Polygons

Several tiles together can form a larger polygon that shows one picture. Click `Tiles` above the tiling, and choose the polygons under `Tiling`. For `*642`, `Basic tiles` stands for the triangles that you see first, and `Hexagons {6,4}` for hexagons made of them. Some symmetries have no such list.

Entries such as `Hexagons and squares` mix several kinds of polygon. Under `Fill with`, `Pictures` gives each kind pictures of its own, and `Plain colours` one colour.

### Painting Over a Mask

A mask is a template in the exact shape of a tile, for painting a picture in another program.

1. Choose the symmetry, the tiles, the pattern, and the shape first, because the masks belong to them.
2. Click `Export` above the tiling, and choose `Masks` under `Contents`.
3. Click `Choose file`, or type a path such as `~/mask.png`. Then click `Export masks`. Escher writes one mask for each letter, such as `mask-A.png` and `mask-B.png`.
4. Paint over the whole tile in each mask, and beyond its outline by at least the width of the coloured borders. The black ends of the coloured borders and the short black tick on a larger polygon belong to the tile, so paint over them too. Edges that meet in the tiling have the same border colour, and their black ends meet. Upright pictures on polygons (see below) have plain grey borders instead, because their edges do not match. Do not crop or stretch the image.
5. Open each painted file as the picture of its letter. If you had moved, resized, or turned the earlier picture of that letter, click `Reset` in the panel on the right.

Three limits hold for masks:

- Most masks of the basic tiles of a hyperbolic symmetry from an earlier version of Escher no longer fit, so export them again.
- In a hyperbolic symmetry without a star and with a large number, such as `(40)222`, the colours that you paint do not quite meet close to the sharpest corner of a tile, where a tiny part of the picture covers much of the tile.
- For a mixture of polygons, use the masks of the window and not those of the command-line tool, in which a smaller polygon fills only the middle.

### Choosing a Pattern

A pattern spreads the colours or pictures over the tiles. The window calls it a colouring.

1. Click `Tiles` above the tiling.
2. Click a number of colours or, for polygons, a number of pictures. Below each number stands how many patterns it has.
3. Click the small image of a pattern. Your colours and pictures stay with their letters.

A greyed number has no pattern, and `too many` means that Escher cannot list them. When a number shows nothing below it, click it to search its patterns.

For polygons, the first number has one pattern: `One for all` puts the same picture on every polygon, and `One for each kind` gives each kind of polygon its own. With more pictures, Escher lists only the patterns in which equal pictures never touch. When you click a pattern, its pictures stand as upright as their polygons allow.

Once a polygon shows a picture, the list `Turn of the pictures` can appear above the small images. `Upright` is the first choice. `Turn 1`, `Turn 2`, and so on keep the pattern but turn the pictures so that their edges match. In a turn named `some pictures mirrored`, some of them are mirror images. Choose the turn before you export the masks, because each turn has its own masks.

In a hyperbolic tiling with many colours, some small images look alike, so click them to compare the patterns on the large tiling.

### Changing the Shape

For a symmetry whose tiles can change their shape, such as `*2222`, `o`, or `*3333`, the button `Shape` appears above the tiling. It opens sliders for the proportions and the slant of the tiles, or for the lengths in a hyperbolic tile. `Reset` in this panel brings back the first shape.

The pictures stay on their tiles, but a tile can then show another part of its picture. In the plane, the picture keeps its proportions. On the basic tiles of a hyperbolic tiling, the shapes in a picture keep their form, except right at the corners, and only their size changes from place to place.

### Changing the Look

Click `Look` above the tiling to change the width and colour of the borders, the background, and the shading of a ball. For a hyperbolic tiling, the list `Model` beside the buttons shows the hyperbolic plane in another way, such as a band, a half-plane, or a ring.

For a ring, choose how often the pattern repeats around it and, when there are several, its layout. Drag to turn the ring. When the colours or pictures do not match where the ring closes, the old picture turns pale and a hint says what to try.

`Undo` and `Redo` above the tiling, or Ctrl+Z and Ctrl+Shift+Z, take back changes and restore them.

### Saving Your Work

A project keeps your work, so that you can continue it another day. Click `Project` above the tiling for its buttons, or use these keys:

| Key | Effect |
| --- | --- |
| Ctrl+S | Save the project |
| Ctrl+Shift+S | Save it as a new file |
| Ctrl+O | Open a project |
| Ctrl+N | Start a new project |

If no file dialog appears, type the path in the field of the panel, such as `~/fish.escher`, and click the button again. A star in the title of the window means that some changes are not saved.

A project is a single file that includes your pictures, so it opens on another computer without the original files. Later versions of Escher will still open the projects that you save with this one.

While you have unsaved changes, Escher also writes a recovery copy about once a minute, starting a minute after the first change. After a crash, it offers this copy at the next start. `Not now` keeps the copy for a later start. If it cannot recover a part of the work, it says so and keeps the copy.

> [!NOTE]
> The pictures in a project are exact copies of your files. A photo can contain hidden data, such as the place where it was taken, and anyone who gets the project can read that data.
>
> A recovery copy contains the same pictures. Escher removes it when you save or discard your changes. After a crash, it stays until you click `Delete`, or click `Recover` and then save or discard the work. To delete all recovery copies yourself, close every Escher window and delete this folder:
>
> - Linux: `.local/state/escher/recovery` in your home folder, by default.
> - macOS: `Library/Application Support/Escher/Recovery` in your home folder.
> - Windows: `%LOCALAPPDATA%\Escher\Recovery`, which you can type into the address bar of Explorer.

### Exporting an Image

Click `Export` above the tiling or press Ctrl+E, and choose `Image` under `Contents`. The image shows the tiling as it is in the window. You can choose its shape and its size, up to the same limits as for a picture that you open. If you type the path of an existing file, Escher asks before it replaces the file.

## Command-Line Tool

The command-line tool `escher` draws tilings from a terminal or a script. It is in the [download](#downloading-escher), beside the window application, and needs no desktop. To build it yourself instead, run this command in the root of a clone, which writes the tool to `target/release`:

```sh
cargo build --release -p escher-cli
```

It has three commands: `escher info` prints the properties of a signature, `escher render` draws its tiling, and `escher render-masks` writes masks. `escher --help` prints its help.

The commands below call the tool `escher`. For that, add the folder that holds it to your `PATH`. In that folder itself, you can write `./escher` instead, or `.\escher` in PowerShell on Windows.

This command writes the tiling of `*632` to `tiling.png`, 512 by 512 pixels, and replaces the file if it exists. A terminal can treat `*`, `(`, and `)` as special characters, so put a signature that contains any of them in single quotes. On Windows, the commands are meant for PowerShell, but nobody has tried them there yet:

```sh
escher render '*632' -o tiling.png
```

![Teal and sand triangles with black borders tile the plane, with twelve meeting at each centre of order 6.](https://raw.githubusercontent.com/g-whiz/escher/main/docs/images/tiling.png)

## Command-Line Examples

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

`--model` draws a hyperbolic signature in the upper half-plane, the band, the Klein disk, or the ring instead. This command draws `*732` in the band:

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

With `--wythoff`, you can also put pictures of your own on the polygons. `--arrangement upright` puts one picture on every polygon, or one on each kind of polygon, and turns each as near to upright as its polygon allows. `escher render-masks` then writes the mask of each picture, a flat white polygon on black with a grey border. This command writes the mask for the heptagons of `*732`:

```sh
escher render-masks '*732' --wythoff 010 --arrangement upright -o heptagon.png
```

![A white heptagon with a grey border on black.](https://raw.githubusercontent.com/g-whiz/escher/main/docs/images/heptagon.png)

Paint any picture over the mask in an image editor. Nothing inside the polygon has to be symmetric. Then pass the painted file to `escher render` as one `image:FILE` item. Here, a bird is painted over the mask. To run the next command, download [`bird.png`](https://raw.githubusercontent.com/g-whiz/escher/main/docs/images/bird.png) or use a picture of your own:

![A red bird with an orange beak stands on a cream background and faces right.](https://raw.githubusercontent.com/g-whiz/escher/main/docs/images/bird.png)

This command puts the bird on every heptagon:

```sh
escher render '*732' --wythoff 010 --arrangement upright --colours 'image:bird.png' -o heptagon-tiling.png
```

![A red bird stands on every cream heptagon of the Poincare disk, each turned as near to upright as its heptagon allows, and the birds shrink toward the boundary circle.](https://raw.githubusercontent.com/g-whiz/escher/main/docs/images/heptagon-tiling.png)

The edges of upright pictures usually do not match. For pictures that continue across the edges, choose an arrangement by its id. An arrangement is a rule for which edge of a polygon meets which edge of its neighbour, and whether the neighbour shows its picture turned or mirrored. With `--wythoff`, `escher info` lists the arrangements of the tiling. This command lists those of the heptagons of `*732`:

```sh
escher info '*732' --wythoff 010
```

After the properties and the counts, it prints a line for the upright pictures, the number of arrangements with one picture, and one line for each of them. Such a line pairs up the edges of a heptagon: `1 and 5 turned` means that edge 1 meets edge 5 of a neighbour that shows the picture turned, and `0 turned` means that edge 0 meets edge 0 of its neighbour. Edge 0 is the edge that the mask of an arrangement marks with a black tick, and the other edges are numbered counterclockwise from it:

```text
Arrangement: upright, edges not matched
Arrangements: 3 valid of 3
Arrangement: 14a, turned only, edges 0 turned, 1 and 5 turned, 2 turned, 3 and 4 turned, 6 turned
Arrangement: 14b, with mirrored neighbours, edges 0 turned, 1 and 4 turned, 2 and 3 mirrored, 5 and 6 turned
Arrangement: 14c, with mirrored neighbours, edges 0 turned, 1 and 3 mirrored, 2 and 6 mirrored, 4 and 5 turned
```

With such an id, `escher render-masks` gives each edge of the mask a coloured border. Edges with the same border colour meet in the tiling.

An arrangement can also use several pictures of your own, named A, B, and so on, with each polygon showing one of them. After the arrangements with one picture, `escher info` counts those with two pictures, then three, and so on, up to at most the value of `--max-colours`, so a lower value shortens the listing. With several pictures, it lists only the valid arrangements, in which equal pictures never touch. The count line gives their number and the number of all arrangements, so some ids are missing in the list. Some tilings need many pictures: for the squares of `*542` with `100`, the first valid arrangements have five.

Each line of an arrangement with several pictures gives its number of pictures and writes each edge after the letter of its picture, so `A0 and B0 turned` means that edge 0 of a polygon with picture A meets edge 0 of a neighbour that shows picture B turned. This command lists the arrangements of the squares of `*442` with one and two pictures:

```sh
escher info '*442' --wythoff 010 --max-colours 2
```

Among the lines that it prints are the count of the arrangements with two pictures and the checkerboard `16ab`, in which each edge of A meets the same edge of B:

```text
Arrangements with 2 pictures: 6 valid of 29
Arrangement: 16ab, 2 pictures, turned only, edges A0 and B0 turned, A1 and B1 turned, A2 and B2 turned, A3 and B3 turned
```

For an arrangement with several pictures, `escher render-masks` writes one mask for each picture, numbered from 0 as the masks of a colouring are. Each mask has its own tick on its own edge 0, and on these masks each border turns black near one end of its edge. The border colours match across the masks, so edges with the same colour meet in the tiling, also when they belong to two pictures. You can lay the masks edge to edge, with the black ends together, to paint pictures that continue across them. This command writes `square-0.png` for A and `square-1.png` for B:

```sh
escher render-masks '*442' --wythoff 010 --arrangement 16ab -o square.png
```

![A white square on black, with a coloured border on each edge, each black near one end, and a short black tick across the middle of the red edge at the left.](https://raw.githubusercontent.com/g-whiz/escher/main/docs/images/square-0.png)

![The same square turned half a turn, with the tick across the middle of the red edge at the right and each border black near its other end.](https://raw.githubusercontent.com/g-whiz/escher/main/docs/images/square-1.png)

Paint one picture over each mask, then pass the painted files to `escher render`. `--colours` takes one item for each picture, in the order A, B, and so on. This command passes the unpainted masks instead, so the borders show how the squares meet:

```sh
escher render '*442' --wythoff 010 --arrangement 16ab --colours 'image:square-0.png,image:square-1.png' -o squares.png
```

![A grid of white squares whose coloured borders meet across every edge, with ticks on both sides of each red edge.](https://raw.githubusercontent.com/g-whiz/escher/main/docs/images/squares.png)

To keep the pictures upright in the same pattern, write `upright:` before the id in both commands, such as `upright:16ab`. The masks then have plain grey borders.

On a tiling with several kinds of polygon, such as the octagons and squares of `*442` with `111`, one arrangement puts pictures on the polygons of every kind, and every edge matches. The pictures of each kind are named by the position of their corner, in the order that `escher info` prints, followed by a letter, such as `2B`. This command lists the arrangements of the octagons and squares of `*442`:

```sh
escher info '*442' --wythoff 111
```

Among the lines that it prints are the count of the arrangements with the fewest pictures and the line of `8b`, in which no neighbour is mirrored. The octagons at corners 0 and 1 have the pictures `0A` and `1A`, and the squares at corner 2 have `2A` and `2B`. Each edge is written after its picture name, so `0A1 and 2A0 turned` means that edge 1 of `0A` meets edge 0 of `2A`:

```text
Arrangements: 3 valid of 3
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

`escher render --help` lists the other options, which set the border width and colour, the background, the side and the repeats of a ring, the samples in each pixel, the number of threads, and the light and shading of the ball.

## Supported Signatures

`escher info` reports on any valid signature. The window and `escher render` draw a signature only when Escher builds its fundamental domain, which the `Domain` line of `escher info` shows. This table lists the signatures with a fundamental domain:

| Geometry | Supported | Not supported yet |
| --- | --- | --- |
| Euclidean | All 17 wallpaper groups, such as `*632`, `o`, and `22x` | Friezes, which have an infinite order, such as `*22(inf)` |
| Spherical | Every spherical signature, such as `*532`, `3*2`, `5x`, and `1`, with orders up to 100, and up to 50 for `2*n` | Orders above these limits |
| Hyperbolic | Compact reflection triangles `*pqr` and their rotation signatures `pqr`, such as `*732` and `732`, and compact reflection polygons `*p1...pn` with 4 to 8 corners and their rotation signatures `p1...pn`, such as `*3333` and `3333`, with orders up to 100 | Every other hyperbolic signature, such as `3*4`, signatures with an infinite order, and signatures with more than 8 orders |

These signatures take shape parameters, through `--set` or the sliders of the window:

- `o` and `2222` take `aspect` and `skew`.
- `*2222`, `**`, `xx`, `*x`, `22*`, `22x`, and `2*22` take `aspect`.
- A reflection polygon `*p1...pn` takes one length for each corner beyond three. Its rotation signature takes none.

## Crates

The workspace holds the window application, the command-line tool, seven libraries, and a test support crate. Every crate uses this README.

| Crate | Use it to |
| --- | --- |
| [escher-gui](https://github.com/g-whiz/escher/tree/main/crates/escher-gui) | Fill the tiles of a symmetry with your own pictures in a window, and export the tiling. |
| [escher-cli](https://github.com/g-whiz/escher/tree/main/crates/escher-cli) | Run the command-line tool `escher`, with its commands `info`, `render`, and `render-masks`. |
| [escher-project](https://github.com/g-whiz/escher/tree/main/crates/escher-project) | Save the symmetry, colours, pictures, and view of a tiling in a project file and read them back, as `escher-gui` does. |
| [escher-scene](https://github.com/g-whiz/escher/tree/main/crates/escher-scene) | Choose the default colours, colourings, and arrangements of a tiling and build its fills, in a program that lets a user pick them. |
| [escher-render](https://github.com/g-whiz/escher/tree/main/crates/escher-render) | Render the tiling of a fundamental domain into an image and encode it as a PNG file. |
| [escher-domain](https://github.com/g-whiz/escher/tree/main/crates/escher-domain) | Build and verify the fundamental domain of a signature and the side pairings of its group. |
| [escher-group](https://github.com/g-whiz/escher/tree/main/crates/escher-group) | Work with group presentations, run coset enumeration, and search for the colourings of a tiling. |
| [escher-signature](https://github.com/g-whiz/escher/tree/main/crates/escher-signature) | Parse an orbifold signature into its canonical form and classify it as spherical, Euclidean, or hyperbolic. |
| [escher-geometry](https://github.com/g-whiz/escher/tree/main/crates/escher-geometry) | Compute distances and isometries in the hyperbolic plane, in the Euclidean plane, and on the sphere. |
| [escher-reference](https://github.com/g-whiz/escher/tree/main/crates/escher-reference) | Compute high-precision reference values and generate signatures, for this project's own tests only. |

## Documentation

The [command-line design](https://github.com/g-whiz/escher/blob/main/docs/design/cli.md) describes every command, option, output line, and exit status of `escher`. The [design documents](https://github.com/g-whiz/escher/tree/main/docs/design) describe each crate, the architecture, the plan, and the roadmap. The [research documents](https://github.com/g-whiz/escher/tree/main/docs/research) hold the mathematics behind the code, with its sources. Contributors read [AGENTS.md](https://github.com/g-whiz/escher/blob/main/AGENTS.md) for the rules of the repository.

## Licence

Escher is licensed under the GNU General Public License, version 3 or later, `GPL-3.0-or-later`. The [LICENSE](https://github.com/g-whiz/escher/blob/main/LICENSE) file holds the text.
