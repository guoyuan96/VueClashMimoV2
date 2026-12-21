
import test from 'node:test'; import assert from 'node:assert'; import fs from 'node:fs';
const read=p=>fs.readFileSync(new URL(p,import.meta.url),'utf8');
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
  const vue = read('../src/App.vue')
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
  const vue = read('../src/App.vue')
  assert.match(vue, /logDesc = ref\(true\)/)
  assert.match(vue, /最新在上/)
  assert.match(vue, /core\.log（内核全级别/)
  assert.match(vue, /error\.log（只记错误/)
  assert.match(vue, /traffic\.log（流量，每小时整点追加/)
  assert.match(vue, /trafficLogTimeText/)
  assert.match(vue, /已记到/)
})
test('TUN 临时接管: 关 TUN 前最后学习 + 自动恢复系统代理 + 规则生效', () => {
  const rs = read('../src-tauri/src/app.rs')
  assert.match(rs, /fn monitor_tun_learn\(shared: &SharedState, conns: &\[Value\], flush: bool\) -> usize/)
  assert.match(rs, /关 TUN 前先把最后一波连接学完/)
  assert.match(rs, /let restore_proxy = !on && has_sub;/)
  assert.match(rs, /已自动恢复系统代理/)
  assert.match(rs, /PROCESS-NAME,\{\},PROXY/)
})
test('开代理内核启动失败: 重试一次+回滚系统代理+开关下方可见错误', () => {
  const rs = read('../src-tauri/src/app.rs')
  const vue = read('../src/App.vue')
  assert.match(rs, /内核启动失败，1 秒后自动重试一次/)
  assert.match(rs, /打开失败已回滚系统代理设置/)
  assert.match(vue, /toggleError/)
  assert.match(vue, /系统代理已回滚未指向本软件/)
})
