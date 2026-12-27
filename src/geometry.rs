use crate::theme::{
    BOTTOM_H, MIN_USER_ZOOM, MIN_ZOOM, STRIP_BAR_MARGIN, STRIP_SCROLL_TIME_CONSTANT, TOP_H,
};

/// Fit-width zoom of long-strip reading: the canvas width divided by the
/// widest page's natural pixel width (`ref_w`), capped at 1.0 so small pages
/// are not upscaled at fit — the same rule normal mode uses for "适应窗口".
/// The result is a zoom in the same unit as normal mode (1.0 = 100% = actual
/// pixels), so both modes share one percentage scale.
pub(crate) fn strip_fit_zoom(canvas_w: f32, ref_w: f32) -> f32 {
    (canvas_w.max(1.0) / ref_w.max(1.0)).min(1.0).max(MIN_ZOOM)
}

/// Lowest zoom of both viewing modes: `MIN_USER_ZOOM` (10%) so the image /
/// pages can be zoomed out well below the fit zoom and shown smaller, centred
/// in the canvas. If an extremely large image has a fit zoom below 10%, fit
/// itself stays the minimum.
pub(crate) fn min_user_zoom(fit: f32) -> f32 {
    MIN_USER_ZOOM.min(fit)
}

/// New pan offset for a zoom step with `ratio = new_zoom / old_zoom`.
///
/// `delta_from_center` is the anchor's (cursor's) offset from the canvas
/// centre. The image is centred in the canvas and shifted by `pan`, so the
/// image point under the anchor keeps its screen position exactly when
/// `pan' = d - (d - pan) * ratio`.
pub(crate) fn anchored_pan(pan: f32, delta_from_center: f32, ratio: f32) -> f32 {
    delta_from_center - (delta_from_center - pan) * ratio
}

/// Page tops for long-strip reading at `width` logical pixels: each page is
/// fitted to the width, its height scaled proportionally, and consecutive
/// pages are separated by `gap`. Returns `(offsets, content_height)` where
/// `offsets[i]` is the top of page `i` and `offsets[count]` is the bottom of
/// the last page plus one trailing gap.
pub(crate) fn strip_prefix_offsets(
    dims: &[Option<(u32, u32)>],
    count: usize,
    width: f32,
    gap: f32,
) -> (Vec<f32>, f32) {
    let mut offsets = Vec::with_capacity(count + 1);
    offsets.push(0.0);
    let mut cursor = 0.0f32;
    for index in 0..count {
        let height = match dims.get(index).copied().flatten() {
            Some((w, h)) if w > 0 && h > 0 => width * h as f32 / w as f32,
            _ => 160.0,
        };
        cursor += height.max(1.0) + gap;
        offsets.push(cursor);
    }
    let content = if count == 0 {
        0.0
    } else {
        (cursor - gap).max(0.0)
    };
    (offsets, content)
}

/// Top (canvas-local y) and height of the long-strip scrollbar track.
///
/// When the canvas does not run underneath the toolbars (solid bars / open
/// thumbnail strip), the track spans the whole canvas. When it does — the
/// windowed zoom / long-strip overlay with floating frosted bars, and
/// fullscreen (where the bars are revealed from the top / bottom edges) — the
/// track is inset by `TOP_H` and `BOTTOM_H` so neither toolbar can cover the
/// thumb and grabbing it never triggers the edge-reveal zones.
pub(crate) fn strip_bar_track(canvas_h: f32, under_bars: bool) -> (f32, f32) {
    let (top_inset, bottom_inset) = if under_bars {
        (TOP_H, BOTTOM_H)
    } else {
        (0.0, 0.0)
    };
    let top = top_inset + STRIP_BAR_MARGIN;
    let height = (canvas_h - top_inset - bottom_inset - STRIP_BAR_MARGIN * 2.0).max(1.0);
    (top, height)
}

/// Index of the page containing the strip coordinate `y`.
pub(crate) fn strip_index_for(offsets: &[f32], total: f32, count: usize, y: f32) -> usize {
    if count == 0 || offsets.len() != count + 1 {
        return 0;
    }
    let probe = y.clamp(0.0, (total - 0.01).max(0.0));
    offsets
        .partition_point(|&offset| offset <= probe)
        .saturating_sub(1)
        .min(count - 1)
}

/// One frame of smooth web-like scrolling: covers `1 - e^(-dt/tau)` of the
/// remaining distance to the target, so it starts immediately, never
/// overshoots and settles within a few frames.
pub(crate) fn ease_scroll_toward(current: f32, target: f32, dt: f32) -> f32 {
    let diff = target - current;
    current + diff * (1.0 - (-dt.clamp(0.001, 0.1) / STRIP_SCROLL_TIME_CONSTANT).exp())
}
