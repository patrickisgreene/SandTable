use bevy::{
    asset::RenderAssetUsages,
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};
use smol_str::SmolStr;
use snd_exec::{ExecutionError, PlainValue, PortValues, RuntimeValue};
use snd_graph::{CpuExecute, NodeSpec, PortDescriptor, Ports, ReflectCpuExecute, ReflectNodeSpec};

use super::super::value::{u64_value, value};
use crate::{PortType, Type};

fn ports(colors: &[&str]) -> Ports {
    std::iter::once((
        "width".into(),
        PortDescriptor::input(PortType::exact(Type::U64)),
    ))
    .chain(std::iter::once((
        "height".into(),
        PortDescriptor::input(PortType::exact(Type::U64)),
    )))
    .chain(colors.iter().map(|name| {
        (
            (*name).into(),
            PortDescriptor::input(PortType::exact(Type::Vec4F32)),
        )
    }))
    .chain(std::iter::once((
        "image".into(),
        PortDescriptor::output(PortType::exact(Type::Image)),
    )))
    .collect()
}
fn dimensions(inputs: &PortValues) -> Result<(u32, u32), ExecutionError> {
    let width = u64_value(inputs, "width")?;
    let height = u64_value(inputs, "height")?;
    if width == 0 || height == 0 || width > 16384 || height > 16384 {
        return Err(ExecutionError::NodeFailed {
            message: "image dimensions must be between 1 and 16384".into(),
        });
    }
    Ok((width as u32, height as u32))
}
fn color(inputs: &PortValues, name: &str) -> Result<Vec4, ExecutionError> {
    match value(inputs, name)? {
        PlainValue::Vec4(v) => Ok(*v),
        _ => Err(ExecutionError::NodeFailed {
            message: format!("'{name}' is not a color vector"),
        }),
    }
}
fn byte(value: f32) -> u8 { (value.clamp(0.0, 1.0) * 255.0).round() as u8 }
fn rgba(value: Vec4) -> [u8; 4] { [byte(value.x), byte(value.y), byte(value.z), byte(value.w)] }
fn image(width: u32, height: u32, data: Vec<u8>) -> RuntimeValue {
    RuntimeValue::RawImage(Image::new(
        Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::all(),
    ))
}
fn generated(value: RuntimeValue) -> PortValues { [("image".into(), value)].into() }

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, Reflect)]
#[reflect(Default, NodeSpec, CpuExecute)]
pub struct SolidImage;
impl NodeSpec for SolidImage {
    fn category(&self) -> Option<SmolStr> { Some("Image/Generate".into()) }

    fn ports(&self) -> Ports { ports(&["color"]) }
}
impl CpuExecute for SolidImage {
    fn execute(&self, i: &PortValues) -> Result<PortValues, ExecutionError> {
        let (w, h) = dimensions(i)?;
        let pixel = rgba(color(i, "color")?);
        Ok(generated(image(
            w,
            h,
            pixel
                .into_iter()
                .cycle()
                .take(w as usize * h as usize * 4)
                .collect(),
        )))
    }
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, Reflect)]
#[reflect(Default, NodeSpec, CpuExecute)]
pub struct CheckerImage;
impl NodeSpec for CheckerImage {
    fn category(&self) -> Option<SmolStr> { Some("Image/Generate".into()) }

    fn ports(&self) -> Ports {
        let mut p = ports(&["a", "b"]);
        p.insert(
            "cell_size".into(),
            PortDescriptor::input(PortType::exact(Type::U64)),
        );
        p
    }
}
impl CpuExecute for CheckerImage {
    fn execute(&self, i: &PortValues) -> Result<PortValues, ExecutionError> {
        let (w, h) = dimensions(i)?;
        let a = rgba(color(i, "a")?);
        let b = rgba(color(i, "b")?);
        let cell = u64_value(i, "cell_size")?.max(1) as u32;
        let mut data = Vec::with_capacity(w as usize * h as usize * 4);
        for y in 0..h {
            for x in 0..w {
                data.extend_from_slice(if (x / cell + y / cell) % 2 == 0 {
                    &a
                } else {
                    &b
                });
            }
        }
        Ok(generated(image(w, h, data)))
    }
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, Reflect)]
#[reflect(Default, NodeSpec, CpuExecute)]
pub struct GradientImage;
impl NodeSpec for GradientImage {
    fn category(&self) -> Option<SmolStr> { Some("Image/Generate".into()) }

    fn ports(&self) -> Ports { ports(&["start", "end"]) }
}
impl CpuExecute for GradientImage {
    fn execute(&self, i: &PortValues) -> Result<PortValues, ExecutionError> {
        let (w, h) = dimensions(i)?;
        let a = color(i, "start")?;
        let b = color(i, "end")?;
        let mut data = Vec::with_capacity(w as usize * h as usize * 4);
        for _y in 0..h {
            for x in 0..w {
                data.extend_from_slice(&rgba(
                    a.lerp(b, x as f32 / (w.saturating_sub(1).max(1)) as f32),
                ));
            }
        }
        Ok(generated(image(w, h, data)))
    }
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, Reflect)]
#[reflect(Default, NodeSpec, CpuExecute)]
pub struct NoiseImage;
impl NodeSpec for NoiseImage {
    fn category(&self) -> Option<SmolStr> { Some("Image/Generate".into()) }

    fn ports(&self) -> Ports {
        let mut p = ports(&[]);
        p.insert(
            "seed".into(),
            PortDescriptor::input(PortType::exact(Type::U64)),
        );
        p
    }
}
impl CpuExecute for NoiseImage {
    fn execute(&self, i: &PortValues) -> Result<PortValues, ExecutionError> {
        let (w, h) = dimensions(i)?;
        let mut state = u64_value(i, "seed")?;
        let mut data = Vec::with_capacity(w as usize * h as usize * 4);
        for _ in 0..w as usize * h as usize {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            let v = (state >> 56) as u8;
            data.extend_from_slice(&[v, v, v, 255]);
        }
        Ok(generated(image(w, h, data)))
    }
}
