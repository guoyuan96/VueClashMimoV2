// 节点页隐藏规则（纯函数，可单测）：
// - 系统代理/TUN 关闭时：全部节点显示，绝不隐藏（哪怕历史测过 Timeout 或 >500ms）。
// - 系统代理/TUN 开启后自动测速；只有本轮测过（ctx.tested 里有）的 Timeout / >500ms 慢节点才隐藏。
// - 历史记录（delays 里的 0、timeoutCounts）本身不隐藏节点；内核未起/端口冲突测速失败
//   不在结果里、也不进 tested，所以不会被记 Timeout、不会隐藏。
// - 隐藏了多少必须在节点页显示出来，全藏时显示原因，不能订阅有节点、节点页一片空白。
// ctx: { hidingEnabled, tested: Set|Array, currentNode, chain: string[],
//        testing: Set|Array, delays: {}, timeoutCounts: {}, effDelay: (n)=>ms }
export const SLOW_HIDE_MS = 500

const inSet = (s, n) => {
  if (!s) return false
  return typeof s.has === 'function' ? s.has(n) : s.includes(n)
}
// 隐藏总开关：代理/TUN 开着、且这个节点本轮真测过，才允许隐藏
const mayHide = (n, ctx) => !!ctx?.hidingEnabled && inSet(ctx?.tested, n)

// Timeout 隐藏：本轮测过且连不通（delays 里有 0，或持久化 Timeout 计数 >0），当前节点/测试中除外
export function isTimeoutHidden(n, ctx) {
  if (!n || !mayHide(n, ctx) || n === ctx?.currentNode || inSet(ctx?.testing, n)) return false
  if ((ctx?.effDelay?.(n) || 0) > 0) return false
  return (n in (ctx?.delays || {})) || ((ctx?.timeoutCounts || {})[n] || 0) > 0
}

// 慢节点隐藏：本轮测过且 >500ms，当前节点/当前链路/测试中除外
export function isSlowHidden(n, ctx) {
  if (!n || !mayHide(n, ctx) || n === ctx?.currentNode || inSet(ctx?.testing, n)) return false
  if ((ctx?.chain || []).includes(n)) return false
  return (ctx?.effDelay?.(n) || 0) > SLOW_HIDE_MS
}

export function isHiddenNode(n, ctx) {
  return isTimeoutHidden(n, ctx) || isSlowHidden(n, ctx)
}

// 对一组（已搜索过滤的）节点算账：visible + timeout + slow = total，必须对得上
export function hiddenStats(nodes, ctx) {
  const list = [...new Set(nodes || [])]
  let timeout = 0, slow = 0
  for (const n of list) {
    if (isTimeoutHidden(n, ctx)) timeout++
    else if (isSlowHidden(n, ctx)) slow++
  }
  const hidden = timeout + slow
  return {
    total: list.length,
    visible: list.length - hidden,
    timeout,
    slow,
    hidden,
    allHidden: list.length > 0 && hidden === list.length,
  }
}

// 已隐藏摘要文案；没隐藏返回空串，界面不显示
export function hiddenSummary(stats) {
  if (!stats || !stats.hidden) return ''
  return `已隐藏 ${stats.hidden} 个（Timeout ${stats.timeout} · >${SLOW_HIDE_MS}ms ${stats.slow}）`
}

// 全部被隐藏时的原因文案；不是全藏返回空串
export function allHiddenReason(stats) {
  if (!stats?.allHidden) return ''
  return `订阅里有 ${stats.total} 个节点，但本轮测速后全被隐藏了：Timeout ${stats.timeout} 个、>${SLOW_HIDE_MS}ms 慢节点 ${stats.slow} 个。关掉系统代理/TUN 可全部显示，或点「延迟测试」重新测，测通或变快的会自动显示。`
}

// 测速结果合并：只收有限数字（>0 延迟、0 真 Timeout）；
// 内核未起/端口冲突等基础设施失败后端不返回该节点，界面这边再挡一层：
// null/undefined/NaN/负数/字符串一律不写进 delays，绝不因为测速通道失败把节点记成 Timeout 隐藏。
export function mergeDelayResults(delays, results) {
  const next = { ...(delays || {}) }
  for (const [n, v] of Object.entries(results || {})) {
    if (typeof v === 'number' && Number.isFinite(v) && v >= 0) next[n] = v
  }
  return next
}

// 本轮真测过的节点集合：只有拿到有限数字结果的才算测过（基础设施失败不在结果里，不算）
export function testedFromResults(prevTested, results) {
  const next = new Set(prevTested || [])
  for (const [n, v] of Object.entries(results || {})) {
    if (typeof v === 'number' && Number.isFinite(v) && v >= 0) next.add(n)
  }
  return next
}

// Timeout 计数更新：同上，只认有限数字；测通清零、真 Timeout +1、基础设施失败（不在结果里）不动
export function nextTimeoutCounts(counts, results) {
  const next = { ...(counts || {}) }
  if (Object.keys(next).length > 1000) {
    for (const k of Object.keys(next)) if (!(k in (results || {}))) delete next[k]
  }
  for (const [n, v] of Object.entries(results || {})) {
    if (typeof v !== 'number' || !Number.isFinite(v) || v < 0) continue
    if (v > 0) delete next[n]
    else next[n] = (next[n] || 0) + 1
  }
  return next
}
