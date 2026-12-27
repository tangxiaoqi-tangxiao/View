pub(crate) const TOP_H: f32 = 48.0;
pub(crate) const BOTTOM_H: f32 = 46.0;
pub(crate) const STRIP_H: f32 = 96.0;
pub(crate) const INFO_W: f32 = 300.0;
pub(crate) const MAX_ZOOM: f32 = 8.0;
pub(crate) const MIN_ZOOM: f32 = 0.02;
pub(crate) const WINDOW_BTN_W: f32 = 46.0;
pub(crate) const KNOB: f32 = 22.0;
pub(crate) const SLIDER_W: f32 = 132.0;

/// Dark gap between consecutive images in long-strip reading mode.
pub(crate) const STRIP_PAGE_GAP: f32 = 8.0;
/// Long edge of the tiny blurred proxy used behind frosted-glass toolbars.
/// Drawn stretched across the window it gives a soft backdrop blur.
pub(crate) const BLUR_MAX_EDGE: u32 = 48;
/// Long edge of the fast proxy decoded for normal viewing and prefetching.
pub(crate) const BASE_MAX_EDGE: u32 = 2560;
/// Long edge used when zooming in far enough that the proxy would look soft.
pub(crate) const HD_MAX_EDGE: u32 = 6144;
/// Long edge of the thumbnails in the strip.
pub(crate) const THUMB_MAX_EDGE: u32 = 160;
/// How many decoded proxies (besides the current neighbourhood) stay cached.
pub(crate) const MAX_CACHED_IMAGES: usize = 9;
/// Upper bound for the total number of cache entries, including tiny thumbnails.
pub(crate) const MAX_IMAGE_ENTRIES: usize = 320;
/// Thumbnail decodes allowed to run at the same time.
pub(crate) const MAX_THUMB_JOBS: usize = 3;
/// Maximum height in pixels of one GPU tile in long-strip mode. Kept small so
/// each texture upload stays short and scrolling does not hitch.
pub(crate) const STRIP_TILE_MAX_H: u32 = 1024;
/// Maximum number of strip page decodes running at once. Visible pages get
/// priority; only a couple of slots are used for look-ahead prefetching so the
/// worker threads never starve rendering.
pub(crate) const STRIP_MAX_JOBS: usize = 4;
pub(crate) const STRIP_PREFETCH_JOBS: usize = 2;
/// How far ahead / behind the viewport strip pages are preloaded.
pub(crate) const STRIP_PREFETCH_AHEAD_SCREENS: f32 = 2.2;
pub(crate) const STRIP_PREFETCH_BEHIND_SCREENS: f32 = 1.2;
/// Strip tile sets kept cached beyond the pages near the viewport.
pub(crate) const STRIP_EXTRA_BUDGET_BYTES: usize = 96 * 1024 * 1024;
pub(crate) const STRIP_EXTRA_ENTRIES: usize = 8;
/// Strip page decodes are rounded up to this pixel width step, so resizing the
/// window does not trigger a decode on every frame.
pub(crate) const STRIP_TARGET_BUCKET: u32 = 256;
/// Width of the scrollbar hot zone on the right edge of the strip canvas.
pub(crate) const STRIP_BAR_HIT_W: f32 = 24.0;
/// Distance between the scrollbar and the top / bottom edges of its track.
pub(crate) const STRIP_BAR_MARGIN: f32 = 4.0;
/// Overlay scrollbar pill: resting / hovered-dragged width and right offset.
pub(crate) const STRIP_BAR_W: f32 = 6.0;
pub(crate) const STRIP_BAR_W_HOVER: f32 = 8.0;
pub(crate) const STRIP_BAR_RIGHT: f32 = 3.0;
/// The overlay scrollbar stays fully visible for this long after the last
/// scroll / drag activity, then fades out completely.
pub(crate) const STRIP_BAR_IDLE_DELAY: f32 = 1.2;
/// Exponential fade-in / fade-out time constants of the overlay scrollbar.
pub(crate) const STRIP_BAR_FADE_IN: f32 = 0.045;
pub(crate) const STRIP_BAR_FADE_OUT: f32 = 0.09;
/// Exponential ease-out time constant for smooth wheel / keyboard scrolling.
pub(crate) const STRIP_SCROLL_TIME_CONSTANT: f32 = 0.075;
/// How far a flick keeps coasting after the pointer is released.
pub(crate) const STRIP_DRAG_MOMENTUM: f32 = 0.16;
/// Maximum pixel width of a decoded long-strip tile (same order as the HD
/// proxy cap). Wider pages are drawn from tiles at this width and upscaled,
/// just like a normal image zoomed past the HD cap.
pub(crate) const STRIP_MAX_TILE_W: u32 = 6144;
/// Minimum zoom of both viewing modes (relative to the natural pixel width,
/// same scale as the zoom percentage). Both normal mode and long-strip
/// reading may be zoomed out below their fit zoom down to this value, with
/// the image / pages centred and dark margins on both sides.
pub(crate) const MIN_USER_ZOOM: f32 = 0.1;

pub(crate) const BG: u32 = 0x202020;
pub(crate) const BOTTOM_BG: u32 = 0x282727;
pub(crate) const SURFACE: u32 = 0x2C2D2D;
pub(crate) const SURFACE_HOVER: u32 = 0x383938;
pub(crate) const SURFACE_ACTIVE: u32 = 0x454646;
pub(crate) const BTN_HOVER: u32 = 0x323232;
pub(crate) const BTN_ACTIVE: u32 = 0x3E3E3E;
pub(crate) const TEXT: u32 = 0xF3F2F1;
pub(crate) const TEXT_DIM: u32 = 0xDCDBDA;
pub(crate) const TEXT_MUTED: u32 = 0x9A9998;
pub(crate) const TEXT_DISABLED: u32 = 0x676665;
pub(crate) const ACCENT: u32 = 0xC8873F;
pub(crate) const TRACK: u32 = 0x9D9D9D;
pub(crate) const KNOB_BG: u32 = 0x454545;
pub(crate) const SEP: u32 = 0x4B4A49;
pub(crate) const PANEL_BG: u32 = 0x2B2B2B;
pub(crate) const PANEL_BORDER: u32 = 0x3D3D3D;
pub(crate) const MENU_HOVER: u32 = 0x3A3A3A;

/// Custom "编辑" (photo edit) icon for the top-left pill. Rendered at 18px
/// with the same 2-unit stroke as the Lucide icons around it, so its weight
/// matches theirs; the slim pencil outline keeps it from looking cramped.
pub(crate) const IMAGE_EDIT_SVG: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
  <path d="M11.8 20.5H5a2 2 0 0 1-2-2V5.5a2 2 0 0 1 2-2h14a2 2 0 0 1 2 2v6.3"/>
  <circle cx="8.6" cy="8.6" r="2"/>
  <path d="m4.3 17.6 3.9-3.9a1.4 1.4 0 0 1 2 0l1.5 1.5"/>
  <path d="M12.1 21 12.3 18.7 19.3 11.7a1.7 1.7 0 0 1 2.4 2.4l-7 7z"/>
</svg>"#;
