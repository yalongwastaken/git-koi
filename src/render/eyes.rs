//! The eyes: two dark strokes on the sides of the head, placed on the spine's surface
//! inside its rim.

use crate::coat::{KoiCoat, Print};

use super::anatomy::KoiAnatomy;
use super::body::is_on_spine_rim;
use super::curve::{CurvePoint, measure_curve_bounds, sample_curve};
use super::surface::locate_surface_point;

const EYE_LATERAL_FRACTION: f64 = 0.55;

/// The box that holds both eyes: the stretch of the spine they sit on, with a point to
/// spare at each end.
pub(super) fn measure_eye_bounds(
    body_spine: &[CurvePoint],
    koi_anatomy: &KoiAnatomy,
) -> [[f64; 2]; 2] {
    let along_reach_fraction =
        calculate_eye_half_thickness_pixels(koi_anatomy) / koi_anatomy.body_length_pixels;
    let last_index = body_spine.len() - 1;
    let calculate_spine_position = |along_fraction: f64| along_fraction * last_index as f64;
    let first_index =
        (calculate_spine_position(koi_anatomy.eye_along_fraction - along_reach_fraction).floor()
            as usize)
            .saturating_sub(1);
    let end_index =
        (calculate_spine_position(koi_anatomy.eye_along_fraction + along_reach_fraction).ceil()
            as usize
            + 1)
        .min(last_index);
    measure_curve_bounds(&body_spine[first_index..=end_index])
}

/// The eyes show ink where a pixel falls on an eye.
pub(super) fn shade_eyes(
    body_spine: &[CurvePoint],
    sample_position: [f64; 2],
    pixel_position: [u32; 2],
    koi_anatomy: &KoiAnatomy,
    koi_coat: &KoiCoat,
) -> Option<[u8; 4]> {
    let spine_sample = sample_curve(body_spine, sample_position)?;
    let eye_half_span_fraction = 0.25 * koi_anatomy.eye_scale.sqrt();
    let lateral_fraction = spine_sample.lateral_pixels / spine_sample.half_width_pixels;
    let is_on_eye = !is_on_spine_rim(&spine_sample)
        && ((spine_sample.along_fraction - koi_anatomy.eye_along_fraction)
            * koi_anatomy.body_length_pixels)
            .abs()
            < calculate_eye_half_thickness_pixels(koi_anatomy)
        && (lateral_fraction.abs() - EYE_LATERAL_FRACTION).abs() < eye_half_span_fraction;
    if !is_on_eye {
        return None;
    }
    let surface_point = locate_surface_point(
        &spine_sample,
        koi_anatomy.body_length_pixels,
        pixel_position,
    );
    Some(
        koi_coat
            .paint(Print::Ink, &surface_point)
            .expect("ink covers every point")
            .shade_ramp[0],
    )
}

fn calculate_eye_half_thickness_pixels(koi_anatomy: &KoiAnatomy) -> f64 {
    0.8 * koi_anatomy.eye_scale
}
