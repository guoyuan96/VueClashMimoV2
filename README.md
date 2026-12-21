# VueClashMimo V2 使用说明

Tauri 2 + Rust + Vue 3 重做版。界面与 Electron 版（VueClashMimo）完全一致，功能逐项保留，
后端从 Node/Electron 换成 Rust，不再内置 Chromium，内存占用大幅降低。

## 为什么做 V2

- Electron 版运行时约 336MB（主进程 57 + 界面 94 + GPU 134 + Helper 13 + 内核 38）。
- Tauri 用系统 WebView（macOS WKWebView），不打包浏览器；Rust 后端只占几十 MB。
- 内核仍是 mihomo v1.19.35（Go），代理协议/规则/DNS 行为不变。

## 功能（与 V1 一致）

- 六菜单：首页 / 节点 / 订阅 / 规则 / 日志 / 设置，左上角品牌 ClashMimo，猫图标。
- 多订阅共存、右键菜单、订阅分行卡片（来自/更新时间/已使用总量/到期时间）。
- 全球智能粘性切换：美国节点 ≤300ms 不动，>300ms/连不通才换（优先美国，美国全挂换香港），
  香港时美国 ≤200ms 才切回；手动选的节点永不自动动。
- 代理 IP 只在切换节点/手动刷新时查，IPv4 + 城市/国家中英 + 服务商，失败只写日志不提示。
- 下载流量统计：今日/昨日/本小时/内核累计，波形带速度刻度，每小时追加 traffic.log，
  凌晨汇总昨日全天；打开日志可修改保存（行号+高亮）。
- 系统代理冲突检测与接管确认、接管前快照还原、5 秒守护、终端环境变量注入。
- TUN 临时接管学规则：应用不走系统代理时打开强制接管，期间记录 WhatsApp/Gemini 等应用访问的国外域名，自动写 PROCESS-NAME＋域名强制代理规则并生效；关 TUN 先学完最后一波连接，再自动恢复系统代理（开 TUN 前没开也恢复打开），之后走系统代理命中规则。
- 延迟浅色配色、Timeout/>500ms 节点隐藏、手动全部测试临时显示。
- 点 X 收起动画后隐藏（内核常驻），点 Dock 恢复；Cmd+Q 退出清理（还原系统代理、停内核）。
- 与 V1 完全分开：V2 独立数据目录 `~/Library/Application Support/VueClashMimoV2`，
  独立端口组（见下），页面控件/设置/节点选择/流量账本/日志/终端注入/开机自启互不影响，
  两版内核可同时运行。唯一保留：V2 首次启动时只从 V1 复制订阅（含 URL 与已下载节点），
  之后两版订阅各自独立、互不回写（V2 删订阅不会被 V1 复活）。
- 注意 macOS 系统代理只有一个：两版开关各自独立，但系统代理只能指向一版；
  V2 开会接管（有冲突确认），被 V1 接管时 V2 看门狗不抢回，只在系统代理被关掉时恢复自己的。
  TUN 同理只能一版开。

## 开发与打包（Mac）

一条命令完成（没装 Rust 会自动装并在同一终端生效；先 Cmd+Q 完全退出旧版，不删桌面 App）：

```bash
command -v cargo >/dev/null || curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y; . "$HOME/.cargo/env"; cd ~/Desktop/VueClashMimoV2 && npm install && npm run pack && cp -R src-tauri/target/release/bundle/macos/*.app ~/Desktop/ && open ~/Desktop/VueClashMimoV2.app
```

- `npm run pack` = 下载内核/geo（已有跳过）+ `tauri build`（自动先构建前端）。
- 开发调试：`npm run tauri dev`。
- 单元测试：`cd src-tauri && cargo test`。

## 目录结构

- `src/App.vue` 界面（与 V1 同一份，仅桥接适配：日志读取/关闭动画/接管确认/剪贴板读）。
- `src/main.js` Tauri 桥接：`window.api.invoke/on` → Rust `bridge(channel, arg)` 单命令分发。
- `src-tauri/src/app.rs` Rust 后端全部逻辑（订阅/配置生成/内核进程/系统代理/流量/测速）。
- `src-tauri/tauri.conf.json` 窗口 1120×740、最小 960×640、内核与 geo 作为 resources 打包。
- `core/` mihomo 内核 + geo 数据库（打包前自动下载，不进 git）。
- `scripts/fetch-core.mjs` 下载内核/geo。

## 端口

- V2：混合端口 45617，控制 19091，DNS 127.0.0.1:1054，查 IP 专用入口 45618–45637 探活，
  fake-ip 段 198.19.0.1/16。V1 是 44617/19090/1053/44618 起/198.18 段，两组不重叠；
  V2 设置里不许把混合端口改成 V1 或自己的控制/DNS/查IP端口。

## 变更记录

- 2026-12-21：V2 首版。Electron 后端 1434 行 main.js 全量移植 Rust（app.rs 约 2900 行含测试），
  界面原样复用；traffic.log 改走 Rust 读写（WebView 不能 fetch file://），
  关闭动画由 Rust 拦截 close 事件通知界面播放后 hide，
  系统代理冲突/TUN 说明改界面 confirm，剪贴板读写走 pbcopy/pbpaste。
- 2026-12-21：修复真机首次打包编译失败（Arc 被 move 进窗口事件闭包后又在 run
  闭包使用，E0382），给 run 闭包单独 clone 一份 shared；清掉 4 个 warning。
  VM 已用 `cargo check --target aarch64-apple-darwin --all-targets` 复现并验证
  修复（exit=0、0 warning）；真机打包/内存仍待实测。
- 2026-12-21：V2 与 V1 分开（用户要求）：独立数据目录 VueClashMimoV2、独立端口组
  45617/19091/1054/45618起、独立终端注入标记与开机自启 label、界面 localStorage 键加 v2 前缀；
  首次启动只从 V1 复制订阅（含 URL），其他设置不搬。看门狗改为系统代理指向别的软件时不抢。
  VM 验证：cargo check --target aarch64-apple-darwin --all-targets 通过、前端 build 通过；
  真机打包/双开实测待确认。

## 2026-12-21 左上角品牌名
- 左上角改为 **ClashMimoV2**；图标+名字 div 限宽不超侧栏边框，窗口变窄时图标/字号同步缩小。改界面需重新打包才进 .app。
- 技术对比见 `~/workspace/your_files/V1-V2技术对比.md`。

## 2026-12-21 界面热更新（不用打包）
- V2 已实现与 V1 一样的界面热更新：Rust 后端起只绑 127.0.0.1:46619 的静态服务器，
  托管桌面源码 `~/Desktop/VueClashMimoV2/renderer-dist`，窗口加载该界面；
  2 秒轮询 index.html 的 mtime+size，同步新构建后自动刷新（等 600ms 等 assets 齐）。
- 以后改界面（App.vue 等）：构建后把 renderer-dist 同步到桌面源码目录即可，
  运行中的 V2 自动刷新，不用打包、不用重启。同步顺序：assets 先、index.html 最后。
- 桌面源码 renderer-dist 不存在或 46619 起不来时，自动退回包内界面，日志页有说明。
- 只有 Rust 后端改动才需要打包；本次热更新机制本身在后端，需打包一次才生效，
  之后界面改动全部热更新。热更新端口 46619 已加入混合端口禁用名单。
- IPC 权限：capabilities/default.json 的 remote urls 只放行 http://127.0.0.1:46619；
  静态服务器校验 Host、拒绝路径穿越，只服务 renderer-dist 目录内文件。

## 2026-12-21 ACL 闪烁修复 + error.log
- 热更新 origin 127.0.0.1:46619 是远程 origin，自定义命令 bridge 必须在 build.rs
  用 AppManifest 声明、capability 放行 allow-bridge，否则 `Command bridge not allowed by ACL`、
  所有 IPC 被拒、首页轮询重试闪烁。本次是后端改动，需打包一次，之后界面继续热更新。
- 错误统一追加写 `~/Library/Application Support/VueClashMimoV2/logs/error.log`
  （后端 error 日志 + 通道失败 + 界面回传错误，同错 60 秒去重，只追加不覆盖）；
  日志页顶部显示该路径。排查先看 error.log，再看 core.log（内核全量日志）。
- 防闪：错误红字成功才清、同错不重复赋值；refresh 失败退避到上限 15 秒；
  热更新按 index.html 内容哈希判变化，touch 不重载。
- 三版技术对比（V1/V2/Clash Verge，源码/UI/网络/内存/IO/线程逐项）：
  `~/workspace/your_files/V1-V2-ClashVerge技术对比.md`。

## V1/V2 分开（2026-12-21）
V2 独立：工程 ~/Desktop/VueClashMimoV2、数据 ~/Library/Application Support/VueClashMimoV2/、日志 logs/{core,error,traffic}.log、端口 45617/19091/1054/热更新46619。闲置不起内核；关代理停内核。错误不弹红框，只写 error.log。首次启动仅复制 V1 订阅 URL 并自己下载，其余互不共享。

## 版本号 / 检查更新 / DMG（2026-12-21）
- 当前版本 v2.0.0，唯一来源 `package.json` 的 `version`，与 `src-tauri/Cargo.toml`、`src-tauri/tauri.conf.json` 三处必须一致；界面显示版本号。
- 「检查更新」手动触发：查 GitHub 仓库 `guoyuan96/VueClashMimoV2` 的 Releases 最新版并比对版本号；有新版显示「打开下载」下 DMG 手动安装。仓库私有/未发 Release 时接口 404，界面如实提示未找到公开版本，不假装最新。不自动下载安装（未签名自动更新会被 Gatekeeper 拦）。
- DMG：Tauri bundle targets 已含 app+dmg，`npm run pack` 在 `src-tauri/target/release/bundle/dmg/` 生成 DMG。
- 发版流程：改代码 → `npm test` 全过 → 升版本号 → 打包真机验证 → 推 GitHub → 打 tag 发 Release 并上传 DMG。

## 2026-12-21 启动自检 + 渲染测试 + 全局错误弹框
- `npm run test:render`：先 `npm run build`，再借同目录 `../proxy-app`（找不到依次 CameraTool/DJIMicTool/QzoneTool，或 `$ELECTRON_BIN`）的 Electron 真加载 `renderer-dist/index.html` 真挂载 Vue，断言 DOM 含 ClashMimoV2/系统代理/当前节点、启动自检 ok、无 ReferenceError 类致命控制台错误、无全局错误弹框。V2 自身是 Tauri、不新增 Electron 依赖；借 Electron 加载时无 Tauri bridge，bridge 业务错误容忍（只计数），界面照常渲染不空白才算过。Linux 无桌面时自动用 xvfb-run。改界面交付前固定跑 `npm test` + `npm run test:render`，build 过不等于界面能打开。
- 启动自检（src/main.js）：mount 后下一帧查 #app 是否真有内容且含 ClashMimoV2，结果挂 `window.__CLASHMIMO_V2_SELF_CHECK__`；空白判定为全局错误。
- 全局错误弹框：mount try/catch、Vue `app.config.errorHandler`、window error/unhandledrejection、启动自检失败 → DOM 弹框显示真错误（可关闭、同错 60 秒只弹一次）+ 回传 client-error 追加写 error.log。业务错误（bridge 通道失败、订阅/内核/代理 IP 等）仍只写 error.log、不弹框、不恢复首页红错误框。
- 本次只改界面（src/main.js）+ 测试脚本 + package.json 的 test:render，Rust 未改：已装的 V2 靠热更新同步 renderer-dist 即可；但此前空白修复本身还需用户重新打包一次（包内旧界面仍是空白版），打包后后续界面改动继续热更新。

## 2026-12-21 节点隐藏规则纠正 + 单实例锁
- 节点隐藏条件：只有系统代理/TUN 开启、且本轮测速后，Timeout / >500ms 慢节点才隐藏；
  代理/TUN 关闭时全部节点显示不隐藏（哪怕历史测过 Timeout 或慢）。开代理/TUN 后自动测全部节点，测完才隐藏。
- 节点页显示已隐藏数（搜索行全页合计 + 每组分组头：已隐藏 X 个（Timeout A · >500ms B），
  可用+Timeout+慢=总数对得上）；全被隐藏时显示原因和恢复办法，不再订阅有节点、节点页一片空白。
- 内核未起/端口冲突测速失败不记 Timeout：后端先查混合/控制/DNS 端口占用并报明冲突端口，
  测速传输失败/内核无响应直接报真实错误写 error.log，失败节点不进结果表，
  界面不写 delay、不记 Timeout 计数、不隐藏；只有内核明确回测速失败才算真 Timeout。
- 单实例锁：离线 Cargo 缓存里没有 tauri-plugin-single-instance，用 std 等价实现不新增依赖——
  主实例绑 127.0.0.1:46620 监听聚焦请求，第二次启动握手后聚焦已有窗口并退出，
  不建第二个窗口/内核抢端口；46620 被无关软件占用且握手对不上时写 error.log 后无锁继续启动。
  46620 已加入混合端口禁用名单。V1/V2 订阅 URL 相同不变。
- 本次改了 Rust 后端（单实例/测速分类/端口预检），需重新打包一次才进已装 App；界面部分热更新。
  不打包 DMG（按本次要求）。

- 2026-12-21：修复内核运行后节点页变空——chunked 响应改为按字节解码（中文节点名不再错位），`/proxies` 回包异常时记 error.log 并回静态节点兜底，界面不清空已有分组。需打包一次生效。

- 2026-12-21 V1 数据目录统一为 `~/Library/Application Support/VueClashMimo/state.json`（单层）后，V2 首次启动种子读取先查各旧名直接 state.json、再兜底旧双层 `<旧名>/proxy-app/state.json`，仍只复制订阅 URL。Rust 改动需打包一次；本机无 cargo，未跑 cargo check，真机打包验证。

## 日志说明（2026-12-21）
- 日志页默认最新在上，按钮可切最旧在上。
- core.log：内核全级别（debug/info/警告/错误）混在一起；error.log：只记错误，找错误看这个；traffic.log：流量，每小时整点追加上一小时，所以文件时间滞后，界面显示已记到几点、下次几点追加。
- V1 日志目录 ~/Library/Application Support/VueClashMimo/logs/，V2 为 VueClashMimoV2/logs/，分开不共用。

- 开代理失败处理：先起内核、成功才写系统代理；内核启动瞬时失败自动重试一次，端口被占直接报冲突；任何一步失败回滚系统代理并在开关下方显示原因，详情记 error.log，不会留系统代理指向没在跑的内核。

// 2026-12-21 全量审计优化：P0 闲置轮询不再拉起内核（仅代理/TUN开时自愈）、测速/接管失败界面可见、UUID安全切片、系统代理缓存5s。
