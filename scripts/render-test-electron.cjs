// V2 渲染测试（Electron 主进程脚本，由 scripts/render-test.mjs 启动借来的 Electron 执行）
// V2 本身是 Tauri，没有 Electron 依赖；这里借同目录其他 App 的 Electron 真加载
// renderer-dist/index.html、真挂载 Vue、读 DOM，防「build 过但打开空白」
// （2026-12-21 mode 未声明 ReferenceError 整页空白，单测+build 都没测出来）。
// 非 Tauri 环境里 bridge invoke 必然失败（__TAURI_INTERNALS__ 不存在）：
// 这类业务错误容忍、只计数打印；断言的是界面照样渲染、且无致命错误/无全局错误弹框。
const { app, BrowserWindow } = require('electron')
const fs = require('fs')
const path = require('path')

app.disableHardwareAcceleration()
app.commandLine.appendSwitch('no-sandbox')
app.commandLine.appendSwitch('disable-gpu')

const distIndex = path.join(__dirname, '..', 'renderer-dist', 'index.html')
const REQUIRED_TEXT = ['ClashMimoV2', '系统代理', '当前节点']
const ALLOWED_ERROR = /__TAURI_INTERNALS__|Command bridge not allowed|通道 .+ 失败|事件监听 .+ 失败|接口未加载|Tauri 桥接/
const FATAL_ERROR = /ReferenceError|SyntaxError|is not defined|before initialization|启动自检失败|界面启动失败/

const consoleErrors = []
const allowedErrors = []
let loadFailure = ''

function fail(msg) {
  console.error(`RENDER TEST FAIL: ${msg}`)
  if (allowedErrors.length) console.error(`容忍的 bridge 业务错误 ${allowedErrors.length} 条（非 Tauri 环境必然失败，不影响渲染）：\n  ${[...new Set(allowedErrors)].slice(0, 5).join('\n  ')}`)
  app.exit(1)
}

app.whenReady().then(async () => {
  if (!fs.existsSync(distIndex)) return fail(`renderer-dist/index.html 不存在，先 npm run build`)
  const win = new BrowserWindow({
    show: false, width: 1120, height: 760,
    webPreferences: { backgroundThrottling: false, contextIsolation: true, nodeIntegration: false }
  })
  win.webContents.on('console-message', (...args) => {
    // Electron 新版是 (event, details)，旧版是 (event, level, message, line, sourceId)
    const d = args[1] && typeof args[1] === 'object' ? args[1] : null
    const level = d ? d.level : args[1]
    const message = String(d ? d.message : args[2] || '')
    const isError = level === 3 || level === 'error'
    if (!isError || !message) return
    if (ALLOWED_ERROR.test(message) && !FATAL_ERROR.test(message)) allowedErrors.push(message)
    else consoleErrors.push(message)
  })
  win.webContents.on('did-fail-load', (_e, code, desc, url) => { loadFailure = `${code} ${desc} ${url}` })
  win.webContents.on('render-process-gone', (_e, details) => { loadFailure = `渲染进程退出：${details.reason}` })

  try { await win.loadFile(distIndex) } catch (e) { return fail(`加载 renderer-dist 失败：${e.message}${loadFailure ? ' / ' + loadFailure : ''}`) }

  // 轮询等 Vue 挂载+首屏渲染（bridge 失败不该挡渲染），最多 8 秒
  let dom = null
  for (let i = 0; i < 32; i++) {
    await new Promise(r => setTimeout(r, 250))
    dom = await win.webContents.executeJavaScript(`(() => {
      const el = document.getElementById('app')
      return {
        text: document.body ? document.body.innerText : '',
        appChildren: el ? el.children.length : 0,
        selfCheck: window.__CLASHMIMO_V2_SELF_CHECK__ || null,
        globalError: (document.getElementById('global-error-message') || {}).textContent || ''
      }
    })()`).catch(e => ({ text: '', appChildren: 0, selfCheck: null, globalError: '', evalError: e.message }))
    if (REQUIRED_TEXT.every(t => dom.text.includes(t))) break
  }
  // 再等 1.5 秒，让启动期 bridge 失败/未处理拒绝都冒出来再判致命错误
  await new Promise(r => setTimeout(r, 1500))
  dom = await win.webContents.executeJavaScript(`(() => {
    const el = document.getElementById('app')
    return {
      text: document.body ? document.body.innerText : '',
      appChildren: el ? el.children.length : 0,
      selfCheck: window.__CLASHMIMO_V2_SELF_CHECK__ || null,
      globalError: (document.getElementById('global-error-message') || {}).textContent || ''
    }
  })()`).catch(() => dom)

  if (loadFailure) return fail(`页面加载失败：${loadFailure}`)
  const missing = REQUIRED_TEXT.filter(t => !dom.text.includes(t))
  if (missing.length) return fail(`DOM 缺少 ${missing.join('、')}（疑似空白页）；#app 子元素=${dom.appChildren}，正文长度=${dom.text.length}，自检=${JSON.stringify(dom.selfCheck)}，控制台错误=${consoleErrors.join(' | ') || '无'}`)
  if (!dom.appChildren) return fail('#app 无子元素，Vue 没挂载上')
  if (!dom.selfCheck || dom.selfCheck.ok !== true) return fail(`启动自检未通过：${JSON.stringify(dom.selfCheck)}`)
  if (dom.globalError) return fail(`出现全局错误弹框：${dom.globalError}`)
  const fatal = consoleErrors.filter(m => FATAL_ERROR.test(m))
  if (fatal.length) return fail(`致命控制台错误：${fatal.join(' | ')}`)
  if (consoleErrors.length) return fail(`未容忍的控制台错误：${consoleErrors.join(' | ')}`)

  console.log(`RENDER TEST PASS: DOM 含 ${REQUIRED_TEXT.join(' / ')}，#app 子元素=${dom.appChildren}，正文 ${dom.text.length} 字，启动自检 ok，无致命错误、无全局错误弹框`)
  console.log(`容忍的 bridge 业务错误 ${allowedErrors.length} 条（借 Electron 加载、无 Tauri bridge，必然失败；界面照常渲染不空白）${allowedErrors.length ? '，例：' + [...new Set(allowedErrors)][0].slice(0, 160) : ''}`)
  app.exit(0)
}).catch(e => fail(e.message || String(e)))

setTimeout(() => fail('渲染测试超时（25 秒）'), 25000)
