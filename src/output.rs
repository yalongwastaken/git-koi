//! Image and animation encoding; callers own destinations and publication.
//!
//! [`encode_png`] writes a still, [`encode_svg`] a vector document of the same pixels,
//! and [`encode_gif`] a behavior's loop. [`encode_preview_html`] shows the GIF and PNG
//! on GitHub's light and dark page colors.
//!
//! By default, each side of the pond is enlarged by [`STATIC_EXPORT_SCALE`]. The
//! `_scaled` encoders accept an [`ExportScale`] from 1 to 4. Choose 1 to export a
//! large pond at its native size.

use std::borrow::{Borrow, Cow};
use std::collections::BTreeMap;
use std::error::Error;
use std::fmt;
use std::str::FromStr;

use crate::motion::FRAMES_PER_SECOND;
use crate::pond::{PondSize, WholeNumberError, parse_whole_number};
use crate::render::{FRAME_HEIGHT_PIXELS, FRAME_WIDTH_PIXELS, KoiFrame};

/// By default, each native pixel becomes this many export pixels on each side.
pub const STATIC_EXPORT_SCALE: u32 = 2;
/// Width of the default pond at the default scale.
pub const STATIC_WIDTH_PIXELS: u32 = FRAME_WIDTH_PIXELS * STATIC_EXPORT_SCALE;
/// Height of the default pond at the default scale.
pub const STATIC_HEIGHT_PIXELS: u32 = FRAME_HEIGHT_PIXELS * STATIC_EXPORT_SCALE;

/// How many export pixels each native pixel becomes on each side, from
/// [`ExportScale::MIN`] through [`ExportScale::MAX`]. The default is
/// [`STATIC_EXPORT_SCALE`].
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ExportScale(u32);

impl ExportScale {
    /// The smallest scale: one export pixel per native pixel.
    pub const MIN: u32 = 1;
    /// The largest scale. Frames are scaled one at a time, but each scaled frame
    /// contains 16 times as many pixels at this scale as at scale 1.
    pub const MAX: u32 = 4;

    /// A scale of this many export pixels per native pixel on each side, from
    /// [`Self::MIN`] through [`Self::MAX`].
    pub fn new(pixels_per_native_pixel: u32) -> Result<Self, ExportScaleError> {
        if Self::is_within_range(pixels_per_native_pixel) {
            Ok(Self(pixels_per_native_pixel))
        } else {
            Err(ExportScaleError::OutOfRange(pixels_per_native_pixel))
        }
    }

    /// Export pixels per native pixel on each side.
    pub fn pixels_per_native_pixel(self) -> u32 {
        self.0
    }

    /// Whether a scale of this many export pixels per native pixel is from
    /// [`Self::MIN`] through [`Self::MAX`].
    const fn is_within_range(pixels_per_native_pixel: u32) -> bool {
        Self::MIN <= pixels_per_native_pixel && pixels_per_native_pixel <= Self::MAX
    }
}

// The default must be a scale `ExportScale::new` accepts.
const _: () = assert!(ExportScale::is_within_range(STATIC_EXPORT_SCALE));
// A GIF stores each side in 16 bits, so the largest pond at the largest scale must fit.
const _: () = assert!(PondSize::MAX_SIDE_PIXELS * ExportScale::MAX <= u16::MAX as u32);

impl Default for ExportScale {
    fn default() -> Self {
        Self(STATIC_EXPORT_SCALE)
    }
}

/// Read as a whole number, such as `1`.
impl FromStr for ExportScale {
    type Err = ExportScaleError;

    fn from_str(scale_text: &str) -> Result<Self, Self::Err> {
        match parse_whole_number(scale_text) {
            Ok(scale) => Self::new(scale),
            Err(WholeNumberError::Malformed) => {
                Err(ExportScaleError::Malformed(scale_text.to_owned()))
            }
            Err(WholeNumberError::Overflow) => {
                Err(ExportScaleError::Overflow(scale_text.to_owned()))
            }
        }
    }
}

/// Why an export scale was refused.
#[derive(Clone, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub enum ExportScaleError {
    /// The text is not a whole number; carries the text.
    Malformed(String),
    /// The whole number exceeds [`u32::MAX`]. Carries the scale as written.
    Overflow(String),
    /// The scale is below [`ExportScale::MIN`] or above [`ExportScale::MAX`]; carries it.
    OutOfRange(u32),
}

impl fmt::Display for ExportScaleError {
    fn fmt(&self, output_formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Malformed(scale_text) => {
                return write!(
                    output_formatter,
                    "export scale {scale_text:?} is not a whole number written in digits, such as {}",
                    ExportScale::default().pixels_per_native_pixel()
                );
            }
            Self::Overflow(scale_text) => write!(output_formatter, "export scale {scale_text}")?,
            Self::OutOfRange(pixels_per_native_pixel) => {
                write!(output_formatter, "export scale {pixels_per_native_pixel}")?
            }
        }
        write!(
            output_formatter,
            " is not from {} through {}",
            ExportScale::MIN,
            ExportScale::MAX
        )
    }
}

impl Error for ExportScaleError {}

/// Encode a static PNG by repeating each native pixel in both dimensions.
/// Preserve its color and alpha without interpolation, timestamps, I/O, or mutation.
/// Encoding errors propagate before the caller publishes any resulting bytes.
pub fn encode_png(koi_frame: &KoiFrame) -> Result<Vec<u8>, png::EncodingError> {
    encode_png_scaled(koi_frame, ExportScale::default())
}

/// Encode a static PNG as `encode_png` does, at the given export scale.
pub fn encode_png_scaled(
    koi_frame: &KoiFrame,
    export_scale: ExportScale,
) -> Result<Vec<u8>, png::EncodingError> {
    let pixels_per_native_pixel = export_scale.pixels_per_native_pixel();
    let pond_size = koi_frame.pond_size();
    let [export_width, export_height] = [pond_size.width_pixels(), pond_size.height_pixels()]
        .map(|side_pixels| side_pixels * pixels_per_native_pixel);
    let native_pixels = koi_frame.as_rgba_bytes().as_chunks::<4>().0;
    let mut export_pixels = vec![[0; 4]; (export_width * export_height) as usize];
    for (pixel_index, pixel_channels) in export_pixels.iter_mut().enumerate() {
        let native_x = pixel_index as u32 % export_width / pixels_per_native_pixel;
        let native_y = pixel_index as u32 / export_width / pixels_per_native_pixel;
        *pixel_channels = native_pixels[(native_y * pond_size.width_pixels() + native_x) as usize];
    }
    let mut png_bytes = Vec::new();
    let mut png_encoder = png::Encoder::new(&mut png_bytes, export_width, export_height);
    png_encoder.set_color(png::ColorType::Rgba);
    png_encoder.set_depth(png::BitDepth::Eight);
    let mut png_writer = png_encoder.write_header()?;
    png_writer.write_image_data(export_pixels.as_flattened())?;
    png_writer.finish()?;
    Ok(png_bytes)
}

/// Encode a self-contained SVG at the static export size with native pixel coordinates.
/// Equal neighboring pixels share a rectangle within their row. Transparent pixels
/// are omitted; visible pixels retain their color and alpha. Identical frames produce
/// identical documents without I/O, timestamps, external assets, or input mutation.
pub fn encode_svg(koi_frame: &KoiFrame) -> String {
    let pond_size = koi_frame.pond_size();
    let [native_width, native_height] = [pond_size.width_pixels(), pond_size.height_pixels()];
    let [export_width, export_height] =
        [native_width, native_height].map(|side| side * STATIC_EXPORT_SCALE);
    let mut svg_document = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{export_width}\" height=\"{export_height}\" viewBox=\"0 0 {native_width} {native_height}\" shape-rendering=\"crispEdges\">\n"
    );
    let native_pixels = koi_frame.as_rgba_bytes().as_chunks::<4>().0;
    let mut pixel_index = 0;
    while pixel_index < native_pixels.len() {
        let pixel_channels = native_pixels[pixel_index];
        let pixel_x = pixel_index % native_width as usize;
        let pixel_y = pixel_index / native_width as usize;
        let row_end_index = (pixel_y + 1) * native_width as usize;
        let run_length_pixels = native_pixels[pixel_index..row_end_index]
            .iter()
            .take_while(|next_pixel| **next_pixel == pixel_channels)
            .count();
        if pixel_channels[3] != 0 {
            let [red_channel, green_channel, blue_channel, alpha_channel] = pixel_channels;
            let fill_opacity = f64::from(alpha_channel) / 255.0;
            svg_document.push_str(&format!(
                "  <rect x=\"{pixel_x}\" y=\"{pixel_y}\" width=\"{run_length_pixels}\" height=\"1\" fill=\"#{red_channel:02x}{green_channel:02x}{blue_channel:02x}\" fill-opacity=\"{fill_opacity}\"/>\n"
            ));
        }
        pixel_index += run_length_pixels;
    }
    svg_document.push_str("</svg>\n");
    svg_document
}

/// The preview page up to its caption; GitHub's light and dark page colors follow.
const PREVIEW_HEAD: &str = r#"<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>git-koi preview</title>
<style>
  body { margin: 0; font: 14px/1.5 -apple-system, BlinkMacSystemFont, "Segoe UI", Helvetica, Arial, sans-serif; }
  h1, h2 { margin: 0; font-size: 14px; font-weight: 600; }
  header, section { display: grid; gap: 12px; padding: 16px; }
  .light { background: #ffffff; color: #1f2328; }
  .dark { background: #0d1117; color: #f0f6fc; }
  .images { display: flex; flex-wrap: wrap; gap: 16px; }
  figure { margin: 0; }
  img { display: block; max-width: 100%; height: auto; image-rendering: pixelated; }
</style>
</head>
<body>
<header class="light"><h1>"#;
const PREVIEW_PANELS: &str = r#"</h1></header>
<section class="light">
<h2>GitHub light</h2>
<div class="images">
{FIGURES}
</div>
</section>
<section class="dark">
<h2>GitHub dark</h2>
<div class="images">
{FIGURES}
</div>
</section>
</body>
</html>
"#;
/// The GIF and PNG figures each panel shows, at their export size.
const PREVIEW_FIGURES: &str = r#"<figure><img src="koi.gif" width="{WIDTH}" height="{HEIGHT}" alt="The koi swimming"><figcaption>koi.gif</figcaption></figure>
<figure><img src="koi.png" width="{WIDTH}" height="{HEIGHT}" alt="The koi, still"><figcaption>koi.png</figcaption></figure>"#;

/// Build a page that previews `koi.gif` and `koi.png`, read from beside it, on GitHub's
/// light and dark page colors under the given caption. It draws nothing itself and loads
/// no scripts or outside files, so it shows exactly what was generated.
pub fn encode_preview_html(caption: &str) -> String {
    encode_preview_html_scaled(caption, PondSize::default(), ExportScale::default())
}

/// Build the preview page as `encode_preview_html` does, for images of a pond of the
/// given size at the given export scale, as `encode_png_scaled` and `encode_gif_scaled`
/// export them; narrow windows shrink them to fit.
pub fn encode_preview_html_scaled(
    caption: &str,
    pond_size: PondSize,
    export_scale: ExportScale,
) -> String {
    let pixels_per_native_pixel = export_scale.pixels_per_native_pixel();
    let [export_width, export_height] = [pond_size.width_pixels(), pond_size.height_pixels()]
        .map(|side_pixels| side_pixels * pixels_per_native_pixel);
    let escaped_caption = caption
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;");
    let figures = PREVIEW_FIGURES
        .replace("{WIDTH}", &export_width.to_string())
        .replace("{HEIGHT}", &export_height.to_string());
    format!(
        "{PREVIEW_HEAD}{escaped_caption}{}",
        PREVIEW_PANELS.replace("{FIGURES}", &figures)
    )
}

/// One GIF palette holds 256 entries, and one of them marks transparent pixels.
const GIF_COLOR_LIMIT: usize = 255;
const GIF_TRANSPARENT_INDEX: u8 = 0;

/// Encode a seamless loop as an animated GIF at the static export size of its frames'
/// pond, repeating each native pixel in both dimensions. The GIF repeats forever.
/// Within each loop, the encoder rounds frame boundaries at [`FRAMES_PER_SECOND`]
/// to the nearest hundredth of a second. Each frame stores only the
/// box around its drawn pixels, with an exact palette of its colors, and that box clears
/// before the next frame. Colors are never approximated: a frame with more than 255
/// colors or a partly transparent pixel fails instead. Identical frames produce
/// identical bytes without I/O, timestamps, or input mutation.
///
/// # Panics
///
/// If the frames were drawn in ponds of different sizes.
pub fn encode_gif(koi_frames: &[KoiFrame]) -> Result<Vec<u8>, GifEncodingError> {
    encode_gif_scaled(koi_frames, ExportScale::default())
}

/// Encode a seamless loop as `encode_gif` does, at the given export scale. A GIF's
/// weight grows with its area and its frame count, and phones may not play a heavy one,
/// so a scale of one suits large ponds. Each frame is encoded as it arrives, so a caller
/// that draws the frames one at a time holds only one of them.
///
/// # Panics
///
/// If a frame was drawn in a pond of a different size from the first frame's.
pub fn encode_gif_scaled(
    koi_frames: impl IntoIterator<Item = impl Borrow<KoiFrame>>,
    export_scale: ExportScale,
) -> Result<Vec<u8>, GifEncodingError> {
    let pixels_per_native_pixel = export_scale.pixels_per_native_pixel();
    let mut koi_frames = koi_frames.into_iter().peekable();
    let Some(first_frame) = koi_frames.peek() else {
        return Err(GifEncodingError::NoFrames);
    };
    let pond_size = first_frame.borrow().pond_size();
    let native_width = pond_size.width_pixels();
    let mut gif_encoder = gif::Encoder::new(
        Vec::new(),
        (native_width * pixels_per_native_pixel) as u16,
        (pond_size.height_pixels() * pixels_per_native_pixel) as u16,
        &[],
    )?;
    gif_encoder.set_repeat(gif::Repeat::Infinite)?;
    for (frame_index, koi_frame) in koi_frames.enumerate() {
        let koi_frame = koi_frame.borrow();
        assert!(
            koi_frame.pond_size() == pond_size,
            "every frame of a loop shares one pond"
        );
        let native_pixels = koi_frame.as_rgba_bytes().as_chunks::<4>().0;
        let [box_left, box_top, box_width, box_height] =
            find_drawn_box(native_pixels, native_width);
        let mut palette_indices: BTreeMap<[u8; 3], u8> = BTreeMap::new();
        let mut palette_channels = vec![0; 3];
        let mut native_indices = Vec::with_capacity((box_width * box_height) as usize);
        for native_y in box_top..box_top + box_height {
            for native_x in box_left..box_left + box_width {
                let [red, green, blue, alpha] =
                    native_pixels[(native_y * native_width + native_x) as usize];
                let palette_index = match alpha {
                    0 => GIF_TRANSPARENT_INDEX,
                    255 => match palette_indices.get(&[red, green, blue]) {
                        Some(&palette_index) => palette_index,
                        None if palette_indices.len() == GIF_COLOR_LIMIT => {
                            return Err(GifEncodingError::TooManyColors { frame_index });
                        }
                        None => {
                            let palette_index = palette_indices.len() as u8 + 1;
                            palette_indices.insert([red, green, blue], palette_index);
                            palette_channels.extend([red, green, blue]);
                            palette_index
                        }
                    },
                    _ => return Err(GifEncodingError::PartialTransparency { frame_index }),
                };
                native_indices.push(palette_index);
            }
        }
        let mut export_indices = Vec::with_capacity(
            native_indices.len() * (pixels_per_native_pixel * pixels_per_native_pixel) as usize,
        );
        for native_row in native_indices.chunks(box_width as usize) {
            let export_row: Vec<u8> = native_row
                .iter()
                .flat_map(|&palette_index| {
                    std::iter::repeat_n(palette_index, pixels_per_native_pixel as usize)
                })
                .collect();
            for _ in 0..pixels_per_native_pixel {
                export_indices.extend_from_slice(&export_row);
            }
        }
        gif_encoder.write_frame(&gif::Frame {
            delay: frame_delay_hundredths(frame_index),
            dispose: gif::DisposalMethod::Background,
            transparent: Some(GIF_TRANSPARENT_INDEX),
            left: (box_left * pixels_per_native_pixel) as u16,
            top: (box_top * pixels_per_native_pixel) as u16,
            width: (box_width * pixels_per_native_pixel) as u16,
            height: (box_height * pixels_per_native_pixel) as u16,
            palette: Some(palette_channels),
            buffer: Cow::Owned(export_indices),
            ..gif::Frame::default()
        })?;
    }
    Ok(gif_encoder.into_inner()?)
}

/// The native box `[left, top, width, height]` around a frame's drawn pixels; a frame
/// with none keeps one transparent pixel, since a GIF frame cannot be empty.
fn find_drawn_box(native_pixels: &[[u8; 4]], native_width: u32) -> [u32; 4] {
    let mut drawn_edges: Option<[u32; 4]> = None;
    for (pixel_index, pixel_channels) in native_pixels.iter().enumerate() {
        if pixel_channels[3] == 0 {
            continue;
        }
        let pixel_x = pixel_index as u32 % native_width;
        let pixel_y = pixel_index as u32 / native_width;
        let [left, top, right, bottom] =
            drawn_edges.get_or_insert([pixel_x, pixel_y, pixel_x, pixel_y]);
        *left = (*left).min(pixel_x);
        *top = (*top).min(pixel_y);
        *right = (*right).max(pixel_x);
        *bottom = (*bottom).max(pixel_y);
    }
    drawn_edges.map_or([0, 0, 1, 1], |[left, top, right, bottom]| {
        [left, top, right + 1 - left, bottom + 1 - top]
    })
}

/// Round both frame boundaries before subtracting. Each whole second adds exactly
/// 100 hundredths to both, so only the frame's position within the second matters.
fn frame_delay_hundredths(frame_index: usize) -> u16 {
    let frames_per_second = FRAMES_PER_SECOND as usize;
    let frame_in_second = frame_index % frames_per_second;
    let rounded_hundredths =
        |frame: usize| (frame * 100 + frames_per_second / 2) / frames_per_second;
    (rounded_hundredths(frame_in_second + 1) - rounded_hundredths(frame_in_second)) as u16
}

/// Why a GIF was not produced.
#[derive(Debug)]
pub enum GifEncodingError {
    /// No frames were given.
    NoFrames,
    /// A frame has more opaque colors than one GIF palette holds.
    TooManyColors {
        /// The frame, counted from zero.
        frame_index: usize,
    },
    /// A frame has a pixel that is neither opaque nor fully transparent.
    PartialTransparency {
        /// The frame, counted from zero.
        frame_index: usize,
    },
    /// The GIF encoder failed; carries its own error.
    Encoder(gif::EncodingError),
}

impl fmt::Display for GifEncodingError {
    fn fmt(&self, output_formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoFrames => write!(output_formatter, "a GIF needs at least one frame"),
            Self::TooManyColors { frame_index } => write!(
                output_formatter,
                "frame {frame_index} has more than {GIF_COLOR_LIMIT} colors, more than one GIF palette holds"
            ),
            Self::PartialTransparency { frame_index } => write!(
                output_formatter,
                "frame {frame_index} has partly transparent pixels, which a GIF cannot show"
            ),
            Self::Encoder(encoding_error) => {
                write!(output_formatter, "GIF encoding failed: {encoding_error}")
            }
        }
    }
}

impl Error for GifEncodingError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Encoder(encoding_error) => Some(encoding_error),
            _ => None,
        }
    }
}

impl From<gif::EncodingError> for GifEncodingError {
    fn from(encoding_error: gif::EncodingError) -> Self {
        Self::Encoder(encoding_error)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FRAME_PIXEL_COUNT: usize = (FRAME_WIDTH_PIXELS * FRAME_HEIGHT_PIXELS) as usize;
    const OPAQUE_BLACK: [u8; 4] = [0, 0, 0, 255];

    #[test]
    fn overflowing_scales_preserve_the_number_as_written() {
        assert_eq!(
            "4294967295".parse::<ExportScale>(),
            Err(ExportScaleError::OutOfRange(u32::MAX))
        );
        for scale in ["4294967296", "0004294967296", &"9".repeat(1_000)] {
            assert_eq!(
                scale.parse::<ExportScale>(),
                Err(ExportScaleError::Overflow(scale.to_owned()))
            );
        }
        for scale in ["", "+2", "4294967296a"] {
            assert_eq!(
                scale.parse::<ExportScale>(),
                Err(ExportScaleError::Malformed(scale.to_owned()))
            );
        }
        assert_eq!("00000000000003".parse::<ExportScale>(), ExportScale::new(3));
    }

    #[test]
    fn frame_delays_keep_their_rhythm_in_long_loops() {
        // The 9,831st frame ends at 65,540 hundredths, just past u16::MAX.
        for frame_index in [9_829, 9_830, 9_831, usize::MAX] {
            assert_eq!(
                frame_delay_hundredths(frame_index),
                [7, 6, 7][frame_index % 3]
            );
        }
    }

    fn total_hundredths(gif_bytes: &[u8]) -> u32 {
        let mut gif_decoder = gif::DecodeOptions::new().read_info(gif_bytes).unwrap();
        let mut total = 0;
        while let Some(gif_frame) = gif_decoder.read_next_frame().unwrap() {
            total += u32::from(gif_frame.delay);
        }
        total
    }

    #[test]
    fn whole_loops_last_exactly_their_frames_at_fifteen_per_second() {
        for (loop_frame_count, loop_hundredths) in [(120, 800), (90, 600)] {
            let koi_frames: Vec<KoiFrame> = (0..loop_frame_count)
                .map(|_| KoiFrame::from_rgba_pixels(vec![OPAQUE_BLACK; FRAME_PIXEL_COUNT]))
                .collect();
            assert_eq!(
                total_hundredths(&encode_gif(&koi_frames).unwrap()),
                loop_hundredths
            );
        }
    }
}
