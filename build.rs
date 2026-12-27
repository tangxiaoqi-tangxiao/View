fn main() {
    println!("cargo:rerun-if-changed=assets/app.rc");
    println!("cargo:rerun-if-changed=assets/icon.ico");
    println!("cargo:rerun-if-changed=assets/icon.png");

    // Windows 可执行文件图标：把 icon.ico 作为 ID 1 的图标资源嵌入 exe。
    // GPUI 的 Windows 后端会用 LoadImageW(module, MAKEINTRESOURCE(1)) 把它
    // 设为窗口类图标，资源管理器 / 任务栏 / Alt-Tab 也读取这份资源。
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        if let Err(result) =
            embed_resource::compile("assets/app.rc", embed_resource::NONE).manifest_optional()
        {
            panic!("failed to embed icon resource: {result:?}");
        }
    }
}
