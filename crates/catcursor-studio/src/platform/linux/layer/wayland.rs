//! Wayland `wl_output`, `zwlr_layer_surface_v1`, `wp_fractional_scale_v1`, and `wp_viewporter`
//! state management for crisp integer & fractional HiDPI scaling (125% / 150% / 175% / 200%).

use khronos_egl as egl;
use wayland_client::protocol::{wl_compositor, wl_output, wl_region, wl_registry, wl_surface};
use wayland_client::{Connection, Dispatch, QueueHandle};
use wayland_egl::WlEglSurface;
use wayland_protocols::wp::fractional_scale::v1::client::{
    wp_fractional_scale_manager_v1, wp_fractional_scale_v1,
};
use wayland_protocols::wp::viewporter::client::{wp_viewport, wp_viewporter};
use wayland_protocols_wlr::layer_shell::v1::client::{zwlr_layer_shell_v1, zwlr_layer_surface_v1};

pub(super) struct LayerOutput {
    pub global_name: u32,
    pub output: wl_output::WlOutput,
    pub name: String,
    pub logical_x: i32,
    pub logical_y: i32,
    pub logical_w: i32,
    pub logical_h: i32,
    pub scale: i32,
    /// Preferred fractional scale in 1/120ths from `wp_fractional_scale_v1` (e.g. 150 = 1.25x).
    pub fractional_scale_120: Option<u32>,
    pub surface: Option<wl_surface::WlSurface>,
    pub layer_surface: Option<zwlr_layer_surface_v1::ZwlrLayerSurfaceV1>,
    pub viewport: Option<wp_viewport::WpViewport>,
    pub fractional_scale_obj: Option<wp_fractional_scale_v1::WpFractionalScaleV1>,
    pub configured: bool,
    pub cfg_w: u32,
    pub cfg_h: u32,
    pub egl_window: Option<WlEglSurface>,
    pub egl_surface: Option<egl::Surface>,
    pub egl_buf_w: i32,
    pub egl_buf_h: i32,
    pub mapped: bool,
    pub prev_dirty: Option<(i32, i32, i32, i32)>,
}

impl LayerOutput {
    pub fn detach_and_release_egl(
        &mut self,
        egl_inst: &egl::Instance<egl::Static>,
        dpy: egl::Display,
    ) {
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

    pub fn logical_bounds(&self) -> (i32, i32, i32, i32) {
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

    #[inline]
    pub fn uses_fractional_viewport(&self) -> bool {
        self.viewport.is_some() && self.fractional_scale_120.is_some_and(|s| s >= 60)
    }

    #[inline]
    pub fn effective_scale(&self) -> f32 {
        if let (Some(_), Some(s120)) = (&self.viewport, self.fractional_scale_120) {
            if s120 >= 60 {
                return (s120 as f32) / 120.0;
            }
        }
        self.scale.max(1) as f32
    }

    /// Physical pixel buffer dimensions matching either `wp_fractional_scale_v1` + `wp_viewporter`
    /// or integer `wl_surface.set_buffer_scale`.
    pub fn buffer_dimensions(&self) -> (i32, i32) {
        let (_, _, ow, oh) = self.logical_bounds();
        if let (Some(_), Some(s120)) = (&self.viewport, self.fractional_scale_120) {
            if s120 >= 60 {
                let bw = (((ow as u64) * (s120 as u64) + 60) / 120).max(1) as i32;
                let bh = (((oh as u64) * (s120 as u64) + 60) / 120).max(1) as i32;
                return (bw, bh);
            }
        }
        let s = self.scale.max(1);
        (ow * s, oh * s)
    }
}

pub(super) struct WaylandState {
    pub compositor: Option<wl_compositor::WlCompositor>,
    pub layer_shell: Option<zwlr_layer_shell_v1::ZwlrLayerShellV1>,
    pub viewporter: Option<wp_viewporter::WpViewporter>,
    pub fractional_scale_mgr: Option<wp_fractional_scale_manager_v1::WpFractionalScaleManagerV1>,
    pub outputs: Vec<LayerOutput>,
}

impl WaylandState {
    pub fn ensure_layer_surfaces(&mut self, qh: &QueueHandle<Self>) {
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

            let viewport = self.viewporter.as_ref().map(|vp| vp.get_viewport(&surf, qh, ()));
            let fractional_scale_obj = self
                .fractional_scale_mgr
                .as_ref()
                .map(|mgr| mgr.get_fractional_scale(&surf, qh, out.global_name));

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
            out.viewport = viewport;
            out.fractional_scale_obj = fractional_scale_obj;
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
                "wp_viewporter" => {
                    state.viewporter = Some(registry.bind(name, version.min(1), qh, ()));
                }
                "wp_fractional_scale_manager_v1" => {
                    state.fractional_scale_mgr = Some(registry.bind(name, version.min(1), qh, ()));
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
                        fractional_scale_120: None,
                        surface: None,
                        layer_surface: None,
                        viewport: None,
                        fractional_scale_obj: None,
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

impl Dispatch<wp_viewporter::WpViewporter, ()> for WaylandState {
    fn event(
        _state: &mut Self,
        _proxy: &wp_viewporter::WpViewporter,
        _event: wp_viewporter::Event,
        _data: &(),
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<wp_viewport::WpViewport, ()> for WaylandState {
    fn event(
        _state: &mut Self,
        _proxy: &wp_viewport::WpViewport,
        _event: wp_viewport::Event,
        _data: &(),
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<wp_fractional_scale_manager_v1::WpFractionalScaleManagerV1, ()> for WaylandState {
    fn event(
        _state: &mut Self,
        _proxy: &wp_fractional_scale_manager_v1::WpFractionalScaleManagerV1,
        _event: wp_fractional_scale_manager_v1::Event,
        _data: &(),
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<wp_fractional_scale_v1::WpFractionalScaleV1, u32> for WaylandState {
    fn event(
        state: &mut Self,
        _proxy: &wp_fractional_scale_v1::WpFractionalScaleV1,
        event: wp_fractional_scale_v1::Event,
        global_name: &u32,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
    ) {
        if let wp_fractional_scale_v1::Event::PreferredScale { scale } = event {
            if let Some(out) = state
                .outputs
                .iter_mut()
                .find(|o| o.global_name == *global_name)
            {
                if scale >= 60 {
                    out.fractional_scale_120 = Some(scale);
                }
            }
        }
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
