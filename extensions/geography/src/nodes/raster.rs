//! Raster processing nodes: `SelectBands`, `CropRaster`, `ResampleRaster`, `SetNoData`. The
//! shared `Reproject` node lives in `metadata.rs` (it also serves vector datasets).

use bevy::{math::DVec2, prelude::*};
use smol_str::SmolStr;
use snd_exec::{ExecutionError, NodeDiagnostic, PortValues};
use snd_graph::{
    CpuExecute, GraphTypeSystem, NodeSpec, NodeVerify, PortDescriptor, Ports, ReflectCpuExecute,
    ReflectNodeSpec, ReflectNodeVerify,
};

use super::{
    raster_util::{band_len, band_value_f64, forward, is_float_samples, is_no_data, samples_like},
    value::{bounds_input, raster_input, raster_output},
};
use crate::{GeographyTypeSystem, GridTransform, PortType, RasterBand, RasterLayer, Type};

fn failed(message: impl Into<String>) -> ExecutionError {
    ExecutionError::NodeFailed {
        message: message.into(),
    }
}

fn validate_raster(raster: &RasterLayer) -> Result<(), ExecutionError> {
    if raster.width == 0 || raster.height == 0 {
        return Err(failed("raster width and height must be greater than zero"));
    }
    let expected_len = (raster.width as usize)
        .checked_mul(raster.height as usize)
        .ok_or_else(|| failed("raster dimensions exceed the supported address space"))?;
    let mut names = std::collections::BTreeSet::new();
    for band in &raster.bands {
        if !names.insert(&band.name) {
            return Err(failed(format!("duplicate raster band '{}'", band.name)));
        }
        let actual_len = band_len(&band.samples);
        if actual_len != expected_len {
            return Err(failed(format!(
                "raster band '{}' has {actual_len} samples, expected {expected_len}",
                band.name
            )));
        }
    }
    Ok(())
}

fn raster_transform_ports() -> Ports {
    [
        (
            "raster".into(),
            PortDescriptor::input(PortType::exact(Type::RasterLayer)),
        ),
        (
            "result".into(),
            PortDescriptor::output(PortType::exact(Type::RasterLayer)),
        ),
    ]
    .into()
}

#[derive(Debug, Default, Clone, PartialEq, Reflect)]
#[reflect(Default, NodeSpec, NodeVerify, CpuExecute)]
pub struct SelectBands {
    pub bands: Vec<SmolStr>,
}
impl NodeVerify for SelectBands {
    fn verify(&self) -> Vec<NodeDiagnostic> {
        let mut seen = std::collections::BTreeSet::new();
        let mut diagnostics = Vec::new();
        for name in &self.bands {
            if name.is_empty() {
                diagnostics.push(NodeDiagnostic::new("band names cannot be empty"));
            } else if !seen.insert(name) {
                diagnostics.push(NodeDiagnostic::new(format!(
                    "band '{name}' is selected more than once"
                )));
            }
        }
        diagnostics
    }
}
impl NodeSpec for SelectBands {
    fn graph_type(&self) -> &str { GeographyTypeSystem::ID }

    fn category(&self) -> Option<SmolStr> { Some("Raster".into()) }

    fn ports(&self) -> Ports { raster_transform_ports() }
}
impl CpuExecute for SelectBands {
    fn execute(&self, inputs: &PortValues) -> Result<PortValues, ExecutionError> {
        let mut raster = raster_input(inputs, "raster")?;
        validate_raster(&raster)?;
        let mut requested = std::collections::BTreeSet::new();
        let mut selected = Vec::with_capacity(self.bands.len());
        for name in &self.bands {
            if !requested.insert(name) {
                return Err(failed(format!("band '{name}' was selected more than once")));
            }
            let Some(band) = raster.bands.iter().find(|band| &band.name == name) else {
                return Err(failed(format!("unknown band '{name}'")));
            };
            selected.push(band.clone());
        }
        raster.bands = selected;
        raster_output("result", raster)
    }
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, Reflect)]
#[reflect(Default, NodeSpec, CpuExecute)]
pub struct CropRaster;
impl NodeSpec for CropRaster {
    fn graph_type(&self) -> &str { GeographyTypeSystem::ID }

    fn category(&self) -> Option<SmolStr> { Some("Raster".into()) }

    fn ports(&self) -> Ports {
        [
            (
                "raster".into(),
                PortDescriptor::input(PortType::exact(Type::RasterLayer)),
            ),
            (
                "bounds".into(),
                PortDescriptor::input(PortType::exact(Type::Bounds)),
            ),
            (
                "result".into(),
                PortDescriptor::output(PortType::exact(Type::RasterLayer)),
            ),
        ]
        .into()
    }
}
impl CpuExecute for CropRaster {
    fn execute(&self, inputs: &PortValues) -> Result<PortValues, ExecutionError> {
        let raster = raster_input(inputs, "raster")?;
        validate_raster(&raster)?;
        let bounds = bounds_input(inputs, "bounds")?;
        let (own_min, own_max) =
            super::raster_util::raster_bounds(&raster.transform, raster.width, raster.height);
        let target_min = DVec2::new(bounds.min.x, bounds.min.y);
        let target_max = DVec2::new(bounds.max.x, bounds.max.y);
        let inter_min = own_min.max(target_min);
        let inter_max = own_max.min(target_max);
        if inter_min.x >= inter_max.x || inter_min.y >= inter_max.y {
            return Err(failed("crop bounds do not intersect the raster's extent"));
        }
        let Some((c0, r0)) = super::raster_util::inverse_axis_aligned(&raster.transform, inter_min)
        else {
            return Err(failed("CropRaster requires a raster with no rotation/skew"));
        };
        let Some((c1, r1)) = super::raster_util::inverse_axis_aligned(&raster.transform, inter_max)
        else {
            return Err(failed("CropRaster requires a raster with no rotation/skew"));
        };
        let col_start = c0.min(c1).floor().clamp(0.0, raster.width as f64) as u32;
        let col_end = c0.max(c1).ceil().clamp(0.0, raster.width as f64) as u32;
        let row_start = r0.min(r1).floor().clamp(0.0, raster.height as f64) as u32;
        let row_end = r0.max(r1).ceil().clamp(0.0, raster.height as f64) as u32;
        if col_end <= col_start || row_end <= row_start {
            return Err(failed("crop bounds do not cover any whole grid cell"));
        }
        let new_width = col_end - col_start;
        let new_height = row_end - row_start;
        let new_origin = forward(&raster.transform, col_start as f64, row_start as f64);
        let new_transform = GridTransform {
            origin:     new_origin,
            pixel_size: raster.transform.pixel_size,
            rotation:   raster.transform.rotation,
        };
        let bands = raster
            .bands
            .iter()
            .map(|band| {
                let mut values = Vec::with_capacity((new_width * new_height) as usize);
                for row in row_start..row_end {
                    for col in col_start..col_end {
                        let index = (row * raster.width + col) as usize;
                        values.push(band_value_f64(&band.samples, index));
                    }
                }
                RasterBand {
                    name:    band.name.clone(),
                    no_data: band.no_data,
                    samples: samples_like(&band.samples, values),
                }
            })
            .collect();
        raster_output(
            "result",
            RasterLayer {
                crs: raster.crs,
                width: new_width,
                height: new_height,
                transform: new_transform,
                bands,
            },
        )
    }
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, Reflect)]
pub enum ResampleMethod {
    #[default]
    Nearest,
    Bilinear,
    Cubic,
    Average,
    Mode,
    Minimum,
    Maximum,
}

/// The source (fractional column, fractional row) a fresh output grid's cell *center* maps to,
/// given the extent is preserved and only the cell count changes.
fn source_center(output_index: u32, output_count: u32, source_count: u32) -> f64 {
    (output_index as f64 + 0.5) * source_count as f64 / output_count as f64
}

fn footprint_range(output_index: u32, output_count: u32, source_count: u32) -> (u32, u32) {
    let start = (output_index as f64 * source_count as f64 / output_count as f64).floor() as i64;
    let end = ((output_index + 1) as f64 * source_count as f64 / output_count as f64).ceil() as i64;
    let start = start.clamp(0, source_count as i64 - 1) as u32;
    let end = end.clamp(start as i64 + 1, source_count as i64) as u32;
    (start, end)
}

fn cubic_kernel(x: f64) -> f64 {
    const A: f64 = -0.5;
    let x = x.abs();
    if x <= 1.0 {
        (A + 2.0) * x.powi(3) - (A + 3.0) * x.powi(2) + 1.0
    } else if x < 2.0 {
        A * x.powi(3) - 5.0 * A * x.powi(2) + 8.0 * A * x - 4.0 * A
    } else {
        0.0
    }
}

fn sample_cell(samples: &crate::RasterSamples, width: u32, height: u32, col: i64, row: i64) -> f64 {
    let col = col.clamp(0, width as i64 - 1) as u32;
    let row = row.clamp(0, height as i64 - 1) as u32;
    band_value_f64(samples, (row * width + col) as usize)
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, Reflect)]
#[reflect(Default, NodeSpec, NodeVerify, CpuExecute)]
pub struct ResampleRaster {
    pub width:  u32,
    pub height: u32,
    pub method: ResampleMethod,
}
impl NodeVerify for ResampleRaster {
    fn verify(&self) -> Vec<NodeDiagnostic> {
        (self.width == 0 || self.height == 0)
            .then(|| NodeDiagnostic::new("width and height must be greater than zero"))
            .into_iter()
            .collect()
    }
}
impl NodeSpec for ResampleRaster {
    fn graph_type(&self) -> &str { GeographyTypeSystem::ID }

    fn category(&self) -> Option<SmolStr> { Some("Raster".into()) }

    fn ports(&self) -> Ports { raster_transform_ports() }
}
impl CpuExecute for ResampleRaster {
    fn execute(&self, inputs: &PortValues) -> Result<PortValues, ExecutionError> {
        let raster = raster_input(inputs, "raster")?;
        validate_raster(&raster)?;
        if self.width == 0 || self.height == 0 {
            return Err(failed(
                "ResampleRaster width/height must be greater than zero",
            ));
        }
        let new_pixel_size = DVec2::new(
            raster.transform.pixel_size.x * raster.width as f64 / self.width as f64,
            raster.transform.pixel_size.y * raster.height as f64 / self.height as f64,
        );
        let new_transform = GridTransform {
            origin:     raster.transform.origin,
            pixel_size: new_pixel_size,
            rotation:   raster.transform.rotation,
        };
        let bands = raster
            .bands
            .iter()
            .map(|band| self.resample_band(band, raster.width, raster.height))
            .collect::<Result<Vec<_>, ExecutionError>>()?;
        raster_output(
            "result",
            RasterLayer {
                crs: raster.crs,
                width: self.width,
                height: self.height,
                transform: new_transform,
                bands,
            },
        )
    }
}
impl ResampleRaster {
    fn resample_band(
        &self,
        band: &RasterBand,
        source_width: u32,
        source_height: u32,
    ) -> Result<RasterBand, ExecutionError> {
        if matches!(
            self.method,
            ResampleMethod::Bilinear | ResampleMethod::Cubic
        ) && !is_float_samples(&band.samples)
        {
            return Err(failed(format!(
                "{:?} resampling requires a floating-point band, found '{}'",
                self.method, band.name
            )));
        }
        let mut values = Vec::with_capacity((self.width * self.height) as usize);
        for row in 0..self.height {
            for col in 0..self.width {
                values.push(self.resample_cell(band, source_width, source_height, col, row)?);
            }
        }
        Ok(RasterBand {
            name:    band.name.clone(),
            no_data: band.no_data,
            samples: samples_like(&band.samples, values),
        })
    }

    fn resample_cell(
        &self,
        band: &RasterBand,
        source_width: u32,
        source_height: u32,
        col: u32,
        row: u32,
    ) -> Result<f64, ExecutionError> {
        let no_data_value = band.no_data.unwrap_or(f64::NAN);
        let sc = source_center(col, self.width, source_width);
        let sr = source_center(row, self.height, source_height);
        match self.method {
            ResampleMethod::Nearest => {
                let value = sample_cell(
                    &band.samples,
                    source_width,
                    source_height,
                    sc.floor() as i64,
                    sr.floor() as i64,
                );
                Ok(value)
            },
            ResampleMethod::Bilinear => {
                let x = sc - 0.5;
                let y = sr - 0.5;
                let x0 = x.floor() as i64;
                let y0 = y.floor() as i64;
                let fx = x - x0 as f64;
                let fy = y - y0 as f64;
                let mut contributing = Vec::with_capacity(4);
                for dy in 0..2 {
                    for dx in 0..2 {
                        contributing.push(sample_cell(
                            &band.samples,
                            source_width,
                            source_height,
                            x0 + dx,
                            y0 + dy,
                        ));
                    }
                }
                if band.no_data.is_some()
                    && contributing.iter().any(|v| is_no_data(*v, band.no_data))
                {
                    return Ok(no_data_value);
                }
                let (v00, v10, v01, v11) = (
                    contributing[0],
                    contributing[1],
                    contributing[2],
                    contributing[3],
                );
                Ok(v00 * (1.0 - fx) * (1.0 - fy)
                    + v10 * fx * (1.0 - fy)
                    + v01 * (1.0 - fx) * fy
                    + v11 * fx * fy)
            },
            ResampleMethod::Cubic => {
                let x = sc - 0.5;
                let y = sr - 0.5;
                let x0 = x.floor() as i64;
                let y0 = y.floor() as i64;
                let fx = x - x0 as f64;
                let fy = y - y0 as f64;
                let mut contributing = Vec::with_capacity(16);
                for dy in -1..3 {
                    for dx in -1..3 {
                        contributing.push(sample_cell(
                            &band.samples,
                            source_width,
                            source_height,
                            x0 + dx,
                            y0 + dy,
                        ));
                    }
                }
                if band.no_data.is_some()
                    && contributing.iter().any(|v| is_no_data(*v, band.no_data))
                {
                    return Ok(no_data_value);
                }
                let mut result = 0.0;
                for dy in -1..3 {
                    let wy = cubic_kernel(fy - dy as f64);
                    for dx in -1..3 {
                        let wx = cubic_kernel(fx - dx as f64);
                        let index = ((dy + 1) * 4 + (dx + 1)) as usize;
                        result += contributing[index] * wx * wy;
                    }
                }
                Ok(result)
            },
            ResampleMethod::Average
            | ResampleMethod::Minimum
            | ResampleMethod::Maximum
            | ResampleMethod::Mode => {
                let (col_start, col_end) = footprint_range(col, self.width, source_width);
                let (row_start, row_end) = footprint_range(row, self.height, source_height);
                let mut values = Vec::new();
                for r in row_start..row_end {
                    for c in col_start..col_end {
                        let value = band_value_f64(&band.samples, (r * source_width + c) as usize);
                        if !is_no_data(value, band.no_data) {
                            values.push(value);
                        }
                    }
                }
                if values.is_empty() {
                    return Ok(no_data_value);
                }
                Ok(match self.method {
                    ResampleMethod::Average => values.iter().sum::<f64>() / values.len() as f64,
                    ResampleMethod::Minimum => values.iter().copied().fold(f64::INFINITY, f64::min),
                    ResampleMethod::Maximum => {
                        values.iter().copied().fold(f64::NEG_INFINITY, f64::max)
                    },
                    ResampleMethod::Mode => mode(&values),
                    _ => unreachable!(),
                })
            },
        }
    }
}

/// Most frequent value (bitwise-exact buckets), ties broken by smallest value.
fn mode(values: &[f64]) -> f64 {
    let mut counts: Vec<(f64, u32)> = Vec::new();
    for &value in values {
        match counts.iter_mut().find(|(v, _)| *v == value) {
            Some((_, count)) => *count += 1,
            None => counts.push((value, 1)),
        }
    }
    counts
        .into_iter()
        .max_by(|(a_value, a_count), (b_value, b_count)| {
            a_count.cmp(b_count).then_with(|| {
                b_value
                    .partial_cmp(a_value)
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
        })
        .map(|(value, _)| value)
        .unwrap_or(0.0)
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Reflect)]
#[reflect(Default, NodeSpec, NodeVerify, CpuExecute)]
pub struct SetNoData {
    pub old: Option<f64>,
    pub new: Option<f64>,
}
impl NodeVerify for SetNoData {
    fn verify(&self) -> Vec<NodeDiagnostic> {
        [self.old, self.new]
            .into_iter()
            .flatten()
            .filter(|value| !value.is_finite())
            .map(|_| NodeDiagnostic::new("nodata values must be finite"))
            .collect()
    }
}
impl NodeSpec for SetNoData {
    fn graph_type(&self) -> &str { GeographyTypeSystem::ID }

    fn category(&self) -> Option<SmolStr> { Some("Raster".into()) }

    fn ports(&self) -> Ports { raster_transform_ports() }
}
impl CpuExecute for SetNoData {
    fn execute(&self, inputs: &PortValues) -> Result<PortValues, ExecutionError> {
        let mut raster = raster_input(inputs, "raster")?;
        validate_raster(&raster)?;
        for band in &mut raster.bands {
            if let Some(old) = self.old {
                let length = band_len(&band.samples);
                let mut values = Vec::with_capacity(length);
                for index in 0..length {
                    let value = band_value_f64(&band.samples, index);
                    let is_old_no_data =
                        is_no_data(value, Some(old)) || is_no_data(value, band.no_data);
                    values.push(if is_old_no_data {
                        self.new.unwrap_or(value)
                    } else {
                        value
                    });
                }
                band.samples = samples_like(&band.samples, values);
            }
            band.no_data = self.new;
        }
        raster_output("result", raster)
    }
}

pub struct RasterNodesPlugin;
impl Plugin for RasterNodesPlugin {
    fn build(&self, app: &mut App) {
        app.register_type::<SelectBands>()
            .register_type::<CropRaster>()
            .register_type::<ResampleMethod>()
            .register_type::<ResampleRaster>()
            .register_type::<SetNoData>();
    }
}

#[cfg(test)]
mod tests {
    use snd_exec::{PlainValue, RuntimeValue};

    use super::*;
    use crate::{Crs, GeoDataset};

    fn raster_inputs() -> PortValues {
        let raster = RasterLayer {
            crs:       Crs::Epsg(3857),
            width:     2,
            height:    2,
            transform: GridTransform {
                origin:     DVec2::ZERO,
                pixel_size: DVec2::ONE,
                rotation:   DVec2::ZERO,
            },
            bands:     vec![RasterBand {
                name:    "value".into(),
                no_data: None,
                samples: crate::RasterSamples::F64(vec![1.0, 2.0, 3.0, 4.0]),
            }],
        };
        [(
            "raster".into(),
            RuntimeValue::Cpu(PlainValue::Raw(
                GeoDataset::Raster(raster).to_raw_value().unwrap(),
            )),
        )]
        .into()
    }

    #[test]
    fn every_resampling_mode_produces_a_valid_sized_band() {
        for method in [
            ResampleMethod::Nearest,
            ResampleMethod::Bilinear,
            ResampleMethod::Cubic,
            ResampleMethod::Average,
            ResampleMethod::Minimum,
            ResampleMethod::Maximum,
            ResampleMethod::Mode,
        ] {
            let outputs = ResampleRaster {
                width: 1,
                height: 1,
                method,
            }
            .execute(&raster_inputs())
            .unwrap();
            let RuntimeValue::Cpu(PlainValue::Raw(raw)) = &outputs["result"] else {
                panic!("resampler did not return a raster")
            };
            let GeoDataset::Raster(raster) = GeoDataset::from_raw_value(raw).unwrap() else {
                panic!("resampler returned the wrong dataset kind")
            };
            assert_eq!((raster.width, raster.height), (1, 1));
            assert_eq!(band_len(&raster.bands[0].samples), 1);
        }
    }
}
