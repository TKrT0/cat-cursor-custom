use crate::avatar::make_gpui_avatar;
use catcursor_core::engine::{CatConfig, CatEngine, CatMouseInput};
#[cfg(any(target_os = "linux", target_os = "windows", target_os = "macos"))]
use catcursor_core::rig::{CANVAS_H, CANVAS_W};
use catcursor_core::style::{Animal, Style};
#[cfg(any(target_os = "linux", target_os = "windows"))]
use glow::HasContext;
use gpui::RenderImage;
#[cfg(any(target_os = "linux", target_os = "windows", target_os = "macos"))]
use image::{Frame, RgbaImage};
#[cfg(target_os = "linux")]
use khronos_egl as egl;
#[cfg(any(target_os = "linux", target_os = "windows", target_os = "macos"))]
use smallvec::smallvec;
#[cfg(target_os = "windows")]
use std::ffi::CString;
use std::sync::Arc;

const STAGE_W: i32 = 640;
const STAGE_H: i32 = 580;

#[cfg(target_os = "linux")]
struct GlState {
    egl_inst: egl::Instance<egl::Static>,
    display: egl::Display,
    surface: egl::Surface,
    context: egl::Context,
    gl: glow::Context,
    program: glow::Program,
    vao: glow::VertexArray,
    vbo: glow::Buffer,
    prims_tex: glow::Texture,
    fbo: glow::Framebuffer,
    color_tex: glow::Texture,
    u_mvp: Option<glow::UniformLocation>,
    u_uniforms: Option<glow::UniformLocation>,
    u_bounds: Option<glow::UniformLocation>,
    u_prims_tex: Option<glow::UniformLocation>,
    u_alpha: Option<glow::UniformLocation>,
    readback: Vec<u8>,
}

#[cfg(target_os = "linux")]
impl GlState {
    fn init() -> Option<Self> {
        let egl_inst = egl::Instance::new(egl::Static);
        let display = unsafe { egl_inst.get_display(egl::DEFAULT_DISPLAY) }?;
        egl_inst.initialize(display).ok()?;

        let cfg_attribs = [
            egl::SURFACE_TYPE,
            egl::PBUFFER_BIT,
            egl::RED_SIZE,
            8,
            egl::GREEN_SIZE,
            8,
            egl::BLUE_SIZE,
            8,
            egl::ALPHA_SIZE,
            8,
            egl::RENDERABLE_TYPE,
            egl::OPENGL_ES3_BIT,
            egl::NONE,
        ];
        let config = egl_inst.choose_first_config(display, &cfg_attribs).ok()??;
        egl_inst.bind_api(egl::OPENGL_ES_API).ok()?;

        let ctx_attribs = [egl::CONTEXT_CLIENT_VERSION, 3, egl::NONE];
        let context = egl_inst
            .create_context(display, config, None, &ctx_attribs)
            .ok()?;

        let pbuf_attribs = [egl::WIDTH, 16, egl::HEIGHT, 16, egl::NONE];
        let surface = egl_inst
            .create_pbuffer_surface(display, config, &pbuf_attribs)
            .ok()?;

        egl_inst
            .make_current(display, Some(surface), Some(surface), Some(context))
            .ok()?;

        let gl = unsafe {
            glow::Context::from_loader_function(|name| {
                egl_inst
                    .get_proc_address(name)
                    .map(|p| p as *const _)
                    .unwrap_or(std::ptr::null())
            })
        };

        unsafe {
            let vert_src = format!(
                "#version 300 es\nprecision highp float;\n{}",
                include_str!("../../../shaders/cat.vert")
            );
            let frag_src = format!(
                "#version 300 es\nprecision highp float;\n{}",
                include_str!("../../../shaders/cat.frag")
            );

            let vs = gl.create_shader(glow::VERTEX_SHADER).ok()?;
            gl.shader_source(vs, &vert_src);
            gl.compile_shader(vs);
            if !gl.get_shader_compile_status(vs) {
                eprintln!("stage vs error: {}", gl.get_shader_info_log(vs));
                return None;
            }

            let fs = gl.create_shader(glow::FRAGMENT_SHADER).ok()?;
            gl.shader_source(fs, &frag_src);
            gl.compile_shader(fs);
            if !gl.get_shader_compile_status(fs) {
                eprintln!("stage fs error: {}", gl.get_shader_info_log(fs));
                return None;
            }

            let program = gl.create_program().ok()?;
            gl.attach_shader(program, vs);
            gl.attach_shader(program, fs);
            gl.link_program(program);
            gl.delete_shader(vs);
            gl.delete_shader(fs);
            if !gl.get_program_link_status(program) {
                eprintln!("stage link error: {}", gl.get_program_info_log(program));
                return None;
            }

            let u_mvp = gl.get_uniform_location(program, "modelViewProjectionMatrix");
            let u_uniforms = gl.get_uniform_location(program, "u");
            let u_bounds = gl.get_uniform_location(program, "uBounds");
            let u_prims_tex = gl.get_uniform_location(program, "uPrimsTex");
            let u_alpha = gl.get_uniform_location(program, "uAlpha");

            let vao = gl.create_vertex_array().ok()?;
            let vbo = gl.create_buffer().ok()?;
            gl.bind_vertex_array(Some(vao));
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(vbo));

            let fw = STAGE_W as f32;
            let fh = STAGE_H as f32;
            // Fullscreen quad in pixel coords [0..STAGE_W, 0..STAGE_H]
            let verts: [f32; 24] = [
                0.0, 0.0, 0.0, 0.0,
                fw,  0.0, fw,  0.0,
                fw,  fh,  fw,  fh,
                0.0, 0.0, 0.0, 0.0,
                fw,  fh,  fw,  fh,
                0.0, fh,  0.0, fh,
            ];
            let vert_bytes: &[u8] =
                std::slice::from_raw_parts(verts.as_ptr() as *const u8, std::mem::size_of_val(&verts));
            gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, vert_bytes, glow::STATIC_DRAW);
            gl.enable_vertex_attrib_array(0);
            gl.vertex_attrib_pointer_f32(0, 2, glow::FLOAT, false, 16, 0);
            gl.enable_vertex_attrib_array(1);
            gl.vertex_attrib_pointer_f32(1, 2, glow::FLOAT, false, 16, 8);
            gl.bind_vertex_array(None);

            let prims_tex = gl.create_texture().ok()?;
            gl.bind_texture(glow::TEXTURE_2D, Some(prims_tex));
            gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MIN_FILTER, glow::NEAREST as i32);
            gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MAG_FILTER, glow::NEAREST as i32);
            gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE as i32);
            gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE as i32);
            gl.tex_image_2d(
                glow::TEXTURE_2D,
                0,
                glow::RGBA32F as i32,
                5,
                96,
                0,
                glow::RGBA,
                glow::FLOAT,
                glow::PixelUnpackData::Slice(None),
            );

            let color_tex = gl.create_texture().ok()?;
            gl.bind_texture(glow::TEXTURE_2D, Some(color_tex));
            gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MIN_FILTER, glow::LINEAR as i32);
            gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MAG_FILTER, glow::LINEAR as i32);
            gl.tex_image_2d(
                glow::TEXTURE_2D,
                0,
                glow::RGBA8 as i32,
                STAGE_W,
                STAGE_H,
                0,
                glow::RGBA,
                glow::UNSIGNED_BYTE,
                glow::PixelUnpackData::Slice(None),
            );

            let fbo = gl.create_framebuffer().ok()?;
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(fbo));
            gl.framebuffer_texture_2d(
                glow::FRAMEBUFFER,
                glow::COLOR_ATTACHMENT0,
                glow::TEXTURE_2D,
                Some(color_tex),
                0,
            );
            if gl.check_framebuffer_status(glow::FRAMEBUFFER) != glow::FRAMEBUFFER_COMPLETE {
                return None;
            }
            gl.bind_framebuffer(glow::FRAMEBUFFER, None);

            Some(Self {
                egl_inst,
                display,
                surface,
                context,
                gl,
                program,
                vao,
                vbo,
                prims_tex,
                fbo,
                color_tex,
                u_mvp,
                u_uniforms,
                u_bounds,
                u_prims_tex,
                u_alpha,
                readback: vec![0u8; (STAGE_W * STAGE_H * 4) as usize],
            })
        }
    }

    fn render_engine(&mut self, engine: &CatEngine, bounds: [f32; 4], prim_count: u32) -> Option<Arc<RenderImage>> {
        self.egl_inst
            .make_current(self.display, Some(self.surface), Some(self.surface), Some(self.context))
            .ok()?;

        let prims = engine.prims();
        let count = (prim_count as usize).min(prims.len()).min(96);
        if count == 0 {
            return None;
        }

        unsafe {
            let mut u = *engine.uniforms();
            let scale_px = (STAGE_W as f32 / CANVAS_W).min(STAGE_H as f32 / CANVAS_H);
            u.view[0] = scale_px;
            u.view[1] = STAGE_H as f32;

            let gl = &self.gl;
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(self.fbo));
            gl.viewport(0, 0, STAGE_W, STAGE_H);
            gl.clear_color(0.0, 0.0, 0.0, 0.0);
            gl.clear(glow::COLOR_BUFFER_BIT);
            gl.enable(glow::BLEND);
            gl.blend_func(glow::ONE, glow::ONE_MINUS_SRC_ALPHA);

            gl.active_texture(glow::TEXTURE0);
            gl.bind_texture(glow::TEXTURE_2D, Some(self.prims_tex));
            let prim_bytes = std::slice::from_raw_parts(
                prims.as_ptr() as *const u8,
                count * std::mem::size_of::<catcursor_core::rig::Prim>(),
            );
            gl.tex_sub_image_2d(
                glow::TEXTURE_2D,
                0,
                0,
                0,
                5,
                count as i32,
                glow::RGBA,
                glow::FLOAT,
                glow::PixelUnpackData::Slice(Some(prim_bytes)),
            );

            gl.use_program(Some(self.program));
            // Ortho(0, STAGE_W, STAGE_H, 0, -1, 1) -> note Y flip so FBO row 0 is top of image
            // Actually with ortho(0, W, 0, H) row 0 in glReadPixels is already top (y=0)!
            // Let's map y=0 -> NDC -1 (bottom of FBO = row 0 in glReadPixels) and y=H -> NDC +1 (row H-1)!
            // Then glReadPixels reads top-to-bottom directly with ZERO vertical flip needed!
            let fw = STAGE_W as f32;
            let fh = STAGE_H as f32;
            let mvp: [f32; 16] = [
                2.0 / fw, 0.0,      0.0, 0.0,
                0.0,      2.0 / fh, 0.0, 0.0,
                0.0,      0.0,     -1.0, 0.0,
               -1.0,     -1.0,      0.0, 1.0,
            ];
            gl.uniform_matrix_4_f32_slice(self.u_mvp.as_ref(), false, &mvp);
            let u_floats = std::slice::from_raw_parts(&u.view[0] as *const f32, 64);
            gl.uniform_4_f32_slice(self.u_uniforms.as_ref(), u_floats);
            gl.uniform_4_f32(
                self.u_bounds.as_ref(),
                bounds[0],
                bounds[1],
                bounds[2],
                bounds[3],
            );
            gl.uniform_1_i32(self.u_prims_tex.as_ref(), 0);
            gl.uniform_1_f32(self.u_alpha.as_ref(), 1.0);

            gl.bind_vertex_array(Some(self.vao));
            gl.draw_arrays(glow::TRIANGLES, 0, 6);
            gl.bind_vertex_array(None);

            gl.pixel_store_i32(glow::PACK_ALIGNMENT, 4);
            gl.read_pixels(
                0,
                0,
                STAGE_W,
                STAGE_H,
                glow::RGBA,
                glow::UNSIGNED_BYTE,
                glow::PixelPackData::Slice(Some(&mut self.readback)),
            );
            gl.bind_framebuffer(glow::FRAMEBUFFER, None);
        }

        // Single-pass premultiplied RGBA -> straight BGRA for GPUI RenderImage
        let mut bgra = vec![0u8; self.readback.len()];
        for (src, dst) in self.readback.chunks_exact(4).zip(bgra.chunks_exact_mut(4)) {
            let a = src[3];
            if a == 0 {
                // already zeroed
            } else if a == 255 {
                dst[0] = src[2];
                dst[1] = src[1];
                dst[2] = src[0];
                dst[3] = 255;
            } else {
                let af = 255.0 / (a as f32);
                dst[0] = ((src[2] as f32) * af).min(255.0) as u8;
                dst[1] = ((src[1] as f32) * af).min(255.0) as u8;
                dst[2] = ((src[0] as f32) * af).min(255.0) as u8;
                dst[3] = a;
            }
        }
        let img = RgbaImage::from_raw(STAGE_W as u32, STAGE_H as u32, bgra)?;
        Some(Arc::new(RenderImage::new(smallvec![Frame::new(img)])))
    }
}

#[cfg(target_os = "linux")]
impl Drop for GlState {
    fn drop(&mut self) {
        let _ = self.egl_inst.make_current(
            self.display,
            Some(self.surface),
            Some(self.surface),
            Some(self.context),
        );
        unsafe {
            self.gl.delete_framebuffer(self.fbo);
            self.gl.delete_texture(self.color_tex);
            self.gl.delete_texture(self.prims_tex);
            self.gl.delete_buffer(self.vbo);
            self.gl.delete_vertex_array(self.vao);
            self.gl.delete_program(self.program);
        }
        let _ = self.egl_inst.make_current(self.display, None, None, None);
        let _ = self.egl_inst.destroy_surface(self.display, self.surface);
        let _ = self.egl_inst.destroy_context(self.display, self.context);
    }
}

#[cfg(target_os = "windows")]
struct GlState {
    hwnd: windows_sys::Win32::Foundation::HWND,
    hdc: windows_sys::Win32::Graphics::Gdi::HDC,
    hglrc: windows_sys::Win32::Graphics::OpenGL::HGLRC,
    gl: glow::Context,
    program: glow::Program,
    vao: glow::VertexArray,
    vbo: glow::Buffer,
    prims_tex: glow::Texture,
    fbo: glow::Framebuffer,
    color_tex: glow::Texture,
    u_mvp: Option<glow::UniformLocation>,
    u_uniforms: Option<glow::UniformLocation>,
    u_bounds: Option<glow::UniformLocation>,
    u_prims_tex: Option<glow::UniformLocation>,
    u_alpha: Option<glow::UniformLocation>,
    readback: Vec<u8>,
}

#[cfg(target_os = "windows")]
impl GlState {
    fn init() -> Option<Self> {
        use windows_sys::Win32::Graphics::Gdi::{GetDC, ReleaseDC};
        use windows_sys::Win32::Graphics::OpenGL::{
            wglCreateContext, wglDeleteContext, wglGetProcAddress, wglMakeCurrent,
            ChoosePixelFormat, SetPixelFormat, PFD_DOUBLEBUFFER, PFD_DRAW_TO_WINDOW,
            PFD_MAIN_PLANE, PFD_SUPPORT_OPENGL, PFD_TYPE_RGBA, PIXELFORMATDESCRIPTOR,
        };
        use windows_sys::Win32::System::LibraryLoader::{
            GetModuleHandleW, GetProcAddress, LoadLibraryA,
        };
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            CreateWindowExW, DefWindowProcW, DestroyWindow, RegisterClassW, WNDCLASSW,
            WS_OVERLAPPEDWINDOW,
        };

        unsafe {
            let hinst = GetModuleHandleW(std::ptr::null());
            let cls: Vec<u16> = "CatCursorStageWGL\0".encode_utf16().collect();
            let wc = WNDCLASSW {
                style: 0,
                lpfnWndProc: Some(DefWindowProcW),
                cbClsExtra: 0,
                cbWndExtra: 0,
                hInstance: hinst,
                hIcon: std::ptr::null_mut(),
                hCursor: std::ptr::null_mut(),
                hbrBackground: std::ptr::null_mut(),
                lpszMenuName: std::ptr::null(),
                lpszClassName: cls.as_ptr(),
            };
            RegisterClassW(&wc);

            let hwnd = CreateWindowExW(
                0,
                cls.as_ptr(),
                cls.as_ptr(),
                WS_OVERLAPPEDWINDOW,
                0,
                0,
                16,
                16,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                hinst,
                std::ptr::null(),
            );
            if hwnd.is_null() {
                return None;
            }
            let hdc = GetDC(hwnd);
            if hdc.is_null() {
                DestroyWindow(hwnd);
                return None;
            }

            let pfd = PIXELFORMATDESCRIPTOR {
                nSize: std::mem::size_of::<PIXELFORMATDESCRIPTOR>() as u16,
                nVersion: 1,
                dwFlags: PFD_DRAW_TO_WINDOW | PFD_SUPPORT_OPENGL | PFD_DOUBLEBUFFER,
                iPixelType: PFD_TYPE_RGBA,
                cColorBits: 32,
                cRedBits: 0,
                cRedShift: 0,
                cGreenBits: 0,
                cGreenShift: 0,
                cBlueBits: 0,
                cBlueShift: 0,
                cAlphaBits: 8,
                cAlphaShift: 0,
                cAccumBits: 0,
                cAccumRedBits: 0,
                cAccumGreenBits: 0,
                cAccumBlueBits: 0,
                cAccumAlphaBits: 0,
                cDepthBits: 0,
                cStencilBits: 0,
                cAuxBuffers: 0,
                iLayerType: PFD_MAIN_PLANE as u8,
                bReserved: 0,
                dwLayerMask: 0,
                dwVisibleMask: 0,
                dwDamageMask: 0,
            };
            let pf = ChoosePixelFormat(hdc, &pfd);
            if pf == 0 || SetPixelFormat(hdc, pf, &pfd) == 0 {
                ReleaseDC(hwnd, hdc);
                DestroyWindow(hwnd);
                return None;
            }

            let hglrc = wglCreateContext(hdc);
            if hglrc.is_null() || wglMakeCurrent(hdc, hglrc) == 0 {
                if !hglrc.is_null() {
                    wglDeleteContext(hglrc);
                }
                ReleaseDC(hwnd, hdc);
                DestroyWindow(hwnd);
                return None;
            }

            let opengl32 = LoadLibraryA(b"opengl32.dll\0".as_ptr());
            let gl = glow::Context::from_loader_function(|name| {
                let Ok(cname) = CString::new(name) else {
                    return std::ptr::null();
                };
                if let Some(p) = wglGetProcAddress(cname.as_ptr() as *const u8) {
                    let addr = p as usize;
                    if addr > 3 && addr != usize::MAX {
                        return addr as *const _;
                    }
                }
                if !opengl32.is_null() {
                    if let Some(p) = GetProcAddress(opengl32, cname.as_ptr() as *const u8) {
                        return p as *const _;
                    }
                }
                std::ptr::null()
            });

            let vert_src = format!(
                "#version 330 core\n{}",
                include_str!("../../../shaders/cat.vert")
            );
            let frag_src = format!(
                "#version 330 core\n{}",
                include_str!("../../../shaders/cat.frag")
            );

            let vs = gl.create_shader(glow::VERTEX_SHADER).ok()?;
            gl.shader_source(vs, &vert_src);
            gl.compile_shader(vs);
            if !gl.get_shader_compile_status(vs) {
                return None;
            }
            let fs = gl.create_shader(glow::FRAGMENT_SHADER).ok()?;
            gl.shader_source(fs, &frag_src);
            gl.compile_shader(fs);
            if !gl.get_shader_compile_status(fs) {
                return None;
            }
            let program = gl.create_program().ok()?;
            gl.attach_shader(program, vs);
            gl.attach_shader(program, fs);
            gl.link_program(program);
            gl.delete_shader(vs);
            gl.delete_shader(fs);
            if !gl.get_program_link_status(program) {
                return None;
            }

            let u_mvp = gl.get_uniform_location(program, "modelViewProjectionMatrix");
            let u_uniforms = gl.get_uniform_location(program, "u");
            let u_bounds = gl.get_uniform_location(program, "uBounds");
            let u_prims_tex = gl.get_uniform_location(program, "uPrimsTex");
            let u_alpha = gl.get_uniform_location(program, "uAlpha");

            let vao = gl.create_vertex_array().ok()?;
            let vbo = gl.create_buffer().ok()?;
            gl.bind_vertex_array(Some(vao));
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(vbo));
            let fw = STAGE_W as f32;
            let fh = STAGE_H as f32;
            let verts: [f32; 24] = [
                0.0, 0.0, 0.0, 0.0,
                fw,  0.0, fw,  0.0,
                fw,  fh,  fw,  fh,
                0.0, 0.0, 0.0, 0.0,
                fw,  fh,  fw,  fh,
                0.0, fh,  0.0, fh,
            ];
            let vert_bytes = std::slice::from_raw_parts(
                verts.as_ptr() as *const u8,
                std::mem::size_of_val(&verts),
            );
            gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, vert_bytes, glow::STATIC_DRAW);
            gl.enable_vertex_attrib_array(0);
            gl.vertex_attrib_pointer_f32(0, 2, glow::FLOAT, false, 16, 0);
            gl.enable_vertex_attrib_array(1);
            gl.vertex_attrib_pointer_f32(1, 2, glow::FLOAT, false, 16, 8);
            gl.bind_vertex_array(None);

            let prims_tex = gl.create_texture().ok()?;
            gl.bind_texture(glow::TEXTURE_2D, Some(prims_tex));
            gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MIN_FILTER, glow::NEAREST as i32);
            gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MAG_FILTER, glow::NEAREST as i32);
            gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE as i32);
            gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE as i32);
            gl.tex_image_2d(
                glow::TEXTURE_2D,
                0,
                glow::RGBA32F as i32,
                5,
                96,
                0,
                glow::RGBA,
                glow::FLOAT,
                glow::PixelUnpackData::Slice(None),
            );

            let color_tex = gl.create_texture().ok()?;
            gl.bind_texture(glow::TEXTURE_2D, Some(color_tex));
            gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MIN_FILTER, glow::LINEAR as i32);
            gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MAG_FILTER, glow::LINEAR as i32);
            gl.tex_image_2d(
                glow::TEXTURE_2D,
                0,
                glow::RGBA8 as i32,
                STAGE_W,
                STAGE_H,
                0,
                glow::RGBA,
                glow::UNSIGNED_BYTE,
                glow::PixelUnpackData::Slice(None),
            );

            let fbo = gl.create_framebuffer().ok()?;
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(fbo));
            gl.framebuffer_texture_2d(
                glow::FRAMEBUFFER,
                glow::COLOR_ATTACHMENT0,
                glow::TEXTURE_2D,
                Some(color_tex),
                0,
            );
            if gl.check_framebuffer_status(glow::FRAMEBUFFER) != glow::FRAMEBUFFER_COMPLETE {
                return None;
            }
            gl.bind_framebuffer(glow::FRAMEBUFFER, None);

            Some(Self {
                hwnd,
                hdc,
                hglrc,
                gl,
                program,
                vao,
                vbo,
                prims_tex,
                fbo,
                color_tex,
                u_mvp,
                u_uniforms,
                u_bounds,
                u_prims_tex,
                u_alpha,
                readback: vec![0u8; (STAGE_W * STAGE_H * 4) as usize],
            })
        }
    }

    fn render_engine(
        &mut self,
        engine: &CatEngine,
        bounds: [f32; 4],
        prim_count: u32,
    ) -> Option<Arc<RenderImage>> {
        use windows_sys::Win32::Graphics::OpenGL::wglMakeCurrent;
        let prims = engine.prims();
        let count = (prim_count as usize).min(prims.len()).min(96);
        if count == 0 {
            return None;
        }
        unsafe {
            if wglMakeCurrent(self.hdc, self.hglrc) == 0 {
                return None;
            }
            let mut u = *engine.uniforms();
            let scale_px = (STAGE_W as f32 / CANVAS_W).min(STAGE_H as f32 / CANVAS_H);
            u.view[0] = scale_px;
            u.view[1] = STAGE_H as f32;

            let gl = &self.gl;
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(self.fbo));
            gl.viewport(0, 0, STAGE_W, STAGE_H);
            gl.clear_color(0.0, 0.0, 0.0, 0.0);
            gl.clear(glow::COLOR_BUFFER_BIT);
            gl.enable(glow::BLEND);
            gl.blend_func(glow::ONE, glow::ONE_MINUS_SRC_ALPHA);

            gl.active_texture(glow::TEXTURE0);
            gl.bind_texture(glow::TEXTURE_2D, Some(self.prims_tex));
            let prim_bytes = std::slice::from_raw_parts(
                prims.as_ptr() as *const u8,
                count * std::mem::size_of::<catcursor_core::rig::Prim>(),
            );
            gl.tex_sub_image_2d(
                glow::TEXTURE_2D,
                0,
                0,
                0,
                5,
                count as i32,
                glow::RGBA,
                glow::FLOAT,
                glow::PixelUnpackData::Slice(Some(prim_bytes)),
            );

            gl.use_program(Some(self.program));
            let fw = STAGE_W as f32;
            let fh = STAGE_H as f32;
            let mvp: [f32; 16] = [
                2.0 / fw, 0.0,      0.0, 0.0,
                0.0,      2.0 / fh, 0.0, 0.0,
                0.0,      0.0,     -1.0, 0.0,
               -1.0,     -1.0,      0.0, 1.0,
            ];
            gl.uniform_matrix_4_f32_slice(self.u_mvp.as_ref(), false, &mvp);
            let u_floats = std::slice::from_raw_parts(&u.view[0] as *const f32, 64);
            gl.uniform_4_f32_slice(self.u_uniforms.as_ref(), u_floats);
            gl.uniform_4_f32(
                self.u_bounds.as_ref(),
                bounds[0],
                bounds[1],
                bounds[2],
                bounds[3],
            );
            gl.uniform_1_i32(self.u_prims_tex.as_ref(), 0);
            gl.uniform_1_f32(self.u_alpha.as_ref(), 1.0);

            gl.bind_vertex_array(Some(self.vao));
            gl.draw_arrays(glow::TRIANGLES, 0, 6);
            gl.bind_vertex_array(None);

            gl.pixel_store_i32(glow::PACK_ALIGNMENT, 4);
            gl.read_pixels(
                0,
                0,
                STAGE_W,
                STAGE_H,
                glow::RGBA,
                glow::UNSIGNED_BYTE,
                glow::PixelPackData::Slice(Some(&mut self.readback)),
            );
            gl.bind_framebuffer(glow::FRAMEBUFFER, None);
        }

        let mut bgra = vec![0u8; self.readback.len()];
        for (src, dst) in self.readback.chunks_exact(4).zip(bgra.chunks_exact_mut(4)) {
            let a = src[3];
            if a == 0 {
                // already zeroed
            } else if a == 255 {
                dst[0] = src[2];
                dst[1] = src[1];
                dst[2] = src[0];
                dst[3] = 255;
            } else {
                let af = 255.0 / (a as f32);
                dst[0] = ((src[2] as f32) * af).min(255.0) as u8;
                dst[1] = ((src[1] as f32) * af).min(255.0) as u8;
                dst[2] = ((src[0] as f32) * af).min(255.0) as u8;
                dst[3] = a;
            }
        }
        let img = RgbaImage::from_raw(STAGE_W as u32, STAGE_H as u32, bgra)?;
        Some(Arc::new(RenderImage::new(smallvec![Frame::new(img)])))
    }
}

#[cfg(target_os = "windows")]
impl Drop for GlState {
    fn drop(&mut self) {
        use windows_sys::Win32::Graphics::Gdi::ReleaseDC;
        use windows_sys::Win32::Graphics::OpenGL::{wglDeleteContext, wglMakeCurrent};
        use windows_sys::Win32::UI::WindowsAndMessaging::DestroyWindow;
        unsafe {
            let _ = wglMakeCurrent(self.hdc, self.hglrc);
            self.gl.delete_framebuffer(self.fbo);
            self.gl.delete_texture(self.color_tex);
            self.gl.delete_texture(self.prims_tex);
            self.gl.delete_buffer(self.vbo);
            self.gl.delete_vertex_array(self.vao);
            self.gl.delete_program(self.program);
            let _ = wglMakeCurrent(std::ptr::null_mut(), std::ptr::null_mut());
            let _ = wglDeleteContext(self.hglrc);
            let _ = ReleaseDC(self.hwnd, self.hdc);
            let _ = DestroyWindow(self.hwnd);
        }
    }
}

#[cfg(target_os = "macos")]
struct GlState {
    queue: metal::CommandQueue,
    pipeline: metal::RenderPipelineState,
    vert_buf: metal::Buffer,
    color_tex: metal::Texture,
    readback: Vec<u8>,
}

#[cfg(target_os = "macos")]
impl GlState {
    fn init() -> Option<Self> {
        use metal::*;
        let device = Device::system_default()?;
        let queue = device.new_command_queue();

        let src = include_str!("../../../shaders/metal/catcursor.metal");
        let opts = CompileOptions::new();
        let lib = match device.new_library_with_source(src, &opts) {
            Ok(l) => l,
            Err(e) => {
                eprintln!("stage metal compile error: {e}");
                return None;
            }
        };
        let vs = lib.get_function("cat_vs", None).ok()?;
        let fs = lib.get_function("cat_fs", None).ok()?;

        let desc = RenderPipelineDescriptor::new();
        desc.set_vertex_function(Some(&vs));
        desc.set_fragment_function(Some(&fs));
        let att = desc.color_attachments().object_at(0)?;
        att.set_pixel_format(MTLPixelFormat::RGBA8Unorm);
        att.set_blending_enabled(true);
        att.set_rgb_blend_operation(MTLBlendOperation::Add);
        att.set_alpha_blend_operation(MTLBlendOperation::Add);
        att.set_source_rgb_blend_factor(MTLBlendFactor::One);
        att.set_destination_rgb_blend_factor(MTLBlendFactor::OneMinusSourceAlpha);
        att.set_source_alpha_blend_factor(MTLBlendFactor::One);
        att.set_destination_alpha_blend_factor(MTLBlendFactor::OneMinusSourceAlpha);
        let pipeline = device.new_render_pipeline_state(&desc).ok()?;

        let fw = STAGE_W as f32;
        let fh = STAGE_H as f32;
        let verts: [f32; 24] = [
            0.0, 0.0, 0.0, 0.0,
            fw,  0.0, fw,  0.0,
            fw,  fh,  fw,  fh,
            0.0, 0.0, 0.0, 0.0,
            fw,  fh,  fw,  fh,
            0.0, fh,  0.0, fh,
        ];
        let vert_buf = device.new_buffer_with_data(
            verts.as_ptr() as *const _,
            std::mem::size_of_val(&verts) as u64,
            MTLResourceOptions::StorageModeManaged,
        );

        let tex_desc = TextureDescriptor::new();
        tex_desc.set_texture_type(MTLTextureType::D2);
        tex_desc.set_pixel_format(MTLPixelFormat::RGBA8Unorm);
        tex_desc.set_width(STAGE_W as u64);
        tex_desc.set_height(STAGE_H as u64);
        tex_desc.set_storage_mode(MTLStorageMode::Managed);
        tex_desc.set_usage(MTLTextureUsage::RenderTarget | MTLTextureUsage::ShaderRead);
        let color_tex = device.new_texture(&tex_desc);

        Some(Self {
            queue,
            pipeline,
            vert_buf,
            color_tex,
            readback: vec![0u8; (STAGE_W * STAGE_H * 4) as usize],
        })
    }

    fn render_engine(
        &mut self,
        engine: &CatEngine,
        bounds: [f32; 4],
        prim_count: u32,
    ) -> Option<Arc<RenderImage>> {
        use metal::*;
        let prims = engine.prims();
        let count = (prim_count as usize).min(prims.len());
        if count == 0 {
            return None;
        }

        let mut u = *engine.uniforms();
        let scale_px = (STAGE_W as f32 / CANVAS_W).min(STAGE_H as f32 / CANVAS_H);
        u.view[0] = scale_px;
        u.view[1] = STAGE_H as f32;

        #[repr(C)]
        struct FrameParams {
            mvp: [f32; 16],
            bounds: [f32; 4],
            alpha: f32,
            _pad: [f32; 3],
        }
        let fw = STAGE_W as f32;
        let fh = STAGE_H as f32;
        let frame_params = FrameParams {
            mvp: [
                2.0 / fw,  0.0,       0.0, 0.0,
                0.0,      -2.0 / fh,  0.0, 0.0,
                0.0,       0.0,       1.0, 0.0,
               -1.0,       1.0,       0.0, 1.0,
            ],
            bounds,
            alpha: 1.0,
            _pad: [0.0; 3],
        };

        let rp = RenderPassDescriptor::new();
        let ca = rp.color_attachments().object_at(0)?;
        ca.set_texture(Some(&self.color_tex));
        ca.set_load_action(MTLLoadAction::Clear);
        ca.set_store_action(MTLStoreAction::Store);
        ca.set_clear_color(MTLClearColor::new(0.0, 0.0, 0.0, 0.0));

        let cmd = self.queue.new_command_buffer();
        let enc = cmd.new_render_command_encoder(rp);
        enc.set_render_pipeline_state(&self.pipeline);
        enc.set_vertex_buffer(0, Some(&self.vert_buf), 0);
        enc.set_vertex_bytes(
            1,
            std::mem::size_of::<FrameParams>() as u64,
            &frame_params as *const FrameParams as *const _,
        );
        enc.set_fragment_bytes(
            1,
            std::mem::size_of::<FrameParams>() as u64,
            &frame_params as *const FrameParams as *const _,
        );
        enc.set_fragment_bytes(
            2,
            std::mem::size_of::<catcursor_core::rig::Uniforms>() as u64,
            &u as *const _ as *const _,
        );
        enc.set_fragment_bytes(
            3,
            (count * std::mem::size_of::<catcursor_core::rig::Prim>()) as u64,
            prims.as_ptr() as *const _,
        );
        enc.draw_primitives(MTLPrimitiveType::Triangle, 0, 6);
        enc.end_encoding();

        let blit = cmd.new_blit_command_encoder();
        blit.synchronize_resource(&self.color_tex);
        blit.end_encoding();
        cmd.commit();
        cmd.wait_until_completed();

        self.color_tex.get_bytes(
            self.readback.as_mut_ptr() as *mut _,
            (STAGE_W * 4) as u64,
            MTLRegion::new_2d(0, 0, STAGE_W as u64, STAGE_H as u64),
            0,
        );

        let mut bgra = vec![0u8; self.readback.len()];
        for (src, dst) in self.readback.chunks_exact(4).zip(bgra.chunks_exact_mut(4)) {
            let a = src[3];
            if a == 0 {
                // already zeroed
            } else if a == 255 {
                dst[0] = src[2];
                dst[1] = src[1];
                dst[2] = src[0];
                dst[3] = 255;
            } else {
                let af = 255.0 / (a as f32);
                dst[0] = ((src[2] as f32) * af).min(255.0) as u8;
                dst[1] = ((src[1] as f32) * af).min(255.0) as u8;
                dst[2] = ((src[0] as f32) * af).min(255.0) as u8;
                dst[3] = a;
            }
        }
        let img = RgbaImage::from_raw(STAGE_W as u32, STAGE_H as u32, bgra)?;
        Some(Arc::new(RenderImage::new(smallvec![Frame::new(img)])))
    }
}

#[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
struct GlState;

#[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
impl GlState {
    fn init() -> Option<Self> {
        None
    }

    fn render_engine(
        &mut self,
        _engine: &CatEngine,
        _bounds: [f32; 4],
        _prim_count: u32,
    ) -> Option<Arc<RenderImage>> {
        None
    }
}

pub struct StageRenderer {
    engine: CatEngine,
    gl: Option<GlState>,
    current_style: Style,
    pub last_animal_id: i32,
}

impl StageRenderer {
    pub fn new(initial: &Style, toy_id: u32) -> Self {
        let mut engine = CatEngine::new();
        engine.set_preview_mode(true);
        engine.set_config(CatConfig {
            size_percent: 100.0,
            opacity: 1.0,
            hide_pointer: 0,
            show_dot: 0,
            hide_typing: 0,
            allow_sleep: 1,
            toy: toy_id,
        });
        let gl = GlState::init();
        let mut s = Self {
            engine,
            gl,
            current_style: initial.clone(),
            last_animal_id: initial.animal as i32,
        };
        s.set_style(initial);
        s
    }

    pub fn set_style(&mut self, style: &Style) {
        self.current_style = style.clone();
        self.last_animal_id = style.animal as i32;
        self.engine.set_style(style.clone());
    }

    pub fn set_toy(&mut self, toy_id: u32) {
        self.engine.set_config(CatConfig {
            size_percent: 100.0,
            opacity: 1.0,
            hide_pointer: 0,
            show_dot: 0,
            hide_typing: 0,
            allow_sleep: 1,
            toy: toy_id,
        });
    }

    pub fn play_act(&mut self, act_id: u32) {
        self.engine.preview_act_id(act_id);
    }

    pub fn turn(&mut self, delta_rad: f32) {
        self.engine.preview_turn(delta_rad);
    }

    pub fn step_and_render(&mut self, dt: f64) -> Arc<RenderImage> {
        let frame = self.engine.step(dt, CatMouseInput::default());
        self.last_animal_id = frame.animal as i32;

        if self.current_style.animal == Animal::Picture {
            return make_gpui_avatar(&self.current_style, 256);
        }

        if let Some(ref mut gl) = self.gl {
            if let Some(img) = gl.render_engine(&self.engine, frame.canvas_bounds, frame.prim_count) {
                return img;
            }
        }
        make_gpui_avatar(&self.current_style, 256)
    }
}
