use crate::model::{EditOp, StripDecoded};
use crate::theme::{BASE_MAX_EDGE, BLUR_MAX_EDGE, HD_MAX_EDGE, MAX_ZOOM, STRIP_TILE_MAX_H};
use gpui_kit::RenderImage;
use std::{
    collections::hash_map::DefaultHasher,
    env, fs,
    hash::{Hash, Hasher},
    path::{Path, PathBuf},
    sync::{Arc, OnceLock},
    time::UNIX_EPOCH,
};

pub(crate) fn is_image(ext: &str) -> bool {
    matches!(
        ext.to_ascii_lowercase().as_str(),
        "png" | "jpg" | "jpeg" | "gif" | "webp" | "bmp" | "ico" | "tif" | "tiff" | "svg"
    )
}

/// Whether `path` is an SVG document (handled by resvg rather than `image`).
pub(crate) fn is_svg_path(path: &Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case("svg"))
}

pub(crate) fn is_bmp_path(path: &Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case("bmp"))
}

pub(crate) fn first_image_in_dir(dir: &Path) -> Option<PathBuf> {
    let mut files: Vec<PathBuf> = fs::read_dir(dir)
        .ok()?
        .flatten()
        .map(|entry| entry.path())
        .filter(|p| {
            p.is_file()
                && p.extension()
                    .and_then(|ext| ext.to_str())
                    .is_some_and(is_image)
        })
        .collect();
    files.sort_by_key(|p| {
        p.file_name()
            .map(|n| n.to_string_lossy().to_lowercase())
            .unwrap_or_default()
    });
    files.into_iter().next()
}

pub(crate) fn format_bytes(bytes: u64) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = 1024.0 * 1024.0;
    const GB: f64 = 1024.0 * 1024.0 * 1024.0;
    let b = bytes as f64;
    if b >= GB {
        format!("{:.1} GB", b / GB)
    } else if b >= MB {
        format!("{:.1} MB", b / MB)
    } else if b >= KB {
        format!("{:.1} KB", b / KB)
    } else {
        format!("{bytes} B")
    }
}

pub(crate) fn temp_path_for(src: &Path, ops: &[EditOp]) -> PathBuf {
    let mut hasher = DefaultHasher::new();
    src.hash(&mut hasher);
    ops.hash(&mut hasher);
    if let Ok(meta) = fs::metadata(src) {
        meta.len().hash(&mut hasher);
        if let Ok(modified) = meta.modified() {
            if let Ok(duration) = modified.duration_since(UNIX_EPOCH) {
                duration.as_nanos().hash(&mut hasher);
            }
        }
    }
    env::temp_dir()
        .join("kettu-image-viewer")
        .join(format!("{:016x}.png", hasher.finish()))
}

pub(crate) fn orientation_swaps_axes(orientation: image::metadata::Orientation) -> bool {
    matches!(
        orientation,
        image::metadata::Orientation::Rotate90
            | image::metadata::Orientation::Rotate270
            | image::metadata::Orientation::Rotate90FlipH
            | image::metadata::Orientation::Rotate270FlipH
    )
}

/// Read the display dimensions, taking EXIF orientation into account.
/// System font database shared by all SVG parses (loaded lazily once). Needed
/// so `<text>` elements in SVG files render with installed fonts.
pub(crate) fn svg_fontdb() -> Arc<resvg::usvg::fontdb::Database> {
    static FONTDB: OnceLock<Arc<resvg::usvg::fontdb::Database>> = OnceLock::new();
    FONTDB
        .get_or_init(|| {
            let mut db = resvg::usvg::fontdb::Database::new();
            db.load_system_fonts();
            Arc::new(db)
        })
        .clone()
}

/// Parse an SVG file. Relative references inside the document (e.g. embedded
/// raster `<image href="...">`) resolve against the SVG's own folder.
pub(crate) fn load_svg_tree(path: &Path) -> Result<resvg::usvg::Tree, String> {
    let data = fs::read(path).map_err(|err| err.to_string())?;
    let mut options = resvg::usvg::Options::default();
    if let Some(dir) = path.parent() {
        if !dir.as_os_str().is_empty() {
            options.resources_dir = Some(dir.to_path_buf());
        }
    }
    options.fontdb = svg_fontdb();
    resvg::usvg::Tree::from_data(&data, &options).map_err(|err| err.to_string())
}

/// Intrinsic logical size of an SVG (`width`/`height`, or its `viewBox`).
pub(crate) fn svg_size(tree: &resvg::usvg::Tree) -> Result<(f32, f32), String> {
    let size = tree.size();
    let (w, h) = (size.width(), size.height());
    if !(w.is_finite() && h.is_finite()) || w <= 0.0 || h <= 0.0 {
        return Err("SVG 尺寸无效".into());
    }
    Ok((w, h))
}

pub(crate) fn svg_intrinsic_size(path: &Path) -> Result<(f32, f32), String> {
    let tree = load_svg_tree(path)?;
    svg_size(&tree)
}

/// Rasterize a parsed SVG so its longer side is `target_long` pixels.
pub(crate) fn rasterize_svg_tree(
    tree: &resvg::usvg::Tree,
    target_long: f32,
) -> Result<image::DynamicImage, String> {
    let (w, h) = svg_size(tree)?;
    let scale = target_long.max(1.0) / w.max(h);
    let pw = (w * scale).round().max(1.0) as u32;
    let ph = (h * scale).round().max(1.0) as u32;
    let mut pixmap = resvg::tiny_skia::Pixmap::new(pw, ph)
        .ok_or_else(|| "SVG 渲染失败（尺寸过大）".to_string())?;
    resvg::render(
        tree,
        resvg::tiny_skia::Transform::from_scale(scale, scale),
        &mut pixmap.as_mut(),
    );
    let buffer = image::RgbaImage::from_raw(pw, ph, pixmap.take_demultiplied())
        .ok_or_else(|| "SVG 渲染失败".to_string())?;
    Ok(image::DynamicImage::ImageRgba8(buffer))
}

/// Rasterize an SVG for display. The vector is rendered at `max_edge` pixels
/// (supersampled for crisp zooming) but never larger than `MAX_ZOOM` times its
/// intrinsic size, so tiny SVG icons do not allocate huge textures.
pub(crate) fn decode_svg(
    path: &Path,
    max_edge: Option<u32>,
) -> Result<image::DynamicImage, String> {
    let tree = load_svg_tree(path)?;
    let (w, h) = svg_size(&tree)?;
    let cap = max_edge.unwrap_or(HD_MAX_EDGE) as f32;
    let target = (w.max(h) * MAX_ZOOM).ceil().min(cap).max(1.0);
    rasterize_svg_tree(&tree, target)
}

pub(crate) fn read_oriented_dimensions(path: &Path) -> Result<(u32, u32), String> {
    use image::ImageDecoder as _;

    if is_svg_path(path) {
        let (w, h) = svg_intrinsic_size(path)?;
        return Ok(((w.round() as u32).max(1), (h.round() as u32).max(1)));
    }

    let reader = image::ImageReader::open(path)
        .map_err(|err| err.to_string())?
        .with_guessed_format()
        .map_err(|err| err.to_string())?;
    let mut decoder = reader.into_decoder().map_err(|err| err.to_string())?;
    let (width, height) = decoder.dimensions();
    let orientation = decoder
        .orientation()
        .unwrap_or(image::metadata::Orientation::NoTransforms);
    Ok(if orientation_swaps_axes(orientation) {
        (height, width)
    } else {
        (width, height)
    })
}

/// Decode a static image and apply its EXIF orientation. SVG documents are
/// rasterized at the base proxy resolution.
pub(crate) fn decode_static_oriented(path: &Path) -> Result<image::DynamicImage, String> {
    use image::ImageDecoder as _;

    if is_svg_path(path) {
        return decode_svg(path, Some(BASE_MAX_EDGE));
    }

    let reader = image::ImageReader::open(path)
        .map_err(|err| err.to_string())?
        .with_guessed_format()
        .map_err(|err| err.to_string())?;
    let mut decoder = reader.into_decoder().map_err(|err| err.to_string())?;
    let orientation = decoder
        .orientation()
        .unwrap_or(image::metadata::Orientation::NoTransforms);
    let mut decoded = image::DynamicImage::from_decoder(decoder).map_err(|err| err.to_string())?;
    decoded.apply_orientation(orientation);
    if is_bmp_path(path) && decoded.color().has_alpha() {
        // Many 32-bit BMP writers emit a V4/V5 header with an alpha mask but
        // never fill the alpha bytes (all 0). Taken literally the picture would
        // be completely transparent, so if no pixel has any opacity, ignore the
        // alpha channel and show the colours opaque.
        let rgba = decoded.to_rgba8();
        if rgba.pixels().all(|pixel| pixel[3] == 0) {
            let mut rgb = image::RgbImage::new(rgba.width(), rgba.height());
            for (dst, src) in rgb.pixels_mut().zip(rgba.pixels()) {
                *dst = image::Rgb([src[0], src[1], src[2]]);
            }
            return Ok(image::DynamicImage::ImageRgb8(rgb));
        }
    }
    Ok(decoded)
}

pub(crate) fn collect_animation_frames<'a>(
    decoder: impl image::AnimationDecoder<'a>,
    max_edge: Option<u32>,
) -> Result<Vec<image::Frame>, String> {
    let mut frames = Vec::new();
    for frame in decoder.into_frames() {
        let Ok(frame) = frame else {
            continue;
        };
        let delay = frame.delay();
        let mut buffer = frame.into_buffer();
        if let Some(limit) = max_edge {
            let (width, height) = (buffer.width(), buffer.height());
            let edge = width.max(height);
            if edge > limit {
                let scale = limit as f32 / edge as f32;
                let new_width = ((width as f32 * scale).round() as u32).max(1);
                let new_height = ((height as f32 * scale).round() as u32).max(1);
                buffer = image::imageops::thumbnail(&buffer, new_width, new_height);
            }
        }
        // GPUI textures are stored in BGRA order.
        for pixel in buffer.chunks_exact_mut(4) {
            pixel.swap(0, 2);
        }
        frames.push(image::Frame::from_parts(buffer, 0, 0, delay));
    }
    if frames.is_empty() {
        Err("无法解码动画帧".into())
    } else {
        Ok(frames)
    }
}

type DecodedDisplayImage = (Arc<RenderImage>, Option<Arc<RenderImage>>);

pub(crate) fn decode_animated(
    path: &Path,
    format: image::ImageFormat,
    max_edge: Option<u32>,
) -> Option<Result<DecodedDisplayImage, String>> {
    let file = fs::File::open(path).ok()?;
    let reader = std::io::BufReader::new(file);
    let frames = match format {
        image::ImageFormat::Gif => {
            let decoder = image::codecs::gif::GifDecoder::new(reader).ok()?;
            collect_animation_frames(decoder, max_edge)
        }
        image::ImageFormat::WebP => {
            let mut decoder = image::codecs::webp::WebPDecoder::new(reader).ok()?;
            if !decoder.has_animation() {
                return None;
            }
            let _ = decoder.set_background_color(image::Rgba([0, 0, 0, 0]));
            collect_animation_frames(decoder, max_edge)
        }
        _ => return None,
    };
    Some(frames.map(|frames| (Arc::new(RenderImage::new(frames)), None)))
}

pub(crate) fn dynamic_to_render_image(decoded: image::DynamicImage) -> Arc<RenderImage> {
    let mut buffer = decoded.into_rgba8();
    // GPUI textures are stored in BGRA order.
    for pixel in buffer.chunks_exact_mut(4) {
        pixel.swap(0, 2);
    }
    Arc::new(RenderImage::new([image::Frame::new(buffer)]))
}

/// Turn a tiny RGBA copy of an image into a frosted-glass layer for the
/// overlay toolbars.
///
/// The original alpha is kept, so transparent padding paints nothing and the
/// solid toolbar colour stays visible there. The dark glass tint
/// (`hsla(0, 0, 0.08, 0.66)` over the blurred image) is baked into the RGB
/// channels so the layer can sit directly on the solid toolbar background
/// instead of tinting the whole bar rectangle: only the places where visible
/// image pixels actually extend behind the toolbar become frosted.
pub(crate) fn frosted_blur_image(thumbnail: image::DynamicImage) -> Arc<RenderImage> {
    let mut buffer = thumbnail.into_rgba8();
    // Previous full-bar overlay result over opaque image pixels was
    // 0.34 * blur + 0.66 * tint, with tint = 8% lightness -> 20.4.
    const KEEP: f32 = 0.34;
    const TINT: f32 = 0.66 * 20.4;
    for pixel in buffer.chunks_exact_mut(4) {
        for channel in &mut pixel[..3] {
            *channel = ((*channel as f32) * KEEP + TINT).round().clamp(0.0, 255.0) as u8;
        }
        // GPUI textures are stored in BGRA order; alpha stays untouched.
        pixel.swap(0, 2);
    }
    let (w, h) = buffer.dimensions();
    let padded = image::RgbaImage::from_fn(w + 2, h + 2, |x, y| {
        *buffer.get_pixel(
            x.saturating_sub(1).min(w - 1),
            y.saturating_sub(1).min(h - 1),
        )
    });
    Arc::new(RenderImage::new([image::Frame::new(padded)]))
}

/// Decode `path` for long-strip mode: resize it to at most `bucket` pixels
/// wide (never upscaling the original) and slice it into vertically stacked
/// GPU tiles of at most `STRIP_TILE_MAX_H` pixels, so extremely tall comic
/// strips stay crisp and within texture size limits.
pub(crate) fn decode_strip_tiles(path: &Path, bucket: u32) -> Result<StripDecoded, String> {
    let decoded = if is_svg_path(path) {
        // Rasterize vectors at the strip's target width so the page is crisp
        // without a second resize.
        let tree = load_svg_tree(path)?;
        let (w, h) = svg_size(&tree)?;
        let bucket_f = bucket.max(1) as f32;
        let target_long = if w >= h { bucket_f } else { bucket_f * h / w };
        rasterize_svg_tree(&tree, target_long)?
    } else {
        decode_static_oriented(path)?
    };
    let (original_w, original_h) = (decoded.width(), decoded.height());
    if original_w == 0 || original_h == 0 {
        return Err("图片尺寸无效".into());
    }
    let blur = Some(frosted_blur_image(
        decoded.thumbnail(BLUR_MAX_EDGE, BLUR_MAX_EDGE),
    ));
    let target_w = original_w.min(bucket.max(1));
    let resized = if original_w > target_w {
        let target_h =
            ((original_h as f64 * target_w as f64 / original_w as f64).round() as u32).max(1);
        decoded.resize_exact(target_w, target_h, image::imageops::FilterType::Triangle)
    } else {
        decoded
    };
    let rgba = resized.into_rgba8();
    let (width, height) = (rgba.width(), rgba.height());
    let raw = rgba.as_raw();
    let row_bytes = width as usize * 4;
    let mut tiles: Vec<Arc<RenderImage>> = Vec::new();
    let mut y = 0u32;
    while y < height {
        let tile_h = (height - y).min(STRIP_TILE_MAX_H);
        let start = y as usize * row_bytes;
        let end = (y + tile_h) as usize * row_bytes;
        let mut pixels = raw[start..end].to_vec();
        // Convert each tile to GPUI's BGRA order while its bytes are hot.
        for pixel in pixels.chunks_exact_mut(4) {
            pixel.swap(0, 2);
        }
        let buffer: image::RgbaImage = image::ImageBuffer::from_raw(width, tile_h, pixels)
            .ok_or_else(|| "图块创建失败".to_string())?;
        tiles.push(Arc::new(RenderImage::new([image::Frame::new(buffer)])));
        y += tile_h;
    }
    Ok(StripDecoded {
        tiles,
        decoded_w: width,
        blur,
    })
}

/// Decode `path` on a worker thread into a render-ready image whose long edge
/// is at most `max_edge` pixels.
pub(crate) fn decode_image_for_display(
    path: &Path,
    max_edge: Option<u32>,
    want_blur: bool,
) -> Result<DecodedDisplayImage, String> {
    if is_svg_path(path) {
        let decoded = decode_svg(path, max_edge)?;
        let blur =
            want_blur.then(|| frosted_blur_image(decoded.thumbnail(BLUR_MAX_EDGE, BLUR_MAX_EDGE)));
        return Ok((dynamic_to_render_image(decoded), blur));
    }
    let format = image::ImageReader::open(path)
        .map_err(|err| err.to_string())?
        .with_guessed_format()
        .map_err(|err| err.to_string())?
        .format();
    if let Some(format) = format {
        if matches!(format, image::ImageFormat::Gif | image::ImageFormat::WebP) {
            if let Some(result) = decode_animated(path, format, max_edge) {
                return result;
            }
        }
    }

    let mut decoded = decode_static_oriented(path)?;
    if let Some(limit) = max_edge {
        let (width, height) = (decoded.width(), decoded.height());
        if width.max(height) > limit {
            decoded = decoded.thumbnail(limit, limit);
        }
    }
    let blur =
        want_blur.then(|| frosted_blur_image(decoded.thumbnail(BLUR_MAX_EDGE, BLUR_MAX_EDGE)));
    Ok((dynamic_to_render_image(decoded), blur))
}

pub(crate) fn transform_image(src: &Path, ops: &[EditOp]) -> Result<image::DynamicImage, String> {
    Ok(apply_image_ops(decode_static_oriented(src)?, ops))
}

fn apply_image_ops(mut out: image::DynamicImage, ops: &[EditOp]) -> image::DynamicImage {
    for op in ops {
        out = match op {
            EditOp::RotateRight => out.rotate90(),
            EditOp::RotateLeft => out.rotate270(),
            EditOp::FlipH => out.fliph(),
            EditOp::FlipV => out.flipv(),
        };
    }
    out
}

pub(crate) fn edit_preview(
    src: &Path,
    cached: Option<&RenderImage>,
    ops: &[EditOp],
    max_edge: u32,
    want_blur: bool,
) -> Result<DecodedDisplayImage, String> {
    let decoded = if let Some(cached) = cached {
        let size = cached.size(0);
        let mut rgba = cached.as_bytes(0).ok_or("预览没有像素数据")?.to_vec();
        for pixel in rgba.chunks_exact_mut(4) {
            pixel.swap(0, 2);
        }
        image::DynamicImage::ImageRgba8(
            image::RgbaImage::from_raw(size.width.0 as u32, size.height.0 as u32, rgba)
                .ok_or("预览尺寸无效")?,
        )
    } else {
        decode_static_oriented(src)?
    };
    let decoded = if decoded.width().max(decoded.height()) > max_edge {
        decoded.thumbnail(max_edge, max_edge)
    } else {
        decoded
    };
    let edited = apply_image_ops(decoded, ops);
    let blur =
        want_blur.then(|| frosted_blur_image(edited.thumbnail(BLUR_MAX_EDGE, BLUR_MAX_EDGE)));
    Ok((dynamic_to_render_image(edited), blur))
}

pub(crate) fn save_ops_to_file(src: &Path, ops: &[EditOp], dst: &Path) -> Result<(), String> {
    let out = transform_image(src, ops)?;
    out.save(dst).map_err(|err| err.to_string())
}

#[cfg(target_os = "windows")]
pub(crate) fn print_file(path: &Path) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    use std::process::Command;

    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let escaped = path.display().to_string().replace('\'', "''");
    let script = format!("Start-Process -LiteralPath '{escaped}' -Verb Print");
    Command::new("powershell")
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-WindowStyle",
            "Hidden",
            "-Command",
            &script,
        ])
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .map(|_| ())
        .map_err(|err| err.to_string())
}

#[cfg(not(target_os = "windows"))]
pub(crate) fn print_file(_path: &Path) -> Result<(), String> {
    Err("当前平台暂不支持直接打印".into())
}

/// Decoded app icon (from `assets/icon.png`) for platforms that accept a
/// runtime window icon. On Windows the exe embeds `assets/icon.ico` as icon
/// resource ID 1, which GPUI uses for the window class / taskbar icon.
pub(crate) fn window_icon() -> Option<Arc<image::RgbaImage>> {
    image::load_from_memory(include_bytes!("../assets/icon.png"))
        .ok()
        .map(|image| Arc::new(image.to_rgba8()))
}
