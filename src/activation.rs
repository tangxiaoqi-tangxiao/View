use std::{
    path::{Path, PathBuf},
    sync::mpsc,
    time::Duration,
};
use windows::{
    ApplicationModel::{Activation::FileActivatedEventArgs, AppInstance},
    Win32::{
        Foundation::ERROR_INSUFFICIENT_BUFFER,
        Storage::Packaging::Appx::GetCurrentPackageFullName,
        System::WinRT::{RO_INIT_MULTITHREADED, RoInitialize, RoUninitialize},
    },
    core::Interface,
};

fn file_activation() -> Option<(PathBuf, FileActivatedEventArgs)> {
    let activation = AppInstance::GetActivatedEventArgs()
        .ok()?
        .cast::<FileActivatedEventArgs>()
        .ok()?;
    let item = activation.Files().ok()?.GetAt(0).ok()?;
    let path = PathBuf::from(item.Path().ok()?.to_os_string());
    path.is_absolute().then_some((path, activation))
}

fn image_order(
    selected: &Path,
    paths: impl Iterator<Item = Option<PathBuf>>,
) -> Option<Vec<PathBuf>> {
    let mut images = Vec::new();
    for path in paths {
        let path = path?;
        if path
            .extension()
            .and_then(|s| s.to_str())
            .is_some_and(crate::imaging::is_image)
        {
            images.push(path);
        }
    }
    images.iter().any(|p| p == selected).then_some(images)
}

fn neighbors(selected: &Path, activation: &FileActivatedEventArgs) -> Option<Vec<PathBuf>> {
    let query = activation.NeighboringFilesQuery().ok()?;
    let list = query
        .GetFilesAsyncDefaultStartAndCount()
        .ok()?
        .join()
        .ok()?;
    image_order(
        selected,
        (0..list.Size().ok()?).map(|i| {
            Some(PathBuf::from(
                list.GetAt(i).ok()?.Path().ok()?.to_os_string(),
            ))
        }),
    )
}

pub(super) fn startup(mut path: Option<PathBuf>) -> (Option<PathBuf>, Option<Vec<PathBuf>>) {
    let mut len = 0;
    // Unpackaged launches have no activation context. Leave GPUI's COM apartment alone.
    if unsafe { GetCurrentPackageFullName(&mut len, None) } == ERROR_INSUFFICIENT_BUFFER {
        let (tx, rx) = mpsc::channel();
        let (selected_tx, selected_rx) = mpsc::channel();
        let _ = std::thread::Builder::new()
            .name("file-activation".into())
            .spawn(move || {
                if unsafe { RoInitialize(RO_INIT_MULTITHREADED) }.is_err() {
                    return;
                }
                if let Some((selected, activation)) = file_activation() {
                    let _ = selected_tx.send(selected.clone());
                    let _ = tx.send(neighbors(&selected, &activation));
                }
                unsafe { RoUninitialize() };
            });
        // A slow shell provider must not indefinitely block the first window.
        let order = rx.recv_timeout(Duration::from_secs(3)).ok().flatten();
        path = selected_rx.try_recv().ok().or(path);
        if order.is_some() {
            return (path, order);
        }
    }
    let order = path.as_deref().and_then(crate::folder_order::snapshot);
    (path, order)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn preserves_shell_order_and_filters_non_images() {
        let files = ["z.png", "a.txt", "b.JPG", "a.webp"].map(|p| Some(PathBuf::from(p)));
        let order = image_order(Path::new("b.JPG"), files.into_iter()).unwrap();
        assert_eq!(order, ["z.png", "b.JPG", "a.webp"].map(PathBuf::from));
    }

    #[test]
    fn rejects_incomplete_or_unrelated_views() {
        let selected = Path::new("images/a.png");
        assert!(image_order(selected, [Some(PathBuf::from("other/a.png"))].into_iter()).is_none());
        assert!(image_order(selected, [Some(selected.to_owned()), None].into_iter()).is_none());
    }
}
