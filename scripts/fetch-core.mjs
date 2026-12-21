// 打包前自动下载官方 mihomo darwin-arm64 内核 + geo 数据库（已存在且非空则跳过）
import fs from 'node:fs'
import path from 'node:path'
import zlib from 'node:zlib'
import { fileURLToPath } from 'node:url'

const root = path.join(path.dirname(fileURLToPath(import.meta.url)), '..')
const VER = 'v1.19.35'
const jobs = [
  { url: `https://github.com/MetaCubeX/mihomo/releases/download/${VER}/mihomo-darwin-arm64-${VER}.gz`, out: 'core/mihomo-darwin-arm64', gz: true, exec: true },
  { url: 'https://github.com/MetaCubeX/meta-rules-dat/releases/download/latest/geoip.dat', out: 'core/geo/geoip.dat' },
  { url: 'https://github.com/MetaCubeX/meta-rules-dat/releases/download/latest/geosite.dat', out: 'core/geo/geosite.dat' },
]
for (const j of jobs) {
  const dest = path.join(root, j.out)
  if (fs.existsSync(dest) && fs.statSync(dest).size > 0) { console.log('已有，跳过', j.out); continue }
  console.log('下载', j.url)
  const r = await fetch(j.url, { redirect: 'follow' })
  if (!r.ok) throw new Error(`下载失败 ${r.status} ${j.url}`)
  let buf = Buffer.from(await r.arrayBuffer())
  if (j.gz) buf = zlib.gunzipSync(buf)
  fs.mkdirSync(path.dirname(dest), { recursive: true })
  fs.writeFileSync(dest, buf)
  if (j.exec) fs.chmodSync(dest, 0o755)
  console.log('完成', j.out, buf.length, '字节')
}
console.log('内核与 geo 就绪')
