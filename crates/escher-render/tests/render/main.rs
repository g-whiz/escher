//! Integration tests of `escher-render` through its public interface.

#[cfg(test)]
use escher_render::{
    BorderUnit, Colour, CosetFill, Fill, HyperbolicModel, Image, Masks, Paint, RenderOptions,
    RenderOptionsBuilder, Renderer, Shading, WholeFace, WholeFaceFill, Wythoff, WythoffFill,
    encode_png,
};

#[cfg(test)]
mod borders;
#[cfg(test)]
mod common;
#[cfg(test)]
mod encoding;
#[cfg(test)]
mod folds;
#[cfg(test)]
mod golden_images;
#[cfg(test)]
mod image_fills;
#[cfg(test)]
mod images;
#[cfg(test)]
mod jpeg_images;
#[cfg(test)]
mod locations;
#[cfg(test)]
mod masks;
#[cfg(test)]
mod placed_pictures;
#[cfg(test)]
mod properties;
#[cfg(test)]
mod reference;
#[cfg(test)]
mod ring;
#[cfg(test)]
mod seams;
#[cfg(test)]
mod triangle_map;
#[cfg(test)]
mod upright;
#[cfg(test)]
mod whole_faces;
#[cfg(test)]
mod wythoff;
