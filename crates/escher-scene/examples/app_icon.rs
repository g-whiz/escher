//! Draws the icon of Escher, three birds on the tiling `(12)33`, into a folder
//! as PNG files, a Windows icon file, and a macOS icon file.

use core::f64::consts::PI;
use std::path::Path;

use escher_domain::FundamentalDomain;
use escher_group::SearchBudget;
use escher_render::{Image, Masks, Paint, RenderOptions, Renderer};
use escher_scene::{ChosenColouring, ColouringChoice};

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;
type Rgb = [u8; 3];

const SIGNATURE: &str = "(12)33";
const COLOURING: &str = "3a";
const CENTRE: u32 = 2;
const GROUND: Rgb = [31, 79, 196];
const BIRDS: [Bird; 3] = [
    Bird {
        plain: [255, 90, 78],
        accent: [255, 160, 140],
    },
    Bird {
        plain: [255, 192, 46],
        accent: [255, 148, 32],
    },
    Bird {
        plain: [255, 246, 226],
        accent: [169, 220, 255],
    },
];
const MASK_SIDE: u32 = 1024;
const BIRD_SIDE: u32 = 2048;
const FULL: u32 = 1024;
const GRID: u32 = 4;
const RADIUS: f64 = 0.93;
const REACH: f64 = 0.52;

const SHORTEST_RUN: usize = 3;
const LONGEST_RUN: usize = 130;
const RUN_CODE: usize = 125;
const LONGEST_LITERAL: usize = 128;

const FILES: [u32; 8] = [16, 24, 32, 48, 64, 128, 256, 512];
const WINDOWS: [u32; 7] = [16, 24, 32, 48, 64, 128, 256];
const MACOS_RAW: [([u8; 4], u32); 2] = [(*b"ic04", 16), (*b"ic05", 32)];
const MACOS_PNG: [([u8; 4], u32); 8] = [
    (*b"ic11", 32),
    (*b"ic12", 64),
    (*b"ic07", 128),
    (*b"ic13", 256),
    (*b"ic08", 256),
    (*b"ic14", 512),
    (*b"ic09", 512),
    (*b"ic10", 1024),
];

struct Bird {
    plain: Rgb,
    accent: Rgb,
}

struct Canvas {
    side: u32,
    linear_premultiplied: Vec<[f64; 4]>,
}

fn main() -> Result<()> {
    let folder = std::env::args_os().nth(1);
    let folder = folder.ok_or("usage: app_icon <FOLDER>")?;
    let folder = Path::new(&folder);
    let icon = draw()?;
    for side in FILES {
        let file = png_file(side, &icon.reduced(side).bytes())?;
        std::fs::write(folder.join(format!("{side}.png")), file)?;
    }
    std::fs::write(folder.join("escher.ico"), windows_file(&icon)?)?;
    std::fs::write(folder.join("escher.icns"), macos_file(&icon)?)?;
    Ok(())
}

fn draw() -> Result<Canvas> {
    let domain = FundamentalDomain::build(&SIGNATURE.parse()?)?;
    let choice = ColouringChoice::Id(COLOURING.parse()?);
    let colouring = ChosenColouring::from(choice);
    let (head, tail) = ends_of_tile(&domain, colouring.clone())?;
    let paints = BIRDS
        .iter()
        .map(|bird| {
            let texels = bird.texels(head, tail);
            Ok(Paint::Image(Image::from_rgba8(
                BIRD_SIDE, BIRD_SIDE, &texels,
            )?))
        })
        .collect::<Result<Vec<_>>>()?;
    let fill = colouring.fill(&domain, paints, SearchBudget::DEFAULT)?;
    let side = FULL * GRID;
    let options = RenderOptions::builder(fill)
        .size(side, side)
        .samples(1)
        .border_width(0.0)
        .centre(CENTRE)
        .build()?;
    let (tiling, _) = Renderer::new(&domain, options)?.render();
    Ok(Canvas::disk_of(side, tiling.as_chunks().0))
}

fn ends_of_tile(
    domain: &FundamentalDomain,
    colouring: ChosenColouring,
) -> Result<([f64; 2], [f64; 2])> {
    let colouring = colouring.resolve(domain, SearchBudget::DEFAULT)?;
    let mask = Masks::new(domain, &colouring)?.render(0, MASK_SIDE, MASK_SIDE)?;
    let pixels = mask.as_chunks::<3>().0;
    let places = (0..MASK_SIDE).flat_map(|row| (0..MASK_SIDE).map(move |column| [column, row]));
    let inside: Vec<[f64; 2]> = places
        .zip(pixels)
        .filter(|(_, pixel)| **pixel == [255; 3])
        .map(|(place, _)| place.map(|at| centre_of(at, MASK_SIDE)))
        .collect();
    let farthest = |across: f64, down: f64| {
        let reach = |place: &[f64; 2]| place[0] * across + place[1] * down;
        inside
            .iter()
            .copied()
            .max_by(|first, second| reach(first).total_cmp(&reach(second)))
            .ok_or("the mask has no tile")
    };
    Ok((farthest(-1.0, -0.3)?, farthest(1.0, 0.2)?))
}

fn centre_of(pixel: u32, side: u32) -> f64 {
    (f64::from(pixel) + 0.5) / f64::from(side)
}

impl Bird {
    fn texels(&self, head: [f64; 2], tail: [f64; 2]) -> Vec<u8> {
        let (across, down) = (tail[0] - head[0], tail[1] - head[1]);
        let square = across * across + down * down;
        let mut texels = Vec::new();
        for row in 0..BIRD_SIDE {
            for column in 0..BIRD_SIDE {
                let x = centre_of(column, BIRD_SIDE) - head[0];
                let y = centre_of(row, BIRD_SIDE) - head[1];
                let back = (x * across + y * down) / square;
                let out = (x * down - y * across).abs() / square;
                let [red, green, blue] = self.colour(back, out);
                texels.extend([red, green, blue, 255]);
            }
        }
        texels
    }

    fn colour(&self, back: f64, out: f64) -> Rgb {
        let span = (out / 0.40).min(1.0);
        let front = 0.12 + 0.03 * span;
        let rear = 0.165 + 0.36 * (1.0 - span.powf(1.4));
        let is_eye = (out - 0.034).hypot(back - 0.105) < 0.013;
        let is_head = out.hypot(back - 0.115) < 0.075;
        let is_body = (out / 0.085).hypot((back - 0.35) / 0.30) < 1.0;
        let is_wing = out < 0.40 && back > front && back < rear;
        let is_band = is_wing && back > front + 0.6 * (rear - front) && out > 0.05;
        let is_tail = back > 0.54 && back < 0.76 + 0.9 * out && out < 0.03 + 0.28 * (back - 0.54);
        let is_beak = back > 0.015 && back < 0.09 && out < 0.55 * (back - 0.015);
        if is_eye {
            GROUND
        } else if is_head || is_body {
            self.plain
        } else if is_band {
            self.accent
        } else if is_wing {
            self.plain
        } else if is_tail || is_beak {
            self.accent
        } else {
            GROUND
        }
    }
}

impl Canvas {
    fn disk_of(side: u32, tiling: &[Rgb]) -> Self {
        let from_middle = |pixel: u32| 2.0 * centre_of(pixel, side) - 1.0;
        let source = |pixel: u32| {
            let share = f64::midpoint(from_middle(pixel) / RADIUS * REACH, 1.0);
            whole(share * f64::from(side))
        };
        let samples = f64::from(GRID * GRID);
        let mut pixels = Vec::new();
        for (row, column) in (0..FULL).flat_map(|row| (0..FULL).map(move |column| (row, column))) {
            let mut sum = [0.0; 4];
            for (down, across) in (0..GRID).flat_map(|down| (0..GRID).map(move |a| (down, a))) {
                let (x, y) = (column * GRID + across, row * GRID + down);
                if from_middle(x).hypot(from_middle(y)) < RADIUS {
                    let [red, green, blue] = tiling[source(y) * whole(side.into()) + source(x)];
                    for (part, value) in sum.iter_mut().zip([red, green, blue].map(linear)) {
                        *part += value / samples;
                    }
                    sum[3] += 1.0 / samples;
                }
            }
            pixels.push(sum);
        }
        Self {
            side: FULL,
            linear_premultiplied: pixels,
        }
    }

    fn reduced(&self, side: u32) -> Self {
        if side == self.side {
            return Self {
                side,
                linear_premultiplied: self.linear_premultiplied.clone(),
            };
        }
        let weights: Vec<Vec<(usize, f64)>> = (0..side)
            .map(|pixel| lanczos(self.side, side, pixel))
            .collect();
        let old = whole(self.side.into());
        let mut lines = Vec::new();
        for row in &weights {
            for column in 0..old {
                lines.push(weighted(row, |place| {
                    self.linear_premultiplied[place * old + column]
                }));
            }
        }
        let mut pixels = Vec::new();
        for line in lines.chunks_exact(old) {
            for column in &weights {
                let pixel = weighted(column, |place| line[place]);
                pixels.push(pixel.map(|value| value.clamp(0.0, 1.0)));
            }
        }
        Self {
            side,
            linear_premultiplied: pixels,
        }
    }

    fn bytes(&self) -> Vec<[u8; 4]> {
        self.linear_premultiplied
            .iter()
            .map(|&[red, green, blue, alpha]| {
                if alpha < 1.0 / 512.0 {
                    return [0; 4];
                }
                let [red, green, blue] = [red, green, blue].map(|part| encoded(part / alpha));
                [red, green, blue, byte(alpha)]
            })
            .collect()
    }
}

fn weighted(weights: &[(usize, f64)], pixel: impl Fn(usize) -> [f64; 4]) -> [f64; 4] {
    let mut sum = [0.0; 4];
    for &(place, weight) in weights {
        for (part, value) in sum.iter_mut().zip(pixel(place)) {
            *part += weight * value;
        }
    }
    sum
}

fn lanczos(old: u32, new: u32, pixel: u32) -> Vec<(usize, f64)> {
    let scale = f64::from(old) / f64::from(new);
    let middle = (f64::from(pixel) + 0.5) * scale;
    let sinc = |x: f64| {
        if x == 0.0 {
            1.0
        } else {
            (PI * x).sin() / (PI * x)
        }
    };
    let found: Vec<(usize, f64)> = (0..old)
        .map(|place| (place, (f64::from(place) + 0.5 - middle) / scale))
        .filter(|(_, distance)| distance.abs() < 2.0)
        .map(|(place, distance)| (whole(place.into()), sinc(distance) * sinc(distance / 2.0)))
        .collect();
    let sum: f64 = found.iter().map(|(_, weight)| weight).sum();
    found
        .into_iter()
        .map(|(place, weight)| (place, weight / sum))
        .collect()
}

fn linear(value: u8) -> f64 {
    let value = f64::from(value) / 255.0;
    if value <= 0.04045 {
        value / 12.92
    } else {
        ((value + 0.055) / 1.055).powf(2.4)
    }
}

fn encoded(value: f64) -> u8 {
    byte(if value <= 0.003_130_8 {
        value * 12.92
    } else {
        1.055 * value.powf(1.0 / 2.4) - 0.055
    })
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "the value is clamped to the range of a byte before the conversion"
)]
fn byte(share: f64) -> u8 {
    (share.clamp(0.0, 1.0) * 255.0).round() as u8
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "every value is a place in an image or its side, and `as` rounds it down"
)]
fn whole(value: f64) -> usize {
    value as usize
}

fn png_file(side: u32, pixels: &[[u8; 4]]) -> Result<Vec<u8>> {
    let mut file = Vec::new();
    let mut encoder = png::Encoder::new(&mut file, side, side);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_source_srgb(png::SrgbRenderingIntent::Perceptual);
    encoder.set_compression(png::Compression::High);
    encoder.set_filter(png::Filter::NoFilter);
    let mut writer = encoder.write_header()?;
    writer.write_image_data(pixels.as_flattened())?;
    writer.finish()?;
    Ok(file)
}

fn windows_file(icon: &Canvas) -> Result<Vec<u8>> {
    let mut directory = Vec::new();
    let mut images = Vec::new();
    for part in [0, 1, u16::try_from(WINDOWS.len())?] {
        directory.extend(part.to_le_bytes());
    }
    let first = directory.len() + 16 * WINDOWS.len();
    for side in WINDOWS {
        let image = png_file(side, &icon.reduced(side).bytes())?;
        let stored_side = u8::try_from(side).unwrap_or(0);
        directory.extend([stored_side, stored_side, 0, 0, 1, 0, 32, 0]);
        directory.extend(u32::try_from(image.len())?.to_le_bytes());
        directory.extend(u32::try_from(first + images.len())?.to_le_bytes());
        images.extend(image);
    }
    directory.extend(images);
    Ok(directory)
}

fn macos_file(icon: &Canvas) -> Result<Vec<u8>> {
    let mut chunks = Vec::new();
    for (kind, side) in MACOS_RAW {
        let pixels = icon.reduced(side).bytes();
        let mut packed = b"ARGB".to_vec();
        for channel in [3, 0, 1, 2] {
            let values: Vec<u8> = pixels.iter().map(|pixel| pixel[channel]).collect();
            packed.extend(run_lengths(&values)?);
        }
        chunks.extend(macos_chunk(kind, &packed)?);
    }
    for (kind, side) in MACOS_PNG {
        let image = png_file(side, &icon.reduced(side).bytes())?;
        chunks.extend(macos_chunk(kind, &image)?);
    }
    macos_chunk(*b"icns", &chunks)
}

fn macos_chunk(kind: [u8; 4], content: &[u8]) -> Result<Vec<u8>> {
    let length = u32::try_from(content.len() + 8)?;
    Ok([&kind, length.to_be_bytes().as_slice(), content].concat())
}

fn run_lengths(values: &[u8]) -> Result<Vec<u8>> {
    let mut code = Vec::new();
    let mut literal: Vec<u8> = Vec::new();
    for run in values.chunk_by(|first, second| first == second) {
        for part in run.chunks(LONGEST_RUN) {
            if part.len() < SHORTEST_RUN {
                literal.extend(part);
            } else {
                push_literal(&mut code, &literal)?;
                literal.clear();
                code.extend([u8::try_from(part.len() + RUN_CODE)?, part[0]]);
            }
        }
    }
    push_literal(&mut code, &literal)?;
    Ok(code)
}

fn push_literal(code: &mut Vec<u8>, literal: &[u8]) -> Result<()> {
    for part in literal.chunks(LONGEST_LITERAL) {
        code.push(u8::try_from(part.len() - 1)?);
        code.extend(part);
    }
    Ok(())
}
