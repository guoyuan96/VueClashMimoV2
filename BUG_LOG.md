# VueClashMimo V2 错误日志

## 2026-12-21 V2 首版移植记录

- 背景：Electron 版运行时约 336MB，用户要求用 Clash Verge 同款 Tauri 技术栈重做一版叫 V2，
  保留全部功能与界面。
- 移植方式：Vue 界面 App.vue 原样复用，后端 main.js 逐项移植 Rust；
  IPC 通道名/参数/返回形状保持一致，界面只改四处 Electron 专有代码：
  1. traffic.log 的 file:// fetch 改 Rust `read-traffic-log`/`traffic-log-size` 通道；
  2. 热更新轮询删除（Tauri 无外部 renderer-dist 热更新），关闭动画改 Rust 拦截
     CloseRequested 发 `close-requested` 事件，界面播 240ms 动画后调 `hide-window`；
  3. 系统代理冲突/TUN 说明的原生 dialog 改界面 confirm（冲突时后端返回 `CONFLICT:` 前缀，
     界面确认后调 `toggle-force` 接管）；
  4. 剪贴板读改 Rust `read-clipboard`（pbpaste），写仍走 `copy-text`（pbcopy）。
- Tauri invoke 拒绝时返回字符串而非 Error，桥接层统一包成 Error，
  否则界面 e.message 为 undefined、真错误看不见。
- 数据目录与 V1 相同并扫描全部旧名目录恢复订阅，V2 打开即有原订阅。
- 已知差异：localStorage 域名变化，timeoutCounts 与代理 IP 缓存不迁移
  （Timeout 节点会先显示、测一次后重新隐藏；IP 会重查一次），不影响订阅与流量账本。
- 验证状态见 README；真机打包/内存占用待用户 Mac 实测。
- 2026-12-21 交付前复查：打包目标去掉 dmg（只生成 .app，避免 dmg 步骤失败拖垮整包、多等时间）；
  README 打包命令改为一条：自动检测/安装 Rust 并在同一终端 source cargo env，
  避免装完 Rust 当前终端找不到 cargo。前端 npm run build 复查通过；
  真机打包/内存仍未验证，不能宣称已低于 100MB。
- 2026-12-21 真机首次打包编译失败：`error[E0382]: the type Arc does not implement Copy`
  （1 error + 4 warnings）。根源：`shared_event`（Arc）被 move 进 `on_window_event`
  闭包后，又在 `.run(...)` 闭包里用；Arc 不是 Copy。修法：给 run 闭包单独
  `let shared_run = shared.clone()`。4 个 warning 一并清掉：未用导入 AtomicBool、
  `let mut add` 多余 mut、`#[allow(unreachable_code)]` 写在 json! 宏调用上不生效
  （改先绑 let 再返回）。为什么交付前没查出：VM 缺 Linux GTK/WebKit，
  当时用 Tauri stub 做类型检查，stub 闭包签名与真 Tauri 不同，move 语义没暴露；
  stub 检查不能代替真目标检查。复现/验证方法（已实测）：VM 里
  `cargo check --target aarch64-apple-darwin --all-targets`，C 依赖（ring、
  objc2-exception-helper）用假 cc 脚本生成空 .o 绕过 macOS SDK 缺失，
  `core/mihomo-darwin-arm64` 临时放空占位文件满足 tauri-build 资源校验（查完删除），
  即可在 Linux 上复现真机 Mac 的 Rust 编译错误。修复后该检查 exit=0、0 warning；
  真机重新打包结果待用户确认。

## 2026-12-21 V2 与 V1 共用端口/数据导致开关同步

- 现象：V1 开代理 V2 也显示开、关也同步；两版端口一样、数据一样。
- 根源：V2 移植时图省事共用了 V1 数据目录（proxy-app/proxy-app）和整组端口
  （44617/19090/1053/44618起），系统代理都写 127.0.0.1:44617，
  所以读的是同一个系统开关、同一份 state.json，看起来像同步；两内核还会抢端口。
- 修法：V2 独立数据目录 ~/Library/Application Support/VueClashMimoV2；
  独立端口组 45617/19091/1054/45618-45637，fake-ip 198.19 段；
  终端注入标记 vueclashmimo-v2、开机自启 label .v2、localStorage 键加 v2 前缀；
  混合端口校验拒绝 V1 与 V2 自身基础设施端口。
  订阅 URL 不动：V2 state 不存在时只从 V1 复制 subscriptions（含 url/raw），
  不搬端口/模式/节点/TUN/规则/流量；V2 state 存在后永不回扫 V1。
- 系统代理是 macOS 唯一一份，两版不能同时当系统代理：V2 看门狗改为
  系统代理指向别的软件时不抢（避免和 V1 看门狗每 5 秒打架），被关掉才恢复自己的；
  接管走原有冲突确认。TUN 同理只能一版开。
- 验证：cargo check --target aarch64-apple-darwin --all-targets exit=0；
  npm run build 通过。真机双开/打包待用户确认。

## 2026-12-21 品牌名变长可能超边框
- ClashMimo→ClashMimoV2 后原 42px 图标+19px 字放不下。改为图标36px/字16.5px，≤1080px 32/14.5，≤960px 28/12.5，品牌 div width:100%+overflow:hidden。Electron 实测 1120/960 两档均不溢出、文字完整；真机打包后待确认。

## 2026-12-21 V2 改界面还要打包（没热更新）
- 现象：V1 改界面热更新，V2 改个左上角名字还要重新打包，用户明确要求记住热更新。
- 根源：Tauri 界面编译时嵌进 .app，之前没做 V1 那套桌面源码 renderer-dist 加载+监听刷新。
- 修法：Rust 后端内置 127.0.0.1:46619 静态服务器托管 ~/Desktop/VueClashMimoV2/renderer-dist，
  启动导航到该 origin，2 秒轮询 index.html mtime+size，变化后等 600ms 自动导航刷新；
  capabilities remote urls 只放行该本地 origin，服务器校验 Host、拒绝 .. 穿越；
  桌面 dist 不存在/端口起不来退回包内界面并写日志。46619 加入混合端口禁用名单。
- 验证：cargo check --target aarch64-apple-darwin --all-targets exit=0（假 cc+内核占位，查完删除）；
  前端 npm run build 通过；静态服务器抽出独立编译实测：index/js 200+MIME 正确、
  路径穿越 404、坏 Host 403。真机打包后热刷新待用户确认（本次需打包一次，之后界面免打包）。

## 2026-12-21 V2 首页闪烁 + Command bridge not allowed by ACL
- 现象：打包热更新版后首页一直闪，红字 `Command bridge not allowed by ACL`；错误没进 error.log（当时根本没有 error.log，只有 core.log）。
- 根源一（ACL）：热更新把窗口导航到 http://127.0.0.1:46619，Tauri 把它当远程 origin；Tauri 2.11+ 对远程 origin 的自定义命令做 ACL 检查，bridge 没声明权限就全拒。之前只在 capability 里写了 remote urls + core:default，漏了自定义命令本身的放行。包内界面（tauri://）不触发，所以打包前看不出来。
- 修法一：build.rs 用 AppManifest::commands(&["bridge"]) 声明命令生成 allow-bridge 权限，capabilities/default.json permissions 加 "allow-bridge"，remote 仍只放行 127.0.0.1:46619。VM cargo check 后 gen/schemas/acl-manifests.json 已含 allow-bridge。
- 根源二（闪）：界面 3 秒轮询 refresh，call() 每次先 err='' 再失败写回红字，错误行一清一现带布局跳动；热更新签名看 mtime+size，同步 touch 也整页重载。
- 修法二：call() 成功才清 err、同错不重复赋值；refresh 连续失败退避 3→6→12→上限15 秒；热更新签名改 index.html 内容哈希，内容不变不重载。
- error.log：后端 level=error 日志、bridge 通道失败、界面回传错误（client-error 通道，含未捕获异常/Promise 拒绝）统一追加写 ~/Library/Application Support/VueClashMimoV2/logs/error.log，只追加不覆盖，同错 60 秒去重；日志页显示该路径。ACL 被拒时 bridge 进不去、界面回传也发不出，所以 ACL 必须先修好，error.log 才能收到界面错误。
- 验证：前端 npm run build 通过；cargo check --target aarch64-apple-darwin --all-targets exit=0、0 warning（假 cc+内核占位，查完删除）。真机需打包一次（build.rs/capability/Rust 都是后端），之后界面热更新；真机首页不闪、error.log 有内容待确认。

- 2026-12-21 内核占用/红框：V2 打开软件不再自动起内核（系统代理/TUN 都关时闲置零占用），关系统代理且 TUN 关时停内核释放；V1 接管时 V2 看门狗让出并停内核；点开 V2 且系统代理原指 V1(44617) 直接接管不弹确认不失败。首页红色错误框删除，错误只追加 V2 独立 logs/error.log。首次启动只从 V1 复制订阅 URL（不复制 raw/名称/设置/日志），V2 自己下载节点；工程/数据/日志/端口/localStorage 与 V1 全分开。

## 2026-12-21 版本号/检查更新/DMG
- 此前有版本号但界面不显示、无检查更新、V2 只打 .app 无 DMG。现界面显示 v2.0.0，手动检查更新查 `guoyuan96/VueClashMimoV2` Releases（私有/无 Release 时 404 如实提示），DMG 配置补齐。单测补版本号比对与 404/新版/最新版判定（假 fetch）。
