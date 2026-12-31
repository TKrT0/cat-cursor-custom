//! EGL / OpenGL ES 3.0 direct-to-surface renderer for `wlr-layer-shell` outputs.

use super::fx::LayerFx;
use super::wayland::LayerOutput;
use catcursor_core::engine::{CatEngine, CatFrameOut};
use catcursor_core::fx2d::project_toy_screen;
use catcursor_core::powers::Spark;
use catcursor_core::rig::Prim;
use glow::HasContext;
use khronos_egl as egl;
use std::cell::Cell;
use wayland_client::{Connection, Proxy};
use wayland_egl::WlEglSurface;

const MAX_SPARKS: usize = 192;

pub(super) struct LayerGl {
    pub egl_inst: egl::Instance<egl::Static>,
    pub display: egl::Display,
    config: egl::Config,
    context: egl::Context,
    gl: glow::Context,
    cat_prog: glow::Program,
    spark_prog: glow::Program,
    dot_prog: glow::Program,
    tex_prog: glow::Program,
    vao: glow::VertexArray,
    vbo: glow::Buffer,
    prims_tex: glow::Texture,
    sparks_tex: glow::Texture,
    fx_tex: glow::Texture,
    fx_tex_size: Cell<(i32, i32)>,
    u_mvp: Option<glow::UniformLocation>,
    u_uniforms: Option<glow::UniformLocation>,
    u_bounds: Option<glow::UniformLocation>,
    u_prims_tex: Option<glow::UniformLocation>,
    u_alpha: Option<glow::UniformLocation>,
    u_spark_mvp: Option<glow::UniformLocation>,
    u_spark_tex: Option<glow::UniformLocation>,
    u_spark_alpha: Option<glow::UniformLocation>,
    u_dot_mvp: Option<glow::UniformLocation>,
    u_dot_radius: Option<glow::UniformLocation>,
    u_dot_alpha: Option<glow::UniformLocation>,
    u_tex_mvp: Option<glow::UniformLocation>,
    u_tex_sampler: Option<glow::UniformLocation>,
    u_tex_alpha: Option<glow::UniformLocation>,
    spark_verts: Vec<f32>,
}

unsafe fn compile_es3_program(
    gl: &glow::Context,
    vert_body: &str,
    frag_body: &str,
) -> Option<glow::Program> {
    let vert_src = format!("#version 300 es\nprecision highp float;\n{vert_body}");
    let frag_src = format!("#version 300 es\nprecision highp float;\n{frag_body}");
    unsafe {
        let vs = gl.create_shader(glow::VERTEX_SHADER).ok()?;
        gl.shader_source(vs, &vert_src);
        gl.compile_shader(vs);
        if !gl.get_shader_compile_status(vs) {
            gl.delete_shader(vs);
            return None;
        }
        let fs = gl.create_shader(glow::FRAGMENT_SHADER).ok()?;
        gl.shader_source(fs, &frag_src);
        gl.compile_shader(fs);
        if !gl.get_shader_compile_status(fs) {
            gl.delete_shader(vs);
            gl.delete_shader(fs);
            return None;
        }
        let prog = gl.create_program().ok()?;
        gl.attach_shader(prog, vs);
        gl.attach_shader(prog, fs);
        gl.link_program(prog);
        gl.delete_shader(vs);
        gl.delete_shader(fs);
        if !gl.get_program_link_status(prog) {
            gl.delete_program(prog);
            return None;
        }
        Some(prog)
    }
}

unsafe fn create_float_tex(gl: &glow::Context, w: i32, h: i32) -> Option<glow::Texture> {
    unsafe {
        let tex = gl.create_texture().ok()?;
        gl.bind_texture(glow::TEXTURE_2D, Some(tex));
        gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MIN_FILTER, glow::NEAREST as i32);
        gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MAG_FILTER, glow::NEAREST as i32);
        gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE as i32);
        gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE as i32);
        gl.tex_image_2d(
            glow::TEXTURE_2D,
            0,
            glow::RGBA32F as i32,
            w,
            h,
            0,
            glow::RGBA,
            glow::FLOAT,
            glow::PixelUnpackData::Slice(None),
        );
        Some(tex)
    }
}

impl LayerGl {
    pub fn init(conn: &Connection) -> Option<Self> {
        let egl_inst = egl::Instance::new(egl::Static);
        let wl_dpy = conn.backend().display_ptr() as egl::NativeDisplayType;
        let display = unsafe { egl_inst.get_display(wl_dpy) }?;
        egl_inst.initialize(display).ok()?;

        let cfg_attribs = [
            egl::SURFACE_TYPE,
            egl::WINDOW_BIT,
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

        // Surfaceless make_current (EGL_KHR_surfaceless_context, standard on Mesa/Wayland)
        egl_inst
            .make_current(display, None, None, Some(context))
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
            let cat_prog = compile_es3_program(
                &gl,
                include_str!("../../../../../../shaders/cat.vert"),
                include_str!("../../../../../../shaders/cat.frag"),
            )?;
            let spark_prog = compile_es3_program(
                &gl,
                include_str!("../../../../../../shaders/spark.vert"),
                include_str!("../../../../../../shaders/spark.frag"),
            )?;
            let dot_prog = compile_es3_program(
                &gl,
                include_str!("../../../../../../shaders/cat.vert"),
                include_str!("../../../../../../shaders/dot.frag"),
            )?;
            let tex_prog = compile_es3_program(
                &gl,
                include_str!("../../../../../../shaders/cat.vert"),
                include_str!("../../../../../../shaders/tex.frag"),
            )?;

            let u_mvp = gl.get_uniform_location(cat_prog, "modelViewProjectionMatrix");
            let u_uniforms = gl.get_uniform_location(cat_prog, "u");
            let u_bounds = gl.get_uniform_location(cat_prog, "uBounds");
            let u_prims_tex = gl.get_uniform_location(cat_prog, "uPrimsTex");
            let u_alpha = gl.get_uniform_location(cat_prog, "uAlpha");

            let u_spark_mvp = gl.get_uniform_location(spark_prog, "modelViewProjectionMatrix");
            let u_spark_tex = gl.get_uniform_location(spark_prog, "uSparksTex");
            let u_spark_alpha = gl.get_uniform_location(spark_prog, "uAlpha");

            let u_dot_mvp = gl.get_uniform_location(dot_prog, "modelViewProjectionMatrix");
            let u_dot_radius = gl.get_uniform_location(dot_prog, "uRadius");
            let u_dot_alpha = gl.get_uniform_location(dot_prog, "uAlpha");

            let u_tex_mvp = gl.get_uniform_location(tex_prog, "modelViewProjectionMatrix");
            let u_tex_sampler = gl.get_uniform_location(tex_prog, "uTex");
            let u_tex_alpha = gl.get_uniform_location(tex_prog, "uAlpha");

            let vao = gl.create_vertex_array().ok()?;
            let vbo = gl.create_buffer().ok()?;
            gl.bind_vertex_array(Some(vao));
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(vbo));
            gl.enable_vertex_attrib_array(0);
            gl.vertex_attrib_pointer_f32(0, 2, glow::FLOAT, false, 16, 0);
            gl.enable_vertex_attrib_array(1);
            gl.vertex_attrib_pointer_f32(1, 2, glow::FLOAT, false, 16, 8);
            gl.bind_vertex_array(None);

            let prims_tex = create_float_tex(&gl, 5, 96)?;
            let sparks_tex = create_float_tex(&gl, 3, MAX_SPARKS as i32)?;

            let fx_tex = gl.create_texture().ok()?;
            gl.bind_texture(glow::TEXTURE_2D, Some(fx_tex));
            gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MIN_FILTER, glow::LINEAR as i32);
            gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MAG_FILTER, glow::LINEAR as i32);
            gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE as i32);
            gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE as i32);

            Some(Self {
                egl_inst,
                display,
                config,
                context,
                gl,
                cat_prog,
                spark_prog,
                dot_prog,
                tex_prog,
                vao,
                vbo,
                prims_tex,
                sparks_tex,
                fx_tex,
                fx_tex_size: Cell::new((0, 0)),
                u_mvp,
                u_uniforms,
                u_bounds,
                u_prims_tex,
                u_alpha,
                u_spark_mvp,
                u_spark_tex,
                u_spark_alpha,
                u_dot_mvp,
                u_dot_radius,
                u_dot_alpha,
                u_tex_mvp,
                u_tex_sampler,
                u_tex_alpha,
                spark_verts: Vec::with_capacity(MAX_SPARKS * 24),
            })
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_tex_quad(
        &self,
        mvp: &[f32; 16],
        rgba: &[u8],
        tex_w: i32,
        tex_h: i32,
        left: f32,
        top: f32,
        w: f32,
        h: f32,
        alpha: f32,
    ) {
        unsafe {
            let gl = &self.gl;
            gl.active_texture(glow::TEXTURE0);
            gl.bind_texture(glow::TEXTURE_2D, Some(self.fx_tex));
            if self.fx_tex_size.get() == (tex_w, tex_h) {
                gl.tex_sub_image_2d(
                    glow::TEXTURE_2D,
                    0,
                    0,
                    0,
                    tex_w,
                    tex_h,
                    glow::RGBA,
                    glow::UNSIGNED_BYTE,
                    glow::PixelUnpackData::Slice(Some(rgba)),
                );
            } else {
                gl.tex_image_2d(
                    glow::TEXTURE_2D,
                    0,
                    glow::RGBA8 as i32,
                    tex_w,
                    tex_h,
                    0,
                    glow::RGBA,
                    glow::UNSIGNED_BYTE,
                    glow::PixelUnpackData::Slice(Some(rgba)),
                );
                self.fx_tex_size.set((tex_w, tex_h));
            }

            let r = left + w;
            let b = top + h;
            let verts: [f32; 24] = [
                left, top, 0.0, 0.0,
                r,    top, 1.0, 0.0,
                r,    b,   1.0, 1.0,
                left, top, 0.0, 0.0,
                r,    b,   1.0, 1.0,
                left, b,   0.0, 1.0,
            ];
            let vbytes = std::slice::from_raw_parts(
                verts.as_ptr() as *const u8,
                std::mem::size_of_val(&verts),
            );
            gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, vbytes, glow::STREAM_DRAW);
            gl.use_program(Some(self.tex_prog));
            gl.uniform_matrix_4_f32_slice(self.u_tex_mvp.as_ref(), false, mvp);
            gl.uniform_1_i32(self.u_tex_sampler.as_ref(), 0);
            gl.uniform_1_f32(self.u_tex_alpha.as_ref(), alpha);
            gl.draw_arrays(glow::TRIANGLES, 0, 6);
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn render_output(
        &mut self,
        out: &mut LayerOutput,
        engine: &CatEngine,
        frame: &CatFrameOut,
        fx: &mut LayerFx,
        picture_path: &str,
        says_text: &str,
        mouse_x: f32,
        mouse_y: f32,
        draw_dot: bool,
        look_red: bool,
        opacity: f32,
        elapsed_secs: f32,
    ) {
        let (ox, oy, ow, oh) = out.logical_bounds();
        let eff_scale = out.effective_scale();
        let (buf_w, buf_h) = out.buffer_dimensions();
        if buf_w < 16 || buf_h < 16 {
            return;
        }

        let dirty_logical = compute_local_dirty_rect(
            engine,
            frame,
            ox as f32,
            oy as f32,
            ow as f32,
            oh as f32,
            mouse_x,
            mouse_y,
            draw_dot,
        );
        let Some((dl, dt, dr, db)) = dirty_logical else {
            out.detach_and_release_egl(&self.egl_inst, self.display);
            return;
        };

        let need_create =
            out.egl_surface.is_none() || out.egl_buf_w != buf_w || out.egl_buf_h != buf_h;
        let first_frame = !out.mapped || need_create;
        if need_create {
            out.detach_and_release_egl(&self.egl_inst, self.display);
            let Some(ref wl_surf) = out.surface else {
                return;
            };
            if out.uses_fractional_viewport() {
                wl_surf.set_buffer_scale(1);
                if let Some(ref vp) = out.viewport {
                    vp.set_destination(ow, oh);
                }
            } else {
                wl_surf.set_buffer_scale(out.scale.max(1));
            }
            let Ok(egl_win) = WlEglSurface::new(wl_surf.id(), buf_w, buf_h) else {
                return;
            };
            let Ok(egl_surf) = (unsafe {
                self.egl_inst.create_window_surface(
                    self.display,
                    self.config,
                    egl_win.ptr() as egl::NativeWindowType,
                    None,
                )
            }) else {
                return;
            };
            out.egl_window = Some(egl_win);
            out.egl_surface = Some(egl_surf);
            out.egl_buf_w = buf_w;
            out.egl_buf_h = buf_h;
        }

        let Some(egl_surf) = out.egl_surface else {
            return;
        };
        if self
            .egl_inst
            .make_current(self.display, Some(egl_surf), Some(egl_surf), Some(self.context))
            .is_err()
        {
            return;
        }
        let _ = self.egl_inst.swap_interval(self.display, 0);

        let curr_px = (
            ((dl * eff_scale).floor() as i32 - 2).clamp(0, buf_w),
            ((dt * eff_scale).floor() as i32 - 2).clamp(0, buf_h),
            ((dr * eff_scale).ceil() as i32 + 2).clamp(0, buf_w),
            ((db * eff_scale).ceil() as i32 + 2).clamp(0, buf_h),
        );
        let draw_x = curr_px.0;
        let draw_y_top = curr_px.1;
        let draw_w = (curr_px.2 - curr_px.0).max(1);
        let draw_h = (curr_px.3 - curr_px.1).max(1);
        let draw_y_gl = (buf_h - (draw_y_top + draw_h)).max(0);

        // Union with previous dirty rect for Wayland surface damage hint
        let dmg_px = if first_frame {
            (0, 0, buf_w, buf_h)
        } else if let Some(prev) = out.prev_dirty {
            (
                prev.0.min(curr_px.0),
                prev.1.min(curr_px.1),
                prev.2.max(curr_px.2),
                prev.3.max(curr_px.3),
            )
        } else {
            curr_px
        };

        let fw = ow as f32;
        let fh = oh as f32;
        let fx0 = ox as f32;
        let fy0 = oy as f32;
        // Screen Y-down [ox..ox+ow, oy..oy+oh] -> GL NDC [-1..+1, +1..-1]
        let mvp: [f32; 16] = [
            2.0 / fw,
            0.0,
            0.0,
            0.0,
            0.0,
            -2.0 / fh,
            0.0,
            0.0,
            0.0,
            0.0,
            -1.0,
            0.0,
            -(2.0 * fx0 + fw) / fw,
            (2.0 * fy0 + fh) / fh,
            0.0,
            1.0,
        ];
        let alpha = (frame.alpha * opacity).clamp(0.0, 1.0);

        unsafe {
            let gl = &self.gl;
            gl.viewport(0, 0, buf_w, buf_h);
            // Full-buffer fast clear is required on Wayland double/triple-buffered EGL
            // swapchains (EGL_BUFFER_DESTROYED); scissor-only clear leaves uninitialized
            // or stale frames on rotated backbuffers.
            gl.disable(glow::SCISSOR_TEST);
            gl.clear_color(0.0, 0.0, 0.0, 0.0);
            gl.clear(glow::COLOR_BUFFER_BIT);

            gl.enable(glow::SCISSOR_TEST);
            gl.scissor(draw_x, draw_y_gl, draw_w, draw_h);
            gl.enable(glow::BLEND);
            gl.blend_func(glow::ONE, glow::ONE_MINUS_SRC_ALPHA);
            gl.bind_vertex_array(Some(self.vao));
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(self.vbo));

            // 1. Batched superhero particle sparks
            if frame.spark_count > 0 && alpha > 0.005 {
                let all_sparks = engine.sparks();
                let count = (frame.spark_count as usize).min(all_sparks.len()).min(MAX_SPARKS);
                if count > 0 {
                    let sparks = &all_sparks[..count];
                    let spark_bytes = std::slice::from_raw_parts(
                        sparks.as_ptr() as *const u8,
                        count * std::mem::size_of::<Spark>(),
                    );
                    gl.active_texture(glow::TEXTURE0);
                    gl.bind_texture(glow::TEXTURE_2D, Some(self.sparks_tex));
                    gl.tex_sub_image_2d(
                        glow::TEXTURE_2D,
                        0,
                        0,
                        0,
                        3,
                        count as i32,
                        glow::RGBA,
                        glow::FLOAT,
                        glow::PixelUnpackData::Slice(Some(spark_bytes)),
                    );

                    self.spark_verts.clear();
                    for (i, sp) in sparks.iter().enumerate() {
                        let (ax, ay, bx, by) = (sp.ab[0], sp.ab[1], sp.ab[2], sp.ab[3]);
                        let mut dx = bx - ax;
                        let mut dy = by - ay;
                        let len = dx.hypot(dy);
                        if len > 0.001 {
                            dx /= len;
                            dy /= len;
                        } else {
                            dx = 1.0;
                            dy = 0.0;
                        }
                        let r = sp.shape[0].max(sp.shape[1]);
                        let pad = if sp.shape[2] < 0.5 {
                            r * 4.0 + 3.0
                        } else {
                            r * 1.5 + 2.0
                        };
                        let nx = -dy;
                        let ny = dx;
                        let idx_f = i as f32;
                        let corner = |cx: f32, cy: f32| -> (f32, f32) {
                            let base_x = if cx > 0.0 { bx } else { ax };
                            let base_y = if cx > 0.0 { by } else { ay };
                            (
                                base_x + dx * cx * pad + nx * cy * pad,
                                base_y + dy * cx * pad + ny * cy * pad,
                            )
                        };
                        let p0 = corner(-1.0, -1.0);
                        let p1 = corner(1.0, -1.0);
                        let p2 = corner(1.0, 1.0);
                        let p3 = corner(-1.0, 1.0);
                        self.spark_verts.extend_from_slice(&[
                            p0.0, p0.1, idx_f, 0.0,
                            p1.0, p1.1, idx_f, 0.0,
                            p2.0, p2.1, idx_f, 0.0,
                            p0.0, p0.1, idx_f, 0.0,
                            p2.0, p2.1, idx_f, 0.0,
                            p3.0, p3.1, idx_f, 0.0,
                        ]);
                    }
                    let vbytes = std::slice::from_raw_parts(
                        self.spark_verts.as_ptr() as *const u8,
                        self.spark_verts.len() * std::mem::size_of::<f32>(),
                    );
                    gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, vbytes, glow::STREAM_DRAW);
                    gl.use_program(Some(self.spark_prog));
                    gl.uniform_matrix_4_f32_slice(self.u_spark_mvp.as_ref(), false, &mvp);
                    gl.uniform_1_i32(self.u_spark_tex.as_ref(), 0);
                    gl.uniform_1_f32(self.u_spark_alpha.as_ref(), alpha);
                    gl.draw_arrays(glow::TRIANGLES, 0, (count * 6) as i32);
                }
            }

            // 2. Throwable yarn ball
            let yarn = engine.yarn_state();
            if yarn.present != 0 {
                let (rgba, yw, yh) = fx.render_yarn(yarn.spin, look_red);
                let yl = yarn.x as f32 - (yw as f32) * 0.5;
                let yt = yarn.y as f32 - (yh as f32) * 0.5;
                self.draw_tex_quad(&mvp, rgba, yw, yh, yl, yt, yw as f32, yh as f32, opacity);
            }

            // 2b. Idle toy behind companion (when companion faces away / above toy)
            let toy_spot = engine.toy_spot();
            let toy_pose = project_toy_screen(frame, &toy_spot);
            if let Some(ref tp) = toy_pose {
                if tp.behind_cat {
                    let (rgba, tl, tt, tw, th) = fx.render_toy(tp, look_red);
                    let draw_sz = (tw as f32) * tp.scale.clamp(0.45, 2.2) * 0.72;
                    self.draw_tex_quad(
                        &mvp,
                        rgba,
                        tw,
                        th,
                        tl,
                        tt,
                        draw_sz,
                        draw_sz,
                        tp.alpha * opacity,
                    );
                }
            }

            // 3. Companion SDF body or Picture Sticker
            if frame.is_picture != 0 && alpha > 0.005 {
                let st = engine.sticker();
                if let Some((rgba, sw_img, sh_img)) = fx.load_sticker(picture_path) {
                    let base = 110.0 * frame.scale;
                    let draw_w = (base * st.sx.abs().max(0.2)).max(16.0);
                    let draw_h = (base * st.sy.abs().max(0.2)).max(16.0);
                    let cx = frame.quad_left as f32 + (120.0 + st.x) * frame.scale;
                    let cy = frame.quad_top as f32 + (220.0 - (58.0 + 48.0 + st.y)) * frame.scale;
                    self.draw_tex_quad(
                        &mvp,
                        rgba,
                        sw_img as i32,
                        sh_img as i32,
                        cx - draw_w * 0.5,
                        cy - draw_h * 0.5,
                        draw_w,
                        draw_h,
                        alpha,
                    );
                }
            } else if frame.prim_count > 0 && alpha > 0.005 {
                let prims = engine.prims();
                let count = (frame.prim_count as usize).min(prims.len()).min(96);
                if count > 0 {
                    let mut u = *engine.uniforms();
                    let qw = frame.quad_width as f32;
                    let qh = frame.quad_height as f32;
                    u.view[0] = frame.scale;
                    u.view[1] = qh;

                    let prim_bytes = std::slice::from_raw_parts(
                        prims.as_ptr() as *const u8,
                        count * std::mem::size_of::<Prim>(),
                    );
                    gl.active_texture(glow::TEXTURE0);
                    gl.bind_texture(glow::TEXTURE_2D, Some(self.prims_tex));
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

                    let l = frame.quad_left as f32;
                    let t = frame.quad_top as f32;
                    let r = l + qw;
                    let b = t + qh;
                    let cat_verts: [f32; 24] = [
                        l, t, 0.0, 0.0,
                        r, t, qw,  0.0,
                        r, b, qw,  qh,
                        l, t, 0.0, 0.0,
                        r, b, qw,  qh,
                        l, b, 0.0, qh,
                    ];
                    let cbytes = std::slice::from_raw_parts(
                        cat_verts.as_ptr() as *const u8,
                        std::mem::size_of_val(&cat_verts),
                    );
                    gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, cbytes, glow::STREAM_DRAW);
                    gl.use_program(Some(self.cat_prog));
                    gl.uniform_matrix_4_f32_slice(self.u_mvp.as_ref(), false, &mvp);
                    let u_floats = std::slice::from_raw_parts(&u.view[0] as *const f32, 64);
                    gl.uniform_4_f32_slice(self.u_uniforms.as_ref(), u_floats);
                    gl.uniform_4_f32(
                        self.u_bounds.as_ref(),
                        frame.canvas_bounds[0],
                        frame.canvas_bounds[1],
                        frame.canvas_bounds[2],
                        frame.canvas_bounds[3],
                    );
                    gl.uniform_1_i32(self.u_prims_tex.as_ref(), 0);
                    gl.uniform_1_f32(self.u_alpha.as_ref(), alpha);
                    gl.draw_arrays(glow::TRIANGLES, 0, 6);
                }
            }

            // 3b. Idle toy in front of companion
            if let Some(ref tp) = toy_pose {
                if !tp.behind_cat {
                    let (rgba, tl, tt, tw, th) = fx.render_toy(tp, look_red);
                    let draw_sz = (tw as f32) * tp.scale.clamp(0.45, 2.2) * 0.72;
                    self.draw_tex_quad(
                        &mvp,
                        rgba,
                        tw,
                        th,
                        tl,
                        tt,
                        draw_sz,
                        draw_sz,
                        tp.alpha * opacity,
                    );
                }
            }

            // 4. 2D emotion FX (Zzz, hearts, dizzy stars, meow speech bubble with text, tap rays)
            if let Some((rgba, fx_l, fx_t, fx_w, fx_h)) =
                fx.render_fx(frame, says_text, elapsed_secs)
            {
                self.draw_tex_quad(
                    &mvp,
                    rgba,
                    fx_w,
                    fx_h,
                    fx_l,
                    fx_t,
                    fx_w as f32,
                    fx_h as f32,
                    alpha,
                );
            }

            // 5. Subtle pointer click dot
            if draw_dot && alpha > 0.005 {
                let rad = 10.0f32;
                let dl = mouse_x - rad;
                let dt = mouse_y - rad;
                let dr = mouse_x + rad;
                let db = mouse_y + rad;
                let dot_verts: [f32; 24] = [
                    dl, dt, -rad, -rad,
                    dr, dt,  rad, -rad,
                    dr, db,  rad,  rad,
                    dl, dt, -rad, -rad,
                    dr, db,  rad,  rad,
                    dl, db, -rad,  rad,
                ];
                let dbytes = std::slice::from_raw_parts(
                    dot_verts.as_ptr() as *const u8,
                    std::mem::size_of_val(&dot_verts),
                );
                gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, dbytes, glow::STREAM_DRAW);
                gl.use_program(Some(self.dot_prog));
                gl.uniform_matrix_4_f32_slice(self.u_dot_mvp.as_ref(), false, &mvp);
                gl.uniform_1_f32(self.u_dot_radius.as_ref(), 4.2);
                gl.uniform_1_f32(self.u_dot_alpha.as_ref(), alpha);
                gl.draw_arrays(glow::TRIANGLES, 0, 6);
            }

            gl.disable(glow::SCISSOR_TEST);
        }

        if let Some(ref wl_surf) = out.surface {
            wl_surf.damage_buffer(
                dmg_px.0,
                dmg_px.1,
                (dmg_px.2 - dmg_px.0).max(1),
                (dmg_px.3 - dmg_px.1).max(1),
            );
        }
        let _ = self.egl_inst.swap_buffers(self.display, egl_surf);
        out.mapped = true;
        out.prev_dirty = Some(curr_px);
    }
}

#[allow(clippy::too_many_arguments)]
fn compute_local_dirty_rect(
    engine: &CatEngine,
    frame: &CatFrameOut,
    ox: f32,
    oy: f32,
    ow: f32,
    oh: f32,
    mouse_x: f32,
    mouse_y: f32,
    draw_dot: bool,
) -> Option<(f32, f32, f32, f32)> {
    let yarn = engine.yarn_state();
    let [l, t, r, b] = frame.expanded_dirty_rect(
        draw_dot.then_some((mouse_x, mouse_y)),
        (yarn.present != 0).then_some(&yarn),
    )?;
    if r <= ox || l >= ox + ow || b <= oy || t >= oy + oh {
        return None;
    }
    let min_x = (l - ox).max(0.0);
    let min_y = (t - oy).max(0.0);
    let max_x = (r - ox).min(ow);
    let max_y = (b - oy).min(oh);
    if min_x < max_x && min_y < max_y {
        Some((min_x, min_y, max_x, max_y))
    } else {
        None
    }
}
