use gpui_kit::RenderImage;
use gpui_kit::assets::IconName;
use std::sync::Arc;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum MenuKind {
    Edit,
    OpenWith,
    More,
    Zoom,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(crate) enum EditOp {
    RotateRight,
    RotateLeft,
    FlipH,
    FlipV,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum MenuAction {
    OpenFile,
    OpenWithSystem,
    RevealInFolder,
    CopyPath,
    RotateRight,
    RotateLeft,
    FlipH,
    FlipV,
    SaveAs,
    ResetEdit,
    ZoomFit,
    ZoomActual,
    ZoomTo(u32),
    ToggleSlideshow,
    ToggleFullscreen,
    ToggleInfo,
    ToggleStrip,
    ToggleStripMode,
    DeleteFile,
}

pub(crate) enum MenuRow {
    Item {
        label: String,
        shortcut: Option<&'static str>,
        icon: Option<IconName>,
        checked: bool,
        disabled: bool,
        danger: bool,
        action: MenuAction,
    },
    Separator,
}

pub(crate) fn item(
    label: impl Into<String>,
    shortcut: Option<&'static str>,
    icon: Option<IconName>,
    action: MenuAction,
) -> MenuRow {
    MenuRow::Item {
        label: label.into(),
        shortcut,
        icon,
        checked: false,
        disabled: false,
        danger: false,
        action,
    }
}

impl MenuRow {
    pub(crate) fn checked(mut self, value: bool) -> Self {
        if let MenuRow::Item { checked, .. } = &mut self {
            *checked = value;
        }
        self
    }
    pub(crate) fn disabled(mut self, value: bool) -> Self {
        if let MenuRow::Item { disabled, .. } = &mut self {
            *disabled = value;
        }
        self
    }
    pub(crate) fn danger(mut self) -> Self {
        if let MenuRow::Item { danger, .. } = &mut self {
            *danger = true;
        }
        self
    }
}

pub(crate) struct Toast {
    pub(crate) id: u64,
    pub(crate) text: String,
}

/// One tiny blurred copy of an image drawn behind an overlay toolbar at the
/// same window position and size as the real image.
pub(crate) struct FrostLayer {
    pub(crate) image: Arc<RenderImage>,
    pub(crate) left: f32,
    pub(crate) top_window: f32,
    pub(crate) width: f32,
    pub(crate) height: f32,
}

/// Geometry for the frosted-glass backdrop behind an overlay toolbar: all
/// blurred layers are clipped to the toolbar rectangle (within the image area).
pub(crate) struct BarFrost {
    pub(crate) layers: Vec<FrostLayer>,
    pub(crate) canvas_w: f32,
    pub(crate) window_h: f32,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum ImgLevel {
    Thumb,
    Base,
    Hd,
}

/// Decoded image data cached per file. All images are decoded and resized on
/// background threads so switching pictures never blocks the UI thread.
#[derive(Default)]
pub(crate) struct ImageEntry {
    pub(crate) base: Option<Arc<RenderImage>>,
    /// Tiny stretched, dark-tinted blurred copy of `base` used as the
    /// frosted-glass layer of the toolbars. Its alpha follows the image, so
    /// transparent pixels paint nothing over the solid toolbar background.
    pub(crate) blur: Option<Arc<RenderImage>>,
    pub(crate) hd: Option<Arc<RenderImage>>,
    pub(crate) thumb: Option<Arc<RenderImage>>,
    pub(crate) base_pending: bool,
    pub(crate) hd_pending: bool,
    pub(crate) thumb_pending: bool,
    pub(crate) hd_failed: bool,
    pub(crate) thumb_failed: bool,
    pub(crate) error: Option<String>,
    pub(crate) last_used: u64,
}

impl ImageEntry {
    pub(crate) fn heavy(&self) -> bool {
        self.base.is_some()
            || self.hd.is_some()
            || self.base_pending
            || self.hd_pending
            || self.error.is_some()
    }

    pub(crate) fn busy(&self) -> bool {
        self.base_pending || self.hd_pending || self.thumb_pending
    }
}

/// Decoded, vertically sliced tiles of one page, cached for long-strip mode.
#[derive(Default)]
pub(crate) struct StripEntry {
    /// Requested pixel-width bucket that produced `tiles`.
    pub(crate) bucket: u32,
    /// Pixel width of the decoded tiles (may be smaller than `bucket` when
    /// the original image is narrower).
    pub(crate) decoded_w: u32,
    pub(crate) tiles: Option<Vec<Arc<RenderImage>>>,
    /// Tiny blurred, dark-tinted copy of the whole page for the frosted-glass
    /// toolbar layer in long-strip mode (alpha preserved).
    pub(crate) blur: Option<Arc<RenderImage>>,
    pub(crate) pending: bool,
    pub(crate) failed: bool,
    pub(crate) last_used: u64,
}

/// Result of decoding one long-strip page: GPU tiles plus a tiny blurred copy.
pub(crate) struct StripDecoded {
    pub(crate) tiles: Vec<Arc<RenderImage>>,
    pub(crate) decoded_w: u32,
    pub(crate) blur: Option<Arc<RenderImage>>,
}

impl StripEntry {
    pub(crate) fn bytes(&self) -> usize {
        self.tiles
            .as_ref()
            .map(|tiles| {
                tiles
                    .iter()
                    .map(|tile| {
                        let size = tile.size(0);
                        size.width.0.max(0) as usize * size.height.0.max(0) as usize * 4
                    })
                    .sum()
            })
            .unwrap_or(0)
    }
}
