//! Passes over the whole frame: the outline, surface feeding, and the underwater tint.

use std::f64::consts::TAU;

use crate::coat::BodyColors;
use crate::pond::PondSize;

use super::anatomy::{KoiAnatomy, interpolate};
use super::curve::{CurvePoint, calculate_forward_direction};
use super::mouth::calculate_mouth_position;
use super::shading::calculate_dither_threshold;
use super::view::FrameView;

/// Surface feeding: ripple rings spreading from the mouth and food pellets drifting in
/// to it, drawn on the water around the koi. Where the frame edge leaves too little
/// room, both shrink toward the mouth instead of running off the edge.
pub(super) fn paint_feeding(
    pond_size: PondSize,
    rgba_pixels: &mut [[u8; 4]],
    body_spine: &[CurvePoint],
    koi_anatomy: &KoiAnatomy,
    body_colors: &BodyColors,
    frame_view: FrameView,
    feeding_phase: f64,
) {
    // A clear pixel between the extras and the frame edge, plus rounding.
    const EDGE_MARGIN_PIXELS: f64 = 2.0;
    let frame_sizes = [
        f64::from(pond_size.width_pixels()),
        f64::from(pond_size.height_pixels()),
    ];
    let mouth_frame_position =
        frame_view.calculate_frame_position(calculate_mouth_position(body_spine));
    let room = [0, 1].map(|axis_index| {
        (mouth_frame_position[axis_index] - EDGE_MARGIN_PIXELS)
            .min(
                frame_sizes[axis_index]
                    - 1.0
                    - EDGE_MARGIN_PIXELS
                    - mouth_frame_position[axis_index],
            )
            .max(0.0)
    });
    let forward_direction = calculate_forward_direction(body_spine, 0);
    let frame_width = pond_size.width_pixels() as usize;
    let mut paint_water = |point: [f64; 2], color: [u8; 4], dither_limit: f64| {
        let [pixel_x, pixel_y] = point.map(f64::floor);
        if !(0.0..frame_sizes[0]).contains(&pixel_x) || !(0.0..frame_sizes[1]).contains(&pixel_y) {
            return;
        }
        let pixel_index = pixel_y as usize * frame_width + pixel_x as usize;
        if rgba_pixels[pixel_index][3] == 0
            && calculate_dither_threshold([pixel_x as u32, pixel_y as u32]) < dither_limit
        {
            rgba_pixels[pixel_index] = color;
        }
    };
    paint_feeding_rings(
        mouth_frame_position,
        room,
        koi_anatomy.body_length_pixels,
        body_colors.pale,
        feeding_phase,
        &mut paint_water,
    );
    paint_feeding_pellets(
        mouth_frame_position,
        room,
        forward_direction,
        body_colors.pellet,
        feeding_phase,
        &mut paint_water,
    );
}

/// Expanding ripple rings in pale shades, scaled to the space around the mouth.
fn paint_feeding_rings(
    mouth: [f64; 2],
    room: [f64; 2],
    body_length_pixels: f64,
    pale_ramp: &[[u8; 4]],
    feeding_phase: f64,
    paint_water: &mut impl FnMut([f64; 2], [u8; 4], f64),
) {
    const RING_COUNT: usize = 3;
    const RING_WIDTH_PER_BODY_LENGTH: f64 = 0.3;
    const RING_START_WIDTH_FRACTION: f64 = 0.25;
    const RING_WIDTH_GROWTH_FRACTION: f64 = 0.6;
    const RING_MAX_WIDTH_FRACTION: f64 = RING_START_WIDTH_FRACTION + RING_WIDTH_GROWTH_FRACTION;
    const RING_HEIGHT_PER_WIDTH: f64 = 0.4;
    const RING_ANGLE_STEP_RADIANS: f64 = 0.035;
    let largest_ring_width =
        body_length_pixels * RING_WIDTH_PER_BODY_LENGTH * RING_MAX_WIDTH_FRACTION;
    let ring_scale = 1.0_f64
        .min(room[0] / largest_ring_width)
        .min(room[1] / (largest_ring_width * RING_HEIGHT_PER_WIDTH));
    for ring_index in 0..RING_COUNT {
        let ring_phase = (feeding_phase + ring_index as f64 / RING_COUNT as f64).fract();
        let ring_width = ring_scale
            * body_length_pixels
            * RING_WIDTH_PER_BODY_LENGTH
            * (RING_START_WIDTH_FRACTION + RING_WIDTH_GROWTH_FRACTION * ring_phase);
        let ring_color = pale_ramp[if ring_index % 2 == 1 { 2 } else { 1 }];
        let mut ring_angle: f64 = 0.0;
        while ring_angle < TAU {
            paint_water(
                [
                    mouth[0] + ring_angle.cos() * ring_width,
                    mouth[1] + ring_angle.sin() * ring_width * RING_HEIGHT_PER_WIDTH,
                ],
                ring_color,
                (1.0 - ring_phase) * 0.75,
            );
            ring_angle += RING_ANGLE_STEP_RADIANS;
        }
    }
}

/// Food pellets drift toward the mouth and vanish before reaching it.
fn paint_feeding_pellets(
    mouth: [f64; 2],
    room: [f64; 2],
    forward_direction: [f64; 2],
    pellet_colors: [[u8; 4]; 2],
    feeding_phase: f64,
    paint_water: &mut impl FnMut([f64; 2], [u8; 4], f64),
) {
    const PELLET_COUNT: usize = 5;
    const PELLET_NEAREST_PIXELS: f64 = 4.0;
    const PELLET_REACH_PIXELS: f64 = 14.0;
    const PELLET_WANDER_PIXELS: f64 = 9.0;
    // Pellets vanish just before they reach the mouth.
    const PELLET_EATEN_LIFE: f64 = 0.92;
    // The second pellet pixel sits one to the right, so leave it room too.
    let farthest_pellet_pixels = PELLET_NEAREST_PIXELS + PELLET_REACH_PIXELS + PELLET_WANDER_PIXELS;
    let pellet_scale = 1.0_f64.min((room[0].min(room[1]) - 1.0).max(0.0) / farthest_pellet_pixels);
    for pellet_index in 0..PELLET_COUNT {
        let life = (feeding_phase + pellet_index as f64 / PELLET_COUNT as f64).fract();
        if life >= PELLET_EATEN_LIFE {
            continue;
        }
        let reach = PELLET_NEAREST_PIXELS + (1.0 - life) * PELLET_REACH_PIXELS;
        let wander = (1.0 - life) * PELLET_WANDER_PIXELS;
        let pellet_point = [
            mouth[0]
                + pellet_scale
                    * (forward_direction[0] * reach + (pellet_index as f64 * 2.1).sin() * wander),
            mouth[1]
                + pellet_scale
                    * (forward_direction[1] * reach + (pellet_index as f64 * 1.7).cos() * wander),
        ];
        paint_water(pellet_point, pellet_colors[0], 1.0);
        paint_water(
            [pellet_point[0] + 1.0, pellet_point[1]],
            pellet_colors[1],
            1.0,
        );
    }
}

/// Under water the koi becomes a blue koi: each body and fin pixel maps its own
/// brightness onto a water-blue scale, the whiskers and outline soften to deep blue,
/// and a dithered share of each drops out, more for the outline.
pub(super) fn paint_depth(
    pond_size: PondSize,
    rgba_pixels: &mut [[u8; 4]],
    fish_pixel_mask: &[bool],
    body_colors: &BodyColors,
    depth: f64,
) {
    let water = body_colors.water;
    let [deep_water, middle_water, shallow_water, outline_water] =
        [water.deep, water.middle, water.shallow, water.outline].map(|water_color| {
            [0, 1, 2].map(|channel_index| f64::from(water_color[channel_index]))
        });
    const FISH_DROPOUT_PER_DEPTH: f64 = 0.15;
    const OUTLINE_DROPOUT_PER_DEPTH: f64 = 0.45;
    const TINT_PER_DEPTH: f64 = 1.15;
    let tint = (depth * TINT_PER_DEPTH).min(1.0);
    let frame_width = pond_size.width_pixels() as usize;
    for (pixel_index, pixel_channels) in rgba_pixels.iter_mut().enumerate() {
        if pixel_channels[3] == 0 {
            continue;
        }
        let is_fish_pixel = fish_pixel_mask[pixel_index];
        let dropout_per_depth = if is_fish_pixel {
            FISH_DROPOUT_PER_DEPTH
        } else {
            OUTLINE_DROPOUT_PER_DEPTH
        };
        let pixel_position = [
            (pixel_index % frame_width) as u32,
            (pixel_index / frame_width) as u32,
        ];
        if calculate_dither_threshold(pixel_position) < depth * dropout_per_depth {
            *pixel_channels = [0; 4];
            continue;
        }
        let original_color =
            [0, 1, 2].map(|channel_index| f64::from(pixel_channels[channel_index]));
        let water_color = if is_fish_pixel {
            let brightness =
                (0.3 * original_color[0] + 0.59 * original_color[1] + 0.11 * original_color[2])
                    / 255.0;
            let (from_color, to_color, blend) = if brightness < 0.5 {
                (deep_water, middle_water, brightness * 2.0)
            } else {
                (middle_water, shallow_water, brightness * 2.0 - 1.0)
            };
            [0, 1, 2].map(|channel_index| {
                interpolate(from_color[channel_index], to_color[channel_index], blend)
            })
        } else {
            outline_water
        };
        for channel_index in 0..3 {
            pixel_channels[channel_index] = interpolate(
                original_color[channel_index],
                water_color[channel_index],
                tint,
            )
            .round() as u8;
        }
    }
}

/// Ink around every painted pixel, on the empty pixels beside it.
pub(super) fn paint_outline(
    pond_size: PondSize,
    rgba_pixels: &mut [[u8; 4]],
    body_colors: &BodyColors,
) {
    let original_pixels = rgba_pixels.to_vec();
    let frame_width = pond_size.width_pixels() as usize;
    for (pixel_index, pixel_channels) in rgba_pixels.iter_mut().enumerate() {
        if original_pixels[pixel_index][3] != 0 {
            continue;
        }
        let pixel_x = pixel_index % frame_width;
        let pixel_y = pixel_index / frame_width;
        let touches_shape = (pixel_x > 0 && original_pixels[pixel_index - 1][3] != 0)
            || (pixel_x + 1 < frame_width && original_pixels[pixel_index + 1][3] != 0)
            || (pixel_y > 0 && original_pixels[pixel_index - frame_width][3] != 0)
            || (pixel_y + 1 < pond_size.height_pixels() as usize
                && original_pixels[pixel_index + frame_width][3] != 0);
        if touches_shape {
            *pixel_channels = body_colors.ink;
        }
    }
}
