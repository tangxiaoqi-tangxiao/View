//! Persist the main window's size, position and maximized state between runs.
//!
//! Saved as a tiny `key=value` text file under `%APPDATA%\View\window-state.txt`
//! (no extra dependencies). Restored bounds are checked against the displays
//! that currently exist so a window moved from a disconnected monitor comes
//! back centred on the primary display instead of opening off-screen.

use gpui_kit::{App, Bounds, Pixels, WindowBounds, point, px, size};
use std::{
    fs,
    path::{Path, PathBuf},
};

pub const DEFAULT_WIDTH: f32 = 1280.0;
pub const DEFAULT_HEIGHT: f32 = 780.0;
pub const MIN_WIDTH: f32 = 960.0;
pub const MIN_HEIGHT: f32 = 600.0;

/// Window geometry as stored on disk, in logical pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SavedWindow {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    pub maximized: bool,
}

/// A display's usable (work-area) rectangle in logical pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WorkArea {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl WorkArea {
    fn from_bounds(bounds: Bounds<Pixels>) -> Self {
        Self {
            x: bounds.origin.x.as_f32(),
            y: bounds.origin.y.as_f32(),
            width: bounds.size.width.as_f32(),
            height: bounds.size.height.as_f32(),
        }
    }

    fn is_valid(self) -> bool {
        [self.x, self.y, self.width, self.height]
            .iter()
            .all(|v| v.is_finite())
            && self.width > 0.0
            && self.height > 0.0
    }

    /// Area of the intersection with the given rectangle (0 when disjoint).
    fn overlap_area(self, x: f32, y: f32, width: f32, height: f32) -> f32 {
        let left = x.max(self.x);
        let top = y.max(self.y);
        let right = (x + width).min(self.x + self.width);
        let bottom = (y + height).min(self.y + self.height);
        if right > left && bottom > top {
            (right - left) * (bottom - top)
        } else {
            0.0
        }
    }
}

impl SavedWindow {
    pub fn from_bounds(bounds: Bounds<Pixels>, maximized: bool) -> Self {
        Self {
            x: bounds.origin.x.as_f32(),
            y: bounds.origin.y.as_f32(),
            width: bounds.size.width.as_f32(),
            height: bounds.size.height.as_f32(),
            maximized,
        }
    }

    pub fn to_bounds(self) -> Bounds<Pixels> {
        Bounds::new(
            point(px(self.x), px(self.y)),
            size(px(self.width), px(self.height)),
        )
    }

    pub fn to_window_bounds(self) -> WindowBounds {
        if self.maximized {
            WindowBounds::Maximized(self.to_bounds())
        } else {
            WindowBounds::Windowed(self.to_bounds())
        }
    }

    /// Convert the live window state into something worth persisting.
    ///
    /// `Window::window_bounds()` already carries the restore (normal) bounds
    /// for both windowed and maximized windows. Fullscreen is ignored so that
    /// pressing F11 and closing the app does not make the next launch start
    /// fullscreen; the last normal/maximized geometry is kept instead.
    pub fn from_window_bounds(bounds: WindowBounds) -> Option<Self> {
        match bounds {
            WindowBounds::Windowed(bounds) => Some(Self::from_bounds(bounds, false)),
            WindowBounds::Maximized(bounds) => Some(Self::from_bounds(bounds, true)),
            WindowBounds::Fullscreen(_) => None,
        }
    }

    fn is_sane(self) -> bool {
        [self.x, self.y, self.width, self.height]
            .iter()
            .all(|v| v.is_finite())
            && self.width > 0.0
            && self.height > 0.0
    }
}

pub fn serialize(state: &SavedWindow) -> String {
    format!(
        "x={:.2}\ny={:.2}\nwidth={:.2}\nheight={:.2}\nmaximized={}\n",
        state.x,
        state.y,
        state.width,
        state.height,
        u8::from(state.maximized)
    )
}

pub fn parse(text: &str) -> Option<SavedWindow> {
    let mut x = None;
    let mut y = None;
    let mut width = None;
    let mut height = None;
    let mut maximized = false;

    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let value = value.trim();
        match key.trim() {
            "x" => x = value.parse::<f32>().ok(),
            "y" => y = value.parse::<f32>().ok(),
            "width" => width = value.parse::<f32>().ok(),
            "height" => height = value.parse::<f32>().ok(),
            "maximized" => {
                maximized = matches!(value, "1" | "true" | "True" | "TRUE");
            }
            _ => {}
        }
    }

    let saved = SavedWindow {
        x: x?,
        y: y?,
        width: width?,
        height: height?,
        maximized,
    };
    saved.is_sane().then_some(saved)
}

/// Fit a saved window rectangle onto the displays that exist right now.
///
/// * A window still overlapping some display stays there (its position and
///   size are clamped into that display's work area).
/// * A window on a display that is gone (or otherwise completely off-screen)
///   is centred on the primary display, keeping its size where possible.
/// * The maximized flag is preserved either way.
pub fn fit_to_displays(
    saved: SavedWindow,
    displays: &[WorkArea],
    primary: WorkArea,
) -> SavedWindow {
    let (min_w, min_h) = (MIN_WIDTH, MIN_HEIGHT);
    let w = saved.width.max(min_w);
    let h = saved.height.max(min_h);

    let best = displays
        .iter()
        .copied()
        .filter(|d| d.is_valid())
        .map(|d| {
            (
                d,
                d.overlap_area(saved.x, saved.y, saved.width, saved.height),
            )
        })
        .filter(|(_, area)| *area > 0.0)
        .max_by(|a, b| a.1.total_cmp(&b.1));

    let (target, keep_position) = match best {
        Some((display, _)) => (display, true),
        None => (primary, false),
    };
    if !target.is_valid() {
        return SavedWindow {
            x: saved.x,
            y: saved.y,
            width: w,
            height: h,
            maximized: saved.maximized,
        };
    }

    // Never grow past the display we are placing the window on. If the
    // display itself is smaller than the minimum window size, keep the
    // minimum and centre the window (Windows will still apply the minimum).
    let width = w.min(target.width.max(min_w));
    let height = h.min(target.height.max(min_h));

    if keep_position {
        let x = if width >= target.width {
            target.x + (target.width - width) / 2.0
        } else {
            saved.x.clamp(target.x, target.x + target.width - width)
        };
        let y = if height >= target.height {
            target.y + (target.height - height) / 2.0
        } else {
            saved.y.clamp(target.y, target.y + target.height - height)
        };
        SavedWindow {
            x,
            y,
            width,
            height,
            maximized: saved.maximized,
        }
    } else {
        SavedWindow {
            x: target.x + (target.width - width) / 2.0,
            y: target.y + (target.height - height) / 2.0,
            width,
            height,
            maximized: saved.maximized,
        }
    }
}

/// `%APPDATA%\View\window-state.txt` (falling back to `%LOCALAPPDATA%`).
pub fn state_path() -> Option<PathBuf> {
    let base = std::env::var_os("APPDATA")
        .filter(|value| !value.is_empty())
        .or_else(|| std::env::var_os("LOCALAPPDATA").filter(|value| !value.is_empty()))?;
    Some(PathBuf::from(base).join("View").join("window-state.txt"))
}

pub fn load() -> Option<SavedWindow> {
    let path = state_path()?;
    parse(&fs::read_to_string(path).ok()?)
}

/// Write the state file atomically (temp file + rename) so a crash mid-write
/// cannot leave a truncated file behind.
pub fn save_to(path: &Path, state: &SavedWindow) {
    let Some(parent) = path.parent() else {
        return;
    };
    if fs::create_dir_all(parent).is_err() {
        return;
    }
    let temp = path.with_extension("tmp");
    if fs::write(&temp, serialize(state)).is_err() {
        return;
    }
    if fs::rename(&temp, path).is_err() {
        let _ = fs::remove_file(&temp);
    }
}

pub fn save(state: &SavedWindow) {
    if let Some(path) = state_path() {
        save_to(&path, state);
    }
}

/// Persist the window's current geometry if it is in a normal or maximized
/// state (fullscreen transitions are ignored).
pub fn save_window(window: &gpui_kit::Window) {
    if let Some(state) = SavedWindow::from_window_bounds(window.window_bounds()) {
        save(&state);
    }
}

/// Compute the bounds for the initial window from the saved state and the
/// displays available right now. `None` (first run / corrupt file) yields the
/// default 1280x780 window centred on the primary display.
pub fn initial_bounds(saved: Option<SavedWindow>, cx: &App) -> WindowBounds {
    let default_bounds =
        || WindowBounds::centered(None, size(px(DEFAULT_WIDTH), px(DEFAULT_HEIGHT)), cx);
    let Some(saved) = saved.filter(|state| state.is_sane()) else {
        return default_bounds();
    };

    let displays: Vec<WorkArea> = cx
        .displays()
        .iter()
        .map(|display| WorkArea::from_bounds(display.visible_bounds()))
        .filter(|area| area.is_valid())
        .collect();
    let primary = cx
        .primary_display()
        .map(|display| WorkArea::from_bounds(display.visible_bounds()))
        .filter(|area| area.is_valid())
        .or_else(|| displays.first().copied());
    let Some(primary) = primary else {
        return default_bounds();
    };
    let displays = if displays.is_empty() {
        vec![primary]
    } else {
        displays
    };

    fit_to_displays(saved, &displays, primary).to_window_bounds()
}
