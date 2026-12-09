//! The whiskers: short pixel lines angled forward from the snout.

use crate::coat::{KoiCoat, Print, SurfacePoint};
use crate::pond::PondSize;

use super::anatomy::KoiAnatomy;
use super::curve::{CurvePoint, calculate_forward_direction};
use super::shading::calculate_dither_threshold;

/// Paint the whisker points in the coat's pale shades. They fill only empty pixels and
/// are painted before the outline, so they are outlined like the koi.
pub(super) fn paint_whiskers(
    pond_size: PondSize,
    rgba_pixels: &mut [[u8; 4]],
    whisker_points: &[[f64; 2]],
    koi_coat: &KoiCoat,
    pose_center: [f64; 2],
) {
    // A whisker is a line one pixel wide.
    const WHISKER_HALF_WIDTH_PIXELS: f64 = 0.5;
    // The points run from root to tip, one whisker after the other.
    let whisker_length_pixels = whisker_points.len() / 2;
    let frame_width = pond_size.width_pixels() as usize;
    for (point_index, whisker_point) in whisker_points.iter().enumerate() {
        let pixel_x =
            (whisker_point[0] - pose_center[0] + f64::from(pond_size.width_pixels()) / 2.0).floor();
        let pixel_y = (whisker_point[1] - pose_center[1]
            + f64::from(pond_size.height_pixels()) / 2.0)
            .floor();
        if !(0.0..f64::from(pond_size.width_pixels())).contains(&pixel_x)
            || !(0.0..f64::from(pond_size.height_pixels())).contains(&pixel_y)
        {
            continue;
        }
        let pixel_index = pixel_y as usize * frame_width + pixel_x as usize;
        if rgba_pixels[pixel_index][3] != 0 {
            continue;
        }
        let surface_point = SurfacePoint {
            along_fraction: (point_index % whisker_length_pixels + 1) as f64
                / whisker_length_pixels as f64,
            lateral_fraction: 0.0,
            length_pixels: whisker_length_pixels as f64,
            half_width_pixels: WHISKER_HALF_WIDTH_PIXELS,
            dither_threshold: calculate_dither_threshold([pixel_x as u32, pixel_y as u32]),
        };
        rgba_pixels[pixel_index] = koi_coat
            .paint(Print::Pale, &surface_point)
            .expect("the pale shades cover every point")
            .shade_ramp[1];
    }
}

/// One point per whisker pixel: short lines angled forward and out from the edge of
/// the snout, swung together by the sway.
pub(super) fn calculate_whisker_points(
    body_spine: &[CurvePoint],
    koi_anatomy: &KoiAnatomy,
    sway_radians: f64,
) -> Vec<[f64; 2]> {
    const SPREAD_RADIANS: f64 = 0.85;
    const ROOT_SIDE_FRACTION: f64 = 0.8;
    const ROOT_FORWARD_FRACTION: f64 = 0.55;
    let whisker_length_pixels = calculate_whisker_length(koi_anatomy);
    let snout_position = body_spine[0].position;
    let snout_radius_pixels = body_spine[0].half_width_pixels;
    let forward_direction = calculate_forward_direction(body_spine, 0);
    let heading_radians = forward_direction[1].atan2(forward_direction[0]);
    let mut whisker_points = Vec::new();
    for body_side in [-1.0, 1.0] {
        let side_offset_pixels = snout_radius_pixels * ROOT_SIDE_FRACTION * body_side;
        let forward_offset_pixels = snout_radius_pixels * ROOT_FORWARD_FRACTION;
        let root_position = [
            snout_position[0] - forward_direction[1] * side_offset_pixels
                + forward_direction[0] * forward_offset_pixels,
            snout_position[1]
                + forward_direction[0] * side_offset_pixels
                + forward_direction[1] * forward_offset_pixels,
        ];
        let whisker_angle = heading_radians + sway_radians + body_side * SPREAD_RADIANS;
        for step_pixels in 1..=whisker_length_pixels {
            whisker_points.push([
                root_position[0] + whisker_angle.cos() * f64::from(step_pixels),
                root_position[1] + whisker_angle.sin() * f64::from(step_pixels),
            ]);
        }
    }
    whisker_points
}

/// Whiskers grow with the koi, from three to five pixels.
fn calculate_whisker_length(koi_anatomy: &KoiAnatomy) -> u32 {
    const BODY_PIXELS_PER_WHISKER_PIXEL: f64 = 34.0;
    (koi_anatomy.body_length_pixels / BODY_PIXELS_PER_WHISKER_PIXEL)
        .round()
        .clamp(3.0, 5.0) as u32
}
