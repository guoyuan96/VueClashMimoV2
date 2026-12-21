fn main() {
    // 界面热更新后窗口加载 http://127.0.0.1:46619（远程 origin），Tauri 2.11+ 对远程
    // origin 的自定义命令做 ACL 检查：必须在这里声明 bridge 命令，生成 allow-bridge
    // 权限，再在 capabilities/default.json 里放行，否则报
    // "Command bridge not allowed by ACL"，界面所有 IPC 全被拒、首页反复重试闪烁。
    tauri_build::try_build(
        tauri_build::Attributes::new()
            .app_manifest(tauri_build::AppManifest::new().commands(&["bridge"])),
    )
    .expect("tauri-build failed");
}
