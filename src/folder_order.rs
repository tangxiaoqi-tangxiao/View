use std::path::{Path, PathBuf};

/// Normalize a path for comparison against paths stored or reported by other
/// applications (Arke's view config, Explorer's view items): no `\\?\` prefix,
/// no trailing separator, case-insensitive.
fn path_key(path: &Path) -> String {
    let text = path.to_string_lossy();
    let text = text.strip_prefix(r"\\?\").unwrap_or(&text);
    text.trim_end_matches(['\\', '/']).to_lowercase()
}

/// Read the file-manager order for the folder containing `path` at open time.
///
/// * Arke: Arke hands its folder view (sort columns) only to packaged apps
///   like Photos through `ShellExecuteEx`'s site chain; classic Win32 apps like
///   View receive just the file path. To follow Arke's sorts we mirror the
///   sort Arke remembers for that folder using the same rules as Arke's
///   `core::sort` (Windows collation keys for names, direction-aware name
///   tie-break, secondary keys, "apply to subfolders").
/// * Windows Explorer: the displayed order of the foreground matching view.
/// * Anything else: `None`, and the caller falls back to directory enumeration.
pub(crate) fn snapshot(path: &Path) -> Option<Vec<PathBuf>> {
    let selected = std::path::absolute(path).ok()?;

    #[cfg(windows)]
    let from_arke_first = windows_ui::foreground_is_arke();
    #[cfg(not(windows))]
    let from_arke_first = false;

    if from_arke_first {
        if let Some(files) = arke::snapshot(&selected) {
            return Some(files);
        }
    }
    #[cfg(windows)]
    if let Some(files) = explorer::snapshot(&selected) {
        return Some(files);
    }
    arke::snapshot(&selected)
}

#[cfg(windows)]
mod windows_ui {
    use windows::Win32::UI::WindowsAndMessaging::{GetClassNameW, GetForegroundWindow};

    /// True while an Arke file-manager window is the foreground window (the
    /// usual state when the user double-clicks an image inside Arke).
    pub(super) fn foreground_is_arke() -> bool {
        let hwnd = unsafe { GetForegroundWindow() };
        if hwnd.0.is_null() {
            return false;
        }
        let mut buffer = [0u16; 64];
        let len = unsafe { GetClassNameW(hwnd, &mut buffer) };
        if len <= 0 {
            return false;
        }
        String::from_utf16_lossy(&buffer[..len as usize]).eq_ignore_ascii_case("ArkeWindow")
    }
}

/// Arke file manager support: Arke remembers a sort per folder in
/// `%APPDATA%\Arke\folder_views.json` (and defaults in `settings.json`).
/// The config stores only the sort columns; the order itself is recomputed
/// here with Arke's algorithm from its open-source `core::sort` module.
pub(crate) mod arke {
    use super::*;
    use serde_json::Value;
    use std::cmp::Ordering;
    use std::fs;
    use std::time::SystemTime;

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub(crate) enum SortColumn {
        Name,
        Modified,
        Size,
        Created,
        Type,
        Extension,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub(crate) struct SortKey {
        pub(crate) column: SortColumn,
        pub(crate) descending: bool,
    }

    #[derive(Clone, Debug, PartialEq, Eq)]
    pub(crate) struct ViewSort {
        pub(crate) primary: SortKey,
        pub(crate) then: Vec<SortKey>,
    }

    fn parse_sort_column(value: &str) -> Option<SortColumn> {
        match value.to_ascii_lowercase().as_str() {
            "name" => Some(SortColumn::Name),
            "modified" | "date_modified" | "modified_date" => Some(SortColumn::Modified),
            "size" => Some(SortColumn::Size),
            "created" | "date_created" | "created_date" => Some(SortColumn::Created),
            "type" | "kind" => Some(SortColumn::Type),
            "extension" | "ext" => Some(SortColumn::Extension),
            _ => None,
        }
    }

    fn parse_stored_sort(folder: &Value) -> Option<ViewSort> {
        let primary_column = folder
            .get("sort_by")
            .and_then(Value::as_str)
            .and_then(parse_sort_column)?;
        let descending = folder
            .get("descending")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let mut then: Vec<SortKey> = Vec::new();
        if let Some(keys) = folder.get("then_by").and_then(Value::as_array) {
            for entry in keys {
                let Some(column) = entry
                    .get("sort_by")
                    .and_then(Value::as_str)
                    .and_then(parse_sort_column)
                else {
                    continue;
                };
                // Arke keeps at most two extra keys and drops repeats.
                if column == primary_column
                    || then.iter().any(|key| key.column == column)
                    || then.len() >= 2
                {
                    continue;
                }
                then.push(SortKey {
                    column,
                    descending: entry
                        .get("descending")
                        .and_then(Value::as_bool)
                        .unwrap_or(false),
                });
            }
        }
        Some(ViewSort {
            primary: SortKey {
                column: primary_column,
                descending,
            },
            then,
        })
    }

    /// Pick the sort Arke uses for `dir`: the folder's own remembered view,
    /// otherwise the nearest ancestor whose "apply to subfolders" is set,
    /// otherwise Arke's default sort from `settings.json`.
    pub(crate) fn resolve_view_sort(
        folder_views: &str,
        settings: &str,
        dir: &Path,
    ) -> Option<ViewSort> {
        if let Ok(views) = serde_json::from_str::<Value>(folder_views) {
            if let Some(folders) = views.get("folders").and_then(Value::as_array) {
                for (depth, ancestor) in dir.ancestors().enumerate() {
                    let key = path_key(ancestor);
                    let found = folders.iter().find(|folder| {
                        let Some(path) = folder.get("path").and_then(Value::as_str) else {
                            return false;
                        };
                        path_key(Path::new(path)) == key
                            && (depth == 0
                                || folder
                                    .get("subfolders")
                                    .and_then(Value::as_bool)
                                    .unwrap_or(false))
                    });
                    if let Some(folder) = found {
                        return parse_stored_sort(folder);
                    }
                }
            }
        }
        let settings: Value = serde_json::from_str(settings).ok()?;
        let column = settings
            .get("sort_by")
            .and_then(Value::as_str)
            .and_then(parse_sort_column)?;
        let descending = settings
            .get("sort_descending")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        Some(ViewSort {
            primary: SortKey { column, descending },
            then: Vec::new(),
        })
    }

    fn config_dir() -> Option<PathBuf> {
        ["APPDATA", "LOCALAPPDATA"].iter().find_map(|var| {
            let base = std::env::var_os(var)?;
            let dir = PathBuf::from(base).join("Arke");
            dir.is_dir().then_some(dir)
        })
    }

    pub(crate) fn snapshot(selected: &Path) -> Option<Vec<PathBuf>> {
        let dir = selected.parent()?;
        let config = config_dir()?;
        let views = fs::read_to_string(config.join("folder_views.json")).unwrap_or_default();
        let settings = fs::read_to_string(config.join("settings.json")).unwrap_or_default();
        let sort = resolve_view_sort(&views, &settings, dir)?;

        let mut files: Vec<PathBuf> = fs::read_dir(dir)
            .into_iter()
            .flatten()
            .flatten()
            .map(|entry| entry.path())
            .filter(|path| {
                path.is_file()
                    && path
                        .extension()
                        .and_then(|ext| ext.to_str())
                        .is_some_and(crate::imaging::is_image)
            })
            .collect();
        sort_files(&mut files, &sort);
        Some(files)
    }

    fn raw_name(path: &Path) -> String {
        path.file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default()
    }

    /// Windows sort key, as Arke's `collate::key`: `LCMAP_SORTKEY` with
    /// `NORM_IGNORECASE` and `SORT_DIGITSASNUMBERS` in the user's locale.
    #[cfg(windows)]
    fn collation_key(name: &str) -> Option<Vec<u8>> {
        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn LCMapStringEx(
                locale: *const u16,
                flags: u32,
                src: *const u16,
                cch_src: i32,
                dst: *mut u16,
                cch_dst: i32,
                version: *const std::ffi::c_void,
                reserved: *const std::ffi::c_void,
                sort_handle: isize,
            ) -> i32;
        }
        const LCMAP_SORTKEY: u32 = 0x0000_0400;
        const NORM_IGNORECASE: u32 = 0x0000_0001;
        const SORT_DIGITSASNUMBERS: u32 = 0x0000_0008;
        let flags = LCMAP_SORTKEY | NORM_IGNORECASE | SORT_DIGITSASNUMBERS;
        let wide: Vec<u16> = name.encode_utf16().collect();
        if wide.is_empty() {
            return Some(Vec::new());
        }
        let need = unsafe {
            LCMapStringEx(
                std::ptr::null(),
                flags,
                wide.as_ptr(),
                wide.len() as i32,
                std::ptr::null_mut(),
                0,
                std::ptr::null(),
                std::ptr::null(),
                0,
            )
        };
        if need <= 0 {
            return None;
        }
        let mut buffer = vec![0u8; need as usize];
        let got = unsafe {
            LCMapStringEx(
                std::ptr::null(),
                flags,
                wide.as_ptr(),
                wide.len() as i32,
                buffer.as_mut_ptr().cast::<u16>(),
                need,
                std::ptr::null(),
                std::ptr::null(),
                0,
            )
        };
        if got <= 0 {
            return None;
        }
        buffer.truncate(got as usize);
        Some(buffer)
    }

    /// Arke's `name_cmp`: Windows collation key, then the exact name as a
    /// total-order tiebreaker.
    fn compare_names(a: &Path, b: &Path) -> Ordering {
        let a_name = raw_name(a);
        let b_name = raw_name(b);
        #[cfg(windows)]
        if let (Some(left), Some(right)) = (collation_key(&a_name), collation_key(&b_name)) {
            let order = left.cmp(&right);
            if order != Ordering::Equal {
                return order;
            }
            return a_name.cmp(&b_name);
        }
        let order = a_name.to_lowercase().cmp(&b_name.to_lowercase());
        order.then_with(|| a_name.cmp(&b_name))
    }

    fn file_time(path: &Path, modified: bool) -> Option<SystemTime> {
        let metadata = fs::metadata(path).ok()?;
        if modified {
            metadata.modified().ok()
        } else {
            metadata.created().ok()
        }
    }

    fn extension(path: &Path) -> String {
        path.extension()
            .and_then(|ext| ext.to_str())
            .unwrap_or("")
            .to_lowercase()
    }

    fn compare_by_column(a: &Path, b: &Path, column: SortColumn) -> Ordering {
        match column {
            SortColumn::Name => compare_names(a, b),
            SortColumn::Modified | SortColumn::Created => {
                let modified = column == SortColumn::Modified;
                file_time(a, modified).cmp(&file_time(b, modified))
            }
            SortColumn::Size => {
                let size = |path: &Path| fs::metadata(path).map(|m| m.len()).unwrap_or(0);
                size(a).cmp(&size(b))
            }
            // Arke sorts "Type" by the localized type text shown in the Type
            // column (e.g. "PNG 文件" / "PNG File"); for image files that is
            // arranged by extension, which is the closest mirror here.
            SortColumn::Type | SortColumn::Extension => extension(a).cmp(&extension(b)),
        }
    }

    /// Arke's final comparison: every key in order (direction applied to each),
    /// then the name (natural/Windows collation) in the primary key's direction.
    pub(crate) fn sort_files(files: &mut [PathBuf], sort: &ViewSort) {
        files.sort_by(|a, b| {
            let mut order = compare_by_column(a, b, sort.primary.column);
            if sort.primary.descending {
                order = order.reverse();
            }
            if order != Ordering::Equal {
                return order;
            }
            for key in &sort.then {
                let mut order = compare_by_column(a, b, key.column);
                if key.descending {
                    order = order.reverse();
                }
                if order != Ordering::Equal {
                    return order;
                }
            }
            let order = compare_names(a, b);
            if sort.primary.descending {
                order.reverse()
            } else {
                order
            }
        });
    }
}

#[cfg(windows)]
mod explorer {
    use super::*;
    use crate::imaging::is_image;
    use windows::{
        Win32::{
            System::{
                Com::{
                    CLSCTX_LOCAL_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance,
                    CoInitializeEx, CoTaskMemFree, CoUninitialize, IServiceProvider,
                },
                Variant::VARIANT,
            },
            UI::{
                Shell::{
                    IEnumIDList, IFolderView, IShellBrowser, IShellFolder, IShellItem,
                    IShellWindows, SHCreateItemWithParent, SID_STopLevelBrowser, SIGDN_FILESYSPATH,
                    SVGIO_ALLVIEW, SVGIO_FLAG_VIEWORDER, ShellWindows,
                },
                WindowsAndMessaging::GetForegroundWindow,
            },
        },
        core::Interface,
    };

    struct ComApartment;

    impl Drop for ComApartment {
        fn drop(&mut self) {
            unsafe { CoUninitialize() };
        }
    }

    pub(super) fn snapshot(selected: &Path) -> Option<Vec<PathBuf>> {
        // Shell COM objects are kept on this thread and dropped before COM is uninitialized.
        unsafe {
            CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok().ok()?;
            let _apartment = ComApartment;
            let foreground = GetForegroundWindow();
            let windows: IShellWindows =
                CoCreateInstance(&ShellWindows, None, CLSCTX_LOCAL_SERVER).ok()?;
            let mut matching = Vec::new();
            for index in 0..windows.Count().ok()? {
                let Ok(dispatch) = windows.Item(&VARIANT::from(index)) else {
                    continue;
                };
                let Ok(provider) = dispatch.cast::<IServiceProvider>() else {
                    continue;
                };
                let Ok(browser) = provider.QueryService::<IShellBrowser>(&SID_STopLevelBrowser)
                else {
                    continue;
                };
                let Ok(shell_view) = browser.QueryActiveShellView() else {
                    continue;
                };
                let Ok(view) = shell_view.cast::<IFolderView>() else {
                    continue;
                };
                if let Some(files) = ordered_images(&view, selected) {
                    let active =
                        !foreground.0.is_null() && browser.GetWindow().ok() == Some(foreground);
                    matching.push((active, files));
                }
            }

            // Multiple views can list the same file using different orders.
            if matching.iter().filter(|(active, _)| *active).count() == 1 {
                return matching
                    .into_iter()
                    .find(|(active, _)| *active)
                    .map(|(_, files)| files);
            }
            if matching.len() == 1 {
                return matching.pop().map(|(_, files)| files);
            }
            None
        }
    }

    fn same_path(a: &Path, b: &Path) -> bool {
        path_key(a) == path_key(b)
    }

    unsafe fn ordered_images(view: &IFolderView, selected: &Path) -> Option<Vec<PathBuf>> {
        let dir = selected.parent()?;
        unsafe {
            let folder = view.GetFolder::<IShellFolder>().ok()?;
            let items = view
                .Items::<IEnumIDList>(SVGIO_ALLVIEW | SVGIO_FLAG_VIEWORDER)
                .ok()?;
            let mut files = Vec::new();
            loop {
                let mut ids = [std::ptr::null_mut()];
                let mut fetched = 0;
                let status = items.Next(&mut ids, Some(&mut fetched));
                if status.is_err() {
                    return None;
                }
                if fetched == 0 || ids[0].is_null() {
                    break;
                }
                let item = SHCreateItemWithParent::<_, IShellItem>(None, &folder, ids[0]);
                CoTaskMemFree(Some(ids[0].cast()));
                let Ok(item) = item else { continue };
                let Ok(name) = item.GetDisplayName(SIGDN_FILESYSPATH) else {
                    continue;
                };
                let path = PathBuf::from(name.to_hstring().to_os_string());
                CoTaskMemFree(Some(name.0.cast()));
                if path.parent().is_some_and(|parent| same_path(parent, dir))
                    && path
                        .extension()
                        .and_then(|ext| ext.to_str())
                        .is_some_and(is_image)
                    && path.is_file()
                {
                    files.push(path);
                }
            }
            files
                .iter()
                .any(|path| same_path(path, selected))
                .then_some(files)
        }
    }
}
