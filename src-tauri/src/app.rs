// VueClashMimo V2 后端（Tauri + Rust）
// 界面与 Electron 版完全一致（Vue App.vue 原样复用），后端逻辑逐项移植自 Electron main.js：
// 订阅/分组/规则/DNS/TUN/系统代理/终端注入/粘性切换/流量统计/代理IP/测速/日志，行为保持一致。
// V2 与 V1 完全分开：独立数据目录（~/Library/Application Support/VueClashMimoV2）、独立端口组
// （混合 45617/控制 19091/DNS 1054/查IP 45618起，V1 是 44617/19090/1053/44618起），控件/设置/流量/日志互不影响。
// 唯一保留：首次启动从 V1 只复制订阅（含 URL 与已下载节点），之后两版订阅各自独立、互不回写。
use serde_json::{json, Map, Value};
use std::collections::{HashMap, HashSet};
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Emitter, Manager, State, WindowEvent};
use crate::runstate::{ProxyState, RunState};

pub struct Shared {
    state: Value,
    logs: Vec<Value>,
    core: Option<Child>,
    core_pid: u32,
    core_started_at: i64,
    run: RunState, // 单一事实源：模式/代理状态机/TUN/启停互斥/代次（runstate.rs）
    quitting: bool,
    proxy_lease: Option<ProxyLease>, // 本软件系统代理租约：只修改/释放租约记录的服务与协议
    last_totals: (u64, u64, i64), // up, down, t_ms
    speed: Value,
    last_proxy_speed: Option<Value>,
    traffic: Option<Value>,
    traffic_dirty: bool,
    traffic_saved_at: i64,
    poll_fail_logged: bool,
    last_callback_alert_at: i64,
    node_switch_at: i64,
    node_switching: bool,
    log_write_count: u64,
    app: Option<AppHandle>,
    net_cache: Option<(i64, Value)>,
    traffic_prev: HashMap<String, (u64, u64, i64)>,
    proxy_cache: Option<(i64, Value)>,
    proxy_busy: bool, // 正在切换系统代理端口/开关（看门狗此间不判定“外部关闭/被接管”，防半途误判）
    recovered_from: Vec<String>,
    last_unsupported_key: String,
    tun_learn_deadline: i64,
    last_error_log_key: String,
    last_error_log_at: i64,
    pending_focus: bool, // 第二实例请求聚焦时主窗口还没建好，先记下，setup 后补聚焦
    config_fingerprint: u64, // 上次 mihomo -t 校验通过的配置指纹，没变不重跑校验
    core_log_offset: u64, // root 内核日志直写 core.log，轮询尾随读新增行查 dial 超时（u64::MAX=未初始化）
    restart_fails: u32, // 自动拉起内核连续失败次数（指数退避，成功清零）
    restart_next_at: i64, // 下次允许自动拉起的时间戳 ms（0=立即）
}
pub type SharedState = Arc<Mutex<Shared>>;

// 系统代理租约（2026-12-25）：V2 自己的写入记录，不是系统级所有权标记。
// 记录实际写入的网络服务、host/port、代次号以及成功写入的协议；关闭/让出前仍以当前系统读回值为准，
// 只处理租约服务里仍指向本软件端口的协议，绝不误伤后来被 Clash Verge 改为 7897 的值。
#[derive(Clone, Debug, PartialEq)]
struct ProxyLease {
    service: String,
    host: String,
    port: u16,
    generation: u64,
    web: bool,
    secure: bool,
    socks: bool,
}
impl ProxyLease {
    fn has(&self, kind: &str) -> bool {
        match kind { "web" => self.web, "secure" => self.secure, "socks" => self.socks, _ => false }
    }
    fn from_state(service: String, host: String, port: u16, generation: u64, st: &Value) -> Self {
        let ours = |k: &str| st.get(k).map(|x| !x.is_null() && is_ours(x, port as u64)).unwrap_or(false);
        Self { service, host, port, generation, web: ours("web"), secure: ours("secure"), socks: ours("socks") }
    }
    fn any(&self) -> bool { self.web || self.secure || self.socks }
}

fn now_ms() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0)
}
fn home_dir() -> PathBuf {
    std::env::var_os("HOME").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("/"))
}
// V2 独立数据目录，不与 V1 共用
fn app_data_root() -> PathBuf {
    #[cfg(target_os = "macos")]
    { home_dir().join("Library/Application Support") }
    #[cfg(target_os = "windows")]
    { std::env::var_os("APPDATA").map(PathBuf::from).unwrap_or_else(|| home_dir().join("AppData/Roaming")) }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    { std::env::var_os("XDG_DATA_HOME").map(PathBuf::from).unwrap_or_else(|| home_dir().join(".local/share")) }
}
fn data_dir() -> PathBuf { app_data_root().join("VueClashMimoV2") }
fn state_file() -> PathBuf { data_dir().join("state.json") }
fn traffic_stats_file() -> PathBuf { data_dir().join("traffic-stats.json") }
fn traffic_log_file() -> PathBuf { data_dir().join("logs").join("traffic.log") }
fn core_log_file() -> PathBuf { data_dir().join("logs").join("core.log") }
fn error_log_file() -> PathBuf { data_dir().join("logs").join("error.log") }
fn config_file() -> PathBuf { data_dir().join("mihomo").join("config.yaml") }

const USERDATA_NAMES: [&str; 8] = ["proxy-app", "代理上网", "畅行", "ChangXing", "ClashData", "VueMiMo", "VueClashMimo", "VueClashMimoV2"];
const MIXED_PORT: u16 = 45617;
const CONTROL_PORT: u16 = 19091;
const DNS_PORT: u16 = 1054;
const IP_CHECK_START: u16 = 45618;
const IP_CHECK_END: u16 = 45637;
const HOT_PORT: u16 = 46619; // 界面热更新本地静态服务器（只绑 127.0.0.1）
const SINGLE_PORT: u16 = 46620; // 单实例锁+聚焦通道（只绑 127.0.0.1）；离线缓存无 tauri-plugin-single-instance，用 std 等价实现，不新增依赖
// V1 端口组（44617/19090/1053/44618-44637）与 V2 自己的控制/DNS/查IP端口都不许设成混合端口
const AVOID_PORTS: [u16; 40] = [7897,17897,44617,19090,1053,19091,1054,46619,46620,3306,6379,11211,2375,5432,27017,8080,8000,5050,22,80,443,53,25,110,143,993,995,587,465,1433,1521,9200,5601,5672,15672,9092,2181,8848,3000,5000];
const RESERVED: [&str; 7] = ["PROXY", "GLOBAL", "DIRECT", "REJECT", "全球智能", "香港智能", "AI专用"];
const SUPPORTED: [&str; 10] = ["vless", "vmess", "trojan", "ss", "hysteria2", "tuic", "wireguard", "anytls", "http", "socks5"];

fn validate_port(v: &Value) -> Result<u16, String> {
    let n = v.as_f64().unwrap_or(0.0);
    if n.fract() != 0.0 || n < 1024.0 || n > 65535.0 { return Err("端口要在 1024–65535 之间".into()); }
    let n = n as u16;
    if AVOID_PORTS.contains(&n) || [5173u16, 8888, 9000].contains(&n)
        || (44618..=44637).contains(&n) || (IP_CHECK_START..=IP_CHECK_END).contains(&n) {
        return Err(format!("{} 是常用端口或 V1/V2 正在用的端口，会冲突，换一个", n));
    }
    Ok(n)
}
fn normalize_type(t: &str) -> String {
    let x = t.to_lowercase();
    if x == "shadowsocks" { "ss".into() } else { x }
}
fn count_types(proxies: &[Value]) -> Value {
    let mut m = Map::new();
    for p in proxies {
        let ty = normalize_type(p.get("type").and_then(|v| v.as_str()).unwrap_or(""));
        let ty = if ty.is_empty() { "无type".to_string() } else { ty };
        let c = m.get(&ty).and_then(|v| v.as_u64()).unwrap_or(0);
        m.insert(ty, json!(c + 1));
    }
    Value::Object(m)
}
fn yaml_to_json(v: serde_yaml::Value) -> Value {
    match v {
        serde_yaml::Value::Null => Value::Null,
        serde_yaml::Value::Bool(b) => json!(b),
        serde_yaml::Value::Number(n) => {
            if let Some(i) = n.as_i64() { json!(i) }
            else if let Some(u) = n.as_u64() { json!(u) }
            else if let Some(f) = n.as_f64() { json!(f) }
            else { Value::Null }
        }
        serde_yaml::Value::String(s) => json!(s),
        serde_yaml::Value::Sequence(a) => Value::Array(a.into_iter().map(yaml_to_json).collect()),
        serde_yaml::Value::Mapping(m) => {
            let mut o = Map::new();
            for (k, val) in m {
                let key = match k { serde_yaml::Value::String(s) => s, other => format!("{:?}", other) };
                o.insert(key, yaml_to_json(val));
            }
            Value::Object(o)
        }
        serde_yaml::Value::Tagged(t) => yaml_to_json(t.value),
    }
}
fn parse_yaml(text: &str) -> Option<Value> {
    serde_yaml::from_str::<serde_yaml::Value>(text).ok().map(yaml_to_json)
}
fn to_yaml(v: &Value) -> String {
    serde_yaml::to_string(v).unwrap_or_default()
}
fn parse_subscription(sub: &Value) -> Option<Value> {
    sub.get("raw").and_then(|r| r.as_str()).and_then(parse_yaml)
}
fn subs(state: &Value) -> Vec<Value> {
    state.get("subscriptions").and_then(|v| v.as_array()).cloned().unwrap_or_default()
}
fn current_sub(state: &Value) -> Option<Value> {
    let list = subs(state);
    let id = state.get("currentSubId").and_then(|v| v.as_str()).unwrap_or("");
    list.iter().find(|s| s.get("id").and_then(|v| v.as_str()) == Some(id)).cloned().or_else(|| list.first().cloned())
}
fn sanitize_sub(s: &Value) -> Value {
    let mut o = s.as_object().cloned().unwrap_or_default();
    o.remove("raw"); o.remove("url");
    Value::Object(o)
}
fn is_us_node(name: &str) -> bool {
    let bare = strip_sub_prefix(name);
    ["美国","🇺🇸","洛杉矶","纽约","硅谷","西雅图","芝加哥","达拉斯","凤凰城","圣何塞","波特兰","丹佛","亚特兰大","迈阿密","United States","USA","Los Angeles","New York","Seattle","Chicago","Dallas","San Jose","Phoenix","Portland","Denver","Atlanta","Miami","Ashburn"]
        .iter().any(|k| bare.contains(k))
        || bare.split(|c: char| !c.is_ascii_alphanumeric()).any(|w| w == "US")
}
fn is_hk_node(name: &str) -> bool {
    name.contains("香港") || name.contains("Hong Kong") || name.contains("🇭🇰")
        || name.split(|c: char| !c.is_ascii_alphanumeric()).any(|w| w.eq_ignore_ascii_case("HK"))
}
fn strip_sub_prefix(name: &str) -> String {
    let n = name.trim();
    if n.starts_with('[') {
        if let Some(i) = n.find(']') { return n[i + 1..].trim().to_string(); }
    }
    n.to_string()
}

fn default_state() -> Value {
    json!({"port":MIXED_PORT,"ignoredAlerts":[],"mode":"rule","customRules":[],"disabledRules":[],"selectedGroup":null,
      "selectedNode":"全球智能","forcedProxyApps":[],"subscriptions":[],"currentSubId":null,"autostart":false,
      "tun":false,"allowLan":false,"logLevel":"warning","dnsOverride":"","ipv6":false})
}
// state.json 原子写（2026-12-23 扫描修复）：先写唯一临时文件并 fsync 再原子 rename，旧文件留一份
// state.json.bak；崩溃/断电不会留下半截 JSON 丢全部订阅与设置（恢复逻辑会优先用 .bak）。
static STATE_SAVE_SEQ: AtomicU64 = AtomicU64::new(0);
fn save_state(state: &Value) {
    let _ = std::fs::create_dir_all(data_dir());
    let text = serde_json::to_string_pretty(state).unwrap_or_default();
    let dst = state_file();
    let tmp = dst.with_file_name(format!("state.json.tmp-{}-{}", std::process::id(), STATE_SAVE_SEQ.fetch_add(1, Ordering::SeqCst)));
    let ok = (|| -> std::io::Result<()> {
        let mut f = std::fs::File::create(&tmp)?;
        f.write_all(text.as_bytes())?;
        f.sync_all()?;
        if dst.exists() {
            // 旧文件存在才留备份；备份失败不阻止本次写入（旧内容至少还在原文件直到 rename）
            let _ = std::fs::copy(&dst, dst.with_extension("json.bak"));
        }
        std::fs::rename(&tmp, &dst)
    })();
    if ok.is_err() { let _ = std::fs::remove_file(&tmp); }
}
fn migrate_state(state: &mut Value) {
    let o = match state.as_object_mut() { Some(o) => o, None => return };
    let port = o.get("port").and_then(|v| v.as_u64()).unwrap_or(0) as u16;
    if port == 0 || AVOID_PORTS.contains(&port) || (44618..=44637).contains(&port) || (IP_CHECK_START..=IP_CHECK_END).contains(&port) { o.insert("port".into(), json!(MIXED_PORT)); }
    for k in ["ignoredAlerts", "customRules", "disabledRules", "forcedProxyApps", "subscriptions"] {
        if !o.get(k).map(|v| v.is_array()).unwrap_or(false) { o.insert(k.into(), json!([])); }
    }
    if o.get("selectedNode").and_then(|v| v.as_str()).unwrap_or("").is_empty() { o.insert("selectedNode".into(), json!("全球智能")); }
    if !["debug","info","warning","error"].contains(&o.get("logLevel").and_then(|v| v.as_str()).unwrap_or("")) {
        o.insert("logLevel".into(), json!("warning"));
    }
    if o.get("ruleDefaultApplied").and_then(|v| v.as_bool()) != Some(true) {
        o.insert("mode".into(), json!("rule")); o.insert("ruleDefaultApplied".into(), json!(true));
    }
    if !["rule","global","direct"].contains(&o.get("mode").and_then(|v| v.as_str()).unwrap_or("")) {
        o.insert("mode".into(), json!("rule"));
    }
    // 旧版单订阅迁移
    if let Some(old) = o.get("subscription").cloned() {
        if old.get("raw").is_some() {
            let mut item = old.as_object().cloned().unwrap_or_default();
            item.entry("id".to_string()).or_insert_with(|| json!(format!("sub-{}", now_ms())));
            item.entry("name".to_string()).or_insert_with(|| json!("我的订阅"));
            let url = item.get("url").cloned();
            let list = o.get_mut("subscriptions").and_then(|v| v.as_array_mut()).unwrap();
            if !list.iter().any(|s| s.get("url") == url.as_ref()) {
                let id = item.get("id").cloned();
                list.push(Value::Object(item));
                if o.get("currentSubId").map(|v| v.is_null()).unwrap_or(true) { o.insert("currentSubId".into(), id.unwrap_or(Value::Null)); }
            }
        }
    }
    o.remove("subscription");
    // 补协议构成 + 订阅名去冲突
    let mut names: Vec<String> = Vec::new();
    if let Some(list) = o.get_mut("subscriptions").and_then(|v| v.as_array_mut()) {
        for s in list.iter_mut() {
            if s.get("types").is_none() {
                if let Some(doc) = parse_subscription(s) {
                    let proxies = doc.get("proxies").and_then(|v| v.as_array()).cloned().unwrap_or_default();
                    if let Some(so) = s.as_object_mut() { so.insert("types".into(), count_types(&proxies)); }
                }
            }
            let mut name = s.get("name").and_then(|v| v.as_str()).unwrap_or("订阅").to_string();
            if RESERVED.contains(&name.as_str()) { name.push_str("订阅"); }
            while names.contains(&name) { name.push('·'); }
            names.push(name.clone());
            if let Some(so) = s.as_object_mut() { so.insert("name".into(), json!(name)); }
        }
    }
    let cur_ok = {
        let cur = o.get("currentSubId").and_then(|v| v.as_str()).unwrap_or("").to_string();
        o.get("subscriptions").and_then(|v| v.as_array()).map(|l| l.iter().any(|s| s.get("id").and_then(|v| v.as_str()) == Some(cur.as_str()))).unwrap_or(false)
    };
    if !cur_ok {
        let first = o.get("subscriptions").and_then(|v| v.as_array()).and_then(|l| l.first()).and_then(|s| s.get("id")).cloned().unwrap_or(Value::Null);
        o.insert("currentSubId".into(), first);
    }
}
// 首次启动种子：V2 自己的 state.json 不存在时，只从 V1 复制订阅 URL（不复制 raw 节点/名称/用量/设置/日志），
// V2 用该 URL 自己下载生成自己的订阅数据；其他一切用 V2 默认值，绝不整份搬 V1 state。
// V2 state 一旦存在就只读自己的，之后两版互不合并、互不回写（V2 删订阅不会被 V1 复活）。
fn seed_subscriptions_from_v1() -> (Vec<Value>, Option<Value>, Vec<String>) {
    let root = app_data_root();
    let mut list: Vec<Value> = Vec::new();
    let mut current: Option<Value> = None;
    let mut from: Vec<String> = Vec::new();
    for name in USERDATA_NAMES {
        if name == "VueClashMimoV2" { continue; }
        // V1 数据目录已统一为 VueClashMimo/state.json（单层）；旧双层 <旧名>/proxy-app/state.json 兜底
        let st = [root.join(name).join("state.json"), root.join(name).join("proxy-app").join("state.json")]
            .iter().find_map(|f| std::fs::read_to_string(f).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()));
        let st = match st { Some(v) => v, None => continue };
        let mut added = 0usize;
        for sub in st.get("subscriptions").and_then(|v| v.as_array()).cloned().unwrap_or_default() {
            let url = sub.get("url").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
            if url.is_empty() || list.iter().any(|y| y.get("url").and_then(|v| v.as_str()) == Some(url.as_str())) { continue; }
            // 只复制 URL 本身：id/名称由 V2 新生成，raw/节点/用量/到期一律不带过来，V2 自己下载
            list.push(json!({"id": format!("sub-{}-{}", now_ms(), list.len()+1), "name": format!("订阅{}", list.len()+1), "url": url, "count": 0}));
            added += 1;
        }
        if list.is_empty() {
            if let Some(url) = st.get("subscription").and_then(|o| o.get("url")).and_then(|v| v.as_str()).map(|s| s.trim().to_string()).filter(|s| !s.is_empty()) {
                list.push(json!({"id": format!("sub-{}", now_ms()), "name": "订阅1", "url": url, "count": 0}));
                added += 1;
            }
        }
        if added > 0 {
            from.push(format!("{}({}条订阅)", name, added));
            if current.is_none() { current = list.first().and_then(|s| s.get("id")).cloned(); } // 不复制 V1 的 currentSubId
        }
    }
    (list, current, from)
}
fn read_state_file(p: &Path) -> Option<Value> {
    std::fs::read_to_string(p).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()).filter(|v| v.is_object())
}
fn load_state_recover() -> (Value, Vec<String>) {
    let mut recovered = Vec::new();
    let mut keep_disk = false;
    let mut state = default_state();
    let src = state_file();
    let bak = src.with_extension("json.bak");
    match std::fs::read_to_string(&src) {
        Ok(text) => match serde_json::from_str::<Value>(&text) {
            Ok(st) if st.is_object() => state = st,
            _ => {
                // 主文件半截/损坏：优先用上一次原子写留下的 state.json.bak 恢复，恢复不了才重置默认
                // （损坏文件先另存，绝不静默覆盖丢掉用户订阅与设置）
                let bad = src.with_extension(format!("json.corrupt-{}", std::process::id()));
                if let Some(st) = read_state_file(&bak) {
                    let _ = std::fs::copy(&src, &bad);
                    recovered.push(format!("state.json 损坏无法解析，已从备份 {} 恢复（损坏文件已另存 {}）", bak.display(), bad.display()));
                    state = st;
                } else {
                    let note = match std::fs::copy(&src, &bad) {
                        Ok(_) => format!("state.json 损坏无法解析且无可用备份，已备份到 {} 并重置为默认配置", bad.display()),
                        Err(_) => "state.json 损坏无法解析且无可用备份，且备份失败，已重置为默认配置".to_string(),
                    };
                    recovered.push(note);
                }
            }
        },
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            // 主文件缺失但 .bak 在（异常断电/rename 前）→ 从备份恢复，不当作首次启动去重置
            if let Some(st) = read_state_file(&bak) {
                recovered.push(format!("state.json 缺失，已从备份 {} 恢复", bak.display()));
                state = st;
            } else {
                let (list, current, from) = seed_subscriptions_from_v1();
                if !list.is_empty() {
                    if let Some(o) = state.as_object_mut() {
                        o.insert("subscriptions".into(), Value::Array(list));
                        if let Some(c) = current { o.insert("currentSubId".into(), c); }
                    }
                    recovered = from;
                }
            }
        }
        Err(e) => {
            // 权限/IO 读不了：有备份先用备份，尽量不重置
            if let Some(st) = read_state_file(&bak) {
                recovered.push(format!("state.json 读取失败（{}），已从备份 {} 恢复", e, bak.display()));
                state = st;
            } else {
                keep_disk = true; // 只读失败（非损坏）：别用默认值覆盖用户原文件
                recovered.push(format!("state.json 读取失败（{}），已用默认配置继续（原文件未覆盖）", e));
            }
        }
    }
    let mut merged = default_state();
    if let (Some(m), Some(s)) = (merged.as_object_mut(), state.as_object()) {
        for (k, v) in s { m.insert(k.clone(), v.clone()); }
    }
    migrate_state(&mut merged);
    if !keep_disk { save_state(&merged); }
    (merged, recovered)
}

// ---- 下载流量统计（与 V1 一致）：downloadTotal 差分记账，每小时/每日追加 traffic.log ----
fn local_now() -> chrono::DateTime<chrono::Local> { chrono::Local::now() }
fn date_key(d: &chrono::DateTime<chrono::Local>) -> String { d.format("%Y-%m-%d").to_string() }
fn hour_key(d: &chrono::DateTime<chrono::Local>) -> String { d.format("%Y-%m-%d %H").to_string() }
fn stamp(d: &chrono::DateTime<chrono::Local>) -> String { d.format("%Y-%m-%d %H:%M:%S").to_string() }
fn fmt_bytes(v: f64) -> String {
    let u = ["B", "KB", "MB", "GB", "TB"];
    let (mut i, mut n) = (0usize, v.max(0.0));
    while n >= 1024.0 && i < u.len() - 1 { n /= 1024.0; i += 1; }
    if i == 0 { format!("{} {}", n.round() as u64, u[i]) } else { format!("{:.2} {}", n, u[i]) }
}
fn load_traffic(sh: &mut Shared) {
    if sh.traffic.is_some() { return; }
    let mut t = std::fs::read_to_string(traffic_stats_file()).ok()
        .and_then(|s| serde_json::from_str::<Value>(&s).ok())
        .filter(|v| v.is_object())
        .unwrap_or_else(|| json!({"startedAt": local_now().to_rfc3339(), "hours":{}, "days":{}, "loggedHours":{}, "summarizedDays":{}, "lastDownTotal":null, "lastSampleAt":null}));
    if let Some(o) = t.as_object_mut() {
        for k in ["hours", "days", "loggedHours", "summarizedDays"] {
            if !o.get(k).map(|v| v.is_object()).unwrap_or(false) { o.insert(k.into(), json!({})); }
        }
        if o.get("startedAt").and_then(|v| v.as_str()).unwrap_or("").is_empty() {
            o.insert("startedAt".into(), json!(local_now().to_rfc3339()));
        }
    }
    sh.traffic = Some(t);
}
fn save_traffic(sh: &mut Shared, force: bool) {
    if sh.traffic.is_none() || (!sh.traffic_dirty && !force) { return; }
    let _ = std::fs::create_dir_all(data_dir());
    if let Some(t) = &sh.traffic {
        let tmp = traffic_stats_file().with_extension("json.tmp");
        if std::fs::write(&tmp, serde_json::to_string_pretty(t).unwrap_or_default()).is_ok() {
            let _ = std::fs::rename(&tmp, traffic_stats_file());
        }
    }
    sh.traffic_dirty = false;
    sh.traffic_saved_at = now_ms();
}
fn append_traffic_log(line: &str) {
    let f = traffic_log_file();
    if let Some(d) = f.parent() { let _ = std::fs::create_dir_all(d); }
    if let Ok(mut fh) = std::fs::OpenOptions::new().create(true).append(true).open(&f) {
        let _ = writeln!(fh, "{}", line);
    }
}
fn finalize_traffic(sh: &mut Shared) {
    load_traffic(sh);
    let now = local_now();
    let cur_hour = hour_key(&now);
    let today = date_key(&now);
    let mut events: Vec<(String, String)> = Vec::new();
    let started_str = sh.traffic.as_ref().and_then(|t| t.get("startedAt")).and_then(|v| v.as_str()).unwrap_or("").to_string();
    let started = chrono::DateTime::parse_from_rfc3339(&started_str).map(|d| d.with_timezone(&chrono::Local)).unwrap_or(now);
    if let Some(t) = sh.traffic.as_mut().and_then(|v| v.as_object_mut()) {
        let hours: Vec<String> = t.get("hours").and_then(|v| v.as_object()).map(|o| o.keys().cloned().collect()).unwrap_or_default();
        let mut sorted = hours; sorted.sort();
        for k in sorted {
            if k >= cur_hour { continue; }
            if t.get("loggedHours").and_then(|v| v.get(&k)).and_then(|v| v.as_bool()) == Some(true) { continue; }
            let bytes = t.get("hours").and_then(|v| v.get(&k)).and_then(|v| v.as_f64()).unwrap_or(0.0).max(0.0);
            let partial = if hour_key(&started) == k && started.format("%M%S").to_string() != "0000" {
                format!("（收集始于 {}，部分时段）", started.format("%H:%M:%S"))
            } else { String::new() };
            events.push((format!("{}:59", k), format!("{} [流量统计] {}:00–{}:59 下载流量 {}（{} B）{}", stamp(&now), k, k, fmt_bytes(bytes), bytes.round() as u64, partial)));
            if let Some(lh) = t.get_mut("loggedHours").and_then(|v| v.as_object_mut()) { lh.insert(k, json!(true)); }
            sh.traffic_dirty = true;
        }
        let days: Vec<String> = t.get("days").and_then(|v| v.as_object()).map(|o| o.keys().cloned().collect()).unwrap_or_default();
        let mut sorted = days; sorted.sort();
        for d in sorted {
            if d >= today { continue; }
            if t.get("summarizedDays").and_then(|v| v.get(&d)).and_then(|v| v.as_bool()) == Some(true) { continue; }
            let bytes = t.get("days").and_then(|v| v.get(&d)).and_then(|v| v.as_f64()).unwrap_or(0.0).max(0.0);
            let partial = if date_key(&started) == d && started.format("%H%M%S").to_string() != "000000" {
                format!("（收集始于 {}，非全天）", stamp(&started))
            } else { String::new() };
            events.push((format!("{} 23:59:59", d), format!("{} [流量统计] {} 全天下载流量 {}（{} B，00:00–23:59）{}", stamp(&now), d, fmt_bytes(bytes), bytes.round() as u64, partial)));
            if let Some(sd) = t.get_mut("summarizedDays").and_then(|v| v.as_object_mut()) { sd.insert(d, json!(true)); }
            sh.traffic_dirty = true;
        }
    }
    events.sort();
    for (_, line) in &events { append_traffic_log(line); }
    if !events.is_empty() {
        // 账本封顶：小时 62 天、每日 400 天
        let hour_cut = hour_key(&(now - chrono::Duration::days(62)));
        let day_cut = date_key(&(now - chrono::Duration::days(400)));
        if let Some(t) = sh.traffic.as_mut().and_then(|v| v.as_object_mut()) {
            for (map, cut) in [("hours", &hour_cut), ("loggedHours", &hour_cut), ("days", &day_cut), ("summarizedDays", &day_cut)] {
                if let Some(o) = t.get_mut(map).and_then(|v| v.as_object_mut()) {
                    o.retain(|k, _| k >= cut);
                }
            }
        }
        save_traffic(sh, true);
    }
}
fn record_traffic_sample(sh: &mut Shared, down_total: u64) {
    load_traffic(sh);
    let now = local_now();
    let (prev_total, prev_at) = {
        let t = sh.traffic.as_ref().unwrap();
        (t.get("lastDownTotal").and_then(|v| v.as_u64()),
         t.get("lastSampleAt").and_then(|v| v.as_str()).and_then(|s| chrono::DateTime::parse_from_rfc3339(s).ok()).map(|d| d.with_timezone(&chrono::Local)))
    };
    let delta = match prev_total {
        Some(p) if down_total >= p => down_total - p,
        Some(_) => down_total, // 内核重启累计归零
        None => 0,
    };
    let mut at = prev_at.filter(|p| *p <= now).unwrap_or(now);
    {
        let t = sh.traffic.as_ref().unwrap();
        let logged = t.get("loggedHours").and_then(|v| v.get(hour_key(&at))).and_then(|v| v.as_bool()) == Some(true)
            || t.get("summarizedDays").and_then(|v| v.get(date_key(&at))).and_then(|v| v.as_bool()) == Some(true);
        if logged { at = now; }
    }
    let (hk, dk) = (hour_key(&at), date_key(&at));
    if let Some(t) = sh.traffic.as_mut().and_then(|v| v.as_object_mut()) {
        for (map, key) in [("hours", &hk), ("days", &dk)] {
            if let Some(o) = t.get_mut(map).and_then(|v| v.as_object_mut()) {
                let cur = o.get(key).and_then(|v| v.as_u64()).unwrap_or(0);
                o.insert(key.clone(), json!(cur + delta));
            }
        }
        t.insert("lastDownTotal".into(), json!(down_total));
        t.insert("lastSampleAt".into(), json!(now.to_rfc3339()));
    }
    sh.traffic_dirty = true;
    finalize_traffic(sh);
    if now_ms() - sh.traffic_saved_at > 60000 { save_traffic(sh, false); }
}
fn traffic_snapshot(sh: &mut Shared) -> Value {
    load_traffic(sh);
    let now = local_now();
    let today = date_key(&now);
    let yesterday = date_key(&(now - chrono::Duration::days(1)));
    let t = sh.traffic.as_ref().unwrap();
    let get = |map: &str, key: &str| t.get(map).and_then(|v| v.get(key)).and_then(|v| v.as_u64()).unwrap_or(0);
    json!({"today": today, "todayDown": get("days", &today), "yesterday": yesterday,
      "yesterdayDown": get("days", &yesterday), "hourDown": get("hours", &hour_key(&now)),
      "startedAt": t.get("startedAt").cloned().unwrap_or(Value::Null),
      "logFile": traffic_log_file().to_string_lossy(),
      "logSize": std::fs::metadata(traffic_log_file()).map(|m| m.len()).unwrap_or(0)})
}

// ---- 日志：内存封顶 500、落盘 core.log、5MB 轮转 ----
fn log_level_of(line: &str) -> String {
    let lower = line.to_lowercase();
    for lv in ["debug", "info", "error", "warning", "warn"] {
        if lower.contains(&format!("level={}", lv)) || lower.contains(&format!("[{}]", lv)) {
            return if lv == "warn" { "warning".into() } else { lv.into() };
        }
    }
    "info".into()
}
// 错误单独追加写入 logs/error.log（只追加、永不覆盖/清空），用户直接看这个文件排查。
// 同一条错误 60 秒内只写一次：轮询类失败每 3 秒重试，不刷爆文件也不闪界面。
fn append_error_log(shared: &SharedState, line: &str) {
    {
        let mut sh = shared.lock().unwrap();
        let now = now_ms();
        if sh.last_error_log_key == line && now - sh.last_error_log_at < 60_000 { return; }
        sh.last_error_log_key = line.to_string();
        sh.last_error_log_at = now;
    }
    let f = error_log_file();
    if let Some(d) = f.parent() { let _ = std::fs::create_dir_all(d); }
    if let Ok(mut fh) = std::fs::OpenOptions::new().create(true).append(true).open(&f) {
        let _ = writeln!(fh, "{} [error] {}", chrono::Utc::now().to_rfc3339(), line);
    }
}
fn push_log(shared: &SharedState, line: &str) {
    let level = log_level_of(line);
    if level == "error" { append_error_log(shared, line); }
    let entry = json!({"t": local_now().format("%H:%M:%S").to_string(), "line": line, "level": level});
    let (app, quitting) = {
        let mut sh = shared.lock().unwrap();
        sh.logs.push(entry.clone());
        if sh.logs.len() > 500 { sh.logs.remove(0); }
        sh.log_write_count += 1;
        let rotate = sh.log_write_count % 500 == 0;
        if rotate {
            let f = core_log_file();
            if std::fs::metadata(&f).map(|m| m.len()).unwrap_or(0) > 5 * 1024 * 1024 {
                let _ = std::fs::rename(&f, f.with_extension("log.1"));
            }
        }
        (sh.app.clone(), sh.quitting)
    };
    let f = core_log_file();
    if let Some(d) = f.parent() { let _ = std::fs::create_dir_all(d); }
    if let Ok(mut fh) = std::fs::OpenOptions::new().create(true).append(true).open(&f) {
        let _ = writeln!(fh, "{} {}", chrono::Utc::now().to_rfc3339(), line);
    }
    if quitting { return; }
    if let Some(app) = app { let _ = app.emit("log", entry.clone()); }
    maybe_alert_callback(shared, line, &level);
    maybe_switch_on_timeout(shared, line, &level);
}
fn maybe_alert_callback(shared: &SharedState, line: &str, level: &str) {
    if !["error", "warning"].contains(&level) { return; }
    let dest = match line.split("-->").nth(1) { Some(d) => d.trim(), None => return };
    let dest = dest.split_whitespace().next().unwrap_or("");
    let (host, port) = match dest.rsplit_once(':') { Some((h, p)) => (h.trim_matches(|c| c == '[' || c == ']').to_lowercase(), p.parse::<u16>().unwrap_or(0)), None => return };
    if !["localhost", "127.0.0.1", "::1"].contains(&host.as_str()) { return; }
    let lower = line.to_lowercase();
    if !["fail", "error", "refused", "timeout", "deadline", "reset", "unreachable", "拒绝", "失败", "超时"].iter().any(|k| lower.contains(k)) { return; }
    let (app, skip) = {
        let mut sh = shared.lock().unwrap();
        let state_port = sh.state.get("port").and_then(|v| v.as_u64()).unwrap_or(MIXED_PORT as u64) as u16;
        if [state_port, CONTROL_PORT, DNS_PORT].contains(&port) { return; }
        if now_ms() - sh.last_callback_alert_at < 5 * 60 * 1000 { return; }
        sh.last_callback_alert_at = now_ms();
        (sh.app.clone(), sh.quitting)
    };
    if skip { return; }
    if let Some(app) = app {
        let _ = app.emit("callback-alert", json!(format!("桌面 App 登录回调可能失败\n\n{}\n\n回调已直连不走代理；若仍失败，多半是桌面 App 没在监听回调端口，重新打开该 App 再登录一次。", line)));
    }
}

const INTERNAL_DOMAINS: [&str; 8] = ["ip-api.com","ipinfo.io","api.ipify.org","speed.cloudflare.com","cachefly.cachefly.net","speedtest.tele2.net","proof.ovh.net","speed.hetzner.de"];
const SERVICE_DOMAINS: [&str; 42] = ["linkedin.com","licdn.com","github.com","githubusercontent.com","githubassets.com","github.io","bbc.com","bbc.co.uk","bbci.co.uk","youtube.com","youtu.be","googlevideo.com","ytimg.com","ggpht.com","youtube-nocookie.com","twitter.com","x.com","twimg.com","t.co","facebook.com","fbcdn.net","fb.com","messenger.com","whatsapp.com","whatsapp.net","wa.me","instagram.com","cdninstagram.com","abema.tv","abema.io","anthropic.com","claude.ai","openai.com","chatgpt.com","oaistatic.com","oaiusercontent.com","bing.com","google.com","googleapis.com","gstatic.com","googleusercontent.com","gmail.com"];
const DOMESTIC_DOMAINS: [&str; 37] = ["baidu.com","bdstatic.com","bcebos.com","baidupcs.com","qq.com","tencent.com","gtimg.cn","qpic.cn","weixin.qq.com","aliyun.com","alicdn.com","taobao.com","tmall.com","alibaba.com","antgroup.com","163.com","126.com","netease.com","bilibili.com","bilivideo.com","hdslb.com","weibo.com","sina.com.cn","zhihu.com","jd.com","360buyimg.com","douyin.com","byteimg.com","xiaohongshu.com","xhscdn.com","kuaishou.com","meituan.com","dianping.com","amap.com","autohome.com.cn","csdn.net","cn"];
fn is_domestic_host(host: &str) -> bool {
    host.ends_with(".cn") || DOMESTIC_DOMAINS.iter().any(|d| host == *d || host.ends_with(&format!(".{}", d)))
}
// 只按括号深度为 0 的逗号拆分：逻辑规则 AND/OR/NOT,((DOMAIN,a),(NETWORK,UDP)),策略 的内部逗号不拆
fn split_top_level(s: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut depth = 0i32;
    for ch in s.chars() {
        match ch {
            '(' => { depth += 1; cur.push(ch); }
            ')' => { depth -= 1; cur.push(ch); }
            ',' if depth == 0 => { out.push(cur.trim().to_string()); cur.clear(); }
            _ => cur.push(ch),
        }
    }
    out.push(cur.trim().to_string());
    out
}
fn subscription_rules(state: &Value) -> Vec<String> {
    let mut out = Vec::new();
    for s in subs(state) {
        let doc = match parse_subscription(&s) { Some(d) => d, None => continue };
        for r in doc.get("rules").and_then(|v| v.as_array()).cloned().unwrap_or_default() {
            let r = match r.as_str() { Some(x) => x, None => continue };
            let mut parts = split_top_level(r);
            // 至少 类型,内容,策略 三段：缺策略段的脏规则（如 DOMAIN,example.com）若硬补 PROXY 会变
            // DOMAIN,PROXY，mihomo -t 校验整份配置失败，所有订阅都起不来，直接跳过
            if parts.len() < 3 { continue; }
            if parts[0].eq_ignore_ascii_case("MATCH") { continue; }
            let mut idx = parts.len() - 1;
            if parts[idx].eq_ignore_ascii_case("no-resolve") {
                if idx == 0 { continue; }
                idx -= 1;
            }
            if idx < 2 { continue; } // 策略必须在第 3 段及以后
            let target = parts[idx].to_uppercase();
            if !["DIRECT", "REJECT", "REJECT-DROP", "PASS"].contains(&target.as_str()) { parts[idx] = "PROXY".into(); }
            out.push(parts.join(","));
        }
    }
    out
}
fn build_rule_entries(state: &Value) -> Vec<(String, String)> {
    let mut e: Vec<(String, String)> = Vec::new();
    let add = |rule: String, source: &str, e: &mut Vec<(String, String)>| e.push((rule, source.to_string()));
    add("DOMAIN,localhost,DIRECT".into(), "内置", &mut e);
    add("IP-CIDR,127.0.0.0/8,DIRECT,no-resolve".into(), "内置", &mut e);
    for x in state.get("forcedProxyApps").and_then(|v| v.as_array()).cloned().unwrap_or_default() {
        if let Some(p) = x.get("process").and_then(|v| v.as_str()) {
            if !p.contains(',') { add(format!("PROCESS-NAME,{},PROXY", p), "TUN监听", &mut e); }
        }
    }
    for d in DOMESTIC_DOMAINS { add(format!("DOMAIN-SUFFIX,{},DIRECT", d), "国内直连", &mut e); }
    for d in INTERNAL_DOMAINS { add(format!("DOMAIN-SUFFIX,{},PROXY", d), "内置", &mut e); }
    for d in SERVICE_DOMAINS { add(format!("DOMAIN-SUFFIX,{},PROXY", d), "强制代理", &mut e); }
    for d in state.get("customRules").and_then(|v| v.as_array()).cloned().unwrap_or_default() {
        if let Some(d) = d.as_str() {
            add(if d.contains(',') { d.to_string() } else { format!("DOMAIN-SUFFIX,{},PROXY", d) }, "手动添加", &mut e);
        }
    }
    for r in subscription_rules(state) { add(r, "订阅自带", &mut e); }
    add("MATCH,PROXY".into(), "兜底", &mut e);
    let disabled: HashSet<String> = state.get("disabledRules").and_then(|v| v.as_array()).cloned().unwrap_or_default()
        .iter().filter_map(|v| v.as_str().map(|s| s.to_string())).collect();
    e.retain(|x| !disabled.contains(&x.0));
    e
}
fn build_rules(state: &Value) -> Vec<String> { build_rule_entries(state).into_iter().map(|x| x.0).collect() }

fn infra_config(state: &Value) -> Value {
    let dns_override = state.get("dnsOverride").and_then(|v| v.as_str()).unwrap_or("");
    let mut nameservers: Vec<Value> = Vec::new();
    if !dns_override.is_empty() { nameservers.push(json!(dns_override)); }
    for d in ["https://223.5.5.5/dns-query", "https://223.6.6.6/dns-query", "https://1.12.12.12/dns-query", "https://120.53.53.53/dns-query"] {
        nameservers.push(json!(d));
    }
    json!({
      "mixed-port": state.get("port").cloned().unwrap_or(json!(MIXED_PORT)),
      "allow-lan": state.get("allowLan").and_then(|v| v.as_bool()).unwrap_or(false),
      "mode": state.get("mode").cloned().unwrap_or(json!("rule")),
      "log-level": state.get("logLevel").cloned().unwrap_or(json!("warning")),
      "ipv6": state.get("ipv6").and_then(|v| v.as_bool()).unwrap_or(false),
      "external-controller": format!("127.0.0.1:{}", CONTROL_PORT), "unified-delay": true,
      "tun": {"enable": state.get("tun").and_then(|v| v.as_bool()).unwrap_or(false), "stack":"mixed","device":"utun","mtu":1500,
        "auto-route":true,"auto-detect-interface":true,"dns-hijack":["any:53"],"strict-route":false,
        "endpoint-independent-nat":true,"udp-timeout":300,"route-exclude-address":["127.0.0.0/8"]},
      "sniffer": {"enable":true,"parse-pure-ip":true,"force-dns-mapping":true,"override-destination":false,
        "sniff":{"QUIC":{"ports":[443,8443]},"TLS":{"ports":[443,8443]},"HTTP":{"ports":[80,"8080-8880"],"override-destination":true}}},
      "dns": {"enable":true,"ipv6":state.get("ipv6").and_then(|v| v.as_bool()).unwrap_or(false),"listen":format!("127.0.0.1:{}", DNS_PORT),
        "enhanced-mode":"fake-ip","fake-ip-range":"198.19.0.1/16","fake-ip-filter-mode":"blacklist","prefer-h3":false,
        "respect-rules":false,"use-hosts":false,"use-system-hosts":false,
        "default-nameserver":["223.5.5.5","223.6.6.6","1.12.12.12","120.53.53.53"],
        "proxy-server-nameserver":["https://223.5.5.5/dns-query","https://223.6.6.6/dns-query","https://1.12.12.12/dns-query","https://120.53.53.53/dns-query"],
        "nameserver": nameservers, "nameserver-policy":{}, "fallback":[], "direct-nameserver":[],
        "direct-nameserver-follow-policy":false,
        "fallback-filter":{"geoip":true,"geoip-code":"CN","ipcidr":["240.0.0.0/4","0.0.0.0/32"],"domain":["+.google.com","+.facebook.com","+.youtube.com"]},
        "fake-ip-filter":["*.lan","*.local","*.arpa","time.*.com","ntp.*.com","+.market.xiaomi.com","localhost.ptlogin2.qq.com","*.msftncsi.com","www.msftconnecttest.com"]},
      "geodata-mode":true,"geo-auto-update":true,"geo-update-interval":24
    })
}
fn build_config(shared: &SharedState) -> Result<Value, String> {
    let state = { let sh = shared.lock().unwrap(); sh.state.clone() };
    let mut proxies: Vec<Value> = Vec::new();
    let mut groups: Vec<Value> = Vec::new();
    let mut all_names: Vec<String> = Vec::new();
    let mut unsupported: Vec<String> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    for s in subs(&state) {
        let sub_name = s.get("name").and_then(|v| v.as_str()).unwrap_or("订阅").to_string();
        let doc = match parse_subscription(&s) {
            Some(d) => d,
            None => {
                if s.get("raw").and_then(|v| v.as_str()).unwrap_or("").trim().is_empty() && s.get("url").and_then(|v| v.as_str()).map(|u| !u.trim().is_empty()).unwrap_or(false) {
                    push_log(shared, &format!("level=warning 订阅「{}」尚未下载完成（只有 URL 没有节点数据），下载完成后自动热重载生效", sub_name));
                } else {
                    push_log(shared, &format!("level=warning 订阅「{}」YAML 解析失败，已跳过这一条，其余订阅照常", sub_name));
                }
                continue;
            }
        };
        let mut names: Vec<String> = Vec::new();
        for p in doc.get("proxies").and_then(|v| v.as_array()).cloned().unwrap_or_default() {
            let pname = match p.get("name").and_then(|v| v.as_str()) { Some(n) if !n.is_empty() => n.to_string(), _ => continue };
            let ty = normalize_type(p.get("type").and_then(|v| v.as_str()).unwrap_or(""));
            if !SUPPORTED.contains(&ty.as_str()) {
                unsupported.push(format!("{}({})", pname, p.get("type").and_then(|v| v.as_str()).unwrap_or("无type")));
                continue;
            }
            let mut name = format!("[{}] {}", sub_name, pname);
            if seen.contains(&name) {
                let mut i = 2;
                while seen.contains(&format!("{} #{}", name, i)) { i += 1; }
                name = format!("{} #{}", name, i);
            }
            seen.insert(name.clone());
            let mut node = p.as_object().cloned().unwrap_or_default();
            node.insert("name".into(), json!(name));
            node.insert("type".into(), json!(ty));
            if !node.contains_key("udp") && !["http", "https"].contains(&ty.as_str()) { node.insert("udp".into(), json!(true)); }
            if ["vless", "vmess"].contains(&ty.as_str()) && !node.contains_key("xudp") { node.insert("xudp".into(), json!(true)); }
            proxies.push(Value::Object(node));
            names.push(name.clone());
            all_names.push(name);
        }
        if !names.is_empty() {
            groups.push(json!({"name": sub_name, "type":"select", "proxies": names, "disable-udp": false}));
        }
    }
    if !unsupported.is_empty() {
        let key = unsupported.join(",");
        let mut sh = shared.lock().unwrap();
        if sh.last_unsupported_key != key {
            sh.last_unsupported_key = key;
            drop(sh);
            push_log(shared, &format!("level=warning 跳过内核不支持的节点 {} 个：{}", unsupported.len(), unsupported.join("、")));
        }
    }
    if proxies.is_empty() {
        // 内核与订阅独立（对标 CV：打开软件就起内核）：无订阅/无节点也生成
        // 只有 DIRECT 的空配置常驻，导入订阅后热重载换真节点，不杀内核。
        if !unsupported.is_empty() {
            push_log(shared, &format!("level=warning 订阅节点协议内核都不支持：{}，内核以直连空配置常驻", unsupported.join("、")));
        }
        all_names.push("DIRECT".into());
    }
    let us: Vec<String> = all_names.iter().filter(|n| is_us_node(n)).cloned().collect();
    let hk: Vec<String> = all_names.iter().filter(|n| is_hk_node(n)).cloned().collect();
    let mut smart_pool: Vec<String> = Vec::new();
    for n in us.iter().chain(hk.iter()) { if !smart_pool.contains(n) { smart_pool.push(n.clone()); } }
    // 粘性切换：全球智能是 select（不自动换），延迟由 AI专用/香港智能 url-test 每 300 秒测
    let mut smart_groups = vec![
        json!({"name":"全球智能","type":"select","proxies": if smart_pool.is_empty() { all_names.clone() } else { smart_pool },"disable-udp":false}),
        json!({"name":"香港智能","type":"url-test","proxies": if hk.is_empty() { all_names.clone() } else { hk },
          "url":"https://www.gstatic.com/generate_204","interval":300,"tolerance":50,"lazy":false,"disable-udp":false}),
        json!({"name":"AI专用","type":"url-test","proxies": if us.is_empty() { all_names.clone() } else { us },
          "url":"https://www.gstatic.com/generate_204","interval":300,"tolerance":50,"lazy":false,"disable-udp":false}),
    ];
    for g in groups.iter_mut() {
        if let Some(arr) = g.get_mut("proxies").and_then(|v| v.as_array_mut()) {
            let mut head: Vec<Value> = ["全球智能", "香港智能", "AI专用"].iter().map(|x| json!(x)).collect();
            head.append(arr);
            *arr = head;
        }
    }
    smart_groups.append(&mut groups);
    let group_names: Vec<String> = smart_groups.iter().filter_map(|g| g.get("name").and_then(|v| v.as_str()).map(|s| s.to_string())).collect();
    let mut all_groups = vec![
        json!({"name":"GLOBAL","type":"select","proxies": std::iter::once("PROXY".to_string()).chain(group_names.iter().cloned()).chain(std::iter::once("DIRECT".to_string())).collect::<Vec<_>>(),"disable-udp":false}),
        json!({"name":"PROXY","type":"select","proxies": group_names,"disable-udp":false}),
    ];
    all_groups.append(&mut smart_groups);
    let mut cfg = infra_config(&state);
    if let Some(o) = cfg.as_object_mut() {
        o.insert("proxies".into(), Value::Array(proxies));
        o.insert("proxy-groups".into(), Value::Array(all_groups));
        o.insert("rules".into(), json!(build_rules(&state)));
        if let Some(m) = state.get("globalMerge").and_then(|v| v.as_str()).and_then(parse_yaml) {
            if let Some(mo) = m.as_object() { for (k, v) in mo { o.insert(k.clone(), v.clone()); } }
        }
        if let Some(ov) = state.get("kernelConfigOverride").and_then(|v| v.as_object()) {
            for (k, v) in ov { o.insert(k.clone(), v.clone()); }
        }
        // 不再生成内部查 IP 专用监听（IP 查询/接管验证都走系统代理同一 mixed 端口），
        // 只保留用户内核配置里自定义的 listeners，减少额外端口占用/冲突面
        let listeners: Vec<Value> = o.get("listeners").and_then(|v| v.as_array()).cloned().unwrap_or_default()
            .into_iter().filter(|l| l.get("name").and_then(|v| v.as_str()) != Some("ip-check")).collect();
        if listeners.is_empty() { o.remove("listeners"); } else { o.insert("listeners".into(), Value::Array(listeners)); }
    }
    Ok(cfg)
}
// 开发期工程 core/ 目录。CARGO_MANIFEST_DIR 是编译机上的源码路径（用户机上
// = ~/Desktop/VueClashMimoV2/src-tauri），release 包里绝不能碰：桌面是 macOS
// TCC 保护目录，每次启动 exists() 探它就弹「访问桌面文件夹」，adhoc 签名每次
// 打包身份都变、永远记不住授权。只许 debug 构建（tauri dev）用，release 只用
// 包内 resource_dir 的内核/geo。
#[cfg(debug_assertions)]
fn dev_core_dir() -> Option<PathBuf> {
    Some(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..").join("core"))
}
#[cfg(not(debug_assertions))]
fn dev_core_dir() -> Option<PathBuf> { None }
fn core_bin(app: &Option<AppHandle>) -> PathBuf {
    let name = if cfg!(target_os = "macos") { "mihomo-darwin-arm64" } else if cfg!(target_os = "windows") { "mihomo-windows-amd64.exe" } else { "mihomo-linux-amd64" };
    if let Some(dev) = dev_core_dir() {
        let p = dev.join(name);
        if p.exists() { return p; }
    }
    if let Some(app) = app {
        if let Ok(res) = app.path().resource_dir() {
            let p = res.join("core").join(name);
            if p.exists() { return p; }
        }
    }
    // 兜底也绝不回桌面源码路径：指向数据目录不存在的内核，错误如实暴露
    data_dir().join("mihomo").join(name)
}
fn write_config(shared: &SharedState) -> Result<PathBuf, String> {
    let _tx = crate::config_tx::lock_tx();
    write_config_unlocked(shared)
}
// 进入配置事务必须已持有 config_tx::lock_tx()：生成→校验→备份/替换→热重载/回滚作为一个整体串行，
// 并发线程不再互相覆盖 config.yaml.bak 或中途插入。
fn write_config_unlocked(shared: &SharedState) -> Result<PathBuf, String> {
    let app = { let sh = shared.lock().unwrap(); sh.app.clone() };
    let dir = data_dir().join("mihomo");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    // Geo 数据库随包带
    for f in ["geoip.dat", "geosite.dat"] {
        let dest = dir.join(f);
        if dest.exists() { continue; }
        let mut candidates: Vec<PathBuf> = dev_core_dir().map(|d| d.join("geo").join(f)).into_iter().collect();
        if let Some(app) = &app {
            if let Ok(res) = app.path().resource_dir() { candidates.push(res.join("core").join("geo").join(f)); }
        }
        for src in candidates { if src.exists() { let _ = std::fs::copy(&src, &dest); break; } }
    }
    // 配置事务（抄 Clash Verge executor）：生成→写临时文件→mihomo -t 校验→
    // 原子落盘（旧配置备份 .bak）。校验不过旧配置原样不动，内核继续跑旧的，永不写坏。
    // 二进制不存在时绝不跳过校验提交配置（2026-12-23 扫描修复）：直接报错，旧 config.yaml 原样保留
    let bin = core_bin(&app);
    if !bin.exists() { return Err(format!("找不到 mihomo 内核文件（配置未提交）：{}", bin.display())); }
    let cfg = build_config(shared)?;
    let text = to_yaml(&cfg);
    let fp = crate::config_tx::fingerprint(&text);
    let tmp = crate::config_tx::tmp_path(&dir);
    std::fs::write(&tmp, &text).map_err(|e| e.to_string())?;
    let cached = shared.lock().unwrap().config_fingerprint;
    if fp != cached {
        let out = Command::new(&bin).args(crate::config_tx::validate_args(&dir, &tmp)).output();
        match out {
            Ok(o) if o.status.success() => {}
            Ok(o) => {
                let _ = std::fs::remove_file(&tmp);
                let detail = crate::config_tx::tail_lines(&String::from_utf8_lossy(&o.stderr), 3);
                let detail = if detail.is_empty() { crate::config_tx::tail_lines(&String::from_utf8_lossy(&o.stdout), 3) } else { detail };
                return Err(format!("配置校验没通过（mihomo -t），旧配置未动、内核继续跑旧配置：{}", detail));
            }
            Err(e) => { let _ = std::fs::remove_file(&tmp); return Err(format!("配置校验跑不起来，旧配置未动：{}", e)); }
        }
    }
    if let Err(e) = crate::config_tx::commit_atomic(&dir, &tmp) {
        let _ = std::fs::remove_file(&tmp);
        return Err(e);
    }
    // 只有真正提交成功后才更新指纹（提交失败时缓存指纹必须仍与磁盘一致）
    shared.lock().unwrap().config_fingerprint = fp;
    Ok(dir)
}
/// 配置事务提交：校验落盘后热重载；热重载失败回滚 .bak 并重载旧配置，网络不断。
fn reload_config_tx(shared: &SharedState) -> Result<(), String> {
    let _tx = crate::config_tx::lock_tx();
    write_config_unlocked(shared)?;
    match core_api("PUT", "/configs?force=true", Some(&json!({"path": config_file().to_string_lossy()}))) {
        Ok(_) => { apply_selection(shared); Ok(()) },
        Err(e) => {
            let dir = data_dir().join("mihomo");
            if crate::config_tx::rollback(&dir) {
                shared.lock().unwrap().config_fingerprint = 0;
                let _ = core_api("PUT", "/configs?force=true", Some(&json!({"path": config_file().to_string_lossy()})));
                apply_selection(shared);
                push_log(shared, &format!("level=error 配置热重载失败，已回滚旧配置并重载：{}", e));
            }
            Err(format!("配置热重载失败，已回滚旧配置：{}", e))
        }
    }
}
fn static_proxies(state: &Value) -> Value {
    let mut proxies = Map::new();
    proxies.insert("DIRECT".into(), json!({"name":"DIRECT","type":"Direct","history":[]}));
    proxies.insert("REJECT".into(), json!({"name":"REJECT","type":"Reject","history":[]}));
    let mut sub_names: Vec<String> = Vec::new();
    let mut all_names: Vec<String> = Vec::new();
    let selected_group = state.get("selectedGroup").and_then(|v| v.as_str()).unwrap_or("");
    let selected_node = state.get("selectedNode").and_then(|v| v.as_str()).unwrap_or("");
    for sub in subs(state) {
        let sub_name = sub.get("name").and_then(|v| v.as_str()).unwrap_or("订阅").to_string();
        let doc = match parse_subscription(&sub) { Some(d) => d, None => continue };
        let mut names: Vec<String> = Vec::new();
        for node in doc.get("proxies").and_then(|v| v.as_array()).cloned().unwrap_or_default() {
            let pname = match node.get("name").and_then(|v| v.as_str()) { Some(n) if !n.is_empty() => n, _ => continue };
            let ty = normalize_type(node.get("type").and_then(|v| v.as_str()).unwrap_or(""));
            if !SUPPORTED.contains(&ty.as_str()) { continue; }
            let name = format!("[{}] {}", sub_name, pname);
            proxies.insert(name.clone(), json!({"name": name, "type": ty, "history": []}));
            names.push(name.clone()); all_names.push(name);
        }
        if !names.is_empty() {
            sub_names.push(sub_name.clone());
            let mut all: Vec<Value> = ["全球智能", "香港智能", "AI专用"].iter().map(|x| json!(x)).collect();
            all.extend(names.iter().map(|n| json!(n)));
            let now = if selected_group == sub_name && !selected_node.is_empty() { selected_node } else { "全球智能" };
            proxies.insert(sub_name.clone(), json!({"name": sub_name, "type":"Selector", "all": all, "now": now, "history": []}));
        }
    }
    let us: Vec<String> = all_names.iter().filter(|n| is_us_node(n)).cloned().collect();
    let hk: Vec<String> = all_names.iter().filter(|n| is_hk_node(n)).cloned().collect();
    let mut smart_pool: Vec<String> = Vec::new();
    for n in us.iter().chain(hk.iter()) { if !smart_pool.contains(n) { smart_pool.push(n.clone()); } }
    let smart_now = |members: &[String]| if members.iter().any(|m| m == selected_node) { selected_node.to_string() } else { String::new() };
    let global_all = if smart_pool.is_empty() { all_names.clone() } else { smart_pool.clone() };
    let global_now = { let n = smart_now(&smart_pool); if !n.is_empty() { n } else { global_all.first().cloned().unwrap_or_default() } };
    proxies.insert("全球智能".into(), json!({"name":"全球智能","type":"Selector","all":global_all,"now":global_now,"history":[]}));
    let hk_all = if hk.is_empty() { all_names.clone() } else { hk.clone() };
    proxies.insert("香港智能".into(), json!({"name":"香港智能","type":"URLTest","all":hk_all.clone(),"now":smart_now(&hk_all),"history":[]}));
    let us_all = if us.is_empty() { all_names.clone() } else { us.clone() };
    proxies.insert("AI专用".into(), json!({"name":"AI专用","type":"URLTest","all":us_all.clone(),"now":smart_now(&us_all),"history":[]}));
    let mut group_names = vec!["全球智能".to_string(), "香港智能".into(), "AI专用".into()];
    group_names.extend(sub_names.iter().cloned());
    let cur_group = if group_names.iter().any(|g| g == selected_group) { selected_group.to_string() }
        else { current_sub(state).and_then(|s| s.get("name").and_then(|v| v.as_str()).map(|x| x.to_string()))
            .unwrap_or_else(|| sub_names.first().cloned().unwrap_or_else(|| "全球智能".into())) };
    proxies.insert("PROXY".into(), json!({"name":"PROXY","type":"Selector","all":group_names.clone(),"now":cur_group,"history":[]}));
    let mut global = vec!["PROXY".to_string()]; global.extend(group_names); global.push("DIRECT".into());
    proxies.insert("GLOBAL".into(), json!({"name":"GLOBAL","type":"Selector","all":global,"now":"PROXY","history":[]}));
    json!({"proxies": proxies})
}

// ---- 内核控制接口（127.0.0.1:19091，纯 std HTTP）----
fn url_encode(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        match b { b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => out.push(b as char),
            _ => out.push_str(&format!("%{:02X}", b)) }
    }
    out
}
// chunked 解码必须按字节切：chunk 大小是字节数，节点名含中文/emoji 时按字符数取会多读、
// 后续 chunk 全部错位，/proxies 这种大响应 JSON 解析失败变 {raw}，节点页就空了（2026-12-21 真机复现）。
fn decode_chunked(body: &[u8]) -> Vec<u8> {
    let mut out: Vec<u8> = Vec::new();
    let mut rest = body;
    loop {
        let Some(pos) = rest.windows(2).position(|w| w == b"\r\n") else { break };
        let size_line = String::from_utf8_lossy(&rest[..pos]).trim().to_string();
        // chunk 扩展（;ext）不参与大小
        let size = usize::from_str_radix(size_line.split(';').next().unwrap_or("").trim(), 16).unwrap_or(0);
        if size == 0 { break; }
        let after = &rest[pos + 2..];
        let take = size.min(after.len());
        out.extend_from_slice(&after[..take]);
        rest = &after[take..];
        if rest.starts_with(b"\r\n") { rest = &rest[2..]; }
        if take < size { break; }
    }
    out
}
fn parse_http_response(raw: &[u8]) -> (u16, Value) {
    let split = raw.windows(4).position(|w| w == b"\r\n\r\n");
    let (head, body) = match split {
        Some(i) => (&raw[..i], &raw[i + 4..]),
        None => (raw, &[][..]),
    };
    let head_text = String::from_utf8_lossy(head).to_string();
    let status: u16 = head_text.lines().next()
        .and_then(|l| l.split_whitespace().nth(1))
        .and_then(|c| c.parse().ok()).unwrap_or(0);
    let decoded = if head_text.to_lowercase().contains("transfer-encoding: chunked") {
        decode_chunked(body)
    } else { body.to_vec() };
    let text = String::from_utf8_lossy(&decoded).to_string();
    if text.trim().is_empty() { return (status, json!({})); }
    let value = serde_json::from_str(&text).unwrap_or_else(|_| json!({"raw": text}));
    (status, value)
}
fn http_local_status(method: &str, path: &str, body: Option<&Value>, timeout_ms: u64) -> Result<(u16, Value), String> {
    use std::net::TcpStream;
    let mut stream = TcpStream::connect_timeout(&format!("127.0.0.1:{}", CONTROL_PORT).parse().unwrap(), Duration::from_millis(timeout_ms))
        .map_err(|e| format!("内核接口连不上：{}", e))?;
    let _ = stream.set_read_timeout(Some(Duration::from_millis(timeout_ms)));
    let _ = stream.set_write_timeout(Some(Duration::from_millis(timeout_ms)));
    let data = body.map(|b| b.to_string()).unwrap_or_default();
    let req = format!("{} {} HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
        method, path, CONTROL_PORT, data.len(), data);
    stream.write_all(req.as_bytes()).map_err(|e| e.to_string())?;
    let mut raw = Vec::new();
    stream.read_to_end(&mut raw).map_err(|e| e.to_string())?;
    Ok(parse_http_response(&raw))
}
fn http_local(method: &str, path: &str, body: Option<&Value>, timeout_ms: u64) -> Result<Value, String> {
    http_local_status(method, path, body, timeout_ms).map(|(_, v)| v)
}
fn core_api(method: &str, path: &str, body: Option<&Value>) -> Result<Value, String> {
    http_local(method, path, body, 8000)
}
// 测速结果分类：Ok(>0)=延迟，Ok(0)=内核明确回的节点连不通/超时（真 Timeout，可隐藏），
// Err=基础设施失败（内核未起/端口冲突/接口连不上/内核里没这个节点/回包看不懂），
// 这种绝不能记成 Timeout 写进 delay/历史把节点藏掉，必须把真实错误写日志。
fn classify_delay_response(status: u16, body: &Value) -> Result<u64, String> {
    if let Some(d) = body.get("delay").and_then(|v| v.as_u64()) {
        return Ok(d);
    }
    let msg = body.get("message").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
    match status {
        404 => Err(format!("内核里找不到这个节点（HTTP 404{}），配置可能不一致，未记 Timeout",
            if msg.is_empty() { String::new() } else { format!("：{}", msg) })),
        400 => Err(format!("测速请求被内核拒绝（HTTP 400{}），未记 Timeout",
            if msg.is_empty() { String::new() } else { format!("：{}", msg) })),
        s if s >= 400 => Ok(0), // 内核已响应且明确测速失败（503/504 等）= 节点真连不通
        _ => Err(format!("内核测速回包没有 delay（HTTP {}），未记 Timeout", status)),
    }
}
fn core_running(shared: &SharedState) -> bool {
    // root 内核不能只看 pid 记录：进程死了 pid 还在，界面假报运行中、轮询也不自愈。
    // kill -0 探活：成功或 Operation not permitted（root 进程）都算活，No such process 算死。
    let (elevated, pid) = { let sh = shared.lock().unwrap(); (sh.run.elevated, sh.core_pid) };
    if elevated {
        if pid == 0 { return false; }
        #[cfg(target_os = "macos")]
        {
            // 直接 libc::kill(pid,0) 系统调用探活（2026-12-23 性能修复）：旧写法每次 fork/exec /bin/kill，
            // 轮询每秒 1-2 次 + 每次 state/delay IPC 都 fork；EPERM=进程存在但无权限（root 内核）算活，ESRCH 才算死
            let rc = unsafe { libc::kill(pid as libc::pid_t, 0) };
            let alive = if rc == 0 { true } else {
                std::io::Error::last_os_error().raw_os_error() == Some(libc::EPERM)
            };
            if !alive {
                let mut sh = shared.lock().unwrap();
                if sh.core_pid == pid { sh.core_pid = 0; sh.core_started_at = 0; sh.run.elevated = false; }
            }
            return alive;
        }
        #[cfg(not(target_os = "macos"))]
        return true;
    }
    let mut sh = shared.lock().unwrap();
    match sh.core.as_mut() {
        Some(child) => match child.try_wait() { Ok(None) => true, _ => { sh.core = None; sh.core_pid = 0; sh.core_started_at = 0; false } },
        None => false,
    }
}
fn run_cmd(cmd: &str, args: &[&str]) -> (bool, String) {
    match Command::new(cmd).args(args).output() {
        Ok(o) => (o.status.success(), String::from_utf8_lossy(&o.stdout).to_string()),
        Err(e) => (false, e.to_string()),
    }
}
fn run_cmd_timeout(cmd: &str, args: &[&str], secs: u64) -> String {
    let mut child = match Command::new(cmd).args(args).stdout(Stdio::piped()).stderr(Stdio::null()).spawn() {
        Ok(c) => c, Err(_) => return String::new(),
    };
    let start = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(_)) => {
                let mut out = String::new();
                if let Some(mut so) = child.stdout.take() { let _ = so.read_to_string(&mut out); }
                return out;
            }
            Ok(None) => {
                if start.elapsed() > Duration::from_secs(secs) { let _ = child.kill(); return String::new(); }
                std::thread::sleep(Duration::from_millis(50));
            }
            Err(_) => return String::new(),
        }
    }
}

// ---- 系统代理（macOS networksetup / Linux gsettings）----
fn mac_services() -> Vec<String> {
    let (_, out) = run_cmd("networksetup", &["-listallnetworkservices"]);
    out.lines().skip(1).map(|s| s.trim().to_string()).filter(|s| !s.is_empty() && !s.starts_with('*')).collect()
}
fn parse_proxy_out(out: &str) -> Value {
    let get = |k: &str| out.lines().find_map(|l| l.strip_prefix(&format!("{}:", k))).map(|v| v.trim().to_string()).unwrap_or_default();
    json!({"enabled": get("Enabled").eq_ignore_ascii_case("yes"), "host": get("Server"),
      "port": get("Port").parse::<u64>().unwrap_or(0)})
}
// 系统代理读写互斥锁：写入(networksetup×N)与回读/缓存刷新不能交错。
// 否则界面每 3 秒 state 轮询或看门狗可能在写一半时读到“没开”，把这个半成品缓存 5 秒，
// 随后的回读判失败并误报“打开系统代理失败”（真机点测 2026-12-23 00:45 复现）。
static PROXY_OP_LOCK: Mutex<()> = Mutex::new(());
// 切换系统的代理端口/开关期间置位，看门狗看到就跳过本轮，避免把“正在写”误判成“被外部关闭”。
struct ProxyBusyGuard(SharedState);
impl Drop for ProxyBusyGuard {
    fn drop(&mut self) { if let Ok(mut sh) = self.0.lock() { sh.proxy_busy = false; } }
}
fn proxy_busy_guard(shared: &SharedState) -> ProxyBusyGuard {
    shared.lock().unwrap().proxy_busy = true;
    ProxyBusyGuard(shared.clone())
}
// 只读单个网络服务的 Web/HTTPS/SOCKS 三个系统代理项（2026-12-25 规范：范围统一为主用服务/租约服务）。
fn service_proxy_state_raw(svc: &str) -> Value {
    #[cfg(target_os = "macos")]
    {
        let (_, w) = run_cmd("networksetup", &["-getwebproxy", svc]);
        let (_, sec) = run_cmd("networksetup", &["-getsecurewebproxy", svc]);
        let (_, socks) = run_cmd("networksetup", &["-getsocksfirewallproxy", svc]);
        json!({"service": svc, "active": true, "web": parse_proxy_out(&w),
            "secure": parse_proxy_out(&sec), "socks": parse_proxy_out(&socks)})
    }
    #[cfg(target_os = "linux")]
    {
        let (_, mode) = run_cmd("gsettings", &["get", "org.gnome.system.proxy", "mode"]);
        let (_, host) = run_cmd("gsettings", &["get", "org.gnome.system.proxy.http", "host"]);
        let (_, port) = run_cmd("gsettings", &["get", "org.gnome.system.proxy.http", "port"]);
        let port: u64 = port.trim().parse().unwrap_or(0);
        if mode.contains("manual") && port > 0 {
            let h = host.trim().trim_matches('\'');
            json!({"service": svc, "active": true, "web": {"enabled": true, "host": h, "port": port},
                "secure": {"enabled": false, "host": "", "port": 0}, "socks": {"enabled": false, "host": "", "port": 0}})
        } else {
            json!({"service": svc, "active": true, "web": {"enabled": false, "host": "", "port": 0},
                "secure": {"enabled": false, "host": "", "port": 0}, "socks": {"enabled": false, "host": "", "port": 0}})
        }
    }
    #[cfg(not(any(target_os = "macos", target_os = "linux")))]
    {
        Value::Null
    }
}
// 强制重读当前主用服务（默认路由实时探测，不用 5 秒缓存）；识别失败返回空数组，
// 绝不静默回退为扫描全部服务（2026-12-25 规范：范围不确定时拒绝修改）。
fn active_proxy_state_fresh() -> Value {
    #[cfg(target_os = "macos")]
    {
        if let Some(svc) = detect_active_service() {
            json!([service_proxy_state_raw(&svc)])
        } else {
            json!([])
        }
    }
    #[cfg(target_os = "linux")]
    {
        json!([service_proxy_state_raw("GNOME")])
    }
    #[cfg(not(any(target_os = "macos", target_os = "linux")))]
    {
        json!([])
    }
}
#[allow(dead_code)] // 强制刷新路径：副作用操作在外部占用检查/开启前可直接调用，保证读的是实时主用服务
fn system_proxy_states_fresh(shared: &SharedState) -> Value {
    // 强制刷新主用服务缓存（有副作用的操作必须用实时默认路由，不能用旧缓存）
    let _ = active_service_name_fresh();
    let result = active_proxy_state_fresh();
    shared.lock().unwrap().proxy_cache = Some((now_ms(), result.clone()));
    result
}
fn system_proxy_states(shared: &SharedState) -> Value {
    {
        let sh = shared.lock().unwrap();
        if let Some((t, v)) = &sh.proxy_cache {
            if now_ms() - t < 5000 { return v.clone(); } // 5s缓存减少 networksetup 派生（普通 UI 查询可用）
        }
    }
    // 缓存未命中时等系统代理写操作完成再读，避免缓存住写一半的状态
    let _op = PROXY_OP_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    {
        let sh = shared.lock().unwrap();
        if let Some((t, v)) = &sh.proxy_cache {
            if now_ms() - t < 5000 { return v.clone(); }
        }
    }
    let result = active_proxy_state_raw();
    shared.lock().unwrap().proxy_cache = Some((now_ms(), result.clone()));
    result
}
fn is_ours(x: &Value, port: u64) -> bool {
    x.get("enabled").and_then(|v| v.as_bool()) == Some(true)
        && x.get("host").and_then(|v| v.as_str()) == Some("127.0.0.1")
        && x.get("port").and_then(|v| v.as_u64()) == Some(port)
}
// 实时探测当前主用网络服务（默认路由网卡 → networksetup -listnetworkserviceorder 的 Device 映射）。
// 2026-12-25 规范：识别失败返回 None，调用方必须拒绝修改；不再退化为“扫全部服务/随便挑一个物理网卡”。
fn detect_active_service() -> Option<String> {
    #[cfg(target_os = "macos")]
    {
        // 用绝对路径：GUI 进程（launchd 启动）的 PATH 不保证含 /sbin、/usr/sbin
        let (_, out) = run_cmd("/sbin/route", &["-n", "get", "default"]);
        let iface = out.lines().find_map(|l| l.trim().strip_prefix("interface:")).map(|s| s.trim().to_string()).unwrap_or_default();
        let (_, ord) = run_cmd("networksetup", &["-listnetworkserviceorder"]);
        let mut pairs: Vec<(String, String)> = Vec::new(); // (服务名, 网卡)
        let mut cur: Option<String> = None;
        for l in ord.lines() {
            let t = l.trim();
            if t.is_empty() { continue; }
            if t.starts_with('(') && !t.contains("Hardware Port") {
                if let Some(rp) = t.find(')') {
                    let name = t[rp + 1..].trim().to_string();
                    if !name.is_empty() { cur = Some(name); }
                }
            } else if let Some(c) = &cur {
                if let Some(di) = t.find("Device: ") {
                    let dev = t[di + 8..].trim_end_matches(')').trim().to_string();
                    if !dev.is_empty() { pairs.push((c.clone(), dev)); }
                    cur = None;
                }
            }
        }
        let is_virtual = |d: &str| ["utun", "lo", "ppp", "bridge"].iter().any(|p| d.starts_with(p));
        let pick = if !iface.is_empty() && !is_virtual(&iface) {
            pairs.iter().find(|(_, d)| *d == iface).map(|(s, _)| s.clone())
        } else { None };
        // 路由走 utun/VPN 时：按服务顺序找第一块 up 且有 IPv4 的物理网卡（仍需真实有 IP，不瞎猜）
        let pick = pick.or_else(|| {
            pairs.iter().find(|(_, d)| {
                if is_virtual(d) { return false; }
                let (_, o) = run_cmd("/sbin/ifconfig", &[d]);
                o.contains("inet ") && !o.contains("status: inactive")
            }).map(|(s, _)| s.clone())
        });
        pick
    }
    #[cfg(not(target_os = "macos"))]
    {
        None
    }
}
static ACTIVE_SERVICE_CACHE: Mutex<Option<(i64, Option<String>)>> = Mutex::new(None);
// 普通 UI 查询允许 5 秒缓存；开启/关闭/让出等关键操作必须用 active_service_name_fresh() 实时探测。
fn active_service_name() -> Option<String> {
    if let Ok(g) = ACTIVE_SERVICE_CACHE.lock() {
        if let Some((t, v)) = &*g { if now_ms() - t < 5000 { return v.clone(); } }
    }
    active_service_name_fresh()
}
fn active_service_name_fresh() -> Option<String> {
    let pick = detect_active_service();
    if let Ok(mut g) = ACTIVE_SERVICE_CACHE.lock() { *g = Some((now_ms(), pick.clone())); }
    pick
}
// 主用服务系统代理归属：Ours=启用的协议全部指向本软件；Off=主用服务一个代理都未启用；
// Other=主用服务指向别的代理（其他软件改写、失效端口 7897 等，不能当“已关闭”忽略）；
// Unknown=无法识别主用服务（不扫描其他服务、不猜）。
#[derive(Clone, Debug, PartialEq)]
enum ProxyOwner { Ours, Off, Other(String), Unknown }
#[allow(dead_code)] // 兼容旧调用：仅供诊断/测试，主流程不再用“任意服务命中”判断归属
fn states_any_ours(states: &Value, port: u64) -> bool {
    states.as_array().map(|a| a.iter().any(|st| ["web","secure","socks"].iter().any(|k| st.get(k).map(|x| !x.is_null() && is_ours(x, port)).unwrap_or(false)))).unwrap_or(false)
}
fn proxy_owner(states: &Value, port: u64) -> ProxyOwner {
    let arr = states.as_array().cloned().unwrap_or_default();
    let Some(st) = arr.iter().find(|st| st.get("active").and_then(|v| v.as_bool()) == Some(true)) else {
        // 没有主用服务信息：返回 Unknown，由调用方拒绝修改/保守处理，不扫描其他服务
        return ProxyOwner::Unknown;
    };
    let items: Vec<(&str, &Value)> = ["web","secure","socks"].iter().filter_map(|k| st.get(*k).filter(|x| x.get("enabled").and_then(|v| v.as_bool()) == Some(true)).map(|x| (*k, x))).collect();
    if items.is_empty() { return ProxyOwner::Off; }
    if items.iter().all(|(_, x)| is_ours(x, port)) { return ProxyOwner::Ours; }
    let mut desc: Vec<String> = items.iter().filter(|(_, x)| !is_ours(x, port)).map(|(k, x)| {
        let host = x.get("host").and_then(|v| v.as_str()).filter(|s| !s.is_empty()).unwrap_or("空");
        format!("{}:{}（{}）", host, x.get("port").and_then(|v| v.as_u64()).unwrap_or(0),
            match *k { "web" => "Web", "secure" => "HTTPS", _ => "SOCKS" })
    }).collect();
    desc.sort(); desc.dedup();
    ProxyOwner::Other(desc.join("、"))
}
fn proxy_is_ours(states: &Value, port: u64) -> bool { proxy_owner(states, port) == ProxyOwner::Ours }
// 2026-12-24 互斥：主用服务的系统代理若正被其他“活着”的代理软件占用（如 Clash Verge 的 127.0.0.1:7897 在监听），
// 列出占用的协议与端口。端口已无进程监听的失效残留（软件退出留下的死 7897）不算占用，允许本软件直接覆盖。
fn other_live_proxies(states: &Value, port: u64) -> Vec<String> {
    let mut out = Vec::new();
    for st in states.as_array().cloned().unwrap_or_default() {
        if st.get("active").and_then(|v| v.as_bool()) == Some(false) { continue; }
        for (kind, label) in [("web", "Web"), ("secure", "HTTPS"), ("socks", "SOCKS")] {
            if let Some(x) = st.get(kind) {
                if x.is_null() || x.get("enabled").and_then(|v| v.as_bool()) != Some(true) || is_ours(x, port) { continue; }
                let host = x.get("host").and_then(|v| v.as_str()).unwrap_or("");
                let p = x.get("port").and_then(|v| v.as_u64()).unwrap_or(0);
                if p > 0 && local_endpoint_alive(host, p as u16) {
                    out.push(format!("{} {}:{}", label, host, p));
                }
            }
        }
    }
    out.sort(); out.dedup(); out
}
// 其他代理软件（如 Clash Verge）的 TUN 是否正在接管流量（2026-12-25 增强）：
// 1) 候选必须是 UP 且带 inet/inet6 的 utun（排除本软件 198.19.0.1；空 utun、未 UP 不算）；
// 2) 判定接管：IPv4/IPv6 默认路由走它，或 IPv4 分流覆盖 >=90%，或 IPv6 有 default/大前缀路由走它；
// 3) 归属：198.18.0.0/15 fake-ip 段或存在其他代理进程 → 外部代理；仅连接系统 VPN 且无其他代理进程 → 不算；
//    归属未知但确实接管路由 → 保守按占用处理（避免 V2 抢占系统代理/路由）。
fn foreign_tun_takeover(ifconfig: &str, netstat4: &str, netstat6: &str, route4_default: &str,
    route6_default: &str, vpn_connected: bool, other_proxy_running: bool) -> Option<String> {
    // (接口名, 非本软件 IPv4, 全局 IPv6, UP)
    let mut cands: Vec<(String, bool, bool, bool)> = Vec::new();
    let mut cur = String::new();
    for line in ifconfig.lines() {
        if !line.starts_with(char::is_whitespace) {
            cur = line.split(':').next().unwrap_or("").to_string();
            if cur.starts_with("utun") {
                cands.push((cur.clone(), false, false, line.contains("UP")));
            }
        } else if cur.starts_with("utun") {
            if let Some(c) = cands.last_mut() {
                if line.contains("inet ") && !line.contains("inet 198.19.0.1") { c.1 = true; }
                if line.contains("inet6 ") && !line.contains("inet6 fe80") && !line.contains("inet6 ::1") { c.2 = true; }
            }
        }
    }
    let iface_of = |out: &str| out.lines().find_map(|l| l.trim().strip_prefix("interface:")).map(|s| s.trim().to_string());
    let r4 = iface_of(route4_default);
    let r6 = iface_of(route6_default);
    for (iface, has_v4, has_v6, up) in cands {
        if !up || (!has_v4 && !has_v6) { continue; }
        // IPv4 分流覆盖
        let mut cov4: u64 = 0;
        let mut seen4: Vec<&str> = Vec::new();
        for line in netstat4.lines() {
            let cols: Vec<&str> = line.split_whitespace().collect();
            if cols.len() < 4 || !cols.iter().any(|c| *c == iface) { continue; }
            let dest = cols[0];
            if seen4.contains(&dest) { continue; }
            let prefix: u32 = match dest.split_once('/') {
                Some((_, p)) => match p.parse() { Ok(v) => v, Err(_) => continue },
                None => {
                    if dest.chars().all(|c| c.is_ascii_digit() || c == '.') && dest.contains(|c: char| c.is_ascii_digit()) {
                        (dest.split('.').count() as u32) * 8
                    } else { continue; }
                }
            };
            if prefix == 0 || prefix > 16 { continue; }
            seen4.push(dest);
            cov4 += 1u64 << (32 - prefix);
        }
        let broad4 = cov4 * 10 >= (1u64 << 32) * 9;
        // IPv6 默认/大前缀路由
        let mut v6_routed = false;
        for line in netstat6.lines() {
            let cols: Vec<&str> = line.split_whitespace().collect();
            if cols.len() < 4 || !cols.iter().any(|c| *c == iface) { continue; }
            let dest = cols[0];
            if dest == "default" || dest == "::/0" { v6_routed = true; break; }
            if let Some((_, p)) = dest.split_once('/') {
                if let Ok(prefix) = p.parse::<u32>() { if prefix <= 48 { v6_routed = true; break; } }
            }
        }
        let takes = r4.as_deref() == Some(iface.as_str())
            || r6.as_deref() == Some(iface.as_str())
            || broad4
            || (has_v6 && v6_routed);
        if !takes { continue; }
        // 候选接口自身是否 198.18.0.0/15（Clash Verge TUN 典型 fake-ip 段）
        let mut fake_ip_style = false;
        let mut in_block = false;
        for line in ifconfig.lines() {
            if !line.starts_with(char::is_whitespace) {
                in_block = line.starts_with(&format!("{}:", iface));
            } else if in_block && line.contains("inet 198.18.") {
                fake_ip_style = true; break;
            }
        }
        if fake_ip_style || other_proxy_running { return Some(iface); }
        if vpn_connected { return None; } // 系统 VPN 的 utun 不算外部代理
        return Some(format!("{}（未知 utun，按外部接管处理）", iface));
    }
    None
}
fn foreign_tun_takeover_system() -> Option<String> {
    #[cfg(target_os = "macos")]
    {
        let (_, ifc) = run_cmd("/sbin/ifconfig", &[]);
        let (_, ns4) = run_cmd("/usr/sbin/netstat", &["-rn", "-f", "inet"]);
        let (_, ns6) = run_cmd("/usr/sbin/netstat", &["-rn", "-f", "inet6"]);
        let (_, rt4) = run_cmd("/sbin/route", &["-n", "get", "8.8.8.8"]);
        let (_, rt6) = run_cmd("/sbin/route", &["-n", "get", "2001:4860:4860::8888"]);
        let (_, nc) = run_cmd("/usr/sbin/scutil", &["--nc", "list"]);
        let vpn_connected = nc.lines().any(|l| l.contains("Connected"));
        let (_, psout) = run_cmd("/bin/ps", &["-axo", "command="]);
        let other_proxy_running = psout.lines().any(|l| {
            let low = l.to_lowercase();
            low.contains("verge-mihomo") || low.contains("clash-verge") || low.contains("clash verge")
                || (low.contains("mihomo") && !low.contains("vueclashmimo"))
        });
        foreign_tun_takeover(&ifc, &ns4, &ns6, &rt4, &rt6, vpn_connected, other_proxy_running)
    }
    #[cfg(not(target_os = "macos"))]
    {
        None
    }
}
// V2 与 Clash Verge 等其他代理软件必须互斥：对方正在使用系统代理（主用服务指向活着的外部端口）
// 或对方 TUN 正在接管流量时，本软件拒绝打开系统代理/TUN，已打开的则让出，绝不抢、不改对方设置。
fn foreign_occupancy(shared: &SharedState) -> Option<String> {
    let port = state_port(shared);
    let states = active_proxy_state_fresh();
    let live = other_live_proxies(&states, port);
    if !live.is_empty() {
        return Some(format!("其他代理软件正在使用系统代理（{}）", live.join("、")));
    }
    if let Some(u) = foreign_tun_takeover_system() {
        return Some(format!("其他代理软件的 TUN 正在接管流量（{}）", u));
    }
    None
}
// 看门狗专用轻量读：只查主用服务的 3 个代理（3 次 networksetup -get，~50ms），不扫全部服务
fn active_proxy_state_raw() -> Value {
    #[cfg(target_os = "macos")]
    {
        if let Some(svc) = active_service_name() {
            json!([service_proxy_state_raw(&svc)])
        } else {
            json!([])
        }
    }
    #[cfg(target_os = "linux")]
    {
        json!([service_proxy_state_raw("GNOME")])
    }
    #[cfg(not(any(target_os = "macos", target_os = "linux")))]
    {
        json!([])
    }
}
fn state_port(shared: &SharedState) -> u64 {
    shared.lock().unwrap().state.get("port").and_then(|v| v.as_u64()).unwrap_or(MIXED_PORT as u64)
}
// 系统代理指向本机端口时先探一下是否真有进程在监听：别的代理软件（Clash Verge 等）
// 退出后常在系统设置里留下失效的 127.0.0.1:7897。若把它当“另一个代理正在管网络”，
// V2 开系统代理会被接管确认拦住，关掉 V2 若再还原回这个死端口，整机 HTTP 全打不开
// （用户反馈：系统代理无法打开/关闭、无法上网）。本机死端口不算冲突，V2 直接覆盖。
fn local_endpoint_alive(host: &str, port: u16) -> bool {
    let h = host.trim();
    if port == 0 { return false; }
    if h != "127.0.0.1" && h != "localhost" && h != "::1" { return true; } // 非本机地址无法廉价探测，按活着算
    let addr: std::net::SocketAddr = if h == "::1" { format!("[::1]:{}", port) } else { format!("127.0.0.1:{}", port) }.parse().unwrap_or_else(|_| ([127,0,0,1], port).into());
    std::net::TcpStream::connect_timeout(&addr, Duration::from_millis(250)).is_ok()
}
#[allow(dead_code)] // 冲突检测统一入口（仅主用服务）；主流程用 foreign_occupancy，保留给诊断/测试
fn detect_conflict(shared: &SharedState) -> (Value, Vec<Value>) {
    // 统一范围：只检查当前主用服务（system_proxy_states 已是主用服务单条；主用识别失败为空数组）
    let states = system_proxy_states(shared);
    let port = state_port(shared);
    let mut conflicts = Vec::new();
    for st in states.as_array().cloned().unwrap_or_default() {
        if st.get("active").and_then(|v| v.as_bool()) == Some(false) { continue; }
        for k in ["web", "secure", "socks"] {
            if let Some(x) = st.get(k) {
                let enabled = x.get("enabled").and_then(|v| v.as_bool()) == Some(true);
                let p = x.get("port").and_then(|v| v.as_u64()).unwrap_or(0);
                let host = x.get("host").and_then(|v| v.as_str()).unwrap_or("");
                if enabled && p > 0 && !is_ours(x, port) && local_endpoint_alive(host, p as u16) {
                    conflicts.push(json!({"service": st.get("service"), "kind": k, "host": x.get("host"), "port": p}));
                }
            }
        }
    }
    (states, conflicts)
}
fn kind_ours(st: &Value, kind: &str, port: u64) -> bool {
    st.get(kind).map(|x| !x.is_null() && is_ours(x, port)).unwrap_or(false)
}
// 回滚本次开启过程中实际写过的协议（只关仍指向本软件端口的，不碰对方软件后写入的值）
fn rollback_written_service(svc: &str, kinds: &[&'static str], port: u64) {
    if kinds.is_empty() || svc.is_empty() { return; }
    let st = service_proxy_state_raw(svc);
    for (kind, off_cmd) in [("web", "-setwebproxystate"), ("secure", "-setsecurewebproxystate"), ("socks", "-setsocksfirewallproxystate")] {
        if kinds.contains(&kind) && kind_ours(&st, kind, port) {
            run_cmd("networksetup", &[off_cmd, svc, "off"]);
        }
    }
}
// 按租约释放旧服务上的本软件代理项（只处理租约记录的服务/协议，且当前仍指向本软件端口才关）
fn release_lease_entries(lease: &ProxyLease) -> Result<(), String> {
    if lease.service.is_empty() { return Ok(()); }
    let lp = lease.port as u64;
    let st = service_proxy_state_raw(&lease.service);
    let mut off: Vec<(&str, &str)> = Vec::new();
    for (kind, off_cmd) in [("web", "-setwebproxystate"), ("secure", "-setsecurewebproxystate"), ("socks", "-setsocksfirewallproxystate")] {
        if lease.has(kind) && kind_ours(&st, kind, lp) {
            run_cmd("networksetup", &[off_cmd, &lease.service, "off"]);
            off.push((kind, off_cmd));
        }
    }
    if !off.is_empty() {
        let after = service_proxy_state_raw(&lease.service);
        let residual: Vec<&str> = off.iter().filter(|(k, _)| kind_ours(&after, k, lp)).map(|(k, _)| *k).collect();
        if !residual.is_empty() {
            return Err(format!("租约服务 {} 上仍有本软件代理项（{}）未关闭", lease.service, residual.join("/")));
        }
    }
    Ok(())
}
fn set_system_proxy(shared: &SharedState, on: bool) -> Result<String, String> {
    let _op = PROXY_OP_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    { shared.lock().unwrap().proxy_cache = None; }
    let port = state_port(shared);
    #[cfg(target_os = "macos")]
    {
        if !on {
            // 关闭只关“指向本软件端口”的 (服务, 协议)（2026-12-25 规范）：只处理租约记录的服务/协议，
            // 不扫描全部服务、不清理其他网卡旧遗留；且仅当该项当前仍指向本软件端口才关闭，
            // 已被 Clash Verge 改为 7897 的保持不动（旧版残留交给 proxy-leftovers 诊断 + 用户确认清理）。
            let lease = shared.lock().unwrap().proxy_lease.clone();
            let Some(lease) = lease else {
                return Ok("未持有系统代理租约，未修改任何网络服务".into());
            };
            if lease.service.is_empty() {
                shared.lock().unwrap().proxy_lease = None;
                return Ok("租约服务为空，未修改任何网络服务".into());
            }
            let svc = lease.service.clone();
            let lp = lease.port as u64;
            let before = service_proxy_state_raw(&svc);
            let mut touched = false;
            for (kind, off_cmd) in [("web", "-setwebproxystate"), ("secure", "-setsecurewebproxystate"), ("socks", "-setsocksfirewallproxystate")] {
                if lease.has(kind) && kind_ours(&before, kind, lp) {
                    // 只关指向本软件端口的 (租约服务, 租约协议)
                    run_cmd("networksetup", &[off_cmd, &svc, "off"]);
                    touched = true;
                }
            }
            // 回读租约服务确认无本软件残留（被改写成 7897 的项本来就不关，也不算残留）
            let after = service_proxy_state_raw(&svc);
            let residual: Vec<&str> = [("web", "Web"), ("secure", "HTTPS"), ("socks", "SOCKS")].iter()
                .filter(|(k, _)| lease.has(k) && kind_ours(&after, k, lp)).map(|(_, l)| *l).collect();
            if !residual.is_empty() {
                return Err(format!("关闭系统代理后租约服务 {} 仍指向 127.0.0.1:{}（{} 未关闭，可能权限不足或被其他软件改回）", svc, lp, residual.join("/")));
            }
            shared.lock().unwrap().proxy_lease = None;
            return Ok(if touched {
                format!("macOS 系统代理已关闭（仅释放租约服务 {}）", svc)
            } else {
                format!("租约服务 {} 上的本软件代理已不存在（可能已被其他软件改写），未关闭其他设置", svc)
            });
        }
        // 开启（只写当前主用网络服务；2026-12-25 规范，绝不遍历所有服务）
        let Some(svc0) = active_service_name_fresh() else {
            return Err("无法识别当前主用网络服务，未修改任何系统代理设置（不回退为操作全部服务）".into());
        };
        let ps = port.to_string();
        let mut wrote_kinds: Vec<&'static str> = Vec::new();
        let mut last = String::new();
        for attempt in 0..4 {
            // 写入前强制刷新默认路由/主用服务；期间变了立刻停止并回滚旧服务上的本次写入
            match active_service_name_fresh() {
                Some(s) if s == svc0 => {}
                Some(s) => {
                    rollback_written_service(&svc0, &wrote_kinds, port);
                    return Err(format!("主用网络服务在操作期间发生变化（{} → {}），已取消并回滚本软件对旧服务的写入", svc0, s));
                }
                None => {
                    rollback_written_service(&svc0, &wrote_kinds, port);
                    return Err("操作期间无法识别当前主用网络服务，已取消并回滚本软件写入".into());
                }
            }
            let st = service_proxy_state_raw(&svc0);
            let live = other_live_proxies(&json!([st]), port);
            if !live.is_empty() {
                rollback_written_service(&svc0, &wrote_kinds, port);
                return Err(format!("当前主用服务 {} 正被其他代理软件占用（{}），未覆盖其设置", svc0, live.join("、")));
            }
            let mut changed = false;
            for (kind, set_proxy, set_state) in [
                ("web", "-setwebproxy", "-setwebproxystate"),
                ("secure", "-setsecurewebproxy", "-setsecurewebproxystate"),
                ("socks", "-setsocksfirewallproxy", "-setsocksfirewallproxystate"),
            ] {
                if !kind_ours(&st, kind, port) {
                    run_cmd("networksetup", &[set_proxy, &svc0, "127.0.0.1", &ps]);
                    run_cmd("networksetup", &[set_state, &svc0, "on"]);
                    if !wrote_kinds.contains(&kind) { wrote_kinds.push(kind); }
                    changed = true;
                }
            }
            if changed { run_cmd("networksetup", &["-setproxybypassdomains", &svc0, "localhost", "127.0.0.1", "*.local"]); }
            // 写入后再次确认主用服务没有变化，变了就回滚不能把代理留在错误服务上
            match active_service_name_fresh() {
                Some(s) if s == svc0 => {}
                other => {
                    rollback_written_service(&svc0, &wrote_kinds, port);
                    return Err(format!("主用网络服务在写入过程中发生变化（{} 已不再主用，当前 {}），已回滚本软件写入",
                        svc0, other.unwrap_or_else(|| "无法识别".into())));
                }
            }
            let after = service_proxy_state_raw(&svc0);
            let all_ours = ["web", "secure", "socks"].iter().all(|k| kind_ours(&after, k, port));
            if all_ours {
                // 新租约成功：若旧租约在另一个服务上，按租约安全释放旧服务（不扫描其他服务）
                let old = shared.lock().unwrap().proxy_lease.clone();
                if let Some(old) = old {
                    if old.service != svc0 && old.service != "GNOME" {
                        if let Err(e) = release_lease_entries(&old) {
                            push_log(shared, &format!("level=warning 切换主用服务后释放旧租约服务 {} 失败：{}", old.service, e));
                        }
                    }
                }
                let gen = shared.lock().unwrap().run.generation;
                let lease = ProxyLease::from_state(svc0.clone(), "127.0.0.1".into(), port as u16, gen, &after);
                shared.lock().unwrap().proxy_lease = Some(lease);
                return Ok(format!("macOS 系统代理已开启（仅主用网络服务 {}）", svc0));
            }
            last = match proxy_owner(&json!([after]), port) {
                ProxyOwner::Other(d) => d,
                ProxyOwner::Off => "主用服务代理未启用".into(),
                ProxyOwner::Ours => "未知".into(),
                ProxyOwner::Unknown => "无法识别主用服务".into(),
            };
            if attempt < 3 { std::thread::sleep(Duration::from_millis(200)); }
        }
        rollback_written_service(&svc0, &wrote_kinds, port);
        return Err(format!("系统代理写入后回读主用服务 {} 未全部指向 127.0.0.1:{}（当前 {}），已取消并回滚本次写入", svc0, port, last));
    }
    #[cfg(target_os = "linux")]
    {
        if !on {
            let lease = shared.lock().unwrap().proxy_lease.clone();
            let Some(lease) = lease else { return Ok("未持有系统代理租约，未修改系统代理".into()); };
            let st = service_proxy_state_raw(&lease.service);
            if lease.web && kind_ours(&st, "web", lease.port as u64) {
                run_cmd("gsettings", &["set", "org.gnome.system.proxy", "mode", "none"]);
            }
            shared.lock().unwrap().proxy_lease = None;
            return Ok("系统代理已关闭（仅释放租约服务 GNOME）".into());
        }
        run_cmd("gsettings", &["set", "org.gnome.system.proxy", "mode", "manual"]);
        for t in ["http", "https", "socks"] {
            run_cmd("gsettings", &["set", &format!("org.gnome.system.proxy.{}", t), "host", "127.0.0.1"]);
            run_cmd("gsettings", &["set", &format!("org.gnome.system.proxy.{}", t), "port", &port.to_string()]);
        }
        let st = service_proxy_state_raw("GNOME");
        if !kind_ours(&st, "web", port) {
            run_cmd("gsettings", &["set", "org.gnome.system.proxy", "mode", "none"]);
            return Err("系统代理写入后回读不是 127.0.0.1，已回滚".into());
        }
        let gen = shared.lock().unwrap().run.generation;
        let lease = ProxyLease::from_state("GNOME".into(), "127.0.0.1".into(), port as u16, gen, &st);
        shared.lock().unwrap().proxy_lease = Some(lease);
        return Ok("系统代理已开启（GNOME）".into());
    }
    #[cfg(not(any(target_os = "macos", target_os = "linux")))]
    {
        Ok("此平台系统代理未实现（Windows 待补），终端注入可用".into())
    }
}
const MARK: &str = "# >>> vueclashmimo-v2 >>>";
const MARK_END: &str = "# <<< vueclashmimo-v2 <<<";
fn set_terminal_env(shared: &SharedState, on: bool) -> String {
    let port = state_port(shared);
    let block = format!("{}\nexport http_proxy=http://127.0.0.1:{} https_proxy=http://127.0.0.1:{} all_proxy=socks5://127.0.0.1:{} no_proxy=localhost,127.0.0.1,*.local,*.baidu.com,*.bdstatic.com,*.qq.com,*.tencent.com,*.aliyun.com,*.taobao.com,*.163.com,*.bilibili.com,*.weibo.com,*.zhihu.com,*.jd.com,*.cn\n{}\n",
        MARK, port, port, port, MARK_END);
    for f in [home_dir().join(".zshrc"), home_dir().join(".bashrc")] {
        let existed = f.exists();
        // 关闭时文件不存在就跳过：不再为“清除”凭空创建空的 .zshrc/.bashrc
        if !on && !existed { continue; }
        let mut txt = std::fs::read_to_string(&f).unwrap_or_default();
        // 循环移除全部标记块（文件里意外出现多组也能清干净）；必须从 MARK 之后找 MARK_END：
        // 文件被手工改坏（END 出现在 START 之前）时旧的 find(MARK_END) 得到 b < a，replace_range 会 panic
        loop {
            let a = match txt.find(MARK) { Some(a) => a, None => break };
            match txt[a..].find(MARK_END) {
                Some(rel) => {
                    let end = a + rel + MARK_END.len();
                    let end = if txt[end..].starts_with('\n') { end + 1 } else { end };
                    txt.replace_range(a..end, "");
                }
                None => break,
            }
        }
        if on {
            if !txt.is_empty() && !txt.ends_with('\n') { txt.push('\n'); }
            txt.push_str(&block);
        }
        // 备份用户原 rc 文件 + 原子写（tmp + rename），崩溃/断电不会把 .zshrc 截成半截
        if existed { let _ = std::fs::copy(&f, f.with_extension("vueclashmimo.bak")); }
        let tmp = f.with_file_name(format!("{}.tmp-{}", f.file_name().and_then(|n| n.to_str()).unwrap_or("rc"), std::process::id()));
        let ok = std::fs::write(&tmp, txt.as_bytes()).is_ok() && std::fs::rename(&tmp, &f).is_ok();
        if !ok { let _ = std::fs::remove_file(&tmp); }
    }
    if on { "终端环境变量已注入（新开终端生效）".into() } else { "终端环境变量已清除".into() }
}

fn delay_one_result(name: &str, timeout: u64) -> Result<u64, String> {
    let path = format!("/proxies/{}/delay?url={}&timeout={}", url_encode(name), url_encode("https://www.gstatic.com/generate_204"), timeout);
    // 传输层失败（内核未起/端口冲突/内核中途退出）是基础设施错误，不是节点 Timeout
    let (status, body) = http_local_status("GET", &path, None, 8000)
        .map_err(|e| format!("测速时内核接口失败（{}），未记 Timeout", e))?;
    classify_delay_response(status, &body)
}
// 返回（真结果表，基础设施失败清单）：失败节点不进结果表，界面就不会写 delay/记 Timeout/隐藏
fn delay_all(names: Vec<String>) -> (Value, Vec<String>) {
    // 并发上限 48
    let out = Arc::new(Mutex::new(Map::new()));
    let infra = Arc::new(Mutex::new(Vec::<String>::new()));
    let idx = Arc::new(AtomicU64::new(0));
    let names = Arc::new(names);
    let mut handles = Vec::new();
    for _ in 0..48.min(names.len()) {
        let (out, infra, idx, names) = (out.clone(), infra.clone(), idx.clone(), names.clone());
        handles.push(std::thread::spawn(move || loop {
            let i = idx.fetch_add(1, Ordering::SeqCst) as usize;
            if i >= names.len() { break; }
            match delay_one_result(&names[i], 3000) {
                Ok(d) => { out.lock().unwrap().insert(names[i].clone(), json!(d)); }
                Err(e) => { infra.lock().unwrap().push(format!("{}：{}", names[i], e)); }
            }
        }));
    }
    for h in handles { let _ = h.join(); }
    let map = Arc::try_unwrap(out).map(|m| m.into_inner().unwrap()).unwrap_or_default();
    let errs = Arc::try_unwrap(infra).map(|m| m.into_inner().unwrap()).unwrap_or_default();
    (Value::Object(map), errs)
}
fn pick_fastest_alive_excluding(shared: &SharedState, exclude: &str) -> Option<(String, u64)> {
    let p = core_api("GET", "/proxies", None).ok()?;
    let proxies = p.get("proxies")?.as_object()?.clone();
    let names: Vec<String> = proxies.values()
        .filter(|x| x.get("all").is_none())
        .filter_map(|x| x.get("name").and_then(|v| v.as_str()).map(|s| s.to_string()))
        .filter(|n| !["DIRECT", "REJECT", "GLOBAL", "PROXY"].contains(&n.as_str()) && n.as_str() != exclude).collect();
    if names.is_empty() { return None; }
    let (delays, _infra) = delay_all(names); // 基础设施失败的节点不在表里，不会被误选/误判
    let mut alive: Vec<(String, u64)> = delays.as_object().map(|o| o.iter()
        .filter_map(|(k, v)| v.as_u64().filter(|d| *d > 0).map(|d| (k.clone(), d))).collect()).unwrap_or_default();
    alive.sort_by(|a, b| is_us_node(&b.0).cmp(&is_us_node(&a.0)).then(a.1.cmp(&b.1)));
    let (name, delay) = alive.into_iter().next()?;
    let sub_names: Vec<String> = { let sh = shared.lock().unwrap(); subs(&sh.state).iter().filter_map(|s| s.get("name").and_then(|v| v.as_str()).map(|x| x.to_string())).collect() };
    for g in proxies.values() {
        let all: Vec<String> = g.get("all").and_then(|v| v.as_array()).map(|a| a.iter().filter_map(|x| x.as_str().map(|s| s.to_string())).collect()).unwrap_or_default();
        if all.contains(&name) && g.get("type").and_then(|v| v.as_str()) == Some("Selector") {
            if let Some(gn) = g.get("name").and_then(|v| v.as_str()) {
                let _ = core_api("PUT", &format!("/proxies/{}", url_encode(gn)), Some(&json!({"name": name})));
            }
        }
    }
    if let Some(grp) = proxies.values().find(|g| {
        let all: Vec<String> = g.get("all").and_then(|v| v.as_array()).map(|a| a.iter().filter_map(|x| x.as_str().map(|s| s.to_string())).collect()).unwrap_or_default();
        all.contains(&name) && g.get("name").and_then(|v| v.as_str()).map(|n| sub_names.contains(&n.to_string())).unwrap_or(false)
    }) {
        if let Some(gn) = grp.get("name").and_then(|v| v.as_str()) {
            let _ = core_api("PUT", "/proxies/PROXY", Some(&json!({"name": gn})));
        }
    }
    let _ = core_api("PUT", "/proxies/GLOBAL", Some(&json!({"name": "PROXY"})));
    // 自动切换必须落盘：只改内核 API 选择，重启后 apply_selection 会把 state 里
    // 旧的死节点又选回去（真机 2026-12-22：11:54 换到硅谷8 查 IP 成功，
    // 11:59 root 常驻重启后选回美国硅谷，之后全 dial 超时）。
    {
        let mut sh = shared.lock().unwrap();
        if let Some(grp) = proxies.values().find(|g| {
            let all: Vec<String> = g.get("all").and_then(|v| v.as_array()).map(|a| a.iter().filter_map(|x| x.as_str().map(|s| s.to_string())).collect()).unwrap_or_default();
            all.contains(&name) && g.get("name").and_then(|v| v.as_str()).map(|n| sub_names.contains(&n.to_string())).unwrap_or(false)
        }).and_then(|g| g.get("name").and_then(|v| v.as_str()).map(|x| x.to_string())) {
            if let Some(o) = sh.state.as_object_mut() {
                o.insert("selectedGroup".into(), json!(grp));
                o.insert("selectedNode".into(), json!(name));
            }
            save_state(&sh.state);
        }
    }
    Some((name, delay))
}
fn maybe_switch_on_timeout(shared: &SharedState, line: &str, level: &str) {
    if !["error", "warning"].contains(&level) { return; }
    let lower = line.to_lowercase();
    if !(lower.contains("dial proxy") || lower.contains("dial global")) { return; }
    if !(lower.contains("timeout") || lower.contains("deadline exceeded")) { return; }
    trigger_node_switch(shared);
}
// 真实流量 dial 超时/查 IP 502 时强制换节点（30 秒冷却防抖）。
// 注意 root 内核日志直写 core.log 不过 push_log，靠 polling_loop 尾随文件喂进来；
// 查 IP 失败也直接触发，不等日志。
fn trigger_node_switch(shared: &SharedState) {
    {
        let mut sh = shared.lock().unwrap();
        if sh.node_switching || now_ms() - sh.node_switch_at < 30000 { return; }
        sh.node_switching = true; sh.node_switch_at = now_ms();
    }
    let shared2 = shared.clone();
    // 守卫 Drop 复位：线程内任何 panic 也会把 node_switching 清掉，
    // 否则标志永久为 true，之后自动切换节点全部被 30 秒冷却判断直接 return
    struct SwitchGuard(SharedState);
    impl Drop for SwitchGuard {
        fn drop(&mut self) {
            if let Ok(mut sh) = self.0.lock() { sh.node_switching = false; }
        }
    }
    std::thread::spawn(move || {
        let _guard = SwitchGuard(shared2.clone());
        let result = (|| -> Option<()> {
            let p = core_api("GET", "/proxies", None).ok()?;
            let mut cur = p.get("proxies")?.get("PROXY")?.get("now")?.as_str()?.to_string();
            for _ in 0..5 {
                match p.get("proxies")?.get(&cur).and_then(|g| g.get("now")).and_then(|v| v.as_str()) {
                    Some(n) if n != cur => cur = n.to_string(),
                    _ => break,
                }
            }
            // 真实流量已 dial 超时：不再用测速「还活」否决切换（2026-12-22 实测节点测速 336ms
            // 但真实 dial 全超时、接管后全机没网）。强制换到其它 https 测速活的节点。
            match pick_fastest_alive_excluding(&shared2, &cur) {
                Some((name, delay)) => push_log(&shared2, &format!("节点超时已自动切换到 {}（延迟 {}ms）", name, delay)),
                None => push_log(&shared2, "level=error 节点超时且无可用节点可切换，看日志文件"),
            }
            Some(())
        })();
        let _ = result;
    });
}
fn apply_selection(shared: &SharedState) {
    if !core_running(shared) { return; }
    // 2026-12-24 核心修复：mihomo PUT /configs 热重载后 Selector 会回到配置里的第一个成员
    // （旧版没开 profile.store-selected）。TUN 开关/规则改动/订阅刷新每次热重载都把 PROXY 重置成
    // “全球智能”的第一个节点，系统代理仍指向 45617 却走了另一个（可能不通的）节点 → 代理打开没网、
    // 查 IP 与所选节点不一致。所以每次热重载后都必须按 state 重新落选择，并校验成员存在再写。
    let _ = core_api("PUT", "/proxies/GLOBAL", Some(&json!({"name": "PROXY"})));
    let (grp, node) = {
        let sh = shared.lock().unwrap();
        let smart = ["全球智能", "香港智能", "AI专用"];
        let sel = sh.state.get("selectedGroup").and_then(|v| v.as_str()).unwrap_or("").to_string();
        let sub_name = current_sub(&sh.state).and_then(|s| s.get("name").and_then(|v| v.as_str()).map(|x| x.to_string()));
        let grp = if smart.contains(&sel.as_str()) || subs(&sh.state).iter().any(|x| x.get("name").and_then(|v| v.as_str()) == Some(sel.as_str())) {
            Some(sel)
        } else { sub_name };
        (grp, sh.state.get("selectedNode").and_then(|v| v.as_str()).unwrap_or("").to_string())
    };
    let proxies = core_api("GET", "/proxies", None).ok()
        .and_then(|p| p.get("proxies").cloned()).unwrap_or(json!({}));
    let member = |g: &str, n: &str| -> bool {
        proxies.get(g).and_then(|x| x.get("all")).and_then(|v| v.as_array())
            .map(|a| a.iter().any(|m| m.as_str() == Some(n))).unwrap_or(false)
    };
    if let Some(grp) = grp {
        if proxies.get(&grp).is_some() {
            let _ = core_api("PUT", "/proxies/PROXY", Some(&json!({"name": grp})));
            if !node.is_empty() && member(&grp, &node) {
                let ty = proxies.get(&grp).and_then(|g| g.get("type")).and_then(|v| v.as_str()).unwrap_or("");
                if ty.eq_ignore_ascii_case("Selector") {
                    let _ = core_api("PUT", &format!("/proxies/{}", url_encode(&grp)), Some(&json!({"name": node})));
                }
            }
        }
    }
}
fn port_free(port: u16) -> bool {
    if std::net::TcpListener::bind(("127.0.0.1", port)).is_ok() { return true; }
    // bind 失败不等于有人监听：控制口 19091 刚关连接会进 TIME_WAIT 约 30 秒，
    // 无 SO_REUSEADDR 的 bind 必失败，但新内核能正常监听。真机只报 19091 冲突、
    // lsof 查无监听就是这个误判。连接探测：连得上才算真占用，连不上（拒绝）算空闲。
    let addr: std::net::SocketAddr = format!("127.0.0.1:{}", port).parse().unwrap();
    std::net::TcpStream::connect_timeout(&addr, Duration::from_millis(300)).is_err()
}
fn udp_port_free(port: u16) -> bool {
    std::net::UdpSocket::bind(("127.0.0.1", port)).is_ok()
}
fn port_conflict_error(occupied: &[u16]) -> String {
    format!("端口冲突：{} 已被占用（可能是另一个 VueClashMimoV2 或残留内核还在运行），内核未启动；先 Cmd+Q 完全退出旧版再试",
        occupied.iter().map(|p| p.to_string()).collect::<Vec<_>>().join("、"))
}
fn occupied_core_ports(shared: &SharedState) -> Vec<u16> {
    let mixed = state_port(shared) as u16;
    let mut occupied: Vec<u16> = Vec::new();
    for p in [mixed, CONTROL_PORT] {
        if !port_free(p) && !occupied.contains(&p) { occupied.push(p); }
    }
    if !udp_port_free(DNS_PORT) && !occupied.contains(&DNS_PORT) { occupied.push(DNS_PORT); }
    occupied
}
// kill 是异步的：root TUN 内核收到信号后还要拆虚拟网卡，端口几秒后才释放。
// 不等释放就起新内核/恢复系统代理，必然报 45617/19091/1054 端口冲突（真机 23:15 实证）。
fn wait_ports_free(shared: &SharedState, secs: u64) -> bool {
    let start = Instant::now();
    loop {
        if occupied_core_ports(shared).is_empty() { return true; }
        if start.elapsed() > Duration::from_secs(secs) { return occupied_core_ports(shared).is_empty(); }
        std::thread::sleep(Duration::from_millis(200));
    }
}
// 端口被占先回收自己的残留内核，不要直接报冲突让用户 Cmd+Q：
// 1) 特权助手 stop（免密，杀 pidfile 记录的 root TUN 内核）；
// 2) lsof 找监听本应用专属端口的进程，命令行确属本应用 mihomo 才 kill（同用户直接杀，
//    root 残留且助手不可用才 osascript 提权杀一次）。V1/Clash Verge 端口不同，不会误杀。
fn reclaim_stale_core(shared: &SharedState, occupied: &[u16]) -> bool {
    push_log(shared, &format!("level=warning 端口 {} 被占，先回收残留内核再启动",
        occupied.iter().map(|p| p.to_string()).collect::<Vec<_>>().join("、")));
    let (ok, _) = run_cmd("/usr/bin/sudo", &["-n", TUN_HELPER_PATH, "stop"]);
    if ok && wait_ports_free(shared, 5) {
        push_log(shared, "残留 TUN 内核已由特权助手停止，端口已释放");
        return true;
    }
    // 多轮回收：TERM 后等释放，没退再 KILL；root 残留每轮再请助手 stop（免密）
    for round in 0..3 {
        if occupied_core_ports(shared).is_empty() { break; }
        let _ = run_cmd("/usr/bin/sudo", &["-n", TUN_HELPER_PATH, "stop"]);
        for p in occupied {
            if *p == DNS_PORT { continue; }
            let (_, out) = run_cmd("/usr/sbin/lsof", &["-nP", &format!("-iTCP:{}", p), "-sTCP:LISTEN", "-t"]);
            for line in out.lines() {
                let pid: u32 = match line.trim().parse() { Ok(v) if v > 0 => v, _ => continue };
                let (_, cmd) = run_cmd("/bin/ps", &["-p", &pid.to_string(), "-o", "command="]);
                if !cmd.contains("mihomo") || !cmd.contains("VueClashMimoV2") {
                    push_log(shared, &format!("level=warning 端口 {} 占用进程 pid={} 不是本应用内核，未动它：{}", p, pid, cmd.trim()));
                    continue;
                }
                push_log(shared, &format!("回收残留内核 pid={}（端口 {}，第{}轮）", pid, p, round + 1));
                // root 残留只能靠特权助手 stop（上面已试）；绝不回退 osascript 弹密码
                if round < 2 { let _ = run_cmd("/bin/kill", &[&pid.to_string()]); }
                else { let _ = run_cmd("/bin/kill", &["-9", &pid.to_string()]); }
            }
        }
        if wait_ports_free(shared, 4) { break; }
    }
    if wait_ports_free(shared, 5) {
        push_log(shared, "残留内核已回收，端口已释放");
        true
    } else {
        false
    }
}
// TUN 特权助手（对标 Clash Verge 的 LaunchDaemon helper）：首次开启 TUN 时输一次管理员密码，
// 把 root 助手脚本 + root 属主的内核副本装到 /Library/PrivilegedHelperTools，sudoers 只免密
// start/stop/status 三个无参子命令。助手不接收调用方传入的任何可执行文件/目录/日志参数，
// 只运行安装时由管理员权限写入的 root 内核副本，配置/日志目录按 SUDO_USER 推导并校验属主/非符号链接/
// 非组或其他可写——修复 2026-12-23 扫描发现的 P0：旧版 sudoers 任意参数 + 只校验通配 mihomo 前缀路径，
// 本机任意进程可用 /tmp 下自造的同名前缀可执行文件以 root 执行任意程序。
const TUN_HELPER_PATH: &str = "/Library/PrivilegedHelperTools/com.guoyuan.vueclashmimo.helper";
const TUN_HELPER_KERNEL: &str = "/Library/PrivilegedHelperTools/com.guoyuan.vueclashmimo.kernel";
const TUN_HELPER_SCRIPT: &str = r##"#!/bin/sh
# com.guoyuan.vueclashmimo.helper v3 - VueClashMimoV2 TUN privileged helper (hardened)
PIDFILE=/var/run/com.guoyuan.vueclashmimo.tun.pid
KERNEL=/Library/PrivilegedHelperTools/com.guoyuan.vueclashmimo.kernel
alive_pid() {
  [ -f "$PIDFILE" ] || return 1
  pid=$(cat "$PIDFILE" 2>/dev/null)
  case "$pid" in ''|*[!0-9]*) return 1;; esac
  cmd=$(/bin/ps -p "$pid" -o command= 2>/dev/null) || return 1
  uid=$(/bin/ps -p "$pid" -o uid= 2>/dev/null | /usr/bin/tr -d ' ')
  [ "$uid" = "0" ] || return 1
  case "$cmd" in *VueClashMimoV2/mihomo*) echo "$pid"; return 0;; *) return 1;; esac
}
scan_pids() {
  /bin/ps -axo pid=,uid=,command= | /usr/bin/awk '$2 == 0 && $0 ~ /VueClashMimoV2\/mihomo/ {print $1}'
}
gw_perm() {
  /usr/bin/perl -e 'exit(((stat($ARGV[0]))[2] & 0022) ? 0 : 1)' "$1" 2>/dev/null
}
case "$1" in
  status)
    if pid=$(alive_pid); then echo "running $pid v3"; else echo "stopped v3"; fi
    ;;
  start)
    u="$SUDO_USER"
    case "$u" in ''|*[!A-Za-z0-9._-]*) echo "bad user" >&2; exit 2;; esac
    [ "$(/usr/bin/id -u "$u" 2>/dev/null)" != "0" ] || { echo "bad user" >&2; exit 2; }
    home=$(/usr/bin/dscl . -read "/Users/$u" NFSHomeDirectory 2>/dev/null | /usr/bin/awk '{print $2}')
    [ -n "$home" ] && [ -d "$home" ] || { echo "no home" >&2; exit 2; }
    base="$home/Library/Application Support/VueClashMimoV2"
    dir="$home/Library/Application Support/VueClashMimoV2/mihomo"
    logs="$base/logs"; log="$logs/core.log"
    [ -d "$dir" ] && [ -d "$logs" ] || { echo "no dir" >&2; exit 2; }
    for p in "$base" "$dir" "$logs"; do [ ! -L "$p" ] || { echo "symlink dir" >&2; exit 2; }; done
    [ ! -L "$log" ] || { echo "symlink log" >&2; exit 2; }
    [ "$(/usr/bin/stat -f %Su "$dir")" = "$u" ] || { echo "bad dir owner" >&2; exit 2; }
    gw_perm "$dir" && { echo "dir writable by group/other" >&2; exit 2; }
    [ -f "$KERNEL" ] && [ -x "$KERNEL" ] || { echo "kernel missing, reinstall helper" >&2; exit 3; }
    [ "$(/usr/bin/stat -f %Su "$KERNEL")" = "root" ] || { echo "bad kernel owner" >&2; exit 3; }
    [ "$(/usr/bin/stat -f %Sg "$KERNEL")" = "wheel" ] || { echo "bad kernel group" >&2; exit 3; }
    gw_perm "$KERNEL" && { echo "kernel writable by group/other" >&2; exit 3; }
    if pid=$(alive_pid); then echo "$pid"; exit 0; fi
    # pidfile 丢失的残留 root 内核：认领它而不是再起一个撞端口（配置由 App 热重载同步）
    for pid in $(scan_pids); do echo "$pid" > "$PIDFILE"; echo "$pid"; exit 0; done
    /usr/bin/perl -e 'use POSIX qw(setsid); setsid(); exec @ARGV' "$KERNEL" -d "$dir" >> "$log" 2>&1 < /dev/null &
    pid=$!
    echo "$pid" > "$PIDFILE"
    echo "$pid"
    ;;
  stop)
    if pid=$(alive_pid); then /bin/kill "$pid" 2>/dev/null; fi
    # pidfile 丢失的残留也一并停：只杀 root 属主且命令行含本应用配置目录的内核，不误杀 V1/Clash Verge
    for pid in $(scan_pids); do /bin/kill "$pid" 2>/dev/null; done
    rm -f "$PIDFILE"
    echo ok
    ;;
  *) echo "usage: start|stop|status" >&2; exit 2;;
esac
"##;
// 助手版本：v3 输出 stopped v3 / running <pid> v3（无参数启动，只跑 root 内核副本）；
// v2 输出 stopped v2 / running <pid> v2；v1（早期装机留下的）输出 stopped / running <pid>，start 要带 bin/dir/log。
// 老机器装着 v1/v2 时继续沿用，不强制升级再弹一次管理员密码框（用户要求 TUN 开关零密码零弹框）；
// 只有全新安装才写 v3。返回 None=没有可用助手（或 sudoers 不放行）
fn tun_helper_version() -> Option<u8> {
    if !Path::new(TUN_HELPER_PATH).exists() { return None; }
    let (ok, out) = run_cmd("/usr/bin/sudo", &["-n", TUN_HELPER_PATH, "status"]);
    if !ok { return None; }
    let t = out.trim();
    if t.ends_with("v3") { Some(3) } else if t.ends_with("v2") { Some(2) } else if !t.is_empty() { Some(1) } else { None }
}
fn tun_helper_ready() -> bool { tun_helper_version().is_some() }
// Ok(true)=助手可用；Ok(false)=安装后仍不可用，调用方回退旧 osascript 提权；
// Err=用户取消授权，调用方直接报错，不要再弹第二次密码框
fn ensure_tun_helper(shared: &SharedState, kernel_src: &Path) -> Result<bool, String> {
    if tun_helper_ready() { return Ok(true); }
    if !kernel_src.exists() { return Err(format!("找不到 mihomo 内核文件（无法安装 TUN 特权助手）：{}", kernel_src.display())); }
    let user = std::env::var("USER").unwrap_or_default();
    if user.is_empty() || !user.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-' || c == '.') {
        return Ok(false);
    }
    let tmp = data_dir().join("tun-helper.tmp.sh");
    if let Some(d) = tmp.parent() { let _ = std::fs::create_dir_all(d); }
    if std::fs::write(&tmp, TUN_HELPER_SCRIPT).is_err() { return Ok(false); }
    let q = |x: &str| format!("'{}'", x.replace('\'', "'\\''"));
    let old_upgrade = Path::new(TUN_HELPER_PATH).exists();
    // 管理员授权里完成：内核复制为 root:wheel 固定路径（助手只执行这份副本）；助手脚本 755；sudoers 仅免密无参子命令
    let shell_cmd = format!(
        "mkdir -p /Library/PrivilegedHelperTools && cp {k} {hk} && chown root:wheel {hk} && chmod 755 {hk} && cp {q} {h} && chown root:wheel {h} && chmod 755 {h} && printf '%s ALL=(root) NOPASSWD: {h} start, {h} stop, {h} status\\n' '{user}' > /etc/sudoers.d/vueclashmimo && chown root:wheel /etc/sudoers.d/vueclashmimo && chmod 440 /etc/sudoers.d/vueclashmimo && /usr/sbin/visudo -cf /etc/sudoers.d/vueclashmimo",
        k = q(&kernel_src.to_string_lossy()), hk = TUN_HELPER_KERNEL, q = q(&tmp.to_string_lossy()), h = TUN_HELPER_PATH, user = user);
    let script = format!("do shell script {} with administrator privileges", serde_json::to_string(&shell_cmd).unwrap());
    let (ok, out) = run_cmd("osascript", &["-e", &script]);
    let _ = std::fs::remove_file(&tmp);
    if !ok {
        push_log(shared, "level=error TUN 特权助手安装/升级授权被取消或失败");
        return Err("TUN 管理员授权被取消或失败，未开启虚拟网卡".into());
    }
    let _ = out;
    if tun_helper_ready() {
        push_log(shared, &format!("TUN 特权助手{}到 v3（只执行 root 属主的内核副本，sudoers 仅免密 start/stop/status，之后开/关 TUN 不再需要输密码）",
            if old_upgrade { "已升级" } else { "已安装" }));
        Ok(true)
    } else {
        push_log(shared, "level=warning TUN 特权助手安装后校验未通过，回退每次输密码提权");
        Ok(false)
    }
}
// 验证 TUN 真接管：utun 网卡带 198.19.0.1（mihomo TUN 地址跟 fake-ip-range 走，V2 段 198.19.0.1/16，
// 不是 V1/Clash Verge 的 198.18.0.1，写死 198.18 永远验不过）且默认路由 interface 是该 utun，轮询 5 秒
// macOS 上 mihomo auto-route 不改 default 路由，而是加分流路由走 utun。
// 具体拆法随 route-exclude-address 变：无排除是 0/1+128.0/1 两条；
// 本应用排除 127.0.0.0/8，真机 2026-12-22 12:14 netstat 实测拆成
// 1、2/7、4/6、8/5、16/4、32/3、64/2、128.0/1 等多条（网关 198.19.0.1），
// 只认两条 /1 照样永远验不过、把已接管的 TUN 回滚掉。
// 判定改按覆盖面算：走该 utun 的路由覆盖地址空间 >=90% 才算真接管；
// 另用 route get 8.8.8.8（只查路由表不发包）界面是该 utun 直接算。
// 纯函数解析三份文本，单测锁真机路由格式。
fn tun_takeover_iface(ifconfig: &str, netstat: &str, route_default: &str) -> Option<String> {
    let mut cur = String::new();
    let mut iface = String::new();
    for line in ifconfig.lines() {
        if !line.starts_with(char::is_whitespace) {
            cur = line.split(':').next().unwrap_or("").to_string();
        } else if cur.starts_with("utun") && line.contains("inet 198.19.0.1") {
            iface = cur.clone();
        }
    }
    if iface.is_empty() { return None; }
    if route_default.lines().any(|l| l.trim() == format!("interface: {}", iface)) {
        return Some(iface);
    }
    // 分流路由覆盖面：走该 utun 的每条路由按前缀长度算覆盖地址数，
    // 合计 >= 整个 IPv4 空间的 90% 才算真接管（排除 127/8 时约 99.6%，
    // 两条 /1 时 100%，只有一条 /1 时 50% 不算）。同 dest 去重防重复计数，
    // 前缀 >16 的细路由（如 198.19/16 本网段）不计，防凑数。
    let mut seen: Vec<&str> = Vec::new();
    let mut covered: u64 = 0;
    for line in netstat.lines() {
        let cols: Vec<&str> = line.split_whitespace().collect();
        if cols.len() < 4 { continue; }
        let dest = cols[0];
        // netstat 列尾可能带 Expire，Netif 不一定是最后一列：任一列等于 iface 即算
        if !cols.iter().any(|c| *c == iface) { continue; }
        if seen.contains(&dest) { continue; }
        // dest 格式：0/1、128.0/1、2/7、1（无斜杠=整段 /8 的缩写）
        let prefix: u32 = match dest.split_once('/') {
            Some((_, p)) => match p.parse() { Ok(v) => v, Err(_) => continue },
            None => {
                // 无斜杠只认纯数字段缩写（如 1、192.168.5），default 等不计
                if dest.chars().all(|c| c.is_ascii_digit() || c == '.') && dest.contains(|c: char| c.is_ascii_digit()) {
                    (dest.split('.').count() as u32) * 8
                } else { continue; }
            }
        };
        if prefix == 0 || prefix > 16 { continue; }
        seen.push(dest);
        covered += 1u64 << (32 - prefix);
    }
    if covered * 10 >= (1u64 << 32) * 9 { Some(iface) } else { None }
}
fn verify_tun_takeover(shared: &SharedState) -> Result<String, String> {
    let mut evidence = String::new();
    for _ in 0..25 {
        let (_, ifc) = run_cmd("/sbin/ifconfig", &[]);
        let (_, netstat) = run_cmd("/usr/sbin/netstat", &["-rn", "-f", "inet"]);
        // 查公网 IP 走哪个界面（只查路由表不发包）：分流路由生效时是 utun，
        // default 仍走 en1 是正常的，不能拿 default 判接管
        let (_, route) = run_cmd("/sbin/route", &["-n", "get", "8.8.8.8"]);
        if let Some(iface) = tun_takeover_iface(&ifc, &netstat, &route) {
            return Ok(iface);
        }
        evidence = netstat.lines().filter(|l| l.contains("utun") || l.starts_with("default"))
            .take(12).collect::<Vec<_>>().join(" | ");
        std::thread::sleep(Duration::from_millis(200));
    }
    push_log(shared, &format!("level=error TUN 未验证到接管（无 198.19.0.1 的 utun，或走 utun 的分流路由覆盖不足 90%）；路由证据：{}", evidence));
    Err("TUN 内核已启动但未接管数据包（虚拟网卡/分流路由未生效，详情看 core.log）".into())
}
fn start_core(shared: &SharedState) -> Result<String, String> {
    // 退出竞态（2026-12-24）：App 刚启动 setup 线程正在起内核时用户立刻 Cmd+Q，cleanup 先 stop 时
    // core_pid 还没记上，启动线程随后把内核拉起来就成孤儿。启动前/拿到 pid 后都要看 quitting，
    // 已在退出就立刻停掉刚起的进程，保证“退出=内核进程消失”。
    if shared.lock().unwrap().quitting { return Err("正在退出，不启动内核".into()); }
    // 启动互斥：启动中时后来者等待；等待者应接手自己启动，不直接报“启动中”（run.starting 变 false 但内核没在跑时必须接手）。
    for i in 0..240 {
        {
            let mut sh = shared.lock().unwrap();
            if sh.quitting { return Err("正在退出，不启动内核".into()); }
            if sh.run.claim_start() {
                break;
            }
        }
        std::thread::sleep(Duration::from_millis(500));
        if core_running(shared) { return Ok("内核已在运行".into()); }
        if i == 239 { return Err("内核正在启动中，请稍后再试".into()); }
    }
    let r = start_core_inner(shared);
    // 代次在 finish/abort 里推进，旧进程迟到事件作废（RunState 单一事实源）
    let elevated = { let sh = shared.lock().unwrap(); sh.run.elevated && sh.core_pid > 0 };
    if r.is_ok() { shared.lock().unwrap().run.finish_start(elevated); }
    else { shared.lock().unwrap().run.abort_start(); }
    if r.is_ok() && shared.lock().unwrap().quitting {
        stop_core(shared);
        return Err("正在退出，已停止刚启动的内核".into());
    }
    r
}
fn start_core_inner(shared: &SharedState) -> Result<String, String> {
    if shared.lock().unwrap().quitting { return Err("正在退出，不启动内核".into()); }
    if core_running(shared) { return Ok("内核已在运行".into()); }
    // 起内核前先查端口：被占先回收自己的残留内核（关 TUN 后 root 内核异步退出、
    // App 重启后 pid 记录丢失的孤儿内核都在此列），回收成功继续启动；
    // 回收不掉才报冲突，不让测速把全节点误记 Timeout
    {
        let occupied = occupied_core_ports(shared);
        if !occupied.is_empty() && !reclaim_stale_core(shared, &occupied) {
            let msg = port_conflict_error(&occupied_core_ports(shared));
            push_log(shared, &format!("level=error {}", msg));
            return Err(msg);
        }
    }
    let dir = write_config(shared)?;
    let (tun, app) = { let sh = shared.lock().unwrap(); (sh.state.get("tun").and_then(|v| v.as_bool()).unwrap_or(false), sh.app.clone()) };
    let bin = core_bin(&app);
    if !bin.exists() { return Err(format!("找不到 mihomo 内核文件：{}", bin.display())); }
    // 对标 CV lifecycle.rs startup_decision：Service Ready => 恒 Service，
    // 与 TUN 开关无关。助手已装就恒 root 常驻，TUN 开/关只热重载；
    // 普通内核开 TUN 才换 root 的旧写法每次都 stop/start，残留冲突全由此来。
    // 助手未装且 TUN 关：普通内核，不为装助手弹密码；TUN 开才 ensure 装一次。
    let use_elevated = cfg!(target_os = "macos") && (tun || tun_helper_ready());
    if use_elevated {
        let log = core_log_file();
        if let Some(d) = log.parent() { let _ = std::fs::create_dir_all(d); }
        let q = |x: &Path| format!("'{}'", x.to_string_lossy().replace('\'', "'\\''"));
        // 不能用 nohup：osascript 的 do shell script 没有控制终端，macOS nohup 报
        // "can't detach from console: No such process" 后直接退出，内核根本没跑（真机 23:03 实证）。
        // 用 perl setsid 脱离会话再 exec，stdin 接 /dev/null，后台运行。
        // 优先特权助手免密启动（首次会弹一次密码装助手）；助手不可用才回退每次输密码
        // 只走特权助手免密启动；助手已装好后绝不回退 osascript 弹密码（用户要求一次都不要）
        if tun && !ensure_tun_helper(shared, &bin)? {
            return Err("TUN 特权助手不可用，未开启虚拟网卡（详情看 error.log）".into());
        }
        // 助手 v3 不接收任何路径参数：只运行安装时写入的 root 内核副本，目录/日志按 SUDO_USER 推导；
        // 老机器上的 v1/v2 沿用原 start bin dir log 参数（继续免密，不强行升级弹框）
        let hv = tun_helper_version().unwrap_or(3);
        let (ok, out) = if hv >= 3 {
            run_cmd("/usr/bin/sudo", &["-n", TUN_HELPER_PATH, "start"])
        } else {
            run_cmd("/usr/bin/sudo", &["-n", TUN_HELPER_PATH, "start",
                &bin.to_string_lossy(), &dir.to_string_lossy(), &log.to_string_lossy()])
        };
        let pid: u32 = if ok { out.trim().parse().unwrap_or(0) } else { 0 };
        if pid == 0 {
            push_log(shared, "level=error TUN 特权助手启动失败，未回退输密码");
            return Err("TUN 特权助手启动失败，未开启虚拟网卡（详情看 error.log）".into());
        }
        if shared.lock().unwrap().quitting {
            // 助手启动与退出清理竞态：清理可能已发过 stop，这里补一刀再退出，绝不留孤儿 root 内核
            let _ = run_cmd("/usr/bin/sudo", &["-n", TUN_HELPER_PATH, "stop"]);
            push_log(shared, "level=warning 内核启动期间收到退出，已立即停止刚启动的 root 内核");
            return Err("正在退出，已停止刚启动的内核".into());
        }
        let _ = q;
        {
            let mut sh = shared.lock().unwrap();
            sh.core_pid = pid; sh.run.elevated = true; sh.core = None;
        }
        push_log(shared, &format!("内核已以管理员权限常驻启动 pid={}（TUN 开/关只热重载，不杀内核）", pid));
    } else {
        let mut child = Command::new(&bin).arg("-d").arg(&dir)
            .stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped())
            .spawn().map_err(|e| format!("内核启动失败：{}", e))?;
        let pid = child.id();
        for pipe in [child.stdout.take().map(|p| Box::new(p) as Box<dyn Read + Send>),
                     child.stderr.take().map(|p| Box::new(p) as Box<dyn Read + Send>)] {
            if let Some(pipe) = pipe {
                let shared2 = shared.clone();
                std::thread::spawn(move || {
                    // 空行不能 break（2026-12-23 扫描修复）：lines() 对空行返回 Ok("")，旧写法退出读取线程后
                    // 无人消费管道，mihomo 日志写满约 64KB 会阻塞卡死整个内核；只有读错误/EOF 才退出
                    for line in BufReader::new(pipe).lines() {
                        match line {
                            Ok(l) => { if !l.is_empty() { push_log(&shared2, &l); } }
                            Err(_) => break,
                        }
                    }
                });
            }
        }
        if shared.lock().unwrap().quitting {
            // 普通内核启动与退出竞态：立刻杀掉刚起的子进程，不留孤儿
            let _ = child.kill();
            let _ = child.wait();
            push_log(shared, "level=warning 内核启动期间收到退出，已立即停止刚启动的内核");
            return Err("正在退出，已停止刚启动的内核".into());
        }
        let mut sh = shared.lock().unwrap();
        sh.core = Some(child); sh.core_pid = pid; sh.run.elevated = false;
    }
    for _ in 0..40 {
        if !core_running(shared) {
            // 内核进程刚起就退出（多半端口冲突/配置错）：立刻报真实失败，不等满 20 秒、不让测速误记 Timeout
            let msg = "内核进程启动后立即退出（多半端口冲突或配置错误，详情看 core.log），内核未启动".to_string();
            push_log(shared, &format!("level=error {}", msg));
            return Err(msg);
        }
        if core_api("GET", "/version", None).is_ok() {
            {
                let mut sh = shared.lock().unwrap();
                if sh.core_started_at == 0 { sh.core_started_at = now_ms(); }
            }
            // 认领的残留 root 内核还跑着旧配置：热重载同步当前配置（新鲜启动重载同配置无害）
            if use_elevated {
                if let Err(e) = reload_config_tx(shared) {
                    push_log(shared, &format!("level=warning 内核启动后配置同步热重载失败：{}", e));
                }
            }
            apply_selection(shared);
            if tun && cfg!(target_os = "macos") {
                match verify_tun_takeover(shared) {
                    Ok(iface) => push_log(shared, &format!("TUN 已接管数据包：虚拟网卡 {} 已创建，分流路由走 {}", iface, iface)),
                    Err(e) => {
                        // 只回滚 TUN 配置，绝不杀内核、不动系统代理：内核常驻是系统代理/查 IP/测速的
                        // 依赖，起 TUN 失败把内核停掉会让已开的系统代理指向死端口、整机断网（用户反馈）。
                        {
                            let mut sh = shared.lock().unwrap();
                            if let Some(o) = sh.state.as_object_mut() { o.insert("tun".into(), json!(false)); }
                            sh.run.tun = false;
                            save_state(&sh.state);
                        }
                        if let Err(re) = reload_config_tx(shared) {
                            push_log(shared, &format!("level=warning TUN 回滚关闭配置热重载失败：{}", re));
                        }
                        push_log(shared, &format!("level=error TUN 启动失败（{}），已回滚 TUN 配置；内核常驻未杀、系统代理未动", e));
                        return Err(format!("{}（已回滚 TUN 配置，内核保持运行、系统代理未受影响）", e));
                    }
                }
            }
            return Ok("内核已启动".into());
        }
        std::thread::sleep(Duration::from_millis(500));
    }
    // 启动超时清掉标记，否则永远回「已在运行」拉不起来
    stop_core(shared);
    Err("内核启动超时（20 秒控制口无响应），详情看 logs/core.log 与 error.log".into())
}
fn ensure_core(shared: &SharedState) -> Result<String, String> {
    if core_running(shared) { return Ok("内核已在运行".into()); }
    match start_core(shared) {
        Ok(m) => Ok(m),
        Err(e) => {
            // 自愈重试一次：瞬时失败再试；端口冲突/授权取消/内核文件缺失/TUN 未接管重试也没用，不重试
            // （TUN 未接管时内核其实已起来，重试会被“内核已在运行”当成成功，掩盖 TUN 失败）
            if e.contains("授权被取消") || e.contains("找不到 mihomo") || e.contains("未接管") || e.contains("TUN 特权助手") { return Err(e); }
            // 端口冲突也重试：残留内核异步退出，2 秒后再起多半已释放（回收已在 start 内做）
            if e.contains("端口冲突") { std::thread::sleep(Duration::from_millis(2000)); return start_core(shared); }
            push_log(shared, &format!("level=warning 内核启动失败，1 秒后自动重试一次：{}", e));
            std::thread::sleep(Duration::from_millis(1000));
            start_core(shared)
        }
    }
}
fn stop_core(shared: &SharedState) -> String {
    let (elevated, pid) = { let mut sh = shared.lock().unwrap(); sh.run.begin_stop(); (sh.run.elevated, sh.core_pid) };
    if elevated {
        // 特权助手免密停止（pid 记录丢失的孤儿 root 内核也靠助手 pidfile 停）；绝不回退弹密码
        let _ = pid;
        let (ok, _) = run_cmd("/usr/bin/sudo", &["-n", TUN_HELPER_PATH, "stop"]);
        {
            let mut sh = shared.lock().unwrap();
            sh.core = None; sh.core_pid = 0; sh.core_started_at = 0; sh.run.elevated = false;
        }
        // 等 root 内核真正退出、端口释放再返回，否则紧接着恢复系统代理起新内核必撞端口冲突
        if ok && !wait_ports_free(shared, 5) {
            push_log(shared, "level=warning TUN 内核停止后端口 5 秒内未释放，下次启动会先回收残留");
        }
        shared.lock().unwrap().run.finish_stop();
        return if ok { "TUN 内核已停止".into() } else { "TUN 特权助手停止失败，它可能还在运行（详情看 error.log）".into() };
    }
    let child = { let mut sh = shared.lock().unwrap(); sh.run.stopping = true; sh.core.take() };
    match child {
        Some(mut child) => {
            let _ = child.kill();
            let start = Instant::now();
            loop {
                match child.try_wait() { Ok(Some(_)) => break, _ => {
                    if start.elapsed() > Duration::from_millis(2500) { let _ = child.kill(); break; }
                    std::thread::sleep(Duration::from_millis(50));
                } }
            }
            let mut sh = shared.lock().unwrap();
            sh.core_pid = 0; sh.core_started_at = 0; sh.run.finish_stop();
            "内核已停止".into()
        }
        None => { shared.lock().unwrap().run.finish_stop(); String::new() }
    }
}
fn reload_core(shared: &SharedState) -> Result<(), String> {
    // 内核常驻（抄 Clash Verge）：配置变化只热重载，不杀内核。
    // 唯一例外：TUN 已开但当前是普通内核，必须换 root 内核一次（助手免密）。
    if !core_running(shared) {
        let (has, quitting) = { let sh = shared.lock().unwrap(); (!subs(&sh.state).is_empty(), sh.quitting) };
        if shared.lock().unwrap().run.should_resident(has, quitting) {
            ensure_core(shared)?;
        }
        return Ok(());
    }
    let (tun_on, elevated) = { let sh = shared.lock().unwrap(); (sh.run.tun, sh.run.elevated) };
    if tun_on && !elevated && cfg!(target_os = "macos") {
        // 系统代理与 TUN/内核独立：换 root 内核同端口，OS 指向不用动、不重写
        stop_core(shared);
        ensure_core(shared)?;
        return Ok(());
    }
    reload_config_tx(shared)
}
// 启动恢复：若当前主用服务系统代理仍指向本软件端口（如强杀后残留/热重启），据此重建租约。
fn lease_from_current_active(shared: &SharedState) -> Option<ProxyLease> {
    let svc = active_service_name_fresh()?;
    let port = state_port(shared);
    let st = service_proxy_state_raw(&svc);
    let gen = shared.lock().unwrap().run.generation;
    let lease = ProxyLease::from_state(svc, "127.0.0.1".into(), port as u16, gen, &st);
    if lease.any() { Some(lease) } else { None }
}
// 独立诊断：只读扫描全部网络服务，列出旧版本遗留的、指向本软件端口但不在当前租约里的代理项。
// 日常开关不走这里（日常只处理主用服务/租约服务）；用户确认后由 cleanup_proxy_leftovers 显式清理。
fn scan_proxy_leftovers(shared: &SharedState) -> Value {
    #[cfg(target_os = "macos")]
    {
        let port = state_port(shared);
        let lease_svc = shared.lock().unwrap().proxy_lease.as_ref().map(|l| l.service.clone());
        let mut items = Vec::new();
        for svc in mac_services() {
            if lease_svc.as_deref() == Some(svc.as_str()) { continue; } // 当前租约服务由正常关闭流程处理
            let st = service_proxy_state_raw(&svc);
            let mut kinds: Vec<&str> = Vec::new();
            for (kind, label) in [("web", "Web"), ("secure", "HTTPS"), ("socks", "SOCKS")] {
                if kind_ours(&st, kind, port) { kinds.push(label); }
            }
            if !kinds.is_empty() { items.push(json!({"service": svc, "protocols": kinds})); }
        }
        return json!({"port": port, "leaseService": lease_svc, "items": items});
    }
    #[cfg(not(target_os = "macos"))]
    {
        json!({"port": state_port(shared), "leaseService": Value::Null, "items": []})
    }
}
fn cleanup_proxy_leftovers(shared: &SharedState, arg: &Value) -> Result<Value, String> {
    let list: Vec<String> = arg.get("services").and_then(|v| v.as_array()).or_else(|| arg.as_array())
        .map(|a| a.iter().filter_map(|x| x.as_str().map(|s| s.trim().to_string())).filter(|s| !s.is_empty()).collect())
        .unwrap_or_default();
    if list.is_empty() { return Err("未指定要清理的网络服务（先检测并向用户展示，再由用户确认清理）".into()); }
    #[cfg(target_os = "macos")]
    {
        let port = state_port(shared);
        let lease_svc = shared.lock().unwrap().proxy_lease.as_ref().map(|l| l.service.clone());
        let active = active_service_name_fresh();
        let mut cleaned = Vec::new();
        for svc in list {
            // 只清明确指定、且不是当前租约/当前主用的服务（主用服务走正常开关，避免误关正在用的代理）
            if lease_svc.as_deref() == Some(svc.as_str()) || active.as_deref() == Some(svc.as_str()) { continue; }
            let st = service_proxy_state_raw(&svc);
            let mut done: Vec<&str> = Vec::new();
            for (kind, off_cmd, label) in [("web", "-setwebproxystate", "Web"), ("secure", "-setsecurewebproxystate", "HTTPS"), ("socks", "-setsocksfirewallproxystate", "SOCKS")] {
                if kind_ours(&st, kind, port) {
                    run_cmd("networksetup", &[off_cmd, &svc, "off"]);
                    done.push(label);
                }
            }
            if !done.is_empty() { cleaned.push(json!({"service": svc, "protocols": done})); }
        }
        if !cleaned.is_empty() { push_log(shared, &format!("已按用户确认清理旧版代理残留：{} 个服务", cleaned.len())); }
        return Ok(json!({"cleaned": cleaned}));
    }
    #[cfg(not(target_os = "macos"))]
    {
        Err("此平台不支持系统代理残留清理".into())
    }
}
// 端口/内核配置变化后仅按当前主用服务重新应用系统代理并同步 Active 状态。
fn reapply_system_proxy(shared: &SharedState) -> Result<(), String> {
    match set_system_proxy(shared, true) {
        Ok(_) => {
            let svc = shared.lock().unwrap().proxy_lease.as_ref().map(|l| l.service.clone());
            let mut sh = shared.lock().unwrap();
            sh.run.mark_proxy_active(svc);
            sh.proxy_cache = None;
            Ok(())
        }
        Err(e) => {
            let msg = format!("系统代理未跟随新设置更新：{}", e);
            let yielded = e.contains("正被其他代理软件占用") || e.contains("其他代理软件的 TUN");
            {
                let mut sh = shared.lock().unwrap();
                if yielded { sh.run.mark_proxy_yielded(msg.clone()); } else { sh.run.mark_proxy_failed(msg.clone()); }
                sh.proxy_cache = None;
            }
            set_terminal_env(shared, false);
            push_log(shared, &format!("level=error {}", msg));
            Err(msg)
        }
    }
}
fn stop_system_proxy_only(shared: &SharedState) -> String {
    let _busy = proxy_busy_guard(shared);
    let mut msgs: Vec<String> = Vec::new();
    {
        let mut sh = shared.lock().unwrap();
        sh.proxy_cache = None; // 强制重读
        sh.run.mark_proxy_off(); // 用户主动关闭：状态机 Off，意愿由状态机推导
    }
    // 只释放本软件租约记录的服务/协议；不扫描全部服务、不清理其他网卡旧遗留；
    // 不再把接管前别的软件留下的快照还原回去（旧快照逻辑已删除，其他软件的设置一律不碰）。
    match set_system_proxy(shared, false) {
        Ok(m) => { if !m.is_empty() { msgs.push(m); } }
        Err(e) => {
            let msg = format!("关系统代理失败：{}", e);
            push_log(shared, &format!("level=error {}", msg));
            { let mut sh = shared.lock().unwrap(); sh.run.mark_proxy_failed(msg.clone()); sh.proxy_cache = None; }
            msgs.push(msg);
        }
    }
    msgs.push(set_terminal_env(shared, false));
    // 内核常驻：关系统代理不杀内核（抄 Clash Verge），只撤系统代理指向；
    // 内核留着热重载/测速/节点页都即时可用，退出软件或删光订阅才停。
    if core_running(shared) { msgs.push("内核常驻未停".into()); }
    msgs.into_iter().filter(|m| !m.is_empty()).collect::<Vec<_>>().join("；")
}
fn require_subscription(shared: &SharedState, action: &str) -> Result<(), String> {
    let ok = { let sh = shared.lock().unwrap(); subs(&sh.state).iter().any(|x| x.get("raw").is_some()) };
    if ok { return Ok(()); }
    let msg = format!("没有订阅，不能{}：先到「订阅」页导入 Clash YAML 订阅链接（V2 数据目录 {} 独立于 V1）", action, data_dir().display());
    push_log(shared, &format!("level=error {}", msg));
    Err(msg)
}
fn current_node_name() -> Option<String> {
    let p = core_api("GET", "/proxies", None).ok()?;
    let mut cur = p.get("proxies")?.get("PROXY")?.get("now")?.as_str()?.to_string();
    for _ in 0..5 {
        match p.get("proxies")?.get(&cur).and_then(|g| g.get("now")).and_then(|v| v.as_str()) {
            Some(n) if n != cur => cur = n.to_string(),
            _ => break,
        }
    }
    Some(cur)
}
fn verify_current_node_or_switch(shared: &SharedState) -> Result<(), String> {
    // 真流量验证，不只看 gstatic 测速：真机 2026-12-22 当前节点美国硅谷
    // https 测速 167ms「真通」，但真实 dial（ip-api/ipinfo/apple/chatgpt）
    // 全 context deadline exceeded，接管后全机没网、查 IP 全 502。
    // 用 ip-check 专用入口真查一次出口 IP（强制走 PROXY），查到才算通；
    // 不通就换测速活的节点并真查复核，最多试 3 个候选。
    // 经系统代理同一个 mixed 端口按当前模式（规则/全局/直连）查出口 IP：
    // 规则/全局走所选节点，直连模式直连（此时没网与节点无关，不该因死节点拦着开代理）
    let ip_port = state_port(shared) as u16;
    let mut tried: Vec<String> = Vec::new();
    for attempt in 0..4 {
        let cur = current_node_name().unwrap_or_default();
        if !cur.is_empty() && !tried.contains(&cur) {
            tried.push(cur.clone());
            match query_proxy_ip_once(ip_port) {
                Ok(info) => {
                    push_log(shared, &format!("接管前验证：当前节点 {} 真流量查到出口 IP {}，真通",
                        cur, info.get("ip").and_then(|v| v.as_str()).unwrap_or("")));
                    return Ok(());
                }
                Err(e) => push_log(shared, &format!("level=warning 接管前验证：当前节点 {} 真流量不通（{}），换活节点再验", cur, e)),
            }
        }
        if attempt == 3 { break; }
        // 换一个没试过的测速活节点（pick 内部已落盘选择）
        let exclude = tried.last().cloned().unwrap_or_default();
        match pick_fastest_alive_excluding(shared, &exclude) {
            Some((name, delay)) if !tried.contains(&name) => {
                push_log(shared, &format!("接管前已换到候选节点 {}（测速 {}ms），真流量复核", name, delay));
            }
            Some((name, _)) => { push_log(shared, &format!("level=warning 候选节点 {} 已试过且不通", name)); break; }
            None => break,
        }
    }
    Err("当前节点真流量不通且无可用节点，未接管系统代理，原代理设置保留".into())
}
fn start_all(shared: &SharedState, force: bool) -> Result<String, String> {
    require_subscription(shared, "打开系统代理")?;
    let _ = force;
    // 只有用户手动点击开启才进入 Starting（Yielded 不会自动恢复）；先清缓存与旧提示。
    {
        let mut sh = shared.lock().unwrap();
        sh.run.begin_proxy_start();
        sh.proxy_cache = None;
    }
    if active_service_name_fresh().is_none() {
        let msg = "系统代理未打开：无法识别当前主用网络服务，未修改任何系统代理设置".to_string();
        { let mut sh = shared.lock().unwrap(); sh.run.mark_proxy_failed(msg.clone()); }
        push_log(shared, &format!("level=warning 打开系统代理已拒绝：{}", msg));
        return Err(msg);
    }
    // 2026-12-24/25 互斥：V2 与 Clash Verge 等其他代理软件不能同时打开。对方活着占用主用服务系统代理
    // （如 127.0.0.1:7897 在监听）或它的 TUN 正在接管流量时，本软件直接拒绝打开并保持原样（不改任何代理设置、
    // 不弹确认框、不抢端口、不杀内核）；状态置 Yielded 等用户手动再试。只有对方残留的失效死端口才允许直接覆盖。
    if let Some(other) = foreign_occupancy(shared) {
        let msg = format!("系统代理未打开：{}。本软件与它互斥、不能同时打开，本次未改动任何系统代理设置；请先关闭对方的系统代理/TUN（或退出该软件）后再试", other);
        { let mut sh = shared.lock().unwrap(); sh.run.mark_proxy_yielded(msg.clone()); }
        push_log(shared, &format!("level=warning 打开系统代理已拒绝：{}", msg));
        return Err(msg);
    }
    let _busy = proxy_busy_guard(shared);
    let result = (|| -> Result<String, String> {
        let a = ensure_core(shared)?;
        // 接管前先验当前节点真通（走 mixed 端口按当前模式查出口 IP）：不通就换活节点；
        // 无活节点直接失败，系统代理还没写，原设置原样保留，绝不接管后全机没网（2026-12-22）。
        verify_current_node_or_switch(shared)?;
        let b = set_system_proxy(shared, true)?;
        let c = set_terminal_env(shared, true);
        Ok(format!("{}；{}；{}", a, b, c))
    })();
    match result {
        Ok(msg) => {
            let svc = {
                let sh = shared.lock().unwrap();
                sh.proxy_lease.as_ref().map(|l| l.service.clone()).or_else(|| sh.run.active_service.clone())
            };
            { let mut sh = shared.lock().unwrap(); sh.run.mark_proxy_active(svc); sh.proxy_cache = None; }
            Ok(msg)
        }
        Err(e) => {
            // 打开失败已回滚系统代理设置：只释放本软件租约（若有）；set_system_proxy(true) 失败时其内部已回滚
            // 本次写入，绝不碰其他服务/软件；terminal 环境变量同步清除，内核常驻不杀。
            let lease_exists = shared.lock().unwrap().proxy_lease.is_some();
            if lease_exists { let _ = set_system_proxy(shared, false); }
            set_terminal_env(shared, false);
            let msg = if e.starts_with("系统代理未打开：") { e } else { format!("打开系统代理失败：{}", e) };
            let yielded = msg.contains("正被其他代理软件占用") || msg.contains("其他代理软件的 TUN");
            {
                let mut sh = shared.lock().unwrap();
                if yielded { sh.run.mark_proxy_yielded(msg.clone()); } else { sh.run.mark_proxy_failed(msg.clone()); }
                sh.proxy_cache = None;
            }
            // 内核常驻不杀：系统代理已回滚，流量不进内核，留着下次直接用
            push_log(shared, &format!("level=error {}", msg));
            Err(msg)
        }
    }
}

fn monitor_tun_learn(shared: &SharedState, conns: &[Value], flush: bool) -> usize {
    let mut changed = false;
    let mut learned = 0usize;
    {
        let mut sh = shared.lock().unwrap();
        if sh.state.get("tun").and_then(|v| v.as_bool()) != Some(true) { return 0; }
        if sh.state.get("mode").and_then(|v| v.as_str()) != Some("rule") { return 0; }
        let skip = ["Google Chrome","Chromium","Safari","Firefox","Microsoft Edge","mihomo","代理上网","畅行","ChangXing","ClashData","VueMiMo","VueClashMimo","VueClashMimoV2","Electron","Clash","WeChat","微信","QQ","DingTalk","钉钉","Feishu","飞书","kernel_task","launchd","mdnsresponder"];
        let mut forced = sh.state.get("forcedProxyApps").and_then(|v| v.as_array()).cloned().unwrap_or_default();
        let mut custom: Vec<Value> = sh.state.get("customRules").and_then(|v| v.as_array()).cloned().unwrap_or_default();
        for c in conns {
            let host = c.get("metadata").and_then(|m| m.get("host")).and_then(|v| v.as_str()).unwrap_or("").to_lowercase().trim_end_matches('.').to_string();
            let process = c.get("metadata").and_then(|m| m.get("process")).and_then(|v| v.as_str()).unwrap_or("")
                .rsplit('/').next().unwrap_or("").to_string();
            if host.is_empty() || process.is_empty() || skip.contains(&process.as_str()) || is_domestic_host(&host) { continue; }
            if host.split('.').count() == 4 && host.split('.').all(|p| p.parse::<u8>().is_ok()) { continue; }
            if host == "localhost" || host.ends_with(".local") { continue; }
            let learn_app = ["whatsapp","gemini","google","anthropic","claude","openai","chatgpt"].iter().any(|k| process.to_lowercase().contains(k));
            let chains: Vec<String> = c.get("chains").and_then(|v| v.as_array()).map(|a| a.iter().filter_map(|x| x.as_str().map(|s| s.to_string())).collect()).unwrap_or_default();
            if !learn_app && !chains.contains(&"DIRECT".to_string()) { continue; }
            if forced.len() >= 500 || custom.len() >= 1000 { continue; }
            if !forced.iter().any(|x| x.get("process").and_then(|v| v.as_str()) == Some(process.as_str())
                && x.get("host").and_then(|v| v.as_str()) == Some(host.as_str())) {
                forced.push(json!({"process": process, "host": host, "at": chrono::Utc::now().to_rfc3339()}));
                changed = true; learned += 1;
            }
            if !custom.iter().any(|x| x.as_str() == Some(host.as_str())) {
                custom.push(json!(host)); changed = true;
            }
        }
        if changed {
            if let Some(o) = sh.state.as_object_mut() {
                o.insert("forcedProxyApps".into(), Value::Array(forced));
                o.insert("customRules".into(), Value::Array(custom));
            }
            save_state(&sh.state);
            // flush=关 TUN 前最后一波：只落盘，配置由恢复系统代理时重启内核统一写入生效
            sh.tun_learn_deadline = if flush { 0 } else { now_ms() + 3000 }; // 防抖 3 秒攒一批再重载
        }
    }
    if changed { push_log(shared, &format!("TUN 学习到 {} 条新 App 域名，已记入持久规则（关 TUN 后保留）", learned)); }
    learned
}
// root 常驻内核 stdout 由特权助手直写 core.log，push_log 看不到 mihomo 的
// dial 超时行，maybe_switch_on_timeout 以前对 root 内核是死代码（真机
// 2026-12-22 12:02-12:06 几十条 dial PROXY 超时一次没换节点）。
// 轮询尾随文件新增行，只认 mihomo 格式（time="..."）喂给切换判定，不重复写日志。
fn tail_core_log_for_dial_timeout(shared: &SharedState) {
    use std::io::Seek;
    let f = core_log_file();
    let len = match std::fs::metadata(&f) { Ok(m) => m.len(), Err(_) => return };
    let offset = {
        let mut sh = shared.lock().unwrap();
        if sh.core_log_offset == u64::MAX { sh.core_log_offset = len; return; } // 首次只记位置，不拿旧日志触发
        if len < sh.core_log_offset { sh.core_log_offset = 0; } // 日志轮转/清空后从头
        sh.core_log_offset
    };
    if len <= offset { return; }
    let mut fh = match std::fs::File::open(&f) { Ok(x) => x, Err(_) => return };
    if fh.seek(std::io::SeekFrom::Start(offset)).is_err() { return; }
    let mut buf = Vec::new();
    if fh.read_to_end(&mut buf).is_err() { return; }
    // 只处理到最后一个完整行，半行留到下轮
    let complete = buf.iter().rposition(|b| *b == b'\n').map(|i| i + 1).unwrap_or(0);
    if complete == 0 { return; }
    { shared.lock().unwrap().core_log_offset = offset + complete as u64; }
    let text = String::from_utf8_lossy(&buf[..complete]).to_string();
    for line in text.lines() {
        if line.starts_with("time=\"") {
            let level = if line.contains("level=error") { "error" } else { "warning" };
            maybe_switch_on_timeout(shared, line, level);
        }
    }
}
fn polling_loop(shared: SharedState) {
    loop {
        std::thread::sleep(Duration::from_secs(1));
        let quitting = shared.lock().unwrap().quitting;
        if quitting { break; }
        tail_core_log_for_dial_timeout(&shared);
        // TUN 学习防抖到期重载
        let learn_due = {
            let mut sh = shared.lock().unwrap();
            if sh.tun_learn_deadline > 0 && now_ms() >= sh.tun_learn_deadline { sh.tun_learn_deadline = 0; true } else { false }
        };
        if learn_due && core_running(&shared) {
            if reload_config_tx(&shared).is_ok() {
                push_log(&shared, "TUN 学到的规则已生效并持久保存（关 TUN 后只开系统代理也走代理）");
            }
        }
        if !core_running(&shared) {
            // 内核常驻：意外退出自动拉起（有订阅、非退出中）
            let (has_sub, quitting, next_at) = { let sh = shared.lock().unwrap(); (!subs(&sh.state).is_empty(), sh.quitting, sh.restart_next_at) };
            // 内核常驻裁决只看 RunState：有订阅非退出就拉起，不因关代理/TUN 停
            if shared.lock().unwrap().run.should_resident(has_sub, quitting) {
                // 失败退避（2026-12-23 扫描修复）：持续失败时旧写法每秒 build_config/写配置/-t 校验/sudo 风暴
                // 瞬时失败 2→4→8…上限 60 秒；永久失败（找不到内核/配置校验/端口被占/助手不可用）5 分钟再试一次
                let now = now_ms();
                if now < next_at { continue; }
                push_log(&shared, "内核不在（常驻模式），自动拉起内核");
                match ensure_core(&shared) {
                    Ok(_) => {
                        { let mut sh = shared.lock().unwrap(); sh.restart_fails = 0; sh.restart_next_at = 0; }
                        push_log(&shared, "内核已自动重启");
                    }
                    Err(e) => {
                        let mut sh = shared.lock().unwrap();
                        sh.restart_fails = sh.restart_fails.saturating_add(1);
                        let permanent = e.contains("授权被取消") || e.contains("找不到 mihomo") || e.contains("端口冲突")
                            || e.contains("配置校验没通过") || e.contains("TUN 特权助手") || e.contains("未接管");
                        let backoff_ms = if permanent { 300_000 } else { (1000i64 << sh.restart_fails.min(6)).min(60_000) };
                        sh.restart_next_at = now_ms() + backoff_ms;
                        if !sh.poll_fail_logged {
                            sh.poll_fail_logged = true;
                            let (n, wait_s) = (sh.restart_fails, backoff_ms / 1000);
                            drop(sh);
                            push_log(&shared, &format!("level=error 内核自动重启失败（连续第 {} 次，{} 秒后再试）：{}", n, wait_s, e));
                        }
                    }
                }
            }
            continue;
        }
        match core_api("GET", "/connections", None) {
            Ok(c) => {
                let now = now_ms();
                let down_total = c.get("downloadTotal").and_then(|v| v.as_u64()).unwrap_or(0);
                let up_total = c.get("uploadTotal").and_then(|v| v.as_u64()).unwrap_or(0);
                let conns = c.get("connections").and_then(|v| v.as_array()).cloned().unwrap_or_default();
                let payload = {
                    let mut sh = shared.lock().unwrap();
                    let (pu, pd, pt) = sh.last_totals;
                    if pt > 0 {
                        let dt = ((now - pt) as f64 / 1000.0).max(0.001);
                        sh.speed = json!({
                            "down": (down_total.saturating_sub(pd) as f64 / dt),
                            "up": (up_total.saturating_sub(pu) as f64 / dt),
                            "downTotal": down_total, "upTotal": up_total, "connections": conns.len()});
                    }
                    sh.last_totals = (up_total, down_total, now);
                    record_traffic_sample(&mut sh, down_total);
                    let snap = traffic_snapshot(&mut sh);
                    if let (Some(sp), Some(sn)) = (sh.speed.as_object_mut(), snap.as_object()) {
                        for (k, v) in sn { sp.insert(k.clone(), v.clone()); }
                    }
                    sh.poll_fail_logged = false;
                    sh.speed.clone()
                };
                monitor_tun_learn(&shared, &conns, false);
                if let Some(app) = shared.lock().unwrap().app.clone() {
                    let _ = app.emit("traffic", payload.clone());
                }
            }
            Err(e) => {
                let mut sh = shared.lock().unwrap();
                if !sh.poll_fail_logged {
                    sh.poll_fail_logged = true; drop(sh);
                    push_log(&shared, &format!("level=warning 流量轮询失败（内核接口没响应，恢复后自动继续）：{}", e));
                }
            }
        }
    }
}
fn watchdog_loop(shared: SharedState) {
    // 2026-12-25 规范：看门狗只做检测、让出与 UI 状态同步，绝不自动恢复/抢占系统代理。
    // 每 5 秒一轮，只强制读当前主用服务（识别失败返回空数组，不扫描其他服务）：
    //   1) 检测到其他代理软件占用（主用服务指向活着的外部端口，或对方 TUN 在接管流量）：
    //      若本软件在管理（Active/有租约/开了 TUN）→ 状态置 Yielded：仅按租约释放本软件系统代理项
    //      （当前已变成 7897 的不碰）、清终端环境变量、关闭本软件 TUN（热重载不杀内核），不杀内核、不改对方设置；
    //      已 Yielded 则保持 Yielded，不重复清理；
    //   2) 外部代理释放后：只标记 externalReleased 供 UI 提示，保持 Yielded，绝不自动开启；
    //      只有用户手动点击 start_all 才重新检查并尝试接管；
    //   3) 系统代理被外部直接关闭（无其他软件占用）：同步关闭为 Off、清理本软件租约/终端环境，不抢回。
    let mut last_traffic = 0i64;
    loop {
        std::thread::sleep(Duration::from_secs(5));
        let (quitting, port) = {
            let sh = shared.lock().unwrap();
            (sh.quitting, sh.state.get("port").and_then(|v| v.as_u64()).unwrap_or(MIXED_PORT as u64))
        };
        if quitting { break; }
        // 流量整点/午夜结算（内核没跑也结算、开机补算），5 秒一次即可
        let now = now_ms();
        if now - last_traffic >= 5000 {
            last_traffic = now;
            { let mut sh = shared.lock().unwrap(); load_traffic(&mut sh); finalize_traffic(&mut sh); save_traffic(&mut sh, false); }
        }
        if shared.lock().unwrap().proxy_busy { continue; } // 正在切换端口/写系统代理/TUN，别把半途状态当成外部接管
        let states = active_proxy_state_fresh();
        let active_known = states.as_array().map(|a| a.iter().any(|s| s.get("active").and_then(|v| v.as_bool()) == Some(true))).unwrap_or(false);
        let owner = proxy_owner(&states, port);
        let live = other_live_proxies(&states, port);
        let ftun = foreign_tun_takeover_system();
        let occupied = !live.is_empty() || ftun.is_some();
        let (pstate, lease_exists, tun_on) = {
            let sh = shared.lock().unwrap();
            (sh.run.proxy_state, sh.proxy_lease.is_some(),
             sh.state.get("tun").and_then(|v| v.as_bool()).unwrap_or(false))
        };
        if occupied {
            if pstate == ProxyState::Yielded {
                // 已经让出：只保证 UI 标记为未释放，不清理不抢不自动开
                let mut sh = shared.lock().unwrap();
                if sh.run.proxy_external_released { sh.run.proxy_external_released = false; }
                sh.proxy_cache = None;
                continue;
            }
            if pstate == ProxyState::Active || lease_exists || tun_on {
                let what = match (live.is_empty(), ftun.as_deref()) {
                    (false, Some(u)) => format!("系统代理 {}，TUN {}", live.join("、"), u),
                    (false, None) => format!("系统代理 {}", live.join("、")),
                    (true, Some(u)) => format!("TUN {}", u),
                    _ => String::new(),
                };
                // 仅释放本软件租约记录、且当前仍指向本软件端口的项；对方写入的 7897 绝不触碰
                if lease_exists {
                    match set_system_proxy(&shared, false) {
                        Ok(_) => {}
                        Err(e) => push_log(&shared, &format!("level=warning 互斥让出时释放本软件系统代理租约失败：{}", e)),
                    }
                }
                set_terminal_env(&shared, false);
                // 关闭本软件 TUN：按现有安全流程改配置+热重载；不杀内核、不改系统代理
                if tun_on {
                    {
                        let mut sh = shared.lock().unwrap();
                        if let Some(o) = sh.state.as_object_mut() { o.insert("tun".into(), json!(false)); }
                        sh.run.tun = false;
                        save_state(&sh.state);
                    }
                    if core_running(&shared) { let _ = reload_config_tx(&shared); }
                }
                {
                    let mut sh = shared.lock().unwrap();
                    sh.run.mark_proxy_yielded(what.clone());
                    sh.proxy_cache = None;
                }
                push_log(&shared, &format!("检测到其他代理软件占用（{}），本软件互斥让出：仅释放本软件租约与终端环境、TUN 同步关闭，不修改对方代理、不杀内核，等待用户手动开启", what));
            }
            continue;
        }
        // 外部代理已释放：只更新 UI 标记，保持 Yielded，绝不自动恢复
        if pstate == ProxyState::Yielded {
            let newly = { let mut sh = shared.lock().unwrap(); let was = sh.run.proxy_external_released; sh.run.mark_external_released(); !was };
            { shared.lock().unwrap().proxy_cache = None; }
            if newly {
                push_log(&shared, "外部代理已释放，本软件保持已让出、不自动恢复；请手动点击「系统代理」开启");
            }
            continue;
        }
        if !active_known { continue; } // 主用服务识别失败：不做判断、不抢、不改状态
        // 系统代理被外部直接关闭/清空（无其他代理软件占用）：同步为 Off，不抢回、不杀内核
        if pstate == ProxyState::Active && owner != ProxyOwner::Ours {
            if lease_exists { let _ = set_system_proxy(&shared, false); }
            set_terminal_env(&shared, false);
            {
                let mut sh = shared.lock().unwrap();
                sh.run.mark_proxy_off();
                sh.proxy_cache = None;
            }
            push_log(&shared, "系统代理已不再由本软件接管（已被外部关闭或仅剩失效死端口），已同步为关闭、不抢回（内核常驻不杀）");
        }
    }
}

// ---- 订阅下载 / 测速 / 代理 IP / 硬件信息 ----
fn fetch_subscription(url: &str) -> Result<(String, String), String> {
    let client = reqwest::blocking::Client::builder()
        .user_agent("clash-verge/v2.6.0")
        .timeout(Duration::from_secs(30))
        .redirect(reqwest::redirect::Policy::limited(5))
        .build().map_err(|e| e.to_string())?;
    let mut resp = client.get(url).send().map_err(|e| format!("下载订阅失败：{}", e))?;
    if !resp.status().is_success() { return Err(format!("下载订阅失败 HTTP {}", resp.status().as_u16())); }
    let userinfo = resp.headers().get("subscription-userinfo")
        .and_then(|v| v.to_str().ok()).unwrap_or("").to_string();
    let mut buf = Vec::new();
    let mut chunk = [0u8; 65536];
    loop {
        let n = resp.read(&mut chunk).map_err(|e| e.to_string())?;
        if n == 0 { break; }
        buf.extend_from_slice(&chunk[..n]);
        if buf.len() > 20 * 1024 * 1024 { return Err("订阅文件过大".into()); }
    }
    Ok((String::from_utf8_lossy(&buf).to_string(), userinfo))
}
fn download_sub(url: &str) -> Result<Value, String> {
    let (text, userinfo) = fetch_subscription(url)?;
    let doc = parse_yaml(&text);
    let proxies = doc.as_ref().and_then(|d| d.get("proxies")).and_then(|v| v.as_array()).cloned().unwrap_or_default();
    if proxies.is_empty() {
        let t = text.trim();
        if t.len() > 100 && t.chars().all(|c| c.is_ascii_alphanumeric() || "+/= \n\r\t".contains(c)) {
            return Err("这是 base64 订阅格式，本软件只认 Clash YAML 格式（带 proxies: 节点列表）。在订阅站选 Clash 格式的链接再导入".into());
        }
        if ["vmess://","vless://","trojan://","ss://","hysteria2://","tuic://","anytls://"].iter().any(|p| t.lines().any(|l| l.starts_with(p))) {
            return Err("这是节点链接列表格式，本软件只认 Clash YAML 格式（带 proxies: 节点列表）。在订阅站选 Clash 格式的链接再导入".into());
        }
        return Err("下载到了但里面没有 proxies 节点列表，订阅不是 Clash YAML 格式".into());
    }
    let mut info: HashMap<String, f64> = HashMap::new();
    for kv in userinfo.split(';') {
        if let Some((k, v)) = kv.split_once('=') {
            info.insert(k.trim().to_string(), v.trim().parse().unwrap_or(0.0));
        }
    }
    let expire = info.get("expire").copied().unwrap_or(0.0);
    Ok(json!({"raw": text, "count": proxies.len(), "types": count_types(&proxies),
      "updated": local_now().format("%Y/%m/%d %H:%M:%S").to_string(),
      "used": info.get("upload").unwrap_or(&0.0) + info.get("download").unwrap_or(&0.0),
      "total": info.get("total").copied().unwrap_or(0.0),
      "expire": if expire > 0.0 { chrono::DateTime::from_timestamp(expire as i64, 0)
          .map(|d| d.with_timezone(&chrono::Local).format("%Y/%m/%d").to_string()).unwrap_or_default() } else { String::new() }}))
}
// 国内 DNS 直接解析（避开 fake-ip），给直连测速做 resolve 覆盖
fn dns_resolve_a(host: &str) -> Option<std::net::IpAddr> {
    use std::net::UdpSocket;
    for server in ["223.5.5.5:53", "119.29.29.29:53", "114.114.114.114:53"] {
        let sock = UdpSocket::bind("0.0.0.0:0").ok()?;
        sock.set_read_timeout(Some(Duration::from_secs(3))).ok()?;
        let mut packet: Vec<u8> = vec![0x12, 0x34, 0x01, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00];
        for part in host.split('.') { packet.push(part.len() as u8); packet.extend_from_slice(part.as_bytes()); }
        packet.extend_from_slice(&[0x00, 0x00, 0x01, 0x00, 0x01]);
        if sock.send_to(&packet, server).is_err() { continue; }
        let mut buf = [0u8; 2048];
        let n = match sock.recv(&mut buf) { Ok(n) => n, Err(_) => continue };
        let data = &buf[..n];
        if data.len() < 12 { continue; }
        let qd = u16::from_be_bytes([data[4], data[5]]) as usize;
        let an = u16::from_be_bytes([data[6], data[7]]) as usize;
        let mut pos = 12usize;
        let skip_name = |mut pos: usize, data: &[u8]| -> usize {
            loop {
                if pos >= data.len() { return pos; }
                let len = data[pos] as usize;
                if len == 0 { return pos + 1; }
                if len & 0xC0 == 0xC0 { return pos + 2; }
                pos += 1 + len;
            }
        };
        for _ in 0..qd { pos = skip_name(pos, data) + 4; }
        for _ in 0..an {
            pos = skip_name(pos, data);
            if pos + 10 > data.len() { break; }
            let rtype = u16::from_be_bytes([data[pos], data[pos + 1]]);
            let rdlen = u16::from_be_bytes([data[pos + 8], data[pos + 9]]) as usize;
            let rdata = pos + 10;
            if rtype == 1 && rdlen == 4 && rdata + 4 <= data.len() {
                let ip = std::net::Ipv4Addr::new(data[rdata], data[rdata + 1], data[rdata + 2], data[rdata + 3]);
                let s = ip.to_string();
                let private = s.starts_with("198.18.") || s.starts_with("198.19.") || s.starts_with("10.")
                    || s.starts_with("127.") || s.starts_with("192.168.")
                    || (s.starts_with("172.") && s.split('.').nth(1).and_then(|x| x.parse::<u8>().ok()).map(|x| (16..=31).contains(&x)).unwrap_or(false));
                if !private { return Some(std::net::IpAddr::V4(ip)); }
            }
            pos = rdata + rdlen;
        }
    }
    None
}
fn download_test(shared: &SharedState, use_proxy: bool) -> Value {
    let direct: Vec<&str> = vec![
        "https://mirrors.aliyun.com/ubuntu-releases/24.04/ubuntu-24.04.5.1-desktop-amd64.iso",
        "https://mirrors.cloud.tencent.com/ubuntu-releases/24.04/ubuntu-24.04.5.1-desktop-amd64.iso",
        "https://issuepcdn.baidupcs.com/issue/netdisk/yunguanjia/BaiduNetdisk_8.2.1.102.exe",
        "https://mirrors.aliyun.com/ubuntu-releases/24.04/ubuntu-24.04.4-desktop-amd64.iso",
        "https://mirrors.cloud.tencent.com/ubuntu-releases/24.04/ubuntu-24.04.4-desktop-amd64.iso",
        "https://dldir1.qq.com/qqfile/qq/PCQQ9.7.23/QQ9.7.23.29305.exe",
        "https://issuecdn.baidupcs.com/issue/netdisk/MACguanjia/BaiduNetdisk_mac_4.11.0.dmg"];
    let proxy_c: Vec<&str> = vec![
        "https://speed.cloudflare.com/__down?bytes=52428800",
        "https://cachefly.cachefly.net/100mb.test",
        "https://speed.hetzner.de/100MB.bin",
        "https://proof.ovh.net/files/100Mb.dat",
        "https://speedtest.tele2.net/100MB.zip"];
    let cands: Vec<String> = if use_proxy { proxy_c } else { direct }.iter().map(|s| s.to_string()).collect();
    let port = state_port(shared);
    let got = Arc::new(AtomicU64::new(0));
    let errors = Arc::new(Mutex::new(Vec::<String>::new()));
    let per_host = Arc::new(Mutex::new(HashMap::<String, u64>::new()));
    let deadline = Instant::now() + Duration::from_secs(if use_proxy { 15 } else { 12 });
    let start = Instant::now();
    let samples = Arc::new(Mutex::new(vec![(0.0f64, 0u64)]));
    let n_conn = if use_proxy { 6 } else { 8 };
    let mut handles = Vec::new();
    for i in 0..n_conn {
        let (got, errors, per_host, cands) = (got.clone(), errors.clone(), per_host.clone(), cands.clone());
        handles.push(std::thread::spawn(move || {
            let mut order: Vec<String> = cands.iter().skip(i % cands.len()).chain(cands.iter().take(i % cands.len())).cloned().collect();
            let seg = i as u64;
            while let Some(url) = order.first().cloned() {
                if Instant::now() > deadline { return; }
                let host = url.split('/').nth(2).unwrap_or("").to_string();
                let mut builder = reqwest::blocking::Client::builder()
                    .user_agent("Mozilla/5.0")
                    .timeout(Duration::from_secs(6))
                    .redirect(reqwest::redirect::Policy::limited(5));
                if use_proxy {
                    if let Ok(px) = reqwest::Proxy::all(format!("http://127.0.0.1:{}", port)) { builder = builder.proxy(px); }
                } else {
                    builder = builder.no_proxy();
                    if let Some(ip) = dns_resolve_a(&host) {
                        builder = builder.resolve(&host, std::net::SocketAddr::new(ip, 443));
                    }
                }
                let client = match builder.build() { Ok(c) => c, Err(e) => { errors.lock().unwrap().push(format!("{} {}", host, e)); order.remove(0); continue; } };
                let mut req = client.get(&url).header("Accept-Encoding", "identity");
                if !use_proxy {
                    req = req.header("Range", format!("bytes={}-{}", seg * 268435456, (seg + 1) * 268435456 - 1));
                }
                match req.send() {
                    Ok(mut resp) => {
                        if resp.status().as_u16() >= 400 {
                            errors.lock().unwrap().push(format!("{} HTTP {}", host, resp.status().as_u16()));
                            order.remove(0); continue;
                        }
                        let mut buf = [0u8; 65536];
                        loop {
                            if Instant::now() > deadline { return; }
                            match resp.read(&mut buf) {
                                Ok(0) => break,
                                Ok(n) => {
                                    got.fetch_add(n as u64, Ordering::SeqCst);
                                    *per_host.lock().unwrap().entry(host.clone()).or_insert(0) += n as u64;
                                }
                                Err(e) => { errors.lock().unwrap().push(format!("{} {}", host, e)); break; }
                            }
                        }
                        return;
                    }
                    Err(e) => { errors.lock().unwrap().push(format!("{} {}", host, e)); order.remove(0); }
                }
            }
        }));
    }
    // 采样峰值窗口（>=2 秒）
    while handles.iter().any(|h| !h.is_finished()) && Instant::now() < deadline + Duration::from_secs(2) {
        std::thread::sleep(Duration::from_millis(250));
        samples.lock().unwrap().push((start.elapsed().as_secs_f64(), got.load(Ordering::SeqCst)));
    }
    for h in handles { let _ = h.join(); }
    let total = got.load(Ordering::SeqCst);
    let secs = start.elapsed().as_secs_f64().max(0.1);
    let mut smp = samples.lock().unwrap().clone();
    smp.push((secs, total));
    let mut peak = total as f64 / secs;
    for i in 0..smp.len() {
        for j in i + 1..smp.len() {
            let dt = smp[j].0 - smp[i].0;
            if dt < 2.0 { continue; }
            peak = peak.max((smp[j].1.saturating_sub(smp[i].1)) as f64 / dt);
            break;
        }
    }
    let ok = total > 256 * 1024;
    let mut errs = errors.lock().unwrap().clone();
    errs.sort(); errs.dedup();
    let result = json!({"ok": ok, "err": if ok { String::new() } else if errs.is_empty() { "没下载到数据".into() } else { errs.join("；") },
      "mbps": peak * 8.0 / 1e6, "kbs": peak / 1024.0, "mbs": peak / 1e6,
      "avgMbs": total as f64 / secs / 1e6, "avgMbps": total as f64 * 8.0 / secs / 1e6});
    let hosts: Vec<String> = { let mut v: Vec<_> = per_host.lock().unwrap().iter().map(|(h, b)| (h.clone(), *b)).collect();
        v.sort_by(|a, b| b.1.cmp(&a.1)); v.iter().map(|(h, b)| format!("{} {:.1}MB", h, *b as f64 / 1048576.0)).collect() };
    push_log(shared, &format!("测速{}：峰值 {:.1} MB/s（{:.0} Mbps），全程平均 {:.1} MB/s（{:.0} Mbps），共 {:.1}MB / {:.1}s，端点分布 {}{}",
        if use_proxy { "代理" } else { "公网直连" },
        result["mbs"].as_f64().unwrap_or(0.0), result["mbps"].as_f64().unwrap_or(0.0),
        result["avgMbs"].as_f64().unwrap_or(0.0), result["avgMbps"].as_f64().unwrap_or(0.0),
        total as f64 / 1048576.0, secs, if hosts.is_empty() { "无".into() } else { hosts.join("、") },
        if ok { String::new() } else { format!("，失败原因：{}", result["err"].as_str().unwrap_or("")) }));
    result
}

fn proxy_get(url: &str, port: u16, hops: u8) -> Result<String, String> {
    use std::net::TcpStream;
    let host = url.split('/').nth(2).unwrap_or("").to_string();
    let mut stream = TcpStream::connect_timeout(&format!("127.0.0.1:{}", port).parse().unwrap(), Duration::from_secs(8))
        .map_err(|e| if e.kind() == std::io::ErrorKind::ConnectionRefused { "ECONNREFUSED".to_string() } else { format!("查代理IP连不上：{}", e) })?;
    let _ = stream.set_read_timeout(Some(Duration::from_secs(8)));
    let req = format!("GET {} HTTP/1.1\r\nHost: {}\r\nUser-Agent: VueClashMimoV2\r\nConnection: close\r\n\r\n", url, host);
    stream.write_all(req.as_bytes()).map_err(|e| e.to_string())?;
    let mut raw = Vec::new();
    stream.read_to_end(&mut raw).map_err(|e| format!("查代理IP超时（当前节点可能连不通）：{}", e))?;
    let text = String::from_utf8_lossy(&raw).to_string();
    let status: u16 = text.split_whitespace().nth(1).and_then(|s| s.parse().ok()).unwrap_or(0);
    if (300..400).contains(&status) {
        if hops >= 5 { return Err("查代理IP重定向太多次".into()); }
        let loc = text.lines().find_map(|l| {
            let (k, v) = l.split_once(':')?;
            if k.eq_ignore_ascii_case("location") { Some(v.trim().to_string()) } else { None }
        }).ok_or("查代理IP重定向无地址")?;
        let next = if loc.starts_with("http") { loc } else { format!("http://{}{}", host, loc) };
        return proxy_get(&next, port, hops + 1);
    }
    if status != 200 { return Err(format!("HTTP {}", status)); }
    let split = raw.windows(4).position(|w| w == b"\r\n\r\n");
    let body: &[u8] = match split { Some(i) => &raw[i + 4..], None => &[] };
    if text.to_lowercase().contains("transfer-encoding: chunked") {
        return Ok(String::from_utf8_lossy(&decode_chunked(body)).to_string());
    }
    Ok(String::from_utf8_lossy(body).to_string())
}
fn norm_country(c: &str) -> String {
    let map = [("US","United States"),("SG","Singapore"),("HK","Hong Kong"),("JP","Japan"),("TW","Taiwan"),("KR","Korea"),("GB","United Kingdom"),("UK","United Kingdom"),("DE","Germany"),("FR","France"),("CA","Canada"),("AU","Australia"),("NL","Netherlands"),("MY","Malaysia"),("TH","Thailand"),("VN","Vietnam"),("PH","Philippines"),("ID","Indonesia"),("IN","India"),("TR","Turkey"),("RU","Russia"),("CN","China")];
    let up = c.trim().to_uppercase();
    map.iter().find(|(k, _)| *k == up).map(|(_, v)| v.to_string()).unwrap_or_else(|| c.trim().to_string())
}
fn majority(vals: &[String]) -> String {
    let mut count: HashMap<&str, usize> = HashMap::new();
    for v in vals { if !v.is_empty() { *count.entry(v.as_str()).or_insert(0) += 1; } }
    count.into_iter().max_by(|a, b| a.1.cmp(&b.1).then(a.0.len().cmp(&b.0.len())))
        .map(|(k, _)| k.to_string()).unwrap_or_default()
}
fn current_chain() -> Result<(String, String, String), String> {
    let p = core_api("GET", "/proxies", None)?;
    let proxies = p.get("proxies").cloned().unwrap_or(json!({}));
    let mut n = proxies.get("PROXY").and_then(|g| g.get("now")).and_then(|v| v.as_str()).unwrap_or("").to_string();
    let group_now = n.clone();
    let mut chain: Vec<String> = Vec::new();
    for _ in 0..5 {
        if n.is_empty() { break; }
        chain.push(strip_sub_prefix(&n));
        match proxies.get(&n).and_then(|g| g.get("now")).and_then(|v| v.as_str()) {
            Some(next) if next != n => n = next.to_string(),
            _ => break,
        }
    }
    Ok((n, chain.join(" › "), group_now))
}
fn query_proxy_ip_once(port: u16) -> Result<Value, String> {
    let ts = now_ms();
    let urls = [
        format!("http://ip-api.com/json/?fields=status,message,query,country,regionName,city,timezone,isp,org,as,asname,hosting&_={}", ts),
        format!("http://ipinfo.io/json?_={}", ts),
        format!("http://api.ipify.org/?format=json&_={}", ts),
    ];
    let mut handles = Vec::new();
    for (i, url) in urls.into_iter().enumerate() {
        handles.push(std::thread::spawn(move || -> Result<Value, String> {
            let text = proxy_get(&url, port, 0)?;
            let j: Value = serde_json::from_str(&text).map_err(|e| e.to_string())?;
            let g = |k: &str| j.get(k).and_then(|v| v.as_str()).unwrap_or("").to_string();
            let parsed = match i {
                0 => if g("status") == "success" { json!({"ip":g("query"),"country":norm_country(&g("country")),"region":g("regionName"),"city":g("city"),"timezone":g("timezone"),"isp":g("isp"),"org":g("org"),"asn":g("as"),"asname":g("asname"),"hosting":j.get("hosting").and_then(|v| v.as_bool()).unwrap_or(false)}) } else { Value::Null },
                1 => if !g("ip").is_empty() { json!({"ip":g("ip"),"country":norm_country(&g("country")),"region":g("region"),"city":g("city"),"timezone":g("timezone"),"isp":g("org"),"org":g("org"),"asn":"","asname":"","hosting":false}) } else { Value::Null },
                _ => if !g("ip").is_empty() { json!({"ip":g("ip"),"country":"","region":"","city":"","timezone":"","isp":"","org":"","asn":"","asname":"","hosting":false}) } else { Value::Null },
            };
            if parsed.is_null() { Err("查询站没返回".into()) } else { Ok(parsed) }
        }));
    }
    let mut results: Vec<Value> = Vec::new();
    let mut first_err = String::new();
    for h in handles {
        match h.join() {
            Ok(Ok(v)) => {
                let ip = v.get("ip").and_then(|x| x.as_str()).unwrap_or("");
                if ip.split('.').count() == 4 && ip.split('.').all(|p| p.parse::<u8>().is_ok()) { results.push(v); }
            }
            Ok(Err(e)) => if first_err.is_empty() { first_err = e; },
            Err(_) => if first_err.is_empty() { first_err = "查代理IP线程失败".into(); },
        }
    }
    if results.is_empty() {
        return Err(if first_err.is_empty() { "查代理IP失败（没查到 IPv4 出口）".into() } else { first_err });
    }
    let ip = majority(&results.iter().map(|r| r.get("ip").and_then(|v| v.as_str()).unwrap_or("").to_string()).collect::<Vec<_>>());
    let same: Vec<Value> = results.into_iter().filter(|r| r.get("ip").and_then(|v| v.as_str()) == Some(ip.as_str())).collect();
    let pick = |k: &str| {
        let m = majority(&same.iter().map(|r| r.get(k).and_then(|v| v.as_str()).unwrap_or("").to_string()).collect::<Vec<_>>());
        if !m.is_empty() { m } else { same.iter().find_map(|r| r.get(k).and_then(|v| v.as_str()).filter(|s| !s.is_empty()).map(|s| s.to_string())).unwrap_or_default() }
    };
    let (isp, org, asn) = (pick("isp"), pick("org"), pick("asn"));
    let isp_core = isp.to_lowercase().replace(", inc.", "").replace(" inc.", "").replace(", ltd.", "").replace(" ltd.", "").replace(", llc", "").trim().to_string();
    let provider = if !asn.is_empty() && !isp.is_empty() && !asn.to_lowercase().contains(&isp_core) {
        format!("{} · {}", asn, isp)
    } else if !asn.is_empty() { asn.clone() } else if !isp.is_empty() { isp.clone() } else { org.clone() };
    Ok(json!({"ip": ip, "country": pick("country"), "region": pick("region"), "city": pick("city"),
      "timezone": pick("timezone"), "isp": isp, "org": org, "asn": asn, "asname": pick("asname"),
      "provider": provider, "hosting": same.iter().any(|r| r.get("hosting").and_then(|v| v.as_bool()) == Some(true)),
      "sources": same.len()}))
}
fn proxy_info(shared: &SharedState) -> Result<Value, String> {
    if !core_running(shared) {
        // 启动竞态（真机 2026-12-22 12:02）：界面打开立刻查 IP，setup 的 ensure_core
        // 还在拉内核（root 常驻启动约 5 秒），旧写法直接报「内核未运行」吓用户。
        // 内核本就常驻：查 IP 先 ensure_core 等它起来（启动互斥保证不并发起第二个），
        // 拉起失败才把真实原因报出来，不再报竞态假失败。
        if let Err(e) = ensure_core(shared) {
            let e = format!("内核未运行且自动拉起失败：{}（详情看 error.log）", e);
            push_log(shared, &format!("level=error 查代理IP失败：{}", e));
            let bw = shared.lock().unwrap().last_proxy_speed.clone();
            return Ok(json!({"ok": false, "err": e, "bandwidth": bw}));
        }
    }
    // 查 IP 走系统代理同一个 mixed 端口：出口与系统代理实际流量完全一致（规则/全局=所选节点，直连=本地），
    // 不再经强制 PROXY 的专用口导致直连模式/规则例外下 IP 与系统代理实际出口不符
    let port = state_port(shared) as u16;
    let mut info: Option<Value> = None;
    let mut chain: Option<(String, String, String)> = None;
    let mut last_err = String::new();
    for _ in 0..2 {
        match current_chain() {
            Ok(before) => {
                let queried = match query_proxy_ip_once(port) {
                    Ok(v) => Ok(v),
                    Err(e) if e == "ECONNREFUSED" => {
                        // 专用入口没监听：重写配置热更新一次再查
                        let _ = reload_config_tx(shared);
                        std::thread::sleep(Duration::from_millis(600));
                        query_proxy_ip_once(port)
                    }
                    Err(e) => Err(e),
                };
                match queried {
                    Ok(v) => {
                        match current_chain() {
                            Ok(c) => {
                                if c.0 == before.0 { info = Some(v); chain = Some(c); break; }
                                info = None; // 查询期间节点变了，重查
                            }
                            Err(e) => { last_err = e; break; }
                        }
                    }
                    Err(e) => { last_err = e; break; }
                }
            }
            Err(e) => { last_err = e; break; }
        }
    }
    let (info, chain) = match (info, chain) {
        (Some(i), Some(c)) if i.get("ip").and_then(|v| v.as_str()).map(|s| !s.is_empty()).unwrap_or(false) => (i, c),
        _ => {
            let msg = if last_err.is_empty() { "查代理IP失败，请重试".to_string() } else { last_err };
            push_log(shared, &format!("level=error 查代理IP失败：{}（已触发自动换节点，30 秒冷却）", msg));
            // 查 IP 三站全失败 = 当前节点真流量不通，主动换节点，
            // 不等 root 内核日志尾随、更不能一直 502 到用户手动换
            trigger_node_switch(shared);
            return Err(msg);
        }
    };
    let delay = core_api("GET", &format!("/group/{}/delay?url={}&timeout=5000", url_encode(&chain.2), url_encode("https://www.gstatic.com/generate_204")), None)
        .ok().and_then(|d| d.get(&chain.0).and_then(|v| v.as_u64())).unwrap_or(0);
    push_log(shared, &format!("代理IP 经 {} -> {} {}（{}站一致）", chain.1,
        info.get("ip").and_then(|v| v.as_str()).unwrap_or(""),
        [info.get("city").and_then(|v| v.as_str()).unwrap_or(""), info.get("country").and_then(|v| v.as_str()).unwrap_or("")]
            .iter().filter(|s| !s.is_empty()).cloned().collect::<Vec<_>>().join(", "),
        info.get("sources").and_then(|v| v.as_u64()).unwrap_or(0)));
    let bw = shared.lock().unwrap().last_proxy_speed.clone();
    let mut out = info.as_object().cloned().unwrap_or_default();
    out.insert("ok".into(), json!(true));
    out.insert("node".into(), json!(chain.0));
    out.insert("via".into(), json!(chain.1));
    out.insert("delay".into(), json!(delay));
    out.insert("bandwidth".into(), bw.unwrap_or(Value::Null));
    Ok(Value::Object(out))
}

// ---- 硬件信息（macOS system_profiler）----
fn phy_label(phy: &str) -> String {
    let lower = phy.to_lowercase();
    let gen = if lower.contains("802.11be") { "Wi-Fi 7" } else if lower.contains("802.11ax") { "Wi-Fi 6" }
        else if lower.contains("802.11ac") { "Wi-Fi 5" } else if lower.contains("802.11n") { "Wi-Fi 4" } else { "" };
    if phy.is_empty() { String::new() } else if gen.is_empty() { phy.to_string() } else { format!("{}（{}）", phy, gen) }
}
fn find_wifi(obj: &Value) -> Option<(Value, Value)> {
    match obj {
        Value::Object(o) => {
            if let Some(cur) = o.get("spairport_current_network_information") {
                return Some((obj.clone(), cur.clone()));
            }
            for v in o.values() { if let Some(r) = find_wifi(v) { return Some(r); } }
            None
        }
        Value::Array(a) => { for v in a { if let Some(r) = find_wifi(v) { return Some(r); } } None }
        _ => None,
    }
}
fn parse_wifi(obj: &Value) -> Value {
    let (iface, cur) = match find_wifi(obj) { Some(x) => x, None => return json!({"ok": false, "err": "Wi-Fi 未连接（可能在用网线）"}) };
    let g = |o: &Value, k: &str| o.get(k).and_then(|v| v.as_str()).unwrap_or("").to_string();
    let ch = g(&cur, "spairport_network_channel");
    // "40 (5GHz, 80MHz)"
    let (mut channel, mut band, mut width) = (String::new(), String::new(), String::new());
    if let Some((num, rest)) = ch.split_once('(') {
        channel = num.trim().to_string();
        let rest = rest.trim_end_matches(')');
        let mut parts = rest.split(',');
        band = parts.next().unwrap_or("").trim().replace("2GHz", "2.4GHz");
        width = parts.next().unwrap_or("").trim().to_string();
    }
    let sig_str = g(&cur, "spairport_signal_noise");
    let nums: Vec<i64> = sig_str.split(|c: char| !(c.is_ascii_digit() || c == '-'))
        .filter(|s| !s.is_empty() && *s != "-").filter_map(|s| s.parse().ok()).collect();
    let modes = { let m = g(&iface, "spairport_supported_phymodes"); if m.is_empty() { g(&iface, "spairport_caps") } else { m } };
    let phy = g(&cur, "spairport_network_phymode");
    json!({"ok": true, "ssid": g(&cur, "_name"), "iface": g(&iface, "_name"), "channel": channel,
      "band": band, "width": width,
      "signal": nums.first().copied(), "noise": nums.get(1).copied(),
      "rate": cur.get("spairport_network_rate").and_then(|v| v.as_f64()).unwrap_or(0.0),
      "phy": phy, "phyLabel": phy_label(&phy),
      "card": g(&iface, "spairport_wireless_card_type"), "modes": modes,
      "support7": modes.contains("802.11be") || phy.contains("802.11be"),
      "security": g(&cur, "spairport_security_mode"),
      "country": ({ let c = g(&iface, "spairport_wireless_country_code"); if c.is_empty() { g(&cur, "spairport_network_country_code") } else { c } })})
}
fn collect_objects(obj: &Value, pred: &dyn Fn(&Map<String, Value>) -> bool, out: &mut Vec<Value>) {
    match obj {
        Value::Object(o) => {
            if pred(o) { out.push(obj.clone()); }
            for v in o.values() { collect_objects(v, pred, out); }
        }
        Value::Array(a) => for v in a { collect_objects(v, pred, out); },
        _ => {}
    }
}
fn parse_ethernet(eth: &Value, net: &Value) -> Vec<Value> {
    let mut nets: HashMap<String, Value> = HashMap::new();
    let mut found = Vec::new();
    collect_objects(net, &|o| o.contains_key("interface") && (o.contains_key("hardware") || o.contains_key("MAC")), &mut found);
    for n in found {
        if let Some(dev) = n.get("interface").and_then(|v| v.as_str()) {
            nets.insert(dev.to_string(), json!({"name": n.get("_name").cloned().unwrap_or(json!("")),
              "hardware": n.get("hardware").cloned().unwrap_or(json!("")),
              "mac": n.get("MAC").cloned().unwrap_or(json!("")),
              "ip": n.get("ip").and_then(|v| if v.is_array() { v.get(0).cloned() } else { Some(v.clone()) }).unwrap_or(json!(""))}));
        }
    }
    let mut found = Vec::new();
    collect_objects(eth, &|o| o.contains_key("spethernet_BSD_Device_Name") || o.contains_key("spethernet_Product"), &mut found);
    let g = |o: &Value, k: &str| o.get(k).and_then(|v| v.as_str()).unwrap_or("").to_string();
    let mut list: Vec<Value> = Vec::new();
    for o in found {
        let dev = g(&o, "spethernet_BSD_Device_Name");
        if dev.is_empty() || list.iter().any(|x: &Value| x.get("dev").and_then(|v| v.as_str()) == Some(dev.as_str())) { continue; }
        let net_info = nets.get(&dev).cloned().unwrap_or(json!({}));
        list.push(json!({"dev": dev,
          "name": ({ let n = g(&o, "_name"); if n.is_empty() { net_info.get("name").and_then(|v| v.as_str()).unwrap_or("").to_string() } else { n } }),
          "vendor": g(&o, "spethernet_Vendor"), "product": g(&o, "spethernet_Product"),
          "driver": ({ let d = g(&o, "spethernet_Driver"); if d.is_empty() { g(&o, "spethernet_Driver_Version") } else { d } }),
          "subtype": g(&o, "spethernet_MediaSubtype"), "options": g(&o, "spethernet_MediaOptions"),
          "mac": ({ let m = g(&o, "spethernet_MAC_Address"); if m.is_empty() { net_info.get("mac").and_then(|v| v.as_str()).unwrap_or("").to_string() } else { m } }),
          "ip": net_info.get("ip").cloned().unwrap_or(json!(""))}));
    }
    if list.is_empty() {
        for (dev, n) in &nets {
            let hw = n.get("hardware").and_then(|v| v.as_str()).unwrap_or("");
            let name = n.get("name").and_then(|v| v.as_str()).unwrap_or("");
            if hw.to_lowercase().contains("ethernet") || name.contains("有线") || name.to_lowercase().contains("ethernet") {
                list.push(json!({"dev": dev, "name": name, "vendor": "", "product": "", "driver": "",
                  "subtype": "", "options": "", "mac": n.get("mac").cloned().unwrap_or(json!("")),
                  "ip": n.get("ip").cloned().unwrap_or(json!(""))}));
            }
        }
    }
    list.sort_by_key(|x| {
        let s = format!("{}{}{}", x.get("subtype").and_then(|v| v.as_str()).unwrap_or(""),
            x.get("product").and_then(|v| v.as_str()).unwrap_or(""),
            x.get("options").and_then(|v| v.as_str()).unwrap_or(""));
        let name = x.get("name").and_then(|v| v.as_str()).unwrap_or("");
        -((if s.contains("2500") || s.contains("2.5") { 2 } else { 0 })
            + if name.to_lowercase().contains("ethernet") || name.contains("有线") { 1 } else { 0 })
    });
    list
}
fn parse_traffic(shared: &SharedState, text: &str) -> HashMap<String, Value> {
    let mut raw: HashMap<String, (u64, u64)> = HashMap::new();
    for line in text.lines() {
        let f: Vec<&str> = line.split_whitespace().collect();
        if f.len() < 10 || !f[0].starts_with("en") || !f[0][2..].chars().all(|c| c.is_ascii_digit()) { continue; }
        let (down, up) = (f[6].parse::<u64>().unwrap_or(0), f[9].parse::<u64>().unwrap_or(0));
        let e = raw.entry(f[0].to_string()).or_insert((0, 0));
        if down + up > e.0 + e.1 { *e = (down, up); }
    }
    let now = now_ms();
    let mut out = HashMap::new();
    let mut sh = shared.lock().unwrap();
    for (dev, (down, up)) in raw {
        let (dr, ur) = match sh.traffic_prev.get(&dev) {
            Some((pd, pu, pt)) if now > *pt => {
                let dt = (now - pt) as f64 / 1000.0;
                (down.saturating_sub(*pd) as f64 / dt, up.saturating_sub(*pu) as f64 / dt)
            }
            _ => (0.0, 0.0),
        };
        sh.traffic_prev.insert(dev.clone(), (down, up, now));
        out.insert(dev, json!({"downTotal": down, "upTotal": up, "downRate": dr, "upRate": ur}));
    }
    out
}
fn network_info(shared: &SharedState, force: bool) -> Value {
    if !cfg!(target_os = "macos") {
        return json!({"wifi": {"ok": false, "err": "仅 macOS 显示硬件信息"}, "ethernet": []});
    }
    let base = {
        let sh = shared.lock().unwrap();
        match &sh.net_cache {
            Some((t, v)) if !force && now_ms() - t <= 15000 => Some(v.clone()),
            _ => None,
        }
    };
    let base = match base {
        Some(b) => b,
        None => {
            let air = run_cmd_timeout("/usr/sbin/system_profiler", &["SPAirPortDataType", "-json"], 15);
            let eth = run_cmd_timeout("/usr/sbin/system_profiler", &["SPEthernetDataType", "-json"], 15);
            let net = run_cmd_timeout("/usr/sbin/system_profiler", &["SPNetworkDataType", "-json"], 15);
            let wifi = serde_json::from_str::<Value>(&air).map(|v| parse_wifi(&v))
                .unwrap_or_else(|e| json!({"ok": false, "err": format!("读取 Wi-Fi 失败：{}", e)}));
            let ethernet = parse_ethernet(
                &serde_json::from_str(&eth).unwrap_or(json!({})),
                &serde_json::from_str(&net).unwrap_or(json!({})));
            let b = json!({"wifi": wifi, "ethernet": ethernet});
            shared.lock().unwrap().net_cache = Some((now_ms(), b.clone()));
            b
        }
    };
    let traffic = parse_traffic(shared, &run_cmd_timeout("/usr/sbin/netstat", &["-ibn"], 5));
    let ifconfig_ip = |dev: &str| -> (String, String, bool) {
        let out = run_cmd_timeout("/sbin/ifconfig", &[dev], 5);
        let media = out.lines().find_map(|l| l.trim().strip_prefix("media:")).map(|s| s.trim().to_string()).unwrap_or_default();
        let ip = out.lines().find_map(|l| {
            let t = l.trim();
            t.strip_prefix("inet ").and_then(|r| r.split_whitespace().next()).map(|s| s.to_string())
        }).unwrap_or_default();
        (media, ip, out.contains("status: active"))
    };
    let mut eth_out: Vec<Value> = Vec::new();
    for e in base.get("ethernet").and_then(|v| v.as_array()).cloned().unwrap_or_default() {
        let dev = e.get("dev").and_then(|v| v.as_str()).unwrap_or("").to_string();
        let (media, ip, active) = ifconfig_ip(&dev);
        let mut o = e.as_object().cloned().unwrap_or_default();
        o.insert("media".into(), json!(media));
        o.insert("active".into(), json!(active));
        if !ip.is_empty() { o.insert("ip".into(), json!(ip)); }
        o.insert("traffic".into(), traffic.get(&dev).cloned().unwrap_or(Value::Null));
        eth_out.push(Value::Object(o));
    }
    let mut wifi = base.get("wifi").cloned().unwrap_or(json!({}));
    let iface = wifi.get("iface").and_then(|v| v.as_str()).unwrap_or("").to_string();
    if let Some(o) = wifi.as_object_mut() {
        let ip = if iface.is_empty() { String::new() } else { ifconfig_ip(&iface).1 };
        o.insert("ip".into(), json!(ip));
        o.insert("traffic".into(), traffic.get(&iface).cloned().unwrap_or(Value::Null));
    }
    json!({"wifi": wifi, "ethernet": eth_out})
}

// ---- 桥接分发：通道名/参数/返回与 Electron 版 IPC 一致 ----
fn arg_str(arg: &Value) -> String { crate::ipc::string_arg(arg) } // 类型化参数解析集中在 ipc.rs
fn dispatch(shared: &SharedState, channel: &str, arg: &Value) -> Result<Value, String> {
    if !crate::ipc::known_channel(channel) {
        return Err(format!("未知接口：{}（INVALID_ARG）", channel));
    }
    match channel {
        "client-error" => {
            // 界面错误（invoke 失败/未捕获异常）回传后端，落 error.log + 日志页；截断防刷屏
            let text = if let Some(t) = arg.as_str() { t.to_string() }
                else { arg.get("message").and_then(|v| v.as_str()).unwrap_or("").to_string() };
            let text: String = text.chars().take(2000).collect();
            if !text.trim().is_empty() { push_log(shared, &format!("level=error 界面错误：{}", text)); }
            Ok(json!({"ok": true, "errorLog": error_log_file().to_string_lossy()}))
        }
        "network-info" => Ok(network_info(shared, arg.as_bool().unwrap_or(false))),
        "wifi-info" => Ok(network_info(shared, arg.as_bool().unwrap_or(false)).get("wifi").cloned().unwrap_or(json!({}))),
        "proxy-leftovers" => Ok(scan_proxy_leftovers(shared)),
        "cleanup-proxy-leftovers" => cleanup_proxy_leftovers(shared, arg),
        "state" => {
            // 普通 UI 状态查询：只看当前主用服务（允许 5 秒缓存；关键开关操作会强制刷新）
            let states = system_proxy_states(shared);
            let port = state_port(shared);
            let system_on = proxy_is_ours(&states, port);
            let owner = proxy_owner(&states, port);
            let active_now = active_service_name();
            let running = core_running(shared);
            let mut sh = shared.lock().unwrap();
            let mut out = sh.state.as_object().cloned().unwrap_or_default();
            out.insert("subscriptions".into(), Value::Array(subs(&sh.state).iter().map(sanitize_sub).collect()));
            out.insert("subscription".into(), current_sub(&sh.state).map(|s| sanitize_sub(&s)).unwrap_or(Value::Null));
            out.insert("running".into(), json!(system_on));
            out.insert("systemProxyOn".into(), json!(system_on));
            out.insert("systemProxyOwner".into(), json!(match &owner {
                ProxyOwner::Ours => "ours", ProxyOwner::Off => "off", ProxyOwner::Other(_) => "other", ProxyOwner::Unknown => "unknown" }));
            out.insert("systemProxyOther".into(), json!(match &owner { ProxyOwner::Other(d) => d.clone(), _ => String::new() }));
            out.insert("activeServiceNow".into(), json!(active_now));
            out.insert("coreRunning".into(), json!(running));
            out.insert("runState".into(), sh.run.snapshot(sh.core_pid));
            out.insert("coreStartedAt".into(), json!(sh.core_started_at));
            out.insert("speed".into(), sh.speed.clone());
            let snap = traffic_snapshot(&mut sh);
            out.insert("traffic".into(), snap);
            out.insert("paths".into(), json!({"dataDir": data_dir().to_string_lossy(),
              "stateFile": state_file().to_string_lossy(), "configFile": config_file().to_string_lossy(),
              "trafficLog": traffic_log_file().to_string_lossy(),
              "coreLog": core_log_file().to_string_lossy(),
              "errorLog": error_log_file().to_string_lossy()}));
            Ok(Value::Object(out))
        }
        "import-sub" => {
            let (url, name_in) = if let Some(s) = arg.as_str() { (s.to_string(), String::new()) }
                else { (arg.get("url").and_then(|v| v.as_str()).unwrap_or("").to_string(),
                        arg.get("name").and_then(|v| v.as_str()).unwrap_or("").trim().to_string()) };
            let url = url.trim().to_string();
            if !(url.starts_with("http://") || url.starts_with("https://")) {
                return Err("链接不对，要以 http:// 或 https:// 开头".into());
            }
            let data = download_sub(&url)?;
            let count = data.get("count").and_then(|v| v.as_u64()).unwrap_or(0);
            let msg = {
                let mut sh = shared.lock().unwrap();
                let mut list = subs(&sh.state);
                if let Some(exist) = list.iter_mut().find(|s| s.get("url").and_then(|v| v.as_str()) == Some(url.as_str())) {
                    if let (Some(eo), Some(do_)) = (exist.as_object_mut(), data.as_object()) {
                        for (k, v) in do_ { eo.insert(k.clone(), v.clone()); }
                        if !name_in.is_empty() && !RESERVED.contains(&name_in.as_str()) {
                            eo.insert("name".into(), json!(name_in));
                        }
                    }
                    let name = exist.get("name").and_then(|v| v.as_str()).unwrap_or("").to_string();
                    if let Some(o) = sh.state.as_object_mut() { o.insert("subscriptions".into(), Value::Array(list)); }
                    save_state(&sh.state);
                    format!("订阅「{}」已更新，{} 个节点", name, count)
                } else {
                    let mut name = if name_in.is_empty() { format!("订阅{}", list.len() + 1) } else { name_in };
                    if RESERVED.contains(&name.as_str()) { name.push_str("订阅"); }
                    while list.iter().any(|s| s.get("name").and_then(|v| v.as_str()) == Some(name.as_str())) { name.push('·'); }
                    let mut item = data.as_object().cloned().unwrap_or_default();
                    item.insert("id".into(), json!(format!("sub-{}", now_ms())));
                    item.insert("name".into(), json!(name.clone()));
                    item.insert("url".into(), json!(url));
                    let id = item.get("id").cloned();
                    list.push(Value::Object(item));
                    let total = list.len();
                    if let Some(o) = sh.state.as_object_mut() {
                        o.insert("subscriptions".into(), Value::Array(list));
                        if o.get("currentSubId").map(|v| v.is_null()).unwrap_or(true) {
                            o.insert("currentSubId".into(), id.unwrap_or(Value::Null));
                        }
                    }
                    save_state(&sh.state);
                    format!("已添加订阅「{}」，{} 个节点（共 {} 条订阅）", name, count, total)
                }
            };
            reload_core(shared)?;
            Ok(json!({"count": count, "msg": msg}))
        }
        "switch-sub" => {
            let id = arg_str(arg);
            let name = {
                let mut sh = shared.lock().unwrap();
                let s = subs(&sh.state).into_iter().find(|x| x.get("id").and_then(|v| v.as_str()) == Some(id.as_str()))
                    .ok_or("订阅不存在")?;
                let name = s.get("name").and_then(|v| v.as_str()).unwrap_or("").to_string();
                if let Some(o) = sh.state.as_object_mut() { o.insert("currentSubId".into(), json!(id)); }
                save_state(&sh.state);
                name
            };
            if core_running(shared) {
                core_api("PUT", "/proxies/PROXY", Some(&json!({"name": name})))
                    .map_err(|e| format!("切换订阅失败：内核里没有「{}」分组（节点可能全不支持），先刷新订阅。{}", name, e))?;
            }
            Ok(Value::Null)
        }
        "refresh-sub" => {
            let id = arg_str(arg);
            let (url, name) = {
                let sh = shared.lock().unwrap();
                let s = subs(&sh.state).into_iter().find(|x| x.get("id").and_then(|v| v.as_str()) == Some(id.as_str()))
                    .ok_or("订阅不存在")?;
                (s.get("url").and_then(|v| v.as_str()).unwrap_or("").to_string(),
                 s.get("name").and_then(|v| v.as_str()).unwrap_or("").to_string())
            };
            let data = download_sub(&url)?;
            let count = data.get("count").and_then(|v| v.as_u64()).unwrap_or(0);
            {
                let mut sh = shared.lock().unwrap();
                let mut list = subs(&sh.state);
                if let Some(s) = list.iter_mut().find(|x| x.get("id").and_then(|v| v.as_str()) == Some(id.as_str())) {
                    if let (Some(so), Some(do_)) = (s.as_object_mut(), data.as_object()) {
                        for (k, v) in do_ { so.insert(k.clone(), v.clone()); }
                    }
                }
                if let Some(o) = sh.state.as_object_mut() { o.insert("subscriptions".into(), Value::Array(list)); }
                save_state(&sh.state);
            }
            reload_core(shared)?;
            Ok(json!(format!("订阅「{}」已刷新，{} 个节点", name, count)))
        }
        "delete-sub" => {
            let id = arg_str(arg);
            let (name, remaining) = {
                let mut sh = shared.lock().unwrap();
                let list = subs(&sh.state);
                let s = list.iter().find(|x| x.get("id").and_then(|v| v.as_str()) == Some(id.as_str()))
                    .ok_or("订阅不存在")?.clone();
                let name = s.get("name").and_then(|v| v.as_str()).unwrap_or("").to_string();
                let list: Vec<Value> = list.into_iter().filter(|x| x.get("id").and_then(|v| v.as_str()) != Some(id.as_str())).collect();
                let remaining = list.len();
                if let Some(o) = sh.state.as_object_mut() {
                    o.insert("subscriptions".into(), Value::Array(list.clone()));
                    if o.get("currentSubId").and_then(|v| v.as_str()) == Some(id.as_str()) {
                        o.insert("currentSubId".into(), list.first().and_then(|x| x.get("id")).cloned().unwrap_or(Value::Null));
                    }
                }
                save_state(&sh.state);
                (name, remaining)
            };
            // 内核打开软件就常驻、退出才停：删光订阅只热重载空配置，不杀内核、不动两开关
            reload_core(shared)?;
            Ok(json!(format!("订阅「{}」已删除，还剩 {} 条", name, remaining)))
        }
        "toggle" => Ok(json!(if crate::ipc::bool_arg(arg).unwrap_or(false) { start_all(shared, false)? } else { stop_system_proxy_only(shared) })),
        "toggle-force" => Ok(json!(start_all(shared, true)?)),
        "tun" => {
            let on = crate::ipc::bool_arg(arg).unwrap_or(false);
            push_log(shared, &format!("TUN 开关请求：{}", if on { "开启" } else { "关闭" }));
            if on {
                let has_sub = { let sh = shared.lock().unwrap(); !subs(&sh.state).is_empty() };
                if !shared.lock().unwrap().run.tun_available(has_sub) { require_subscription(shared, "开启 TUN")?; }
            }
            let cur = shared.lock().unwrap().state.get("tun").and_then(|v| v.as_bool()).unwrap_or(false);
            if on == cur && core_running(shared) {
                return Ok(json!(if cur { "TUN 模式已开启" } else { "TUN 模式已关闭" }));
            }
            // 2026-12-24/25 互斥：V2 与 Clash Verge 等不能同时打开。对方正占用系统代理（活端口）或对方 TUN
            // 正在接管流量时，拒绝开启 TUN，不改状态、不热重载、不抢；关 TUN 永远允许（让出）。
            if on {
                if active_service_name_fresh().is_none() {
                    let msg = "TUN 未开启：无法识别当前主用网络服务，未改动 TUN 与系统代理设置".to_string();
                    push_log(shared, &format!("level=warning 开启 TUN 已拒绝：{}", msg));
                    return Err(msg);
                }
                if let Some(other) = foreign_occupancy(shared) {
                    let msg = format!("TUN 未开启：{}。本软件与它互斥、不能同时打开，本次未改动 TUN 与系统代理设置；请先关闭对方的系统代理/TUN（或退出该软件）后再试", other);
                    push_log(shared, &format!("level=warning 开启 TUN 已拒绝：{}", msg));
                    return Err(msg);
                }
            }
            let _busy = proxy_busy_guard(shared);
            // 关 TUN 前先把最后一波连接学完（轮询 1 秒一次，不等下一轮就关会漏掉刚访问的域名）
            if !on && cur && core_running(shared) {
                match core_api("GET", "/connections", None) {
                    Ok(c) => { let conns = c.get("connections").and_then(|v| v.as_array()).cloned().unwrap_or_default();
                               monitor_tun_learn(shared, &conns, true); }
                    Err(e) => push_log(shared, &format!("level=warning 关 TUN 前最后学习失败（已学到的规则不受影响）：{}", e)),
                }
            }
            // 先记下意愿：配置生成的 tun.enable 以此为准。内核没跑时由 ensure_core 按此配置直接拉起。
            { let mut sh = shared.lock().unwrap();
              if let Some(o) = sh.state.as_object_mut() { o.insert("tun".into(), json!(on)); }
              sh.run.tun = on;
              save_state(&sh.state); }
            // TUN 与系统代理独立：只有 TUN 改配置。内核常驻（root 由特权助手启动）时只热重载
            // （同 Clash Verge toggle_tun_mode 只 patch enable_tun_mode），永不杀内核、不动系统代理。
            // 普通内核（未装助手）要开 TUN 才换一次 root 内核；关 TUN 不需要。
            let result: Result<String, String> = (|| {
                if on {
                    let was_running = core_running(shared);
                    let elevated = { let sh = shared.lock().unwrap(); sh.run.tun_hot_reload_only(sh.core_pid) };
                    // 先用旧内核保底：要换 root 内核时先确认管理员授权/助手可用，失败了旧内核仍在跑
                    // （旧写法先 stop_core 再授权，用户取消授权后提示“内核保持运行”与事实不符且期间断代理）
                    if on && cfg!(target_os = "macos") && !elevated {
                        let bin = core_bin(&shared.lock().unwrap().app.clone());
                        if !ensure_tun_helper(shared, &bin)? {
                            return Err("TUN 特权助手不可用，未开启虚拟网卡（当前内核与系统代理未受影响）".into());
                        }
                    }
                    if was_running && !elevated { stop_core(shared); }
                    if !core_running(shared) {
                        // 打开软件就常驻：这里只是没跑时按新配置拉起。start_core_inner 内含 TUN 接管验证，
                        // 验证失败只会回滚 TUN 配置并返回错误，内核保持运行、系统代理不受影响。
                        ensure_core(shared)?;
                    } else {
                        // root 内核常驻：写新配置（tun.enable 已改）+ 热重载，内核/端口/系统代理都不动
                        reload_config_tx(shared)?;
                        let iface = verify_tun_takeover(shared)?;
                        push_log(shared, &format!("TUN 已接管数据包：虚拟网卡 {} 已创建，分流路由走 {}（热重载，内核未重启）", iface, iface));
                    }
                    // 若走 ensure_core 且启动路径验证失败，会把 state.tun 回滚为 false；以实际状态为准
                    let now_tun = shared.lock().unwrap().state.get("tun").and_then(|v| v.as_bool()).unwrap_or(false);
                    if !now_tun {
                        return Err("TUN 内核已启动但未接管数据包（虚拟网卡/分流路由未生效，详情看 core.log）；已回滚 TUN，内核与系统代理保持可用".into());
                    }
                    return Ok("TUN 已开启（临时接管，期间学到的 App 规则会持久保存）".to_string());
                }
                // 关 TUN：内核常驻只热重载 tun.enable=false，永不杀内核、系统代理开关原样不动
                if !core_running(shared) { return Ok("TUN 模式已关闭".to_string()); }
                reload_config_tx(shared)?;
                // 必须确认 mihomo 真把 utun 与分流路由撤掉，不能热重载完就假报成功
                let mut removed = false;
                for _ in 0..20 {
                    let (_, ifc) = run_cmd("/sbin/ifconfig", &[]);
                    let (_, ns) = run_cmd("/usr/sbin/netstat", &["-rn", "-f", "inet"]);
                    let (_, rt) = run_cmd("/sbin/route", &["-n", "get", "8.8.8.8"]);
                    if tun_takeover_iface(&ifc, &ns, &rt).is_none() { removed = true; break; }
                    std::thread::sleep(Duration::from_millis(150));
                }
                if !removed {
                    return Err("TUN 已热重载关闭但虚拟网卡/分流路由 3 秒内未撤掉（详情看 core.log）".into());
                }
                let learned = shared.lock().unwrap().state.get("forcedProxyApps").and_then(|v| v.as_array()).map(|a| a.len()).unwrap_or(0);
                push_log(shared, &format!("TUN 已关闭（热重载，内核常驻未杀，系统代理继续可用；已保留 {} 条学到的 App 规则）", learned));
                Ok(format!("TUN 已关闭，学到的 {} 条 App 规则已保留并生效，系统代理未动", learned))
            })();
            if let Err(e) = result {
                // 只回滚 TUN 开关本身：开失败 => 确保关；关失败 => 恢复开。内核常驻、系统代理绝不动。
                let rollback_to = if on { false } else { true };
                {
                    let mut sh = shared.lock().unwrap();
                    if let Some(o) = sh.state.as_object_mut() { o.insert("tun".into(), json!(rollback_to)); }
                    sh.run.tun = rollback_to;
                    save_state(&sh.state);
                }
                if core_running(shared) { let _ = reload_config_tx(shared); }
                push_log(shared, &format!("level=error TUN {}失败（已回滚 TUN 开关，内核常驻未杀、系统代理未动）：{}", if on { "开启" } else { "关闭" }, e));
                return Err(format!("{}（内核保持运行、系统代理未受影响）", e));
            }
            result.map(|m| json!(m))
        }
        "mode" => {
            let mode = arg_str(arg);
            if !["rule", "global", "direct"].contains(&mode.as_str()) { return Err(format!("模式不对：{}", mode)); }
            { let mut sh = shared.lock().unwrap();
              if let Some(o) = sh.state.as_object_mut() { o.insert("mode".into(), json!(mode)); }
              save_state(&sh.state); }
            if core_running(shared) {
                if mode == "global" { let _ = core_api("PUT", "/proxies/GLOBAL", Some(&json!({"name": "PROXY"}))); }
                core_api("PATCH", "/configs", Some(&json!({"mode": mode})))?;
                apply_selection(shared); // 全局=GLOBAL→PROXY→所选节点；规则/直连同样保留所选
            }
            Ok(json!(format!("模式：{}", match mode.as_str() { "rule" => "规则", "global" => "全局（全部走代理）", _ => "直连" })))
        }
        "proxies" => {
            if core_running(shared) {
                match core_api("GET", "/proxies", None) {
                    // 回包必须真有 proxies 对象才用；解析失败变 {raw} 时绝不能把空表给界面
                    // （订阅有 39 个节点、节点页却提示没订阅），记 error.log 并回静态节点兜底。
                    Ok(p) if p.get("proxies").and_then(|v| v.as_object()).map(|o| !o.is_empty()).unwrap_or(false) => return Ok(p),
                    Ok(_) => push_log(shared, "level=error 内核 /proxies 回包解析失败（无 proxies 对象），已回静态节点兜底，节点不会空"),
                    Err(e) => push_log(shared, &format!("level=error 内核 /proxies 读取失败（{}），已回静态节点兜底", e)),
                }
            }
            let sh = shared.lock().unwrap();
            Ok(static_proxies(&sh.state))
        }
        "select-proxy" => {
            let group = arg.get("group").and_then(|v| v.as_str()).unwrap_or("").to_string();
            let name = arg.get("name").and_then(|v| v.as_str()).unwrap_or("").to_string();
            {
                let mut sh = shared.lock().unwrap();
                let list = subs(&sh.state);
                if let Some(o) = sh.state.as_object_mut() {
                    if group == "PROXY" {
                        o.insert("selectedGroup".into(), json!(name));
                        if let Some(s) = list.iter().find(|x| x.get("name").and_then(|v| v.as_str()) == Some(name.as_str())) {
                            o.insert("currentSubId".into(), s.get("id").cloned().unwrap_or(Value::Null));
                        }
                    } else if list.iter().any(|x| x.get("name").and_then(|v| v.as_str()) == Some(group.as_str())) {
                        o.insert("selectedGroup".into(), json!(group));
                        o.insert("selectedNode".into(), json!(name));
                        if let Some(s) = list.iter().find(|x| x.get("name").and_then(|v| v.as_str()) == Some(group.as_str())) {
                            o.insert("currentSubId".into(), s.get("id").cloned().unwrap_or(Value::Null));
                        }
                    } else if ["全球智能", "香港智能", "AI专用"].contains(&group.as_str()) {
                        // 智能分组内切节点也要落盘：热重载后按此恢复，否则重置回池里第一个节点、查 IP 跟着变
                        o.insert("selectedGroup".into(), json!(group));
                        o.insert("selectedNode".into(), json!(name));
                    }
                }
                save_state(&sh.state);
            }
            if core_running(shared) {
                if group != "PROXY" && subs(&shared.lock().unwrap().state).iter().any(|x| x.get("name").and_then(|v| v.as_str()) == Some(group.as_str())) {
                    let _ = core_api("PUT", "/proxies/PROXY", Some(&json!({"name": group})));
                }
                core_api("PUT", &format!("/proxies/{}", url_encode(&group)), Some(&json!({"name": name})))?;
            }
            Ok(Value::Null)
        }
        "delay" => {
            // 内核未起/端口冲突：直接报真实错误并写 error.log，绝不返回一表 0 把全部节点记成 Timeout 藏掉
            if let Err(e) = ensure_core(shared) {
                let msg = format!("测速失败，内核没起来（{}）；未记 Timeout，节点不会隐藏", e);
                push_log(shared, &format!("level=error {}", msg));
                return Err(msg);
            }
            if let Err(e) = core_api("GET", "/version", None) {
                let msg = format!("测速失败，内核接口无响应（{}）；未记 Timeout，节点不会隐藏", e);
                push_log(shared, &format!("level=error {}", msg));
                return Err(msg);
            }
            let group = arg_str(arg);
            let p = match core_api("GET", "/proxies", None) {
                Ok(v) => v,
                Err(e) => {
                    let msg = format!("测速失败，读不到内核节点表（{}）；未记 Timeout，节点不会隐藏", e);
                    push_log(shared, &format!("level=error {}", msg));
                    return Err(msg);
                }
            };
            let proxies = p.get("proxies").and_then(|v| v.as_object()).cloned().unwrap_or_default();
            let names: Vec<String> = if group == "全部" {
                proxies.values().filter(|x| x.get("all").is_none())
                    .filter_map(|x| x.get("name").and_then(|v| v.as_str()).map(|s| s.to_string()))
                    .filter(|n| !["DIRECT", "REJECT"].contains(&n.as_str())).collect()
            } else if let Some(all) = proxies.get(&group).and_then(|g| g.get("all")).and_then(|v| v.as_array()) {
                all.iter().filter_map(|x| x.as_str().map(|s| s.to_string()))
                    .filter(|n| proxies.get(n).map(|g| g.get("all").is_none()).unwrap_or(true)).collect()
            } else if proxies.contains_key(&group) { vec![group] } else { Vec::new() };
            let total = names.len();
            let (out, infra) = delay_all(names);
            // 内核常驻：测速完不杀内核
            if !infra.is_empty() {
                // 基础设施失败的节点不在结果表里：不写 delay、不进历史判定、不隐藏；真实原因写 error.log
                push_log(shared, &format!("level=error 测速有 {} 个节点因内核/接口问题没测成（未记 Timeout、不会隐藏），首个原因：{}",
                    infra.len(), infra[0]));
                if out.as_object().map(|o| o.is_empty()).unwrap_or(true) && total > 0 {
                    return Err(format!("测速失败：{}（未记 Timeout，节点不会隐藏，详情看 error.log）", infra[0]));
                }
            }
            Ok(out)
        }
        "select-node" => {
            let name = arg_str(arg);
            let p = if core_running(shared) {
                core_api("GET", "/proxies", None).unwrap_or_else(|_| static_proxies(&shared.lock().unwrap().state))
            } else { static_proxies(&shared.lock().unwrap().state) };
            if ["全球智能", "香港智能", "AI专用"].contains(&name.as_str()) {
                let gn = {
                    let mut sh = shared.lock().unwrap();
                    let sel = sh.state.get("selectedGroup").and_then(|v| v.as_str()).unwrap_or("").to_string();
                    let gn = if subs(&sh.state).iter().any(|x| x.get("name").and_then(|v| v.as_str()) == Some(sel.as_str())) { sel }
                        else { current_sub(&sh.state).and_then(|s| s.get("name").and_then(|v| v.as_str()).map(|x| x.to_string()))
                            .unwrap_or_else(|| p.get("proxies").and_then(|x| x.get("PROXY")).and_then(|g| g.get("now")).and_then(|v| v.as_str()).unwrap_or("").to_string()) };
                    if let Some(o) = sh.state.as_object_mut() {
                        o.insert("selectedGroup".into(), json!(gn));
                        o.insert("selectedNode".into(), json!(name));
                    }
                    save_state(&sh.state);
                    gn
                };
                if core_running(shared) {
                    core_api("PUT", &format!("/proxies/{}", url_encode(&gn)), Some(&json!({"name": name})))?;
                    core_api("PUT", "/proxies/PROXY", Some(&json!({"name": gn})))?;
                    core_api("PUT", "/proxies/GLOBAL", Some(&json!({"name": "PROXY"})))?;
                }
                return Ok(Value::Null);
            }
            let sub_names: Vec<String> = { let sh = shared.lock().unwrap();
                subs(&sh.state).iter().filter_map(|s| s.get("name").and_then(|v| v.as_str()).map(|x| x.to_string())).collect() };
            let grp = p.get("proxies").and_then(|v| v.as_object()).and_then(|proxies| {
                proxies.values().find(|g| {
                    let all: Vec<String> = g.get("all").and_then(|v| v.as_array())
                        .map(|a| a.iter().filter_map(|x| x.as_str().map(|s| s.to_string())).collect()).unwrap_or_default();
                    all.contains(&name) && g.get("name").and_then(|v| v.as_str()).map(|n| sub_names.contains(&n.to_string())).unwrap_or(false)
                }).and_then(|g| g.get("name").and_then(|v| v.as_str()).map(|s| s.to_string()))
            }).ok_or("找不到这个节点所属的订阅分组")?;
            {
                let mut sh = shared.lock().unwrap();
                let list = subs(&sh.state);
                if let Some(o) = sh.state.as_object_mut() {
                    o.insert("selectedGroup".into(), json!(grp));
                    o.insert("selectedNode".into(), json!(name));
                    if let Some(s) = list.iter().find(|x| x.get("name").and_then(|v| v.as_str()) == Some(grp.as_str())) {
                        o.insert("currentSubId".into(), s.get("id").cloned().unwrap_or(Value::Null));
                    }
                }
                save_state(&sh.state);
            }
            if core_running(shared) {
                core_api("PUT", &format!("/proxies/{}", url_encode(&grp)), Some(&json!({"name": name})))?;
                core_api("PUT", "/proxies/PROXY", Some(&json!({"name": grp})))?;
                core_api("PUT", "/proxies/GLOBAL", Some(&json!({"name": "PROXY"})))?;
            }
            Ok(Value::Null)
        }
        "speedtest" => {
            let direct = download_test(shared, false);
            let proxy = if core_running(shared) { download_test(shared, true) } else { json!({"ok": false, "err": "先打开上网"}) };
            if proxy.get("ok").and_then(|v| v.as_bool()) == Some(true) {
                shared.lock().unwrap().last_proxy_speed = Some(proxy.clone());
            }
            Ok(json!({"direct": direct, "proxy": proxy}))
        }
        "copy-text" => { clipboard_write(&arg_str(arg))?; Ok(json!(true)) }
        "read-clipboard" => Ok(json!(clipboard_read())),
        "proxy-info" => proxy_info(shared),
        "node-detail" => node_detail(shared, &arg_str(arg)),
        "settings" => settings(shared, arg),
        "geo-update" => { ensure_core(shared)?; core_api("POST", "/configs/geo", None)?; Ok(json!("GeoData 更新已触发")) }
        "save-traffic-log" => {
            let text = arg_str(arg);
            let f = traffic_log_file();
            if let Some(d) = f.parent() { std::fs::create_dir_all(d).map_err(|e| e.to_string())?; }
            std::fs::write(&f, &text).map_err(|e| e.to_string())?;
            Ok(json!({"size": text.len(), "msg": "traffic.log 已保存"}))
        }
        "read-traffic-log" => {
            let f = traffic_log_file();
            let size = std::fs::metadata(&f).map(|m| m.len()).unwrap_or(0);
            let text = std::fs::read_to_string(&f).unwrap_or_default();
            Ok(json!({"size": size, "text": text}))
        }
        "traffic-log-size" => Ok(json!({"size": std::fs::metadata(traffic_log_file()).map(|m| m.len()).unwrap_or(0)})),
        "open-log-dir" => { open_path(&data_dir()); Ok(json!("")) }
        "hide-window" => {
            if let Some(app) = shared.lock().unwrap().app.clone() {
                if let Some(w) = app.get_webview_window("main") { let _ = w.hide(); }
            }
            Ok(json!(true))
        }
        "rules-info" => {
            let sh = shared.lock().unwrap();
            let entries = build_rule_entries(&sh.state);
            let (mut by_target, mut by_type, mut by_source) = (Map::new(), Map::new(), Map::new());
            let mut rules = Vec::new();
            for (i, (rule, source)) in entries.iter().enumerate() {
                let p: Vec<&str> = rule.split(',').collect();
                let ti = if p[p.len() - 1].eq_ignore_ascii_case("no-resolve") { p.len() - 2 } else { p.len() - 1 };
                let target = p[ti].to_uppercase();
                for (map, key) in [(&mut by_target, target.clone()), (&mut by_type, p[0].to_string()), (&mut by_source, source.clone())] {
                    let c = map.get(&key).and_then(|v| v.as_u64()).unwrap_or(0);
                    map.insert(key, json!(c + 1));
                }
                rules.push(json!({"index": i + 1, "rule": rule, "type": p[0],
                  "payload": p[1..ti].join(","), "target": target, "source": source}));
            }
            Ok(json!({"total": rules.len(), "rules": rules, "byTarget": by_target, "byType": by_type,
              "bySource": by_source, "custom": sh.state.get("customRules").cloned().unwrap_or(json!([])),
              "subscription": by_source.get("订阅自带").cloned().unwrap_or(json!(0)),
              "disabledCount": sh.state.get("disabledRules").and_then(|v| v.as_array()).map(|a| a.len()).unwrap_or(0)}))
        }
        "add-rule" => {
            let r = arg_str(arg).trim().to_string();
            let norm = normalize_rule(&r).ok_or("格式不对，照这样写：DOMAIN-SUFFIX,example.com,PROXY")?;
            {
                let mut sh = shared.lock().unwrap();
                let mut disabled: Vec<Value> = sh.state.get("disabledRules").and_then(|v| v.as_array()).cloned().unwrap_or_default();
                disabled.retain(|x| x.as_str() != Some(norm.as_str()));
                let mut custom: Vec<Value> = sh.state.get("customRules").and_then(|v| v.as_array()).cloned().unwrap_or_default();
                if !custom.iter().any(|x| x.as_str() == Some(norm.as_str())) && !build_rules(&sh.state).contains(&norm) {
                    custom.push(json!(norm));
                }
                if let Some(o) = sh.state.as_object_mut() {
                    o.insert("disabledRules".into(), Value::Array(disabled));
                    o.insert("customRules".into(), Value::Array(custom));
                }
                save_state(&sh.state);
            }
            let running = core_running(shared);
            if running {
                reload_config_tx(shared)?;
            }
            push_log(shared, &format!("手动加规则：{}", norm));
            Ok(json!(format!("已加规则 {}{}", norm, if running { "，已生效" } else { "，内核启动后生效" })))
        }
        "delete-rule" => {
            let rule = arg_str(arg);
            {
                let mut sh = shared.lock().unwrap();
                let mut custom: Vec<Value> = sh.state.get("customRules").and_then(|v| v.as_array()).cloned().unwrap_or_default();
                let mut disabled: Vec<Value> = sh.state.get("disabledRules").and_then(|v| v.as_array()).cloned().unwrap_or_default();
                if custom.iter().any(|x| x.as_str() == Some(rule.as_str())) {
                    custom.retain(|x| x.as_str() != Some(rule.as_str()));
                } else if !disabled.iter().any(|x| x.as_str() == Some(rule.as_str())) {
                    disabled.push(json!(rule));
                }
                if let Some(o) = sh.state.as_object_mut() {
                    o.insert("customRules".into(), Value::Array(custom));
                    o.insert("disabledRules".into(), Value::Array(disabled));
                }
                save_state(&sh.state);
            }
            if core_running(shared) {
                reload_config_tx(shared)?;
            }
            push_log(shared, &format!("删除规则：{}", rule));
            Ok(json!(format!("已删规则 {}", rule)))
        }
        "restore-rules" => {
            let n = { let mut sh = shared.lock().unwrap();
                let n = sh.state.get("disabledRules").and_then(|v| v.as_array()).map(|a| a.len()).unwrap_or(0);
                if let Some(o) = sh.state.as_object_mut() { o.insert("disabledRules".into(), json!([])); }
                save_state(&sh.state); n };
            if core_running(shared) {
                reload_config_tx(shared)?;
            }
            Ok(json!(format!("已恢复 {} 条被删的规则", n)))
        }
        "logs" => {
            let f = core_log_file();
            let mut lines: Vec<String> = Vec::new();
            if let Ok(mut fh) = std::fs::File::open(&f) {
                let size = fh.metadata().map(|m| m.len()).unwrap_or(0);
                let len = size.min(1024 * 1024);
                use std::io::{Seek, SeekFrom};
                let _ = fh.seek(SeekFrom::Start(size - len));
                let mut buf = vec![0u8; len as usize];
                let _ = fh.read_exact(&mut buf);
                lines = String::from_utf8_lossy(&buf).lines().filter(|l| !l.is_empty())
                    .map(|s| s.to_string()).collect();
                if lines.len() > 3000 { lines = lines.split_off(lines.len() - 3000); }
            }
            let mut counts = Map::new();
            let logs: Vec<Value> = lines.iter().map(|line| {
                let lv = log_level_of(line);
                let c = counts.get(&lv).and_then(|v| v.as_u64()).unwrap_or(0);
                counts.insert(lv.clone(), json!(c + 1));
                json!({"level": lv, "line": line})
            }).collect();
            let log_level = shared.lock().unwrap().state.get("logLevel").cloned().unwrap_or(json!("warning"));
            Ok(json!({"logs": logs, "counts": counts, "logLevel": log_level,
              "errorLog": error_log_file().to_string_lossy(),
              "errorLogSize": std::fs::metadata(error_log_file()).map(|m| m.len()).unwrap_or(0)}))
        }
        "get-global-extend" => {
            let sh = shared.lock().unwrap();
            let key = if arg_str(arg) == "script" { "globalScript" } else { "globalMerge" };
            Ok(json!(sh.state.get(key).and_then(|v| v.as_str()).unwrap_or("")))
        }
        "save-global-extend" => {
            let kind = arg.get("kind").and_then(|v| v.as_str()).unwrap_or("");
            let text = arg.get("text").and_then(|v| v.as_str()).unwrap_or("").to_string();
            { let mut sh = shared.lock().unwrap();
              if let Some(o) = sh.state.as_object_mut() {
                  o.insert(if kind == "script" { "globalScript".into() } else { "globalMerge".into() }, json!(text));
              }
              save_state(&sh.state); }
            reload_core(shared)?;
            Ok(json!("已保存"))
        }
        "clear-logs" => {
            shared.lock().unwrap().logs.clear();
            let _ = std::fs::write(core_log_file(), "");
            Ok(json!("日志已清空"))
        }
        "reorder-subs" => {
            let ids: Vec<String> = arg.as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(|s| s.to_string())).collect()).unwrap_or_default();
            let mut sh = shared.lock().unwrap();
            let mut list = subs(&sh.state);
            list.sort_by_key(|s| ids.iter().position(|id| Some(id.as_str()) == s.get("id").and_then(|v| v.as_str())).unwrap_or(usize::MAX));
            if let Some(o) = sh.state.as_object_mut() { o.insert("subscriptions".into(), Value::Array(list)); }
            save_state(&sh.state);
            Ok(json!("订阅顺序已保存"))
        }
        "rename-sub" => {
            let id = arg.get("id").and_then(|v| v.as_str()).unwrap_or("").to_string();
            let name = arg.get("name").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
            if name.is_empty() { return Err("名字不能为空".into()); }
            if RESERVED.contains(&name.as_str()) { return Err("这个名字和内置分组（全球智能/香港智能/AI专用等）冲突，换一个".into()); }
            {
                let mut sh = shared.lock().unwrap();
                let mut list = subs(&sh.state);
                if list.iter().any(|x| x.get("id").and_then(|v| v.as_str()) != Some(id.as_str())
                    && x.get("name").and_then(|v| v.as_str()) == Some(name.as_str())) {
                    return Err("已有同名订阅".into());
                }
                let old_name = list.iter().find(|x| x.get("id").and_then(|v| v.as_str()) == Some(id.as_str()))
                    .ok_or("订阅不存在")?.get("name").and_then(|v| v.as_str()).unwrap_or("").to_string();
                for s in list.iter_mut() {
                    if s.get("id").and_then(|v| v.as_str()) == Some(id.as_str()) {
                        if let Some(o) = s.as_object_mut() { o.insert("name".into(), json!(name)); }
                    }
                }
                if let Some(o) = sh.state.as_object_mut() {
                    o.insert("subscriptions".into(), Value::Array(list));
                    if o.get("selectedGroup").and_then(|v| v.as_str()) == Some(old_name.as_str()) {
                        o.insert("selectedGroup".into(), json!(name));
                    }
                    let prefix = format!("[{}] ", old_name);
                    if let Some(node) = o.get("selectedNode").and_then(|v| v.as_str()).map(|s| s.to_string()) {
                        if node.starts_with(&prefix) {
                            o.insert("selectedNode".into(), json!(format!("[{}] {}", name, &node[prefix.len()..])));
                        }
                    }
                }
                save_state(&sh.state);
            }
            reload_core(shared)?;
            Ok(Value::Null)
        }
        "get-sub-url" => {
            let sh = shared.lock().unwrap();
            Ok(json!(subs(&sh.state).into_iter().find(|x| x.get("id").and_then(|v| v.as_str()) == Some(arg_str(arg).as_str()))
                .and_then(|s| s.get("url").and_then(|v| v.as_str()).map(|x| x.to_string())).unwrap_or_default()))
        }
        "get-sub-profile" => {
            let sh = shared.lock().unwrap();
            Ok(json!(subs(&sh.state).into_iter().find(|x| x.get("id").and_then(|v| v.as_str()) == Some(arg_str(arg).as_str()))
                .and_then(|s| s.get("raw").and_then(|v| v.as_str()).map(|x| x.to_string())).unwrap_or_default()))
        }
        "save-sub-profile" => {
            let id = arg.get("id").and_then(|v| v.as_str()).unwrap_or("").to_string();
            let text = arg.get("text").and_then(|v| v.as_str()).unwrap_or("").to_string();
            let doc = parse_yaml(&text).ok_or("配置文件里没有 proxies 节点，没保存")?;
            let proxies = doc.get("proxies").and_then(|v| v.as_array()).cloned().unwrap_or_default();
            if proxies.is_empty() { return Err("配置文件里没有 proxies 节点，没保存".into()); }
            {
                let mut sh = shared.lock().unwrap();
                let mut list = subs(&sh.state);
                let s = list.iter_mut().find(|x| x.get("id").and_then(|v| v.as_str()) == Some(id.as_str()))
                    .ok_or("订阅不存在")?;
                if let Some(o) = s.as_object_mut() {
                    o.insert("raw".into(), json!(text));
                    o.insert("count".into(), json!(proxies.len()));
                    o.insert("types".into(), count_types(&proxies));
                }
                if let Some(o) = sh.state.as_object_mut() { o.insert("subscriptions".into(), Value::Array(list)); }
                save_state(&sh.state);
            }
            reload_core(shared)?;
            Ok(json!("订阅配置文件已保存并热更新"))
        }
        "get-kernel-config" => {
            let sh = shared.lock().unwrap();
            let mut infra = infra_config(&sh.state);
            if let Some(m) = sh.state.get("globalMerge").and_then(|v| v.as_str()).and_then(parse_yaml) {
                if let (Some(io), Some(mo)) = (infra.as_object_mut(), m.as_object()) {
                    for (k, v) in mo {
                        if !["proxies", "proxy-groups", "rules", "secret"].contains(&k.as_str()) {
                            io.insert(k.clone(), v.clone());
                        }
                    }
                }
            }
            if let Some(ov) = sh.state.get("kernelConfigOverride").and_then(|v| v.as_object()) {
                if let Some(io) = infra.as_object_mut() {
                    for (k, v) in ov { io.insert(k.clone(), v.clone()); }
                }
            }
            Ok(json!(format!("# 内核基础设施配置：节点/分组/规则由订阅生成，不在此显示、不可在此修改\n{}", to_yaml(&infra))))
        }
        "save-kernel-config" => save_kernel_config(shared, &arg_str(arg)),
        "version" => {
            if core_running(shared) {
                if let Ok(v) = core_api("GET", "/version", None) { return Ok(v); }
            }
            let has = { let sh = shared.lock().unwrap(); !subs(&sh.state).is_empty() };
            Ok(json!({"version": if has { "内核启动中（打包 v1.19.35）" } else { "未导入订阅（打包 v1.19.35）" }}))
        }
        other => Err(format!("未知接口：{}", other)),
    }
}
fn normalize_rule(r: &str) -> Option<String> {
    let parts: Vec<&str> = r.split(',').map(|x| x.trim()).collect();
    let types = ["DOMAIN","DOMAIN-SUFFIX","DOMAIN-KEYWORD","IP-CIDR","IP-CIDR6","GEOIP","GEOSITE","PROCESS-NAME","MATCH"];
    if parts.len() < 2 || !types.contains(&parts[0].to_uppercase().as_str()) { return None; }
    let ty = parts[0].to_uppercase();
    if ty == "MATCH" {
        if parts.len() != 2 || !["PROXY","DIRECT","REJECT"].contains(&parts[1].to_uppercase().as_str()) { return None; }
        return Some(format!("MATCH,{}", parts[1].to_uppercase()));
    }
    if parts.len() < 3 || parts[1].is_empty() { return None; }
    let target = parts[2].to_uppercase();
    if !["PROXY","DIRECT","REJECT"].contains(&target.as_str()) { return None; }
    let no_resolve = parts.len() > 3 && parts[3].eq_ignore_ascii_case("no-resolve");
    if parts.len() > 4 || (parts.len() == 4 && !no_resolve) { return None; }
    Some(format!("{},{},{}{}", ty, parts[1], target, if no_resolve { ",no-resolve" } else { "" }))
}
fn node_detail(shared: &SharedState, name: &str) -> Result<Value, String> {
    let mut target = name.trim().to_string();
    if core_running(shared) {
        if let Ok(p) = core_api("GET", "/proxies", None) {
            for _ in 0..5 {
                match p.get("proxies").and_then(|x| x.get(&target)).and_then(|g| g.get("now")).and_then(|v| v.as_str()) {
                    Some(n) if n != target => target = n.to_string(),
                    _ => break,
                }
            }
        }
    }
    let bare = strip_sub_prefix(&target);
    let list = { let sh = shared.lock().unwrap(); subs(&sh.state) };
    for sub in list {
        let doc = match parse_subscription(&sub) { Some(d) => d, None => continue };
        let n = doc.get("proxies").and_then(|v| v.as_array()).cloned().unwrap_or_default()
            .into_iter().find(|x| x.get("name").and_then(|v| v.as_str()).map(|s| s.trim()) == Some(bare.trim()));
        let n = match n { Some(n) => n, None => continue };
        let ty = normalize_type(n.get("type").and_then(|v| v.as_str()).unwrap_or(""));
        let uuid = n.get("uuid").and_then(|v| v.as_str()).unwrap_or("").to_string();
        let reality = n.get("reality-opts").is_some() || n.get("reality").is_some();
        let tls = n.get("tls").and_then(|v| v.as_bool()).unwrap_or(false)
            || ["trojan", "hysteria2", "tuic", "anytls"].contains(&ty.as_str());
        let cipher = n.get("cipher").and_then(|v| v.as_str()).unwrap_or("").to_string();
        let mut enc: Vec<String> = Vec::new();
        if reality { enc.push("Reality".into()); }
        if n.get("flow").and_then(|v| v.as_str()).map(|s| !s.is_empty()).unwrap_or(false) { enc.push("Vision".into()); }
        if !cipher.is_empty() && cipher != "none" { enc.push(cipher.clone()); }
        if enc.is_empty() {
            enc.push(if ty == "wireguard" { "Noise".into() } else if tls { "TLS".into() }
                else if ty == "vless" { "none（靠 TLS/Reality）".into() } else { "无".into() });
        } else if tls && !reality && ty != "ss" { enc.push("TLS".into()); }
        enc.dedup();
        let (cred_label, cred_value) = if !uuid.is_empty() {
            ("UUID", format!("{}…{}", uuid.chars().take(4).collect::<String>(), uuid.chars().rev().take(4).collect::<String>().chars().rev().collect::<String>()))
        } else if n.get("password").is_some() { ("密码", "已设置（不显示）".into()) }
        else if n.get("private-key").is_some() { ("私钥", "已设置（不显示）".into()) }
        else if n.get("username").is_some() { ("账号", "已设置（不显示）".into()) }
        else { ("凭据", "订阅里没写".into()) };
        return Ok(json!({"server": n.get("server").cloned().unwrap_or(json!("")),
          "port": n.get("port").cloned().unwrap_or(json!("")),
          "type": n.get("type").and_then(|v| v.as_str()).unwrap_or("").to_uppercase(),
          "cipher": cipher, "flow": n.get("flow").cloned().unwrap_or(json!("")),
          "network": n.get("network").cloned().unwrap_or(json!("")),
          "reality": reality, "tls": tls,
          "udp": n.get("udp").and_then(|v| v.as_bool()).unwrap_or(true),
          "encryption": enc.join(" · "), "credLabel": cred_label, "credValue": cred_value,
          "uuidMasked": if uuid.is_empty() { String::new() } else { format!("{}…{}", uuid.chars().take(4).collect::<String>(), uuid.chars().rev().take(4).collect::<String>().chars().rev().collect::<String>()) }}));
    }
    push_log(shared, &format!("level=warning 节点详情没找到：{}（订阅原文里没有同名节点）", target));
    Ok(Value::Null)
}
fn settings(shared: &SharedState, s: &Value) -> Result<Value, String> {
    let mut port_changed = false;
    let mut need_reload_config = false;
    {
        let mut sh = shared.lock().unwrap();
        let mut st = sh.state.clone();
        if let Some(o) = st.as_object_mut() {
            if let Some(p) = s.get("port") {
                if !p.is_null() && p.as_u64().unwrap_or(0) > 0 {
                    let n = validate_port(p)?;
                    port_changed = n as u64 != o.get("port").and_then(|v| v.as_u64()).unwrap_or(0);
                    o.insert("port".into(), json!(n));
                }
            }
            if let Some(a) = s.get("autostart").and_then(|v| v.as_bool()) {
                o.insert("autostart".into(), json!(a));
                set_autostart(a);
            }
            if let Some(l) = s.get("logLevel").and_then(|v| v.as_str()) {
                if ["debug","info","warning","error"].contains(&l) {
                    o.insert("logLevel".into(), json!(l)); need_reload_config = true;
                }
            }
            if let Some(a) = s.get("allowLan").and_then(|v| v.as_bool()) {
                o.insert("allowLan".into(), json!(a)); need_reload_config = true;
            }
            if let Some(d) = s.get("dnsOverride").and_then(|v| v.as_str()) {
                let d = d.trim();
                let is_ip = d.split('.').count() == 4 && d.split('.').all(|p| p.parse::<u8>().is_ok());
                if !d.is_empty() && !(d.starts_with("http://") || d.starts_with("https://") || is_ip) {
                    return Err("DNS 要填 DoH 地址（https://…/dns-query）或 DNS 服务器 IP".into());
                }
                o.insert("dnsOverride".into(), json!(d)); need_reload_config = true;
            }
            if let Some(v) = s.get("ipv6").and_then(|v| v.as_bool()) {
                o.insert("ipv6".into(), json!(v)); need_reload_config = true;
            }
        }
        sh.state = st;
        save_state(&sh.state);
    }
    if port_changed && core_running(shared) {
        let _busy = proxy_busy_guard(shared);
        let was_active = shared.lock().unwrap().run.desired_proxy();
        // 端口变化：先按旧租约释放旧端口的系统代理，再热重载新端口，最后按新端口重新接管主用服务
        if was_active { let _ = set_system_proxy(shared, false); }
        if let Err(e) = reload_core(shared) {
            let msg = format!("端口切换后内核重载失败，系统代理已释放未自动恢复：{}", e);
            { let mut sh = shared.lock().unwrap(); sh.run.mark_proxy_failed(msg.clone()); sh.proxy_cache = None; }
            set_terminal_env(shared, false);
            push_log(shared, &format!("level=error {}", msg));
            return Err(msg);
        }
        if was_active {
            reapply_system_proxy(shared)?;
            set_terminal_env(shared, true);
        }
        return Ok(json!(format!("设置已保存，端口已切换到 {} 并生效", state_port(shared))));
    }
    if need_reload_config && core_running(shared) {
        let _ = reload_config_tx(shared);
    }
    Ok(json!("设置已保存"))
}
fn save_kernel_config(shared: &SharedState, text: &str) -> Result<Value, String> {
    let doc = parse_yaml(text).filter(|v| v.is_object()).ok_or("YAML 格式不对，没保存")?;
    let mut over = doc.as_object().cloned().unwrap_or_default();
    for k in ["proxies", "proxy-groups", "rules", "proxy-providers", "rule-providers", "secret"] { over.remove(k); }
    if let Some(p) = over.get("mixed-port").cloned() {
        over.insert("mixed-port".into(), json!(validate_port(&p)?));
    }
    let (prev_port, prev_tun) = {
        let mut sh = shared.lock().unwrap();
        let prev_port = sh.state.get("port").and_then(|v| v.as_u64()).unwrap_or(MIXED_PORT as u64);
        let prev_tun = sh.state.get("tun").and_then(|v| v.as_bool()).unwrap_or(false);
        // 基础设施字段由应用统一生成：external-controller/secret/listeners 等若被改（不是原值）一律拒绝保存，
        // 防止把控制口改掉让全部 IPC/轮询/测速失联，或加冲突 listener；原值则静默剔除不写入 override
        let mut cur = infra_config(&sh.state);
        if let Some(m) = sh.state.get("globalMerge").and_then(|v| v.as_str()).and_then(parse_yaml) {
            if let (Some(co), Some(mo)) = (cur.as_object_mut(), m.as_object()) {
                for (k, v) in mo { if !["proxies", "proxy-groups", "rules", "secret"].contains(&k.as_str()) { co.insert(k.clone(), v.clone()); } }
            }
        }
        for k in ["external-controller", "external-controller-tls", "external-controller-unix", "external-ui", "external-ui-url", "external-ui-name", "listeners"] {
            if let Some(nv) = over.get(k) {
                let cv = cur.get(k).cloned().unwrap_or(Value::Null);
                if *nv != cv { return Err(format!("内核配置里的 {} 由应用统一管理，不能修改（未保存）", k)); }
            }
            over.remove(k);
        }
        if let Some(nv) = over.get("tun").and_then(|t| t.get("enable")).and_then(|v| v.as_bool()) {
            if nv != prev_tun {
                // TUN 开关必须走首页同款带接管验证/回滚的路径，配置文件直改 enable 不校验 utun/分流路由
                return Err("TUN 开关请用首页「TUN 模式」切换（带虚拟网卡接管验证与失败回滚），配置文件里改 tun.enable 未保存".into());
            }
        }
        if let Some(o) = sh.state.as_object_mut() {
            o.insert("kernelConfigOverride".into(), Value::Object(over.clone()));
            if let Some(p) = over.get("mixed-port").and_then(|v| v.as_u64()) { o.insert("port".into(), json!(p)); }
            if let Some(t) = over.get("tun").and_then(|t| t.get("enable")).and_then(|v| v.as_bool()) { o.insert("tun".into(), json!(t)); }
            if let Some(m) = over.get("mode").and_then(|v| v.as_str()) {
                if ["rule","global","direct"].contains(&m) { o.insert("mode".into(), json!(m)); }
            }
            if let Some(a) = over.get("allow-lan").and_then(|v| v.as_bool()) { o.insert("allowLan".into(), json!(a)); }
            if let Some(v) = over.get("ipv6").and_then(|v| v.as_bool()) { o.insert("ipv6".into(), json!(v)); }
        }
        if let Some(t) = over.get("tun").and_then(|t| t.get("enable")).and_then(|v| v.as_bool()) { sh.run.tun = t; }
        save_state(&sh.state);
        (prev_port, prev_tun)
    };
    let (new_port, new_tun) = { let sh = shared.lock().unwrap();
        (sh.state.get("port").and_then(|v| v.as_u64()).unwrap_or(MIXED_PORT as u64),
         sh.state.get("tun").and_then(|v| v.as_bool()).unwrap_or(false)) };
    if core_running(shared) && (new_port != prev_port || new_tun != prev_tun) {
        let _busy = proxy_busy_guard(shared);
        let was_active = shared.lock().unwrap().run.desired_proxy();
        if new_port != prev_port && was_active { let _ = set_system_proxy(shared, false); }
        if let Err(e) = reload_core(shared) {
            let msg = format!("端口/TUN 变化后内核重载失败，系统代理已释放未自动恢复：{}", e);
            { let mut sh = shared.lock().unwrap(); sh.run.mark_proxy_failed(msg.clone()); sh.proxy_cache = None; }
            set_terminal_env(shared, false);
            push_log(shared, &format!("level=error {}", msg));
            return Err(msg);
        }
        if was_active {
            reapply_system_proxy(shared)?;
            set_terminal_env(shared, true);
        }
        push_log(shared, "内核配置文件已保存，端口/TUN 变化已重启内核生效");
    } else if core_running(shared) {
        reload_config_tx(shared)?;
        push_log(shared, "内核配置文件已保存并热更新");
    } else {
        let (has, active) = { let sh = shared.lock().unwrap(); (!subs(&sh.state).is_empty(), sh.run.desired_proxy() || sh.state.get("tun").and_then(|v| v.as_bool()).unwrap_or(false)) };
        if has && active {
            if let Err(e) = ensure_core(shared) { push_log(shared, &format!("level=error 内核启动失败：{}", e)); }
        }
    }
    Ok(json!("内核配置文件已保存并热更新（节点/分组/规则仍由订阅生成）"))
}
fn set_autostart(on: bool) {
    #[cfg(target_os = "macos")]
    {
        let dir = home_dir().join("Library/LaunchAgents");
        let plist = dir.join("com.guoyuan.vueclashmimo.v2.plist");
        if on {
            let _ = std::fs::create_dir_all(&dir);
            let exe = std::env::current_exe().map(|p| p.to_string_lossy().to_string()).unwrap_or_default();
            let _ = std::fs::write(&plist, format!(
                "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n<plist version=\"1.0\"><dict><key>Label</key><string>com.guoyuan.vueclashmimo.v2</string><key>ProgramArguments</key><array><string>{}</string></array><key>RunAtLoad</key><true/></dict></plist>\n", exe));
        } else {
            let _ = std::fs::remove_file(&plist);
        }
    }
}
fn clipboard_write(text: &str) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    let mut cmd = Command::new("pbcopy");
    #[cfg(target_os = "linux")]
    let mut cmd = Command::new("xclip");
    #[cfg(target_os = "linux")]
    cmd.args(["-selection", "clipboard"]);
    #[cfg(target_os = "windows")]
    let mut cmd = Command::new("clip");
    let mut child = cmd.stdin(Stdio::piped()).spawn().map_err(|e| format!("复制失败：{}", e))?;
    if let Some(mut stdin) = child.stdin.take() { let _ = stdin.write_all(text.as_bytes()); }
    child.wait().map_err(|e| e.to_string())?;
    Ok(())
}
fn clipboard_read() -> String {
    #[cfg(target_os = "macos")]
    { run_cmd("pbpaste", &[]).1 }
    #[cfg(target_os = "linux")]
    { run_cmd("xclip", &["-selection", "clipboard", "-o"]).1 }
    #[cfg(target_os = "windows")]
    { run_cmd("powershell", &["-command", "Get-Clipboard"]).1 }
    #[cfg(not(any(target_os = "macos", target_os = "linux", target_os = "windows")))]
    { String::new() }
}
fn open_path(path: &Path) {
    #[cfg(target_os = "macos")]
    let spawned = Command::new("open").arg(path).spawn();
    #[cfg(target_os = "linux")]
    let spawned = Command::new("xdg-open").arg(path).spawn();
    #[cfg(target_os = "windows")]
    let spawned = Command::new("explorer").arg(path).spawn();
    #[cfg(not(any(target_os = "macos", target_os = "linux", target_os = "windows")))]
    let spawned: std::io::Result<std::process::Child> = Err(std::io::Error::new(std::io::ErrorKind::Unsupported, "unsupported platform"));
    // 子进程必须 wait 回收，否则每次打开目录/日志都留一个僵尸进程；
    // spawn 失败（open 不存在等）就静默丢弃，不拖垮调用方
    if let Ok(mut child) = spawned {
        let _ = std::thread::spawn(move || { let _ = child.wait(); });
    }
}


// ---- 界面热更新（不用打包）----
// Tauri 包内界面是编译时嵌进去的，改 App.vue 原本必须重新打包。热更新做法与 V1 一致：
// Rust 起一个只绑 127.0.0.1:46619 的静态服务器托管数据目录的 renderer-dist，
// 窗口导航到 http://127.0.0.1:46619/ 加载界面；2 秒轮询 index.html 内容哈希，
// 同步了新构建就自动刷新。改界面只需同步 renderer-dist 到
// ~/Library/Application Support/VueClashMimoV2/renderer-dist/，不用打包、不用重启。
// 绝不读 ~/Desktop：桌面是 macOS TCC 保护目录，未签名/adhoc 签名每次打包
// 身份都变，每次启动读桌面都会弹「访问桌面文件夹」权限框（2026-12-22 用户反馈）。
// 数据目录不在 TCC 保护范围，启动不弹框。热更新目录不存在/服务器起不来时
// 退回包内界面，不影响使用。IPC 权限由
// capabilities/default.json 的 remote urls 放行这个本地 origin。
fn hot_dist_dir() -> PathBuf {
    if let Ok(d) = std::env::var("VUECLASHMIMO_V2_RENDERER") { if !d.is_empty() { return PathBuf::from(d); } }
    data_dir().join("renderer-dist")
}
fn hot_sig(index: &Path) -> String {
    // 按内容哈希判变化，不看 mtime：同步工具 touch/重写相同内容不触发整页重载（首页闪烁根源之一）
    match std::fs::read(index) {
        Ok(bytes) => {
            let mut hash: u64 = 0xcbf29ce484222325;
            for b in &bytes { hash ^= *b as u64; hash = hash.wrapping_mul(0x100000001b3); }
            format!("{}:{:016x}", bytes.len(), hash)
        }
        Err(_) => String::new(),
    }
}
fn hot_mime(path: &Path) -> &'static str {
    match path.extension().and_then(|e| e.to_str()).unwrap_or("") {
        "html" => "text/html; charset=utf-8",
        "js" | "mjs" => "text/javascript; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "json" => "application/json; charset=utf-8",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "svg" => "image/svg+xml",
        "ico" => "image/x-icon",
        "woff2" => "font/woff2",
        "woff" => "font/woff",
        _ => "application/octet-stream",
    }
}
// 把请求路径解析到 dist 目录内：解 %XX、拒绝 .. 穿越，目录落到 index.html
fn hot_resolve(dist: &Path, raw_path: &str) -> Option<PathBuf> {
    let path = raw_path.split(['?', '#']).next().unwrap_or("/");
    let bytes = path.as_bytes();
    let mut decoded: Vec<u8> = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            let hex = std::str::from_utf8(&bytes[i + 1..i + 3]).ok()?;
            decoded.push(u8::from_str_radix(hex, 16).ok()?);
            i += 3;
        } else { decoded.push(bytes[i]); i += 1; }
    }
    let decoded = String::from_utf8(decoded).ok()?;
    let mut out = dist.to_path_buf();
    for part in decoded.split('/') {
        if part.is_empty() || part == "." { continue; }
        if part == ".." || part.contains('\\') { return None; }
        out.push(part);
    }
    // 根路径/目录路径一律落到 index.html：不能只靠 out.is_dir() 判断，
    // 目录不存在或刚被替换时 is_dir 为 false，会把目录本身当文件去读导致 404
    if out.is_dir() || decoded.ends_with('/') { out.push("index.html"); }
    Some(out)
}
// 热更新服务器连接上限 + 读行长度上限（2026-12-23 扫描修复）：旧版每连接无限起线程、read_line 不设上限，
// 本机恶意进程可开大量连接或发无换行超长行耗内存/线程栈；现限制并发 16、单行/头各 2KB、写超时 5 秒
static HOT_CONNS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
struct HotConnGuard;
impl Drop for HotConnGuard { fn drop(&mut self) { HOT_CONNS.fetch_sub(1, Ordering::SeqCst); } }
fn read_line_limited<R: BufRead>(r: &mut R, max: usize) -> Option<String> {
    let mut buf: Vec<u8> = Vec::new();
    loop {
        let avail = match r.fill_buf() { Ok(b) => b, Err(_) => return None };
        if avail.is_empty() { if buf.is_empty() { return None; } break; }
        if let Some(pos) = avail.iter().position(|&b| b == b'\n') {
            if buf.len() + pos + 1 > max { return None; }
            buf.extend_from_slice(&avail[..=pos]);
            r.consume(pos + 1);
            break;
        }
        if buf.len() + avail.len() > max { return None; }
        let n = avail.len();
        buf.extend_from_slice(avail);
        r.consume(n);
    }
    Some(String::from_utf8_lossy(&buf).into_owned())
}
fn serve_hot_conn(mut stream: std::net::TcpStream, dist: &Path) {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(5)));
    let mut reader = BufReader::new(match stream.try_clone() { Ok(s) => s, Err(_) => return });
    let line = match read_line_limited(&mut reader, 2048) { Some(l) => l, None => return };
    let mut host_ok = false;
    let mut header_bytes = 0usize;
    loop {
        let h = match read_line_limited(&mut reader, 2048) { Some(h) => h, None => return };
        let t = h.trim();
        if t.is_empty() { break; }
        header_bytes += h.len();
        if header_bytes > 8192 { return; }
        if t.to_lowercase().starts_with("host:") {
            let v = t[5..].trim();
            host_ok = v == format!("127.0.0.1:{}", HOT_PORT) || v == format!("localhost:{}", HOT_PORT);
        }
    }
    let parts: Vec<&str> = line.split_whitespace().collect();
    let (method, raw_path) = if parts.len() >= 2 { (parts[0], parts[1]) } else { ("", "/") };
    let reply = |stream: &mut std::net::TcpStream, code: &str, mime: &str, body: &[u8]| {
        let head = format!("HTTP/1.1 {}\r\nContent-Type: {}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n",
            code, mime, body.len());
        let _ = stream.write_all(head.as_bytes());
        if method != "HEAD" { let _ = stream.write_all(body); }
        let _ = stream.flush();
    };
    if !host_ok { reply(&mut stream, "403 Forbidden", "text/plain", b"forbidden"); return; }
    if method != "GET" && method != "HEAD" { reply(&mut stream, "405 Method Not Allowed", "text/plain", b"method"); return; }
    // 词法检查之后再做真实路径校验：dist 目录内的符号链接若指向目录外（如 state.json），
    // canonicalize 后不在 root 下，一律拒绝；单文件上限 64MB，防超大文件整读进内存
    match hot_resolve(dist, raw_path).and_then(|f| {
        let root = std::fs::canonicalize(dist).ok()?;
        let target = std::fs::canonicalize(&f).ok()?;
        if !target.starts_with(&root) { return None; }
        let meta = std::fs::metadata(&target).ok()?;
        if !meta.is_file() || meta.len() > 64 * 1024 * 1024 { return None; }
        std::fs::read(&target).ok().map(|b| (target, b))
    }) {
        Some((f, body)) => reply(&mut stream, "200 OK", hot_mime(&f), &body),
        None => reply(&mut stream, "404 Not Found", "text/plain", b"not found"),
    }
}
fn start_hot_update(shared: &SharedState, app: &AppHandle) {
    let dist = hot_dist_dir();
    let index = dist.join("index.html");
    if !index.is_file() {
        push_log(shared, &format!("界面热更新：数据目录 {} 不存在，使用包内界面（同步 renderer-dist 到数据目录后重启即热更新，不读桌面、不弹桌面权限）", index.display()));
        return;
    }
    let listener = match std::net::TcpListener::bind(("127.0.0.1", HOT_PORT)) {
        Ok(l) => l,
        Err(e) => {
            push_log(shared, &format!("level=error 界面热更新服务器 127.0.0.1:{} 启动失败（{}），使用包内界面", HOT_PORT, e));
            return;
        }
    };
    let dist_srv = dist.clone();
    std::thread::spawn(move || {
        for conn in listener.incoming() {
            if let Ok(stream) = conn {
                let cur = HOT_CONNS.fetch_add(1, Ordering::SeqCst);
                if cur >= 16 { HOT_CONNS.fetch_sub(1, Ordering::SeqCst); drop(stream); continue; }
                let d = dist_srv.clone();
                let g = HotConnGuard;
                let _ = std::thread::Builder::new().stack_size(128 * 1024).spawn(move || {
                    let _g = g;
                    serve_hot_conn(stream, &d);
                });
            }
        }
    });
    let url = format!("http://127.0.0.1:{}/index.html", HOT_PORT);
    if let Some(w) = app.get_webview_window("main") {
        if let Ok(u) = tauri::Url::parse(&url) {
            match w.navigate(u) {
                Ok(()) => push_log(shared, &format!("界面热更新：已加载数据目录 {}（改界面同步 renderer-dist 到数据目录后自动刷新，不用打包）", dist.display())),
                Err(e) => push_log(shared, &format!("level=error 界面热更新导航失败：{}，使用包内界面", e)),
            }
        }
    }
    // 轮询 index.html 变化（同步工具整文件替换，fs watch 易丢事件，2 秒轮询兜底，同 V1）
    let shared_watch = shared.clone();
    let app_watch = app.clone();
    std::thread::spawn(move || {
        let mut sig = hot_sig(&index);
        loop {
            std::thread::sleep(Duration::from_secs(2));
            if shared_watch.lock().unwrap().quitting { return; }
            let cur = hot_sig(&index);
            if cur.is_empty() || cur == sig { continue; }
            std::thread::sleep(Duration::from_millis(600)); // 等 assets 同步完再刷，避免刷到一半白屏
            let cur2 = hot_sig(&index);
            if cur2.is_empty() { continue; }
            sig = cur2;
            if let Some(w) = app_watch.get_webview_window("main") {
                let u = format!("http://127.0.0.1:{}/index.html?hot={}", HOT_PORT, now_ms());
                if let Ok(parsed) = tauri::Url::parse(&u) {
                    if w.navigate(parsed).is_ok() {
                        push_log(&shared_watch, "界面热更新：检测到新 renderer-dist，自动刷新界面（不用打包）");
                    }
                }
            }
        }
    });
}

#[tauri::command]
async fn bridge(channel: String, arg: Value, state: State<'_, SharedState>) -> Result<Value, String> {
    let shared = state.inner().clone();
    let ch = channel.clone();
    let shared_err = shared.clone();
    let result = tauri::async_runtime::spawn_blocking(move || dispatch(&shared, &channel, &arg))
        .await.map_err(|e| e.to_string())?;
    if let Err(e) = &result {
        // 后端通道失败写 error.log（同错 60 秒去重）；系统代理打开已不再有冲突确认流程
        if ch != "client-error" {
            push_log(&shared_err, &format!("level=error [{}] 通道 {} 失败：{}", crate::ipc::classify_error(e).as_str(), ch, e));
        }
    }
    result
}

// ---- 单实例锁（std 等价实现，不新增依赖；离线 Cargo 缓存里没有 tauri-plugin-single-instance）----
// 第一个实例绑住 127.0.0.1:46620 当锁并监听聚焦请求；第二个实例绑不上就发握手请求已有实例
// 显示并聚焦主窗口，然后自己退出，绝不建第二个窗口/内核去抢 45617/19091 等端口。
// 若 46620 被无关软件占着（握手对不上），不拒绝启动：写 error.log 后无锁继续，避免误杀。
// 握手带随机 nonce（2026-12-23 扫描修复）：本机任意进程占 46620 回复固定 "ClashMimoV2 ok" 曾能让第二次启动
// 误判已有实例而静默退出；现在请求带随机 16 位 hex，响应必须原样回显该 nonce 才算已有实例
const SINGLE_TAG: &str = "ClashMimoV2";
fn single_nonce() -> String {
    use std::hash::{BuildHasher, Hasher};
    let mut out = String::new();
    for i in 0..2u8 {
        let mut h = std::collections::hash_map::RandomState::new().build_hasher();
        h.write_u128(((now_ms() as u128) << 32) ^ ((std::process::id() as u128) << 8) ^ (i as u128));
        out.push_str(&format!("{:016x}", h.finish()));
    }
    out
}
fn focus_nonce(line: &str) -> Option<&str> {
    let mut it = line.split_whitespace();
    if it.next() != Some(SINGLE_TAG) || it.next() != Some("focus") { return None; }
    let n = it.next()?;
    if it.next().is_some() || !(16..=64).contains(&n.len()) || !n.chars().all(|c| c.is_ascii_hexdigit()) { return None; }
    Some(n)
}
#[allow(dead_code)]
fn is_focus_request(line: &str) -> bool { focus_nonce(line).is_some() }
fn is_focus_response(line: &str, nonce: &str) -> bool { line.trim() == format!("{} ok {}", SINGLE_TAG, nonce) }
fn append_error_log_direct(line: &str) {
    let f = error_log_file();
    if let Some(d) = f.parent() { let _ = std::fs::create_dir_all(d); }
    if let Ok(mut file) = std::fs::OpenOptions::new().create(true).append(true).open(&f) {
        let _ = writeln!(file, "{}", line);
    }
}
// 返回 Some(listener)=本实例是主实例；None=端口被无关软件占、无锁继续；已有 V2 在跑时直接退出进程
fn single_instance_gate() -> Option<std::net::TcpListener> {
    match std::net::TcpListener::bind(("127.0.0.1", SINGLE_PORT)) {
        Ok(l) => Some(l),
        Err(e) => {
            let addr: std::net::SocketAddr = format!("127.0.0.1:{}", SINGLE_PORT).parse().unwrap();
            let handshake_ok = (|| -> bool {
                let mut stream = match std::net::TcpStream::connect_timeout(&addr, Duration::from_millis(800)) {
                    Ok(s) => s, Err(_) => return false,
                };
                let _ = stream.set_read_timeout(Some(Duration::from_millis(800)));
                let _ = stream.set_write_timeout(Some(Duration::from_millis(800)));
                let nonce = single_nonce();
                if stream.write_all(format!("{} focus {}\n", SINGLE_TAG, nonce).as_bytes()).is_err() { return false; }
                let mut buf = String::new();
                let _ = BufReader::new(&stream).read_line(&mut buf);
                is_focus_response(&buf, &nonce)
            })();
            if handshake_ok {
                append_error_log_direct("level=warning VueClashMimoV2 已在运行，第二次启动已请求聚焦已有窗口并退出（单实例锁）");
                std::process::exit(0);
            }
            append_error_log_direct(&format!(
                "level=error 单实例端口 127.0.0.1:{} 被其他软件占用（{}）且握手对不上，本次无单实例锁继续启动", SINGLE_PORT, e));
            None
        }
    }
}
fn focus_main_window(shared: &SharedState) {
    let app = { shared.lock().unwrap().app.clone() };
    match app {
        Some(app) => {
            if let Some(w) = app.get_webview_window("main") {
                let _ = w.unminimize();
                let _ = w.show();
                let _ = w.set_focus();
            }
        }
        None => { shared.lock().unwrap().pending_focus = true; }
    }
}
fn start_single_instance_listener(listener: std::net::TcpListener, shared: SharedState) {
    std::thread::spawn(move || {
        for conn in listener.incoming() {
            let mut stream = match conn { Ok(s) => s, Err(_) => continue };
            let _ = stream.set_read_timeout(Some(Duration::from_millis(1000)));
            let mut line = String::new();
            let _ = BufReader::new(&stream).read_line(&mut line);
            if let Some(nonce) = focus_nonce(&line) {
                let _ = stream.write_all(format!("{} ok {}\n", SINGLE_TAG, nonce).as_bytes());
                push_log(&shared, "第二次启动已聚焦已有窗口（单实例锁），未新建窗口/内核");
                focus_main_window(&shared);
            }
        }
    });
}

// 退出兜底：kill / 系统关机注销 / 活动监视器“退出”发来的是 SIGTERM/SIGINT/SIGHUP，不会走 Tauri 的
// RunEvent::ExitRequested，进程直接死掉会把 root 内核留成孤儿、系统代理仍指着死端口（用户反馈过断网）。
// 信号处理函数里只置原子标记（异步信号安全），由后台线程去调 cleanup（关系统代理、停内核）再退出。
static TERM_REQ: AtomicBool = AtomicBool::new(false);
extern "C" fn on_term_signal(_sig: libc::c_int) { TERM_REQ.store(true, Ordering::SeqCst); }
fn install_term_cleanup(shared: SharedState) {
    #[cfg(unix)]
    unsafe {
        let h = on_term_signal as extern "C" fn(libc::c_int) as usize;
        libc::signal(libc::SIGTERM, h);
        libc::signal(libc::SIGINT, h);
        libc::signal(libc::SIGHUP, h);
    }
    std::thread::spawn(move || loop {
        std::thread::sleep(Duration::from_millis(120));
        if TERM_REQ.load(Ordering::SeqCst) {
            push_log(&shared, "收到退出信号（SIGTERM/SIGINT），退出前清理：关系统代理、停内核");
            cleanup(&shared);
            std::process::exit(0);
        }
    });
}

pub fn run() {
    // 单实例检查必须在读状态/起内核之前：第二实例什么都不碰，只聚焦已有窗口后退出
    let single_listener = single_instance_gate();
    let (state, recovered) = load_state_recover();
    let shared: SharedState = Arc::new(Mutex::new(Shared {
        run: RunState::new(state.get("tun").and_then(|v| v.as_bool()).unwrap_or(false)),
        state, logs: Vec::new(), core: None, core_pid: 0, core_started_at: 0,
        quitting: false, proxy_lease: None,
        last_totals: (0, 0, 0), speed: json!({}),
        last_proxy_speed: None, traffic: None, traffic_dirty: false, traffic_saved_at: 0,
        poll_fail_logged: false, last_callback_alert_at: 0, node_switch_at: 0,
        node_switching: false, log_write_count: 0, app: None, net_cache: None,
        traffic_prev: HashMap::new(), proxy_cache: None, proxy_busy: false, recovered_from: recovered,
        last_unsupported_key: String::new(), tun_learn_deadline: 0,
        last_error_log_key: String::new(), last_error_log_at: 0, pending_focus: false, config_fingerprint: 0, core_log_offset: u64::MAX,
        restart_fails: 0, restart_next_at: 0,
    }));
    if let Some(listener) = single_listener {
        start_single_instance_listener(listener, shared.clone());
    }
    install_term_cleanup(shared.clone());
    let shared_setup = shared.clone();
    let shared_event = shared.clone();
    let shared_run = shared.clone();
    tauri::Builder::default()
        .manage(shared)
        .invoke_handler(tauri::generate_handler![bridge])
        .setup(move |app| {
            shared_setup.lock().unwrap().app = Some(app.handle().clone());
            if shared_setup.lock().unwrap().pending_focus {
                shared_setup.lock().unwrap().pending_focus = false;
                focus_main_window(&shared_setup);
            }
            start_hot_update(&shared_setup, app.handle());
            { let mut sh = shared_setup.lock().unwrap(); load_traffic(&mut sh); finalize_traffic(&mut sh); }
            let s1 = shared_setup.clone();
            std::thread::spawn(move || polling_loop(s1));
            let s2 = shared_setup.clone();
            std::thread::spawn(move || watchdog_loop(s2));
            let (recovered, has_sub, n_sub) = { let sh = shared_setup.lock().unwrap();
                (sh.recovered_from.clone(), !subs(&sh.state).is_empty(), subs(&sh.state).len()) };
            let s3 = shared_setup.clone();
            std::thread::spawn(move || {
                if !recovered.is_empty() {
                    push_log(&s3, &format!("首次启动只从 V1 复制了订阅 URL：{}，共 {} 条；V2 独立数据目录 {}，节点由 V2 自己下载，之后两版互不影响",
                        recovered.join("、"), n_sub, data_dir().display()));
                }
                {
                    let mut downloaded = false;
                    if !recovered.is_empty() {
                    // 只复制了 URL：V2 自己下载节点写入自己的 state，不用 V1 的 raw
                    let urls: Vec<(String,String)> = { let sh = s3.lock().unwrap(); subs(&sh.state).iter().filter_map(|s| Some((s.get("id")?.as_str()?.to_string(), s.get("url")?.as_str()?.to_string()))).collect() };
                    for (id, url) in urls {
                        match download_sub(&url) {
                            Ok(data) => { downloaded = true; let mut sh = s3.lock().unwrap(); if let Some(list) = sh.state.get_mut("subscriptions").and_then(|v| v.as_array_mut()) { for s in list.iter_mut() { if s.get("id").and_then(|v| v.as_str()) == Some(id.as_str()) { if let (Some(o), Some(d)) = (s.as_object_mut(), data.as_object()) { for (k,v) in d { o.insert(k.clone(), v.clone()); } } } } } save_state(&sh.state); push_log(&s3, "V2 已用复制的订阅 URL 自己下载节点"); }
                            Err(e) => push_log(&s3, &format!("level=error V2 用复制的 URL 下载订阅失败（URL 已保留，点更新重试）：{}", e)),
                        }
                    }
                    // 修复 V1 种子启动竞态：轮询线程可能已先以空直连配置拉起内核，download_sub 只写 state，
                    // 不热重载的话节点页会一直空到手动操作；下载成功且内核已在跑时立即 reload 应用新配置
                    if downloaded && core_running(&s3) {
                        match reload_core(&s3) { Ok(_) => push_log(&s3, "V2 种子订阅下载完成，已热重载内核生效"), Err(e) => push_log(&s3, &format!("level=error V2 种子订阅热重载失败：{}", e)) }
                    }
                }
                // 启动恢复：当前主用服务仍指向本软件 → 重建租约并置 Active（强杀残留也能安全关闭）；
                // 否则若其他代理软件占着 → Yielded 等用户手动开启；都不满足 → Off。
                let lease = lease_from_current_active(&s3);
                let ours = lease.is_some();
                if let Some(lease) = lease {
                    let svc = lease.service.clone();
                    let mut sh = s3.lock().unwrap();
                    sh.proxy_lease = Some(lease);
                    sh.run.mark_proxy_active(Some(svc));
                    sh.proxy_cache = None;
                } else if let Some(other) = foreign_occupancy(&s3) {
                    let mut sh = s3.lock().unwrap();
                    sh.run.mark_proxy_yielded(other);
                    sh.proxy_cache = None;
                }
                let tun_on = s3.lock().unwrap().state.get("tun").and_then(|v| v.as_bool()).unwrap_or(false);
                // 内核常驻（抄 Clash Verge）：有订阅就起内核，系统代理/TUN 开关只改指向/配置
                match ensure_core(&s3) {
                        Ok(m) => push_log(&s3, &format!("{}（内核常驻，系统代理{}、TUN{}）", m,
                            if ours { "已开" } else { "未开" }, if tun_on { "已开" } else { "未开" })),
                        Err(e) => push_log(&s3, &format!("level=error 内核自动启动失败：{}", e)),
                    }
                    if !has_sub { push_log(&s3, "level=warning 打开软件未找到订阅：内核以直连空配置常驻，先到「订阅」页导入，导入后热重载生效"); }
                }
            });
            Ok(())
        })
        .on_window_event(move |window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                let quitting = shared_event.lock().unwrap().quitting;
                if cfg!(target_os = "macos") && !quitting {
                    // 点 X：不销毁，通知界面播收起动画后 hide，内核常驻；Dock 点击恢复
                    api.prevent_close();
                    let _ = window.emit("close-requested", json!({}));
                    // 主进程兜底：前端 JS 卡死/崩溃时收回调仍 500ms 后直接隐藏（否则点 X 永远关不掉）
                    let w = window.clone();
                    let sh_fb = shared_event.clone();
                    std::thread::spawn(move || {
                        std::thread::sleep(Duration::from_millis(500));
                        if !sh_fb.lock().unwrap().quitting && w.is_visible().unwrap_or(false) {
                            let _ = w.hide();
                        }
                    });
                } else {
                    cleanup(&shared_event);
                }
            }
        })
        .build(tauri::generate_context!())
        .expect("VueClashMimo V2 启动失败")
        .run(move |app_handle, event| {
            match event {
                tauri::RunEvent::ExitRequested { .. } => {
                    cleanup(&shared_run);
                }
                #[cfg(target_os = "macos")]
                tauri::RunEvent::Reopen { .. } => {
                    if let Some(w) = app_handle.get_webview_window("main") {
                        let _ = w.show();
                        let _ = w.set_focus();
                    }
                }
                _ => {}
            }
        });
}
fn cleanup(shared: &SharedState) {
    {
        let mut sh = shared.lock().unwrap();
        if sh.quitting { return; }
        sh.quitting = true;
        finalize_traffic(&mut sh);
        save_traffic(&mut sh, true);
    }
    // 清理最多等 8 秒：关系统代理（只关指向本软件的，不还原失效快照）与停内核**并行**。
    // 旧写法串行先 networksetup 后 stop_core，多网卡服务时 networksetup 可能吃满 8 秒，stop_core 还没发出
    // 进程就退出，留下孤儿 root 内核占 45617/19091。两件事互不依赖，并行后最慢一项完成即可。
    let shared2 = shared.clone();
    let shared3 = shared.clone();
    let (tx, rx) = std::sync::mpsc::channel();
    let tx2 = tx.clone();
    std::thread::spawn(move || { stop_system_proxy_only(&shared2); let _ = tx.send(()); });
    std::thread::spawn(move || { stop_core(&shared3); let _ = tx2.send(()); });
    let deadline = Instant::now() + Duration::from_secs(8);
    for _ in 0..2 {
        if rx.recv_timeout(deadline.saturating_duration_since(Instant::now())).is_err() { break; }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn port_validation() {
        assert_eq!(validate_port(&json!(45617)).unwrap(), 45617);
        assert!(validate_port(&json!(44617)).is_err());
        assert!(validate_port(&json!(19091)).is_err());
        assert!(validate_port(&json!(1054)).is_err());
        assert!(validate_port(&json!(45618)).is_err());
        assert!(validate_port(&json!(46619)).is_err()); // 热更新端口不许设成混合端口
        assert!(validate_port(&json!(46620)).is_err()); // 单实例端口不许设成混合端口
        assert!(validate_port(&json!(7897)).is_err());
        assert!(validate_port(&json!(80)).is_err());
        assert!(validate_port(&json!(70000)).is_err());
    }

    #[test]
    fn delay_classify_infra_not_timeout() {
        // 真延迟 / 真 Timeout（内核明确回失败）才进结果表
        assert_eq!(classify_delay_response(200, &json!({"delay": 123})).unwrap(), 123);
        assert_eq!(classify_delay_response(200, &json!({"delay": 0})).unwrap(), 0);
        assert_eq!(classify_delay_response(504, &json!({"message": "timeout"})).unwrap(), 0);
        assert_eq!(classify_delay_response(503, &json!({"message": "dial error"})).unwrap(), 0);
        // 基础设施/配置问题不许记 Timeout
        assert!(classify_delay_response(404, &json!({"message": "proxy not found"})).is_err());
        assert!(classify_delay_response(400, &json!({"message": "bad request"})).is_err());
        assert!(classify_delay_response(200, &json!({})).is_err());
        assert!(classify_delay_response(0, &json!({"raw": "garbage"})).is_err());
    }
    #[test]
    fn chunked_chinese_nodes() {
        // /proxies 大响应 chunked + 中文节点名：按字节解码，JSON 必须完整解析（旧版按字符取错位变 {raw}，节点页空）
        let body = "{\"proxies\":{\"Ghepler\":{\"name\":\"Ghepler\",\"all\":[\"[Ghepler] 🇭🇰 香港05\",\"[Ghepler] 美国洛杉矶2\"]}}}";
        let bytes = body.as_bytes();
        let (a, b) = bytes.split_at(17); // 切在多字节字符中间也必须拼回
        let mut raw = format!("HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\nContent-Type: application/json\r\n\r\n{:x}\r\n", a.len()).into_bytes();
        raw.extend_from_slice(a); raw.extend_from_slice(format!("\r\n{:x}\r\n", b.len()).as_bytes());
        raw.extend_from_slice(b); raw.extend_from_slice(b"\r\n0\r\n\r\n");
        let (status, v) = parse_http_response(&raw);
        assert_eq!(status, 200);
        assert_eq!(v["proxies"]["Ghepler"]["all"][0], "[Ghepler] 🇭🇰 香港05");
        assert_eq!(v["proxies"]["Ghepler"]["all"][1], "[Ghepler] 美国洛杉矶2");
        // 非 chunked 照常
        let raw2 = format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n{}", bytes.len(), body).into_bytes();
        assert_eq!(parse_http_response(&raw2).1["proxies"]["Ghepler"]["name"], "Ghepler");
    }
    #[test]
    fn port_conflict_message() {
        let m = port_conflict_error(&[45617, 19091]);
        assert!(m.contains("端口冲突") && m.contains("45617") && m.contains("19091"));
    }
    #[test]
    fn single_instance_handshake() {
        let n = single_nonce();
        assert_eq!(n.len(), 32);
        assert!(is_focus_request(&format!("ClashMimoV2 focus {}\n", n)));
        assert_eq!(focus_nonce(&format!("ClashMimoV2 focus {}\n", n)), Some(n.as_str()));
        assert!(!is_focus_request("ClashMimoV2 focus\n")); // 无 nonce 的旧式/伪造握手不认
        assert!(!is_focus_request("ClashMimoV2 ok"));
        assert!(!is_focus_request("hello"));
        assert!(is_focus_response(&format!("ClashMimoV2 ok {}\n", n), &n));
        assert!(!is_focus_response("ClashMimoV2 ok\n", &n)); // 固定回复骗不过 nonce
        assert!(!is_focus_response(&format!("ClashMimoV2 ok {}", single_nonce()), &n));
        assert!(!is_focus_response(&format!("ClashMimoV2 focus {}", n), &n));
    }

    #[test]
    fn hot_resolve_path() {
        let dist = Path::new("/tmp/dist");
        assert_eq!(hot_resolve(dist, "/").unwrap(), Path::new("/tmp/dist/index.html"));
        assert_eq!(hot_resolve(dist, "/assets/index-abc.js?v=1").unwrap(), Path::new("/tmp/dist/assets/index-abc.js"));
        assert!(hot_resolve(dist, "/../state.json").is_none());
        assert!(hot_resolve(dist, "/%2e%2e/state.json").is_none());
        assert_eq!(hot_mime(Path::new("a.js")), "text/javascript; charset=utf-8");
    }
    #[test]
    fn node_region() {
        assert!(is_us_node("[JHelp] 美国硅谷 08"));
        assert!(!is_us_node("[JHelp] 日本东京 01"));
        assert!(is_hk_node("[JHelp] 香港 04"));
    }
    #[test]
    fn rule_normalize() {
        assert_eq!(normalize_rule("DOMAIN-SUFFIX,example.com,PROXY").unwrap(), "DOMAIN-SUFFIX,example.com,PROXY");
        assert_eq!(normalize_rule("match,direct").unwrap(), "MATCH,DIRECT");
        assert!(normalize_rule("FOO,x,PROXY").is_none());
    }
    #[test]
    fn tun_takeover_split_routes() {
        // macOS mihomo auto-route：default 仍走 en1，分流 0/1+128.0/1 走 utun
        let ifc = "en1: flags=8863<UP> mtu 1500\n\tinet 192.168.1.10 netmask 0xffffff00\nutun4: flags=8051<UP> mtu 1500\n\tinet 198.19.0.1 --> 198.19.0.1 netmask 0xffff0000\n";
        let netstat = "Destination Gateway Flags Netif Expire\ndefault 192.168.1.1 UGScg en1\n0/1 link#21 UCS utun4\n128.0/1 link#21 UCS utun4\n";
        let route = "   gateway: 192.168.1.1\n  interface: en1\n";
        assert_eq!(tun_takeover_iface(ifc, netstat, route).as_deref(), Some("utun4"));
        // 只有一条分流路由不算接管
        let netstat1 = "default 192.168.1.1 UGScg en1\n0/1 link#21 UCS utun4\n";
        assert_eq!(tun_takeover_iface(ifc, netstat1, route), None);
        // 无 198.19.0.1 的 utun 不算（CV 的 198.18 utun 不能冒充）
        let ifc_cv = "utun3: flags=8051<UP> mtu 1500\n\tinet 198.18.0.9 --> 198.18.0.9 netmask 0xfffe0000\n";
        assert_eq!(tun_takeover_iface(ifc_cv, netstat, route), None);
        // default 直接走 utun 也算
        let route_utun = "  interface: utun4\n";
        assert_eq!(tun_takeover_iface(ifc, "", route_utun).as_deref(), Some("utun4"));
        // 真机 2026-12-22 12:14 实测：route-exclude 127/8 时拆成多条分流路由，
        // 网关 198.19.0.1 走 utun7，default 仍 en1 —— 必须判接管（旧两条 /1 判定误杀）
        let ifc7 = "en1: flags=8863<UP> mtu 1500\n\tinet 192.168.5.10 netmask 0xffffff00\nutun7: flags=8051<UP> mtu 1500\n\tinet 198.19.0.1 --> 198.19.0.1 netmask 0xffff0000\n";
        let netstat_real = "Destination Gateway Flags Netif Expire\ndefault 192.168.5.1 UGScg en1\n1 198.19.0.1 UGSc utun7\n2/7 198.19.0.1 UGSc utun7\n4/6 198.19.0.1 UGSc utun7\n8/5 198.19.0.1 UGSc utun7\n16/4 198.19.0.1 UGSc utun7\n32/3 198.19.0.1 UGSc utun7\n64/2 198.19.0.1 UGSc utun7\n128.0/1 198.19.0.1 UGSc utun7\n198.19/16 link#21 UCS utun7\n";
        assert_eq!(tun_takeover_iface(ifc7, netstat_real, route).as_deref(), Some("utun7"));
        // 只有零星细路由走 utun 不算接管
        let netstat_thin = "default 192.168.5.1 UGScg en1\n198.19/16 link#21 UCS utun7\n";
        assert_eq!(tun_takeover_iface(ifc7, netstat_thin, route), None);
    }
    #[test]
    fn majority_pick() {
        assert_eq!(majority(&["a".into(), "b".into(), "a".into()]), "a");
    }
    #[test]
    fn config_groups() {
        let mut state = default_state();
        state["subscriptions"] = json!([{"id":"s1","name":"JHelp","raw":"proxies:\n  - name: 美国01\n    type: vless\n    server: a.com\n    port: 443\n    uuid: u1\n  - name: 香港01\n    type: shadowsocks\n    server: b.com\n    port: 8388\n    cipher: aes-128-gcm\n    password: p\nrules:\n  - DOMAIN-SUFFIX,example.com,DIRECT\n  - MATCH,PROXY\n"}]);
        let shared: SharedState = Arc::new(Mutex::new(Shared {
            run: RunState::default(),
            state, logs: vec![], core: None, core_pid: 0, core_started_at: 0,
            quitting: false, proxy_lease: None,
            last_totals: (0,0,0), speed: json!({}),
            last_proxy_speed: None, traffic: None, traffic_dirty: false, traffic_saved_at: 0,
            poll_fail_logged: false, last_callback_alert_at: 0, node_switch_at: 0, node_switching: false,
            log_write_count: 0, app: None, net_cache: None, traffic_prev: HashMap::new(),
            proxy_cache: None, proxy_busy: false, recovered_from: vec![], last_unsupported_key: String::new(), tun_learn_deadline: 0,
        last_error_log_key: String::new(), last_error_log_at: 0, pending_focus: false, config_fingerprint: 0, core_log_offset: u64::MAX,
            restart_fails: 0, restart_next_at: 0,
        }));
        let cfg = build_config(&shared).unwrap();
        let groups = cfg["proxy-groups"].as_array().unwrap();
        assert_eq!(groups[0]["name"], "GLOBAL");
        assert_eq!(groups[1]["name"], "PROXY");
        assert!(groups.iter().any(|g| g["name"] == "全球智能" && g["type"] == "select"));
        assert_eq!(cfg["proxies"][1]["type"], "ss");
        assert_eq!(cfg["mixed-port"], 45617);
        assert_eq!(cfg["external-controller"], "127.0.0.1:19091");
        assert_eq!(cfg["dns"]["listen"], "127.0.0.1:1054");
        let rules = cfg["rules"].as_array().unwrap();
        assert_eq!(rules.last().unwrap(), "MATCH,PROXY");
    }
    #[test]
    fn subscription_rules_skip_dirty_and_keep_logical() {
        // 缺策略段的脏规则（DOMAIN,example.com / DOMAIN,c.com,no-resolve）必须跳过，
        // 否则补成 DOMAIN,PROXY 会让 mihomo -t 整份配置失败；逻辑规则内部逗号不能被拆坏
        let state = json!({"subscriptions":[{"raw":"rules:\n  - DOMAIN,example.com\n  - DOMAIN,b.com,DIRECT\n  - DOMAIN,c.com,no-resolve\n  - AND,((DOMAIN,a.com),(NETWORK,UDP)),REJECT\n  - IP-CIDR,1.2.3.4/32,DIRECT,no-resolve\n  - DOMAIN-SUFFIX,d.com,某分组\n  - MATCH,PROXY\n"}]});
        let r = subscription_rules(&state);
        assert_eq!(r, vec![
            "DOMAIN,b.com,DIRECT".to_string(),
            "AND,((DOMAIN,a.com),(NETWORK,UDP)),REJECT".to_string(),
            "IP-CIDR,1.2.3.4/32,DIRECT,no-resolve".to_string(),
            "DOMAIN-SUFFIX,d.com,PROXY".to_string(),
        ]);
        assert_eq!(split_top_level("AND,((DOMAIN,a),(NETWORK,UDP)),REJECT"), vec!["AND", "((DOMAIN,a),(NETWORK,UDP))", "REJECT"]);
    }
    #[test]
    fn hot_read_line_limited() {
        let mut ok = std::io::Cursor::new(b"GET / HTTP/1.1\r\n".to_vec());
        assert_eq!(read_line_limited(&mut ok, 64).as_deref(), Some("GET / HTTP/1.1\r\n"));
        let mut long = std::io::Cursor::new(vec![b'a'; 200]);
        assert!(read_line_limited(&mut long, 64).is_none());
        let mut none = std::io::Cursor::new(Vec::<u8>::new());
        assert!(read_line_limited(&mut none, 64).is_none());
    }
    #[test]
    fn dead_local_proxy_not_conflict() {
        // 本机端口活着才算别的代理占用；退出软件留下的失效端口（如 7897）不算冲突
        let l = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let port = l.local_addr().unwrap().port();
        assert!(local_endpoint_alive("127.0.0.1", port));
        drop(l);
        assert!(!local_endpoint_alive("127.0.0.1", port));
        assert!(!local_endpoint_alive("127.0.0.1", 0));
        assert!(local_endpoint_alive("10.0.0.1", 7897)); // 非本机地址按活着算，不误覆盖
    }
    #[test]
    fn mutual_exclusion_helpers() {
        // 其他活着的代理（Clash Verge 198.18 utun6 + 覆盖路由）算外部 TUN 接管
        let ifc = "utun6: flags=8051<UP> mtu 1500\n\tinet 198.18.0.9 --> 198.18.0.9 netmask 0xfffe0000\n";
        let ns = "Destination Gateway Flags Netif Expire\ndefault 192.168.5.1 UGScg en1\n0/1 link#21 UCS utun6\n128.0/1 link#21 UCS utun6\n";
        let rt_en = "  interface: en1\n";
        let ns_en = "default 192.168.5.1 UGScg en1\n";
        let rt_none = "";
        assert_eq!(foreign_tun_takeover(ifc, ns, ns_en, rt_en, rt_en, false, false).as_deref(), Some("utun6"));
        // 本软件自己的 198.19.0.1 utun 不算外部
        let ifc_ours = "utun7: flags=8051<UP> mtu 1500\n\tinet 198.19.0.1 --> 198.19.0.1 netmask 0xffff0000\n";
        let ns_ours = ns.replace("utun6", "utun7");
        assert_eq!(foreign_tun_takeover(ifc_ours, &ns_ours, ns_en, rt_en, rt_en, false, false), None);
        // 无 inet 的空 utun 不算接管
        assert_eq!(foreign_tun_takeover("utun2: flags=8051<UP,POINTOPOINT> mtu 1380\n", ns_en, ns_en, rt_en, rt_en, false, false), None);
        // default 直接走外部 utun 也算
        assert_eq!(foreign_tun_takeover(ifc, "default 198.18.0.1 UGScg utun6\n", ns_en, "  interface: utun6\n", rt_en, false, false).as_deref(), Some("utun6"));
        // IPv6-only 接管（utun 有全局 IPv6 + netstat6 default 走它）也识别；有其他代理进程归属明确
        let ifc6 = "utun5: flags=8051<UP,POINTOPOINT> mtu 1500\n\tinet6 2001:db8::2 prefixlen 64\n";
        let ns6 = "default fe80::1%utun5 UGScg utun5\n";
        assert_eq!(foreign_tun_takeover(ifc6, ns_en, ns6, rt_en, rt_none, false, true).as_deref(), Some("utun5"));
        // 仅系统 VPN 连通、无其他代理进程 → 不算外部代理（不误判 macOS 系统 VPN）
        assert_eq!(foreign_tun_takeover(ifc6, ns_en, ns6, rt_en, rt_none, true, false), None);
        // VPN 连接同时存在 Clash Verge 等其他代理进程 → 保守按外部占用处理
        assert_eq!(foreign_tun_takeover(ifc6, ns_en, ns6, rt_en, rt_none, true, true).as_deref(), Some("utun5"));
        // 归属未知但确实接管路由 → 保守报占用（提示里标“未知 utun”）
        assert!(foreign_tun_takeover(ifc6, ns_en, ns6, rt_en, rt_none, false, false).map(|s| s.starts_with("utun5")).unwrap_or(false));
        // 仅 netstat6 里出现 ::/0 大前缀路由，没有 route6 default 也算 IPv6 接管
        let ns6_big = "::/0 fe80::1%utun5 UGScg utun5\n";
        assert_eq!(foreign_tun_takeover(ifc6, ns_en, ns6_big, rt_en, rt_none, false, true).as_deref(), Some("utun5"));
        // 主用服务指向外部活端口 = 被占用；指向本软件或死端口不算
        let l = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let p = l.local_addr().unwrap().port();
        let other = json!([{"service":"Wi-Fi","active":true,"web":{"enabled":true,"host":"127.0.0.1","port":p}}]);
        let live = other_live_proxies(&other, 45617);
        assert_eq!(live.len(), 1);
        assert!(live[0].contains(&format!("127.0.0.1:{}", p)));
        let ours = json!([{"service":"Wi-Fi","active":true,"web":{"enabled":true,"host":"127.0.0.1","port":45617}}]);
        assert!(other_live_proxies(&ours, 45617).is_empty());
        // 非主用服务（active:false）上的外部代理不影响判定
        let inactive = json!([{"service":"10G网线","active":false,"web":{"enabled":true,"host":"127.0.0.1","port":p}}]);
        assert!(other_live_proxies(&inactive, 45617).is_empty());
        drop(l);
        assert!(other_live_proxies(&other, 45617).is_empty()); // 死端口不算占用
    }
    #[test]
    fn proxy_lease_tracks_only_our_protocols() {
        // 租约只记录实际指向本软件的协议：同一服务里被别的代理写进去的 7897 不算本软件租约
        let st = json!({"service":"Wi-Fi","active":true,
            "web":{"enabled":true,"host":"127.0.0.1","port":45617},
            "secure":{"enabled":true,"host":"127.0.0.1","port":7897},
            "socks":{"enabled":false,"host":"","port":0}});
        let lease = ProxyLease::from_state("Wi-Fi".into(), "127.0.0.1".into(), 45617, 7, &st);
        assert_eq!(lease.service, "Wi-Fi");
        assert_eq!(lease.port, 45617);
        assert_eq!(lease.generation, 7);
        assert!(lease.web && !lease.secure && !lease.socks && lease.any());
        assert!(lease.has("web") && !lease.has("secure") && !lease.has("socks") && !lease.has("other"));
        let none = ProxyLease::from_state("Wi-Fi".into(), "127.0.0.1".into(), 45617, 7, &json!({"active":true,"web":{"enabled":false}}));
        assert!(!none.any());
        // 部分协议属于 V2、部分被外部改写：关闭时只应关属于 V2 的协议
        assert!(kind_ours(&st, "web", 45617));
        assert!(!kind_ours(&st, "secure", 45617));
        assert!(!kind_ours(&st, "web", 7897));
    }
}
