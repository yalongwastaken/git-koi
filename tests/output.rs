use std::io::Cursor;
use std::sync::OnceLock;

use git_koi::behavior::Behavior;
use git_koi::coat::KoiBody;
use git_koi::history::AccountSnapshot;
use git_koi::koi::derive_koi_development;
use git_koi::motion::FRAMES_PER_SECOND;
use git_koi::output::{
    ExportScale, GifEncodingError, STATIC_EXPORT_SCALE, STATIC_HEIGHT_PIXELS, STATIC_WIDTH_PIXELS,
    encode_gif, encode_gif_scaled, encode_png_scaled,
};
use git_koi::pond::PondSize;
use git_koi::render::{KoiFrame, SwimLoop, render_swim_frame};

#[test]
fn the_gif_rebuilds_every_frame_exactly_at_every_scale() {
    let (koi_frames, gif_bytes) = encoded_feeding_excerpt();
    assert_eq!(encode_gif(koi_frames).unwrap(), *gif_bytes);
    assert_gif_shows_every_frame(gif_bytes, koi_frames, STATIC_EXPORT_SCALE);
    let wide_frames = render_wide_cruise_excerpt();
    for pixels_per_native_pixel in ExportScale::MIN..=ExportScale::MAX {
        let export_scale = ExportScale::new(pixels_per_native_pixel).unwrap();
        let gif_bytes = encode_gif_scaled(&wide_frames, export_scale).unwrap();
        assert_gif_shows_every_frame(&gif_bytes, &wide_frames, pixels_per_native_pixel);
    }
}

#[test]
fn the_png_rebuilds_the_frame_exactly_at_every_scale() {
    let wide_frame = &render_wide_cruise_excerpt()[0];
    for pixels_per_native_pixel in ExportScale::MIN..=ExportScale::MAX {
        let export_scale = ExportScale::new(pixels_per_native_pixel).unwrap();
        let png_bytes = encode_png_scaled(wide_frame, export_scale).unwrap();
        let mut png_reader = png::Decoder::new(Cursor::new(png_bytes))
            .read_info()
            .unwrap();
        let mut decoded_bytes = vec![0; png_reader.output_buffer_size().unwrap()];
        png_reader.next_frame(&mut decoded_bytes).unwrap();
        assert!(
            decoded_bytes == scale_to_export(wide_frame, pixels_per_native_pixel).concat(),
            "the PNG differs at scale {pixels_per_native_pixel}"
        );
    }
}

/// Decode the GIF and composite it the way a browser does: draw each frame's box over
/// the canvas, compare the result with the frame scaled up, then apply the frame's
/// disposal before the next one.
fn assert_gif_shows_every_frame(
    gif_bytes: &[u8],
    koi_frames: &[KoiFrame],
    pixels_per_native_pixel: u32,
) {
    let mut gif_options = gif::DecodeOptions::new();
    gif_options.set_color_output(gif::ColorOutput::Indexed);
    let mut gif_decoder = gif_options.read_info(gif_bytes).unwrap();
    let pond_size = koi_frames[0].pond_size();
    let export_width = pond_size.width_pixels() * pixels_per_native_pixel;
    let export_height = pond_size.height_pixels() * pixels_per_native_pixel;
    assert_eq!(
        [gif_decoder.width(), gif_decoder.height()].map(u32::from),
        [export_width, export_height]
    );
    let mut canvas = vec![[0; 4]; (export_width * export_height) as usize];
    for koi_frame in koi_frames {
        let gif_frame = gif_decoder.read_next_frame().unwrap().unwrap();
        let palette = gif_frame.palette.as_ref().unwrap();
        let box_pixels = |box_index: usize| {
            let canvas_x = usize::from(gif_frame.left) + box_index % usize::from(gif_frame.width);
            let canvas_y = usize::from(gif_frame.top) + box_index / usize::from(gif_frame.width);
            canvas_y * export_width as usize + canvas_x
        };
        for (box_index, &palette_index) in gif_frame.buffer.iter().enumerate() {
            if Some(palette_index) != gif_frame.transparent {
                let color_start = usize::from(palette_index) * 3;
                let [red, green, blue] = palette[color_start..color_start + 3] else {
                    unreachable!()
                };
                canvas[box_pixels(box_index)] = [red, green, blue, 255];
            }
        }
        assert!(
            canvas == scale_to_export(koi_frame, pixels_per_native_pixel),
            "a frame differs at scale {pixels_per_native_pixel}"
        );
        if gif_frame.dispose == gif::DisposalMethod::Background {
            for box_index in 0..gif_frame.buffer.len() {
                canvas[box_pixels(box_index)] = [0; 4];
            }
        }
    }
    assert!(gif_decoder.read_next_frame().unwrap().is_none());
}

#[test]
fn frames_store_only_the_box_around_the_koi() {
    let mut gif_decoder = gif::DecodeOptions::new()
        .read_info(encoded_feeding_excerpt().1.as_slice())
        .unwrap();
    while let Some(gif_frame) = gif_decoder.read_next_frame().unwrap() {
        assert!(u32::from(gif_frame.width) < STATIC_WIDTH_PIXELS);
        assert!(u32::from(gif_frame.height) < STATIC_HEIGHT_PIXELS);
    }
}

#[test]
fn the_gif_repeats_forever_at_fifteen_frames_per_second() {
    let mut gif_decoder = gif::DecodeOptions::new()
        .read_info(encoded_feeding_excerpt().1.as_slice())
        .unwrap();
    let mut frame_delays = Vec::new();
    while let Some(gif_frame) = gif_decoder.read_next_frame().unwrap() {
        frame_delays.push(gif_frame.delay);
    }
    // Six frames at fifteen per second last exactly 0.4 s; the delays must add up to
    // that, with no frame held for zero time.
    assert!(frame_delays.iter().all(|&delay| delay > 0));
    let loop_hundredths: u32 = frame_delays.iter().map(|&delay| u32::from(delay)).sum();
    assert_eq!(
        loop_hundredths * FRAMES_PER_SECOND,
        frame_delays.len() as u32 * 100
    );
    assert_eq!(gif_decoder.repeat(), gif::Repeat::Infinite);
}

#[test]
fn an_empty_loop_is_an_error() {
    assert!(matches!(encode_gif(&[]), Err(GifEncodingError::NoFrames)));
}

/// The first six frames of surface feeding, which draws the mouth, ripples, and pellets,
/// and their GIF, rendered once for every test.
fn encoded_feeding_excerpt() -> &'static (Vec<KoiFrame>, Vec<u8>) {
    static FEEDING_EXCERPT: OnceLock<(Vec<KoiFrame>, Vec<u8>)> = OnceLock::new();
    FEEDING_EXCERPT.get_or_init(|| {
        let account_snapshot: AccountSnapshot =
            serde_json::from_str(include_str!("fixtures/account-with-history.json")).unwrap();
        let koi_development = derive_koi_development(&account_snapshot).unwrap();
        let koi_frames: Vec<KoiFrame> = (0..6)
            .map(|frame_index| {
                render_swim_frame(
                    &koi_development,
                    KoiBody::default(),
                    Behavior::SurfaceFeeding,
                    frame_index,
                )
            })
            .collect();
        let gif_bytes = encode_gif(&koi_frames).unwrap();
        (koi_frames, gif_bytes)
    })
}

/// The first three frames of a cruise in a pond wider than it is tall.
fn render_wide_cruise_excerpt() -> Vec<KoiFrame> {
    let account_snapshot: AccountSnapshot =
        serde_json::from_str(include_str!("fixtures/account-with-history.json")).unwrap();
    let koi_development = derive_koi_development(&account_snapshot).unwrap();
    let pond_size: PondSize = "300x256".parse().unwrap();
    let swim_loop = SwimLoop::new(
        &koi_development,
        KoiBody::default(),
        Behavior::Cruise,
        pond_size,
    );
    (0..3)
        .map(|frame_index| swim_loop.render_frame(frame_index))
        .collect()
}

/// Repeat each native pixel this many times in both dimensions, as the export does.
fn scale_to_export(koi_frame: &KoiFrame, pixels_per_native_pixel: u32) -> Vec<[u8; 4]> {
    let native_pixels = koi_frame.as_rgba_bytes().as_chunks::<4>().0;
    let native_width = koi_frame.pond_size().width_pixels();
    let export_width = native_width * pixels_per_native_pixel;
    let export_height = koi_frame.pond_size().height_pixels() * pixels_per_native_pixel;
    (0..export_width * export_height)
        .map(|export_index| {
            let native_x = export_index % export_width / pixels_per_native_pixel;
            let native_y = export_index / export_width / pixels_per_native_pixel;
            native_pixels[(native_y * native_width + native_x) as usize]
        })
        .collect()
}
