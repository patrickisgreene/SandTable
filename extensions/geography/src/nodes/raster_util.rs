//! Raster grid/band helpers shared by the metadata (`Reproject`/`Bounds`) and raster-processing
//! node files: affine grid math and per-band numeric access independent of `RasterSamples`'s
//! concrete element type.

use bevy::math::DVec2;

use crate::{GridTransform, RasterSamples};

/// Maps a fractional (column, row) grid coordinate to the CRS coordinate at that location, using
/// the standard six-parameter affine geotransform (`origin + col*pixel_size + row*rotation`, with
/// `rotation` carrying the x/y skew terms).
pub(crate) fn forward(transform: &GridTransform, col: f64, row: f64) -> DVec2 {
    DVec2::new(
        transform.origin.x + col * transform.pixel_size.x + row * transform.rotation.x,
        transform.origin.y + col * transform.rotation.y + row * transform.pixel_size.y,
    )
}

/// The 4 grid corners in CRS space, in `(0,0), (width,0), (0,height), (width,height)` order.
pub(crate) fn corners(transform: &GridTransform, width: u32, height: u32) -> [DVec2; 4] {
    let (w, h) = (width as f64, height as f64);
    [
        forward(transform, 0.0, 0.0),
        forward(transform, w, 0.0),
        forward(transform, 0.0, h),
        forward(transform, w, h),
    ]
}

/// The raster's own extent, as the component-wise min/max of its 4 grid corners -- normalizes
/// away a north-up transform's negative `pixel_size.y`.
pub(crate) fn raster_bounds(transform: &GridTransform, width: u32, height: u32) -> (DVec2, DVec2) {
    let corners = corners(transform, width, height);
    let (mut min, mut max) = (corners[0], corners[0]);
    for corner in &corners[1..] {
        min = min.min(*corner);
        max = max.max(*corner);
    }
    (min, max)
}

/// Inverts an axis-aligned (zero-skew) affine transform to recover the fractional (column, row)
/// grid coordinate for a CRS-space point. Returns `None` if the transform has any rotation/skew,
/// which this v1 resampler does not support inverting.
pub(crate) fn inverse_axis_aligned(transform: &GridTransform, point: DVec2) -> Option<(f64, f64)> {
    if transform.rotation.x != 0.0
        || transform.rotation.y != 0.0
        || transform.pixel_size.x == 0.0
        || transform.pixel_size.y == 0.0
    {
        return None;
    }
    Some((
        (point.x - transform.origin.x) / transform.pixel_size.x,
        (point.y - transform.origin.y) / transform.pixel_size.y,
    ))
}

pub(crate) fn band_len(samples: &RasterSamples) -> usize {
    match samples {
        RasterSamples::U8(v) => v.len(),
        RasterSamples::I16(v) => v.len(),
        RasterSamples::U16(v) => v.len(),
        RasterSamples::F32(v) => v.len(),
        RasterSamples::F64(v) => v.len(),
    }
}

pub(crate) fn band_value_f64(samples: &RasterSamples, index: usize) -> f64 {
    match samples {
        RasterSamples::U8(v) => v[index] as f64,
        RasterSamples::I16(v) => v[index] as f64,
        RasterSamples::U16(v) => v[index] as f64,
        RasterSamples::F32(v) => v[index] as f64,
        RasterSamples::F64(v) => v[index],
    }
}

pub(crate) fn is_float_samples(samples: &RasterSamples) -> bool {
    matches!(samples, RasterSamples::F32(_) | RasterSamples::F64(_))
}

/// Builds a new `RasterSamples` of the same concrete numeric kind as `template`, rounding and
/// clamping into range for integer kinds.
pub(crate) fn samples_like(template: &RasterSamples, values: Vec<f64>) -> RasterSamples {
    match template {
        RasterSamples::U8(_) => RasterSamples::U8(
            values
                .iter()
                .map(|v| v.round().clamp(0.0, u8::MAX as f64) as u8)
                .collect(),
        ),
        RasterSamples::I16(_) => RasterSamples::I16(
            values
                .iter()
                .map(|v| v.round().clamp(i16::MIN as f64, i16::MAX as f64) as i16)
                .collect(),
        ),
        RasterSamples::U16(_) => RasterSamples::U16(
            values
                .iter()
                .map(|v| v.round().clamp(0.0, u16::MAX as f64) as u16)
                .collect(),
        ),
        RasterSamples::F32(_) => RasterSamples::F32(values.iter().map(|&v| v as f32).collect()),
        RasterSamples::F64(_) => RasterSamples::F64(values),
    }
}

pub(crate) fn is_no_data(value: f64, no_data: Option<f64>) -> bool {
    no_data.is_some_and(|nd| value == nd || (value.is_nan() && nd.is_nan()))
}
