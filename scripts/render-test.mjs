// V2 渲染测试启动器：V2 是 Tauri、自身无 Electron 依赖，借同目录其他 App
// node_modules 里的 Electron 真加载 renderer-dist（不新增依赖、不改 Tauri 包）。
// 找 Electron 顺序：$ELECTRON_BIN → 本项目 → ../proxy-app → ../CameraTool →
// ../DJIMicTool → ../QzoneTool。Linux 无 DISPLAY 时用 xvfb-run（VM 里没有桌面）。
import { spawn, spawnSync } from 'node:child_process'
import fs from 'node:fs'
import path from 'node:path'
import { fileURLToPath } from 'node:url'

const root = path.join(path.dirname(fileURLToPath(import.meta.url)), '..')
const candidates = [
  process.env.ELECTRON_BIN,
  path.join(root, 'node_modules/.bin/electron'),
  path.join(root, '../proxy-app/node_modules/.bin/electron'),
  path.join(root, '../CameraTool/node_modules/.bin/electron'),
  path.join(root, '../DJIMicTool/node_modules/.bin/electron'),
  path.join(root, '../QzoneTool/node_modules/.bin/electron'),
  // 真机桌面目录名与 VM 不同（V1 是 VueClashMimo、摄像头是 camera-check）
  path.join(root, '../VueClashMimo/node_modules/.bin/electron'),
  path.join(root, '../camera-check/node_modules/.bin/electron'),
  path.join(root, '../dji-mic-check/node_modules/.bin/electron'),
].filter(Boolean)
const electronBin = candidates.find(p => fs.existsSync(p))
if (!electronBin) {
  console.error(`RENDER TEST FAIL: 找不到可借用的 Electron（找过：${candidates.join('、')}）。先在 proxy-app 或 CameraTool 里 npm install，或设 ELECTRON_BIN。`)
  process.exit(1)
}
console.log(`渲染测试借用 Electron：${electronBin}`)

const script = path.join(root, 'scripts/render-test-electron.cjs')
let cmd = electronBin
let args = ['--no-sandbox', script]
if (process.platform === 'linux' && !process.env.DISPLAY) {
  const xvfb = spawnSync('which', ['xvfb-run'], { encoding: 'utf8' })
  if (xvfb.status === 0) { cmd = 'xvfb-run'; args = ['-a', electronBin, '--no-sandbox', script] }
  else console.error('警告：Linux 无 DISPLAY 且无 xvfb-run，Electron 可能起不来')
}

const child = spawn(cmd, args, { stdio: 'inherit', env: { ...process.env, ELECTRON_DISABLE_SANDBOX: '1' } })
const timer = setTimeout(() => { console.error('RENDER TEST FAIL: 启动器超时（40 秒），杀掉 Electron'); child.kill('SIGKILL') }, 40000)
child.on('error', e => { clearTimeout(timer); console.error(`RENDER TEST FAIL: Electron 启动失败：${e.message}`); process.exit(1) })
child.on('exit', code => { clearTimeout(timer); process.exit(code ?? 1) })
