//! Native Wayland `wlr-layer-shell` + EGL/GLES 3.0 overlay backend for Hyprland and
//! wlroots/Smithay compositors.
//!
//! Resource optimizations:
//! - Reuses `wayland-client`, `khronos-egl`, `glow`, and `tiny-skia` already in the workspace.
//! - Direct GPU rendering into `wl_egl_window` (zero CPU readback / FBO copy).
//! - Strict `gl.scissor` + `wl_surface.damage_buffer` over `prev_dirty ∪ curr_dirty`.
//! - Lazily allocates EGL surfaces only on the active output; detaches buffer (`attach(None)`)
//!   and releases EGL surfaces on inactive, disabled, or fullscreen outputs (0 MB idle VRAM).

use crate::evdev_input::EvdevSpy;
use crate::hyprland_ipc::{create_cursor_provider, CursorProvider};
use crate::kwin_dbus::KWinEvent;
use crate::layer_fx::LayerFx;
use catcursor_core::ffi::{
    cat_engine_free, cat_engine_jump, cat_engine_new, cat_engine_prims, cat_engine_set_config,
    cat_engine_set_style_json, cat_engine_sparks, cat_engine_step, cat_engine_sticker,
    cat_engine_uniforms, cat_engine_yarn_grab, cat_engine_yarn_hit_test, cat_engine_yarn_remove,
    cat_engine_yarn_set_bounds, cat_engine_yarn_state, cat_engine_yarn_toss, CatConfig, CatEngine,
    CatFrameOut, CatMouseInput,
};
use catcursor_core::json::style_from_json;
use catcursor_core::powers::Spark;
use catcursor_core::rig::Prim;
use glow::HasContext;
use khronos_egl as egl;
use std::ffi::CString;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use wayland_client::protocol::{wl_compositor, wl_output, wl_region, wl_registry, wl_surface};
use wayland_client::{Connection, Dispatch, Proxy, QueueHandle};
use wayland_egl::WlEglSurface;
use wayland_protocols_wlr::layer_shell::v1::client::{zwlr_layer_shell_v1, zwlr_layer_surface_v1};

const MAX_SPARKS: usize = 192;

#[derive(Clone)]
struct LayerConfig {
    enabled: bool,
    style_json: String,
    picture_path: String,
    says_text: String,
    size_percent: f64,
    opacity: f64,
    hide_pointer_mode: i32,
    show_dot: bool,
    hide_typing: bool,
    allow_sleep: bool,
    window_reactions: bool,
    toy: u32,
    look_red: bool,
    pending_yarn_toggle: bool,
    pending_meow: Option<f32>,
    style_dirty: bool,
    config_dirty: bool,
}

impl Default for LayerConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            style_json: String::new(),
            picture_path: String::new(),
            says_text: String::new(),
            size_percent: 72.0,
            opacity: 1.0,
            hide_pointer_mode: 1,
            show_dot: true,
            hide_typing: true,
            allow_sleep: true,
            window_reactions: true,
            toy: 2,
            look_red: false,
            pending_yarn_toggle: false,
            pending_meow: None,
            style_dirty: false,
            config_dirty: true,
        }
    }
}

pub struct LayerShellBridge {
    cfg: Arc<Mutex<LayerConfig>>,
    running: Arc<AtomicBool>,
    ready: Arc<AtomicBool>,
    backend_label: String,
}

/// Quick probe to check if `zwlr_layer_shell_v1` is exposed by the current Wayland compositor.
pub fn is_layer_shell_available() -> bool {
    let Ok(conn) = Connection::connect_to_env() else {
        return false;
    };
    let mut queue = conn.new_event_queue::<ProbeState>();
    let qh = queue.handle();
    let _registry = conn.display().get_registry(&qh, ());
    let mut state = ProbeState {
        has_layer_shell: false,
    };
    let _ = queue.roundtrip(&mut state);
    state.has_layer_shell
}

struct ProbeState {
    has_layer_shell: bool,
}

impl Dispatch<wl_registry::WlRegistry, ()> for ProbeState {
    fn event(
        state: &mut Self,
        _proxy: &wl_registry::WlRegistry,
        event: wl_registry::Event,
        _data: &(),
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
    ) {
        if let wl_registry::Event::Global { interface, .. } = event {
            if interface == "zwlr_layer_shell_v1" {
                state.has_layer_shell = true;
            }
        }
    }
}

impl LayerShellBridge {
    pub fn try_new(events_tx: Sender<KWinEvent>) -> Option<Arc<Self>> {
        if !is_layer_shell_available() {
            return None;
        }
        let provider = create_cursor_provider();
        let backend_label = provider.backend_name().to_string();
        let cfg = Arc::new(Mutex::new(LayerConfig::default()));
        let running = Arc::new(AtomicBool::new(true));
        let ready = Arc::new(AtomicBool::new(false));

        let cfg_t = cfg.clone();
        let running_t = running.clone();
        let ready_t = ready.clone();
        std::thread::Builder::new()
            .name("cat-wayland-overlay".into())
            .spawn(move || {
                run_layer_overlay_loop(cfg_t, running_t, ready_t, provider, events_tx);
            })
            .ok()?;

        Some(Arc::new(Self {
            cfg,
            running,
            ready,
            backend_label,
        }))
    }

    pub fn is_effect_loaded(&self) -> bool {
        self.running.load(Ordering::Relaxed) && self.ready.load(Ordering::Relaxed)
    }

    pub fn debug_state(&self) -> String {
        let enabled = self.cfg.lock().map(|c| c.enabled).unwrap_or(false);
        format!("wlroots backend={} enabled={}", self.backend_label, enabled)
    }

    pub fn load_effect(&self) -> bool {
        self.is_effect_loaded()
    }

    pub fn unload_effect(&self) {
        self.running.store(false, Ordering::SeqCst);
    }

    pub fn set_enabled(&self, enabled: bool) {
        if let Ok(mut c) = self.cfg.lock() {
            c.enabled = enabled;
        }
    }

    pub fn set_style_json(&self, json: &str) {
        if let Ok(mut c) = self.cfg.lock() {
            c.picture_path = style_from_json(json)
                .and_then(|s| s.image_file)
                .unwrap_or_default();
            c.style_json = json.to_string();
            c.style_dirty = true;
        }
    }

    pub fn set_says_text(&self, says: &str) {
        if let Ok(mut c) = self.cfg.lock() {
            c.says_text = says.to_string();
        }
    }

    pub fn set_size(&self, percent: f64) {
        if let Ok(mut c) = self.cfg.lock() {
            c.size_percent = percent;
            c.config_dirty = true;
        }
    }

    pub fn set_opacity(&self, opacity: f64) {
        if let Ok(mut c) = self.cfg.lock() {
            c.opacity = opacity;
            c.config_dirty = true;
        }
    }

    pub fn set_hide_pointer_mode(&self, mode: i32) {
        if let Ok(mut c) = self.cfg.lock() {
            c.hide_pointer_mode = mode;
            c.config_dirty = true;
        }
    }

    pub fn set_show_dot(&self, show: bool) {
        if let Ok(mut c) = self.cfg.lock() {
            c.show_dot = show;
            c.config_dirty = true;
        }
    }

    pub fn set_hide_typing(&self, hide: bool) {
        if let Ok(mut c) = self.cfg.lock() {
            c.hide_typing = hide;
            c.config_dirty = true;
        }
    }

    pub fn set_allow_sleep(&self, allow: bool) {
        if let Ok(mut c) = self.cfg.lock() {
            c.allow_sleep = allow;
            c.config_dirty = true;
        }
    }

    pub fn set_window_reactions(&self, enabled: bool) {
        if let Ok(mut c) = self.cfg.lock() {
            c.window_reactions = enabled;
        }
    }

    pub fn set_toy(&self, toy_id: u32) {
        if let Ok(mut c) = self.cfg.lock() {
            c.toy = toy_id;
            c.config_dirty = true;
        }
    }

    pub fn set_look_red(&self, red: bool) {
        if let Ok(mut c) = self.cfg.lock() {
            c.look_red = red;
        }
    }

    pub fn toggle_yarn(&self) {
        if let Ok(mut c) = self.cfg.lock() {
            c.pending_yarn_toggle = true;
        }
    }

    pub fn trigger_meow(&self, loudness: f64) {
        if let Ok(mut c) = self.cfg.lock() {
            c.pending_meow = Some(loudness.clamp(0.1, 1.0) as f32);
        }
    }
}

impl Drop for LayerShellBridge {
    fn drop(&mut self) {
        self.running.store(false, Ordering::SeqCst);
    }
}

// ============================================================================
// Wayland State & Output Tracking
// ============================================================================

struct LayerOutput {
    global_name: u32,
    output: wl_output::WlOutput,
    name: String,
    logical_x: i32,
    logical_y: i32,
    logical_w: i32,
    logical_h: i32,
    scale: i32,
    surface: Option<wl_surface::WlSurface>,
    layer_surface: Option<zwlr_layer_surface_v1::ZwlrLayerSurfaceV1>,
    configured: bool,
    cfg_w: u32,
    cfg_h: u32,
    egl_window: Option<WlEglSurface>,
    egl_surface: Option<egl::Surface>,
    egl_buf_w: i32,
    egl_buf_h: i32,
    mapped: bool,
    prev_dirty: Option<(i32, i32, i32, i32)>,
}

impl LayerOutput {
    fn detach_and_release_egl(&mut self, egl_inst: &egl::Instance<egl::Static>, dpy: egl::Display) {
        if let Some(surf) = self.egl_surface.take() {
            let _ = egl_inst.make_current(dpy, None, None, None);
            let _ = egl_inst.destroy_surface(dpy, surf);
        }
        self.egl_window = None;
        self.egl_buf_w = 0;
        self.egl_buf_h = 0;
        if self.mapped {
            if let Some(ref wl_surf) = self.surface {
                wl_surf.attach(None, 0, 0);
                wl_surf.commit();
            }
            self.mapped = false;
        }
        self.prev_dirty = None;
    }

    fn logical_bounds(&self) -> (i32, i32, i32, i32) {
        let w = if self.cfg_w > 0 {
            self.cfg_w as i32
        } else {
            self.logical_w.max(1)
        };
        let h = if self.cfg_h > 0 {
            self.cfg_h as i32
        } else {
            self.logical_h.max(1)
        };
        (self.logical_x, self.logical_y, w, h)
    }
}

struct WaylandState {
    compositor: Option<wl_compositor::WlCompositor>,
    layer_shell: Option<zwlr_layer_shell_v1::ZwlrLayerShellV1>,
    outputs: Vec<LayerOutput>,
}

impl WaylandState {
    fn ensure_layer_surfaces(&mut self, qh: &QueueHandle<Self>) {
        let (Some(comp), Some(shell)) = (&self.compositor, &self.layer_shell) else {
            return;
        };
        for out in &mut self.outputs {
            if out.surface.is_some() {
                continue;
            }
            let surf = comp.create_surface(qh, ());
            // Empty input region makes the overlay 100% click-through
            let empty_region = comp.create_region(qh, ());
            surf.set_input_region(Some(&empty_region));
            empty_region.destroy();

            let layer_surf = shell.get_layer_surface(
                &surf,
                Some(&out.output),
                zwlr_layer_shell_v1::Layer::Overlay,
                "cat-cursor".into(),
                qh,
                out.global_name,
            );
            layer_surf.set_anchor(
                zwlr_layer_surface_v1::Anchor::Top
                    | zwlr_layer_surface_v1::Anchor::Bottom
                    | zwlr_layer_surface_v1::Anchor::Left
                    | zwlr_layer_surface_v1::Anchor::Right,
            );
            layer_surf.set_exclusive_zone(-1);
            layer_surf.set_keyboard_interactivity(
                zwlr_layer_surface_v1::KeyboardInteractivity::None,
            );
            surf.commit();

            out.surface = Some(surf);
            out.layer_surface = Some(layer_surf);
        }
    }
}

impl Dispatch<wl_registry::WlRegistry, ()> for WaylandState {
    fn event(
        state: &mut Self,
        registry: &wl_registry::WlRegistry,
        event: wl_registry::Event,
        _data: &(),
        _conn: &Connection,
        qh: &QueueHandle<Self>,
    ) {
        match event {
            wl_registry::Event::Global {
                name,
                interface,
                version,
            } => match interface.as_str() {
                "wl_compositor" => {
                    state.compositor = Some(registry.bind(name, version.min(4), qh, ()));
                }
                "zwlr_layer_shell_v1" => {
                    state.layer_shell = Some(registry.bind(name, version.min(4), qh, ()));
                }
                "wl_output" => {
                    let output = registry.bind(name, version.min(4), qh, name);
                    state.outputs.push(LayerOutput {
                        global_name: name,
                        output,
                        name: String::new(),
                        logical_x: 0,
                        logical_y: 0,
                        logical_w: 1920,
                        logical_h: 1080,
                        scale: 1,
                        surface: None,
                        layer_surface: None,
                        configured: false,
                        cfg_w: 0,
                        cfg_h: 0,
                        egl_window: None,
                        egl_surface: None,
                        egl_buf_w: 0,
                        egl_buf_h: 0,
                        mapped: false,
                        prev_dirty: None,
                    });
                }
                _ => {}
            },
            wl_registry::Event::GlobalRemove { name } => {
                state.outputs.retain(|o| o.global_name != name);
            }
            _ => {}
        }
    }
}

impl Dispatch<wl_compositor::WlCompositor, ()> for WaylandState {
    fn event(
        _state: &mut Self,
        _proxy: &wl_compositor::WlCompositor,
        _event: wl_compositor::Event,
        _data: &(),
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<wl_region::WlRegion, ()> for WaylandState {
    fn event(
        _state: &mut Self,
        _proxy: &wl_region::WlRegion,
        _event: wl_region::Event,
        _data: &(),
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<wl_surface::WlSurface, ()> for WaylandState {
    fn event(
        _state: &mut Self,
        _proxy: &wl_surface::WlSurface,
        _event: wl_surface::Event,
        _data: &(),
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<zwlr_layer_shell_v1::ZwlrLayerShellV1, ()> for WaylandState {
    fn event(
        _state: &mut Self,
        _proxy: &zwlr_layer_shell_v1::ZwlrLayerShellV1,
        _event: zwlr_layer_shell_v1::Event,
        _data: &(),
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<wl_output::WlOutput, u32> for WaylandState {
    fn event(
        state: &mut Self,
        _proxy: &wl_output::WlOutput,
        event: wl_output::Event,
        global_name: &u32,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
    ) {
        let Some(out) = state
            .outputs
            .iter_mut()
            .find(|o| o.global_name == *global_name)
        else {
            return;
        };
        match event {
            wl_output::Event::Name { name } => out.name = name,
            wl_output::Event::Scale { factor } => out.scale = factor.max(1),
            wl_output::Event::Geometry { x, y, .. } => {
                out.logical_x = x;
                out.logical_y = y;
            }
            wl_output::Event::Mode {
                flags,
                width,
                height,
                ..
            } => {
                if let wayland_client::WEnum::Value(f) = flags {
                    if f.contains(wl_output::Mode::Current) {
                        let s = out.scale.max(1);
                        out.logical_w = (width / s).max(1);
                        out.logical_h = (height / s).max(1);
                    }
                }
            }
            _ => {}
        }
    }
}

impl Dispatch<zwlr_layer_surface_v1::ZwlrLayerSurfaceV1, u32> for WaylandState {
    fn event(
        state: &mut Self,
        proxy: &zwlr_layer_surface_v1::ZwlrLayerSurfaceV1,
        event: zwlr_layer_surface_v1::Event,
        global_name: &u32,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
    ) {
        let Some(out) = state
            .outputs
            .iter_mut()
            .find(|o| o.global_name == *global_name)
        else {
            return;
        };
        match event {
            zwlr_layer_surface_v1::Event::Configure {
                serial,
                width,
                height,
            } => {
                proxy.ack_configure(serial);
                if width > 0 {
                    out.cfg_w = width;
                }
                if height > 0 {
                    out.cfg_h = height;
                }
                out.configured = true;
            }
            zwlr_layer_surface_v1::Event::Closed => {
                out.configured = false;
            }
            _ => {}
        }
    }
}

// ============================================================================
// EGL / GLES 3.0 Renderer
// ============================================================================

struct LayerGl {
    egl_inst: egl::Instance<egl::Static>,
    display: egl::Display,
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

impl LayerGl {
    fn init(conn: &Connection) -> Option<Self> {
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
                include_str!("../../../shaders/cat.vert"),
                include_str!("../../../shaders/cat.frag"),
            )?;
            let spark_prog = compile_es3_program(
                &gl,
                include_str!("../../../shaders/spark.vert"),
                include_str!("../../../shaders/spark.frag"),
            )?;
            let dot_prog = compile_es3_program(
                &gl,
                include_str!("../../../shaders/cat.vert"),
                include_str!("../../../shaders/dot.frag"),
            )?;
            let tex_prog = compile_es3_program(
                &gl,
                include_str!("../../../shaders/cat.vert"),
                include_str!("../../../shaders/tex.frag"),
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
    fn render_output(
        &mut self,
        out: &mut LayerOutput,
        engine: *const CatEngine,
        frame: &CatFrameOut,
        fx: &mut LayerFx,
        picture_path: &str,
        mouse_x: f32,
        mouse_y: f32,
        draw_dot: bool,
        opacity: f32,
        elapsed_secs: f32,
    ) {
        let (ox, oy, ow, oh) = out.logical_bounds();
        let scale = out.scale.max(1);
        let buf_w = ow * scale;
        let buf_h = oh * scale;
        if buf_w < 16 || buf_h < 16 {
            return;
        }

        // Compute tight dirty rect in monitor-local logical coordinates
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

        // Ensure EGL window & surface exist and match current buffer dimensions
        let need_create = out.egl_surface.is_none()
            || out.egl_buf_w != buf_w
            || out.egl_buf_h != buf_h;
        let first_frame = !out.mapped || need_create;
        if need_create {
            out.detach_and_release_egl(&self.egl_inst, self.display);
            let Some(ref wl_surf) = out.surface else {
                return;
            };
            wl_surf.set_buffer_scale(scale);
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
            ((dl * scale as f32).floor() as i32).clamp(0, buf_w),
            ((dt * scale as f32).floor() as i32).clamp(0, buf_h),
            ((dr * scale as f32).ceil() as i32).clamp(0, buf_w),
            ((db * scale as f32).ceil() as i32).clamp(0, buf_h),
        );
        let clear_px = if first_frame {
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

        let sx = clear_px.0;
        let sy_top = clear_px.1;
        let sw = (clear_px.2 - clear_px.0).max(1);
        let sh = (clear_px.3 - clear_px.1).max(1);
        let sy_gl = (buf_h - (sy_top + sh)).max(0);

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
            gl.enable(glow::SCISSOR_TEST);
            gl.scissor(sx, sy_gl, sw, sh);
            gl.clear_color(0.0, 0.0, 0.0, 0.0);
            gl.clear(glow::COLOR_BUFFER_BIT);
            gl.enable(glow::BLEND);
            gl.blend_func(glow::ONE, glow::ONE_MINUS_SRC_ALPHA);
            gl.bind_vertex_array(Some(self.vao));
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(self.vbo));

            // 1. Batched superhero particle sparks
            if frame.spark_count > 0 && alpha > 0.005 {
                let s_ptr = cat_engine_sparks(engine);
                let count = (frame.spark_count as usize).min(MAX_SPARKS);
                if !s_ptr.is_null() && count > 0 {
                    let sparks = std::slice::from_raw_parts(s_ptr, count);
                    let spark_bytes = std::slice::from_raw_parts(
                        s_ptr as *const u8,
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
            let yarn = cat_engine_yarn_state(engine);
            if yarn.present != 0 {
                let (rgba, yw, yh) = fx.render_yarn(yarn.spin);
                let yl = yarn.x as f32 - (yw as f32) * 0.5;
                let yt = yarn.y as f32 - (yh as f32) * 0.5;
                self.draw_tex_quad(&mvp, rgba, yw, yh, yl, yt, yw as f32, yh as f32, opacity);
            }

            // 3. Companion SDF body or Picture Sticker
            if frame.is_picture != 0 && alpha > 0.005 {
                let st = cat_engine_sticker(engine);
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
                let u_ptr = cat_engine_uniforms(engine);
                let p_ptr = cat_engine_prims(engine);
                if !u_ptr.is_null() && !p_ptr.is_null() {
                    let mut u = *u_ptr;
                    let qw = frame.quad_width as f32;
                    let qh = frame.quad_height as f32;
                    u.view[0] = frame.scale;
                    u.view[1] = qh;

                    let count = (frame.prim_count as i32).min(96);
                    let prim_bytes = std::slice::from_raw_parts(
                        p_ptr as *const u8,
                        (count as usize) * std::mem::size_of::<Prim>(),
                    );
                    gl.active_texture(glow::TEXTURE0);
                    gl.bind_texture(glow::TEXTURE_2D, Some(self.prims_tex));
                    gl.tex_sub_image_2d(
                        glow::TEXTURE_2D,
                        0,
                        0,
                        0,
                        5,
                        count,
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

            // 4. 2D emotion FX (Zzz, hearts, dizzy stars, meow bubble)
            if let Some((rgba, fx_l, fx_t, fx_w, fx_h)) = fx.render_fx(frame, elapsed_secs) {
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
            wl_surf.damage_buffer(sx, sy_top, sw, sh);
        }
        let _ = self.egl_inst.swap_buffers(self.display, egl_surf);
        out.mapped = true;
        out.prev_dirty = Some(curr_px);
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

#[allow(clippy::too_many_arguments)]
fn compute_local_dirty_rect(
    engine: *const CatEngine,
    frame: &CatFrameOut,
    ox: f32,
    oy: f32,
    ow: f32,
    oh: f32,
    mouse_x: f32,
    mouse_y: f32,
    draw_dot: bool,
) -> Option<(f32, f32, f32, f32)> {
    let mut min_x = f32::INFINITY;
    let mut min_y = f32::INFINITY;
    let mut max_x = f32::NEG_INFINITY;
    let mut max_y = f32::NEG_INFINITY;

    let mut include = |l: f32, t: f32, r: f32, b: f32| {
        if r <= ox || l >= ox + ow || b <= oy || t >= oy + oh {
            return;
        }
        min_x = min_x.min((l - ox).max(0.0));
        min_y = min_y.min((t - oy).max(0.0));
        max_x = max_x.max((r - ox).min(ow));
        max_y = max_y.max((b - oy).min(oh));
    };

    if frame.alpha > 0.005 {
        let ql = frame.quad_left as f32;
        let qt = frame.quad_top as f32;
        let qw = frame.quad_width as f32;
        let qh = frame.quad_height as f32;
        include(ql - 4.0, qt - 4.0, ql + qw + 4.0, qt + qh + 4.0);

        if frame.fx_active != 0 {
            let hx = ql + frame.head_x * frame.scale;
            let ey = qt + frame.ear_top_y * frame.scale;
            include(hx - 88.0, ey - 124.0, hx + 88.0, ey + 24.0);
        }

        if frame.spark_count > 0 {
            let sb = frame.spark_bounds;
            if sb[2] > sb[0] && sb[3] > sb[1] {
                include(sb[0] - 8.0, sb[1] - 8.0, sb[2] + 8.0, sb[3] + 8.0);
            }
        }

        if draw_dot {
            include(mouse_x - 14.0, mouse_y - 14.0, mouse_x + 14.0, mouse_y + 14.0);
        }
    }

    let yarn = unsafe { cat_engine_yarn_state(engine) };
    if yarn.present != 0 {
        let yx = yarn.x as f32;
        let yy = yarn.y as f32;
        include(yx - 36.0, yy - 36.0, yx + 36.0, yy + 36.0);
    }

    if min_x < max_x && min_y < max_y {
        Some((min_x, min_y, max_x, max_y))
    } else {
        None
    }
}

// ============================================================================
// Main Overlay Thread Loop
// ============================================================================

fn run_layer_overlay_loop(
    cfg_arc: Arc<Mutex<LayerConfig>>,
    running: Arc<AtomicBool>,
    ready: Arc<AtomicBool>,
    provider: Arc<dyn CursorProvider>,
    events_tx: Sender<KWinEvent>,
) {
    let Ok(conn) = Connection::connect_to_env() else {
        return;
    };
    let mut queue = conn.new_event_queue::<WaylandState>();
    let qh = queue.handle();
    let _registry = conn.display().get_registry(&qh, ());

    let mut wl_state = WaylandState {
        compositor: None,
        layer_shell: None,
        outputs: Vec::new(),
    };
    if queue.roundtrip(&mut wl_state).is_err() {
        return;
    }
    if wl_state.compositor.is_none() || wl_state.layer_shell.is_none() {
        return;
    }
    // Second roundtrip collects wl_output geometry/name/scale events
    let _ = queue.roundtrip(&mut wl_state);
    wl_state.ensure_layer_surfaces(&qh);
    let _ = queue.roundtrip(&mut wl_state);

    let Some(mut gl) = LayerGl::init(&conn) else {
        return;
    };
    let Some(mut fx) = LayerFx::new() else {
        return;
    };

    let engine = cat_engine_new();
    if engine.is_null() {
        return;
    }
    let evdev = EvdevSpy::start();
    ready.store(true, Ordering::Relaxed);

    let mut last_cursor = provider.poll_cursor().unwrap_or((640.0, 480.0));
    unsafe {
        cat_engine_jump(engine, last_cursor.0, last_cursor.1);
    }

    let start_time = Instant::now();
    let mut last_tick = Instant::now();

    while running.load(Ordering::Relaxed) {
        let frame_start = Instant::now();

        // Pump pending Wayland compositor events (non-blocking)
        let _ = queue.dispatch_pending(&mut wl_state);
        if let Some(guard) = queue.prepare_read() {
            let _ = guard.read();
        }
        let _ = queue.dispatch_pending(&mut wl_state);
        wl_state.ensure_layer_surfaces(&qh);

        // Sync monitor coordinates from Hyprland IPC when available
        let (mut vx0, mut vy0, mut vx1, mut vy1) = (i32::MAX, i32::MAX, i32::MIN, i32::MIN);
        for out in &mut wl_state.outputs {
            if let Some(g) = provider.monitor_geometry(&out.name) {
                out.logical_x = g.x;
                out.logical_y = g.y;
                out.logical_w = g.w;
                out.logical_h = g.h;
            }
            let (ox, oy, ow, oh) = out.logical_bounds();
            vx0 = vx0.min(ox);
            vy0 = vy0.min(oy);
            vx1 = vx1.max(ox + ow);
            vy1 = vy1.max(oy + oh);
        }
        if vx0 < vx1 && vy0 < vy1 {
            unsafe {
                cat_engine_yarn_set_bounds(
                    engine,
                    vx0 as f64,
                    vy0 as f64,
                    (vx1 - vx0) as f64,
                    (vy1 - vy0) as f64,
                );
            }
        }

        // Snapshot Studio configuration
        let (snap, pending_yarn, pending_meow) = {
            let mut c = cfg_arc.lock().unwrap();
            let yarn_t = std::mem::take(&mut c.pending_yarn_toggle);
            let meow = c.pending_meow.take();
            if c.style_dirty {
                c.style_dirty = false;
                if let Ok(cs) = CString::new(c.style_json.as_str()) {
                    unsafe {
                        cat_engine_set_style_json(engine, cs.as_ptr());
                    }
                }
            }
            if c.config_dirty {
                c.config_dirty = false;
                unsafe {
                    cat_engine_set_config(
                        engine,
                        CatConfig {
                            size_percent: c.size_percent,
                            opacity: c.opacity,
                            hide_pointer: c.hide_pointer_mode.clamp(0, 2) as u8,
                            show_dot: u8::from(c.show_dot),
                            hide_typing: u8::from(c.hide_typing),
                            allow_sleep: u8::from(c.allow_sleep),
                            toy: c.toy,
                        },
                    );
                }
            }
            (c.clone(), yarn_t, meow)
        };

        if !snap.enabled {
            for out in &mut wl_state.outputs {
                out.detach_and_release_egl(&gl.egl_inst, gl.display);
            }
            let _ = conn.flush();
            last_tick = Instant::now();
            std::thread::sleep(Duration::from_millis(120));
            continue;
        }

        if let Some(pos) = provider.poll_cursor() {
            last_cursor = pos;
        }

        if pending_yarn {
            unsafe {
                let ys = cat_engine_yarn_state(engine);
                if ys.present != 0 {
                    cat_engine_yarn_remove(engine);
                } else {
                    let (bw, bh) = if vx0 < vx1 && vy0 < vy1 {
                        ((vx1 - vx0) as f64, (vy1 - vy0) as f64)
                    } else {
                        (1920.0, 1080.0)
                    };
                    cat_engine_yarn_toss(
                        engine,
                        last_cursor.0,
                        last_cursor.1,
                        vx0.min(0) as f64,
                        vy0.min(0) as f64,
                        bw,
                        bh,
                    );
                }
            }
        }

        let now = Instant::now();
        let dt = now.duration_since(last_tick).as_secs_f64().clamp(0.001, 0.05);
        last_tick = now;

        let win_ev = if snap.window_reactions {
            provider.take_window_event()
        } else {
            let _ = provider.take_window_event();
            0
        };

        let ev_snap = evdev.take_snapshot();
        if ev_snap.left_clicks > 0 {
            unsafe {
                if cat_engine_yarn_hit_test(engine, last_cursor.0, last_cursor.1) != 0 {
                    cat_engine_yarn_grab(engine);
                }
            }
        }

        let input = CatMouseInput {
            screen_x: last_cursor.0,
            screen_y: last_cursor.1,
            left: u8::from(ev_snap.left),
            right: u8::from(ev_snap.right),
            other: u8::from(ev_snap.other),
            typed: u8::from(ev_snap.typed),
            window_event: win_ev,
            left_clicks: ev_snap.left_clicks,
            right_clicks: ev_snap.right_clicks,
            other_clicks: ev_snap.other_clicks,
            scroll: ev_snap.scroll,
            has_volume: u8::from(pending_meow.is_some()),
            volume: pending_meow.unwrap_or(0.0),
            ..Default::default()
        };

        let frame = unsafe { cat_engine_step(engine, dt, input) };
        if frame.cue >= 0 {
            let _ = events_tx.send(KWinEvent::SoundCue(frame.cue, frame.animal as i32));
        }

        let elapsed = start_time.elapsed().as_secs_f32();
        let draw_dot = snap.show_dot && frame.show_dot != 0;
        let opacity = snap.opacity as f32;

        for out in &mut wl_state.outputs {
            if !out.configured || provider.is_fullscreen_on_monitor(&out.name) {
                out.detach_and_release_egl(&gl.egl_inst, gl.display);
                continue;
            }
            gl.render_output(
                out,
                engine,
                &frame,
                &mut fx,
                &snap.picture_path,
                last_cursor.0 as f32,
                last_cursor.1 as f32,
                draw_dot,
                opacity,
                elapsed,
            );
        }

        let _ = conn.flush();

        // Adaptive frame pacing: 60 FPS active, 20 FPS idle/sleep
        let target_fps = frame.want_fps.clamp(15, 60);
        let budget = Duration::from_secs_f64(1.0 / (target_fps as f64));
        if let Some(rem) = budget.checked_sub(frame_start.elapsed()) {
            std::thread::sleep(rem);
        }
    }

    for out in &mut wl_state.outputs {
        out.detach_and_release_egl(&gl.egl_inst, gl.display);
    }
    let _ = conn.flush();
    unsafe {
        cat_engine_free(engine);
    }
}
