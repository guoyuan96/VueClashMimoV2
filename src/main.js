import { createApp } from 'vue'
import App from './App.vue'
import { invoke } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'

// V2 桥接：界面代码与 Electron 版一致（window.api.invoke/on），底层换 Tauri。
// Tauri 拒绝时给的是字符串，统一包成 Error，界面 e.message 才能读到真错误。
// 错误分两类（2026-12-21 空白页教训）：
//  1) 业务错误（bridge 通道失败、订阅/内核/代理 IP 等）：只回传后端写 logs/error.log，
//     界面不弹框、不闪（首页红错误框已按用户要求删除，不要加回来）。
//  2) 全局/致命错误（mount 抛错、Vue errorHandler、未捕获异常、未处理 Promise 拒绝、
//     启动自检发现空白）：DOM 弹框显示真错误 + 同样回传 client-error 写 error.log，
//     不能再整页空白没任何提示。同错 60 秒只弹一次，关掉后轮询重复抛也不刷屏。
// 回传本身失败（例如 ACL 没放行、非 Tauri 环境 __TAURI_INTERNALS__ 不存在时 invoke
// 会同步抛 TypeError 不是 rejected Promise）必须 try/catch 静默，不递归报错。
let lastReported = '', lastReportedAt = 0
function reportError(text) {
  const msg = String(text || '').slice(0, 2000)
  if (!msg || (msg === lastReported && Date.now() - lastReportedAt < 60000)) return
  lastReported = msg; lastReportedAt = Date.now()
  try {
    const p = invoke('bridge', { channel: 'client-error', arg: msg })
    if (p && typeof p.catch === 'function') p.catch(() => {})
  } catch { /* bridge 进不去时静默，弹框本身已把错误显示给用户 */ }
}

// bridge/业务类错误只写 log 不弹框：通道失败在 window.api.invoke 里已回传，
// 这里再拦一层，避免未被业务代码接住的 bridge 拒绝变成弹框刷屏。
const isBridgeBusinessError = msg =>
  /__TAURI_INTERNALS__|Command bridge not allowed|通道 .+ 失败|事件监听 .+ 失败|接口未加载|Tauri 桥接/.test(msg)

let lastPopup = '', lastPopupAt = 0
function showGlobalError(text) {
  const msg = String(text || '界面未知错误').slice(0, 2000)
  reportError(`全局错误：${msg}`)
  if (isBridgeBusinessError(msg)) return
  if (msg === lastPopup && Date.now() - lastPopupAt < 60000) return
  lastPopup = msg; lastPopupAt = Date.now()
  try {
    let overlay = document.getElementById('global-error-overlay')
    if (!overlay) {
      overlay = document.createElement('div')
      overlay.id = 'global-error-overlay'
      overlay.setAttribute('role', 'alertdialog')
      overlay.setAttribute('aria-label', '界面出错')
      overlay.style.cssText = 'position:fixed;inset:0;z-index:2147483647;display:flex;align-items:center;justify-content:center;background:rgba(28,28,30,.45);font-family:-apple-system,BlinkMacSystemFont,"PingFang SC","Microsoft YaHei",sans-serif'
      const card = document.createElement('div')
      card.style.cssText = 'max-width:min(560px,calc(100vw - 48px));max-height:calc(100vh - 48px);overflow:auto;background:#fff;color:#1c1c1e;border-radius:16px;padding:20px 22px;box-shadow:0 18px 50px rgba(0,0,0,.28);border-top:4px solid #ff3b30'
      const title = document.createElement('div')
      title.textContent = '界面出错'
      title.style.cssText = 'font-size:17px;font-weight:700;margin-bottom:10px'
      const body = document.createElement('div')
      body.id = 'global-error-message'
      body.style.cssText = 'font-size:13px;line-height:1.6;white-space:pre-wrap;word-break:break-word'
      const note = document.createElement('div')
      note.textContent = '错误已记入 ~/Library/Application Support/VueClashMimoV2/logs/error.log'
      note.style.cssText = 'font-size:12px;color:#6e6e73;margin-top:12px;word-break:break-all'
      const close = document.createElement('button')
      close.type = 'button'
      close.textContent = '关闭'
      close.style.cssText = 'margin-top:16px;padding:7px 22px;border:1px solid rgba(0,122,255,.5);border-radius:999px;background:#fff;color:#007aff;font-size:14px;cursor:pointer'
      close.addEventListener('click', () => overlay.remove())
      card.append(title, body, note, close)
      overlay.appendChild(card)
      document.body.appendChild(overlay)
    }
    // 只用 textContent 写错误文本，错误内容不进 DOM 解析
    overlay.querySelector('#global-error-message').textContent = msg
  } catch { /* DOM 还没就绪等极端情况：错误已回传 log，不能再抛 */ }
}

window.addEventListener('error', e => {
  // 图片/样式等资源加载失败不是致命错误，只写 log 不弹框
  if (e.target && e.target !== window) { reportError(`资源加载失败：${e.target.src || e.target.href || e.target.tagName || ''}`); return }
  showGlobalError(e.error?.message || e.message || '界面未捕获错误')
})
window.addEventListener('unhandledrejection', e => {
  showGlobalError(e.reason?.message || String(e.reason || '界面未处理 Promise 拒绝'))
})

window.api = {
  invoke: async (ch, arg) => {
    try { return await invoke('bridge', { channel: ch, arg: arg === undefined ? null : arg }) }
    catch (e) {
      const err = e instanceof Error ? e : new Error(typeof e === 'string' ? e : (e?.message || JSON.stringify(e)))
      // 业务错误只写 error.log，不弹框
      if (ch !== 'client-error') reportError(`通道 ${ch} 失败：${err.message}`)
      throw err
    }
  },
  on: (ch, fn) => {
    try {
      const p = listen(ch, e => fn(e.payload))
      if (p && typeof p.catch === 'function') p.catch(e => reportError(`事件监听 ${ch} 失败：${e?.message || e}`))
    } catch (e) { reportError(`事件监听 ${ch} 失败：${e?.message || e}`) }
  }
}

try {
  const app = createApp(App)
  app.config.errorHandler = (err, _instance, info) => {
    showGlobalError(`Vue 错误（${info || '未知阶段'}）：${err?.message || err}`)
  }
  app.mount('#app')
  // 启动自检：mount 没抛错不等于界面渲染出来了。下一帧查 #app 是否真有内容，
  // 空白就弹框+写 log，并把结果挂到 window 上供渲染测试（npm run test:render）断言。
  requestAnimationFrame(() => {
    const el = document.getElementById('app')
    const text = el?.innerText || ''
    const ok = !!el && el.children.length > 0 && text.includes('ClashMimoV2')
    window.__CLASHMIMO_V2_SELF_CHECK__ = { ok, mounted: true, textLength: text.length }
    if (!ok) showGlobalError('启动自检失败：界面挂载后仍是空白（#app 无内容或无 ClashMimoV2 品牌名）')
  })
} catch (e) {
  window.__CLASHMIMO_V2_SELF_CHECK__ = { ok: false, mounted: false, textLength: 0 }
  showGlobalError(`界面启动失败：${e?.message || e}`)
}
