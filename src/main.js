import { createApp } from 'vue'
import App from './App.vue'
import { invoke } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'

// V2 桥接：界面代码与 Electron 版一致（window.api.invoke/on），底层换 Tauri。
// Tauri 拒绝时给的是字符串，统一包成 Error，界面 e.message 才能读到真错误。
// 界面错误回传后端写 logs/error.log（同错 60 秒只报一次，轮询失败不刷屏、不闪界面）；
// 回传本身失败（例如 ACL 没放行时 bridge 根本进不去）就静默，不递归报错。
let lastReported = '', lastReportedAt = 0
function reportError(text) {
  const msg = String(text || '').slice(0, 2000)
  if (!msg || (msg === lastReported && Date.now() - lastReportedAt < 60000)) return
  lastReported = msg; lastReportedAt = Date.now()
  invoke('bridge', { channel: 'client-error', arg: msg }).catch(() => {})
}
window.addEventListener('error', e => reportError(e.message || '界面未捕获错误'))
window.addEventListener('unhandledrejection', e => reportError(e.reason?.message || e.reason || '界面未处理 Promise 拒绝'))

window.api = {
  invoke: async (ch, arg) => {
    try { return await invoke('bridge', { channel: ch, arg: arg === undefined ? null : arg }) }
    catch (e) {
      const err = e instanceof Error ? e : new Error(typeof e === 'string' ? e : (e?.message || JSON.stringify(e)))
      if (ch !== 'client-error') reportError(`通道 ${ch} 失败：${err.message}`)
      throw err
    }
  },
  on: (ch, fn) => { listen(ch, e => fn(e.payload)).catch(e => reportError(`事件监听 ${ch} 失败：${e?.message || e}`)) }
}

createApp(App).mount('#app')
