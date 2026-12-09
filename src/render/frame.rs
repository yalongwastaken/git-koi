//! One frame: the koi's parts painted in drawing order, from the fins at the back to
//! the passes over the whole frame.

use crate::coat::{KoiBody, KoiCoat};
use crate::koi::KoiDevelopment;
use crate::motion::SwimPose;
use crate::pond::{Lap, PondSize};

use super::KoiFrame;
use super::anatomy::KoiAnatomy;
use super::body::{build_spine, calculate_body_half_width, shade_body};
use super::curve::measure_curve_bounds;
use super::eyes::{measure_eye_bounds, shade_eyes};
use super::fins::{build_fins, shade_fins};
use super::mouth::paint_mouth;
use super::passes::{paint_depth, paint_feeding, paint_outline};
use super::whiskers::{calculate_whisker_points, paint_whiskers};

/// Where the view is centered: on the koi itself for the still image, or at a point
/// fixed for the whole loop.
pub(super) enum Framing {
    CenterOnKoi,
    At([f64; 2]),
}

pub(super) fn render_pose(
    pond_size: PondSize,
    koi_development: &KoiDevelopment,
    koi_body: KoiBody,
    koi_anatomy: &KoiAnatomy,
    swim_pose: &SwimPose,
    framing: Framing,
    lap: Option<&Lap>,
) -> KoiFrame {
    let body_colors = koi_body.select_colors();
    let koi_coat = KoiCoat::new(koi_development, koi_body, |along_fraction| {
        calculate_body_half_width(along_fraction, koi_anatomy)
    });
    let body_spine = build_spine(koi_anatomy, swim_pose, lap);
    let fin_curves = build_fins(&body_spine, koi_anatomy, swim_pose);
    let [min_corner, max_corner] =
        measure_curve_bounds(body_spine.iter().chain(fin_curves.iter().flatten()));
    let pose_center = match framing {
        Framing::CenterOnKoi => [
            (min_corner[0] + max_corner[0]) / 2.0,
            (min_corner[1] + max_corner[1]) / 2.0,
        ],
        Framing::At(pose_center) => pose_center,
    };
    // The parts in drawing order, from the back: each covers what is drawn before it.
    let mut rgba_pixels = vec![[0; 4]; pond_size.pixel_count()];
    paint_part(
        pond_size,
        &mut rgba_pixels,
        pose_center,
        measure_curve_bounds(fin_curves.iter().flatten()),
        |sample_position, pixel_position| {
            shade_fins(&fin_curves, sample_position, pixel_position, &koi_coat)
        },
    );
    paint_part(
        pond_size,
        &mut rgba_pixels,
        pose_center,
        measure_curve_bounds(&body_spine),
        |sample_position, pixel_position| {
            shade_body(
                &body_spine,
                sample_position,
                pixel_position,
                koi_anatomy,
                &koi_coat,
            )
        },
    );
    paint_part(
        pond_size,
        &mut rgba_pixels,
        pose_center,
        measure_eye_bounds(&body_spine, koi_anatomy),
        |sample_position, pixel_position| {
            shade_eyes(
                &body_spine,
                sample_position,
                pixel_position,
                koi_anatomy,
                &koi_coat,
            )
        },
    );
    paint_mouth(
        pond_size,
        &mut rgba_pixels,
        &body_spine,
        koi_anatomy,
        &koi_coat,
        pose_center,
        swim_pose.mouth_opening,
    );
    let fish_pixel_mask: Vec<bool> = rgba_pixels
        .iter()
        .map(|pixel_channels| pixel_channels[3] != 0)
        .collect();
    let whisker_points =
        calculate_whisker_points(&body_spine, koi_anatomy, swim_pose.whisker_sway_radians);
    paint_whiskers(
        pond_size,
        &mut rgba_pixels,
        &whisker_points,
        &koi_coat,
        pose_center,
    );
    paint_outline(pond_size, &mut rgba_pixels, body_colors);
    if let Some(feeding_phase) = swim_pose.feeding_phase {
        paint_feeding(
            pond_size,
            &mut rgba_pixels,
            &body_spine,
            koi_anatomy,
            body_colors,
            pose_center,
            feeding_phase,
        );
    }
    if swim_pose.depth > 0.0 {
        paint_depth(
            pond_size,
            &mut rgba_pixels,
            &fish_pixel_mask,
            body_colors,
            swim_pose.depth,
        );
    }
    KoiFrame {
        pond_size,
        rgba_pixels,
    }
}

/// Paints one part over the frame: each pixel whose center falls inside the part's
/// bounds takes the color the part gives it there, if any.
fn paint_part(
    pond_size: PondSize,
    rgba_pixels: &mut [[u8; 4]],
    pose_center: [f64; 2],
    [min_corner, max_corner]: [[f64; 2]; 2],
    shade_part: impl Fn([f64; 2], [u32; 2]) -> Option<[u8; 4]>,
) {
    let frame_width = pond_size.width_pixels() as usize;
    for pixel_y in 0..pond_size.height_pixels() {
        for pixel_x in 0..pond_size.width_pixels() {
            let sample_position = [
                f64::from(pixel_x) + 0.5 - f64::from(pond_size.width_pixels()) / 2.0
                    + pose_center[0],
                f64::from(pixel_y) + 0.5 - f64::from(pond_size.height_pixels()) / 2.0
                    + pose_center[1],
            ];
            // Nothing outside the part's bounds can be covered, so skip sampling it.
            let is_inside_bounds = (0..2).all(|axis_index| {
                (min_corner[axis_index]..=max_corner[axis_index])
                    .contains(&sample_position[axis_index])
            });
            if is_inside_bounds
                && let Some(pixel_color) = shade_part(sample_position, [pixel_x, pixel_y])
            {
                rgba_pixels[pixel_y as usize * frame_width + pixel_x as usize] = pixel_color;
            }
        }
    }
}
