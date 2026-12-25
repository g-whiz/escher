//! Draws the window of Escher with pictures on its tiles into a PNG file, in
//! memory, with the renderer of the program and without a desktop.

use core::f64::consts::{FRAC_1_SQRT_2, PI};
use std::path::Path;
use std::rc::Rc;
use std::time::{Duration, Instant};

use escher_gui::{App, MainWindow};
use escher_render::encode_png;
use i_slint_backend_testing::{AccessibleRole, ElementHandle};
use slint::platform::software_renderer::{MinimalSoftwareWindow, RepaintBufferType};
use slint::platform::{
    Key, Platform, PointerEventButton, WindowAdapter, WindowEvent, set_platform,
    update_timers_and_animations,
};
use slint::{ComponentHandle as _, LogicalPosition, PhysicalSize, PlatformError, SharedString};

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

const SIGNATURE: &str = "433";
const SIZE: PhysicalSize = PhysicalSize::new(1240, 820);
const SKY: [u8; 3] = [22, 45, 72];
const BEAK: [u8; 3] = [240, 150, 40];
const BIRDS: [(&str, [[u8; 3]; 3]); 4] = [
    (
        "red bird.png",
        [[196, 52, 48], [142, 28, 40], [240, 128, 104]],
    ),
    (
        "gold bird.png",
        [[238, 178, 52], [200, 122, 24], [252, 222, 140]],
    ),
    (
        "teal bird.png",
        [[44, 160, 152], [20, 108, 116], [140, 214, 200]],
    ),
    (
        "white bird.png",
        [[238, 232, 218], [178, 176, 180], [255, 253, 246]],
    ),
];
const SIDE: u32 = 512;
const GRID: u32 = 4;
const SETTLED: Duration = Duration::from_secs(2);
const PATIENCE: Duration = Duration::from_secs(120);

struct Offscreen(Rc<MinimalSoftwareWindow>);

impl Platform for Offscreen {
    fn create_window_adapter(&self) -> core::result::Result<Rc<dyn WindowAdapter>, PlatformError> {
        Ok(Rc::<MinimalSoftwareWindow>::clone(&self.0))
    }
}

fn main() -> Result<()> {
    let output = std::env::args_os().nth(1);
    let output = output.ok_or("usage: window_image <OUTPUT>")?;
    let output = std::path::absolute(output)?;
    let folder = std::env::temp_dir().join(format!("escher-window-image-{}", std::process::id()));
    std::fs::create_dir(&folder)?;
    let drawn = open_and_draw(&folder);
    std::env::set_current_dir(std::env::temp_dir())?;
    std::fs::remove_dir_all(folder)?;
    std::fs::write(output, drawn?)?;
    Ok(())
}

fn open_and_draw(folder: &Path) -> Result<Vec<u8>> {
    std::env::set_current_dir(folder)?;
    for (name, colours) in BIRDS {
        std::fs::write(name, bird(colours)?)?;
    }
    let screen = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
    screen.set_size(SIZE);
    set_platform(Box::new(Offscreen(screen)))?;
    let app = App::new(Some(folder.join("recovery")))?;
    app.window().show()?;
    let drawn = draw(app.window());
    app.close();
    drawn
}

fn draw(window: &MainWindow) -> Result<Vec<u8>> {
    settle(window)?;
    enter(window, "Signature", SIGNATURE)?;
    settle(window)?;
    for button in ["Tiles", "4 colours", "Colouring 4a", "Close"] {
        click(window, button)?;
        settle(window)?;
    }
    for (letter, (name, _)) in ["A", "B", "C", "D"].into_iter().zip(BIRDS).rev() {
        click(window, &format!("Tile {letter}"))?;
        settle(window)?;
        enter(window, "Path of a picture", name)?;
        settle(window)?;
    }
    click(window, "Tiling")?;
    settle(window)?;
    let drawn = window.window().take_snapshot()?;
    let bytes = drawn
        .as_slice()
        .iter()
        .flat_map(|pixel| [pixel.r, pixel.g, pixel.b]);
    let pixels: Vec<u8> = bytes.collect();
    let mut file = Vec::new();
    let mut encoder = png::Encoder::new(&mut file, drawn.width(), drawn.height());
    encoder.set_color(png::ColorType::Rgb);
    encoder.set_compression(png::Compression::High);
    encoder.set_filter(png::Filter::NoFilter);
    let mut writer = encoder.write_header()?;
    writer.write_image_data(&pixels)?;
    writer.finish()?;
    Ok(file)
}

fn settle(window: &MainWindow) -> Result<()> {
    let start = Instant::now();
    let mut changed = start;
    let mut last = Vec::new();
    while changed.elapsed() < SETTLED {
        if start.elapsed() > PATIENCE {
            return Err("the window does not come to rest".into());
        }
        std::thread::sleep(Duration::from_millis(50));
        window.invoke_news_arrived();
        update_timers_and_animations();
        let now = window.window().take_snapshot()?.as_bytes().to_vec();
        if now != last {
            last = now;
            changed = Instant::now();
        }
    }
    Ok(())
}

fn element(window: &MainWindow, label: &str) -> Result<ElementHandle> {
    let mut found = ElementHandle::find_by_accessible_label(window, label);
    found
        .find(|element| element.accessible_role() != Some(AccessibleRole::None))
        .ok_or_else(|| format!("the window has no element {label}").into())
}

fn click(window: &MainWindow, label: &str) -> Result<()> {
    click_at(window, label, 0.5)
}

fn click_at(window: &MainWindow, label: &str, share: f32) -> Result<()> {
    let element = element(window, label)?;
    let (corner, size) = (element.absolute_position(), element.size());
    let position = LogicalPosition::new(
        corner.x + share * size.width,
        corner.y + share * size.height,
    );
    let button = PointerEventButton::Left;
    let window = window.window();
    window.dispatch_event(WindowEvent::PointerPressed { position, button });
    window.dispatch_event(WindowEvent::PointerReleased { position, button });
    window.dispatch_event(WindowEvent::PointerExited);
    Ok(())
}

fn enter(window: &MainWindow, field: &str, text: &str) -> Result<()> {
    click(window, field)?;
    element(window, field)?.set_accessible_value(text);
    let text = SharedString::from(Key::Return);
    let pressed = WindowEvent::KeyPressed { text: text.clone() };
    let released = WindowEvent::KeyReleased { text };
    window.window().dispatch_event(pressed);
    window.window().dispatch_event(released);
    click_at(window, "Tiling", 0.01)
}

fn bird(colours: [[u8; 3]; 3]) -> Result<Vec<u8>> {
    let place = |pixel: u32, step: u32| {
        (f64::from(pixel) + (f64::from(step) + 0.5) / f64::from(GRID)) / f64::from(SIDE) - 0.503
    };
    let mut pixels = Vec::new();
    for (row, column) in (0..SIDE).flat_map(|row| (0..SIDE).map(move |column| (row, column))) {
        let mut sums = [0_u32; 3];
        for (down, across) in (0..GRID).flat_map(|down| (0..GRID).map(move |a| (down, a))) {
            let (x, y) = (place(column, across), place(row, down));
            let sample = feather(
                (x - y).abs() * FRAC_1_SQRT_2,
                (x + y) * FRAC_1_SQRT_2,
                colours,
            );
            for (sum, channel) in sums.iter_mut().zip(sample) {
                *sum += u32::from(channel);
            }
        }
        for sum in sums {
            pixels.push(u8::try_from(sum / (GRID * GRID))?);
        }
    }
    Ok(encode_png(SIDE, SIDE, &pixels)?)
}

fn feather(out: f64, back: f64, [plain, dark, light]: [[u8; 3]; 3]) -> [u8; 3] {
    let span = out / 0.62;
    let front = (-0.175 - 0.03 * (8.0 * out).sin()).max(0.494 * out - 0.288);
    let quill = 6.0 * span;
    let scallop = 0.022 * (PI * quill).sin().abs() * (1.0 - span).max(0.0).powf(0.3);
    let rear = 0.19 * (1.0 - span.powf(1.6)) + scallop;
    let depth = (back - front) / (rear - front);
    let tail = 0.03 + 0.3 * (back - 0.2);
    if out.hypot(back + 0.225) < 0.05 {
        let is_eye = (out - 0.024).hypot(back + 0.238) < 0.01;
        if is_eye { SKY } else { light }
    } else if back < -0.25 && back > -0.31 + 2.2 * out {
        BEAK
    } else if (out / 0.062).hypot((back + 0.01) / 0.24) < 1.0 {
        light
    } else if span < 1.0 && (0.0..1.0).contains(&depth) {
        let is_gap = (quill - quill.round()).abs() < 0.05;
        if depth < 0.34 {
            dark
        } else if depth < 0.4 || is_gap {
            light
        } else {
            plain
        }
    } else if (0.17..0.36 + 0.75 * out).contains(&back) && out < tail {
        dark
    } else {
        SKY
    }
}
