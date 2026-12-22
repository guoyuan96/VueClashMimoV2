// RunState 单一事实源（抄 Clash Verge core/runstate 纪律，不抄代码）：
// 内核运行模式、系统代理意愿、TUN、启停中标志、代次全部只记这一处，
// 各模块不许再各记一份标志位——2026-12-21 双启动/端口冲突/恢复失败全是多处记状态打架。
use serde_json::{json, Value};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RunningMode {
    NotRunning,
    Sidecar, // 普通用户内核
    Service, // 特权助手 root 内核（TUN 可热重载、零密码）
}

#[derive(Debug, Clone, Default)]
pub struct RunState {
    pub desired_proxy: bool, // 用户意愿：系统代理开着（看门狗守护依据）
    pub tun: bool,           // TUN 意愿（与 state.json 持久化同步，裁决以此为准）
    pub starting: bool,      // 启动互斥：等管理员密码/起内核期间后来者等，不并发双起
    pub stopping: bool,
    pub elevated: bool,      // 当前内核是 root 内核
    pub generation: u64,     // 每次启停 +1，旧进程迟到事件凭代次作废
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
            "desiredProxy": self.desired_proxy,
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
}
