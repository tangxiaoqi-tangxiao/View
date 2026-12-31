use crate::geometry::{
    anchored_pan, ease_scroll_toward, ease_strip_bar_alpha, strip_bar_target, strip_bar_track,
    strip_fit_zoom, strip_index_for, strip_prefix_offsets,
};
use crate::imaging::{
    decode_static_oriented, decode_strip_tiles, decode_svg, read_oriented_dimensions,
};
use crate::theme::{BOTTOM_H, STRIP_BAR_IDLE_DELAY, STRIP_BAR_MARGIN, TOP_H};
use crate::window_state::{SavedWindow, WorkArea, fit_to_displays, parse, serialize};

/// Screen position of an image point (relative to the image centre) for a
/// canvas centre `center`, pan offset and zoom.
fn screen_pos(center: f32, pan: f32, point: f32, zoom: f32) -> f32 {
    center + pan + point * zoom
}

#[test]
fn anchored_zoom_keeps_point_under_cursor_fixed() {
    let (center_x, center_y) = (500.0f32, 300.0f32);
    let (old_zoom, new_zoom) = (0.5f32, 1.0f32);
    let ratio = new_zoom / old_zoom;
    let cursor = (700.0f32, 150.0f32);
    let (pan_x, pan_y) = (0.0f32, 0.0f32);

    // Offset of the cursor from the canvas centre.
    let dx = cursor.0 - center_x;
    let dy = cursor.1 - center_y;

    // Image-space point under the cursor before the zoom.
    let point_x = (dx - pan_x) / old_zoom;
    let point_y = (dy - pan_y) / old_zoom;

    // Pan after a cursor-anchored zoom.
    let new_pan_x = anchored_pan(pan_x, dx, ratio);
    let new_pan_y = anchored_pan(pan_y, dy, ratio);

    // The same image point must land back under the cursor.
    let after_x = screen_pos(center_x, new_pan_x, point_x, new_zoom);
    let after_y = screen_pos(center_y, new_pan_y, point_y, new_zoom);
    assert!((after_x - cursor.0).abs() < 1e-3);
    assert!((after_y - cursor.1).abs() < 1e-3);
}

#[test]
fn anchored_zoom_out_restores_previous_pan() {
    let pan = 37.0f32;
    let delta = -120.5f32;
    let zoomed_in = anchored_pan(pan, delta, 1.5);
    let zoomed_out = anchored_pan(zoomed_in, delta, 1.0 / 1.5);
    assert!((zoomed_out - pan).abs() < 1e-3);
}

#[test]
fn centre_anchor_behaves_like_plain_pan_scaling() {
    // An anchor at the canvas centre has delta 0: pan' = pan * ratio.
    assert!((anchored_pan(20.0, 0.0, 1.25) - 25.0).abs() < 1e-4);
}

#[test]
fn smooth_scroll_eases_to_target_without_overshooting() {
    let mut current = 0.0f32;
    let target = 600.0f32;
    let mut previous = current;
    let mut frames = 0;
    while (target - current).abs() > 0.35 && frames < 240 {
        current = ease_scroll_toward(current, target, 1.0 / 60.0);
        assert!(
            current >= previous,
            "scroll must move monotonically to target"
        );
        assert!(current <= target, "scroll must not overshoot the target");
        previous = current;
        frames += 1;
    }
    // At 60fps a 600px wheel scroll settles in roughly half a second; the
    // visible motion is essentially done after the first few frames.
    assert!(frames < 45, "took {frames} frames to settle");
    assert!((current - target).abs() <= 0.35);
    assert!(ease_scroll_toward(100.0, 100.0, 0.016) == 100.0);
}

#[test]
fn strip_offsets_include_gaps_between_width_fitted_pages() {
    let dims = vec![
        Some((800, 1200)),
        Some((1600, 900)),
        None,
        Some((800, 5000)),
    ];
    let (offsets, total) = strip_prefix_offsets(&dims, 4, 800.0, 8.0);
    // Heights at 800px wide: 1200, 450, 160 (placeholder), 5000; gap 8.
    assert_eq!(offsets.len(), 5);
    assert!((offsets[0] - 0.0).abs() < 1e-3);
    assert!((offsets[1] - 1208.0).abs() < 1e-3);
    assert!((offsets[2] - 1666.0).abs() < 1e-3);
    assert!((offsets[3] - 1834.0).abs() < 1e-3);
    assert!((offsets[4] - 6842.0).abs() < 1e-3);
    // Content height excludes the trailing gap after the last page.
    assert!((total - 6834.0).abs() < 1e-3);
}

#[test]
fn strip_index_tracks_page_under_strip_coordinate() {
    let dims = vec![Some((800, 1200)), Some((1600, 900)), Some((800, 5000))];
    let (offsets, total) = strip_prefix_offsets(&dims, 3, 800.0, 8.0);
    // Page tops: 0, 1208, 1666; content height 6666.
    assert_eq!(strip_index_for(&offsets, total, 3, -50.0), 0);
    assert_eq!(strip_index_for(&offsets, total, 3, 0.0), 0);
    assert_eq!(strip_index_for(&offsets, total, 3, 1200.0), 0);
    assert_eq!(strip_index_for(&offsets, total, 3, 1208.0), 1);
    assert_eq!(strip_index_for(&offsets, total, 3, 1660.0), 1);
    assert_eq!(strip_index_for(&offsets, total, 3, 1666.0), 2);
    assert_eq!(strip_index_for(&offsets, total, 3, 99999.0), 2);
}

#[test]
fn tall_image_is_sliced_into_tiles_and_resized() {
    // 400 x 5000 original; requesting 200px wide gives 200 x 2500, which
    // is split into tiles of at most STRIP_TILE_MAX_H (512) rows:
    // 512 + 512 + 512 + 512 + 452.
    let path = std::env::temp_dir().join(format!("kettu-strip-test-{}.png", std::process::id()));
    let img = image::RgbaImage::from_pixel(400, 5000, image::Rgba([0x10, 0x20, 0x30, 0xFF]));
    img.save(&path).unwrap();
    let decoded = decode_strip_tiles(&path, 200).unwrap();
    let _ = std::fs::remove_file(&path);
    assert_eq!(decoded.decoded_w, 200);
    let tiles = decoded.tiles;
    assert_eq!(tiles.len(), 5);
    let sizes: Vec<(i32, i32)> = tiles
        .iter()
        .map(|tile| {
            let size = tile.size(0);
            (size.width.0, size.height.0)
        })
        .collect();
    // A tiny blurred copy is produced in the same job for frosted toolbars
    // (with a 1px transparent-safe padding around it for edge bleed).
    let blur = decoded.blur.expect("strip blur proxy");
    let blur_size = blur.size(0);
    assert!(blur_size.width.0 <= 50 && blur_size.height.0 <= 50);
    assert_eq!(
        sizes,
        vec![(200, 512), (200, 512), (200, 512), (200, 512), (200, 452)]
    );
    // GPUI expects BGRA; source RGBA (0x10, 0x20, 0x30, 0xFF) becomes
    // [0x30, 0x20, 0x10, 0xFF] in every tile.
    for tile in &tiles {
        let bytes = tile.as_bytes(0).unwrap();
        assert_eq!(&bytes[0..4], &[0x30, 0x20, 0x10, 0xFF]);
    }
}

#[test]
fn narrow_original_is_not_upscaled_in_strip_tiles() {
    let path = std::env::temp_dir().join(format!("kettu-strip-narrow-{}.png", std::process::id()));
    let img = image::RgbaImage::from_pixel(120, 600, image::Rgba([10, 20, 30, 255]));
    img.save(&path).unwrap();
    let decoded = decode_strip_tiles(&path, 512).unwrap();
    let _ = std::fs::remove_file(&path);
    assert_eq!(decoded.decoded_w, 120);
    // 600 rows split into two tiles at the 512-row tile limit.
    assert_eq!(decoded.tiles.len(), 2);
    let heights: Vec<i32> = decoded
        .tiles
        .iter()
        .map(|tile| tile.size(0).height.0)
        .collect();
    assert_eq!(heights, vec![512, 88]);
}

#[test]
fn strip_scrollbar_track_and_overlay_visibility() {
    // Solid bars / open thumbnail strip: the canvas sits between the bars,
    // so the track spans the whole canvas with a small margin.
    let (top, height) = strip_bar_track(686.0, 0.0, 0.0);
    assert_eq!(top, STRIP_BAR_MARGIN);
    assert_eq!(top + height, 686.0 - STRIP_BAR_MARGIN);

    // Windowed overlay (floating frosted bars always visible) and fullscreen
    // while the hover-revealed bars are shown: reserve both toolbar heights.
    let (top, height) = strip_bar_track(780.0, TOP_H, BOTTOM_H);
    assert_eq!(top, TOP_H + STRIP_BAR_MARGIN);
    assert_eq!(top + height, 780.0 - BOTTOM_H - STRIP_BAR_MARGIN);
    assert!(top >= TOP_H);
    assert!(top + height <= 780.0 - BOTTOM_H);

    // Fullscreen with the toolbars hidden: the track runs nearly edge to
    // edge instead of floating with a 48px / 46px gap.
    let (top, height) = strip_bar_track(1440.0, 0.0, 0.0);
    assert_eq!(top, STRIP_BAR_MARGIN);
    assert_eq!(top + height, 1440.0 - STRIP_BAR_MARGIN);
    assert!(top < TOP_H);
    assert!(top + height > 1440.0 - BOTTOM_H);

    // Tiny canvases never produce a negative track.
    let (_, height) = strip_bar_track(10.0, TOP_H, BOTTOM_H);
    assert!(height >= 1.0);

    // Overlay scrollbar visibility: pinned while hovered / dragged or within
    // the idle delay after scrolling, then completely hidden.
    assert_eq!(strip_bar_target(true, None), 1.0);
    assert_eq!(strip_bar_target(false, Some(0.0)), 1.0);
    assert_eq!(
        strip_bar_target(false, Some(STRIP_BAR_IDLE_DELAY * 0.5)),
        1.0
    );
    assert_eq!(
        strip_bar_target(false, Some(STRIP_BAR_IDLE_DELAY + 0.01)),
        0.0
    );
    assert_eq!(strip_bar_target(false, None), 0.0);

    // Fade eases toward the target and snaps exactly to it (fully hidden).
    let mut alpha = 0.0f32;
    for _ in 0..120 {
        alpha = ease_strip_bar_alpha(alpha, 1.0, 1.0 / 60.0);
    }
    assert_eq!(alpha, 1.0);
    let mut alpha = 1.0f32;
    for _ in 0..180 {
        alpha = ease_strip_bar_alpha(alpha, 0.0, 1.0 / 60.0);
    }
    assert_eq!(alpha, 0.0);
}

#[test]
fn strip_fit_zoom_uses_the_same_percentage_scale_as_normal_mode() {
    // A 2000px-wide webtoon page in a 1280px canvas: fit-width = 64%,
    // matching what normal mode shows for 100% = actual pixels.
    let fit = strip_fit_zoom(1280.0, 2000.0);
    assert!((fit - 0.64).abs() < 1e-4);
    assert!((2000.0 * fit - 1280.0).abs() < 0.01);

    // Small pages are not upscaled at fit ("适合宽度" stays 100%), the
    // same way normal mode caps its fit zoom at 100%.
    assert_eq!(strip_fit_zoom(1280.0, 800.0), 1.0);

    // Extreme sizes never produce a zero / invalid fit zoom.
    assert!(strip_fit_zoom(100.0, 100000.0) > 0.0);
    assert!(strip_fit_zoom(1280.0, 2000.0) <= 1.0);
}

#[test]
fn svg_files_are_rasterized_with_intrinsic_size_and_aspect() {
    let path = std::env::temp_dir().join(format!("kettu-svg-test-{}.svg", std::process::id()));
    std::fs::write(
            &path,
            r##"<svg xmlns="http://www.w3.org/2000/svg" width="400" height="300" viewBox="0 0 400 300"><rect width="400" height="300" fill="#ff0000"/><circle cx="200" cy="150" r="80" fill="#0000ff"/></svg>"##,
        )
        .unwrap();

    // Intrinsic logical size comes from the SVG itself (no EXIF).
    assert_eq!(read_oriented_dimensions(&path).unwrap(), (400, 300));

    // Rasterized for a 160px thumbnail / proxy cap, keeping the aspect ratio.
    let thumb = decode_svg(&path, Some(160)).unwrap();
    assert_eq!((thumb.width(), thumb.height()), (160, 120));

    // Long-strip tiles: rasterized at the target bucket width.
    let strip = decode_strip_tiles(&path, 200).unwrap();
    assert_eq!(strip.decoded_w, 200);
    assert_eq!(strip.tiles.len(), 1);
    assert_eq!(strip.tiles[0].size(0).height.0, 150);
    let blur = strip.blur.expect("strip blur proxy");
    let blur_size = blur.size(0);
    assert!(blur_size.width.0 <= 50 && blur_size.height.0 <= 50);

    // Tiles are BGRA: the middle of the circle is blue, the corner is red.
    let bytes = strip.tiles[0].as_bytes(0).unwrap();
    let rgb = |x: usize, y: usize| {
        let i = (y * 200 + x) * 4;
        (bytes[i + 2], bytes[i + 1], bytes[i])
    };
    let (r, g, b) = rgb(100, 75);
    assert!(b > 180 && r < 60, "center should be blue, got {r},{g},{b}");
    let (r, g, b) = rgb(5, 5);
    assert!(r > 180 && b < 60, "corner should be red, got {r},{g},{b}");

    let _ = std::fs::remove_file(&path);
}

#[test]
fn bmp_with_all_zero_alpha_is_shown_opaque() {
    // A 32-bit BITMAPV4 BMP whose alpha bytes are all 0 (common from tools
    // that write a V4/V5 header with an alpha mask but never fill alpha).
    let (w, h) = (4u32, 3u32);
    let off = 14 + 108;
    let data_size = w * h * 4;
    let mut data: Vec<u8> = Vec::new();
    data.extend_from_slice(b"BM");
    data.extend_from_slice(&(off + data_size).to_le_bytes());
    data.extend_from_slice(&0u32.to_le_bytes());
    data.extend_from_slice(&off.to_le_bytes());
    data.extend_from_slice(&108u32.to_le_bytes()); // BITMAPV4HEADER
    data.extend_from_slice(&(w as i32).to_le_bytes());
    data.extend_from_slice(&(h as i32).to_le_bytes());
    data.extend_from_slice(&1u16.to_le_bytes());
    data.extend_from_slice(&32u16.to_le_bytes());
    data.extend_from_slice(&3u32.to_le_bytes()); // BI_BITFIELDS
    data.extend_from_slice(&data_size.to_le_bytes());
    data.extend_from_slice(&2835u32.to_le_bytes());
    data.extend_from_slice(&2835u32.to_le_bytes());
    data.extend_from_slice(&0u32.to_le_bytes());
    data.extend_from_slice(&0u32.to_le_bytes());
    data.extend_from_slice(&0x00FF0000u32.to_le_bytes()); // R
    data.extend_from_slice(&0x0000FF00u32.to_le_bytes()); // G
    data.extend_from_slice(&0x000000FFu32.to_le_bytes()); // B
    data.extend_from_slice(&0xFF000000u32.to_le_bytes()); // A
    data.extend_from_slice(b"BGRs");
    data.resize(data.len() + 48, 0); // endpoints + gamma
    for _ in 0..(w * h) {
        data.extend_from_slice(&[0x30, 0x60, 0xC0, 0x00]); // B, G, R, A = 0
    }
    let path = std::env::temp_dir().join(format!("kettu-bmp-alpha0-{}.bmp", std::process::id()));
    std::fs::write(&path, &data).unwrap();
    let decoded = decode_static_oriented(&path).unwrap();
    let _ = std::fs::remove_file(&path);
    let rgba = decoded.to_rgba8();
    assert_eq!(rgba.dimensions(), (w, h));
    assert_eq!(
        rgba.get_pixel(1, 1).0,
        [0xC0, 0x60, 0x30, 0xFF],
        "colours kept, alpha forced opaque"
    );
}

#[test]
fn window_state_round_trips_and_rejects_garbage() {
    let saved = SavedWindow {
        x: -120.0,
        y: 48.0,
        width: 1100.0,
        height: 720.0,
        maximized: true,
    };
    assert_eq!(parse(&serialize(&saved)), Some(saved));

    // Missing fields, non-finite values and zero sizes are all rejected.
    assert_eq!(parse(""), None);
    assert_eq!(parse("x=10\ny=10\nwidth=800"), None);
    assert_eq!(parse("x=NaN\ny=10\nwidth=800\nheight=600"), None);
    assert_eq!(parse("x=10\ny=10\nwidth=0\nheight=600\nmaximized=0"), None);

    let without_flag = parse("x=10\ny=20\nwidth=1000\nheight=700").unwrap();
    assert!(!without_flag.maximized);
}

#[test]
fn window_state_stays_on_the_display_it_was_placed_on() {
    let primary = WorkArea {
        x: 0.0,
        y: 0.0,
        width: 1920.0,
        height: 1040.0,
    };
    let secondary = WorkArea {
        x: 1920.0,
        y: 0.0,
        width: 1920.0,
        height: 1040.0,
    };
    let saved = SavedWindow {
        x: 2200.0,
        y: 120.0,
        width: 1200.0,
        height: 800.0,
        maximized: false,
    };
    let fit = fit_to_displays(saved, &[primary, secondary], primary);
    assert_eq!(fit, saved);
}

#[test]
fn window_state_centres_window_when_its_monitor_is_gone() {
    let primary = WorkArea {
        x: 0.0,
        y: 0.0,
        width: 1920.0,
        height: 1040.0,
    };
    let saved = SavedWindow {
        x: 4200.0,
        y: 120.0,
        width: 1200.0,
        height: 800.0,
        maximized: true,
    };
    let fit = fit_to_displays(saved, &[primary], primary);
    assert_eq!(
        fit,
        SavedWindow {
            x: 360.0,
            y: 120.0,
            width: 1200.0,
            height: 800.0,
            maximized: true,
        }
    );
}

#[test]
fn window_state_clamps_oversized_and_partly_offscreen_windows() {
    let primary = WorkArea {
        x: 0.0,
        y: 0.0,
        width: 1920.0,
        height: 1040.0,
    };
    let oversized = SavedWindow {
        x: 100.0,
        y: 100.0,
        width: 2600.0,
        height: 1600.0,
        maximized: false,
    };
    let fit = fit_to_displays(oversized, &[primary], primary);
    assert_eq!((fit.x, fit.y), (0.0, 0.0));
    assert_eq!((fit.width, fit.height), (1920.0, 1040.0));

    let partly_offscreen = SavedWindow {
        x: -80.0,
        y: -40.0,
        width: 1200.0,
        height: 800.0,
        maximized: false,
    };
    let fit = fit_to_displays(partly_offscreen, &[primary], primary);
    assert_eq!((fit.x, fit.y), (0.0, 0.0));
    assert_eq!((fit.width, fit.height), (1200.0, 800.0));
}

#[test]
fn window_state_does_not_restore_fullscreen() {
    use gpui_kit::{Bounds, WindowBounds, point, px, size};

    let bounds = Bounds::new(point(px(10.0), px(20.0)), size(px(1000.0), px(700.0)));
    assert!(SavedWindow::from_window_bounds(WindowBounds::Fullscreen(bounds)).is_none());

    let windowed = SavedWindow::from_window_bounds(WindowBounds::Windowed(bounds)).unwrap();
    assert!(!windowed.maximized);
    let maximized = SavedWindow::from_window_bounds(WindowBounds::Maximized(bounds)).unwrap();
    assert!(maximized.maximized);
    assert_eq!(
        (maximized.x, maximized.y, maximized.width, maximized.height),
        (10.0, 20.0, 1000.0, 700.0)
    );
}

#[test]
fn file_manager_view_sort_uses_folder_memory_then_default() {
    use crate::folder_order::arke::{SortColumn, resolve_view_sort};
    use std::path::Path;

    let views = r#"{
        "version": 1,
        "folders": [
            { "path": "C:\\Users\\tangx\\Downloads", "view": "details", "sort_by": "modified", "descending": true },
            { "path": "C:\\Users\\tangx\\Pictures\\Screenshots", "view": "icons", "sort_by": "modified", "descending": true, "then_by": [ { "sort_by": "size", "descending": false } ] },
            { "path": "C:\\Users\\tangx\\Pictures", "sort_by": "name", "descending": true, "subfolders": true }
        ]
    }"#;
    let settings = r#"{ "sort_by": "name", "sort_descending": false }"#;

    let downloads = resolve_view_sort(views, settings, Path::new(r"C:\Users\tangx\Downloads"))
        .expect("remembered view");
    assert_eq!(downloads.primary.column, SortColumn::Modified);
    assert!(downloads.primary.descending);
    assert!(downloads.then.is_empty());

    // Case and trailing separators do not matter.
    let exact = resolve_view_sort(
        views,
        settings,
        Path::new(r"c:\users\tangx\pictures\screenshots\"),
    )
    .expect("remembered view");
    assert_eq!(exact.primary.column, SortColumn::Modified);
    assert_eq!(exact.then.len(), 1);
    assert_eq!(exact.then[0].column, SortColumn::Size);

    // A subfolder of a folder with "apply to subfolders" inherits its sort.
    let inherited = resolve_view_sort(views, settings, Path::new(r"C:\Users\tangx\Pictures\2026"))
        .expect("inherited view");
    assert_eq!(inherited.primary.column, SortColumn::Name);
    assert!(inherited.primary.descending);

    // A folder Arke has no remembered view for uses Arke's default sort.
    let fallback =
        resolve_view_sort(views, settings, Path::new(r"D:\new-folder")).expect("default view");
    assert_eq!(fallback.primary.column, SortColumn::Name);
    assert!(!fallback.primary.descending);
}

#[test]
fn file_manager_name_sort_is_natural() {
    use crate::folder_order::arke::{SortColumn, SortKey, ViewSort, sort_files};
    use std::path::PathBuf;

    let mut files: Vec<PathBuf> = ["10.png", "2.png", "a10.png", "1.png", "a2.png", "a1.png"]
        .iter()
        .map(PathBuf::from)
        .collect();
    let sort = ViewSort {
        primary: SortKey {
            column: SortColumn::Name,
            descending: false,
        },
        then: Vec::new(),
    };
    sort_files(&mut files, &sort);
    let names: Vec<String> = files
        .iter()
        .map(|p| p.file_name().unwrap().to_string_lossy().into_owned())
        .collect();
    assert_eq!(
        names,
        ["1.png", "2.png", "10.png", "a1.png", "a2.png", "a10.png"]
    );
}
