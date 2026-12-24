// IPC 类型化层（抄 Clash Verge specta 纪律的轻量版）：
// 46 个字符串通道保留（界面不用大改），但参数解析与错误码集中在此，
// 不再各通道手写 as_bool/as_str 猜类型；错误带稳定错误码，前端/日志可据此分类。
use serde_json::Value;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ErrorCode {
    Conflict,        // 系统代理被别的软件占用，需用户确认接管
    NoSubscription,  // 没订阅不能开代理/TUN
    PortConflict,    // 内核端口被占
    CoreNotReady,    // 内核没起来/接口无响应
    PrivilegeRequired, // 特权助手不可用
    InvalidArg,      // 参数不对
    Unknown,
}

impl ErrorCode {
    pub fn as_str(&self) -> &'static str {
        match self {
            ErrorCode::Conflict => "CONFLICT",
            ErrorCode::NoSubscription => "NO_SUBSCRIPTION",
            ErrorCode::PortConflict => "PORT_CONFLICT",
            ErrorCode::CoreNotReady => "CORE_NOT_READY",
            ErrorCode::PrivilegeRequired => "PRIVILEGE_REQUIRED",
            ErrorCode::InvalidArg => "INVALID_ARG",
            ErrorCode::Unknown => "UNKNOWN",
        }
    }
}

/// 从错误文案分类稳定错误码（文案仍给人看，码给程序/日志分类）。
pub fn classify_error(msg: &str) -> ErrorCode {
    if msg.starts_with("CONFLICT:") {
        ErrorCode::Conflict
    } else if msg.contains("还没有导入订阅") || msg.contains("没有订阅") {
        ErrorCode::NoSubscription
    } else if msg.contains("端口冲突") {
        ErrorCode::PortConflict
    } else if msg.contains("特权助手") {
        ErrorCode::PrivilegeRequired
    } else if msg.contains("内核") && (msg.contains("未启动") || msg.contains("没起来") || msg.contains("无响应") || msg.contains("超时")) {
        ErrorCode::CoreNotReady
    } else if msg.contains("不对") || msg.contains("要在") || msg.contains("不能为空") {
        ErrorCode::InvalidArg
    } else {
        ErrorCode::Unknown
    }
}

/// 类型化参数：开关类通道（toggle/tun）只认 bool 或 {on:bool}，不猜字符串。
pub fn bool_arg(arg: &Value) -> Option<bool> {
    arg.as_bool().or_else(|| arg.get("on").and_then(|v| v.as_bool()))
}
/// 字符串类通道：只认字符串或 {value/name/id: 字符串}。
pub fn string_arg(arg: &Value) -> String {
    if let Some(s) = arg.as_str() {
        return s.to_string();
    }
    for k in ["value", "name", "id", "url", "text"] {
        if let Some(s) = arg.get(k).and_then(|v| v.as_str()) {
            return s.to_string();
        }
    }
    String::new()
}
/// 已知通道表：未知通道直接报 INVALID_ARG，不静默落空。
pub const CHANNELS: &[&str] = &[
    "add-rule",
    "clear-logs",
    "client-error",
    "copy-text",
    "delay",
    "delete-rule",
    "delete-sub",
    "geo-update",
    "get-global-extend",
    "get-kernel-config",
    "get-sub-profile",
    "get-sub-url",
    "hide-window",
    "import-sub",
    "logs",
    "mode",
    "network-info",
    "node-detail",
    "open-log-dir",
    "proxies",
    "proxy-info",
    "proxy-leftovers",
    "cleanup-proxy-leftovers",
    "read-clipboard",
    "read-traffic-log",
    "refresh-sub",
    "rename-sub",
    "reorder-subs",
    "restore-rules",
    "rules-info",
    "save-global-extend",
    "save-kernel-config",
    "save-sub-profile",
    "save-traffic-log",
    "select-node",
    "select-proxy",
    "settings",
    "speedtest",
    "state",
    "switch-sub",
    "toggle",
    "toggle-force",
    "traffic-log-size",
    "tun",
    "version",
    "wifi-info",
];
pub fn known_channel(channel: &str) -> bool {
    CHANNELS.contains(&channel)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn typed_args_and_codes() {
        assert_eq!(bool_arg(&json!(true)), Some(true));
        assert_eq!(bool_arg(&json!({"on": false})), Some(false));
        assert_eq!(bool_arg(&json!("yes")), None);
        assert_eq!(string_arg(&json!("美国01")), "美国01");
        assert_eq!(string_arg(&json!({"name": "x"})), "x");
        assert_eq!(classify_error("CONFLICT:系统代理现在指向 127.0.0.1:7897"), ErrorCode::Conflict);
        assert_eq!(classify_error("端口冲突：45617 已被占用"), ErrorCode::PortConflict);
        assert_eq!(classify_error("还没有导入订阅链接"), ErrorCode::NoSubscription);
        assert_eq!(classify_error("TUN 特权助手不可用"), ErrorCode::PrivilegeRequired);
        assert!(known_channel("tun"));
        assert!(known_channel("proxy-leftovers"));
        assert!(known_channel("cleanup-proxy-leftovers"));
        assert!(!known_channel("nope"));
    }
}
