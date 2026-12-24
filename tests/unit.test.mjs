
import test from 'node:test'; import assert from 'node:assert'; import fs from 'node:fs';
const read=p=>fs.readFileSync(new URL(p,import.meta.url),'utf8');
// 六页拆组件后界面源码 = App.vue + components/*.vue 合并读，断言不因拆分失效
const vueAll=()=>read('../src/App.vue')+fs.readdirSync(new URL('../src/components/',import.meta.url)).filter(f=>f.endsWith('.vue')).map(f=>read('../src/components/'+f)).join('\n');
test('version consistent package/tauri/cargo',()=>{const v=JSON.parse(read('../package.json')).version;assert.equal(JSON.parse(read('../src-tauri/tauri.conf.json')).version,v);assert.match(read('../src-tauri/Cargo.toml'),new RegExp('^version = "'+v.replace(/\./g,'\\.')+'"','m'))});
test('ports separated from V1',()=>{const rs=read('../src-tauri/src/app.rs');assert.match(rs,/45617/);assert.match(rs,/19091/);assert.match(rs,/46619/)});
test('brand ClashMimoV2 no red err box',()=>{const vue=read('../src/App.vue');assert.match(vue,/ClashMimoV2/);assert.doesNotMatch(vue,/class="err"/)});

// 检查更新：版本号比对 + GitHub Release 404/新版/最新版判定（假 fetch，不联网）
const _uc = fs.readFileSync(new URL('../src/update-check.js', import.meta.url), 'utf8')
const _extract = (src, name) => { const i = src.indexOf('function ' + name + '('); let d = 0; for (let j = src.indexOf('{', i); j < src.length; j++) { if (src[j] === '{') d++; if (src[j] === '}' && --d === 0) return src.slice(i, j + 1) } }
const _cmp = new Function(_extract(_uc, 'compareVersion') + ';return compareVersion')()
const _check = new Function('compareVersion', 'APP_VERSION', 'return async ' + _extract(_uc, 'checkForUpdate'))(_cmp, '1.0.0')
test('compareVersion', () => { assert.equal(_cmp('1.3.0','1.2.9'),1); assert.equal(_cmp('v2.0.0','2.0.0'),0); assert.equal(_cmp('1.0','1.0.1'),-1) })
test('checkForUpdate no-release 404 honest', async () => { const r = await _check('X','1.0.0', async () => ({ status: 404, ok: false })); assert.equal(r.status,'no-release') })
test('checkForUpdate available picks dmg', async () => { const r = await _check('X','1.0.0', async () => ({ status: 200, ok: true, json: async () => ({ tag_name: 'v1.1.0', html_url: 'h', assets: [{ name: 'a.zip', browser_download_url: 'z' }, { name: 'a.dmg', browser_download_url: 'd' }] }) })); assert.equal(r.status,'available'); assert.equal(r.url,'d') })
test('checkForUpdate latest', async () => { const r = await _check('X','1.0.0', async () => ({ status: 200, ok: true, json: async () => ({ tag_name: 'v1.0.0', assets: [] }) })); assert.equal(r.status,'latest') })

// 2026-12-21 空白页回归：watch(err,...) 不能和 mode 声明挤在一行截断 const，
// 否则 setup 抛 ReferenceError 整页空白（build/语法检查都测不出来，靠渲染测试+此条锁）
test('no watch-truncated const declaration (blank page regression)',()=>{const vue=read('../src/App.vue');assert.doesNotMatch(vue,/watch\(err[^\n]*,\s*mode\s*=/);assert.match(vue,/^const mode = ref\('rule'\)/m)});
test('global error popup + startup self-check in main.js',()=>{const m=read('../src/main.js');assert.match(m,/app\.config\.errorHandler/);assert.match(m,/showGlobalError/);assert.match(m,/global-error-overlay/);assert.match(m,/__CLASHMIMO_V2_SELF_CHECK__/);assert.match(m,/client-error/);assert.match(m,/unhandledrejection/)});

// 节点隐藏规则（2026-12-21 纠正）：代理/TUN 关全显示；开+本轮测过才隐藏 Timeout/慢；
// 内核未起/端口冲突等基础设施失败不进结果、不记 Timeout、不隐藏
import { hiddenStats, hiddenSummary, allHiddenReason, mergeDelayResults, nextTimeoutCounts, testedFromResults } from '../src/node-visibility.js'
const _nodes = ['美国01', '香港01', '日本01', '慢01']
const _ctx = (over = {}) => ({
  hidingEnabled: true,
  tested: new Set(_nodes),
  currentNode: '美国01',
  chain: ['美国01'],
  testing: new Set(),
  delays: { '美国01': 120, '香港01': 0, '日本01': 0, '慢01': 800 },
  timeoutCounts: { '香港01': 2, '日本01': 1 },
  effDelay: n => ({ '美国01': 120, '香港01': 0, '日本01': 0, '慢01': 800 })[n] || 0,
  ...over,
})
test('proxy off: all nodes visible despite history timeout/slow', () => {
  const s = hiddenStats(_nodes, _ctx({ hidingEnabled: false }))
  assert.equal(s.visible, 4); assert.equal(s.hidden, 0); assert.equal(s.allHidden, false)
  assert.equal(hiddenSummary(s), ''); assert.equal(allHiddenReason(s), '')
})
test('proxy on but not yet tested: all visible', () => {
  const s = hiddenStats(_nodes, _ctx({ tested: new Set() }))
  assert.equal(s.visible, 4); assert.equal(s.hidden, 0)
})
test('proxy on + tested: timeout/slow hidden, counts reconcile', () => {
  const s = hiddenStats(_nodes, _ctx())
  assert.equal(s.total, 4); assert.equal(s.visible, 1); assert.equal(s.timeout, 2); assert.equal(s.slow, 1)
  assert.equal(s.visible + s.timeout + s.slow, s.total)
  assert.match(hiddenSummary(s), /已隐藏 3 个（Timeout 2 · >500ms 1）/)
})
test('all hidden: reason shown with counts', () => {
  const s = hiddenStats(['香港01', '慢01'], _ctx({ currentNode: '美国01', chain: [] }))
  assert.equal(s.allHidden, true); assert.equal(s.visible, 0)
  assert.match(allHiddenReason(s), /订阅里有 2 个节点/); assert.match(allHiddenReason(s), /Timeout 1 个/)
  assert.match(allHiddenReason(s), /关掉系统代理\/TUN 可全部显示/)
})
test('infra failure results never write delay/timeout/tested', () => {
  const merged = mergeDelayResults({ '香港01': 90 }, { '香港01': null, '日本01': undefined, '慢01': NaN, '美国01': 'Timeout', '新01': -1 })
  assert.deepEqual(merged, { '香港01': 90 })
  assert.deepEqual(nextTimeoutCounts({ '香港01': 1 }, { '香港01': null, '日本01': NaN }), { '香港01': 1 })
  assert.deepEqual([...testedFromResults(new Set(), { '香港01': null })], [])
  // 真结果照常：测通清零、真 Timeout +1、进 tested
  assert.deepEqual(nextTimeoutCounts({ '香港01': 1 }, { '香港01': 80, '日本01': 0 }), { '日本01': 1 })
  assert.deepEqual([...testedFromResults(new Set(), { '香港01': 80, '日本01': 0 })].sort(), ['日本01', '香港01'])
})
test('App.vue: hiding gated on proxy/TUN + auto test after proxy on', () => {
  const vue = vueAll()
  assert.match(vue, /hidingEnabled: running\.value \|\| tun\.value/)
  assert.match(vue, /tested: testedNodes\.value/)
  assert.match(vue, /autoTestPending = true/)
  assert.match(vue, /testDelay\('全部'\)/)
  assert.match(vue, /已隐藏|hiddenSummary\(pageHidden\)/)
  assert.match(vue, /allHiddenReason\(pageHidden\)/)
})
test('Rust: infra delay failure + single instance, no new dependency', () => {
  const rs = read('../src-tauri/src/app.rs')
  assert.match(rs, /classify_delay_response/)
  assert.match(rs, /未记 Timeout/)
  assert.match(rs, /port_conflict_error/)
  assert.match(rs, /single_instance_gate/)
  assert.match(rs, /46620/)
  assert.doesNotMatch(read('../src-tauri/Cargo.toml'), /single-instance/)
})
test('Rust chunked 按字节解码 + proxies 兜底 + 前端不清空分组（订阅有节点页空回归）', () => {
  const rs = read('../src-tauri/src/app.rs')
  assert.match(rs, /fn decode_chunked\(body: &\[u8\]\)/)
  assert.doesNotMatch(rs, /chars\(\)\.take\(size\)/)
  assert.match(rs, /chunked_chinese_nodes/)
  assert.match(rs, /已回静态节点兜底/)
  const vue = read('../src/App.vue')
  assert.match(vue, /绝不清空已有分组/)
})
test('日志页: 默认最新在上 + core/error/traffic 分工标注 + traffic 时间说明', () => {
  const vue = vueAll()
  assert.match(vue, /logDesc = ref\(true\)/)
  assert.match(vue, /最新在上/)
  assert.match(vue, /core\.log（内核全级别/)
  assert.match(vue, /error\.log（只记错误/)
  assert.match(vue, /traffic\.log（流量，每小时整点追加/)
  assert.match(vue, /trafficLogTimeText/)
  assert.match(vue, /已记到/)
})
test('TUN 临时接管: 关 TUN 前最后学习 + 规则生效 + 系统代理独立不动', () => {
  const rs = read('../src-tauri/src/app.rs')
  assert.match(rs, /fn monitor_tun_learn\(shared: &SharedState, conns: &\[Value\], flush: bool\) -> usize/)
  assert.match(rs, /关 TUN 前先把最后一波连接学完/)
  assert.doesNotMatch(rs, /restore_proxy/)
  assert.doesNotMatch(rs, /已自动恢复系统代理/)
  assert.match(rs, /TUN 与系统代理独立/)
  assert.match(rs, /PROCESS-NAME,\{\},PROXY/)
})
test('开代理内核启动失败: 重试一次+回滚系统代理+开关下方可见错误', () => {
  const rs = read('../src-tauri/src/app.rs')
  const vue = read('../src/App.vue')
  assert.match(rs, /内核启动失败，1 秒后自动重试一次/)
  assert.match(rs, /打开失败已回滚系统代理设置/)
  assert.match(vue, /toggleError/)
  assert.match(vue, /系统代理未指向本软件、网络不受影响/)
})
test('TUN/系统代理开关均不弹确认框（打开系统代理直接接管，禁止 window.confirm/alert）', () => {
  const vue = read('../src/App.vue')
  assert.doesNotMatch(vue, /window\.confirm\(/)
  assert.doesNotMatch(vue, /window\.alert\(/)
  // 2026-12-24：系统代理与 Clash Verge 解耦，不再有冲突确认弹框/askConfirm/接管 force
  assert.doesNotMatch(vue, /askConfirm/)
  const toggleFn = vue.slice(vue.indexOf('async function toggle()'), vue.indexOf('// TUN 直接开关'))
  assert.doesNotMatch(toggleFn, /CONFLICT|askConfirm|toggle-force/)
  assert.match(toggleFn, /call\('toggle', !closing\)/)
  const tunFn = vue.slice(vue.indexOf('async function toggleTun'), vue.indexOf('// 无感切换'))
  assert.doesNotMatch(tunFn, /askConfirm/, 'TUN 开关不得弹确认框')
  assert.match(tunFn, /call\('tun', !tun\.value\)/)
  const rs = read('../src-tauri/src/app.rs')
  assert.match(rs, /TUN 开关请求/)
})
test('TUN提权启动禁止nohup（无终端直接退出）+启动互斥防双内核', () => {
  const rs = read('../src-tauri/src/app.rs')
  assert.doesNotMatch(rs, /format!\("nohup /)
  assert.match(rs, /perl -e 'use POSIX qw\(setsid\); setsid\(\); exec @ARGV'/)
  assert.match(rs, /claim_start/)
  assert.match(rs, /启动互斥/)
})
test('首页代理IP卡与内核卡同网格行，上下边框对齐', () => {
  const vue = vueAll()
  assert.match(vue, /p-card p-ip-card/)
  assert.match(vue, /p-card p-kernel-card/)
  assert.match(vue, /\.p-home \.p-kernel-card\{grid-column:1;grid-row:3/)
  assert.match(vue, /\.p-home \.p-ip-card\{grid-column:2;grid-row:3/)
  assert.match(vue, /\.p-home \.p-node-card\{grid-column:2;grid-row:1\/3/)
})
test('TUN特权助手免密：首次装助手，之后sudo -n开/关不再弹密码', () => {
  const rs = read('../src-tauri/src/app.rs')
  assert.match(rs, /PrivilegedHelperTools\/com\.guoyuan\.vueclashmimo\.helper/)
  assert.match(rs, /\/etc\/sudoers\.d\/vueclashmimo/)
  assert.match(rs, /NOPASSWD/)
  assert.match(rs, /visudo -cf/)
  assert.match(rs, /ensure_tun_helper/)
  assert.match(rs, /"\/usr\/bin\/sudo", &\["-n", TUN_HELPER_PATH, "start"\]\)/) // v3 无参数启动
  assert.match(rs, /"start",\s*&bin\.to_string_lossy\(\), &dir\.to_string_lossy\(\)/) // 老 v1/v2 沿用原参数免密
  assert.match(rs, /"\/usr\/bin\/sudo", &\["-n", TUN_HELPER_PATH, "stop"\]/)
  // 助手 v3 加固：只运行 root 属主内核副本、不接收调用方路径参数、配置按 SUDO_USER 推导并校验属主
  assert.match(rs, /TUN_HELPER_KERNEL/)
  assert.match(rs, /VueClashMimoV2\/mihomo/)
  assert.match(rs, /alive_pid/)
  assert.match(rs, /u="\$SUDO_USER"/)
  assert.doesNotMatch(rs, /\*\/mihomo-\*[^\n]*\*\/mihomo/)
  assert.match(rs, /let hv = tun_helper_version\(\)\.unwrap_or\(3\);/) // 只有老 v1/v2 才带 bin/dir/log，v3 恒无参数
})
test('TUN残留内核回收：端口被占先回收再启动，stop等端口释放', () => {
  const rs = read('../src-tauri/src/app.rs')
  assert.match(rs, /fn reclaim_stale_core/)
  assert.match(rs, /fn wait_ports_free/)
  assert.match(rs, /reclaim_stale_core\(shared, &occupied\)/)
  // 助手免密 stop 回收 root TUN 残留；lsof 占用进程须核实本应用 mihomo 才 kill
  assert.match(rs, /"\/usr\/sbin\/lsof"/)
  assert.match(rs, /cmd\.contains\("mihomo"\) \|\| !cmd\.contains\("VueClashMimoV2"\)/)
  // stop_core 提权分支等端口释放才返回，防关TUN恢复代理撞冲突
  assert.match(rs, /wait_ports_free\(shared, 5\)/)
  // 19091 TIME_WAIT 误判：bind失败须连接探测，连不上算空闲；回收多轮+KILL；冲突重试
  assert.match(rs, /connect_timeout/)
  assert.match(rs, /TIME_WAIT/)
  assert.match(rs, /"-9"/)
})
test('TUN接管验证+助手装好后绝不回退弹密码', () => {
  const rs = read('../src-tauri/src/app.rs')
  assert.match(rs, /fn verify_tun_takeover/)
  assert.match(rs, /inet 198\.19\.0\.1/)
  assert.doesNotMatch(rs, /inet 198\.18\.0\.1/)
  assert.match(rs, /"fake-ip-range":"198\.19\.0\.1\/16"/)
  assert.match(rs, /interface: \{\}/)
  assert.match(rs, /TUN 已接管数据包/)
  // 只有装助手那一处 osascript 提权；启动/停止/回收残留都不许再弹密码
  assert.equal((rs.match(/with administrator privileges/g) || []).length, 1)
})
test('启动互斥等待者接手启动，不直接报启动中', () => {
  const rs = read('../src-tauri/src/app.rs')
  assert.match(rs, /等待者应接手自己启动/)
  assert.match(rs, /if sh\.run\.claim_start\(\) \{\s*\n\s*break;/)
})
test('TUN对标ClashVerge: root内核常驻热重载，关TUN不杀内核', () => {
  const rs = read('../src-tauri/src/app.rs')
  assert.match(rs, /Clash Verge toggle_tun_mode 只 patch enable_tun_mode/)
  assert.match(rs, /sh\.run\.tun_hot_reload_only\(sh\.core_pid\)/)
  assert.match(rs, /TUN 已关闭（热重载，内核常驻未杀/)
  assert.match(rs, /if was_running && !elevated \{ stop_core\(shared\); \}/)
})
test('TUN失败隔离: 只回滚TUN配置，不杀内核、不动系统代理，关闭需确认路由已撤', () => {
  const rs = read('../src-tauri/src/app.rs')
  // 启动路径验证失败绝不 stop_core（旧写法会把内核停掉，让已开的系统代理指向死端口断网）
  assert.doesNotMatch(rs, /Err\(e\) => \{ stop_core\(shared\); return Err\(e\); \}/)
  assert.match(rs, /Err\(e\) => \{\s*\/\/ 只回滚 TUN 配置，绝不杀内核、不动系统代理/)
  assert.match(rs, /已回滚 TUN 配置，内核保持运行、系统代理未受影响/)
  assert.match(rs, /内核保持运行、系统代理未受影响/)
  // 开失败确保关、关失败恢复开；关闭要等 utun/分流路由真撤掉
  assert.match(rs, /let rollback_to = if on \{ false \} else \{ true \};/)
  assert.match(rs, /tun_takeover_iface\(&ifc, &ns, &rt\)\.is_none\(\) \{ removed = true; break; \}/)
  // ensure_core 对 TUN 失败不重试（重试会被“内核已在运行”掩盖成成功）
  assert.match(rs, /e\.contains\("未接管"\)/)
})
test('系统代理开关: 失效的本机冲突端口不算占用；关闭不还原别的软件留下的死快照', () => {
  const rs = read('../src-tauri/src/app.rs')
  assert.match(rs, /fn local_endpoint_alive\(host: &str, port: u16\) -> bool/)
  assert.match(rs, /!is_ours\(x, port\) && local_endpoint_alive\(host, p as u16\)/)
  assert.doesNotMatch(rs, /restore_snapshot|prev_snapshot/)
  assert.match(rs, /不再把接管前别的软件留下的快照还原回去/)
  assert.match(rs, /sh\.proxy_cache = None; \/\/ 强制重读/)
  assert.match(rs, /Instant::now\(\) \+ Duration::from_secs\(8\)/) // 8 秒预算内关代理与停内核并行
  assert.match(rs, /打开失败已回滚系统代理设置/)
})
test('退出兜底: SIGTERM/SIGINT 也清理系统代理与内核；接管确认不再说还原原设置', () => {
  const rs = read('../src-tauri/src/app.rs')
  assert.match(rs, /libc::signal\(libc::SIGTERM, h\)/)
  assert.match(rs, /libc::signal\(libc::SIGINT, h\)/)
  assert.match(rs, /install_term_cleanup\(shared\.clone\(\)\)/)
  assert.match(rs, /cleanup\(&shared\);\s*\n\s*std::process::exit\(0\)/)
  assert.match(read('../src-tauri/Cargo.toml'), /^libc = "0\.2"$/m)
  const vue = read('../src/App.vue')
  assert.doesNotMatch(vue, /还原原设置|还原旧设置/)
  assert.match(vue, /系统代理未指向本软件、网络不受影响/)
  assert.match(vue, /没有订阅，不能打开系统代理/)
})

test('抄ClashVerge 6条: RunState单一事实源+配置事务+内核常驻+模块拆分+IPC类型化+点测清单', () => {
  const rs = read('../src-tauri/src/app.rs')
  const runstate = read('../src-tauri/src/runstate.rs')
  const cfgtx = read('../src-tauri/src/config_tx.rs')
  const ipc = read('../src-tauri/src/ipc.rs')
  // 1 状态机单一事实源：散落标志位已删
  assert.match(runstate, /enum RunningMode/)
  assert.match(runstate, /should_resident/)
  assert.doesNotMatch(rs, /desired_running|core_starting|core_stopping|core_elevated/)
  assert.match(rs, /runState/)
  // 2 配置事务：校验→原子落盘→热重载→回滚，PUT 只在事务函数里
  assert.match(cfgtx, /commit_atomic/)
  assert.match(cfgtx, /rollback/)
  assert.match(rs, /mihomo -t/)
  assert.match(rs, /fn reload_config_tx/)
  assert.equal((rs.match(/PUT", "\/configs/g) || []).length, 2) // 事务内重载+回滚重载
  // 3 内核常驻：关代理不杀、启动即起、轮询自愈看 RunState
  assert.match(rs, /内核常驻未停/)
  assert.match(rs, /内核常驻，系统代理/)
  assert.match(rs, /should_resident\(has_sub, quitting\)/)
  // 4 模块拆分 + 六页组件
  for (const f of ['HomePage','NodesPage','SubscriptionsPage','RulesPage','LogsPage','SettingsPage','ConfirmDialog'])
    assert.ok(fs.existsSync(new URL('../src/components/'+f+'.vue', import.meta.url)), f)
  // 5 IPC 类型化 + 稳定错误码 + 44 通道表
  assert.match(ipc, /classify_error/)
  assert.match(ipc, /PORT_CONFLICT/)
  assert.match(rs, /known_channel/)
  // 6 真机点测清单
  assert.ok(fs.existsSync(new URL('../docs/真机点测清单.md', import.meta.url)))
})
test('接管前验节点真通+https测速，防接管后全机没网', () => {
  const rs = read('../src-tauri/src/app.rs')
  assert.doesNotMatch(rs, /http:\/\/www\.gstatic\.com/)
  assert.match(rs, /https:\/\/www\.gstatic\.com\/generate_204/)
  assert.match(rs, /verify_current_node_or_switch\(shared\)\?;\s*\n\s*let b = set_system_proxy/)
  assert.match(rs, /未接管系统代理，原代理设置保留/)
  assert.match(rs, /pick_fastest_alive_excluding\(&shared2, &cur\)/)
})

test('proxy IP: resident core queryable, failure visible + retry (not blank forever)',()=>{const vue=vueAll();assert.match(vue,/!coreRunning\.value && !running\.value && !tun\.value/);assert.doesNotMatch(vue,/系统代理\/TUN 未开，内核未运行，不查代理 IP/);assert.match(vue,/ipError\.value='查询失败：'/);assert.match(vue,/ipRetryAt=Date\.now\(\)\+15000/);assert.match(vue,/!ipInfo\.value\?\.ip && coreRunning\.value/);assert.match(vue,/p-ip-error/)});
test('CV逐行对照: 助手已装恒root常驻，TUN开关不换内核；助手v2认领/停残留', () => {
  const rs = read('../src-tauri/src/app.rs')
  // CV lifecycle startup_decision: Service Ready => Service（与TUN无关）
  assert.match(rs, /let use_elevated = cfg!\(target_os = "macos"\) && \(tun \|\| tun_helper_ready\(\)\)/)
  assert.doesNotMatch(rs, /if tun && cfg!\(target_os = "macos"\) \{\s*\n\s*let log = core_log_file/)
  // 认领残留后热重载同步配置
  assert.match(rs, /认领的残留 root 内核还跑着旧配置/)
  // 助手v3: pidfile丢失也能scan认领/stop，只认 root 属主且含本应用配置目录的 mihomo
  assert.match(rs, /helper v3/)
  assert.match(rs, /scan_pids\(\)/)
  assert.match(rs, /\$2 == 0 && \$0 ~ \/VueClashMimoV2/)
})

test('三者独立对标CV: 内核打开起退出停，TUN/系统代理互不读写', () => {
  const rs = read('../src-tauri/src/app.rs')
  const runstate = read('../src-tauri/src/runstate.rs')
  // CV: feat/proxy.rs 两开关各 patch 一字段; effects Tun=>ClashConfig, SystemProxy 独立
  assert.match(runstate, /pub fn should_resident\(&self, _has_sub: bool, quitting: bool\) -> bool \{\s*!quitting/)
  assert.match(rs, /内核以直连空配置常驻/)
  assert.match(rs, /删光订阅只热重载空配置，不杀内核、不动两开关/)
  assert.doesNotMatch(rs, /stop_system_proxy_only\(shared\); stop_core\(shared\); \}/)
  // TUN 通道内不许写系统代理
  const tun = rs.slice(rs.indexOf('"tun" => {'), rs.indexOf('"mode" => {'))
  assert.doesNotMatch(tun, /set_system_proxy/)
  assert.doesNotMatch(tun, /desired_proxy = true/)
  // 退出才停内核: cleanup 是唯一 stop_core 的退出路径
  assert.match(rs, /fn cleanup\(shared: &SharedState\)/)
})

test('热更新不读桌面不弹TCC权限框: hot_dist_dir在数据目录', () => {
  const rs = read('../src-tauri/src/app.rs')
  // 桌面是 TCC 保护目录，adhoc 签名每次打包身份变，读桌面每次启动弹权限框
  assert.doesNotMatch(rs, /join\("Desktop"\)/)
  assert.match(rs.slice(rs.indexOf('fn hot_dist_dir')), /data_dir\(\)\.join\("renderer-dist"\)/)
  // CARGO_MANIFEST_DIR 是编译机源码路径(=~/Desktop/VueClashMimoV2/src-tauri)，
  // core_bin/geo 无条件 exists() 探它=每次启动弹访问桌面。只许 debug 门控
  assert.match(rs, /#\[cfg\(debug_assertions\)\]\nfn dev_core_dir/)
  assert.match(rs, /#\[cfg\(not\(debug_assertions\)\)\]\nfn dev_core_dir\(\) -> Option<PathBuf> \{ None \}/)
  assert.equal((rs.match(/CARGO_MANIFEST_DIR/g) || []).length, 2) // 注释1+debug函数1，release零引用
  const coreBin = rs.slice(rs.indexOf('fn core_bin'), rs.indexOf('fn write_config'))
  assert.doesNotMatch(coreBin, /CARGO_MANIFEST_DIR/)
  assert.match(coreBin, /resource_dir\(\)/)
})

test('首页当前节点/代理IP右侧空白减小: 右列1.32fr不再1.75fr', () => {
  const vue = vueAll()
  assert.match(vue, /grid-template-columns:minmax\(300px,1\.18fr\) minmax\(0,1\.32fr\)/)
  assert.doesNotMatch(vue, /grid-template-rows:minmax\(0,1\.15fr\)[^\n]*1\.75fr/)
})

test('查IP启动竞态: 内核没起先ensure等拉起，不报内核未运行假失败', () => {
  const rs = read('../src-tauri/src/app.rs')
  const fn = rs.slice(rs.indexOf('fn proxy_info'), rs.indexOf('fn proxy_info') + 1200)
  assert.match(fn, /if let Err\(e\) = ensure_core\(shared\)/)
  assert.match(fn, /内核未运行且自动拉起失败/)
  assert.doesNotMatch(rs, /不为查 IP 另起内核/)
})

test('六页系统性紧凑: 字号/间距/行高收一档且不破对齐与列宽', () => {
  const vue = vueAll()
  const i = vue.indexOf('六页系统性紧凑')
  assert.ok(i > vue.indexOf('1.32fr'), '紧凑块必须在首页列宽块之后')
  const css = vue.slice(i)
  assert.match(css, /body\{font-size:14px;line-height:1\.4\}/)
  assert.match(css, /\.page-head\{flex-basis:46px;padding:0 14px\}/)
  assert.match(css, /\.page-body\{padding:6px 8px\}/)
  assert.match(css, /\.p-aside nav button\{[^}]*min-height:38px[^}]*font-size:15px\}/)
  assert.match(css, /\.switch\{width:42px;height:25px\}/)
  assert.match(css, /\.node\{height:48px/)
  assert.match(css, /\.rule-row\{[^}]*min-height:36px/)
  assert.match(css, /\.setting-row\{padding:4px 7px/)
  assert.match(css, /@media\(max-width:960px\)\{[\s\S]*\.p-brand-text b\{font-size:12px\}/)
  // 延迟浅色与 IP/内核同行对齐不动
  assert.match(vue, /\.delay\.g1\{color:#3F6212;background:#ECFCCB\}/)
  assert.match(vue, /\.p-home \.p-ip-card\{grid-column:2;grid-row:3/)
  assert.match(vue, /\.p-home \.p-kernel-card\{grid-column:1;grid-row:3/)
})

test('12:02真机四项: TUN分流路由验证/换节点落盘+root日志尾随/真流量接管验证/看门狗不抢回', () => {
  const rs = read('../src-tauri/src/app.rs')
  // TUN: macOS auto-route 分流路由走 utun、default 仍走 en1，只认 default 永远验不过；
  // 排除 127/8 时拆成 1、2/7、4/6…多条（12:14 真机实测），只认 0/1+128.0/1 两条也误杀，
  // 判定按覆盖面 >=90% + route get 8.8.8.8 界面
  assert.match(rs, /fn tun_takeover_iface/)
  assert.match(rs, /covered \* 10 >= \(1u64 << 32\) \* 9/)
  assert.match(rs, /"get", "8\.8\.8\.8"/)
  assert.doesNotMatch(rs, /half_low && half_high/)
  assert.match(rs, /tun_takeover_split_routes/)
  assert.doesNotMatch(rs, /无 198\.19\.0\.1 的 utun 或默认路由未走 utun/)
  // 自动切换落盘，重启不选回死节点
  const pick = rs.slice(rs.indexOf('fn pick_fastest_alive_excluding'), rs.indexOf('fn maybe_switch_on_timeout'))
  assert.match(pick, /o\.insert\("selectedNode"\.into\(\), json!\(name\)\)/)
  assert.match(pick, /save_state\(&sh\.state\)/)
  // root 内核日志直写文件：轮询尾随 core.log 查 dial 超时；查 IP 失败也触发换节点
  assert.match(rs, /fn tail_core_log_for_dial_timeout/)
  assert.match(rs, /tail_core_log_for_dial_timeout\(&shared\)/)
  assert.match(rs, /fn trigger_node_switch/)
  const pi = rs.slice(rs.indexOf('fn proxy_info'), rs.indexOf('// ---- 硬件信息'))
  assert.match(pi, /trigger_node_switch\(shared\)/)
  // 接管前真流量验证：查出口 IP，不只看 gstatic 测速
  const verify = rs.slice(rs.indexOf('fn verify_current_node_or_switch'), rs.indexOf('fn start_all'))
  assert.match(verify, /query_proxy_ip_once\(ip_port\)/)
  assert.doesNotMatch(verify, /delay_one_result/)
  // 看门狗与 Clash Verge 等互斥：其他软件占用（系统代理/TUN）时让出、不抢回、不杀内核
  assert.doesNotMatch(rs, /系统代理被关闭，自动恢复/)
  assert.doesNotMatch(rs, /已按开关状态重新接管回/)
  assert.match(rs, /检测到其他代理软件占用（\{\}），本软件互斥让出/)
  // root 内核存活真检查，不只看 pid 记录
  assert.match(rs, /Operation not permitted/)
})

test('2026-12-23 全量扫描修复回归: 原子state/脏规则跳过/写配置先验内核/关代理只关ours/退避/并行退出/热更新限流/内核配置保护/首页最小窗两列', () => {
  const rs = read('../src-tauri/src/app.rs')
  // P0 state.json 原子写 + .bak 恢复
  assert.match(rs, /static STATE_SAVE_SEQ: AtomicU64/)
  assert.match(rs, /state\.json\.tmp-\{\}-\{\}/)
  assert.match(rs, /f\.sync_all\(\)\?/)
  assert.match(rs, /json\.bak/)
  assert.match(rs, /已从备份 \{\} 恢复/)
  // P1 订阅脏规则（缺策略段）跳过，不再拼成 DOMAIN,PROXY；逻辑规则按括号深度拆
  assert.match(rs, /fn split_top_level\(s: &str\) -> Vec<String>/)
  assert.match(rs, /if parts\.len\(\) < 3 \{ continue; \}/)
  // P1 sidecar 日志管道空行不退出线程
  assert.match(rs, /Ok\(l\) => \{ if !l\.is_empty\(\) \{ push_log\(&shared2, &l\); \} \}/)
  // P1 自动拉起退避（连续失败次数 + 下次时间）
  assert.match(rs, /restart_fails: u32/)
  assert.match(rs, /restart_next_at: i64/)
  assert.match(rs, /1000i64 << sh\.restart_fails\.min\(6\)/)
  assert.match(rs, /300_000/)
  // P1 关闭系统代理只关指向本软件的 (服务,协议)（2026-12-25 起进一步收紧：只按 ProxyLease 租约服务）
  assert.match(rs, /关闭只关“指向本软件端口”的 \(服务, 协议\)/)
  assert.match(rs, /let Some\(lease\) = lease else/)
  assert.match(rs, /run_cmd\("networksetup", &\[off_cmd, &svc, "off"\]\)/)
  // P1 cleanup 并行：关代理与停内核互不阻塞
  assert.match(rs, /stop_system_proxy_only\(&shared2\); let _ = tx\.send/);
  assert.match(rs, /stop_core\(&shared3\); let _ = tx2\.send/)
  // P1 V1 种子下载后竞态热重载
  assert.match(rs, /if downloaded && core_running\(&s3\)/)
  // P2 write_config 二进制不存在直接报错不提交
  assert.match(rs, /找不到 mihomo 内核文件（配置未提交）/)
  // P2 save_kernel_config 保护控制口/listeners 与 tun.enable
  assert.match(rs, /由应用统一管理，不能修改（未保存）/)
  assert.match(rs, /TUN 开关请用首页「TUN 模式」切换/)
  // P2 热更新服务器限流/限行/写超时
  assert.match(rs, /static HOT_CONNS: std::sync::atomic::AtomicUsize/)
  assert.match(rs, /fn read_line_limited/)
  assert.match(rs, /set_write_timeout\(Some\(Duration::from_secs\(5\)\)\)/)
  // P2 单实例握手随机 nonce
  assert.match(rs, /fn single_nonce\(\) -> String/)
  assert.match(rs, /is_focus_response\(&buf, &nonce\)/)
  // P2 终端 rc：不存在且关闭跳过、循环清全部标记、备份+原子写
  assert.match(rs, /if !on && !existed \{ continue; \}/)
  assert.match(rs, /if existed \{ let _ = std::fs::copy\(&f, f\.with_extension\("vueclashmimo\.bak"\)\); \}/)
  // 性能：core_running 直接 libc::kill 探活
  assert.match(rs, /libc::kill\(pid as libc::pid_t, 0\)/)
  // UI：最小窗 880 仍两列首页
  const vue = vueAll()
  assert.match(vue, /@media \(min-width:760px\) and \(max-width:960px\)/)
  assert.match(vue, /最小窗首页两列/)
  assert.match(vue, /\.p-home-cols\{display:grid;grid-template-columns:minmax\(0,1\.05fr\) minmax\(0,1fr\)/)
})
test('2026-12-24 核心三件事: 热重载保留所选节点/系统代理互斥拒绝与IP同路径/系统代理+TUN+内核互不联动', () => {
  const rs = read('../src-tauri/src/app.rs')
  const vue = read('../src/App.vue')
  // 1) 每次 PUT /configs 热重载后立刻按 state 重新落节点选择（否则 Selector 重置成第一个节点：
  //    系统代理仍开着却走了死节点→打不开网，查 IP 与所选节点不一致；TUN 开关热重载同理）
  assert.match(rs, /Ok\(_\) => \{ apply_selection\(shared\); Ok\(\(\)\) \}/)
  assert.match(rs, /apply_selection\(shared\);\s*\n\s*push_log\(shared, &format!\("level=error 配置热重载失败/)
  const apply = rs.slice(rs.indexOf('fn apply_selection'), rs.indexOf('fn port_free'))
  assert.match(apply, /热重载后 Selector 会回到配置里的第一个成员/)
  assert.match(apply, /PUT", "\/proxies\/GLOBAL"/)
  assert.match(apply, /PUT", "\/proxies\/PROXY"/)
  assert.match(apply, /member\(&grp, &node\)/)
  assert.match(apply, /eq_ignore_ascii_case\("Selector"\)/)
  // 智能分组内切节点落盘；切模式后重新应用 PROXY/GLOBAL 选择
  assert.match(rs, /智能分组内切节点也要落盘/)
  assert.match(rs, /apply_selection\(shared\); \/\/ 全局=GLOBAL→PROXY→所选节点/)
  // 2) 查 IP 与接管前验证都走系统代理同一 mixed 端口：规则/全局=所选节点出口，直连=本地出口
  const verify = rs.slice(rs.indexOf('fn verify_current_node_or_switch'), rs.indexOf('fn start_all'))
  assert.match(verify, /let ip_port = state_port\(shared\) as u16;/)
  assert.doesNotMatch(verify, /ip_check_port/)
  const pi = rs.slice(rs.indexOf('fn proxy_info'), rs.indexOf('// ---- 硬件信息'))
  assert.match(pi, /let port = state_port\(shared\) as u16;/)
  assert.doesNotMatch(pi, /ip_check_port/)
  // 3) 打开系统代理与 Clash Verge 等其他代理软件互斥：对方占用时直接拒绝并保持原样，不抢不弹框
  const startAll = rs.slice(rs.indexOf('fn start_all'), rs.indexOf('fn monitor_tun_learn'))
  assert.doesNotMatch(startAll, /CONFLICT:|另一个代理软件正在管网络|另一个代理软件正在管/)
  assert.doesNotMatch(startAll, /if !force && !sibling_only/)
  assert.match(startAll, /if let Some\(other\) = foreign_occupancy\(shared\)/)
  assert.match(startAll, /本软件与它互斥、不能同时打开/)
  assert.match(startAll, /level=warning 打开系统代理已拒绝/)
  assert.doesNotMatch(rs, /CONFLICT:/)
  assert.doesNotMatch(vue, /CONFLICT:/)
  // 4) 系统代理开关不碰 TUN 状态；TUN 分支不碰系统代理；内核生命周期只跟 App 启动/退出
  assert.doesNotMatch(startAll, /insert\("tun"|run\.tun\s*=/)
  const stopProxy = rs.slice(rs.indexOf('fn stop_system_proxy_only'), rs.indexOf('fn require_subscription'))
  assert.doesNotMatch(stopProxy, /insert\("tun"|run\.tun\s*=|stop_core\(/)
  const tunBranch = rs.slice(rs.indexOf('"tun" => {'), rs.indexOf('"mode" => {'))
  assert.doesNotMatch(tunBranch, /set_system_proxy|start_all\(|stop_system_proxy_only|set_terminal_env/)
  assert.match(tunBranch, /TUN 与系统代理独立/)
  // 内核启动/停止只在 App setup/退出清理与异常自愈，不由系统代理或 TUN 开关触发（首次装助手升级 root 内核除外）
  const cleanup = rs.slice(rs.indexOf('fn cleanup(shared:'))
  assert.match(cleanup, /stop_core\(&shared3\)/)
  assert.match(rs, /run\.should_resident\(has_sub, quitting\)/)
  // 前端两个开关各自发自己的通道，互不调用
  const toggleFn = vue.slice(vue.indexOf('async function toggle()'), vue.indexOf('// TUN 直接开关'))
  assert.doesNotMatch(toggleFn, /toggleTun|'tun'/)
  const tunFn = vue.slice(vue.indexOf('async function toggleTun'), vue.indexOf('// 无感切换'))
  assert.doesNotMatch(tunFn, /call\('toggle'|'toggle'|set_system_proxy/)
})
test('2026-12-25 代理互斥规范: 只操作主用服务/ProxyLease/状态机/外部释放不自动恢复/诊断清理', () => {
  const rs = read('../src-tauri/src/app.rs')
  const runstate = read('../src-tauri/src/runstate.rs')
  const cfgtx = read('../src-tauri/src/config_tx.rs')
  const vue = read('../src/App.vue')
  const home = read('../src/components/HomePage.vue')

  // 1) 状态机：Off/Starting/Active/Yielded/Failed 单一事实源，desired_proxy 布尔字段已删
  assert.match(runstate, /pub enum ProxyState \{[\s\S]*?Off,[\s\S]*?Starting,[\s\S]*?Active,[\s\S]*?Yielded,[\s\S]*?Failed,/)
  assert.doesNotMatch(runstate, /pub desired_proxy: bool/)
  assert.doesNotMatch(rs, /desired_proxy\s*=/)
  assert.doesNotMatch(rs, /we_set_proxy/)
  assert.match(runstate, /pub fn desired_proxy\(&self\) -> bool \{\s*matches!\(self\.proxy_state, ProxyState::Active \| ProxyState::Starting\)/)
  assert.match(runstate, /pub fn begin_proxy_start\(&mut self\)/)
  assert.match(runstate, /pub fn mark_proxy_active\(&mut self, service: Option<String>\)/)
  assert.match(runstate, /pub fn mark_proxy_yielded\(&mut self, reason: impl Into<String>\)/)
  assert.match(runstate, /pub fn mark_proxy_off\(&mut self\)/)
  assert.match(runstate, /pub fn mark_proxy_failed\(&mut self, reason: impl Into<String>\)/)
  assert.match(runstate, /pub fn mark_external_released\(&mut self\)/)
  assert.match(runstate, /manual_required/)
  assert.match(runstate, /"proxyState": self\.proxy_state\.as_str\(\)/)
  assert.match(runstate, /"externalReleased": self\.proxy_external_released/)
  // 外部释放只置提示标记，绝不改回 Active/Starting
  const rel = runstate.slice(runstate.indexOf('pub fn mark_external_released'), runstate.indexOf('pub fn snapshot'))
  assert.doesNotMatch(rel, /self\.proxy_state\s*=\s*ProxyState::(Active|Starting)/)
  assert.match(rel, /ProxyState::Yielded/)
  assert.match(rel, /self\.proxy_external_released\s*=\s*true/)

  // 2) ProxyLease：记录 V2 实际写入的服务/host/port/generation/协议项
  assert.match(rs, /struct ProxyLease \{[\s\S]*?service: String,[\s\S]*?host: String,[\s\S]*?port: u16,[\s\S]*?generation: u64,[\s\S]*?web: bool,[\s\S]*?secure: bool,[\s\S]*?socks: bool,/)
  assert.match(rs, /fn from_state\(service: String, host: String, port: u16, generation: u64, st: &Value\) -> Self/)
  assert.match(rs, /fn has\(&self, kind: &str\) -> bool/)
  assert.match(rs, /fn any\(&self\) -> bool \{ self\.web \|\| self\.secure \|\| self\.socks \}/)
  assert.match(rs, /proxy_lease: Option<ProxyLease>/)
  assert.match(rs, /fn kind_ours\(st: &Value, kind: &str, port: u64\) -> bool/)
  assert.match(rs, /fn release_lease_entries\(lease: &ProxyLease\) -> Result<\(\), String>/)
  assert.match(rs, /fn rollback_written_service\(svc: &str, kinds: &\[&'static str\], port: u64\)/)
  // 租约只在回读成功且指向本软件端口后写入
  const ssp = rs.slice(rs.indexOf('fn set_system_proxy('), rs.indexOf("const MARK: &str"))
  assert.match(ssp, /let all_ours = \["web", "secure", "socks"\]\.iter\(\)\.all\(\|k\| kind_ours\(&after, k, port\)\)/)
  assert.match(ssp, /ProxyLease::from_state\(svc0\.clone\(\), "127\.0\.0\.1"\.into\(\), port as u16, gen, &after\)/)
  assert.match(ssp, /shared\.lock\(\)\.unwrap\(\)\.proxy_lease = Some\(lease\)/)

  // 3) P0 开启：强制实时主用服务；不遍历 mac_services；写前写后确认；变化则回滚
  assert.match(rs, /fn active_service_name_fresh\(\) -> Option<String>/)
  assert.match(rs, /fn service_proxy_state_raw\(svc: &str\) -> Value/)
  assert.match(rs, /fn active_proxy_state_fresh\(\) -> Value/)
  assert.match(ssp, /let Some\(svc0\) = active_service_name_fresh\(\) else \{/)
  assert.match(ssp, /无法识别当前主用网络服务，未修改任何系统代理设置（不回退为操作全部服务）/)
  assert.match(ssp, /run_cmd\("networksetup", &\[set_proxy, &svc0, "127\.0\.0\.1", &ps\]\)/)
  assert.match(ssp, /主用网络服务在操作期间发生变化/)
  assert.match(ssp, /主用网络服务在写入过程中发生变化/)
  assert.match(ssp, /rollback_written_service\(&svc0, &wrote_kinds, port\)/)
  assert.doesNotMatch(ssp, /mac_services\(\)/)
  // 开启前若主用服务已有外部活代理 → 拒绝且不覆盖（已写入本次的会先回滚）
  assert.match(ssp, /if !live\.is_empty\(\) \{\s*rollback_written_service\(&svc0, &wrote_kinds, port\);\s*return Err\(format!\("当前主用服务 \{\} 正被其他代理软件占用/)

  // 4) P1 关闭：只按租约服务/协议，且仅当前仍指向本软件端口才关；CV 写的 7897 不动
  assert.match(ssp, /let lease = shared\.lock\(\)\.unwrap\(\)\.proxy_lease\.clone\(\)/)
  assert.match(ssp, /let Some\(lease\) = lease else \{\s*return Ok\("未持有系统代理租约，未修改任何网络服务"/)
  assert.match(ssp, /let before = service_proxy_state_raw\(&svc\)/)
  assert.match(ssp, /if lease\.has\(kind\) && kind_ours\(&before, kind, lp\) \{/)
  assert.match(ssp, /已被 Clash Verge 改为 7897 的保持不动/)
  // 日常生活开关不清理旧版残留；诊断只读扫描 + 用户确认清理是独立通道
  assert.match(rs, /fn scan_proxy_leftovers\(shared: &SharedState\) -> Value/)
  assert.match(rs, /fn cleanup_proxy_leftovers\(shared: &SharedState, arg: &Value\) -> Result<Value, String>/)
  assert.match(rs, /"proxy-leftovers" => Ok\(scan_proxy_leftovers\(shared\)\)/)
  assert.match(read('../src-tauri/src/ipc.rs'), /"proxy-leftovers"/)
  assert.match(read('../src-tauri/src/ipc.rs'), /"cleanup-proxy-leftovers"/, '新通道必须登记进 ipc 白名单，否则 dispatch 报未知接口')
  assert.match(rs, /"cleanup-proxy-leftovers" => cleanup_proxy_leftovers\(shared, arg\)/)
  assert.match(rs, /未指定要清理的网络服务（先检测并向用户展示，再由用户确认清理）/)
  assert.match(rs, /for svc in mac_services\(\) \{/)
  const clean = rs.slice(rs.indexOf('fn cleanup_proxy_leftovers'), rs.indexOf('// 端口/内核配置变化后'))
  assert.match(clean, /if lease_svc\.as_deref\(\) == Some\(svc\.as_str\(\)\) \|\| active\.as_deref\(\) == Some\(svc\.as_str\(\)\) \{ continue; \}/)
  assert.match(clean, /if kind_ours\(&st, kind, port\) \{/)
  assert.match(clean, /已按用户确认清理旧版代理残留/)

  // 5) P1 冲突检测统一只看主用服务；主用未知不回退全服务
  assert.match(rs, /enum ProxyOwner \{ Ours, Off, Other\(String\), Unknown \}/)
  assert.match(rs, /fn proxy_owner\(states: &Value, port: u64\) -> ProxyOwner/)
  assert.match(rs, /fn proxy_is_ours\(states: &Value, port: u64\) -> bool/)
  assert.match(rs, /if let Some\(svc\) = detect_active_service\(\) \{\s*json!\(\[service_proxy_state_raw\(&svc\)\]\)/)
  assert.match(rs, /fn detect_active_service\(\) -> Option<String>/)
  assert.match(rs, /"\/sbin\/route", &\["-n", "get", "default"\]/)
  assert.match(rs, /"-listnetworkserviceorder"/)
  // 识别失败时 active_proxy_state_fresh 返回空数组（不静默扫描全部服务）
  assert.match(rs, /fn active_proxy_state_fresh\(\) -> Value \{[\s\S]*?json!\(\[\]\)/)

  // 6) P1 缓存：普通 UI 5 秒缓存，关键操作强制刷新
  assert.match(rs, /static ACTIVE_SERVICE_CACHE: Mutex<Option<\(i64, Option<String>\)>>/)
  assert.match(rs, /fn active_service_name\(\) -> Option<String> \{[\s\S]*?if now_ms\(\) - t < 5000 \{ return v\.clone\(\); \}/)
  assert.match(rs, /fn active_service_name_fresh\(\) -> Option<String> \{\s*let pick = detect_active_service\(\);/)
  assert.match(ssp, /active_service_name_fresh\(\)/)
  assert.match(rs, /fn foreign_occupancy\(shared: &SharedState\) -> Option<String> \{\s*let port = state_port\(shared\);\s*let states = active_proxy_state_fresh\(\);/)

  // 7) P1 看门狗：5 秒只读检测；外部占用让出；外部释放只提示保持 Yielded；绝不自动恢复/杀进程/改 7897
  assert.match(rs, /fn foreign_occupancy\(shared: &SharedState\) -> Option<String>/)
  assert.match(rs, /其他代理软件正在使用系统代理/)
  assert.match(rs, /其他代理软件的 TUN 正在接管流量/)
  const wd = rs.slice(rs.indexOf('fn watchdog_loop'), rs.indexOf('// ---- 订阅下载'))
  assert.match(wd, /Duration::from_secs\(5\)/)
  assert.match(wd, /let states = active_proxy_state_fresh\(\);/)
  assert.match(wd, /let ftun = foreign_tun_takeover_system\(\);/)
  assert.match(wd, /sh\.run\.mark_proxy_yielded\(what\.clone\(\)\)/)
  assert.match(wd, /检测到其他代理软件占用（\{\}），本软件互斥让出/)
  assert.match(wd, /sh\.run\.mark_external_released\(\)/)
  assert.match(wd, /外部代理已释放，本软件保持已让出、不自动恢复；请手动点击「系统代理」开启/)
  // 看门狗严格只读：绝不调用 set_system_proxy（开或关都不行）、不直接跑 networksetup 写命令、不抢回/不杀进程
  assert.doesNotMatch(wd, /set_system_proxy\s*\(/)
  assert.doesNotMatch(wd, /run_cmd\s*\(/)
  assert.doesNotMatch(wd, /getwebproxystate|setwebproxy|setsecurewebproxy|setsocksfirewallproxy/)
  assert.doesNotMatch(wd, /start_all\(/)
  assert.doesNotMatch(wd, /proxy_reassert_at/)
  assert.doesNotMatch(wd, /pkill|killall|kill\(/)
  assert.doesNotMatch(wd, /"7897"|:7897/)
  assert.match(wd, /看门狗严格只读，绝不写 Wi-Fi 系统代理配置/)
  assert.match(wd, /看门狗只读不动系统代理配置、不抢不清理/)
  assert.match(wd, /sh\.proxy_lease = None; \/\/ 只作废内部租约记录，不调用任何 networksetup 写操作/)
  assert.match(wd, /o\.insert\("tun"\.into\(\), json!\(false\)\)/)
  const wdRel = wd.slice(wd.indexOf('// 外部代理已释放'), wd.indexOf('if !active_known'))
  assert.match(wdRel, /mark_external_released\(\)[\s\S]*?continue;/)
  assert.doesNotMatch(wdRel, /set_system_proxy|set_terminal_env\(&shared, true\)|mark_proxy_active|start_all/)
  // 开启入口：只有用户手动点击 start_all 才从 Yielded → Starting 并重新做完整冲突检查
  const startAll = rs.slice(rs.indexOf('fn start_all'), rs.indexOf('fn monitor_tun_learn'))
  assert.match(startAll, /sh\.run\.begin_proxy_start\(\)/)
  assert.match(startAll, /if active_service_name_fresh\(\)\.is_none\(\) \{/)
  assert.match(startAll, /if let Some\(other\) = foreign_occupancy\(shared\) \{/)
  assert.match(startAll, /sh\.run\.mark_proxy_yielded\(msg\.clone\(\)\)/)
  assert.match(startAll, /本软件与它互斥、不能同时打开，本次未改动任何系统代理设置/)
  assert.match(startAll, /level=warning 打开系统代理已拒绝/)
  assert.match(startAll, /verify_current_node_or_switch\(shared\)\?;/)
  assert.match(startAll, /let b = set_system_proxy\(shared, true\)\?;/)
  assert.match(startAll, /if lease_exists \{ let _ = set_system_proxy\(shared, false\); \}/)
  assert.match(startAll, /mark_proxy_active\(svc\)/)
  assert.doesNotMatch(startAll, /CONFLICT:/)
  assert.doesNotMatch(startAll, /insert\("tun"|run\.tun\s*=/)
  const stopProxy = rs.slice(rs.indexOf('fn stop_system_proxy_only'), rs.indexOf('fn require_subscription'))
  assert.doesNotMatch(stopProxy, /insert\("tun"|run\.tun\s*=|stop_core\(/)
  assert.match(stopProxy, /内核常驻未停/)
  const tunBranch = rs.slice(rs.indexOf('"tun" => {'), rs.indexOf('"mode" => {'))
  assert.doesNotMatch(tunBranch, /set_system_proxy|start_all\(|stop_system_proxy_only|set_terminal_env/)
  assert.match(tunBranch, /TUN 与系统代理独立/)

  // 8) P1 TUN 检测增强：IPv4 覆盖 + IPv6 路由/接口 + VPN 归属 + 进程归属
  assert.match(rs, /fn foreign_tun_takeover\(ifconfig: &str, netstat4: &str, netstat6: &str, route4_default: &str,/)
  assert.match(rs, /fn foreign_tun_takeover_system\(\) -> Option<String>/)
  assert.match(rs, /"\/usr\/sbin\/netstat", &\["-rn", "-f", "inet6"\]/)
  assert.match(rs, /"get", "2001:4860:4860::8888"/)
  assert.match(rs, /"\/usr\/sbin\/scutil", &\["--nc", "list"\]/)
  assert.match(rs, /vpn_connected/)
  assert.match(rs, /other_proxy_running/)
  assert.match(rs, /verge-mihomo/)
  assert.match(rs, /inet6 /)
  assert.match(rs, /未知 utun，按外部接管处理/)
  assert.match(rs, /fn foreign_tun_takeover_system\(\) -> Option<String>/)
  assert.match(rs, /TUN 未开启：\{\}。本软件与它互斥、不能同时打开/)
  assert.match(rs, /level=warning 开启 TUN 已拒绝/)
  assert.match(rs, /TUN 未开启：无法识别当前主用网络服务，未改动 TUN 与系统代理设置/)

  // 9) state 接口 & 前端：只展示后端状态，不自判所有权；外部释放提示手动开启；失败原因可见
  assert.match(rs, /let system_on = proxy_is_ours\(&states, port\);/)
  assert.match(rs, /out\.insert\("systemProxyOwner"\.into\(\)/)
  assert.match(rs, /out\.insert\("systemProxyOther"\.into\(\)/)
  assert.match(rs, /out\.insert\("activeServiceNow"\.into\(\)/)
  assert.match(rs, /out\.insert\("runState"\.into\(\), sh\.run\.snapshot\(sh\.core_pid\)\)/)
  assert.match(vue, /proxyOther\.value = s\.systemProxyOwner === 'other'/)
  assert.match(vue, /proxyState\.value = s\.runState\?\.proxyState/)
  assert.match(vue, /externalReleased\.value = !!s\.runState\?\.externalReleased/)
  assert.match(vue, /activeService\.value = s\.activeServiceNow/)
  assert.match(home, /外部代理已释放，V2 未自动恢复，请手动点击开启。/)
  assert.match(home, /当前主用服务：/)
  assert.match(home, /系统代理归属：/)
  assert.match(home, /V2 状态：/)
  assert.match(home, /本软件与它互斥未抢占/)
  assert.match(read('../src/components/SettingsPage.vue'), /旧版代理残留诊断/)
  assert.match(read('../src/components/SettingsPage.vue'), /确认清理/)
  assert.match(vue, /call\('proxy-leftovers'\)/)
  assert.match(vue, /call\('cleanup-proxy-leftovers', \{ services:/)
  assert.match(home, /proxyOwnerText/)
  assert.match(home, /proxyStateText/)
  const toggleFn = vue.slice(vue.indexOf('async function toggle()'), vue.indexOf('// TUN 直接开关'))
  assert.match(toggleFn, /call\('toggle', !closing\)/)
  assert.doesNotMatch(toggleFn, /systemProxyOwner|proxyOwner\s*===/)

  // 10) config_tx 并发事务锁：写配置统一串行，指纹只在原子提交成功后更新
  assert.match(cfgtx, /static TX_LOCK: Mutex<\(\)>/)
  assert.match(cfgtx, /pub fn lock_tx\(\) -> TxGuard/)
  assert.match(cfgtx, /fn tx_serialized_under_concurrency/)
  assert.match(rs, /let _tx = crate::config_tx::lock_tx\(\);/)
  assert.match(rs, /fn write_config_unlocked\(shared: &SharedState\) -> Result<PathBuf, String>/)
  const wcu = rs.slice(rs.indexOf('fn write_config_unlocked'), rs.indexOf('fn reload_config_tx'))
  assert.match(wcu, /commit_atomic\(&dir, &tmp\)[\s\S]*?config_fingerprint = fp/)
  assert.doesNotMatch(wcu, /config_fingerprint = fp;[\s\S]*?commit_atomic/)
})
