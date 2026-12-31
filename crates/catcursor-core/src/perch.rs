//! Desktop window-edge perching ("sitting/sleeping on top of the active window's titlebar").
//!
//! Compositors / OS backends pass visible desktop window rectangles via [`WindowRect`].
//! When the pointer pauses near a window's top edge, [`PerchTracker`] smoothly snaps the
//! companion's feet onto that ledge so the pet perches naturally above windows.

/// Logical screen-space desktop window rectangle (Y-down coordinates).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct WindowRect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    pub focused: u8,
    pub _pad: [u8; 7],
}

impl WindowRect {
    #[inline]
    pub const fn new(x: f64, y: f64, width: f64, height: f64, focused: bool) -> Self {
        Self {
            x,
            y,
            width,
            height,
            focused: if focused { 1 } else { 0 },
            _pad: [0; 7],
        }
    }

    #[inline]
    pub fn right(&self) -> f64 {
        self.x + self.width
    }

    #[inline]
    pub fn bottom(&self) -> f64 {
        self.y + self.height
    }

    /// Returns `true` if `(px, py)` hovers within `margin` logical px of this window's top edge.
    #[inline]
    pub fn near_top_ledge(&self, px: f64, py: f64, margin: f64) -> bool {
        self.width >= 120.0
            && self.height >= 64.0
            && px >= self.x + 24.0
            && px <= self.right() - 24.0
            && (py - self.y).abs() <= margin
    }
}

/// Tracks active window ledges and smooth vertical perch blending.
#[derive(Clone, Debug, Default)]
pub struct PerchTracker {
    windows: Vec<WindowRect>,
    active: Option<WindowRect>,
    blend: f32,
}

impl PerchTracker {
    pub fn set_windows(&mut self, windows: &[WindowRect]) {
        self.windows.clear();
        self.windows.extend(
            windows
                .iter()
                .copied()
                .filter(|w| w.width >= 120.0 && w.height >= 64.0)
                .take(64),
        );
    }

    pub fn windows(&self) -> &[WindowRect] {
        &self.windows
    }

    #[inline]
    pub fn active_window(&self) -> Option<WindowRect> {
        self.active
    }

    #[inline]
    pub fn blend(&self) -> f32 {
        self.blend
    }

    /// Evaluates whether the cursor at `(screen_x, screen_y)` should perch on a window ledge
    /// (requires calm/idle pointer or gentle hover near the titlebar edge) and returns an adjusted
    /// target `(x, y)` in logical screen coordinates.
    pub fn step(
        &mut self,
        dt: f64,
        screen_x: f64,
        screen_y: f64,
        idle_secs: f64,
        dragging: bool,
    ) -> (f64, f64) {
        if dragging || self.windows.is_empty() {
            self.active = None;
            self.blend *= (-12.0 * dt as f32).exp();
            return (screen_x, screen_y);
        }

        let margin = if self.active.is_some() { 34.0 } else { 22.0 };
        // Prefer focused window first, then closest top edge
        let mut best: Option<(WindowRect, f64)> = None;
        for &w in &self.windows {
            if !w.near_top_ledge(screen_x, screen_y, margin) {
                continue;
            }
            let dist = (screen_y - w.y).abs() - if w.focused != 0 { 8.0 } else { 0.0 };
            if best.is_none_or(|(_, bd)| dist < bd) {
                best = Some((w, dist));
            }
        }

        if let Some((win, _)) = best {
            if idle_secs >= 0.25 || self.active.is_some() {
                self.active = Some(win);
                self.blend += (1.0 - self.blend) * (1.0 - (-10.0 * dt as f32).exp());
                let clamped_x = screen_x.clamp(win.x + 28.0, win.right() - 28.0);
                let target_y = screen_y + (win.y - screen_y) * (self.blend as f64);
                return (clamped_x, target_y);
            }
        }

        self.active = None;
        self.blend *= (-12.0 * dt as f32).exp();
        if self.blend < 0.01 {
            self.blend = 0.0;
        }
        (screen_x, screen_y)
    }
}
