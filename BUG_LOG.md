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

## 2026-12-21 首页空白同源 bug（mode 未声明）
- 与 V1 同一处：`watch(err, v=>logErr(v)), mode = ref('rule')` 截断 const 声明，setup 抛 ReferenceError 整页空白。已改为 watch 独立一行 + `const mode = ref('rule')`，前端 build 过。

## 2026-12-21 V2 首页空白详细复盘（与 V1 分开记录）
- 现象：用户打开 V2 安装包同样空白，用户已把 V2 从「应用程序」删除。桌面上还有 VueClashMimoV2.app，但那是 19:28 打的包，早于 19:30 的修复同步，包内仍是空白版；源码修了不等于已装的 App 修了，必须重新打包。
- 根源（与 V1 同一处代码、但本版单独记）：V2 界面是从 V1 复制适配的，删红色错误框时同一行被改坏：`watch(err, v=>logErr(v)), mode = ref('rule'), sub = ref(null), ...`。原来行首的 `const` 一次声明 mode/sub/subs 等一串变量；`const` 被 watch 插入挤掉后，逗号从「继续声明」变成逗号运算符，整行变成给一串未声明变量赋值。
- 为什么整页空白：Vue 组件编译为 ES 模块、严格模式，给未声明变量赋值直接抛 `ReferenceError: mode is not defined`；这行在 setup 阶段，setup 抛错则组件挂载中断、模板不渲染，整页空白。注意这与之前 V2 的 ACL 报错/首页闪烁不是同一个问题：那次界面能渲染、是 bridge 被 ACL 拒；这次是 setup 根本没跑完。
- 为什么构建和单测都没测出来：这行语法合法（逗号运算符），Vite/Tauri 打包只转译打包、不执行 setup，build 照样过；V2 当时的测试是前端 update-check 纯函数单测加 Rust cargo check，没有一条真正挂载渲染过 App.vue、也不查控制台，所以全过也发现不了。单测过不等于界面能打开。
- 修复：`watch(err, v=>logErr(v))` 独立成一行（App.vue:389），下一行恢复 `const mode = ref('rule'), sub = ref(null), ...`（App.vue:390）；前端 build 通过，构建产物含「系统代理」，修复已同步桌面源码 renderer-dist（assets/index-BwtL97Q_.js，19:30 同步）。
- 防再犯：V1 已加禁止该写法的回归单测；V2 还应补同样的回归检查，并把「真渲染一遍看 DOM+控制台」作为界面交付前固定步骤（此项待补，不算已完成）。
- 未验证（不能算真机修好）：需用户先 Cmd+Q 退出旧 V2 后重新打包（cd ~/Desktop/VueClashMimoV2 && npm install && npm run pack && cp -R src-tauri/target/release/bundle/macos/*.app ~/Desktop/ && open ~/Desktop/VueClashMimoV2.app），DMG 在 src-tauri/target/release/bundle/dmg/，拖进「应用程序」安装；真机打开确认首页显示、活动监视器内存数，回报后才算 V2 空白关闭。

## 2026-12-21 空白页防再犯落地（启动自检/渲染测试/全局弹框）
- 上一条留的待补项本次补齐：V2 新增 `npm run test:render`（scripts/render-test.mjs + render-test-electron.cjs）。V2 无 Electron 依赖，借 `../proxy-app/node_modules/.bin/electron`（依次回退 CameraTool/DJIMicTool/QzoneTool/$ELECTRON_BIN，Linux 无 DISPLAY 用 xvfb-run）真加载 renderer-dist、真挂载 Vue，断言 DOM 含 ClashMimoV2/系统代理/当前节点、#app 有子元素、启动自检 ok、无 ReferenceError/SyntaxError/is not defined 类致命错误、无全局错误弹框。非 Tauri 环境 bridge 必然失败（__TAURI_INTERNALS__ 不存在）：这类业务错误容忍计数，实测界面照常渲染不空白（正文 246 字），不把 bridge 失败误判空白、也不放过真空白。
- 单测补 2 条回归（共 9 条）：禁止 `watch(err...), mode =` 截断 const 的写法且必须有 `const mode = ref('rule')`；main.js 必须含 errorHandler/全局弹框/启动自检/client-error/unhandledrejection。
- 全局错误弹框（src/main.js）：入口 try/catch mount + Vue errorHandler + window error（资源加载失败只写 log）+ unhandledrejection + mount 后启动自检（查 #app 内容/品牌名，结果挂 window.__CLASHMIMO_V2_SELF_CHECK__）。全局/致命错误 DOM 弹框显示真错误（textContent 写入、可关闭、同错 60 秒只弹一次）并回传 client-error 写 error.log；业务错误（bridge 通道/事件监听失败、订阅/内核/代理 IP）只写 error.log 不弹框，首页红错误框不恢复。Electron 实测：抛 ReferenceError 弹框显示，抛「通道 state 失败」不弹框。
- 附带修：reportError/window.api.on 回传时 Tauri invoke 在 bridge 进不去（ACL/非 Tauri）时会同步抛 TypeError 而非 rejected Promise，原来 `.catch` 接不住会二次抛错；现 try/catch 静默，不递归报错。
- 验证：npm test 9/9 过；npm run build 过（assets/index-BeNkTl43.js）；npm run test:render PASS（借 proxy-app Electron）。Rust 未改，本次界面改动热更新即可；但此前空白修复仍需用户 Cmd+Q 后重新打包一次才进已装 App，真机打开确认+内存数待回报，不算真机已修好。

## 2026-12-21 订阅有节点、节点页无节点（隐藏规则 + 误记 Timeout + 无单实例锁）
- 现象：用户问订阅里有节点、节点页却看不到节点。
- 根源一（隐藏无账目）：Timeout 一次就隐藏、>500ms 慢节点隐藏，且不管系统代理开没开、
  历史记录也直接隐藏；全藏时界面一片空白、不显示藏了多少/为什么，看起来像订阅丢了。
- 根源二（误记 Timeout）：后端 delay_one 把任何失败都返回 0——内核没起来、端口冲突
  （多开实例抢 45617/19091）、内核中途退出、接口连不上，全被当节点 Timeout 写进
  delays + 持久化 timeoutCounts，全部节点被藏；真实错误也没单独写日志。
- 根源三（无单实例锁）：V2 没有单实例限制，多开时第二实例内核抢端口失败，
  正好触发根源二把节点全藏。
- 修法（用户纠正规则）：隐藏只在系统代理/TUN 开启且本轮测速后生效，代理关全部显示；
  开代理/TUN 自动测全部节点。隐藏规则抽到 src/node-visibility.js 纯函数单测；
  节点页搜索行+分组头显示已隐藏数（Timeout/慢分开），全藏显示原因。
  后端测速分类 classify_delay_response：传输失败/404/400/回包无 delay = 基础设施失败，
  不进结果表、不写 delay/历史判定、不隐藏，真实错误写 error.log；
  起内核前查混合/控制/DNS 端口占用报明冲突，内核刚起就退出立刻报错不等 20 秒。
  单实例：查过离线 Cargo 缓存无 tauri-plugin-single-instance，std 等价实现
  （127.0.0.1:46620 握手聚焦已有窗口、第二实例退出），不新增依赖、Cargo.toml 不动。
- 验证：npm test 16/16（含代理关全显示、开代理未测全显示、测后隐藏计数对账、
  全藏原因、基础设施失败不写 delay/Timeout/tested）；npm run test:render PASS；
  cargo check --offline --target aarch64-apple-darwin --all-targets exit=0、0 warning
  （假 cc + 内核占位文件，查完已删占位）。宿主机 cargo test 因 VM 缺 GTK 跑不了，
  Rust 单测靠 aarch64 --all-targets 编译通过，真机打包后跑。
- 未验证：真机重新打包后双开聚焦、开代理自动测速隐藏、关代理全显示，待用户实测；
  本次不打包 DMG。

## 2026-12-21 20:54 V2 订阅有 39 个节点、节点页却空（chunked 按字符解码）
- 现象：真机订阅页 Ghepler 39 个节点，节点页「0 个可用节点 / 还没有订阅节点，先去订阅页导入」，首页「暂无节点」；内核运行中、系统代理未开。error.log 无 proxies 报错（静默失败）。
- 根源：Rust `http_local_status` 解 chunked 时用 `chars().take(size)`——chunk 大小是字节数，节点名含中文/emoji 时按字符取多读，后续 chunk 全部错位；`/proxies` 大响应 JSON 解析失败变 `{raw}`，前端 `p.proxies` 为空把分组清空。`proxy_get`（查代理 IP）有同一处写法。
- 修复：新增 `decode_chunked(&[u8])` + `parse_http_response` 全程按字节切，两处共用；`proxies` 通道回包无 proxies 对象时记 error.log 并回静态节点兜底；前端回包为空且订阅有节点时不清空已有分组。
- 验证：JS 单测 17/17（新增回归锁三处）、vite build、render PASS；新解码函数抽出独立 rustc 跑中文+emoji chunked（切在多字节字符中间）完整拼回。VM 缺 mac 交叉 C 编译器，`cargo check --target aarch64-apple-darwin` 在 ring 的 cc 步骤失败（环境问题，非本次代码）；真机需打包一次（Rust 主进程改动）后验节点页。

- 2026-12-21 V2 种子路径兼容 V1 新目录：V1 数据目录由 proxy-app/proxy-app 双层统一为 VueClashMimo 单层，seed_subscriptions_from_v1 原只读 `<旧名>/proxy-app/state.json`，新装 V2 会读不到 V1 订阅 URL。修复：每旧名先读直接 state.json、再兜底嵌套旧路径。未验证：本机无 cargo，cargo check 未跑；真机打包后删 V2 state 首开验证种子（或新装验证）。

## 2026-12-21 日志看不懂/时间不像最新
- 现象：用户不知道错误提示在哪、日志时间不像最新、core.log 全级别混、traffic 时间不对。
- 根因：日志页默认旧在上新在下；界面没标注 core/error/traffic 分工；traffic.log 每小时整点才追加上一小时，文件时间必然滞后且界面没说明。
- 修复：默认最新在上（按钮显示当前排序）；日志页三行分别标注 core 全级别/error 只错误/traffic 每小时追加及各自路径；订阅页 traffic.log 行显示已记到整点与下次追加整点。纯界面改动，热更新，不用打包。
- 验证：单测新增回归，vite build 通过。真机显示待用户确认。

## 2026-12-21 TUN 关掉不自动恢复系统代理（标注 03 核对）
- 现象：用户讲清 TUN 意义=临时强制接管学域名、关掉恢复系统代理后应用走系统代理命中规则；核对发现学习/规则持久化已有，但关 TUN 只在开 TUN 前系统代理已开时才恢复，没开就关完什么都不开；且关前最后一波连接（轮询 1 秒）没学就停内核，会漏域名。
- 修复：关 TUN 前先拉一次 /connections 学完最后一波并落盘（取消防抖）；关后只要有订阅就自动恢复系统代理（重启内核写入学到的规则生效+系统代理指向本版+终端注入+守护），恢复失败明说并记 error.log，不假报。原型图 03 标注与 README 同步写清流程。
- 验证：单测新增回归（V1 学 WhatsApp 域名成 PROCESS-NAME/DOMAIN-SUFFIX 规则+自动恢复源码断言；V2 同名源码断言）。主进程/Rust 改动需打包，真机 TUN 开关实测待确认。

## 2026-12-21 开代理内核启动失败处理
- 问题同 V1：先起内核后写系统代理不会断网，但失败界面不显示、写代理中途失败不回滚、无重试。
- 修复：ensure_core 瞬时失败 1 秒后自动重试一次（端口冲突/授权取消/内核缺失不重试，端口预检原有）；start_all 失败回滚系统代理（快照还原）+清终端注入+停闲置内核；开关下方浅红框显示失败原因。单测 20/20、vite build PASS；Rust VM 无 rustfmt/cargo 环境未编译检查。Rust 改动需打包一次，界面热更新。

// 2026-12-21 全量审计优化：P0 闲置轮询不再拉起内核（仅代理/TUN开时自愈）、测速/接管失败界面可见、UUID安全切片、系统代理缓存5s。

- 2026-12-21 GitHub 完整入库：二进制资产（brand-v2.png, src/cat.png, src-tauri/icons/32x32.png, src-tauri/icons/64x64.png, src-tauri/icons/128x128.png, src-tauri/icons/128x128@2x.png, src-tauri/icons/icon.png, src-tauri/icons/icon.icns, src-tauri/icons/icon.ico）以 base64 文本存 `assets/*.b64`，`node scripts/restore-assets.mjs` 还原并校验 sha256；`npm run pack` 自动先还原。fresh clone 可直接打包。

## 2026-12-21 22:59 TUN 打不开、不能正常上网
- 真机证据：error.log/core.log 全程无 TUN 记录；内核在跑、系统代理流量进 45617，但大量 dial PROXY context deadline exceeded（22:10-22:31），代理 IP 偶能查到（洛杉矶/日本）。V2 窗口未开，用户已切 Clash Verge。
- 根因：toggleTun/接管确认用了 window.confirm，Tauri WKWebView 不弹框直接返回 false，点击 TUN 静默返回，后端从未收到请求、日志无痕。
- 修复：应用内确认框 askConfirm（TUN/接管共用），window.alert 改 toggleError 可见提示；后端 tun 通道先记「TUN 开关请求」日志。单测新增回归。
- 未验证：真机点 TUN 弹确认框→管理员授权→utun 接管；上网超时需 TUN/节点复测，Clash Verge 同时开会抢系统代理/DNS，复测前先关 Verge。

## 2026-12-21 23:03 TUN 输密码后内核立即退出（真机）
- 证据：core.log 两次「TUN 内核已以管理员权限启动 pid=48347/48421」后紧跟 `nohup: can't detach from console: No such process`，无任何 mihomo 启动日志，20 秒控制口超时、重试后报立即退出。
- 根因1：osascript do shell script 无控制终端，macOS nohup 报错后直接退出，内核根本没跑（V1 抄来的写法）。
- 根因2：TUN 状态先落盘、等密码期间 core_pid=0，轮询误判内核不在并发再起第二个提权内核，弹两次密码抢端口。
- 修复：提权启动改 `/usr/bin/perl -e 'use POSIX qw(setsid); setsid(); exec @ARGV'` 脱离会话；start_core 加 core_starting 启动互斥，后来者等启动结束。单测 22/22。Rust 需打包真机验证。

- 2026-12-21 窗口太大：1120×740+侧栏210+菜单19.5px/52px。改980×660/176/16px/44px，卡片padding收紧，首页两列顺序不变。

- 2026-12-21 首页代理 IP/内核卡边框错位：两列 flex 比例不同且 660 高触发矮窗断点取消等高。改同一 CSS 网格行放置（IP/内核第 3 行），回归测试锁定。

- 2026-12-21 TUN 每次输密码、不能指纹：根因是每次 osascript 临时提权（该对话框只认密码、不给 Touch ID），而 Clash Verge 装了常驻特权助手（LaunchDaemon `/Library/LaunchDaemons/io.github.clashverge.helper.plist` + `/Library/PrivilegedHelperTools/` + IPC），装时授权一次、之后免密。修复：V2 首次开 TUN 时一次授权安装特权助手脚本 + sudoers NOPASSWD 规则（visudo 校验），之后开/关走 `sudo -n` 助手免密；助手校验内核名/配置目录/日志路径，pidfile 进程名含 mihomo 才 kill；安装取消直接报错不弹第二次，助手不可用回退旧输密码路径。助手脚本已 sh -n + 坏路径拒绝实测；Rust 需打包真机验证（首次装助手、第二次开 TUN 不弹密码）。

- 2026-12-21 TUN 端口冲突 45617/19091/1054（真机 23:15）：关 TUN 自动恢复系统代理失败、再开 TUN 也冲突。根因两处：① stop_core 对 root 内核只发 kill 不等退出，紧接着 ensure_core 起新内核，旧内核还在拆虚拟网卡占着端口；② 端口预检在特权助手复用/回收之前，App 重启后 pid 记录丢失的孤儿 root 内核占端口时永远报冲突、无清理路径。修复：stop 提权分支 wait_ports_free 最多 5 秒；start_core_inner 端口被占先 reclaim_stale_core（助手 sudo -n stop → lsof 找监听进程、命令行含 mihomo+VueClashMimoV2 才 kill，root 残留且助手不可用才提权杀已核实 pid），回收成功继续启动。单测 25/25；VM 无 cargo，Rust 需打包真机验证（关 TUN 自动恢复代理不再冲突、残留内核时开 TUN 自动回收）。
  - 真机日志时间线（core.log）：23:14:06 TUN 开启→特权助手安装→23:14:10 TUN 内核 pid=55304 以管理员权限启动成功（TUN 本身已通）；23:14:15 关 TUN→23:14:16.041 Mihomo shutting down→同一毫秒自动恢复系统代理报 45617/19091/1054 冲突；23:14:33–42 再开 TUN 四次报 45617/19091 冲突（旧内核未退净）；23:15:05 端口释放后普通内核才起来。修复后关 TUN 会等端口释放、开 TUN 先回收残留。

## 2026-12-21 23:16 TUN开成功不知接管/关报错冲突/再开又密码
- 真机日志：23:14:10 特权助手已安装、TUN内核管理员启动、[TUN] default interface en1；23:14:15关TUN，旧包不等端口释放就恢复系统代理，45617/19091/1054冲突；之后再开也冲突。助手其实已装好，之后本应零密码，冲突是残留/异步退出未等。
- 修复：stop等端口释放+启动前回收残留（上一轮）；本轮删掉启动/停止/回收三处 osascript 回退弹密码（只剩装助手一处，你机器已装好=之后零密码）；孤儿root内核pid丢失也能助手stop；TUN启动后验证接管：utun带198.18.0.1且默认路由走该utun，日志写「TUN 已接管数据包：虚拟网卡 utunX」，验证不到报错停内核不假成功。
- 验证：单测26/26，cargo check aarch64-apple-darwin通过。未真机验证，需打包后开/关/再开TUN确认零密码+日志接管行。

## 2026-12-21 TUN关闭恢复失败：内核正在启动中
- 现象：关TUN自动恢复系统代理报“内核正在启动中，请稍后再试”。
- 根因：start_core互斥等待者等到core_starting变false但内核没跑时直接报错，不接手启动。
- 修复：等待循环中一旦空闲就 claim core_starting 自己启动；仅等满120秒才报错。

## 2026-12-21 23:23 TUN关了杀内核丢包（对标Clash Verge源码修）
- Clash Verge源码：feat/proxy.rs toggle_tun_mode只patch enable_tun_mode；feat/effects.rs Tun=>[ClashConfig]（macOS不RestartCore）；executor ClashConfig=>update_config_in_patch热重载；core/service.rs特权服务常驻，内核始终root运行。系统代理是独立Effect，不随TUN杀内核。
- V2旧写法：关TUN stop_core杀root内核再ensure_core起普通内核，中间系统代理指死端口丢包、端口未释放冲突、恢复失败就没网。
- 修复：elevated内核运行中TUN开/关只write_config+PUT /configs?force热重载+接管验证，失败回滚配置不杀内核；普通内核开TUN才重启为root一次。未真机验证，需打包。

## 2026-12-21 抄ClashVerge 6条优化（状态机/事务/常驻/拆分/IPC/点测）
- 根因复盘：今晚 TUN 一串故障（confirm 静默、nohup、双启动、杀内核丢包、端口冲突、密码反复）源于缺 Clash Verge 三样纪律：RunState 单一事实源、配置事务回滚、内核常驻热重载。
- 修复：新增 runstate.rs（散落 desired_running/core_starting/core_stopping/core_elevated 全删，裁决 should_resident/tun_hot_reload_only/claim_start 一处）；config_tx.rs（mihomo -t 校验不过旧配置不动、原子 rename、.bak 回滚、指纹缓存；所有 PUT /configs 只在 reload_config_tx）；内核常驻（启动即起、关代理/TUN/测速/被接管让出都不杀、reload_core 只热重载，普通内核开 TUN 才换 root 一次）；前端六页+ConfirmDialog 拆组件（模板逐字搬移）；ipc.rs（44 通道表、类型化参数、错误码 CONFLICT/PORT_CONFLICT/NO_SUBSCRIPTION/PRIVILEGE_REQUIRED/CORE_NOT_READY/INVALID_ARG 进 error.log）；docs/真机点测清单.md。
- 顺带修：start_core 循环变量 `_` 被引用（all-targets 编译错误，旧代码从未真编译过这一行）。
- 验证：单测 29/29，cargo check --target aarch64-apple-darwin --all-targets 零警告（fake-cc+占位内核文件，验后已删），vite build + render PASS。未真机验证：打包后按点测清单逐项点（常驻内存、关代理不断网、TUN 开关零密码、坏配置回滚）。

## 2026-12-21 规则页增删未接线
- 后端 add-rule/delete-rule/restore-rules 与界面函数都在，规则页模板没挂输入框/按钮，真机无入口。已接线并同步，热更新生效，真机待点。

## 2026-12-22 TUN接管验证地址写死198.18.0.1（V2应为198.19.0.1）
- 根因：mihomo TUN 网卡地址跟 dns.fake-ip-range 走，V2 fake-ip 段是 198.19.0.1/16（与 V1/Clash Verge 的 198.18 段隔离），utun inet 是 198.19.0.1；verify_tun_takeover 却写死找 inet 198.18.0.1，TUN 真接管了也永远验不过、误报未接管并回滚。
- 修复：验证地址改 198.19.0.1（注释/错误日志同步），单测回归锁 inet 198.19.0.1 + 禁止 inet 198.18.0.1 + fake-ip-range 一致性；点测清单同步。Rust 改动需打包真机复测。

## 2026-12-22 接管后全机没网
真机：当前节点测速 336ms 但 dial PROXY 全超时（ip-api/ipinfo/ipify），接管系统代理后 CV 断开、V2 没网、Muse 断连。根因：接管前不验节点真通，测速用 http generate_204 被劫持假活，自动切换又被「测速还活」否决。修复：https 测速、接管前验证/换活节点/无活节点不接管保留原设置、dial 超时强制换其它节点。单测 30/30，未真机验证，需打包。

## 2026-12-22 TUN 19091 残留冲突
- 只报19091、lsof无监听：控制口TIME_WAIT使bind误判占用。port_free改连接探测；reclaim三轮TERM/KILL+助手stop；ensure_core冲突2秒重试。

## 2026-12-22 CV TUN逐行对照：普通内核换root是残留冲突源头
- CV源码：feat/proxy.rs toggle_tun_mode只patch enable_tun_mode；feat/effects.rs Tun=>ClashConfig（macOS不RestartCore）；feat/executor.rs ClashConfig=>update_config_in_patch事务热重载；core/manager/lifecycle.rs startup_decision Service Ready恒Service（与TUN无关），start_core_inner已运行即no-op，stop只在退出/重启/换核且先清系统代理，sidecar停等exit回执5秒，控制口走unix socket不占TCP。
- V2偏差：助手已装但TUN关时仍起普通内核，开TUN stop_core换root、关TUN又...每次启停撞45617/19091残留（19091 TIME_WAIT误判已由并行修复改连接探测）。
- 修复：use_elevated=tun||tun_helper_ready()，助手已装恒root常驻、TUN只热重载；助手未装且TUN关不弹密码起普通内核。认领残留root内核后reload_config_tx同步配置。助手脚本v2：scan_pids认领/stop pidfile丢失的本应用mihomo残留（新装生效，已装v1靠恒root常驻不再产生换核残留，不强制重装弹密码）。
- 验证：助手脚本sh -n+status+bad bin拒绝实测，单测见README。未真机验证，需打包。

## 2026-12-22 首页代理 IP 不显示（一直空白）
- 真机日志：11:46–11:54 多次查代理 IP 失败 HTTP 502，三站 dial PROXY 全 context deadline exceeded（当前节点假活）；11:54:33 自动切换到美国硅谷8 后 11:54:42 查到 IP 并显示。
- 根因：查询失败前端静默吞掉、IP 卡空白无原因、无自动重试，只能等节点切换/手动刷新；且系统代理/TUN 关时 loadIpInfo 直接返回不查，与内核常驻 + ip-check 专用入口强制走 PROXY 的新架构矛盾，手动刷新还误报「内核未运行」。
- 修复：内核常驻即可查（不看系统代理/TUN 开关）；失败原因红字显示在 IP 卡（不弹框、保留上次结果）；无结果时 15 秒后自动重试（refresh 周期检查，节点自动切换/内核恢复后自动补查）。单测 31/31，vite build PASS，界面热更新同步桌面。

- 2026-12-22 TUN 关自动恢复/打开系统代理与内核随订阅启停是耦合错误：CV 两开关各 patch 一字段（Tun=>ClashConfig 热重载、SystemProxy 独立 Effect），内核 setup 起、quit 停。已删 restore_proxy 与 TUN 通道内 set_system_proxy，should_resident 只看 quitting，无订阅空配置常驻，删光订阅不杀内核。未真机验证，需打包。

## 2026-12-22 每次打包启动弹访问桌面权限
- 根因：热更新 hot_dist_dir 指向 ~/Desktop/VueClashMimoV2/renderer-dist，每次启动读桌面；桌面是 macOS TCC 保护目录，未签名/adhoc 签名每次打包 App 身份都变，TCC 当新 App 重新弹框。加 NSDesktopFolderUsageDescription 也没用，仍每次弹。
- 修复：hot_dist_dir 改数据目录 ~/Library/Application Support/VueClashMimoV2/renderer-dist（不在 TCC 保护范围），代码内零 Desktop 路径；以后界面热更新同步到数据目录（assets 先、index.html 最后），桌面源码只放源码。单测 34/34 回归锁禁止 join("Desktop")。Rust 改动需打包一次，之后启动不再弹桌面权限；未真机验证。

## 2026-12-22 首页当前节点/代理IP右侧空白浪费
- 右列 1.75fr（980窗约502px）但内容短左对齐，右半边空白。改 1.18fr/1.32fr，右列约409px，宽度匀给左列；自动选择下拉 min-width 420→380px 不超卡宽。界面热更新。

## 2026-12-22 打开软件查IP报「内核未运行」假失败
- 真机 12:02:24 新包启动加载数据目录界面，12:02:25 界面查 IP 报内核未运行，12:02:25.7 轮询才拉内核，12:02:31 内核起来。根因：proxy_info 见内核没跑直接报错，不等 setup/轮询的 ensure_core，启动竞态必现。
- 修复：proxy_info 内核没跑时先 ensure_core（启动互斥防并发），成功继续查 IP，失败报「内核未运行且自动拉起失败：真实原因」。单测 36/36。Rust 改动需打包，未真机验证。

## 2026-12-22 六页界面太大系统性紧凑
- 用户：首页/节点/订阅/规则/日志/设置 6 页都太大。根因：2026-12-21「全字体放大」一档（正文15/页头58/菜单16/44/节点卡56/规则行44）叠在 980×660 窗口上，节点页滚动高 853、设置页 980 窗还差 4px 一屏、880 最小窗首页滚动高 974 且品牌名溢出侧栏 3px。
- 修复：App.vue 末尾追加紧凑覆盖块（不改历史块）：正文14/1.4、页头46/标题18、页面边距6/8、菜单15/38、开关42×25、按钮5/12、输入/搜索行32高、首页卡8/11+gap8、自动选择38高、节点卡48高、订阅导入32高/流量图52高/订阅卡标题16.5、规则行36、日志12.5/1.55、设置行4/7；日志/规则列表 max-height 改 calc(100vh-205/190px) 用满窗口；880 品牌12px/图标26px。模板内联 margin 同步收（节点协议卡 8→6、规则/日志 kv 4/10→3/8）。结构/颜色/延迟浅色/1.18+1.32 列宽/IP 与内核同行对齐不变，未改 Rust。
- 验证：单测新增紧凑回归锁（全套见 README 当日条目）、vite build、官方 render PASS；Electron 假桥 mock 数据截图 980×660+880×600 六页：980 节点页滚动高 853→704、设置/订阅/规则/日志一屏放下，880 首页 974→831、节点 1045→704、设置 1179→988；两尺寸无横向溢出，980 首页 IP/内核顶底同线（384/654），品牌右边距 980:32px/880:28px。未真机验证：Mac 字体比 VM 宽，热更新后需真机看六页是否合眼、880 品牌是否贴边。

## 2026-12-22 12:02 真机四项全失败（系统代理/TUN/内核/查IP）逐项根因
- 真机日志时间线（CST）：12:02:24 新包启动、12:02:31 root 内核常驻 pid=66799 起；
  12:02:48 起查 IP 三站 dial PROXY 全 context deadline exceeded→502；
  12:04:08-52 点 TUN 五次，每次 5.4 秒判「未接管」回滚；
  12:04:39/43/54 接管前验证报当前节点美国硅谷 https 测速 167-200ms「真通」；
  12:04:41 看门狗「系统代理被关闭，自动恢复为 127.0.0.1:45617」；12:06:32 内核关。
- TUN 根因（验证假阴性）：TUN 其实已接管——core.log 有 198.19.0.1 源地址流量进内核
  （match Match/DomainSuffix）。macOS mihomo auto-route 不改 default 路由，
  加分流路由 0.0.0.0/1+128.0.0.0/1 走 utun（netstat 显示 0/1、128.0/1）；
  verify_tun_takeover 只认 route get default 走 utun，永远验不过、每次回滚。
  修复：tun_takeover_iface 纯函数认 default 走 utun 或两条 /1 分流都走该 utun，
  失败日志带路由证据；Rust 单测+独立 rustc 实测分流格式。
- 查IP/系统代理根因（死节点假活+换节点不落盘+root 日志盲区）：当前节点美国硅谷
  gstatic 测速活、真实 dial 全超时。11:54 自动切换到美国硅谷8 后查 IP 成功，
  但切换只改内核 API 选择没落盘 state，11:59/12:02 重启 apply_selection 选回死节点；
  且 root 内核日志由助手直写 core.log 不过 push_log，maybe_switch_on_timeout
  对 root 内核是死代码，几十条 dial 超时一次没换。修复三处：自动切换落盘
  selectedGroup/selectedNode；polling 尾随 core.log 新增 mihomo 行查 dial 超时；
  proxy_info 查 IP 失败直接触发换节点（30 秒冷却）。接管前验证改真流量查出口 IP
  （ip-check 入口强制 PROXY），不通换候选并复核、最多 3 个，不再只看测速。
- 系统代理根因（看门狗抢回）：CV enable_proxy_guard 默认关；V2 看门狗却在系统代理
  被外部关闭后 5 秒自动恢复，和用户/Clash Verge 打架。修复：被外部关闭或被接管都
  同步意愿为关、不抢回、清终端注入，内核常驻不杀。
- 内核：本轮内核其实一直活着（pid=66799、控制口/查IP入口都响应，502 是节点 dial
  超时不是内核死）；但 core_running 对 root 内核只看 pid 记录，进程真死了会假报
  运行中且轮询不自愈。修复：kill -0 探活（Operation not permitted 算活），
  死了清 pid/elevated 让轮询拉起。
- 验证：npm test 38/38；cargo check --target aarch64-apple-darwin --all-targets
  exit=0 零警告（假 cc+占位内核，查完已删）；TUN 解析独立 rustc 断言过。
  Rust 改动需打包真机复测：开系统代理应真查 IP 换到活节点、TUN 开日志出现
  「分流路由走 utunX」、关系统代理不被抢回、查 IP 不再连环 502。

## 2026-12-22 热更新改数据目录后仍弹访问桌面：CARGO_MANIFEST_DIR 烘焙桌面路径
- 现象：12:02 新包（热更新已读数据目录）启动仍弹「访问桌面文件夹」，用户 12:14 追问。
- 根因：core_bin() 与 write_config() 的 geo 候选无条件先拼 env!("CARGO_MANIFEST_DIR")/../core 并 exists() 探测。CARGO_MANIFEST_DIR 是编译机源码绝对路径，用户机打包=~/Desktop/VueClashMimoV2/src-tauri，探的就是桌面源码 core/；桌面 TCC 保护+adhoc 签名每次打包身份变，每次启动必弹。且探测命中时用桌面源码内核、不用包内 resource 内核。
- 全查：src/src-tauri/tauri.conf/capabilities/vite/index/scripts 内 Desktop/Downloads/Documents/home_dir 引用，除注释与 speed-test 的 ubuntu-desktop ISO URL 外，运行时路径只有这两处 CARGO_MANIFEST_DIR；其余全在 Application Support/VueClashMimoV2、LaunchAgents、.zshrc/.bashrc。
- 修复：dev_core_dir() #[cfg(debug_assertions)] 才返回 manifest 路径，release 恒 None；core_bin 只认包内 resource_dir，兜底数据目录 mihomo/（不存在如实报错，绝不回桌面）；geo 候选同样门控。
- 验证：单测 38/38（新增 CARGO_MANIFEST_DIR 只许 debug 门控、core_bin 内零引用回归锁）；cargo check aarch64 见同步报告。未真机验证，Rust 需打包后启动确认不弹。

## 2026-12-22 TUN 确认弹框删除
- 用户要求 TUN 不要弹框。toggleTun 删除 askConfirm 分支，点开关直接 call tun 通道；失败仍 toggleError 红字+error.log。系统代理接管确认（CONFLICT）保留应用内弹框。单测新增 toggleTun 内禁止 askConfirm 回归锁。界面热更新同步数据目录+桌面源码。

## 2026-12-22 TUN 验证多条分流路由误杀（error.log 12:14 最新错误）
- 现象：error.log 最新一条 12:14:19「TUN 未验证到接管…路由证据：default 192.168.5.1 en1 | 1 198.19.0.1 utun7 | 2/7 … utun7 | 4/6 … | 8/5 … | 16/4 …」，TUN 开 5 秒被回滚；core.log 同期有 198.19.0.1 源流量进内核，证明已接管。
- 根因：tun 配置 route-exclude-address=["127.0.0.0/8"]，mihomo auto-route 排除该段后把分流路由拆成 1(/8)、2/7、4/6、8/5、16/4、32/3、64/2、128.0/1 共 8 条；验证只认 0/1+128.0/1 两条，永远差一条 0/1。上一轮修 default→两条 /1 时没拿真机 netstat 全表核对拆法。
- 修复：tun_takeover_iface 按覆盖面判定——走该 utun 路由按前缀算覆盖地址数（同 dest 去重、前缀>16 不计），>=90% 判接管（真机 99.6%、两条 /1 为 100%、单条 /1 为 50% 不算）；verify 改查 route -n get 8.8.8.8 界面（只查表不发包），证据留 12 行。Rust 单测加真机 netstat 原文用例。
- 同期日志核对：12:13:58 查 IP 502→触发自动换节点→12:14:01 切美国硅谷8→12:14:26 起接管前真流量验证查到出口 IP→12:14:50 代理 IP 三站一致显示。查 IP/系统代理/内核常驻这轮已通，剩下只有 TUN 验证误杀。
- 验证：单测 38/38；cargo check --target aarch64-apple-darwin --all-targets 通过（fake-cc+占位内核，验后已删）。未真机验证，Rust 需打包后开 TUN 看日志「TUN 已接管数据包」。

## 2026-12-22 全量代码扫描修复（#bug #崩溃 #并发 #错误提示 #优化）

- `set_terminal_env`：`.zshrc/.bashrc` 被手工改坏（END 标记在 START 之前）时 `replace_range(a..end)` 会 panic 崩主进程；改为从 MARK 之后找 MARK_END，保证 end > a。
- `load_state_recover`：state.json 半截/损坏（非对象 JSON）时此前静默用默认配置覆盖写回，丢用户订阅与设置；改为先备份 `state.json.corrupt-<pid>` 并写入 recovered 提示，再以默认值启动。
- `config_tx`：`tmp_path` 由固定 pid 改为 pid+原子序号，消除 bridge 并发/后台线程同时 `write_config` 共用临时文件的竞态；`rollback` 改临时文件+rename 原子还原。
- `trigger_node_switch`：线程内用 Drop 守卫复位 `node_switching`，线程 panic 也不会永久卡死自动切节点。
- 热更新静态服务器：先做路径词法检查，再 `canonicalize` 校验真实路径必须位于 dist 目录内（防符号链接越界读 `state.json` 等文件），单文件上限 64MB；`hot_resolve` 对根路径/以 `/` 结尾路径即使目录暂不存在也落到 `index.html`（修复 `hot_resolve_path` 单测在 /tmp/dist 不存在时失败）。
- `open_path`：子进程后台 `wait()` 回收，消除每次打开目录/日志留下的僵尸进程；spawn 失败静默不 panic。
- 其他：`update-check` 网络失败/非 JSON/空数据友好中文提示。
- 验证：`cargo test` 14/14、`npm test` 38/38、`vite build` 通过；Rust 改动需重新打包生效。

## 2026-12-22 TUN/系统代理/内核/退出全链路修复（#bug #TUN #系统代理 #内核 #退出 #真机点测）

- 用户反馈：TUN 打开弹框、TUN 开/关都失败；TUN 失败连带系统代理无法开关/无法上网；内核总启动失败；要求打开 App 就启动内核、退出 App 结束、启动别弹桌面权限框。按要求先扫 error.log/core.log 再修。
- 日志定位（12:14 旧包）：TUN「未验证到接管…路由证据」因多条分流路由被误杀（前轮已改覆盖 ≥90% 判定）；系统代理指向已退出 Clash Verge 的失效 127.0.0.1:7897 被当冲突，且关闭时还原旧快照导致整机断网；启动弹 TCC 因 release 仍探测 CARGO_MANIFEST_DIR/桌面路径（前轮已改为数据目录）；内核启动失败后确认 root 内核可常驻，问题在关 TUN/失败路径会 stop_core。
- TUN（app.rs dispatch "tun"）：删除 prev_snapshot/restore_snapshot；对标 Clash Verge 只 patch enable_tun_mode 热重载。打开：内核未起走 ensure_core（内含接管验证），已起则 reload_config_tx + verify_tun_takeover；关闭：先 monitor_tun_learn(flush=true) 学最后一波，reload 后轮询 20×150ms 确认 utun/分流路由撤掉才算成功。任何失败只回滚 TUN 开关（开失败确保关、关失败恢复开）并返回错误，内核常驻不杀、系统代理不动；start_core_inner 接管验证失败也只回滚 tun 配置不再 stop_core；ensure_core 遇「未接管/TUN 特权助手」不重试（避免被“内核已在运行”当成功）。TUN 全程无确认框（前端 toggleTun 直调 tun 通道）。
- 系统代理（detect_conflict/stop_system_proxy_only/start_all）：新增 local_endpoint_alive（本机 host 250ms TCP 探测是否真在监听，非本机按活着算），失效的本机端口不算冲突，V2 直接接管；删除接管前快照与还原逻辑，关闭只关闭指向本软件的代理，不再还原别的软件留下的 7897 死快照；start_all/stop 清 proxy_cache 强制重读系统代理状态；确认弹框文案改为「只关闭指向本软件的代理，不还原旧设置」。
- 退出/内核：cleanup 等待 4s→8s（先关系统代理再停内核，防 networksetup 串行调用耗尽时间留下孤儿 root 内核）；新增 libc 依赖与 SIGTERM/SIGINT/SIGHUP 兜底（信号处理器只置 AtomicBool，后台线程调 cleanup 后 exit），kill/系统关机也能清理系统代理与停内核。
- 真机点测（新包 12-23 00:25 打包、桌面 .app，App pid 45677 / root 内核 45752）：启动即 `内核已以管理员权限常驻启动 pid=45752` + `内核已启动（内核常驻，系统代理未开、TUN未开）`，无桌面权限弹框（截图核对）；点系统代理接管 45617，networksetup web/secure/socks 三项均指 127.0.0.1:45617，curl 经 45617→204、直连百度 200、apple 200；系统代理开着点 TUN 开：无弹框，日志「TUN 已接管数据包：虚拟网卡 utun7 已创建，分流路由走 utun7（热重载，内核未重启）」，ifconfig 有 inet 198.19.0.1、netstat 多条 198.19.0.1→utun7 分流路由，联网正常；点 TUN 关：日志「TUN 已关闭（热重载，内核常驻未杀，系统代理继续可用…）」，utun/分流路由 0 条、内核仍在、系统代理开关未动；代理向外部关闭时看门狗记「系统代理已被外部关闭，V2 同步为关闭、不抢回（内核常驻不杀）」；SIGTERM 45677：日志「收到退出信号（SIGTERM/SIGINT），退出前清理：关系统代理、停内核」→ mihomo shutting down，App/mihomo 进程消失、utun 0 条、系统代理三项 Enabled:No。
- 验证：`npm test` 41/41（新增 TUN 失败隔离/失效端口不冲突/不还原快照/关闭确认路由撤/SIGTERM 兜底回归锁）；`cargo test --offline` 15/15（新增 dead_local_proxy_not_conflict）；`npx tauri build --bundles app` 成功（跳过 DMG 打包失败步骤）；renderer-dist 已同步、桌面 .app 已替换。
- 备注：点测期间本机 Clash Verge 在运行并占用 7897（活端口），且检测到另有并发操作在切同一 App 开关，冲突弹框分支本轮未稳定复现（12:30 旧包真机验证过弹框与确定接管），以单测+代码路径核对为准。

## 2026-12-23 全量扫描修复落地 + 系统代理/TUN 真机功能复核（#bug #性能 #安全 #TUN #系统代理 #内核 #真机点测）

- 扫描报告：docs/全量代码扫描与架构分析.md（技术栈 Tauri2+Rust+Vue3+Vite6+mihomo、双入口网络原理、44 IPC 通道、内存实测 App 主进程 48.1MB）。本轮按“先保证系统代理/TUN 正常使用”修复：
- state.json 原子写：写 `state.json.tmp-<pid>-<seq>` + `sync_all()` + rename，损坏文件读取后保留 .bak 备份恢复；不再直接覆盖半截写。
- 订阅脏规则：`subscription_rules` 缺策略段的规则（如 `DOMAIN,x`、`DOMAIN,c,no-resolve`）直接跳过，不再补成 `DOMAIN,PROXY` 让 `mihomo -t` 整份失败；逻辑规则（AND/OR/NOT）按括号深度 `split_top_level` 拆分，不被内部逗号拆坏。
- sidecar 日志管道：空行不再 `break` 退出读取线程（否则约 64KB 日志塞满管道卡死内核），只有读错误/EOF 才退出。
- 内核自动拉起退避：新增 restart_fails/restart_next_at，瞬时失败 2→4→8…上限 60s，永久失败（授权取消/找不到内核/端口冲突/配置校验/助手不可用/未接管）5 分钟后再试，避免每秒 build_config+写配置+校验+sudo 风暴。
- 关闭系统代理只关“指向本软件端口的 (服务,协议)”（不再一票关掉所有服务），并绕过缓存回读；不还原旧快照。
- cleanup 并行：关系统代理与停内核并行（各 8 秒预算内）避免 networksetup 串行超时留孤儿 root 内核；SIGTERM/SIGINT/SIGHUP 兜底验证通过（kill -TERM 后 App/mihomo 均消失）。
- V1 种子订阅竞态：下载完成后若内核已运行立即 reload_core 热重载，节点页不再一直空等到手动操作。
- 内核配置保存保护：external-controller*/external-ui*/listeners 由应用统一管理，改值拒绝保存；tun.enable 必须走首页 TUN 开关（带接管验证/回滚）。
- 热更新服务器：并发连接上限 16、单行 2KB、请求头合计 8KB、读写各 5 秒超时、线程栈 128KB；单实例握手改随机 nonce（`ClashMimoV2 focus <hex>` 必须原样回显）。
- 终端环境变量 rc：不存在且关闭时跳过、循环清全部标记、改前备份 .vueclashmimo.bak 原子写，修复标记倒置时 replace_range panic。
- core_running 改用 `libc::kill(pid,0)`（EPERM 视为存活），去掉每秒多次 fork `/bin/kill`。
- 前端业务错误捕获：ctxEditProfile/ctxCopyUrl/openKernelConfig/openEditor/saveEditor/saveDns 等补 try/catch，失败只回传 error.log 不弹全局错误框。
- 最小窗首页排版：880×600 仍两列（左列系统代理/TUN+代理模式+内核，右列当前节点+代理IP），卡片自适应高度、整体可滚动；桌面 961+ 不变。
- TUN 特权助手：新装写 v3 硬化解（只跑 root 属主内核副本、sudoers 仅免密 start/stop/status、配置按 SUDO_USER 推导并校验属主）；**老机器已装 v1/v2 继续沿用原 start bin dir log 参数免密**，不强制升级弹管理员密码框。实测本机 12-21 装的 v1 助手：TUN 开/关全程无弹框。
- 真机点测（12-24 00:12 新包，App 50134 / root 内核 50197）：启动即「内核已以管理员权限常驻启动」「内核已启动（系统代理未开、TUN未开）」；点系统代理弹冲突确认框（7897 Clash Verge 活端口）→ 点确定接管，Wi-Fi 三项均指向 127.0.0.1:45617，curl 经 45617→204、直连百度 200；点 TUN 开无弹框，日志「TUN 已接管数据包：虚拟网卡 utun7 已创建，分流路由走 utun7（热重载，内核未重启）」，ifconfig 见 198.19.0.1、netstat 14 条 utun 路由；点 TUN 关日志「TUN 已关闭（热重载，内核常驻未杀…）」，utun/路由清零、内核 pid 不变、经 45617 仍 200/204；再点系统代理关，UI 变 off、核心保持运行、直连正常（OS 随后被外部 Clash Verge 重新设回 7897 是其自身行为，非本应用还原）；SIGTERM 退出清理日志与进程消失验证通过。
- 测试：`npm test` 42/42（新增助手版本兼容断言）、`cargo test --offline` 17/17（新增订阅脏规则/热更新限行单测）、`npx tauri build --bundles app` 成功；renderer-dist 已同步，桌面 .app 已替换。

## 2026-12-24 核心三件事独立 + 多网卡主用服务判定（#系统代理 #TUN #内核 #看门狗 #热重载 #查IP #真机点测）

- 内核生命周期：只跟 App 启动/退出绑定（有订阅启动即 root 常驻、Cmd+Q/SIGTERM 退出清理停内核）。修复启动/退出竞态：`start_core`/`claim_start`/`start_core_inner` 均检查 `quitting`，root 路径拿到 pid 后若正在退出立刻 `sudo -n helper stop`，普通路径立即 kill+wait，`start_core` 返回后若 quitting 再 `stop_core`，避免退出瞬间留下孤儿内核。
- 热重载保留所选节点：mihomo `PUT /configs?force=true` 热重载后 Selector 会回到配置里第一个成员。新增/重写 `apply_selection`：按 `state.selectedGroup/selectedNode` 先 `PUT /proxies/GLOBAL {"name":"PROXY"}`，校验成员存在（`member(&grp,&node)`）再 `PUT /proxies/PROXY`，Selector 分组再 `PUT /proxies/{grp}`；`reload_config_tx` 成功与回滚、`mode` 切换、TUN 热重载后都调用；`select-proxy` 把全球智能/香港智能/AI专用 分组内切节点也落盘 `selectedGroup/selectedNode`，解决“代理开着却悄悄走别的节点/热重载后无网/查 IP 与所选节点不一致”。
- 查 IP 与接管验证同路径：删除 `ip-check` 专用 listener 与 `ip_check_port`（`Shared`/`infra_config`/`build_config`/`start_core_inner` 全清），`proxy_info` 与 `verify_current_node_or_switch` 均改走系统代理同一 mixed 端口（`state_port(shared)`）：规则/全局=所选节点出口，直连=本地出口，与系统代理实际流量完全一致。
- 系统代理打开不再弹冲突确认框：`start_all` 删除 `CONFLICT:` 拦截/`force`/让出逻辑，检测到其他代理软件（如 Clash Verge 7897）只记日志“系统代理原指向其他代理软件（…），本软件直接接管为 127.0.0.1:…（端口互不冲突，不依赖/不影响其他软件）”后直接接管；前端删除 `ConfirmDialog` 引用/`confirmBox`/`askConfirm`/`toggle-force`，`toggle()` 直接调用；`dispatch` 日志过滤去掉 `CONFLICT:` 豁免。关闭只关指向本软件端口的 (服务,协议)，不还原旧快照。
- **多网卡主用服务判定（12-24 02:18 真机根因）**：本机有 3 个网络服务（10G网线 en0 / Thunderbolt Bridge bridge0 / Wi-Fi en1）。Clash Verge guard 只改写主用服务 Wi-Fi 的代理为 7897，而 10G/Thunderbolt 仍指向 45617；旧判定“任一服务指向本软件就算开着”被非主用服务骗过 → 看门狗永不重新接管、界面显示已连接，实际流量走 7897/被关闭，查 IP 与系统代理出口不一致。新增：
  - `active_service_name()`：`/sbin/route -n get default` 取默认出口网卡 → `networksetup -listnetworkserviceorder` 的 `Device:` 映射服务名；TUN/VPN 默认路由为 utun/lo 时退回按服务顺序找第一块 `ifconfig` up 且有 inet 的物理网卡；5 秒缓存。
  - `system_proxy_states_raw` 每个服务带 `active` 字段；`ProxyOwner{Ours,Off,Other(desc)}` + `proxy_owner/proxy_is_ours`：主用服务启用的协议全部指向本软件才算 Ours；指向别的端口（7897 等，不论对方是否存活）是 Other 不是 Off；主用服务一个代理都没开是 Off；无主用信息时退化为任一服务判定。
  - `state` 接口 `systemProxyOn`、启动恢复 `ours`、关闭/回滚判定统一按主用服务（`proxy_is_ours`；关闭/回滚仍用 `states_any_ours` 把所有指向本软件的残留关干净）。
- 看门狗重写：5 秒全量扫描 → 2 秒一轮、`active_proxy_state_raw()` 只读主用服务 3 个代理（约 50ms）；`desired_proxy=true` 期间主用服务被其他软件改走或被关闭/清空，一律 `set_system_proxy(true)` 重新接管回本软件端口（不弹框、不让出、不改/不停对方软件与内核；日志 30 秒节流）；流量整点结算仍 5 秒一次。模拟改 Wi-Fi 为 7897 后 0.73 秒恢复 45617；Verge guard 运行期间约 60 秒改写一次、V2 2 秒内恢复。
- `set_system_proxy` 优化：开启只写“和本软件端口不一致”的 (服务,协议)（旧实现每次全服务 21 次 networksetup 重写，真机重接管耗时十几秒、给对方 guard 大窗口），写完 `system_proxy_states_fresh` 回读，若被插队改走立刻补写，最多 4 轮仍不对才报错；关闭后回读确认无指向本软件的残留（被改回/权限不足报错）。
- 测试：`npm test` 44/44（改写测试 12 旧“同步为关闭、不抢回”断言；新增测试 44 锁主用服务判定/看门狗 2 秒重读/差异写回读补写）；`cargo test` 17/17；`npx tauri build --bundles app` 成功（81.68 MiB，二进制 md5 `0d6f9890381e8687bb5ff50b02c69228`）。
- 真机点测（12-24 02:34 新包，App pid 87168 / root 内核 87223，期间 Clash Verge 运行占 7897）：
  - 启动：`内核已以管理员权限常驻启动 pid=87223`、`内核已启动（内核常驻，系统代理未开、TUN未开）`，无弹框。
  - 点系统代理（Wi-Fi 正指向 7897）：无确认框，日志直接接管 45617 + 接管前验证出口 IP `142.0.138.58`（[Ghepler] 美国硅谷6）；三服务均 45617，scutil 45617，google 204 / baidu 200，`proxy-info` 142.0.138.58 与所选节点一致。
  - 看门狗：手工把 Wi-Fi 改 7897（10G/Thunderbolt 仍 45617），0.73 秒内被拉回 45617，日志“系统代理被外部改走（127.0.0.1:7897（Web）），已按开关状态重新接管回 127.0.0.1:45617”；Verge guard 周期改写时同样 2 秒内恢复。
  - 三模式：规则=142.0.138.58（美国硅谷6）、全局=142.0.138.58、直连=113.201.51.116（本地联通），`proxy-info` 与系统代理出口一致，内核 pid 全程不变。
  - TUN：系统代理开/关两种状态下点 TUN 开/关均无弹框；开=utun7+分流路由走 utun7、热重载内核未重启、TUN 数据出口 142.0.138.58、系统代理状态不变；关=utun7 撤销、系统代理仍开且经 45617 google 204/baidu 200；内核 pid 81149 全程未变（实测轮次）。
  - 关系统代理：仅关闭指向 45617 的协议（三服务），内核常驻不杀，直连百度 200；Wi-Fi 随后被 Verge guard 写回 7897 属对方行为与本软件无关。
  - SIGTERM：1 秒内 App 与内核退出，日志“收到退出信号（SIGTERM/SIGINT）…”，V2 无代理残留。
  - 探针注入已清理：数据目录 `renderer-dist/` 为干净构建（无 probe.js）。
- 备注：02:27 桌面 `VueClashMimoV2.app` 被外部移走（Desktop 目录 mtime 02:27:16）导致进程被结束，系统代理残留死端口 45617；重新部署后启动即识别主用服务指向本软件并拉起内核恢复。App 被强杀/崩溃不会走 cleanup，会残留 OS 代理，下次启动自愈；正常退出（Cmd+Q/SIGTERM）清理干净。

## 2026-12-24 V2 与 Clash Verge 互斥（#互斥 #系统代理 #TUN #看门狗 #真机点测）

- 背景：上一版看门狗每 2 秒把系统代理重新接管回 45617，Clash Verge 的 guard 又改回 7897，两边同时显示已打开、来回抢，流量走错导致 V2 无法上网，也干扰正在用的 Clash Verge。新口径：V2 与 Clash Verge 必须互斥，不能同时打开，不互相抢写。
- 互斥判定（`app.rs`）：`other_live_proxies`（主用服务启用的协议指向其他“活着”的本机端口，250ms TCP 探活；死端口不算占用）、`foreign_tun_takeover`（存在非 198.19.0.1 的 utun 且默认/分流路由覆盖 >=90% IPv4 即外部 TUN 接管）、`foreign_occupancy`（以上任一命中）。
- 打开入口拒绝：`start_all` 与 `"tun"` 开启分支在改任何状态前调用 `foreign_occupancy`，命中即返回业务错误并写 warning 日志，不弹确认框、不写 OS 代理、不热重载、不杀内核；关 TUN 始终允许（让出）。`"tun"` 分支加 `proxy_busy_guard` 防看门狗半途误判。
- 看门狗重写为 5 秒被动同步（不再抢）：读取主用服务归属 + 外部活端口 + 外部 TUN；有其他软件占用时立即让出——只关指向本软件的 (服务,协议)、TUN 同步置 false 并热重载、desired_proxy=false、we_set_proxy=false，日志“检测到其他代理软件占用（…），本软件互斥让出…”；无占用但系统代理被外部关闭或只剩失效死端口则同步关闭、不抢回。
- `state` 接口新增 `systemProxyOwner`（ours/off/other）与 `systemProxyOther`；前端 `App.vue` 存 `proxyOther`，首页在未连接时显示“系统代理正由其他代理软件占用（…）· 本软件与它互斥未抢占，要用本软件请先关闭对方”；`toggle` 失败后缀改为“系统代理未指向本软件、网络不受影响”。
- 清理：移除 `Shared.proxy_reassert_at`；`start_all` 不再走 `detect_conflict` 直接接管日志。
- 测试：`npm test` 44/44（更新旧接管断言并加互斥断言）；`cargo test` 18/18（新增 `mutual_exclusion_helpers` 覆盖外部 TUN/活端口/死端口/本软件自身）；`npx tauri build --bundles app` 成功（81.68 MiB，md5 `4cf8d8bd636cfd770e069755c833004e`）。
- 真机点测（12-24 02:43 新包，App pid 94075 / root 内核 pid 94135；Clash Verge 运行占 7897）：
  - Verge 占用时：点系统代理/TUN 均无弹框、直接拒绝并在开关下方红字显示互斥原因；OS 代理保持 Wi-Fi=7897、10G/Thunderbolt off，内核 pid 不变；界面从启动即显示“未连接”及“正由其他代理软件占用…未抢占”。
  - 临时结束 Verge 界面进程（内核仍监听 7897）并关闭 OS 代理状态后点系统代理：成功打开，三服务均 45617，google 204 / baidu 200，出口 IP `142.0.138.58` 与所选节点 [Ghepler] 美国硅谷6 一致，`proxy-info` 一致，内核 pid 不变；此时 TUN 开/关回归通过（utun7 创建/撤销、系统代理保持 on、google 204、内核 pid 不变）。
  - 重开 Clash Verge：Verge 将 Wi-Fi 改回 7897 后，V2 5 秒内让出并记录“检测到其他代理软件占用（系统代理 …7897…），本软件互斥让出…”，只关 10G/Thunderbolt 的 45617，desired_proxy=false、界面未连接并提示占用，内核常驻；持续观察无来回抢（OS 恒定 7897，Verge 经 7897 google 204）。
  - 探针注入已清理，数据目录 `renderer-dist` 为干净构建。

## 2026-12-25 代理互斥规范（#代理互斥 #ProxyLease #状态机 #只看主用服务 #外部释放不自动恢复 #TUN-IPv6 #配置事务并发 #诊断清理 #真机点测）

- 背景（用户纠偏）：上一版看门狗只做“被动同步让出”，但仍存在多处不符合互斥口径——`set_system_proxy` 关闭时会按 `mac_services()` 扫描全部服务、`active_proxy_state_raw` 走 5 秒缓存、旧版 10G/Thunderbolt 遗留 45617 会被日常开关顺手清理、外部代理释放后状态语义不清、TUN 检测只看 IPv4 覆盖。本次按“V2 只管理当前主用网络服务、外部代理优先、释放后必须手动恢复、绝不修改/终止 Clash Verge”重写。
- **明确废弃**：旧文档中“看门狗 2 秒重新接管回 45617”“看门狗按开关状态自动抢回”“关闭时清理所有服务旧配置”均为已废弃设计，自 2026-12-24 `3c14c8b` 起不再自动抢回，自本次 2026-12-25 起进一步禁止自动恢复并只操作租约服务。历史段落仅作变更记录，不代表当前行为。
- 状态机（`runstate.rs`）：新增 `ProxyState { Off, Starting, Active, Yielded, Failed }` 为单一事实源，移除 `RunState.desired_proxy` 布尔字段（改为由状态推导 `desired_proxy()`）；新增 `proxy_error`、`manual_required`、`active_service`、`proxy_external_released`、`generation`；唯一转换入口 `begin_proxy_start/mark_proxy_active/mark_proxy_yielded/mark_proxy_off/mark_proxy_failed/mark_external_released`；`snapshot()` 输出 `proxyState/proxyError/manualRequired/activeService/externalReleased/desiredProxy`；`mark_external_released` 只在 `Yielded` 时置提示标记，绝不改回 Active/Starting；新增单测 `proxy_state_machine_transitions`。
- ProxyLease（`app.rs`）：`Shared` 移除 `we_set_proxy`，新增 `proxy_lease: Option<ProxyLease>`，记录 V2 实际写入的 `service/host/port/generation/web/secure/socks`（仅记录当前仍指向本软件端口的协议）；`from_state/has/any`；`set_system_proxy(true)` 回读全部协议指向本软件并写租约后才返回成功；切换主用服务时先按旧租约安全释放旧服务；关闭只按租约 `(服务, 协议)` 且当前 `kind_ours` 才 `networksetup -set...proxystate off`，被 Clash Verge 改成 7897 的绝不触碰；`release_lease_entries/rollback_written_service` 同样只处理仍指向本软件的项并回读确认无残留。
- 只操作当前主用网络服务（P0）：`service_proxy_state_raw(svc)` 只读单个服务三协议；`active_proxy_state_fresh()` 实时探测默认路由对应服务，识别失败返回 `[]`（不回退扫描全部服务）；`active_service_name_fresh()` 实时刷新缓存；`set_system_proxy(true)` 强制实时识别主用服务，写前/写后各再确认一次，主用变化或识别失败立即停止并回滚本次写入；写入前若该服务已有外部活代理直接拒绝（`当前主用服务 {} 正被其他代理软件占用`）；不遍历 `mac_services()`。
- 冲突检测统一范围（P1）：`ProxyOwner` 增加 `Unknown`；`proxy_owner/other_live_proxies/active_proxy_state_raw/foreign_occupancy/detect_conflict` 统一只看当前主用服务；`detect_conflict` 与 `states_any_ours` 保留为诊断/兼容用途；`system_proxy_states_fresh` 提供强制刷新路径；普通 UI 查询 5 秒缓存，关键开关/让出操作全部走实时探测并刷新 `proxy_cache`。
- 普通开关只处理租约（P1）：`stop_system_proxy_only` 只释放租约服务，不清理其他网卡旧遗留、不还原旧快照；新增独立诊断通道 `proxy-leftovers`（只读扫描全部服务列出旧版残留）与 `cleanup-proxy-leftovers`（必须传入用户确认的 `services`，跳过当前租约/主用服务，只关仍指向本软件端口的协议）；两个通道已登记进 `ipc.rs` 白名单（修复首次真机报“未知接口”）；设置页新增“旧版代理残留诊断（只读扫描）→ 显示服务/协议 → 确认清理”入口。
- 看门狗（P1）：仍 5 秒一轮只读检测；检测到外部占用：若 `Active`/有租约/开了 TUN → 按租约释放本软件系统代理项、清终端环境、TUN 同步置 false 并热重载（不杀内核）、置 `Yielded` 并写 `manual_required`；已 `Yielded` 时只保持不重复清理；**外部代理释放后只置 `proxy_external_released` 并保持 `Yielded`，绝不自动调用开启逻辑**，只有用户手动点击触发 `start_all` 才从 `Yielded → Starting` 并重新做完整冲突检查；系统代理被外部直接关闭（非占用）时同步 `Off`、不抢回；全程不调用 `kill/pkill/killall`、不写 7897、不动 Clash Verge 配置/进程/端口。
- TUN 外部接管检测增强（P1）：`foreign_tun_takeover(ifconfig, netstat4, netstat6, route4_default, route6_default, vpn_connected, other_proxy_running)`：候选为 UP 且带非本软件 IPv4 或全局 IPv6 的 `utun`；判定接管 = IPv4/IPv6 默认路由走它、或 IPv4 分流覆盖 ≥90%、或 IPv6 有 `default/::/0/前缀≤48` 且接口有全局 IPv6；归属 = 198.18 fake-ip 或存在其他代理进程（`verge-mihomo/clash-verge/非 vueclashmimo 的 mihomo`）→ 外部；仅 `scutil --nc` 有 Connected 且无其他代理进程 → 视为系统 VPN 不算；归属未知但确实接管 → 保守按外部占用提示“未知 utun”。`foreign_tun_takeover_system()` 收集 ifconfig、inet/inet6 路由、route get IPv4/IPv6、`scutil --nc list`、`ps -axo command=`。TUN 入口先强制刷新主用服务、再做 `foreign_occupancy` 检查；关 TUN 永远允许。
- 网络切换/端口变化：`lease_from_current_active()` 启动恢复只按当前主用服务重建租约；端口/TUN 变化先按旧租约释放旧代理，`reload_core` 失败或 `reapply_system_proxy` 失败都会置 `Failed/Yielded` 并清终端环境，不留下“显示 Active 实际未接管”；`reapply_system_proxy` 遇到外部占用归 `Yielded`。
- 配置事务并发（审计项）：`config_tx.rs` 新增全局 `TX_LOCK/lock_tx() -> TxGuard`，`write_config()` 与 `reload_config_tx()` 全程持锁；`write_config_unlocked()` 的 `config_fingerprint` 只在 `commit_atomic` 成功后更新（避免校验通过但提交失败导致指纹与磁盘不一致）；新增并发单测 `tx_serialized_under_concurrency`（4 线程并发 commit 后配置与 .bak 均为完整版本）。
- 前端（`src/App.vue`/`HomePage.vue`/`SettingsPage.vue`）：只展示后端状态、不自判所有权；`doRefresh` 读取 `activeServiceNow/systemProxyOwner/runState.proxyState/proxyError/manualRequired/externalReleased`；首页展示“当前主用服务 / 系统代理归属 / V2 状态（已关闭/启动中/已接管/已让出/失败）”；外部释放显示“外部代理已释放，V2 未自动恢复，请手动点击开启。”；让出/失败显示原因；开关仍只调后端 `toggle/tun`。
- 测试与构建：`npm test` 44/44（重写旧“看门狗自动同步/全服务扫描”断言，新增 2026-12-25 规范覆盖 + IPv6/VPN/租约单测）；`cargo test` 21/21（更新 `mutual_exclusion_helpers` 为 7 参数并新增 IPv6-only、系统 VPN、VPN+其他代理、unknown utun、非主用服务忽略等场景；新增 `proxy_lease_tracks_only_our_protocols`、`tx_serialized_under_concurrency`、`proxy_state_machine_transitions`）；`cargo check` 0 warning；`npm run build` 通过；`npx tauri build --bundles app` 成功（81.73 MiB，可执行文件 md5 `7f23b07865a71dfa788934ca2135d619`，已部署 `~/Desktop/VueClashMimoV2.app`）。注：仓库既有代码未按 rustfmt 全量格式化（HEAD 即 8000+ 行 diff），本次未整文件重排以免制造无关大 diff。
- 真机点测（12-25 00:15–00:26，新包；Clash Verge 全程运行 pid 96241 / 内核 96248 占 7897 未被改动或终止，V2 启动前 Wi-Fi=7897、10G网线/Thunderbolt Bridge 遗留 45617 三项）：
  - 占用拒绝：启动后 `proxyState=yielded`、`systemProxyOwner=other`、`activeServiceNow=Wi-Fi`，首页提示“正由其他代理软件占用…未抢占”；点「系统代理」「TUN 模式」均无弹框、开关下方红字显示原因，Wi-Fi 保持 7897、10G/Thunderbolt 保持 45617；7 秒后仍 `yielded`、V2 内核常驻。
  - 外部释放不自动恢复：外部把 Wi-Fi 三协议关掉（模拟 Verge 释放）后，看门狗 ≤5 秒置 `externalReleased=true` 且保持 `yielded`、`systemProxyOwner=off`，首页出现“外部代理已释放，V2 未自动恢复，请手动点击开启。”；持续观察 ≥60 秒（含 Verge guard 随后自行写回 7897 的场景）均未自动打开；手动再点系统代理时若 7897 又被占用则重新检查并拒绝。
  - V2 打开（Wi-Fi 空闲窗口）：点系统代理成功，仅 Wi-Fi 三协议写为 45617（10G/Thunderbolt 未被日常开关修改，仍保持当时的关闭/旧值），`proxyState=active`、`systemProxyOwner=ours`、`activeService=Wi-Fi`，首页显示“系统代理归属：本软件 / V2 状态：已接管”；经 `127.0.0.1:45617` 访问 baidu=200、gstatic=204。
  - 被 Verge guard 覆盖后让出：Verge guard 将 Wi-Fi 改回 7897 后 ≤5 秒看门狗置 `yielded`、`systemProxyOwner=other`，不触碰 7897、10G/Thunderbolt 未被清理，V2 内核仍运行（pid 20437），Verge 内核 96248 存活且经 7897 访问 200；界面显示“已让出、请手动点击重新检查并开启”。
  - 手动关闭：重新在空闲窗口打开成功（Wi-Fi 45617）后点关闭，Wi-Fi 三协议全部关闭，其他服务保持不动；`proxyState=off`、`systemProxyOwner=off`，首页“V2 状态：已关闭”；V2 内核仍在运行（pid 34036），终端环境变量标记已清除。
  - 残留诊断/清理：`proxy-leftovers` 返回 `10G网线`、`Thunderbolt Bridge` 的 Web/HTTPS/SOCKS（`leaseService=null, port=45617`）；按确认调用 `cleanup-proxy-leftovers` 后两服务被清理、复查 `items=[]`，Wi-Fi（Verge 7897）未被触碰。
  - 收尾：V2 已 SIGTERM 退出且无 V2 内核残留；数据目录 `renderer-dist` 恢复干净构建（无 `probe.js`）；Wi-Fi 已还原为 Clash Verge 的 127.0.0.1:7897（scutil 7897、curl 200），10G/Thunderbolt 旧版 45617 残留已按诊断清理为关闭；Clash Verge 进程 pid 96241/96248 全程未变。
- 已知限制/未真机覆盖：主用服务识别失败、操作期间默认路由切换回滚、IPv6-only/TUN/VPN 归属判定由 Rust 单测覆盖，未在本机伪造网络切换实测；本轮未做真实 TUN 开/关回归（TUN 入口占用拒绝已验证）；Clash Verge 自带 guard 会在数秒到数十秒内把系统代理写回 7897，因此 V2 真机成功打开需在对方 guard 尚未写回的空闲窗口进行，日常使用应保持两者只开其一。

## 2026-12-25 看门狗严格只读：不再定时写 Wi-Fi 系统代理配置（#看门狗只读 #不写WiFi代理 #不抢ClashVerge #热更新）

- 用户口径（最高优先级）：Clash Verge 已开启代理、监听端口并使用配置时，看门狗不得定时写 Wi-Fi 代理配置、不得抢；系统代理/TUN/内核/端口都不与 Clash Verge 争 Wi-Fi 代理配置。
- 修改 `src-tauri/src/app.rs` 的 `watchdog_loop`：
  - 删除“检测到外部占用时按租约调用 `set_system_proxy(false)` 释放本软件项”的全部写操作；看门狗函数内不再出现 `set_system_proxy` 调用、不再直接执行 `networksetup`（测试断言锁死）。
  - 外部占用时只更新状态机为 `Yielded`、清终端环境变量、同步关闭本软件 TUN（仅改 V2 自己的配置并热重载，不杀内核），保留内部租约记录供用户手动关闭/重新开启时按“当前仍指向本软件才处理”清理；不碰对方 7897，也不清理 Wi-Fi 上任何项。
  - 系统代理被外部关闭/改走（不再属于本软件）时只把本地状态置 `Off` 并作废内部租约记录，不调用任何 `networksetup` 写操作。
  - 日志文案更新为“看门狗只读不动系统代理配置、不抢不清理…”。
- 测试：`tests/unit.test.mjs` 看门狗断言改为严格只读（禁止 `set_system_proxy(`、`run_cmd(`、`setwebproxy*` 等写命令）；`npm test` 44/44；`cargo test` 21/21；`cargo check` 0 warning。
- 构建与部署：`npm run build`、`npx tauri build --bundles app` 成功（81.73 MiB，可执行文件 md5 `a8a90e4797cb7751798713228b2d00f6`），已部署 `~/Desktop/VueClashMimoV2.app`；已热更新数据目录 `~/Library/Application Support/VueClashMimoV2/renderer-dist`（干净构建，无探针）。
- 真机复测（05:33–05:34，Clash Verge pid 96241/内核 96248 全程未动）：Wi-Fi 空闲窗口启动 V2 → 点系统代理成功（Wi-Fi 三协议 45617，状态 active/ours，首页“已接管”）；经 45617 访问 baidu=200、gstatic=204。随后 Clash Verge guard 写回 7897：≤5 秒 V2 自动置 yielded（proxyError 显示外部 7897，UI 已让出、手动开启），Wi-Fi 保持 7897 未被 V2 改写；**看门狗日志未出现任何“释放租约/写配置”动作**；10G/Thunderbolt 未被日常开关触碰。测后已停 V2、清探针并恢复干净 renderer-dist；Wi-Fi=127.0.0.1:7897（scutil 7897，经 7897 访问 200），Clash Verge 正常。
- 构建缓存清理：测试/构建完成后按用户要求删除 `src-tauri/target`、`node_modules`、`dist`、`renderer-dist`、`src-tauri/gen` 等编译/缓存产物，仅保留源码（部署的 `~/Desktop/VueClashMimoV2.app` 与数据目录热更新文件不受影响）。

## 更新日志
- 2026-12-25 看门狗严格只读（05:34）：移除 `watchdog_loop` 内两处 `set_system_proxy(false)` 写调用，外部占用/外部关闭时只更新状态（Yielded/Off）与内部租约、清终端、关自有 TUN，绝不写 Wi-Fi 代理配置、不抢不清理；测试锁死看门狗不得调用 `set_system_proxy`/`networksetup` 写命令；npm 44/44、cargo 21/21、release md5 `a8a90e4797cb7751798713228b2d00f6` 已部署 Desktop 并热更新 renderer-dist；真机 CV 占 7897：V2 窗口期打开 45617 联网 200/204，被 guard 改回后 ≤5 秒让出且不写配置，CV 进程未动；测后已清理编译/缓存仅留源码。
- 2026-12-25 代理互斥规范（00:26）：新增 `ProxyState` 五态状态机（替代 `desired_proxy` 布尔）、`ProxyLease` 租约（只关仍指向本软件端口的租约服务/协议，CV 的 7897 不动）；开启强制实时探测主用服务、写前写后确认、变化回滚，不再遍历全部服务；外部占用/TUN（新增 IPv6 路由、系统 VPN 与进程归属判定）→ 拒绝开启/让出 Yielded，外部释放只提示不自动恢复，必须手动点击重新检查；新增 `proxy-leftovers` 只读诊断 + `cleanup-proxy-leftovers` 确认清理（设置页入口）；`config_tx` 全局事务锁 + 指纹提交后更新；前端首页显示主用服务/代理归属/V2 状态/手动开启提示；单测 npm 44/44、cargo 21/21、release 81.73 MiB md5 `7f23b07865a71dfa788934ca2135d619`；真机：Verge 占 7897 时拒绝、释放后 ≥60s 不自动恢复、空闲窗口打开 45617 联网 200/204、被 guard 改回后 ≤5s 让出不杀内核、手动关闭只关 Wi-Fi、旧版 10G/Thunderbolt 45617 由诊断清理，CV 进程/配置/端口全程未动。
- 2026-12-24 V2 与 Clash Verge 互斥：其他软件活着占用主用服务系统代理/其 TUN 接管时，打开系统代理与 TUN 直接拒绝并显示原因；看门狗改 5 秒被动同步，占用或外部关闭即让出（只关本软件代理、TUN 同步关闭，不抢回、不杀内核）；state 增 systemProxyOwner/Other，首页提示“被其他代理软件占用”；真机点测双向互斥通过（单测 44/44、cargo 18/18，md5 `4cf8d8bd636cfd770e069755c833004e`）。
- 2026-12-24 核心三件事与多网卡修复：热重载后 apply_selection 保留所选节点/智能分组切节点落盘；查 IP 与接管验证改走系统代理同一 mixed 端口并移除 ip-check；系统代理打开直接接管无确认框（删 ConfirmDialog/toggle-force/CONFLICT）；新增主用网络服务判定（active_service_name/ProxyOwner），看门狗 2 秒只读主用服务、被改走/关闭即重新接管；set_system_proxy 差异写+回读补写 4 轮；启动/退出竞态防孤儿内核；真机点测系统代理/三模式/TUN/退出全通过（单测 44/44、cargo 17/17）。
- 2026-12-23 全量扫描修复：state 原子写、订阅脏规则跳过、sidecar 空行不断流、自动拉起退避、只关指向本软件代理、退出并行清理、V1 种子热重载、内核配置保护、热更新限流+单实例 nonce、core_running 免 fork、前端业务错误不弹框、最小窗两列；TUN 助手 v3 硬化并兼容老 v1/v2 免密；真机点测系统代理/TUN/联网/退出通过（单测 42/42、cargo 17/17）。
- 2026-12-22 TUN/系统代理/内核/退出修复：TUN 失败只回滚不杀内核不动系统代理、关 TUN 确认 utun/分流路由撤掉、TUN 全程无弹框；失效本机代理端口不算冲突、关闭不还原旧快照；cleanup 8 秒；SIGTERM/SIGINT/SIGHUP 兜底清理；真机点测通过（单测 41/41、cargo 15/15）。
- 2026-12-22 代码扫描修复：终端环境变量清理 panic 修复、state.json 损坏备份提示、配置临时文件并发唯一化与原子回滚、自动切节点守卫复位、热更新路径防符号链接越界与根路径修复、子进程回收。
