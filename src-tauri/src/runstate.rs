// RunState 单一事实源（抄 Clash Verge core/runstate 纪律，不抄代码）：
// 内核运行模式、系统代理状态机、TUN、启停中标志、代次全部只记这一处，
// 各模块不许再各记一份标志位——2026-12-21 双启动/端口冲突/恢复失败全是多处记状态打架。
use serde_json::{json, Value};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RunningMode {
    NotRunning,
    Sidecar, // 普通用户内核
    Service, // 特权助手 root 内核（TUN 可热重载、零密码）
}

/// 系统代理状态机（2026-12-25 规范）：只有一个字段记状态，避免多布尔互相矛盾。
/// Off=用户主动关闭/不管理；Starting=检查并尝试开启；Active=已接管主用服务；
/// Yielded=检测到外部代理已让出、等待用户手动开启（永不自动恢复）；Failed=开启/验证失败。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProxyState {
    Off,
    Starting,
    Active,
    Yielded,
    Failed,
}
impl Default for ProxyState {
    fn default() -> Self { ProxyState::Off }
}
impl ProxyState {
    pub fn as_str(&self) -> &'static str {
        match self {
            ProxyState::Off => "off",
            ProxyState::Starting => "starting",
            ProxyState::Active => "active",
            ProxyState::Yielded => "yielded",
            ProxyState::Failed => "failed",
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct RunState {
    pub proxy_state: ProxyState,    // 系统代理状态机单一事实源
    pub proxy_error: Option<String>, // 失败/让出原因（界面显示，不弹框）
    pub manual_required: bool,      // 需要用户手动点击开启（Yielded/Failed）
    pub active_service: Option<String>, // V2 租约/接管的主用网络服务名
    pub proxy_external_released: bool, // Yielded 状态下检测到外部代理已释放（提示手动开启，不自动恢复）
    pub tun: bool,                  // TUN 意愿（与 state.json 持久化同步，裁决以此为准）
    pub starting: bool,             // 启动互斥：等管理员密码/起内核期间后来者等，不并发双起
    pub stopping: bool,
    pub elevated: bool,             // 当前内核是 root 内核
    pub generation: u64,            // 每次启停 +1，旧进程迟到事件凭代次作废
    pub pending: Option<&'static str>, // 正在执行的动作（日志/诊断用）
}

impl RunState {
    pub fn new(tun: bool) -> Self {
        Self { tun, ..Default::default() }
    }
    pub fn mode(&self, core_pid: u32) -> RunningMode {
        if core_pid == 0 {
            RunningMode::NotRunning
        } else if self.elevated {
            RunningMode::Service
        } else {
            RunningMode::Sidecar
        }
    }
    /// 系统代理意愿由状态机推导，不再单独存布尔（防止与 proxy_state 矛盾）。
    pub fn desired_proxy(&self) -> bool {
        matches!(self.proxy_state, ProxyState::Active | ProxyState::Starting)
    }
    pub fn begin_proxy_start(&mut self) {
        self.proxy_state = ProxyState::Starting;
        self.proxy_error = None;
        self.manual_required = false;
        self.active_service = None;
        self.proxy_external_released = false;
    }
    pub fn mark_proxy_active(&mut self, service: Option<String>) {
        self.proxy_state = ProxyState::Active;
        self.proxy_error = None;
        self.manual_required = false;
        self.active_service = service;
        self.proxy_external_released = false;
    }
    pub fn mark_proxy_yielded(&mut self, reason: impl Into<String>) {
        self.proxy_state = ProxyState::Yielded;
        self.proxy_error = Some(reason.into());
        self.manual_required = true;
        self.active_service = None;
        self.proxy_external_released = false;
    }
    pub fn mark_proxy_off(&mut self) {
        self.proxy_state = ProxyState::Off;
        self.proxy_error = None;
        self.manual_required = false;
        self.active_service = None;
        self.proxy_external_released = false;
    }
    pub fn mark_proxy_failed(&mut self, reason: impl Into<String>) {
        self.proxy_state = ProxyState::Failed;
        self.proxy_error = Some(reason.into());
        self.manual_required = true;
        self.active_service = None;
        self.proxy_external_released = false;
    }
    /// 只标记提示：Yielded 期间外部代理释放后保持 Yielded，等待用户手动开启（绝不自动恢复）。
    pub fn mark_external_released(&mut self) {
        if self.proxy_state == ProxyState::Yielded {
            self.proxy_external_released = true;
        }
    }
    /// 内核常驻裁决（对标 CV）：打开软件就起、退出才停，与订阅/系统代理/TUN 全独立。
    /// 无订阅以直连空配置常驻；关两开关都不杀内核。
    pub fn should_resident(&self, _has_sub: bool, quitting: bool) -> bool {
        !quitting
    }
    /// TUN 是否可开：无订阅不可开（与系统代理同一裁决处）。
    pub fn tun_available(&self, has_sub: bool) -> bool {
        has_sub
    }
    /// TUN 开关是否只需热重载：root 内核常驻时只改配置 PUT /configs，永不杀内核。
    pub fn tun_hot_reload_only(&self, core_pid: u32) -> bool {
        self.mode(core_pid) == RunningMode::Service
    }
    /// 抢启动权：已在启动返回 false，调用方等待后接手（不直接报错）。
    pub fn claim_start(&mut self) -> bool {
        if self.starting {
            return false;
        }
        self.starting = true;
        self.pending = Some("start-core");
        true
    }
    pub fn finish_start(&mut self, elevated: bool) {
        self.starting = false;
        self.elevated = elevated;
        self.generation += 1;
        self.pending = None;
    }
    pub fn abort_start(&mut self) {
        self.starting = false;
        self.pending = None;
    }
    pub fn begin_stop(&mut self) {
        self.stopping = true;
        self.pending = Some("stop-core");
    }
    pub fn finish_stop(&mut self) {
        self.stopping = false;
        self.elevated = false;
        self.generation += 1;
        self.pending = None;
    }
    pub fn snapshot(&self, core_pid: u32) -> Value {
        json!({
            "mode": match self.mode(core_pid) {
                RunningMode::NotRunning => "not-running",
                RunningMode::Sidecar => "sidecar",
                RunningMode::Service => "service",
            },
            "proxyState": self.proxy_state.as_str(),
            "proxyError": self.proxy_error,
            "manualRequired": self.manual_required,
            "activeService": self.active_service,
            "externalReleased": self.proxy_external_released,
            "desiredProxy": self.desired_proxy(),
            "tun": self.tun,
            "starting": self.starting,
            "stopping": self.stopping,
            "generation": self.generation,
            "pending": self.pending,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn resident_and_mode() {
        let mut r = RunState::new(false);
        assert!(r.should_resident(true, false));
        assert!(r.should_resident(false, false)); // 无订阅也常驻
        assert!(!r.should_resident(true, true));
        assert_eq!(r.mode(0), RunningMode::NotRunning);
        assert!(r.claim_start());
        assert!(!r.claim_start()); // 第二个启动者抢不到，不并发双起
        r.finish_start(true);
        assert_eq!(r.mode(123), RunningMode::Service);
        assert!(r.tun_hot_reload_only(123));
        assert!(!r.tun_hot_reload_only(0));
        let g = r.generation;
        r.begin_stop();
        r.finish_stop();
        assert!(r.generation > g);
        assert_eq!(r.mode(123), RunningMode::Sidecar);
    }
    #[test]
    fn proxy_state_machine_transitions() {
        let mut r = RunState::new(false);
        assert_eq!(r.proxy_state, ProxyState::Off);
        assert!(!r.desired_proxy());
        r.begin_proxy_start();
        assert_eq!(r.proxy_state, ProxyState::Starting);
        assert!(r.desired_proxy());
        r.mark_proxy_active(Some("Wi-Fi".into()));
        assert_eq!(r.proxy_state, ProxyState::Active);
        assert_eq!(r.active_service.as_deref(), Some("Wi-Fi"));
        assert!(r.desired_proxy() && !r.manual_required);
        // 外部接管：让出后绝不自动恢复，外部释放只置提示、保持 Yielded
        r.mark_proxy_yielded("其他代理软件 7897");
        assert_eq!(r.proxy_state, ProxyState::Yielded);
        assert!(!r.desired_proxy());
        assert!(r.manual_required);
        assert!(r.active_service.is_none());
        r.mark_external_released();
        assert_eq!(r.proxy_state, ProxyState::Yielded);
        assert!(r.proxy_external_released);
        assert!(!r.desired_proxy());
        // 用户手动点击开启才离开 Yielded
        r.begin_proxy_start();
        assert!(!r.proxy_external_released && !r.manual_required);
        r.mark_proxy_failed("验证失败");
        assert_eq!(r.proxy_state, ProxyState::Failed);
        assert_eq!(r.proxy_error.as_deref(), Some("验证失败"));
        assert!(r.manual_required && !r.desired_proxy());
        r.mark_proxy_off();
        assert_eq!(r.proxy_state, ProxyState::Off);
        assert!(r.proxy_error.is_none());
        let snap = r.snapshot(0);
        assert_eq!(snap["proxyState"], "off");
        assert_eq!(snap["desiredProxy"], false);
    }
}
