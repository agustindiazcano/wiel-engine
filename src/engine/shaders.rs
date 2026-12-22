//! WGSL sources. Modules are concatenations of the files in `shaders/`, embedded in the binary.
//! `--shader-dir DIR` reads them from disk instead, to try shader changes without rebuilding.

use std::borrow::Cow;

/// Joins `(file name, embedded source)` parts into one module.
pub fn assemble(parts: &[(&str, &'static str)]) -> Cow<'static, str> {
    assemble_from(crate::engine::arg_value("--shader-dir").as_deref(), parts)
}

pub fn assemble_from(dir: Option<&str>, parts: &[(&str, &'static str)]) -> Cow<'static, str> {
    let part = |&(name, embedded): &(&str, &'static str)| -> Cow<'static, str> {
        match dir {
            Some(dir) => {
                let path = std::path::Path::new(dir).join(name);
                std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display())).into()
            }
            None => embedded.into(),
        }
    };
    parts.iter().map(part).collect::<Vec<_>>().concat().into()
}

pub fn module(device: &wgpu::Device, label: &str, source: Cow<'static, str>) -> wgpu::ShaderModule {
    device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some(label), source: wgpu::ShaderSource::Wgsl(source) })
}

/// `wgsl!("common.wgsl", "sky.wgsl")`: the assembled source of one module.
#[macro_export]
macro_rules! wgsl {
    (in $dir:expr; $($file:literal),+ $(,)?) => {
        $crate::engine::shaders::assemble_from($dir, &[$(($file, include_str!(concat!("shaders/", $file)))),+])
    };
    ($($file:literal),+ $(,)?) => {
        $crate::engine::shaders::assemble(&[$(($file, include_str!(concat!("shaders/", $file)))),+])
    };
}
