//! One frame: the koi sampled pixel by pixel, then its mouth, whiskers, and passes.

use crate::coat::{KoiBody, KoiCoat};
use crate::koi::KoiDevelopment;
use crate::motion::SwimPose;
use crate::pond::{Lap, PondSize};

use super::KoiFrame;
use super::anatomy::KoiAnatomy;
use super::body::{build_spine, calculate_body_half_width, shade_body};
use super::curve::{CurvePoint, measure_curve_bounds, sample_curve};
use super::fins::{build_fins, shade_fin};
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
    let koi_coat = KoiCoat::new(koi_development, koi_body, |along_fraction| {
        calculate_body_half_width(along_fraction, koi_anatomy)
    });
    let body_spine = build_spine(koi_anatomy, swim_pose, lap);
    let fin_curves = build_fins(&body_spine, koi_anatomy, swim_pose);
    let [min_corner, max_corner] = measure_curve_bounds(&body_spine, &fin_curves);
    let pose_center = match framing {
        Framing::CenterOnKoi => [
            (min_corner[0] + max_corner[0]) / 2.0,
            (min_corner[1] + max_corner[1]) / 2.0,
        ],
        Framing::At(pose_center) => pose_center,
    };
    let koi_appearance = KoiAppearance {
        koi_anatomy,
        koi_coat: &koi_coat,
    };
    let mut rgba_pixels = Vec::with_capacity(pond_size.pixel_count());
    for pixel_y in 0..pond_size.height_pixels() {
        for pixel_x in 0..pond_size.width_pixels() {
            let sample_position = [
                f64::from(pixel_x) + 0.5 - f64::from(pond_size.width_pixels()) / 2.0
                    + pose_center[0],
                f64::from(pixel_y) + 0.5 - f64::from(pond_size.height_pixels()) / 2.0
                    + pose_center[1],
            ];
            // Nothing outside the curves' bounds can be covered, so skip sampling it.
            let is_inside_bounds = (0..2).all(|axis_index| {
                (min_corner[axis_index]..=max_corner[axis_index])
                    .contains(&sample_position[axis_index])
            });
            rgba_pixels.push(if is_inside_bounds {
                sample_koi(
                    &body_spine,
                    &fin_curves,
                    sample_position,
                    [pixel_x, pixel_y],
                    &koi_appearance,
                )
            } else {
                [0; 4]
            });
        }
    }
    paint_mouth(
        pond_size,
        &mut rgba_pixels,
        &body_spine,
        koi_body,
        pose_center,
        swim_pose.mouth_opening,
    );
    let fish_pixel_mask: Vec<bool> = rgba_pixels
        .iter()
        .map(|pixel_channels| pixel_channels[3] != 0)
        .collect();
    let whisker_points =
        calculate_whisker_points(&body_spine, koi_anatomy, swim_pose.whisker_sway_radians);
    paint_whiskers(pond_size, &mut rgba_pixels, &whisker_points, pose_center);
    paint_outline(pond_size, &mut rgba_pixels);
    if let Some(feeding_phase) = swim_pose.feeding_phase {
        paint_feeding(
            pond_size,
            &mut rgba_pixels,
            &body_spine,
            koi_anatomy,
            pose_center,
            feeding_phase,
        );
    }
    if swim_pose.depth > 0.0 {
        paint_depth(
            pond_size,
            &mut rgba_pixels,
            &fish_pixel_mask,
            swim_pose.depth,
        );
    }
    KoiFrame {
        pond_size,
        rgba_pixels,
    }
}

pub(super) struct KoiAppearance<'a> {
    pub(super) koi_anatomy: &'a KoiAnatomy,
    pub(super) koi_coat: &'a KoiCoat,
}

fn sample_koi(
    body_spine: &[CurvePoint],
    fin_curves: &[Vec<CurvePoint>],
    sample_position: [f64; 2],
    pixel_position: [u32; 2],
    koi_appearance: &KoiAppearance,
) -> [u8; 4] {
    if let Some(body_sample) = sample_curve(body_spine, sample_position) {
        return shade_body(&body_sample, pixel_position, koi_appearance);
    }
    for fin_curve in fin_curves {
        if let Some(fin_sample) = sample_curve(fin_curve, sample_position) {
            return shade_fin(&fin_sample, pixel_position, koi_appearance.koi_coat);
        }
    }
    [0; 4]
}
