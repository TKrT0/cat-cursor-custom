//! Multi-target WGSL shader validation & codegen parity test (Metal MSL, DirectX HLSL, OpenGL GLSL).
//!
//! Ensures every portable shader in `shaders/wgsl/*.wgsl` parses cleanly, passes `naga` validation,
//! and compiles cleanly to MSL (macOS), HLSL (Windows DX11/DX12), and GLSL (Linux OpenGL/GLES).

use naga::back::{glsl, hlsl, msl};
use naga::front::wgsl;
use naga::valid::{Capabilities, ValidationFlags, Validator};

const SHADERS: &[(&str, &str)] = &[
    ("cat.wgsl", include_str!("../../../shaders/wgsl/cat.wgsl")),
    ("spark.wgsl", include_str!("../../../shaders/wgsl/spark.wgsl")),
    ("dot.wgsl", include_str!("../../../shaders/wgsl/dot.wgsl")),
    ("tex.wgsl", include_str!("../../../shaders/wgsl/tex.wgsl")),
];

#[test]
fn wgsl_shaders_validate_and_transpile_to_msl_hlsl_glsl() {
    for &(name, src) in SHADERS {
        let module = wgsl::parse_str(src)
            .unwrap_or_else(|e| panic!("WGSL parse failed for {name}:\n{}", e.emit_to_string(src)));

        let mut validator = Validator::new(ValidationFlags::all(), Capabilities::empty());
        let info = validator
            .validate(&module)
            .unwrap_or_else(|e| panic!("WGSL validation failed for {name}:\n{e:#?}"));

        // 1. Metal Shading Language (macOS)
        let msl_opts = msl::Options::default();
        let msl_pipe = msl::PipelineOptions::default();
        let (msl_out, _) = msl::write_string(&module, &info, &msl_opts, &msl_pipe)
            .unwrap_or_else(|e| panic!("MSL codegen failed for {name}: {e:?}"));
        assert!(
            msl_out.contains("vs_main") && msl_out.contains("fs_main"),
            "{name}: missing entry points in MSL output"
        );

        // 2. DirectX HLSL (Windows)
        let hlsl_opts = hlsl::Options::default();
        let mut hlsl_out = String::new();
        let mut hlsl_writer = hlsl::Writer::new(&mut hlsl_out, &hlsl_opts);
        hlsl_writer
            .write(&module, &info, None)
            .unwrap_or_else(|e| panic!("HLSL codegen failed for {name}: {e:?}"));
        assert!(
            hlsl_out.contains("vs_main") && hlsl_out.contains("fs_main"),
            "{name}: missing entry points in HLSL output"
        );

        // 3. OpenGL 3.30 Core (Desktop) & OpenGL ES 3.00 (Wayland / KWin / WebGL2)
        for ver in [
            glsl::Version::Desktop(330),
            glsl::Version::Embedded {
                version: 300,
                is_webgl: false,
            },
        ] {
            for (stage, ep) in [
                (naga::ShaderStage::Vertex, "vs_main"),
                (naga::ShaderStage::Fragment, "fs_main"),
            ] {
                let mut glsl_out = String::new();
                let glsl_opts = glsl::Options {
                    version: ver,
                    ..Default::default()
                };
                let pipe_opts = glsl::PipelineOptions {
                    shader_stage: stage,
                    entry_point: ep.to_string(),
                    multiview: None,
                };
                let mut glsl_writer = glsl::Writer::new(
                    &mut glsl_out,
                    &module,
                    &info,
                    &glsl_opts,
                    &pipe_opts,
                    naga::proc::BoundsCheckPolicies::default(),
                )
                .unwrap_or_else(|e| {
                    panic!("GLSL writer init failed for {name}::{ep} ({ver:?}): {e:?}")
                });
                glsl_writer
                    .write()
                    .unwrap_or_else(|e| panic!("GLSL codegen failed for {name}::{ep} ({ver:?}): {e:?}"));
                assert!(
                    glsl_out.contains("void main()"),
                    "{name}::{ep} ({ver:?}): missing main() in GLSL output"
                );
            }
        }
    }
}
