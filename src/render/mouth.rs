//! The mouth: where it opens on the snout and how it is painted.

use crate::coat::{KoiCoat, Print, SurfacePoint};
use crate::pond::PondSize;

use super::anatomy::{KoiAnatomy, interpolate};
use super::curve::{CurvePoint, calculate_forward_direction};
use super::shading::calculate_dither_threshold;

/// Where the mouth opens: on the snout's center line, just inside its front.
pub(super) fn calculate_mouth_position(body_spine: &[CurvePoint]) -> [f64; 2] {
    const MOUTH_FORWARD_FRACTION: f64 = 0.75;
    let snout = body_spine[0];
    let forward_direction = calculate_forward_direction(body_spine, 0);
    [0, 1].map(|axis_index| {
        snout.position[axis_index]
            + forward_direction[axis_index] * snout.half_width_pixels * MOUTH_FORWARD_FRACTION
    })
}

/// How far the mouth reaches from its center, growing from under a pixel to half the
/// snout's width as it opens; `None` while it is mostly closed and paints nothing.
pub(super) fn calculate_mouth_radius(body_spine: &[CurvePoint], mouth_opening: f64) -> Option<f64> {
    const VISIBLE_OPENING: f64 = 0.1;
    const CLOSED_RADIUS_PIXELS: f64 = 0.8;
    const OPEN_RADIUS_PER_SNOUT_RADIUS: f64 = 0.5;
    const MIN_OPEN_RADIUS_PIXELS: f64 = 1.8;
    if mouth_opening <= VISIBLE_OPENING {
        return None;
    }
    let open_radius_pixels = (body_spine[0].half_width_pixels * OPEN_RADIUS_PER_SNOUT_RADIUS)
        .max(MIN_OPEN_RADIUS_PIXELS);
    Some(interpolate(
        CLOSED_RADIUS_PIXELS,
        open_radius_pixels,
        mouth_opening.min(1.0),
    ))
}

/// The mouth: a circle at the front of the snout with a rim in the body's color around
/// a dark opening, as wide as `calculate_mouth_radius` gives. It is painted before the
/// outline, so it is outlined like the koi.
pub(super) fn paint_mouth(
    pond_size: PondSize,
    rgba_pixels: &mut [[u8; 4]],
    body_spine: &[CurvePoint],
    koi_anatomy: &KoiAnatomy,
    koi_coat: &KoiCoat,
    pose_center: [f64; 2],
    mouth_opening: f64,
) {
    const RIM_WIDTH_PIXELS: f64 = 0.9;
    let Some(radius_pixels) = calculate_mouth_radius(body_spine, mouth_opening) else {
        return;
    };
    let mouth_world = calculate_mouth_position(body_spine);
    let frame_sizes = [
        f64::from(pond_size.width_pixels()),
        f64::from(pond_size.height_pixels()),
    ];
    let mouth = [0, 1].map(|axis_index| {
        mouth_world[axis_index] - pose_center[axis_index] + frame_sizes[axis_index] / 2.0
    });
    // The mouth sits on the nose, so it shows the spine's surface there: the light
    // ground on its rim and ink in its opening.
    let shade_mouth = |print, pixel_position| {
        let nose_point = SurfacePoint {
            along_fraction: 0.0,
            lateral_fraction: 0.0,
            length_pixels: koi_anatomy.body_length_pixels,
            half_width_pixels: body_spine[0].half_width_pixels,
            dither_threshold: calculate_dither_threshold(pixel_position),
        };
        koi_coat
            .paint(print, &nose_point)
            .expect("the light ground and ink cover every point")
            .shade_ramp[0]
    };
    let frame_width = pond_size.width_pixels() as usize;
    let first_y = (mouth[1] - radius_pixels).floor().max(0.0) as usize;
    let last_y =
        ((mouth[1] + radius_pixels).ceil() as usize).min(pond_size.height_pixels() as usize - 1);
    let first_x = (mouth[0] - radius_pixels).floor().max(0.0) as usize;
    let last_x = ((mouth[0] + radius_pixels).ceil() as usize).min(frame_width - 1);
    for pixel_y in first_y..=last_y {
        for pixel_x in first_x..=last_x {
            let distance_pixels =
                (pixel_x as f64 + 0.5 - mouth[0]).hypot(pixel_y as f64 + 0.5 - mouth[1]);
            if distance_pixels <= radius_pixels {
                let print = if distance_pixels > radius_pixels - RIM_WIDTH_PIXELS {
                    Print::GroundLight
                } else {
                    Print::Ink
                };
                rgba_pixels[pixel_y * frame_width + pixel_x] =
                    shade_mouth(print, [pixel_x as u32, pixel_y as u32]);
            }
        }
    }
}
