// 配置事务纯逻辑（抄 Clash Verge executor 纪律）：
// 生成 → mihomo -t 校验 → 原子落盘（保留 .bak）→ 热重载 → 失败回滚旧配置。
// 永不直接覆写 config.yaml：校验不过/重载失败时旧配置原样还在，内核继续跑旧的。
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;

static TMP_SEQ: AtomicU64 = AtomicU64::new(0);
static TX_LOCK: Mutex<()> = Mutex::new(());

/// 整个配置事务（生成→校验→备份→替换→热重载/回滚）必须串行：
/// 否则两个线程共用 config.yaml.bak 会互相覆盖快照，出现备份与当前配置版本错配。
pub struct TxGuard {
    _guard: std::sync::MutexGuard<'static, ()>,
}
pub fn lock_tx() -> TxGuard {
    TxGuard { _guard: TX_LOCK.lock().unwrap_or_else(|e| e.into_inner()) }
}

/// 内容指纹（FNV-1a）：校验缓存用，配置没变不重跑 mihomo -t。
pub fn fingerprint(text: &str) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in text.as_bytes() {
        h ^= *b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

/// 临时文件名必须每次调用唯一：bridge 的 spawn_blocking 与后台轮询线程会并发
/// 调 write_config，共用同一 pid 文件名会互相覆盖/一方 rename 后另一方失败。
pub fn tmp_path(dir: &Path) -> PathBuf {
    let n = TMP_SEQ.fetch_add(1, Ordering::Relaxed);
    dir.join(format!("config.yaml.tmp-{}-{}", std::process::id(), n))
}
pub fn bak_path(dir: &Path) -> PathBuf {
    dir.join("config.yaml.bak")
}

/// 原子提交：先把旧配置备份为 .bak，再 rename 临时文件覆盖 config.yaml。
/// rename 同目录原子，任何时刻 config.yaml 要么是旧的要么是新的，不会半截。
pub fn commit_atomic(dir: &Path, tmp: &Path) -> Result<(), String> {
    let dest = dir.join("config.yaml");
    if dest.exists() {
        std::fs::copy(&dest, bak_path(dir)).map_err(|e| format!("备份旧配置失败：{}", e))?;
    }
    std::fs::rename(tmp, &dest).map_err(|e| format!("配置落盘失败：{}", e))
}

/// 回滚：.bak 还原回 config.yaml（热重载失败时用），无 .bak 返回 false。
/// 先拷到临时文件再 rename，避免还原中途崩溃留下半截 config.yaml。
pub fn rollback(dir: &Path) -> bool {
    let bak = bak_path(dir);
    if !bak.exists() {
        return false;
    }
    let tmp = tmp_path(dir);
    if std::fs::copy(&bak, &tmp).is_err() {
        let _ = std::fs::remove_file(&tmp);
        return false;
    }
    if std::fs::rename(&tmp, dir.join("config.yaml")).is_err() {
        let _ = std::fs::remove_file(&tmp);
        return false;
    }
    true
}

/// mihomo 校验命令参数：-t 测试配置，-d 工作目录（Geo 在此），-f 待校验文件。
pub fn validate_args(dir: &Path, file: &Path) -> Vec<String> {
    vec![
        "-t".into(),
        "-d".into(),
        dir.to_string_lossy().into_owned(),
        "-f".into(),
        file.to_string_lossy().into_owned(),
    ]
}

/// 校验失败输出只取尾部几行给用户，不刷屏。
pub fn tail_lines(text: &str, n: usize) -> String {
    let lines: Vec<&str> = text.lines().filter(|l| !l.trim().is_empty()).collect();
    let start = lines.len().saturating_sub(n);
    lines[start..].join("；")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn tx_commit_and_rollback() {
        let dir = std::env::temp_dir().join(format!("v2-cfgtx-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        std::fs::write(dir.join("config.yaml"), "old: 1\n").unwrap();
        let tmp = tmp_path(&dir);
        std::fs::write(&tmp, "new: 2\n").unwrap();
        commit_atomic(&dir, &tmp).unwrap();
        assert_eq!(std::fs::read_to_string(dir.join("config.yaml")).unwrap(), "new: 2\n");
        assert!(rollback(&dir));
        assert_eq!(std::fs::read_to_string(dir.join("config.yaml")).unwrap(), "old: 1\n");
        assert_ne!(fingerprint("a"), fingerprint("b"));
        assert_eq!(fingerprint("a"), fingerprint("a"));
        assert_eq!(tail_lines("l1\nl2\nl3\n", 2), "l2；l3");
        let _ = std::fs::remove_dir_all(&dir);
    }
    #[test]
    fn tx_serialized_under_concurrency() {
        let dir = std::env::temp_dir().join(format!("v2-cfgtx-conc-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("config.yaml"), "old: 1\n").unwrap();
        let handles: Vec<_> = (0..4).map(|i| {
            let d = dir.clone();
            std::thread::spawn(move || {
                let _tx = lock_tx();
                let tmp = tmp_path(&d);
                std::fs::write(&tmp, format!("new: {}\n", i)).unwrap();
                commit_atomic(&d, &tmp).unwrap();
            })
        }).collect();
        for h in handles { h.join().unwrap(); }
        let cur = std::fs::read_to_string(dir.join("config.yaml")).unwrap();
        let bak = std::fs::read_to_string(dir.join("config.yaml.bak")).unwrap();
        // 串行事务：最终配置与备份都必须是完整版本，不是半截/混合内容
        assert!(cur.starts_with("new: ") && cur.ends_with('\n'));
        assert!(bak == "old: 1\n" || (bak.starts_with("new: ") && bak.ends_with('\n')));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
