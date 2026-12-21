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
