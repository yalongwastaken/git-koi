//! The view: the part of the pond a frame shows, and the step between pond positions
//! and the frame's pixels.

use crate::pond::PondSize;

/// The part of the pond one frame shows: the pond position at the frame's center, and
/// half the frame's width and height.
#[derive(Clone, Copy)]
pub(super) struct FrameView {
    pose_center: [f64; 2],
    half_frame_sides: [f64; 2],
}

impl FrameView {
    /// The view of a frame of the pond's size centered on `pose_center`.
    pub(super) fn new(pond_size: PondSize, pose_center: [f64; 2]) -> Self {
        Self {
            pose_center,
            half_frame_sides: [
                f64::from(pond_size.width_pixels()) / 2.0,
                f64::from(pond_size.height_pixels()) / 2.0,
            ],
        }
    }

    /// Where a pond position lands in the frame, in pixels from the frame's top left
    /// corner; the pixel it falls in is its floor.
    pub(super) fn calculate_frame_position(&self, pond_position: [f64; 2]) -> [f64; 2] {
        [0, 1].map(|axis_index| {
            pond_position[axis_index] - self.pose_center[axis_index]
                + self.half_frame_sides[axis_index]
        })
    }

    /// The pond position at a pixel's center, where the pixel samples the koi; its frame
    /// position is that center.
    // Inlined: paint_part calls this for every pixel of every part, from another module.
    #[inline]
    pub(super) fn calculate_sample_position(&self, pixel_position: [u32; 2]) -> [f64; 2] {
        [0, 1].map(|axis_index| {
            f64::from(pixel_position[axis_index]) + 0.5 - self.half_frame_sides[axis_index]
                + self.pose_center[axis_index]
        })
    }
}
