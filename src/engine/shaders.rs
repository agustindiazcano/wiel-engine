//! WGSL sources. Modules are concatenations of the files in `shaders/`, embedded in the binary.
//! `--shader-dir DIR` reads them from disk instead, to try shader changes without rebuilding.

use std::borrow::Cow;

/// Joins `(file name, embedded source)` parts into one module.
pub fn assemble(parts: &[(&str, &'static str)]) -> Cow<'static, str> {
    assemble_from(crate::engine::arg_value("--shader-dir").as_deref(), parts)
}

/// Files missing in `dir` fall back to the embedded ones.
pub fn assemble_from(dir: Option<&str>, parts: &[(&str, &'static str)]) -> Cow<'static, str> {
    let part = |&(name, embedded): &(&str, &'static str)| -> Cow<'static, str> {
        match dir {
            Some(dir) => {
                let path = std::path::Path::new(dir).join(name);
                match std::fs::read_to_string(&path) {
                    Ok(source) => source.into(),
                    Err(e) if e.kind() == std::io::ErrorKind::NotFound && std::path::Path::new(dir).is_dir() => {
                        println!("[renderer] {} not found, using the embedded one", path.display());
                        embedded.into()
                    }
                    Err(e) => panic!("{}: {e}", path.display()),
                }
            }
            None => embedded.into(),
        }
    };
    parts.iter().map(part).collect::<Vec<_>>().concat().into()
}

pub fn module(device: &wgpu::Device, label: &str, source: Cow<'static, str>) -> wgpu::ShaderModule {
    device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some(label), source: wgpu::ShaderSource::Wgsl(source) })
}

/// Parses and validates a module without a GPU.
pub fn validate(source: &str) -> Result<(), String> {
    use wgpu::naga::{front::wgsl, valid};
    let module = wgsl::parse_str(source).map_err(|e| e.emit_to_string(source))?;
    valid::Validator::new(valid::ValidationFlags::all(), valid::Capabilities::empty())
        .validate(&module)
        .map(|_| ())
        .map_err(|e| e.emit_to_string(source))
}

/// `shader_file!("sky.wgsl")`: `(name, source)` of one embedded file.
macro_rules! shader_file {
    ($file:literal) => {
        ($file, include_str!(concat!("shaders/", $file)))
    };
}
pub(crate) use shader_file;

/// `wgsl!("common.wgsl", "sky.wgsl")`: the assembled source of one module.
#[macro_export]
macro_rules! wgsl {
    (in $dir:expr; $($file:literal),+ $(,)?) => {
        $crate::engine::shaders::assemble_from($dir, &[$($crate::engine::shaders::shader_file!($file)),+])
    };
    ($($file:literal),+ $(,)?) => {
        $crate::engine::shaders::assemble(&[$($crate::engine::shaders::shader_file!($file)),+])
    };
}
