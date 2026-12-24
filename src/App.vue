<template>
<div class="layout p-layout" :class="{closing:closingWindow}">
  <div class="p-shell">
  <aside class="p-aside">
    <div class="p-brand"><span class="p-brand-icon" aria-hidden="true"><img :src="catIcon" alt=""/></span><span class="p-brand-text"><b>ClashMimoV2</b></span></div>
    <nav>
      <button v-for="m in menus" :key="m.id" :class="{active:page===m.id}" @click="page=m.id; msg=''; refresh()">
        <span class="menu-icon"><Icon :name="m.icon"/></span><span class="menu-text">{{ m.name }}</span><span v-if="m.id==='sub' && subs.length" class="menu-badge">{{ subs.length }}</span>
      </button>
    </nav>
  </aside>

  <main>
    <header v-if="page!=='home'" class="page-head">
      <h1>{{ pageTitle }}</h1>
      <div class="head-actions">
        <template v-if="page==='proxy'">
          <div class="btn-group">
            <button v-for="m in modeList" :key="m[0]" :class="{contained:mode===m[0]}" @click="setMode(m[0])">{{ m[1] }}</button>
          </div>
          <button :disabled="testing.size>0" @click="testDelay('全部')">{{ testing.size ? 'test…' : '全部延迟测试' }}</button>
        </template>
        <template v-else-if="page==='sub'">
          <button class="head-icon" title="全局扩展覆写配置" @click="openEditor('merge')"><Icon name="layers"/></button><button class="head-icon" title="全局扩展脚本" @click="openEditor('script')"><Icon name="terminal"/></button><button class="head-icon" :disabled="busy || !subs.length" title="全部更新" @click="refreshAllSubs"><svg class="refresh-icon" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M21 12a9 9 0 1 1-2.64-6.36"/><path d="M21 3v6h-6"/></svg></button><button class="head-icon" title="新建" @click="showName=!showName"><Icon name="plus"/></button>
        </template>
      </div>
    </header>

<div class="page-body">

<HomePage v-if="page==='home'" v-model:auto-menu-open="autoMenuOpen" :running="running" :switching="switching" :core-uptime="coreUptime" :busy="busy" :test-current-node="testCurrentNode" :tun="tun" :flag-text="flagText" :current-node="currentNode" :display-node="displayNode" :clean-node-name="cleanNodeName" :testing="testing" :delay-class="delayClass" :delay-ms="delayMs" :node-detail="nodeDetail" :node-types="nodeTypes" :auto-select-nodes="autoSelectNodes" :pick-auto-node="pickAutoNode" :node-label="nodeLabel" :delays="delays" :home-fastest-nodes="homeFastestNodes" :ip-loading="ipLoading" :load-ip-info="loadIpInfo" :copy-text="copyText" :ip-info="ipInfo" :ip-error="ipError" :ip-place-cn="ipPlaceCn" :toggle="toggle" :toggle-tun="toggleTun" :toggle-error="toggleError" :proxy-other="proxyOther" :active-service="activeService" :proxy-owner="proxyOwner" :proxy-state="proxyState" :proxy-error="proxyError" :external-released="externalReleased" :manual-required="manualRequired" :mode-tiles="modeTiles" :mode="mode" :set-mode="setMode" :core-running="coreRunning" :version="version" :rules-info="rulesInfo" :open-kernel-config="openKernelConfig"/>

<div class="card" v-if="false">
          <div class="card-head"><span class="icon-box green"><Icon name="wifi"/></span><h2>Wi-Fi 硬件</h2>
            <button class="icon-btn" title="刷新硬件信息" @click="loadNetwork(true)"><svg class="refresh-icon" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M21 12a9 9 0 1 1-2.64-6.36"/><path d="M21 3v6h-6"/></svg></button></div>
          <div class="card-body">
            <template v-if="wifi?.ok">
              <div class="kv"><span>网络</span><b>{{ wifi.ssid || '' }}{{ wifi.phy ? ' · ' + wifi.phy : '' }}</b></div>
              <div class="kv"><span>频段 / 频宽 / 信道</span><b>{{ [wifi.band, wifi.width, wifi.channel ? '信道 ' + wifi.channel : ''].filter(Boolean).join(' · ') }}</b></div>
              <div class="kv"><span>信号 / 噪音</span><b>{{ wifi.signal ?? '' }}{{ wifi.noise!=null ? ' / ' + wifi.noise : '' }} dBm</b></div>
              <div class="kv"><span>协商速率</span><b>{{ wifi.rate ? wifi.rate + ' Mbps' : '' }}</b></div>
            </template>
            <small v-else>{{ wifi?.err || '读取中…' }}</small>
          </div>
        </div>

        <div class="card" v-if="false">
          <div class="card-head"><span class="icon-box green"><Icon name="ethernet"/></span><h2>有线网卡（2.5G）</h2>
            <button class="icon-btn" title="刷新硬件信息" @click="loadNetwork(true)"><svg class="refresh-icon" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M21 12a9 9 0 1 1-2.64-6.36"/><path d="M21 3v6h-6"/></svg></button></div>
          <div class="card-body">
            <template v-if="eth">
              <div class="kv"><span>网卡</span><b>{{ [eth.vendor, eth.product].filter(Boolean).join(' ') || eth.name || '' }} · {{ eth.active ? '已插线' : '未插线' }}</b></div>
              <div class="kv"><span>协商速率</span><b>{{ eth.active ? (eth.media || eth.subtype || '') : '未插线' }}</b></div>
              <div class="kv"><span>IP</span><b>{{ eth.ip || '' }}</b></div>
            </template>
            <small v-else>没读到有线网卡信息，点刷新再看。</small>
          </div>
        </div>
<NodesPage v-if="page==='proxy'" v-model:node-search="nodeSearch" :protocols="protocols" :sub-protocol-kinds="subProtocolKinds" :sub-protocol-counts="subProtocolCounts" :current-protocol="currentProtocol" :copy-protocol="copyProtocol" :copied-proto="copiedProto" :page-hidden="pageHidden" :proxy-groups="proxyGroups" :collapsed="collapsed" :usable-count="usableCount" :group-hidden="groupHidden" :display-node="displayNode" :node-label="nodeLabel" :delays="delays" :testing="testing" :test-delay="testDelay" :visible-nodes="visibleNodes" :is-active-node="isActiveNode" :select="select" :node-types="nodeTypes" :eff-delay="effDelay" :delay-class="delayClass"/>

<SubscriptionsPage v-if="page==='sub'" v-model:sub-url="subUrl" v-model:sub-name="subName" v-model:show-name="showName" v-model:drag-idx="dragIdx" v-model:sub-menu="subMenu" v-model:rename-sub="renameSub" v-model:rename-text="renameText" :busy="busy" :paste-sub="pasteSub" :import-sub="importSub" :today-down-text="todayDownText" :yesterday-down-text="yesterdayDownText" :hour-down-text="hourDownText" :down-total-text="downTotalText" :down-area-points="downAreaPoints" :down-line-points="downLinePoints" :down-peak-m-bs="downPeakMBs" :down-half-m-bs="downHalfMBs" :down-speed-class="downSpeedClass" :down-m-bs="downMBs" :traffic-log-path="trafficLogPath" :traffic-log-size-text="trafficLogSizeText" :traffic-log-time-text="trafficLogTimeText" :open-traffic-log="openTrafficLog" :now-text="nowText" :subs="subs" :current-sub-id="currentSubId" :drop-sub="dropSub" :sub-action="subAction" :open-sub-menu="openSubMenu" :fmt-types="fmtTypes" :sub-urls="subUrls" :fmt-g-b="fmtGB" :fmt-expire="fmtExpire" :pct="pct" :ctx-action="ctxAction" :ctx-rename="ctxRename" :ctx-nodes="ctxNodes" :ctx-edit-profile="ctxEditProfile" :ctx-copy-url="ctxCopyUrl" :save-rename="saveRename"/>

<SettingsPage v-if="page==='settings'" v-model:autostart="autostart" v-model:port="port" v-model:dns-override="dnsOverride" v-model:ipv6="ipv6" v-model:log-level="logLevel" :running="running" :busy="busy" :toggle="toggle" :tun="tun" :toggle-tun="toggleTun" :toggle-error="toggleError" :save-settings="saveSettings" :mode-list="modeList" :mode="mode" :set-mode="setMode" :call="call" :forced-apps="forcedApps" :save-dns="saveDns" :save-log-level="saveLogLevel" :app-version="appVersion" :update-checking="updateChecking" :check-update="checkUpdate" :update-url="updateUrl" :open-update-download="openUpdateDownload" :update-msg="updateMsg" :version="version" :open-kernel-config="openKernelConfig" :copy-port="copyPort" :copy-text="copyText" :allow-lan="allowLan" :leftover-items="leftoverItems" :leftover-checked="leftoverChecked" :leftover-msg="leftoverMsg" :scan-leftovers="scanLeftovers" :clean-leftovers="cleanLeftovers"/>

<RulesPage v-if="page==='rules'" v-model:rule-search="ruleSearch" v-model:rule-regex="ruleRegex" v-model:rule-case="ruleCase" v-model:new-rule="newRule" :rules-info="rulesInfo" :filtered-rules="filteredRules" :add-rule="addRule" :del-rule="delRule" :restore-rules="restoreRules"/>

<LogsPage v-if="page==='logs'" v-model:log-filter="logFilter" v-model:log-search="logSearch" v-model:log-regex="logRegex" v-model:log-case="logCase" v-model:log-paused="logPaused" v-model:log-desc="logDesc" :clear-logs="clearLogs" :load-logs="loadLogs" :paths="paths" :traffic-log-path="trafficLogPath" :log-counts="logCounts" :filtered-logs="filteredLogs"/>

    </div>
        <div v-if="editor" class="modal-mask" @click.self="closeEditor(true)"><div class="editor" :class="{max:editorMax}"><div class="editor-head"><b>{{ editorTitle }}</b><span>{{ editorHint }}</span></div><div class="code-wrap"><pre class="line-nos">{{ editorText.split('\n').map((_,i)=>i+1).join('\n') }}</pre><pre class="code-hl" v-html="editor==='traffic-log'?highlightLog(editorText):highlight(editorText)"></pre><textarea v-model="editorText" spellcheck="false" @scroll="syncEditorScroll"></textarea></div><div class="editor-foot"><span><button @click="pasteEditor">粘贴</button><button @click="formatEditor">格式化</button><button v-if="editor==='traffic-log'" @click="openTrafficLog">刷新</button><button @click="editorMax=!editorMax">最大化</button></span><span><button @click="closeEditor(true)">取消</button><button class="contained" @click="saveEditor">保存</button></span></div></div></div>
  </main>
  </div>
</div>
</template>
<script setup>
import { ref, computed, onMounted, onUnmounted, watch } from 'vue'
import catIcon from './cat.png'
import Icon from './components/Icon.vue'
import HomePage from './components/HomePage.vue'
import NodesPage from './components/NodesPage.vue'
import SubscriptionsPage from './components/SubscriptionsPage.vue'
import RulesPage from './components/RulesPage.vue'
import LogsPage from './components/LogsPage.vue'
import SettingsPage from './components/SettingsPage.vue'
import { APP_VERSION, checkForUpdate } from './update-check.js'
import { isTimeoutHidden, isSlowHidden, hiddenStats, hiddenSummary, allHiddenReason, mergeDelayResults, nextTimeoutCounts, testedFromResults } from './node-visibility.js'
const appVersion = APP_VERSION
const updateChecking = ref(false), updateMsg = ref(''), updateUrl = ref('')
async function checkUpdate() {
  if (updateChecking.value) return
  updateChecking.value = true; updateMsg.value = '正在检查更新…'; updateUrl.value = ''
  try { const r = await checkForUpdate('VueClashMimoV2'); updateMsg.value = r.message; updateUrl.value = r.status === 'available' ? r.url : '' }
  catch (e) { updateMsg.value = String(e?.message || e) }
  finally { updateChecking.value = false }
}
function openUpdateDownload() { if (updateUrl.value) window.open(updateUrl.value, '_blank') }

// 小图标组件与 ICON_PATHS 已拆到 components/Icon.vue（原样搬移）；六页模板拆到 components/*Page.vue，状态与逻辑仍在本文件
const menus = [{id:'home',name:'首页',icon:'home'},{id:'proxy',name:'节点',icon:'nodes'},{id:'sub',name:'订阅',icon:'sub'},{id:'rules',name:'规则',icon:'rules'},{id:'logs',name:'日志',icon:'logs'},{id:'settings',name:'设置',icon:'settings'}]
const modeTiles = [['rule','规则'],['global','全局'],['direct','直连']]
const modeList = [['rule','规则'],['global','全局'],['direct','直连']]
const subUrls = ref({})
const page = ref('home'), running = ref(false), coreRunning = ref(false), coreStartedAt = ref(0), nowTick = ref(Date.now()), busy = ref(false), switching = ref(false), closingWindow = ref(false)
const msg = ref(''), err = ref(''), toggleError = ref('') // 开关失败专用可见提示：显示在系统代理/TUN 开关下方，成功或再点即清
const proxyOther = ref('') // 主用服务系统代理被其他代理软件（如 Clash Verge）占用时的描述，界面提示互斥未抢占
// 2026-12-25 互斥规范：这些字段全部来自后端 state，前端只展示、不自行判断代理所有权/互斥
const activeService = ref(''), proxyOwner = ref('unknown'), proxyState = ref('off'), proxyError = ref(''), externalReleased = ref(false), manualRequired = ref(false)
// 旧版代理残留独立诊断/清理：先只读扫描并展示，用户确认后才清理（日常开关流程不扫描其他服务）
const leftoverItems = ref([]), leftoverChecked = ref(false), leftoverMsg = ref('')
async function scanLeftovers() { leftoverMsg.value=''; try { const r = await call('proxy-leftovers'); leftoverItems.value = r.items || []; leftoverChecked.value = true; leftoverMsg.value = leftoverItems.value.length ? `发现 ${leftoverItems.value.length} 个服务仍有本软件旧版代理残留（不在当前租约内，日常开关不会动它们）` : '未发现旧版代理残留' } catch(e) { leftoverMsg.value='检测失败：' + String(e?.message||e) } }
async function cleanLeftovers() { if (!leftoverItems.value.length) return; try { const r = await call('cleanup-proxy-leftovers', { services: leftoverItems.value.map(x => x.service) }); const done = r.cleaned?.length || 0; await scanLeftovers(); const rest = leftoverItems.value.length; leftoverMsg.value = `已按确认清理 ${done} 个服务的旧版残留` + (rest ? `；仍有 ${rest} 个服务残留，请查看原因` : '') } catch(e) { leftoverMsg.value='清理失败：' + String(e?.message||e) } }
// 红色错误提示框已删除：所有 err 只写 error.log（后端 pushLog level=error 追加），界面不显示、不闪
let lastErrLogged='', lastErrLoggedAt=0
function logErr(v){ const m=String(v||'').trim(); if(!m||(m===lastErrLogged&&Date.now()-lastErrLoggedAt<60000))return; lastErrLogged=m; lastErrLoggedAt=Date.now(); try{ apiInvoke('client-error', m).catch(()=>{}) }catch{} }
watch(err, v=>logErr(v))
const mode = ref('rule'), sub = ref(null), subs = ref([]), currentSubId = ref(null), subUrl = ref(''), subName = ref(''), showName = ref(false)
const groups = ref([]), delays = ref({})
const collapsed = ref({})
// 延迟测试中间态：点测试先全部显示 test… 动画，至少 1 秒后才更新真实延迟，避免点了像没反应
const testing = ref(new Set())
// Timeout 计数（持久化）：只要测出连不通（1 次）节点页就直接不显示，不等 3 次、没有折叠栏；手动全部/分组延迟测试时才临时显示一起测，测通回来、仍连不通继续隐藏
const timeoutCounts = ref((() => { try { return JSON.parse(localStorage.getItem('vueclashmimo-v2-timeoutCounts') || '{}') } catch { return {} } })())
// 隐藏条件（2026-12-21 用户纠正）：只有系统代理/TUN 开启、且本轮测速后，Timeout/>500ms 慢节点才隐藏；
// 代理关闭时全部节点显示不隐藏（哪怕历史 Timeout/慢）；开代理后自动测速，测完才隐藏。
// 规则在 node-visibility.js（可单测）；隐藏了多少必须在节点页显示出来，全藏时显示原因，不能一片空白让人以为没订阅。
const testedNodes = ref(new Set()) // 本轮真测过（拿到数字结果）的节点；代理开关切换时清空，重新测完才许隐藏
const visibilityCtx = () => ({ hidingEnabled: running.value || tun.value, tested: testedNodes.value, currentNode: currentNode.value, chain: currentGroupChain.value, testing: testing.value, delays: delays.value, timeoutCounts: timeoutCounts.value, effDelay })
const isTimeoutNode = n => isTimeoutHidden(n, visibilityCtx())
const isFolded = n => isSlowHidden(n, visibilityCtx()) // >500ms 慢节点同上，代理开+测过才隐藏
function recordDelayResults(d) { testedNodes.value = testedFromResults(testedNodes.value, d); const c = nextTimeoutCounts(timeoutCounts.value, d); timeoutCounts.value = c; try { localStorage.setItem('vueclashmimo-v2-timeoutCounts', JSON.stringify(c)) } catch (e) { console.warn('Timeout 计数存 localStorage 失败（不影响本次显示）', e) } }
const wifi = ref(null), ethernet = ref([])
const eth = computed(() => ethernet.value[0] || null)
const port = ref(45617), autostart = ref(false), tun = ref(false), version = ref(''), delayMs = ref(0), forcedApps = ref([])
const ipInfo = ref(null), ipInfoAt = ref(''), ipLoading = ref(false), ipError = ref(''), copiedProto = ref('')
// 代理 IP 只显示 IPv4（强制 IPv4 查询，不要 IPv6）+ 英文城市国家 + 中文翻译 + 服务商（不显示时区/本地IP）
const PLACE_CN = {'Los Angeles':'洛杉矶','San Jose':'圣何塞','San Francisco':'旧金山','Seattle':'西雅图','New York':'纽约','Chicago':'芝加哥','Dallas':'达拉斯','Phoenix':'凤凰城','Denver':'丹佛','Miami':'迈阿密','Atlanta':'亚特兰大','Houston':'休斯敦','Portland':'波特兰','Las Vegas':'拉斯维加斯','Salt Lake City':'盐湖城','Kansas City':'堪萨斯城','Ashburn':'阿什本','Toronto':'多伦多','Vancouver':'温哥华','London':'伦敦','Frankfurt':'法兰克福','Amsterdam':'阿姆斯特丹','Paris':'巴黎','Tokyo':'东京','Osaka':'大阪','Singapore':'新加坡','Hong Kong':'香港','Taipei':'台北','Seoul':'首尔','Sydney':'悉尼','Mumbai':'孟买','Bangkok':'曼谷','Kuala Lumpur':'吉隆坡','Jakarta':'雅加达','Manila':'马尼拉','Hanoi':'河内','Ho Chi Minh City':'胡志明市','United States':'美国','Canada':'加拿大','United Kingdom':'英国','Germany':'德国','Netherlands':'荷兰','France':'法国','Japan':'日本','South Korea':'韩国','Korea':'韩国','Australia':'澳大利亚','India':'印度','Thailand':'泰国','Malaysia':'马来西亚','Indonesia':'印度尼西亚','Philippines':'菲律宾','Vietnam':'越南','Taiwan':'台湾','China':'中国'}
const ipPlaceCn = computed(() => [PLACE_CN[ipInfo.value?.city], PLACE_CN[ipInfo.value?.country]].filter(Boolean).join('，'))
let ipSeq = 0, lastNodeForIp = '', lastIpQueriedNode = '', ipRetryAt = 0, nodeTypes = ref({}), rulesInfo = ref(null), newRule = ref(''), logList = ref([]), logCounts = ref({}), logFilter = ref('all'), logLevel = ref('warning')
// 代理IP缓存（节点+结果）存 localStorage：热更新重挂载时同节点直接恢复显示，不再查一遍（多次热更新连着查看起来像定时刷新）
let ipCache = null; try { ipCache = JSON.parse(localStorage.getItem('vueclashmimo-v2-ip-cache') || 'null') } catch {}
const editor=ref(''),editorText=ref(''),editorMax=ref(false),editorSubId=ref(null)
const editorTitle=computed(()=>({merge:'全局扩展覆写配置',script:'全局扩展脚本',kernel:'内核配置文件 config.yaml',profile:'订阅配置文件','traffic-log':'traffic.log'}[editor.value]||''))
const editorHint=computed(()=>({merge:'对所有订阅生效',script:'对所有订阅生效',kernel:'只显示基础设施项；节点/分组/规则由订阅生成，不在此显示',profile:'保存后热更新内核','traffic-log':trafficLogPath.value}[editor.value]||''))
const subMenu=ref(null),renameSub=ref(null),renameText=ref('')
function openSubMenu(e,s){ subMenu.value={x:Math.min(e.clientX,innerWidth-220),y:Math.min(e.clientY,innerHeight-300),s} }
async function ctxAction(ch){ const id=subMenu.value.s.id; subMenu.value=null; await subAction(ch,id) }
function ctxRename(){ renameSub.value=subMenu.value.s; renameText.value=subMenu.value.s.name; subMenu.value=null }
async function saveRename(){ const id=renameSub.value.id; renameSub.value=null; busy.value=true; try{ await call('rename-sub',{id,name:renameText.value.trim()}); await refresh() }catch{} busy.value=false }
function ctxNodes(){ const name=subMenu.value.s.name; subMenu.value=null; nodeSearch.value=''; collapsed.value={...collapsed.value,[name]:false}; page.value='proxy'; refresh() }
async function ctxEditProfile(){ const s=subMenu.value.s; subMenu.value=null; try { editorSubId.value=s.id; editorText.value=await call('get-sub-profile',s.id)||''; editor.value='profile' } catch {} }
async function ctxCopyUrl(){ const id=subMenu.value.s.id; subMenu.value=null; try { const url=await call('get-sub-url',id); await copyText(url) } catch {} }
function closeEditor(clearMsg){ editor.value=''; editorText.value=''; editorSubId.value=null; editorMax.value=false; if(clearMsg) msg.value='' } // 取消/关闭即清文本，配置内容不留在页面内存里
async function openKernelConfig(){ try { editorText.value=await call('get-kernel-config')||''; editor.value='kernel' } catch {} }
async function openEditor(k){try{editorText.value=await call('get-global-extend',k)||'';editor.value=k}catch{}}
async function saveEditor(){ if(editor.value==='traffic-log'){ try{ const r=await call('save-traffic-log',editorText.value); if(Number.isFinite(r?.size)) trafficLogSize.value=r.size; msg.value='traffic.log 已保存' }catch(e){ err.value='保存日志失败：'+(e.message||e); return } } else { try { if(editor.value==='kernel') await call('save-kernel-config',editorText.value); else if(editor.value==='profile') await call('save-sub-profile',{id:editorSubId.value,text:editorText.value}); else await call('save-global-extend',{kind:editor.value,text:editorText.value}) } catch { return } } closeEditor(); await refresh().catch(()=>{}) }
async function pasteEditor(){try{editorText.value=await apiInvoke('read-clipboard')}catch(e){err.value='粘贴失败：剪贴板读不到，用 Cmd+V 手动粘贴'}}
function formatEditor(){editorText.value=editorText.value.split('\n').map(x=>x.trimEnd()).join('\n')}
const highlight=t=>t.replace(/&/g,'&amp;').replace(/</g,'&lt;').replace(/^([A-Za-z0-9_-]+)(:)/gm,'<b class=hl-key>$1</b>$2').replace(/(#.*)$/gm,'<i class=hl-com>$1</i>')
// 日志高亮（类 Markdown/代码编辑器）：日期时间、[标签]、流量数字+单位、关键词分色；先转义再上色，日志内容不进 DOM 解析
const highlightLog=t=>String(t||'').replace(/&/g,'&amp;').replace(/</g,'&lt;').replace(/(\d{4}-\d{2}-\d{2}[ T]\d{2}:\d{2}(?::\d{2})?|\[[^\]]+\]|\d+(?:\.\d+)?\s*(?:TB|GB|MB|KB|B)\b|全天下载流量|下载流量|流量统计)/g,m=>/^\d{4}-/.test(m)?'<span class=hl-date>'+m+'</span>':m.startsWith('[')?'<span class=hl-tag>'+m+'</span>':/\d/.test(m)?'<span class=hl-num>'+m+'</span>':'<span class=hl-kw>'+m+'</span>')
function syncEditorScroll(e){ const w=e.target.parentElement; if(!w) return; const hl=w.querySelector('.code-hl'), nos=w.querySelector('.line-nos'); if(hl) hl.style.transform='translate('+(-e.target.scrollLeft)+'px,'+(-e.target.scrollTop)+'px)'; if(nos) nos.style.transform='translateY('+(-e.target.scrollTop)+'px)' }
const nodeSearch=ref('')
const effDelay=n=>{ if(delays.value[n]) return delays.value[n]; const g=groups.value.find(x=>x.name===n); if(!g) return 0; if(g.now && delays.value[g.now]) return delays.value[g.now]; const a=(g.all||[]).map(x=>delays.value[x]).filter(Boolean); return a.length?Math.min(...a):0 }
const filteredNodes=g=>{let a=[...(g.all||[])];const q=nodeSearch.value.trim().toLowerCase();const dm=new Map(a.map(n=>[n,effDelay(n)]));if(q){const m=q.match(/delay<([0-9]+)/);a=a.filter(n=>m?(dm.get(n)&&dm.get(n)<+m[1]):displayNode(n).toLowerCase().includes(q))}const nm=new Map(a.map(n=>[n,displayNode(n)]));a.sort((x,y)=>((dm.get(x)||1e9)-(dm.get(y)||1e9))||nm.get(x).localeCompare(nm.get(y)));return a}
// 模板里 visibleNodes/usableCount 每组被调多次，computed 一次算好整表，渲染只查表
const visibleByGroup = computed(() => { const m = {}; for (const g of groups.value) m[g.name] = filteredNodes(g).filter(n => !isFolded(n) && !isTimeoutNode(n)); return m })
const visibleNodes = g => visibleByGroup.value[g.name] || []
const usableCount = g => visibleNodes(g).length
// 已隐藏账目：每组 + 全页（去重），visible+Timeout+慢=总数；节点页搜索行/分组头显示，全藏显示原因
const hiddenByGroup = computed(() => { const m = {}; const ctx = visibilityCtx(); for (const g of groups.value) m[g.name] = hiddenStats(filteredNodes(g), ctx); return m })
const groupHidden = g => hiddenByGroup.value[g.name] || { total: 0, visible: 0, timeout: 0, slow: 0, hidden: 0, allHidden: false }
const pageHidden = computed(() => hiddenStats(proxyGroups.value.flatMap(g => filteredNodes(g)), visibilityCtx()))
const ruleSearch = ref(''), ruleRegex = ref(false), ruleCase = ref(false)
const dnsOverride=ref(''),ipv6=ref(false); async function saveDns(){ try { await call('settings',{dnsOverride:dnsOverride.value,ipv6:ipv6.value}); msg.value='DNS/IPv6 已保存并热更新' } catch { await refresh().catch(()=>{}) } }
const logSearch = ref(''), logRegex = ref(false), logCase = ref(false), logPaused = ref(false), logDesc = ref(true), logClearedAt = ref(0)
function makeMatcher(text, useRegex, caseSensitive) {
  if (!text) return { fn: () => true, err: '' }
  if (useRegex) { try { const re = new RegExp(text, caseSensitive ? '' : 'i'); return { fn: v => re.test(v), err: '' } } catch (e) { return { fn: () => false, err: '正则写错了：' + e.message } } }
  const needle = caseSensitive ? text : text.toLowerCase()
  return { fn: v => (caseSensitive ? v : v.toLowerCase()).includes(needle), err: '' }
}
const ruleMatcher = computed(() => makeMatcher(ruleSearch.value, ruleRegex.value, ruleCase.value))
const ruleSearchErr = computed(() => ruleMatcher.value.err)
const filteredRules = computed(() => (rulesInfo.value?.rules || []).filter(r => ruleMatcher.value.fn(r.rule + ' ' + r.source)))
const logMatcher = computed(() => makeMatcher(logSearch.value, logRegex.value, logCase.value))
const logSearchErr = computed(() => logMatcher.value.err)
const filteredLogs = computed(() => {
  let list = logList.value.slice(logClearedAt.value)
  if (logFilter.value !== 'all') list = list.filter(l => l.level === logFilter.value)
  list = list.filter(l => logMatcher.value.fn(l.level + ' ' + l.line))
  return logDesc.value ? [...list].reverse() : list
})
const proxyGroupNow = computed(() => groups.value.find(x=>x.name==='PROXY')?.now || '')
const switchGroups = computed(() => groups.value.find(x=>x.name==='PROXY')?.all || [])
const proxyGroups = computed(() => groups.value.filter(g => switchGroups.value.includes(g.name)))
const allNodes = computed(() => [...new Set(groups.value.filter(g=>switchGroups.value.includes(g.name)).flatMap(g=>(g.all||[]).filter(n=>!smartGroups.includes(n) && !isFolded(n) && !isTimeoutNode(n))))].map(n=>[n,displayNode(n)]).sort((x,y)=>((delays.value[x[0]]||1e9)-(delays.value[y[0]]||1e9))||x[1].localeCompare(y[1])).map(x=>x[0]))
// 美国节点判定与主进程 isUSNode 同一套（节点名认地区，不用出口 IP）
function isHKNode(n){ return /香港|🇭🇰|Hong ?Kong|\bHK\b/i.test(String(n || '').replace(/^\[[^\]]+\]\s*/, '')) }
function isUSNode(n){ return /美国|🇺🇸|洛杉矶|纽约|硅谷|西雅图|芝加哥|达拉斯|凤凰城|圣何塞|波特兰|丹佛|亚特兰大|迈阿密|United States|\bUSA\b|\bUS\b|Los Angeles|New York|Seattle|Chicago|Dallas|San Jose|Phoenix|Portland|Denver|Atlanta|Miami|Ashburn/i.test(String(n || '').replace(/^\[[^\]]+\]\s*/, '')) }
// 最快 5 个必须含 1 个美国节点：美国 AI 工具要用美国 IP，纯按延迟取前五全是香港/日本时打不开。
// 前五里没有美国时，拿延迟最低的美国节点（没测过速的美国节点也算，标「未测」）顶掉第 5 个；订阅里真没有美国节点才不硬凑。
function fastestFive(){ const tested = allNodes.value.filter(n => delays.value[n] > 0); const pool = tested.length ? tested : allNodes.value; const top = pool.slice(0, 5)
  if (top.length && !top.some(isUSNode)) { const us = pool.find(isUSNode) || allNodes.value.find(isUSNode); if (us) { if (top.length >= 5) top[4] = us; else top.push(us) } }
  return top }
// 首页自动选择展示：最快 5 个（内部仍保底美国节点供 AI 工具，界面不写）；只展示不可点击，避免误点切换 IP 断连接
const homeFastestNodes = computed(() => fastestFive())
// 自动选择下拉：按延迟升序 10 个，200ms 以内的优先排满，不够再用更慢的补到 10 个；手动点选无感切换
const autoMenuOpen = ref(false)
// 下载流量：主进程每秒推 traffic（内核 downloadTotal 累计大小 + 差分速度，所有连接合计）；标题显示累计下载大小，曲线/当前/峰值是速度
const downHistory = ref(Array(60).fill(0))
const downTotal = ref(0)
const fmtBytes = v => { if (v == null || !Number.isFinite(v) || v <= 0) return '0'; const u = ['B','KB','MB','GB','TB']; let i = 0, n = Math.max(0, v); while (n >= 1024 && i < u.length - 1) { n /= 1024; i++ } return (i === 0 ? String(Math.round(n)) : n.toFixed(2)) + ' ' + u[i] }
const downTotalText = computed(() => fmtBytes(downTotal.value))
// 每日流量统计由主进程记账（每小时追加 traffic.log、凌晨汇总昨日），界面只显示今日/昨日/本小时
const trafficStats = ref(null)
const todayDownText = computed(() => fmtBytes(trafficStats.value?.todayDown))
const yesterdayDownText = computed(() => fmtBytes(trafficStats.value?.yesterdayDown))
const hourDownText = computed(() => fmtBytes(trafficStats.value?.hourDown))
const trafficLogPath = computed(() => trafficStats.value?.logFile || paths.value?.trafficLog || '~/Library/Application Support/VueClashMimoV2/logs/traffic.log')
// traffic.log 大小：打开时读一次，之后每小时整点更新一次（整点刚追加完上一小时流量）；不每秒刷新
const trafficLogSize = ref(null)
let trafficLogSizeHour = ''
const trafficLogSizeText = computed(() => trafficLogSize.value == null ? '0.00 MB' : (trafficLogSize.value / 1048576).toFixed(2) + ' MB')
const trafficLogTimeText = computed(() => { const d = new Date(nowTick.value); const prev = String(d.getHours()).padStart(2,'0') + ':00'; const next = String((d.getHours()+1)%24).padStart(2,'0') + ':00'; return '已记到 ' + prev + '，下次 ' + next + ' 追加' }) // traffic.log 每小时整点才追加上一小时，文件时间滞后是正常的，界面明说记到几点
function refreshTrafficLogSize(force) { const d = new Date(), hk = d.getFullYear() + '-' + (d.getMonth() + 1) + '-' + d.getDate() + ' ' + d.getHours(); if (!force && hk === trafficLogSizeHour) return; trafficLogSizeHour = hk
  apiInvoke('traffic-log-size').then(r => { trafficLogSize.value = Number(r?.size) || 0 }).catch(() => { if (Number.isFinite(trafficStats.value?.logSize)) trafficLogSize.value = trafficStats.value.logSize; else if (trafficLogSize.value == null) trafficLogSize.value = 0 }) }
async function openTrafficLog(){ let text=''
  try{ const r=await apiInvoke('read-traffic-log'); trafficLogSize.value=Number(r?.size)||0; text=String(r?.text||'') }
  catch(e){ text=''; console.warn('traffic.log 读取失败（可能还没生成）', e) }
  if(text.length>1000000) text='# 日志太长，只显示最后 1000000 个字符\n'+text.slice(-1000000)
  editorText.value=text; editor.value='traffic-log' }
const nowText = computed(() => { const d = new Date(nowTick.value); const p = x => String(x).padStart(2, '0'); return d.getFullYear() + '-' + p(d.getMonth() + 1) + '-' + p(d.getDate()) + ' ' + p(d.getHours()) + ':' + p(d.getMinutes()) + ':' + p(d.getSeconds()) })
const downNow = computed(() => downHistory.value[downHistory.value.length - 1] || 0)
const downMBs = computed(() => (downNow.value / 1048576).toFixed(2))
const downPeakMBs = computed(() => (Math.max(0, ...downHistory.value) / 1048576).toFixed(2))
const downHalfMBs = computed(() => (Math.max(0, ...downHistory.value) / 2097152).toFixed(2))
const downSpeedClass = computed(() => { const v = downNow.value / 1048576; return v >= 5 ? 'sp-fast' : v >= 1 ? 'sp-mid' : v > 0 ? 'sp-low' : 'sp-zero' })
const downLinePoints = computed(() => { const max = Math.max(1048576, ...downHistory.value); return downHistory.value.map((v,i) => (i/(downHistory.value.length-1)*600).toFixed(1) + ',' + (86 - v/max*80).toFixed(1)).join(' ') })
const downAreaPoints = computed(() => '0,90 ' + downLinePoints.value + ' 600,90')
const autoSelectNodes = computed(() => { const tested = allNodes.value.filter(n => delays.value[n] > 0); const pool = tested.length ? tested : allNodes.value; const fast = pool.filter(n => delays.value[n] && delays.value[n] <= 200); const fastSet = new Set(fast); const rest = pool.filter(n => !fastSet.has(n)); return [...fast, ...rest].slice(0, 10) })
async function pickAutoNode(n) { autoMenuOpen.value = false; if (n && n !== currentNode.value) await select('PROXY', n) }
const currentNode = computed(() => { let n = groups.value.find(x=>x.name==='PROXY')?.now || ''; for (let i=0;i<4;i++){ const g=groups.value.find(x=>x.name===n); if(!g?.now || g.now===n) break; n=g.now } return n })
const smartGroups = ['全球智能','香港智能','AI专用']
// 组链仅内部判定当前智能组，首页不显示
const currentGroupChain = computed(() => { const chain=[]; let n=groups.value.find(x=>x.name==='PROXY')?.now||''; for(let i=0;i<5&&n;i++){ chain.push(n); const g=groups.value.find(x=>x.name===n); if(!g?.now||g.now===n) break; n=g.now } return chain })
const currentNodeSelect = computed(() => smartGroups.find(sg=>currentGroupChain.value.includes(sg)) || currentNode.value)
const coreUptime = computed(() => { if (!coreRunning.value || !coreStartedAt.value) return '0:00:00'; const sec=Math.max(0,Math.floor((nowTick.value-coreStartedAt.value)/1000)); return Math.floor(sec/3600)+':'+String(Math.floor(sec%3600/60)).padStart(2,'0')+':'+String(sec%60).padStart(2,'0') })

// 国旗/地区只认节点名，不用出口 IP（出口 IP 归属地可能与节点名对不上，如新加坡节点出口查成洛杉矶）
const REGION_TABLE = [['新加坡|Singapore|\bSG\b','🇸🇬','新加坡'],['洛杉矶|Los Angeles|美国|United States|\bUS\b|硅谷|西雅图|纽约|达拉斯|芝加哥|圣何塞|凤凰城','🇺🇸','美国'],['日本|Japan|东京|大阪|\bJP\b','🇯🇵','日本'],['香港|Hong ?Kong|\bHK\b','🇭🇰','香港'],['台湾|Taiwan|台北|\bTW\b','🇹🇼','台湾'],['韩国|Korea|首尔|\bKR\b','🇰🇷','韩国'],['德国|Germany|法兰克福|\bDE\b','🇩🇪','德国'],['英国|United Kingdom|伦敦|\bGB\b|\bUK\b','🇬🇧','英国'],['法国|France|巴黎|\bFR\b','🇫🇷','法国'],['加拿大|Canada|多伦多|温哥华|\bCA\b','🇨🇦','加拿大'],['澳大利亚|Australia|悉尼|\bAU\b','🇦🇺','澳大利亚'],['印度|India|孟买|\bIN\b','🇮🇳','印度'],['荷兰|Netherlands|阿姆斯特丹|\bNL\b','🇳🇱','荷兰'],['马来西亚|Malaysia|吉隆坡|\bMY\b','🇲🇾','马来西亚'],['泰国|Thailand|曼谷|\bTH\b','🇹🇭','泰国'],['越南|Vietnam|\bVN\b','🇻🇳','越南'],['菲律宾|Philippines|马尼拉|\bPH\b','🇵🇭','菲律宾'],['印尼|Indonesia|雅加达|\bID\b','🇮🇩','印度尼西亚'],['土耳其|Turkey|\bTR\b','🇹🇷','土耳其'],['俄罗斯|Russia|莫斯科|\bRU\b','🇷🇺','俄罗斯']]
const EXTRA_REGIONS=[['澳门|Macau|Macao','🇲🇴','澳门'],['迪拜|阿联酋|Dubai|UAE','🇦🇪','阿联酋'],['以色列|Israel','🇮🇱','以色列'],['西班牙|Spain|马德里','🇪🇸','西班牙'],['意大利|Italy|米兰','🇮🇹','意大利'],['瑞士|Switzerland|苏黎世','🇨🇭','瑞士'],['瑞典|Sweden|斯德哥尔摩','🇸🇪','瑞典'],['波兰|Poland|华沙','🇵🇱','波兰'],['捷克|Czech|布拉格','🇨🇿','捷克'],['奥地利|Austria|维也纳','🇦🇹','奥地利'],['比利时|Belgium','🇧🇪','比利时'],['爱尔兰|Ireland|都柏林','🇮🇪','爱尔兰'],['芬兰|Finland','🇫🇮','芬兰'],['挪威|Norway','🇳🇴','挪威'],['丹麦|Denmark','🇩🇰','丹麦'],['葡萄牙|Portugal','🇵🇹','葡萄牙'],['希腊|Greece','🇬🇷','希腊'],['匈牙利|Hungary','🇭🇺','匈牙利'],['罗马尼亚|Romania','🇷🇴','罗马尼亚'],['乌克兰|Ukraine','🇺🇦','乌克兰'],['哈萨克斯坦|Kazakhstan','🇰🇿','哈萨克斯坦'],['柬埔寨|Cambodia','🇰🇭','柬埔寨'],['缅甸|Myanmar','🇲🇲','缅甸'],['尼泊尔|Nepal','🇳🇵','尼泊尔'],['巴基斯坦|Pakistan','🇵🇰','巴基斯坦'],['新西兰|New Zealand|奥克兰','🇳🇿','新西兰'],['巴西|Brazil|圣保罗','🇧🇷','巴西'],['墨西哥|Mexico','🇲🇽','墨西哥'],['阿根廷|Argentina','🇦🇷','阿根廷'],['智利|Chile','🇨🇱','智利'],['南非|South Africa','🇿🇦','南非'],['埃及|Egypt','🇪🇬','埃及'],['尼日利亚|Nigeria','🇳🇬','尼日利亚'],['肯尼亚|Kenya','🇰🇪','肯尼亚'],['冰岛|Iceland','🇮🇸','冰岛'],['卢森堡|Luxembourg','🇱🇺','卢森堡']]
const ALL_REGIONS=[...REGION_TABLE,...EXTRA_REGIONS]
// 节点名自带国旗就用自带的（订阅原名），没带按名字认国家补国旗，美国也补；认不出用🌐
const flagOf=n=>{const t=displayNode(n);const m=t.match(/^[\u{1F1E6}-\u{1F1FF}]{2}/u);if(m)return m[0];const hit=ALL_REGIONS.find(r=>new RegExp(r[0],'i').test(t));return hit?hit[1]:'🌐'}
const cleanNodeName=n=>displayNode(n).replace(/^[\u{1F1E6}-\u{1F1FF}]{2}\s*/u,'').replace(/^🌐\s*/,'').replace(/[\uFFFD\uFFFC]/g,'').trim()
const labelCache=new Map()
const nodeLabel=n=>{ let v=labelCache.get(n); if(v===undefined){ if(labelCache.size>2000) labelCache.clear(); v=flagOf(n)+' '+cleanNodeName(n); labelCache.set(n,v) } return v } // 国旗要扫 40+ 地区正则，节点列表每行每帧都算太浪费
const nodeRegionInfo = computed(() => { const n = displayNode(currentNode.value); const hit = ALL_REGIONS.find(r => new RegExp(r[0], 'i').test(n)); return { flag: flagOf(currentNode.value), region: hit ? hit[2] : '' } })
const flagText = computed(() => nodeRegionInfo.value.flag)
const nodeRegion = computed(() => nodeRegionInfo.value.region)
async function copyPort(){ await copyText('127.0.0.1:'+port.value) }

// ---- 首页：节点详情/协议/局域网 ----
const allowLan = ref(false), nodeDetail = ref(null)
// 八协议均由打包的 mihomo v1.19.35 内核真支持（2026-12-20 逐个用内核 -t 验过配置可加载）；
// type 是订阅 YAML 里要写的真值：Shadowsocks 必须写 ss（写 shadowsocks 内核报错），模板字段按各协议真字段写。
const protocols = [
  { label: 'VLESS', type: 'vless', template: 'name: 节点名\ntype: vless\nserver: 服务器地址\nport: 443\nuuid: 你的UUID\nnetwork: tcp\ntls: true\nservername: 域名\nudp: true' },
  { label: 'VMess', type: 'vmess', template: 'name: 节点名\ntype: vmess\nserver: 服务器地址\nport: 443\nuuid: 你的UUID\nalterId: 0\ncipher: auto\ntls: true\nservername: 域名\nnetwork: tcp\nudp: true' },
  { label: 'Trojan', type: 'trojan', template: 'name: 节点名\ntype: trojan\nserver: 服务器地址\nport: 443\npassword: 你的密码\nsni: 域名\nudp: true' },
  { label: 'Shadowsocks', type: 'ss', template: 'name: 节点名\ntype: ss\nserver: 服务器地址\nport: 8388\ncipher: aes-128-gcm\npassword: 你的密码\nudp: true' },
  { label: 'Hysteria2', type: 'hysteria2', template: 'name: 节点名\ntype: hysteria2\nserver: 服务器地址\nport: 443\npassword: 你的密码\nsni: 域名' },
  { label: 'TUIC', type: 'tuic', template: 'name: 节点名\ntype: tuic\nserver: 服务器地址\nport: 443\nuuid: 你的UUID\npassword: 你的密码\nsni: 域名\ncongestion-controller: bbr\nalpn: [h3]' },
  { label: 'WireGuard', type: 'wireguard', template: 'name: 节点名\ntype: wireguard\nserver: 服务器地址\nport: 51820\nprivate-key: 你的私钥\npublic-key: 服务器公钥\nip: 172.16.0.2\nudp: true' },
  { label: 'AnyTLS', type: 'anytls', template: 'name: 节点名\ntype: anytls\nserver: 服务器地址\nport: 443\npassword: 你的密码\nsni: 域名\nudp: true' },
  { label: 'HTTP', type: 'http', template: 'name: 节点名\ntype: http\nserver: 服务器地址\nport: 8080\nusername: 用户名（没有可删）\npassword: 密码（没有可删）\ntls: false' },
  { label: 'SOCKS5', type: 'socks5', template: 'name: 节点名\ntype: socks5\nserver: 服务器地址\nport: 1080\nusername: 用户名（没有可删）\npassword: 密码（没有可删）\nudp: true' },
]
// 订阅实际协议构成：聚合所有订阅的 types（主进程按订阅原文统计），不是界面写死的
const subProtocolCounts = computed(() => { const c={}; for(const s of subs.value) for(const [k,v] of Object.entries(s.types||{})) c[k==='shadowsocks'?'ss':k]=(c[k==='shadowsocks'?'ss':k]||0)+v; return c })
const subProtocolKinds = computed(() => protocols.filter(p=>subProtocolCounts.value[p.type]).length)
const currentProtocol = computed(() => { const t = String(nodeDetail.value?.type || nodeTypes.value[currentNode.value] || '').toLowerCase(); return t === 'shadowsocks' ? 'ss' : t })
const localIp = computed(() => (eth.value?.active && eth.value?.ip) || wifi.value?.ip || eth.value?.ip || '')
const lastDelayAt = ref('')
const apiInvoke = (ch, arg) => { if (!window.api?.invoke) return Promise.reject(new Error('接口未加载（Tauri 桥接没挂上），订阅还在本机没丢；请 Cmd+Q 完全退出 VueClashMimo V2 再重新打开')); return window.api.invoke(ch, arg) }
async function copyText(t){ if(!t) return false; try{ await apiInvoke('copy-text', String(t)); msg.value='已复制'; return true }catch{ try{ await navigator.clipboard.writeText(String(t)); return true }catch{ err.value='复制失败'; return false } } }
async function copyProtocol(pr){ if (!pr) return; if (await copyText(pr.template)) { copiedProto.value=pr.label; setTimeout(()=>{ if(copiedProto.value===pr.label) copiedProto.value='' }, 2500) } }
async function toggleLan(){ allowLan.value=!allowLan.value; try { await call('settings',{allowLan:allowLan.value}); msg.value=allowLan.value?'已允许局域网连接':'已关闭局域网连接' } catch { allowLan.value=!allowLan.value } }
async function pickDns(e){ if(e.target.value==='custom'){ page.value='settings'; refresh() } else { dnsOverride.value=''; await saveDns() } }
async function loadNodeDetail(){ const name = currentNode.value; if (!name) { nodeDetail.value = null; return } try{ const d = await apiInvoke('node-detail', name); if (currentNode.value === name) nodeDetail.value = d }catch{ /* 查失败保留上次详情，不闪空 */ } }
const pageTitle = computed(() => ({home:'首页',proxy:'节点',sub:'订阅',rules:'规则',logs:'日志',settings:'设置'})[page.value])
// 延迟浅色配色：≤200 绿三档(≤66浅绿/≤133青绿/≤200葱绿)、201–300 浅蓝三档(≤233/≤266/≤300)、>300 浅黄；>500 折叠不展示（见 isFolded）
const delayClass = d => !d?'timeout':d<=66?'g1':d<=133?'g2':d<=200?'g3':d<=233?'b1':d<=266?'b2':d<=300?'b3':'slow'
// 节点名清洗：订阅下载旧版按分片解码，emoji/汉字被切开会留下 �(U+FFFD) 黑菱形问号，显示前全清掉再补国旗
const displayNode = n => String(n || '').replace(/^\[[^\]]+\]\s*/, '').replace(/[\uFFFD\uFFFC\u0000-\u001F\u007F]/g, '').replace(/\s{2,}/g, ' ').trim() // 只显示节点名，不显示 [订阅名] 前缀
const dragIdx=ref(-1); async function dropSub(idx){if(dragIdx.value<0||dragIdx.value===idx)return;const a=[...subs.value];const [x]=a.splice(dragIdx.value,1);a.splice(idx,0,x);subs.value=a;dragIdx.value=-1;await call('reorder-subs',a.map(x=>x.id))}
const fmtExpire=v=>{if(!v)return '';const d=new Date(v);return isNaN(d)?String(v).slice(0,10):d.toISOString().slice(0,10)}
const paths = ref(null)
const fmtTypes = t => Object.entries(t || {}).sort((a,b)=>b[1]-a[1]).map(([k,v]) => (k==='ss'?'Shadowsocks':k) + ' ' + v).join(' · ')
const pct = s => s && s.total ? Math.min(100, Math.round(s.used / s.total * 100)) : 0
const fmtGB = n => (n ? String(parseFloat((n/1024**3).toFixed(2))) : '0') + 'GB'
async function loadSubUrls(){ const m={...subUrls.value}; await Promise.all(subs.value.map(async x=>{ try{ m[x.id]=await apiInvoke('get-sub-url',x.id)||'' }catch{ m[x.id]='' } })); subUrls.value=m }
// get-* 是读数据（config/订阅原文/链接），返回值绝不能当提示文字打到页面上
async function call(ch, arg) { try { const r = await apiInvoke(ch, arg); if (err.value) err.value=''; if (typeof r === 'string' && !ch.startsWith('get-') && ch !== 'toggle' && ch !== 'tun') msg.value = r; return r } catch(e) { const m = e.message.replace(/^Error invoking remote method '[^']+': (Error: )?/, ''); if (err.value !== m) err.value = m; throw e } } // 系统代理/TUN 开关不弹任何提示，开关状态本身就是反馈；真出错仍走 err 红字
async function loadIpInfo(manual) { if (!coreRunning.value && !running.value && !tun.value) { if (manual) { ipError.value='内核未运行，查不了代理 IP'; err.value=ipError.value } return } if (!subs.value.length) { ipInfo.value=null; ipError.value='没有订阅，先导入订阅'; return }
  // 只在切换节点时更新：同节点已查过/正在查就不重复查（挂载时 doRefresh 与 onMounted、切换时 refresh 与 seamlessSwitch 会各调一次，原来每次都真查两遍）；手动点刷新才强制重查
  if (!manual && (ipLoading.value || (ipInfo.value && lastIpQueriedNode === currentNode.value))) return
  const node = currentNode.value; lastIpQueriedNode = node; const seq=++ipSeq; ipLoading.value=true
  try { const r=await apiInvoke('proxy-info'); if(seq!==ipSeq) return; if(r && r.ok===false) throw new Error(r.err||'查询失败'); ipInfo.value=r; ipError.value=''; ipRetryAt=0; ipInfoAt.value=new Date().toLocaleTimeString(); ipCache = { node, info: r }; try { localStorage.setItem('vueclashmimo-v2-ip-cache', JSON.stringify(ipCache)) } catch {} }
  catch(e){ if(seq===ipSeq) { ipError.value='查询失败：'+String(e?.message||e).replace(/^Error invoking remote method '[^']+': (Error: )?/,'')+'（当前节点可能连不通，15 秒后自动重试，也可点刷新）'; ipRetryAt=Date.now()+15000 } /* 失败原因显示在 IP 卡里，不弹框；保留上次结果，15 秒后自动重试，不再一直空白 */ }
  finally{ if(seq===ipSeq) ipLoading.value=false } }
async function loadRules() { try { rulesInfo.value = await apiInvoke('rules-info') } catch (e) { console.warn('规则读取失败', e); if (page.value === 'rules') err.value = '规则读取失败：' + String(e.message || e).replace(/^Error invoking remote method '[^']+': (Error: )?/, '') } }
async function addRule() { try { await call('add-rule', newRule.value); newRule.value=''; await loadRules() } catch {} }
async function delRule(r) { try { await call('delete-rule', r); await loadRules() } catch {} }
async function restoreRules() { try { await call('restore-rules'); await loadRules() } catch {} }
async function clearLogs(){ try { await call('clear-logs'); logList.value=[]; logCounts.value={}; logClearedAt.value=0 } catch {} }
async function loadLogs() { try { const r = await apiInvoke('logs'); logList.value = r.logs; logCounts.value = r.counts; logLevel.value = r.logLevel } catch (e) { console.warn('日志读取失败', e); if (page.value === 'logs') err.value = '日志读取失败：' + String(e.message || e).replace(/^Error invoking remote method '[^']+': (Error: )?/, '') } }
async function saveLogLevel() { try { await call('settings', { logLevel: logLevel.value }) } catch { await refresh().catch(()=>{}) } }
let networkInFlight = false
async function loadNetwork(force) { if (networkInFlight && !force) return; networkInFlight = true; try { const n = await apiInvoke('network-info', !!force); wifi.value = n.wifi; ethernet.value = n.ethernet || [] } catch(e) { wifi.value = { ok:false, err:e.message } } finally { networkInFlight = false } }
// refresh 合并：3 秒定时器与手动操作撞车时不并发跑两遍；进行中再调只排队补跑一次，保证操作后状态不丢
let refreshPromise = null, refreshQueued = false
function refresh() { if (refreshPromise) { refreshQueued = true; return refreshPromise } refreshPromise = (async () => { do { refreshQueued = false; await doRefresh() } while (refreshQueued) })().finally(() => { refreshPromise = null }); return refreshPromise }
let lastSubsSig = '', lastProxiesSig = '', lastRulesAt = 0, lastDetailNode = ''
// 开代理自动测速：系统代理/TUN 从关到开（含打开软件时已开着）就自动测全部节点，测完才隐藏 Timeout/慢；
// 关代理立刻全部显示。开关切换时清空本轮已测集合，历史记录不许直接隐藏。
let lastProxyOn = null, autoTestPending = false
function flushAutoTest() {
  if (!autoTestPending || busy.value || testing.value.size) return
  if (!(running.value || tun.value) || !proxyGroups.value.length) { autoTestPending = false; return }
  autoTestPending = false
  testDelay('全部')
}
async function doRefresh() {
  const s = await call('state'); running.value = s.running; proxyOther.value = s.systemProxyOwner === 'other' ? (s.systemProxyOther || '') : ''; activeService.value = s.activeServiceNow || ''; proxyOwner.value = s.systemProxyOwner || 'unknown'; proxyState.value = s.runState?.proxyState || (s.running ? 'active' : 'off'); proxyError.value = s.runState?.proxyError || ''; externalReleased.value = !!s.runState?.externalReleased; manualRequired.value = !!s.runState?.manualRequired; coreRunning.value = !!s.coreRunning; coreStartedAt.value = s.coreStartedAt || 0; nowTick.value = Date.now(); mode.value = s.mode; sub.value = s.subscription; const subsSig = JSON.stringify(s.subscriptions || []); if (subsSig !== lastSubsSig) { lastSubsSig = subsSig; subs.value = s.subscriptions || []; loadSubUrls() } currentSubId.value = s.currentSubId; port.value = s.port; autostart.value = s.autostart; tun.value = !!s.tun; forcedApps.value = s.forcedProxyApps || []; dnsOverride.value=s.dnsOverride||''; ipv6.value=!!s.ipv6; allowLan.value=!!s.allowLan; paths.value=s.paths||null; if (s.traffic) trafficStats.value = s.traffic
  const proxyOn = !!(running.value || tun.value)
  if (lastProxyOn !== proxyOn) { const first = lastProxyOn === null; lastProxyOn = proxyOn; testedNodes.value = new Set(); if (proxyOn) autoTestPending = true; else autoTestPending = false; if (first && !proxyOn) autoTestPending = false }
  if (!version.value || version.value.includes('启动中')) version.value = (await call('version')).version || ''; logLevel.value = s.logLevel || 'warning' // 内核版本定下来后不再每 3 秒问一遍
  // 规则全量列表不每 3 秒拉：首页只要统计数，15 秒刷一次够；规则页同理（加/删规则后会主动 loadRules）
  if ((page.value==='rules' || page.value==='home') && Date.now() - lastRulesAt > 15000) { lastRulesAt = Date.now(); loadRules() }
  if (page.value==='logs' && !logPaused.value) loadLogs()
  // 内核启动自动运行；没起来时主进程按订阅原文返回分组/节点，打开即显示，不等系统代理
  const p = await call('proxies')
  // 回包没有 proxies（后端解析失败等）且订阅明明有节点时，绝不清空已有分组让节点页变空；
  // 保留上一份分组，等下次刷新拿到真数据（后端同时已记 error.log 并回静态兜底）。
  if (!p.proxies || !Object.keys(p.proxies).length) {
    if (subs.value.length && groups.value.length) { flushAutoTest(); return }
  }
  // 分组/订阅没变就不换新数组，避免每 3 秒全量重渲染（最快五/下拉排序等 computed 跟着重算）
  const proxiesSig = JSON.stringify(Object.values(p.proxies || {}).map(x => [x.name, x.now || '', (x.all || []).join(',')]))
  if (proxiesSig !== lastProxiesSig) { lastProxiesSig = proxiesSig; groups.value = Object.values(p.proxies || {}).filter(x => x.all && x.all.length); nodeTypes.value = Object.fromEntries(Object.values(p.proxies||{}).map(x=>[x.name,x.type||''])) }
  let delaysChanged = false; const nextDelays = { ...delays.value }
  for (const x of Object.values(p.proxies||{})) { const h=x.history||[]; const d = h.length ? h[h.length-1].delay : 0; if (h.length && nextDelays[x.name] !== d) { nextDelays[x.name] = d; delaysChanged = true } } // history 只作延迟显示参考；隐藏必须代理/TUN 开+本轮测过，历史 Timeout 不直接隐藏
  if (delaysChanged) delays.value = nextDelays
  if (currentNode.value && currentNode.value !== lastNodeForIp) { lastNodeForIp = currentNode.value
    if (!ipInfo.value && ipCache?.node === currentNode.value && ipCache.info?.ip) { ipInfo.value = ipCache.info; lastIpQueriedNode = currentNode.value } // 热更新重挂载同节点恢复缓存，不查
    else loadIpInfo() } // 节点真变了才查，保留旧 IP 显示直到新结果回来，不闪空白/断开；无定时查询
  const hist = p.proxies?.[currentNode.value]?.history || []
  delayMs.value = delays.value[currentNode.value] || hist[hist.length - 1]?.delay || 0
  if (currentNode.value !== lastDetailNode) { lastDetailNode = currentNode.value; loadNodeDetail() } // 节点没变不每 3 秒查详情（主进程要翻订阅原文）
  if (!ipInfo.value?.ip && coreRunning.value && subs.value.length && !ipLoading.value && Date.now() >= ipRetryAt) loadIpInfo()
  maybeAutoSwitch() // 延迟数据更新后才判定：美国 ≤300 不动、>300/连不通才换、香港兜底
  flushAutoTest() // 刚开代理/TUN：自动测全部节点（busy 时等开关操作结束再测，见 toggle/toggleTun）
}
async function toggle() { if (busy.value) return; if (!running.value && !subs.value.length) { msg.value=''; err.value='没有订阅，不能打开系统代理：先到「订阅」页导入订阅链接（错误已记入日志）'; page.value='sub'; return } busy.value = true; msg.value = ''; toggleError.value=''; const closing = running.value; try { await call('toggle', !closing); await refresh() } catch(e) { msg.value=''; const m=String(e?.message||e); toggleError.value=(closing?'关闭':'打开')+'失败：'+m+(closing?'（详情记入 error.log）':'（系统代理未指向本软件、网络不受影响；详情记入 error.log）') } finally { busy.value = false; flushAutoTest() } }
// TUN 直接开关不弹确认框（2026-12-22 用户要求）；首次装特权助手仍需系统管理员密码框，那是系统框不是应用弹框
async function toggleTun() { if (busy.value) return; busy.value = true; msg.value = ''; toggleError.value=''; try { await call('tun', !tun.value); await refresh() } catch(e) { toggleError.value='TUN 操作失败：'+String(e?.message||e)+'（详情记入 error.log）'; await refresh().catch(()=>{}) } busy.value = false; flushAutoTest() }
// 无感切换：先预热新节点（delay 拨号建连+DNS），再只改选择器指向；不关现有连接、不重启内核、不动系统代理。
// 切换中不设 busy、不清旧 IP，状态显示「切换中…」而非断开；旧连接走旧节点自然结束，新请求走新节点。
async function seamlessSwitch(target, doSwitch) {
  if (switching.value) return
  switching.value = true; msg.value = ''
  try {
    if (target && !smartGroups.includes(target) && !groups.value.some(x => x.name === target)) {
      const warm = apiInvoke('delay', target).then(d => { if (d && d[target]) delays.value = mergeDelayResults(delays.value, d) }).catch(() => {})
      await Promise.race([warm, new Promise(r => setTimeout(r, 1800))]) // 预热最多等1.8s，超时照常切不卡住
    }
    await doSwitch()
    await refresh(); loadIpInfo()
  } catch {} finally { switching.value = false }
}
// 粘性自动选择（只管「全球智能」）：当前美国节点 ≤300ms 不动（≤200 更不用切），不因别的节点快几十 ms 就换 IP；
 // 美国 >300ms 或连不通才换：优先 ≤300ms 的最快美国，美国全不可用才换香港；已在香港时美国 ≤200ms 才切回（200/300 迟滞防来回跳）。
 // 全球智能在主进程是 select 组（旧主进程还是 url-test 时 type 不是 Selector，直接跳过不乱切）；手动选的节点不在此列，永不自动动。
let lastAutoSwitchAt = 0
function autoSwitchTarget(cur, pool, dl) {
  const best = pred => pool.filter(n => n !== cur && pred(n) && dl[n] > 0).sort((a, b) => dl[a] - dl[b])[0] || ''
  const bestUS = best(isUSNode), bestHK = best(isHKNode)
  const d = dl[cur] || 0, tested = cur in dl
  if (isUSNode(cur)) {
    if (!tested || (d > 0 && d <= 300)) return ''
    return (bestUS && dl[bestUS] <= 300) ? bestUS : (bestHK && (!d || dl[bestHK] < d) ? bestHK : '')
  }
  if (isHKNode(cur)) {
    if (bestUS && dl[bestUS] <= 200) return bestUS
    if (tested && (!d || d > 300) && bestUS && dl[bestUS] <= 300) return bestUS
  }
  return ''
}
function maybeAutoSwitch() {
  if (!coreRunning.value || switching.value || busy.value || testing.value.size) return
  if (!currentGroupChain.value.includes('全球智能') || nodeTypes.value['全球智能'] !== 'Selector') return
  if (Date.now() - lastAutoSwitchAt < 60000) return
  const cur = currentNode.value; if (!cur || smartGroups.includes(cur)) return
  const pool = groups.value.find(x => x.name === '全球智能')?.all || []
  const target = autoSwitchTarget(cur, pool, delays.value)
  if (!target) return
  lastAutoSwitchAt = Date.now()
  seamlessSwitch(target, async () => { await apiInvoke('select-proxy', { group: '全球智能', name: target }) })
}
async function setMode(m) { const prev = mode.value; mode.value = m; try { await call('mode', m) } catch { mode.value = prev } }
async function importSub() { if (!subUrl.value) return; busy.value = true; try { const r = await call('import-sub', {url: subUrl.value, name: subName.value}); msg.value = r.msg; subUrl.value=''; subName.value=''; await refresh() } catch {} busy.value = false }
async function pasteSub() { try { subUrl.value = String(await apiInvoke('read-clipboard')||'').trim() } catch (e) { err.value = '粘贴失败：剪贴板读不到，用 Cmd+V 手动粘贴订阅链接' } }
async function refreshAllSubs() { busy.value = true; let fail = 0; for (const s of subs.value) { try { await call('refresh-sub', s.id) } catch { fail++ } } await refresh().catch(()=>{}); if (fail) err.value = `全部更新：${subs.value.length - fail} 个成功，${fail} 个失败（原因看日志）`; busy.value = false }
async function subAction(ch, id) { if (ch === 'switch-sub') msg.value = ''; busy.value = true; try { await call(ch, id); await refresh() } catch {} busy.value = false }
const isActiveNode = (g, n) => g.now === n || currentNode.value === n
async function select(g, n) {
  await seamlessSwitch(n, async () => { if (groups.value.some(x => x.name === n)) await call('select-proxy', {group:g, name:n}); else await call('select-node', n) })
}
async function testDelay(g) {
  if (testing.value.size) return
  // 先把要测的节点全部切到 test…（含平时隐藏的 Timeout/慢节点，手动测试时才临时显示一起测，通了回来、仍连不通继续隐藏）
  const names = g === '全部' ? [...new Set(proxyGroups.value.flatMap(x => x.all || []))] : [...(groups.value.find(x => x.name === g)?.all || [])]
  testing.value = new Set(names); msg.value = ''
  const t0 = Date.now()
  try {
    const d = await call('delay', g)
    const wait = 1000 - (Date.now() - t0); if (wait > 0) await new Promise(r => setTimeout(r, wait)) // test 至少显示 1 秒再更新
    // 内核未起/端口冲突时后端直接报错或不返回该节点：不写 delays、不记 Timeout、不隐藏，真实错误已进 error.log
    delays.value = mergeDelayResults(delays.value, d); recordDelayResults(d)
    if (typeof d?.[currentNode.value] === 'number') { delayMs.value = d[currentNode.value]; lastDelayAt.value = new Date().toLocaleTimeString() }
  } catch(e) { err.value='测速没测成：'+String(e?.message||e)+'。这次不记 Timeout，节点不会被隐藏（详情记入 error.log）' } finally { testing.value = new Set() }
}
async function testCurrentNode() { if (!currentNode.value || busy.value || testing.value.size) return; busy.value = true; testing.value = new Set([currentNode.value]); const t0 = Date.now(); try { const d = await call('delay', currentNode.value); const wait = 1000 - (Date.now() - t0); if (wait > 0) await new Promise(r => setTimeout(r, wait)); delays.value = mergeDelayResults(delays.value, d); recordDelayResults(d); if (typeof d?.[currentNode.value] === 'number') { delayMs.value = d[currentNode.value]; lastDelayAt.value = new Date().toLocaleTimeString() } } catch {} testing.value = new Set(); busy.value = false }
async function saveSettings() { try { await call('settings', {port: port.value, autostart: autostart.value}) } catch { await refresh().catch(()=>{}) } } // 校验失败等业务错误：只记 error.log，不再变成未捕获拒绝弹「界面出错」全局框（点测 2026-12-23 复现）
// 定时器/监听句柄全保存，卸载时清理：热更新重挂载不叠加（traffic 监听 preload 没暴露 off，用 disposed 守卫挡住旧回调）
let disposed = false, networkTimer = null, refreshTimer = null, clockTimer = null, refreshFailStreak = 0, refreshRetryAt = 0
const onDocClick = e => { if (!e.target.closest?.('.p-auto-wrap')) autoMenuOpen.value = false }
// 点 X 关闭动画（热更新版）：旧主进程没拦截 close、窗口直接销毁像闪退，界面层用 beforeunload 先拦住，
// 240ms 缩小+下沉+淡出收下去再真关。热更新重载不能误拦：轮询 index.html 内容，变了说明主进程马上要
// loadFile 热刷新，放行；Cmd+Q 退出也放行不拦。打包新版主进程后 close 被主进程拦截 hide，本逻辑不触发。
let closeTimer = null
const onCloseRequested = () => { if (closingWindow.value) return; closingWindow.value = true; closeTimer = setTimeout(() => { apiInvoke('hide-window').catch(()=>{}); setTimeout(() => { closingWindow.value = false }, 60) }, 240) }
onMounted(() => { window.api?.on?.('traffic', t => { if (disposed) return; const hist = downHistory.value; hist.push(Math.max(0, t?.down || 0)); hist.shift(); if (Number.isFinite(t?.downTotal)) downTotal.value = Math.max(0, t.downTotal); if (Number.isFinite(t?.todayDown)) trafficStats.value = t }); clockTimer = setInterval(() => { nowTick.value = Date.now(); refreshTrafficLogSize(false) }, 1000); document.addEventListener('click', onDocClick); window.api?.on?.('close-requested', onCloseRequested); window.api?.on?.('callback-alert', t => { if (!disposed) toggleError.value=String(t || '桌面 App 登录回调可能失败') }); refresh().then(() => { refreshTrafficLogSize(true); loadIpInfo() }).catch(() => {}); networkTimer = setInterval(() => { if (!document.hidden) loadNetwork(false) }, 5000); refreshTimer = setInterval(() => { nowTick.value = Date.now(); if (!busy.value && !document.hidden && Date.now() >= refreshRetryAt) refresh().then(() => { refreshFailStreak = 0 }).catch(() => { refreshFailStreak++; refreshRetryAt = Date.now() + Math.min(15000, 3000 * 2 ** refreshFailStreak) }) }, 3000) })
onUnmounted(() => { disposed = true; clearInterval(networkTimer); clearInterval(refreshTimer); clearInterval(clockTimer); clearTimeout(closeTimer); document.removeEventListener('click', onDocClick) })
</script>
<style>
/* 照 Clash Verge 源码布局与主题（_theme.tsx / layout.scss / page.scss / enhanced-card），logo 用自己的，不抄 Clash 图标 */
*{box-sizing:border-box}
body{margin:0;font-family:-apple-system,BlinkMacSystemFont,"PingFang SC","Microsoft YaHei UI","Microsoft YaHei",Roboto,"Helvetica Neue",Arial,sans-serif;background:#F5F5F5;color:#000}
.layout{display:flex;height:100vh;overflow:hidden}
/* 侧栏：宽200px，右边框，logo区58px，菜单居中粗体，底部流量 */
aside{width:200px;flex:0 0 200px;background:#F5F5F5;border-right:1px solid #0000001f;padding:0 0 8px;display:flex;flex-direction:column;user-select:none}
.logo{flex:0 0 58px;display:flex;align-items:center;gap:8px;padding:0 20px;font-weight:700;font-size:17px}
.logo-mark{width:36px;height:36px;flex:none;border-radius:10px;background:linear-gradient(135deg,#0e7490,#3730a3);color:#fff;display:flex;align-items:center;justify-content:center;font-size:18px}
aside nav{flex:1;overflow-y:auto;padding-top:4px}
aside nav button{position:relative;display:flex;align-items:center;gap:4px;width:calc(100% - 20px);margin:4px 10px;padding:8px;border:0;border-radius:16px;background:transparent;font-size:14px;cursor:pointer;color:#000}
aside nav button:hover{background:#007aff14}
aside nav button.active{background:#007aff26}
.menu-icon{width:24px;flex:none;text-align:center;font-size:16px;margin-left:6px}
.menu-text{font-weight:700;text-align:left}
/* 右侧：页头58px + 内容滚动区（上下10px，左右各留10px） */
main{flex:1;min-width:0;display:flex;flex-direction:column}
.page-head{flex:0 0 58px;display:flex;align-items:center;justify-content:space-between;padding:0 20px;border-bottom:1px solid #0000001f}
.page-head h1{font-size:18px;margin:0}
.head-actions{display:flex;align-items:center;gap:8px}
.ver{color:#3C3C4399;font-size:13px}
.page-body{flex:1;overflow:auto;padding:10px}
.grid{display:grid;grid-template-columns:1fr 1fr;gap:12px;align-items:start}
@media (max-width:900px){.grid{grid-template-columns:1fr}}
/* 卡片照 EnhancedCard：白底圆角16，卡头图标盒38px+标题18px+底边框，卡身内边距16 */
.card{background:#fff;border-radius:16px;height:100%;display:flex;flex-direction:column}
.card-head{display:flex;align-items:center;gap:12px;padding:8px 16px;border-bottom:1px solid #0000001f}
.card-head h2{font-size:18px;font-weight:500;margin:0;flex:1;white-space:nowrap;overflow:hidden;text-overflow:ellipsis}
.icon-box{width:38px;height:38px;flex:none;border-radius:12px;display:flex;align-items:center;justify-content:center;font-size:18px}
.icon-box.blue{background:#007aff1f;color:#007AFF}
.icon-box.green{background:#06943d1f;color:#06943D}.icon-box.orange{background:#ff95001f;color:#FF9500}.icon-box svg{width:24px;height:24px;fill:currentColor}.span2{grid-column:span 2}@media(max-width:900px){.span2{grid-column:span 1}}.kv.divider{border-bottom:1px solid #0000001f;padding-bottom:8px}.network-mode-row{flex-direction:row;align-items:center;flex-wrap:wrap;gap:16px 28px}.switch-inline,.mode-inline{display:flex;align-items:center;gap:12px;font-size:14px}.mode-inline{flex:1;min-width:320px}.mode-inline .mode-row{flex:1;padding:0}.forced{flex-basis:100%}.ip-grid{display:grid;grid-template-columns:1fr 1fr;gap:8px 32px}.ip-grid small{grid-column:span 2}@media(max-width:900px){.ip-grid{grid-template-columns:1fr}.ip-grid small{grid-column:span 1}}
.icon-btn{border:0;background:transparent;font-size:28px;line-height:1;padding:8px 12px;min-width:48px;min-height:44px;cursor:pointer;border-radius:10px}
.icon-btn:hover{background:#007aff14}
.card-body{padding:16px;display:flex;flex-direction:column;gap:8px;flex:1}
.card-body small{color:#3C3C4399;line-height:1.6}
.kv{display:flex;justify-content:space-between;gap:12px;font-size:14px}
.kv span{color:#3C3C4399;flex:none}.kv b{font-weight:500;text-align:right}
.progress{height:8px;border-radius:4px;background:#007aff1f;overflow:hidden}
.progress i{display:block;height:100%;background:#007AFF;border-radius:4px}
.proxy-now{display:flex;align-items:center;gap:8px}
.proxy-now-name{font-size:16px;font-weight:600;white-space:nowrap;overflow:hidden;text-overflow:ellipsis}
/* 开关行与模式按钮照 proxy-tun-card / clash-mode-card */
.switch-row,.setting-row{display:flex;align-items:center;justify-content:space-between;gap:12px;font-size:14px;padding:5px 0}
.switch{width:46px;height:28px;flex:none;border:0;border-radius:999px;background:#d1d1d6;cursor:pointer;padding:2px;transition:background .2s}
.switch i{display:block;width:24px;height:24px;border-radius:50%;background:#fff;box-shadow:0 1px 3px #0003;transition:transform .2s}
.switch.on{background:#007AFF}.switch.on i{transform:translateX(18px)}
.switch.pending{opacity:.75}
.big-select{flex:1;font-size:15px}
.mode-row{display:flex;gap:8px;justify-content:center;padding:8px 0}
.mode-btn{flex:1;padding:10px 16px;border:0;border-radius:12px;background:#F5F5F5;font-size:14px;cursor:pointer}
.mode-btn.active{background:#007AFF;color:#fff;font-weight:600;box-shadow:0 2px 6px #007aff55}
.mode-desc{width:95%;margin:8px auto 0;text-align:center;color:#3C3C4399;font-size:12px;padding:7px;border:1px solid #007AFF;border-radius:8px;background:#F5F5F5}
/* 通用按钮：描边/实心照 MUI Button，按钮组照代理页头 */
button{padding:6px 16px;border:1px solid #007aff80;border-radius:8px;background:transparent;color:#007AFF;cursor:pointer;font-size:14px}
button:hover{background:#007aff0d}
button.contained{background:#007AFF;color:#fff;border-color:#007AFF;font-weight:600}
button:disabled{opacity:.45;cursor:default}
.btn-group{display:flex}
.btn-group button{border-radius:0;margin-left:-1px}
.btn-group button:first-child{border-radius:8px 0 0 8px;margin-left:0}
.btn-group button:last-child{border-radius:0 8px 8px 0}
.btn-group.small button{padding:4px 12px;font-size:13px}
input{flex:1;min-width:0;padding:8px 12px;border:1px solid #0000003b;border-radius:8px;font-size:14px;background:#fff;outline:none}
input:focus{border-color:#007AFF}
select{max-width:72%;padding:10px 12px;min-height:44px;border:1px solid #0000003b;border-radius:8px;background:#fff;font-size:13px}
/* 代理页：分组头 + 节点小卡（高56圆角12，选中左侧3px主色条+主色15%底） */
.group{background:#fff;border-radius:16px;margin-bottom:12px;padding:8px 16px 16px}
.group-head{display:flex;align-items:center;gap:12px;padding:8px 0;cursor:pointer}
.group-head b{font-size:15px}
.hidden-hint{color:#92400E;white-space:nowrap}
.hidden-reason{margin:4px 10px 8px;padding:8px 12px;border-radius:10px;background:#FEF3C7;color:#92400E;font-size:13px;line-height:1.5}
.group .hidden-reason{margin:0 0 8px}
.group-now{flex:1;color:#3C3C4399;font-size:13px;white-space:normal;word-break:break-all;line-height:1.35}
.nodes{display:grid;grid-template-columns:repeat(auto-fill,minmax(220px,1fr));gap:8px}
.node{height:56px;border:0;border-radius:12px;background:#F5F5F5;padding:0 8px 0 12px;display:flex;align-items:center;justify-content:space-between;gap:8px;text-align:left;color:#000}
.node:hover{background:#007aff0d}
.node.active{background:#007aff26;border-left:3px solid #007AFF;padding-left:9px}
.node-main{display:flex;flex-direction:column;overflow:hidden}.node-name{font-size:14px;white-space:normal;overflow:visible;word-break:break-all;line-height:1.35}.node-type{font-size:11px;color:#3C3C4399;margin-top:4px;text-transform:uppercase}
.delay{font-size:12px;font-weight:600;flex:none;padding:2px 8px;border-radius:999px}
.delay.g1{color:#3F6212;background:#ECFCCB}.delay.g2{color:#0F766E;background:#CCFBF1}.delay.g3{color:#15803D;background:#BBF7D0}.delay.b1{color:#0369A1;background:#E0F2FE}.delay.b2{color:#075985;background:#BAE6FD}.delay.b3{color:#1D4ED8;background:#BFDBFE}.delay.slow{color:#92400E;background:#FEF3C7}.delay.timeout{color:#991B1B;background:#FEE2E2}.delay.untested{color:#0369A1;background:#E0F2FE}.delay-num.g1{color:#84CC16}.delay-num.g2{color:#14B8A6}.delay-num.g3{color:#22C55E}.delay-num.b1{color:#38BDF8}.delay-num.b2{color:#0EA5E9}.delay-num.b3{color:#3B82F6}.delay-num.slow{color:#F59E0B}.delay-num.timeout{color:#EF4444}.clash-logo{display:inline-flex;width:36px;height:36px}.clash-logo svg{width:36px;height:36px}
/* 订阅页 1:1 Clash profiles：导入行 pt8 mb4 mx10 高36 gap8，按钮圆角6；卡网格 gap8 px4；卡 padding8/16 圆角8 白底，选中左侧3px主色条 */
.head-icon{border:0;background:transparent;font-size:20px;padding:6px;cursor:pointer;border-radius:50%;color:#000}
.head-icon:hover{background:#007aff14}
.import-row{display:flex;gap:8px;align-items:center;margin:0 10px 4px;padding-top:8px;height:44px}
.import-row.name-row{padding-top:0;height:36px}
.url-box{flex:1;position:relative;display:flex}
.url-box input{flex:1;height:36px;padding-right:36px}
.url-icon{position:absolute;right:4px;top:50%;transform:translateY(-50%);border:0;background:transparent;padding:4px;font-size:15px;color:#3C3C4399;cursor:pointer}
.import-btn{height:36px;border-radius:6px;padding:0 16px;flex:none}
.sub-grid{display:grid;grid-template-columns:repeat(auto-fill,minmax(clamp(260px,calc((100% - 24px)/4),480px),1fr));gap:8px;padding:8px 4px 12px;margin:0 6px}
.sub-card{position:relative;background:#fff;border-radius:8px;padding:8px 16px;cursor:pointer;color:#3C3C4399;box-sizing:border-box}
.sub-card.selected{border-left:3px solid #007AFF;margin-left:-3px;width:calc(100% + 3px);padding-left:13px}
.sub-head{position:relative;display:flex;align-items:center}
.sub-head .drag{margin-left:-6px;cursor:move;color:#000;font-size:15px}
.sub-head h2{font-size:18px;font-weight:600;line-height:26px;margin:0;width:calc(100% - 36px);white-space:nowrap;overflow:hidden;text-overflow:ellipsis;color:#000}
.sub-card.selected .sub-head h2{color:#007AFF}
.sub-refresh{position:absolute;top:-1px;right:-5px;border:0;background:transparent;padding:3px;font-size:17px;color:#000;cursor:pointer}
.sub-line{height:26px;display:flex;align-items:center;justify-content:space-between;font-size:14px}
.sub-updated{text-align:right}
.sub-progress{height:4px;border-radius:2px;margin:2px 0 4px}
.sub-del{position:absolute;right:8px;bottom:14px;border:0;background:transparent;color:#FF3B30;font-size:12px;padding:2px 4px;cursor:pointer;opacity:0}
.sub-card:hover .sub-del{opacity:1}
/* 设置页：分组盒 + 标题16粗体 + 行式设置项 */
.setting-box{padding:8px 16px 12px;margin-bottom:12px;height:auto}
.setting-box h3{font-size:16px;font-weight:700;margin:8px 0 4px}
.setting-row{padding:5px 8px;border-radius:8px}
.setting-row:hover{background:#0000000a}
.setting-row.clickable{cursor:pointer}
.setting-row b{font-weight:500}
.chev{color:#3C3C4399;font-size:18px}
.port-edit{display:flex;gap:6px;align-items:center}
.port-edit input{width:100px;flex:none;padding:5px 8px}
.ip-info{border-top:1px solid #0000001f;padding-top:8px;display:flex;flex-direction:column;gap:8px}.mini{padding:2px 10px;font-size:12px}
.tbl{width:100%;border-collapse:collapse;font-size:14px;margin:12px 0}.tbl th,.tbl td{border:1px solid #0000001f;padding:8px;text-align:left}.tbl .ok{color:#06943D}.tbl .bad{color:#FF3B30}
.log-box{max-height:55vh;overflow:auto;font-family:ui-monospace,Menlo,monospace;font-size:12px;line-height:1.7}
.log-line{white-space:pre-wrap;word-break:break-all}.log-lv{display:inline-block;width:64px;font-weight:700;text-transform:uppercase}
.toggle-error{margin:6px 10px;padding:10px 12px;border-radius:10px;background:#FEE2E2;color:#991B1B;font-size:13.5px;line-height:1.55}
.log-line.error{color:#FF3B30}.log-line.warning{color:#FF9500}.log-line.debug{color:#3C3C4399}
.msg{color:#06943D}.err{color:#FF3B30}.hint{color:#3C3C4399}
.ok-text{color:#06943D}.bad-text{color:#FF3B30}
.search-row{display:flex;align-items:center;gap:8px;margin:8px 10px 4px;min-height:39px;flex-wrap:wrap}
.search-row input[type=text],.search-row>input{height:36px}
.chk{display:flex;align-items:center;gap:4px;font-size:13px;white-space:nowrap}
.chk input{flex:none;width:16px;height:16px}
.log-level-select{min-height:36px;height:36px;padding:4px 8px}
.chip{font-size:12px;font-weight:600;padding:2px 10px;border-radius:999px;background:#3c3c431a;color:#3C3C4399}
.chip.yes{background:#06943d1a;color:#06943D}.chip.no{background:#ff3b301a;color:#FF3B30}.chip.pending{background:#007aff1a;color:#007AFF}
.rule-list{background:#fff;border-radius:16px;margin:10px;padding:8px 16px;max-height:60vh;overflow:auto}
.rule-row{display:flex;align-items:center;gap:10px;min-height:40px;border-bottom:1px solid #0000000d;font-size:13px}
.rule-no{width:36px;flex:none;color:#3C3C4399;text-align:right}
.rule-type{width:130px;flex:none;font-weight:600;white-space:nowrap;overflow:hidden;text-overflow:ellipsis}
.rule-payload{flex:1;min-width:0;white-space:nowrap;overflow:hidden;text-overflow:ellipsis;font-family:ui-monospace,Menlo,monospace}
.rule-src{width:72px;flex:none;color:#3C3C4399}
button.mini.danger{color:#FF3B30;border-color:#ff3b3080}
.modal-mask{position:fixed;inset:0;background:#0006;display:flex;align-items:center;justify-content:center;z-index:9}.editor{background:#fff;width:min(860px,92vw);height:min(640px,88vh);border-radius:16px;display:flex;flex-direction:column;padding:16px;gap:12px}.editor.max{width:98vw;height:96vh}.editor-head,.editor-foot{display:flex;justify-content:space-between;gap:8px}.code-wrap{flex:1;display:flex;position:relative;background:#1e1e1e;border-radius:12px;overflow:hidden;font:13px/1.6 ui-monospace,monospace}.line-nos{margin:0;padding:12px 8px;color:#888;text-align:right;overflow:hidden}.code-hl{position:absolute;left:44px;top:0;margin:0;padding:12px;color:#d4d4d4;white-space:pre;pointer-events:none;min-width:calc(100% - 44px)}.hl-key{color:#9cdcfe}.hl-com{color:#6a9955}.hl-date{color:#dcdcaa}.hl-tag{color:#c586c0;font-weight:600}.hl-num{color:#b5cea8}.hl-kw{color:#4ec9b0}.code-wrap textarea{flex:1;background:transparent;color:transparent;caret-color:#fff;border:0;outline:0;resize:none;padding:12px;font:inherit;white-space:pre;overflow:auto;z-index:1}
.node-box{display:flex;justify-content:space-between;align-items:center;background:#007aff14;border-radius:12px;padding:14px 16px}.field{display:flex;flex-direction:column;gap:2px;font-size:12px;color:#3C3C4399}.field select{height:44px;font-size:15px}.ip-inline{display:flex;gap:10px;align-items:center;flex-wrap:wrap;font-size:13px;border-top:1px solid #0000001f;padding-top:8px}.network-mode-cols{display:grid;grid-template-columns:1fr 1fr;gap:24px}.net-col{display:flex;flex-direction:column;gap:14px}.sub-card{position:relative}.sub-del.corner{position:absolute;right:10px;bottom:8px;color:#d70015;border-color:#d7001555;padding:2px 8px;font-size:12px}.drag{font-size:20px;letter-spacing:-6px;cursor:grab;padding:4px}

/* 原型图 1:1 首页（桌面代理 ProxyDesk） */
body{background:#f4f6fb;color:#111827}
aside{width:232px;flex:0 0 232px;background:#fbfcfe;border-right:1px solid #e5e9f2;padding:24px 20px 16px}
.brand{display:flex;align-items:center;gap:12px;padding:2px 4px 26px}
.brand-icon{width:52px;height:52px;flex:none;border-radius:14px;background:linear-gradient(145deg,#1d7cf2,#0b4fd6);display:flex;align-items:center;justify-content:center;box-shadow:0 6px 16px #1d7cf255}
.brand-icon svg{width:34px;height:34px;fill:none;stroke:#fff;stroke-width:1.7}
.brand-text{display:flex;flex-direction:column;line-height:1.25;white-space:nowrap}.brand-text b{font-size:20px}.brand-text small{color:#6b7280;font-size:14px}
.ver-badge{margin-left:auto;background:#e3edff;color:#2563eb;border-radius:7px;padding:3px 8px;font-size:13px;font-weight:600}
aside nav button{gap:14px;width:100%;margin:3px 0;padding:12px 16px;border-radius:12px;font-size:18px;color:#1f2937}
aside nav button.active{background:#e3edff;color:#2563eb;box-shadow:inset 3px 0 #2563eb}
.menu-icon{width:26px;margin:0;font-size:19px}.menu-text{font-weight:500}aside nav button.active .menu-text{font-weight:700}
.menu-badge{margin-left:auto;background:#e3edff;color:#2563eb;border-radius:999px;padding:2px 9px;font-size:13px;font-weight:600}
.side-status{margin-top:auto;display:flex;align-items:center;gap:12px;background:#eef3ff;border-radius:14px;padding:16px}
.dot{width:13px;height:13px;border-radius:50%;background:#9ca3af;flex:none}.dot.on{background:#22c55e;box-shadow:0 0 0 5px #22c55e22}
.side-status-text{display:flex;flex-direction:column}.side-status-text b{font-size:16px}.side-status-text small{color:#6b7280;margin-top:3px}
.bars{margin-left:auto;display:flex;align-items:flex-end;gap:3px}.bars i{width:5px;background:#2563eb;border-radius:2px}.bars i:nth-child(1){height:12px}.bars i:nth-child(2){height:20px}.bars i:nth-child(3){height:27px}
.side-speed{display:flex;justify-content:space-between;padding:14px 6px;color:#374151;font-size:14px;border-bottom:1px solid #e5e9f2}
.side-user{display:flex;align-items:center;gap:12px;padding:16px 4px 0}.help{font-size:20px;color:#374151}
.avatar{width:42px;height:42px;border-radius:50%;background:#2f7df6;display:flex;align-items:center;justify-content:center;flex:none}
.avatar svg{width:28px;height:28px;fill:none;stroke:#fff;stroke-width:1.8}
.side-user-text{display:flex;flex-direction:column}.side-user-text small{color:#6b7280}.side-user .chev{margin-left:auto;color:#6b7280;font-size:22px}
.page-head.home{flex-basis:104px;border-bottom:0;padding:22px 30px 6px;align-items:flex-start}
.home-title h1{font-size:32px}.home-title p{margin:6px 0 0;color:#6b7280;font-size:15px}
.head-search{display:flex;align-items:center;gap:8px;background:#eef1f7;border-radius:11px;padding:0 12px;height:46px;width:340px;color:#6b7280}
.head-search input{border:0;background:transparent;padding:0;font-size:15px}.head-search kbd{background:#e2e8f0;border-radius:5px;padding:2px 7px;font-size:12px;white-space:nowrap}
.head-round{position:relative;width:46px;height:46px;border:0;background:transparent;color:#111827;font-size:24px;border-radius:50%}
.bell-dot{position:absolute;top:8px;right:9px;width:8px;height:8px;border-radius:50%;background:#ef4444}
.page-body{padding:12px 28px 22px}
.proto-grid{display:grid;grid-template-columns:minmax(320px,572fr) 852fr;gap:16px;align-items:stretch}
.proto-left{display:flex;flex-direction:column;gap:18px}.proto-bottom{grid-column:1/-1;display:grid;grid-template-columns:1fr 1fr 1fr;gap:18px}
.proto-card{border:1px solid #e3e8f2;border-radius:16px;padding:18px 20px;box-shadow:0 2px 10px #1e3a5f08;height:auto;gap:14px}
.proto-head{display:flex;align-items:center;gap:12px}.proto-head h2{font-size:21px;margin:0;flex:1}
.proto-head .icon-box{width:42px;height:42px;border-radius:11px;font-size:20px}
.icon-box.purple{background:#ede9fe;color:#7c3aed}
.link-btn{border:0;color:#2563eb;padding:4px;font-size:14px;white-space:nowrap}
.pill{border-radius:9px;padding:5px 12px;font-size:14px;font-weight:600}.pill.green{background:#dcfce7;color:#16a34a}.pill.grey{background:#e5e7eb;color:#6b7280}.pill.blue{background:#dbeafe;color:#2563eb}
.net-row{display:flex;align-items:center;gap:16px;padding:10px 0;border-bottom:1px solid #eef1f7}
.net-icon{width:48px;height:48px;flex:none;border-radius:12px;display:flex;align-items:center;justify-content:center;font-size:23px}
.net-icon.blue{background:#e3edff;color:#2563eb}.net-icon.green{background:#dcfce7;color:#16a34a}
.net-text{flex:1;display:flex;flex-direction:column;gap:4px}.net-text b{font-size:18px}.net-text small{color:#6b7280;font-size:14px}
.switch.big{width:58px;height:34px}.switch.big i{width:30px;height:30px}.switch.big.on i{transform:translateX(24px)}
.info-bar{display:flex;align-items:center;gap:8px;background:#eaf1ff;color:#1d4ed8;border-radius:10px;padding:12px 14px;font-size:14px}
.info-bar.grey{background:#f1f5f9;color:#475569}.info-bar .chev{margin-left:auto}
.mode-tiles{display:grid;grid-template-columns:1fr 1fr 1fr;gap:14px}
.mode-tile{display:flex;flex-direction:column;align-items:center;gap:5px;padding:20px 6px 16px;border:1px solid #dbe2ef;border-radius:14px;background:#fff;color:#111827}
.mode-tile-icon{font-size:25px}.mode-tile b{font-size:18px}.mode-tile small{color:#6b7280}
.mode-tile.active{background:#1668e8;border-color:#1668e8;color:#fff;box-shadow:0 8px 18px #1668e844}.mode-tile.active small{color:#dbeafe}
.proto-foot{display:flex;align-items:center;justify-content:space-between;gap:10px;color:#4b5563;font-size:14px;border-top:1px solid #eef1f7;padding-top:13px}
.node-main-row{display:flex;align-items:center;gap:22px;padding:12px 2px}
.flag-box{width:84px;height:64px;flex:none;border:1px solid #e5e9f2;border-radius:14px;background:#f8fafc;display:flex;align-items:center;justify-content:center;font-size:40px;box-shadow:0 4px 14px #0001}
.node-title{flex:1;min-width:0;display:flex;flex-direction:column;gap:7px}.node-title b{font-size:30px;white-space:nowrap;overflow:hidden;text-overflow:ellipsis}
.node-title small{color:#4b5563;font-size:15px;white-space:nowrap;overflow:hidden;text-overflow:ellipsis}
.tags{display:flex;gap:8px}.tags i{font-style:normal;background:#e3edff;color:#2563eb;border-radius:7px;padding:3px 10px;font-size:13px;font-weight:600}
.tags i.green{background:#dcfce7;color:#16a34a}.tags i.purple{background:#ede9fe;color:#7c3aed}
.latency{display:flex;flex-direction:column;align-items:flex-start;min-width:150px}.latency small{color:#4b5563}
.latency b{font-size:46px;color:#1668e8;line-height:1.1}.latency b em{font-style:normal;font-size:22px}
.better{color:#16a34a;font-size:14px;font-weight:600}.spark{width:150px;height:30px;margin-top:5px}.spark polyline{fill:none;stroke:#3b82f6;stroke-width:2}
.stat-tiles{display:grid;grid-template-columns:1fr 1fr 1fr;gap:14px}
.stat-tiles>button{text-align:left;cursor:pointer;border:0;font:inherit;color:inherit}.stat-tiles>div{display:flex;align-items:center;gap:13px;background:#f5f8ff;border-radius:13px;padding:16px}
.stat-tiles small{display:block;color:#4b5563;margin-bottom:4px}.stat-tiles b{font-size:23px}
.stat-icon{width:38px;height:38px;border-radius:9px;display:flex;align-items:center;justify-content:center;font-weight:800}
.stat-icon.blue{background:#dbeafe;color:#2563eb}.stat-icon.purple{background:#ede9fe;color:#7c3aed}.stat-icon.grey{background:#e5e7eb;color:#374151}
.node-actions{display:flex;gap:14px}.big-btn{flex:1;height:56px;border-radius:12px;font-size:18px}
.switch-select{flex:1.15;max-width:none;height:56px;border-radius:12px;font-size:16px;text-align:center}
.more-btn{width:64px;border:1px solid #dbe2ef;border-radius:12px;color:#111827;font-size:20px}
.updated{text-align:right;color:#6b7280;font-size:14px}
.proto-bottom .kv{padding:7px 0;font-size:15px}.tag-blue{font-style:normal;background:#e3edff;color:#2563eb;border-radius:7px;padding:3px 9px;font-size:13px}
.mini-bars{display:flex;align-items:flex-end;gap:7px;height:52px;background:#f8fafc;border-radius:10px;padding:8px 14px}
.mini-bars i{flex:1;background:#cbd5e1;border-radius:3px 3px 0 0}.mini-bars i:nth-child(3n){background:#2563eb}
.port-big{font-size:46px;font-weight:800;line-height:1.1}.port-big small{font-size:16px;color:#6b7280;font-weight:500}
.port-row{display:flex;gap:12px}.port-addr{flex:1;border:1px solid #dbe2ef;border-radius:11px;padding:13px 16px;font-size:16px}
.port-row button{border:1px solid #dbe2ef;border-radius:11px;padding:0 18px;color:#2563eb}
button.side-status,button.side-speed,button.side-user{border:0;font:inherit;color:inherit;cursor:pointer;text-align:left;width:100%}
button.side-speed{background:transparent}
button.info-bar{border:0;cursor:pointer;font:inherit;width:100%}
.page-body{overflow-y:auto}
@media(max-width:1250px){aside{width:220px;flex-basis:220px}.proto-grid{grid-template-columns:minmax(300px,1fr) 1.2fr}.proto-bottom{grid-template-columns:1fr 1fr 1fr}.head-search{width:220px}}
@media(max-width:980px){aside{width:180px;flex-basis:180px;padding:16px 12px 12px}.brand-text b{font-size:19px}.brand-icon{width:40px;height:40px}aside nav button{font-size:15px;padding:9px 10px}.proto-grid{grid-template-columns:1fr}.proto-bottom{grid-template-columns:1fr}.node-title b{font-size:22px}.latency b{font-size:32px}.home-title h1{font-size:24px}.head-search{display:none}.page-body{padding:10px 14px 16px}}

/* ===== 最新原型图 1:1 首页（紧凑自适应：1120×740 一屏，缩小不变形） ===== */
.p-layout{display:flex;flex-direction:column;height:100vh;background:#f4f6fb;transform-origin:50% 100%;transition:transform .24s cubic-bezier(.32,.72,.35,1),opacity .24s ease,border-radius .24s ease}
.p-layout.closing{transform:translateY(26px) scale(.9);opacity:0;border-radius:18px;pointer-events:none}
.p-topbar{flex:0 0 46px;display:flex;align-items:center;gap:16px;padding:0 16px;background:#fbfcfe;border-bottom:1px solid #e5e9f2}
.p-brand{display:flex;align-items:center;gap:9px;min-width:0}
.p-brand-icon{width:34px;height:34px;flex:none;display:flex;align-items:center;justify-content:center}
.p-brand-icon img{width:34px;height:34px;display:block;border-radius:8px}
.p-brand-text{display:flex;flex-direction:column;line-height:1.15;white-space:nowrap}.p-brand-text b{font-size:15px}.p-brand-text small{color:#6b7280;font-size:10px}
.p-ver{background:#eef1f7;color:#6b7280;border-radius:6px;padding:2px 7px;font-size:11px;white-space:nowrap}
.p-ver-placeholder{min-width:44px;min-height:20px;background:transparent;border:1px dashed #c9d2e0}
.ctx-mask{position:fixed;inset:0;z-index:20}
.ctx-menu{position:fixed;width:200px;background:#fff;border:1px solid #e5e7eb;border-radius:12px;box-shadow:0 12px 32px #0003;padding:6px;display:flex;flex-direction:column}
.ctx-menu button{border:0;background:transparent;text-align:left;padding:8px 10px;border-radius:8px;font:inherit;font-size:13px;cursor:pointer;color:#111827}
.ctx-menu button:hover{background:#007aff14}
.ctx-menu .ctx-danger{color:#d70015}
.ctx-sep{height:1px;background:#eef1f7;margin:5px 4px}
.rename-box{background:#fff;border-radius:16px;padding:18px;width:min(360px,92vw);display:flex;flex-direction:column;gap:12px}
.rename-box input{height:38px;border:1px solid #d1d5db;border-radius:10px;padding:0 12px;font:inherit}
.rename-foot{display:flex;justify-content:flex-end;gap:8px}
.p-config-link{border:0;background:transparent;font:inherit;font-weight:600;color:#007aff;cursor:pointer;padding:2px 4px;border-radius:6px}
.p-config-link:hover{background:#007aff14}
.p-search{flex:0 1 420px;margin:0 auto;display:flex;align-items:center;gap:8px;background:#eef1f7;border-radius:9px;padding:0 12px;height:34px;color:#6b7280}
.p-search input{border:0;background:transparent;padding:0;font-size:13px}.p-search kbd{background:#e2e8f0;border-radius:4px;padding:1px 6px;font-size:11px;white-space:nowrap}
.p-top-actions{display:flex;gap:4px;margin-left:auto}
.p-icon-btn{position:relative;width:36px;height:36px;border:0;background:transparent;color:#111827;font-size:17px;border-radius:50%;padding:0}
.p-shell{flex:1;min-height:0;display:flex}
.p-aside{width:152px;flex:0 0 152px;background:#fbfcfe;border-right:1px solid #e5e9f2;padding:12px 10px 10px;display:flex;flex-direction:column}
.p-aside nav{flex:1}
.p-aside nav button,.p-side-set{display:flex;align-items:center;gap:10px;white-space:nowrap;flex-wrap:nowrap;width:100%;margin:2px 0;padding:9px 12px;border:0;border-radius:9px;background:transparent;font-size:14px;color:#1f2937;cursor:pointer;text-align:left}
.p-aside nav button.active{background:#e3edff;color:#2563eb;box-shadow:inset 3px 0 #2563eb}
.p-aside .menu-icon{width:18px;font-size:15px;text-align:center}
.p-aside .menu-badge{margin-left:auto;background:#dbeafe;color:#2563eb;border-radius:999px;padding:0 7px;font-size:11px}
.p-side-set.active{background:#e3edff;color:#2563eb}
.p-side-user{display:flex;align-items:center;gap:9px;width:100%;border:0;border-top:1px solid #eef1f7;background:transparent;padding:12px 4px 2px;cursor:pointer;text-align:left;font:inherit;color:inherit}
.p-avatar{width:32px;height:32px;flex:none;border-radius:50%;background:#2f7df6;color:#fff;display:flex;align-items:center;justify-content:center;font-weight:700}
.p-side-user-text{display:flex;flex-direction:column;line-height:1.25;min-width:0;white-space:nowrap}.p-side-user-text b{font-size:13px;white-space:nowrap}.p-side-user-text small{color:#6b7280;font-size:11px}
.p-side-user .chev{margin-left:auto;color:#6b7280}
.p-statusbar{flex:0 0 26px;display:flex;align-items:center;gap:22px;padding:0 16px;background:#fbfcfe;border-top:1px solid #e5e9f2;font-size:12px;color:#374151;white-space:nowrap;overflow:hidden}
.p-status-dot{display:inline-block;width:8px;height:8px;border-radius:50%;background:#9ca3af;margin-right:6px}.p-status-dot.on{background:#22c55e}
.p-status-right{margin-left:auto;display:flex;align-items:center;gap:8px}
main{min-width:0}
.page-body{padding:8px 12px}
.p-home{display:flex;flex-direction:column;gap:8px;font-size:13px}
.p-top-grid{display:grid;grid-template-columns:minmax(0,2.18fr) minmax(250px,1fr);gap:8px;align-items:stretch}
.p-right-col{display:flex;flex-direction:column;gap:8px;min-width:0}
.p-bottom-grid{display:grid;grid-template-columns:repeat(2,minmax(0,1fr));gap:8px}
.p-card{background:#fff;border:1px solid #e3e8f2;border-radius:12px;padding:9px 14px;box-shadow:0 1px 6px #1e3a5f08;display:flex;flex-direction:column;gap:5px;min-width:0}
.p-card-head{display:flex;align-items:center;gap:8px;min-height:24px}
.p-card-head h2{font-size:14px;margin:0;white-space:nowrap}
.p-head-icon{color:#2563eb;font-size:16px}
.p-head-spacer{flex:1}
.p-link{border:0;background:transparent;color:#2563eb;padding:2px 4px;font-size:13px;white-space:nowrap;cursor:pointer}
.p-conn{border-radius:7px;padding:3px 10px;font-size:12px;font-weight:600;white-space:nowrap}
.p-conn.on{background:#dcfce7;color:#16a34a}.p-conn.off{background:#e5e7eb;color:#6b7280}
.p-node-item{display:flex;align-items:center;justify-content:space-between;gap:12px;width:100%;border:0;background:transparent;border-radius:8px;padding:7px 9px;font:inherit;font-size:13px;color:#111827;cursor:pointer;text-align:left}
.p-node-item:hover{background:#E3EDFF;color:#111827}
.p-node-item.active{background:#eaf1ff;font-weight:600}
.p-node-item.active:hover{background:#dbeafe;color:#111827}
.p-node-item-name{white-space:normal;overflow:visible;word-break:break-all;line-height:1.35;flex:1;min-width:0}
.p-node-empty{padding:10px 9px;color:#6b7280;font-size:13px}
.p-node-grid{display:grid;grid-template-columns:minmax(0,1fr);border:1px solid #eef1f7;border-radius:10px;overflow:hidden}
.p-node-info{padding:6px 10px;display:flex;flex-direction:column;gap:4px;min-width:0}
.p-node-name-row{display:flex;align-items:center;gap:10px;flex-wrap:nowrap;margin-bottom:2px}
.p-flag{width:36px;height:36px;flex:none;border:1px solid #e5e9f2;border-radius:12px;background:#f8fafc;display:flex;align-items:center;justify-content:center;font-size:20px}
.p-node-name{display:flex;flex-direction:column;gap:5px;min-width:0;flex:1}
.p-node-name b{font-size:15px;white-space:normal;overflow:visible;word-break:break-all;line-height:1.35}
.p-tags{display:flex;gap:5px;flex-wrap:nowrap;align-items:center}
.p-tags i{font-style:normal;background:#eef1f7;color:#4b5563;border-radius:5px;padding:2px 5px;font-size:10px;white-space:nowrap;font-weight:600}
.p-tags i.blue{background:#1668e8;color:#fff}
.green-text{color:#16a34a!important;background:transparent!important;font-size:12px}
.p-kv{display:flex;justify-content:space-between;align-items:center;gap:10px;font-size:12.5px}
.p-kv span{color:#6b7280;flex:none}.p-kv b{font-weight:500;text-align:right;white-space:nowrap;overflow:hidden;text-overflow:ellipsis}
.refresh-icon{width:1.05em;height:1.05em;vertical-align:-.14em;flex:none}.refresh-icon.spin{animation:refresh-spin .8s linear infinite}@keyframes refresh-spin{to{transform:rotate(360deg)}}
.p-copy{border:0;background:transparent;color:#6b7280;padding:1px 3px;font-size:13px;cursor:pointer}
.p-home button:not(.p-btn-primary):not(.active):hover{color:#111827}.node:hover{color:#111827}.p-aside nav button:hover,.p-side-set:hover{background:#E3EDFF;color:#111827}
.p-node-title{display:flex;align-items:center;gap:8px;min-width:0}.p-node-delay{border:0;cursor:pointer;font-family:inherit}
.p-fastest{margin-top:2px;border-top:1px solid #eef1f7;padding-top:3px;display:flex;flex-direction:column;gap:0}.p-fastest-head{font-size:11px;color:#6b7280;padding:1px 9px 2px}.p-fastest-item{padding:2.5px 9px;font-size:12.5px;cursor:default}.p-fastest-item:hover{background:transparent}.p-fastest-item.active:hover{background:#eaf1ff}
.p-node-btns{display:flex;gap:12px;justify-content:flex-start}
.p-off-note{margin:0 0 10px;padding:7px 10px;border-radius:8px;background:#FEF3C7;color:#92400E;font-size:12px;line-height:1.5}.p-off-note.tun-on{background:#DCFCE7;color:#166534}
.p-proxy-state{display:flex;flex-wrap:wrap;gap:4px 12px;margin:0 0 6px;padding:4px 8px;border-radius:8px;background:#F3F4F6;color:#374151;font-size:11px;line-height:1.4}
.p-proxy-state b{font-weight:600;color:#111827}.p-proxy-state.st-active{background:#DCFCE7;color:#166534}.p-proxy-state.st-yielded{background:#FEF3C7;color:#92400E}.p-proxy-state.st-failed{background:#FEE2E2;color:#991B1B}
.p-proxy-tip{margin:0 0 6px;padding:4px 8px;border-radius:8px;font-size:11px;line-height:1.45}.p-proxy-tip.manual{background:#FEF3C7;color:#92400E}.p-proxy-tip.fail{background:#FEE2E2;color:#991B1B}
.p-btn-primary{background:#1668e8;color:#fff;border:0;border-radius:9px;padding:8px 34px;font-size:14px;font-weight:600;cursor:pointer}
.p-btn-primary:hover{background:#0f4fb8;color:#fff}.p-btn-primary:active{background:#0b3d8f;color:#fff}.p-btn-plain:hover{background:#E3EDFF;color:#111827}button.contained:hover{background:#0062cc;color:#fff}.mode-btn.active:hover{background:#0062cc;color:#fff}.mode-tile.active:hover{background:#0f4fb8;color:#fff}.mode-tile.active:hover small{color:#dbeafe}.p-mode-seg button.active:hover{background:#0f4fb8;color:#fff}
.p-btn-plain{background:#fff;color:#111827;border:1px solid #dbe2ef;border-radius:9px;padding:8px 22px;font-size:14px;cursor:pointer}
.p-net-row{display:flex;align-items:center;gap:11px;padding:4px 0;border-bottom:1px solid #eef1f7}
.p-net-row.last{border-bottom:0;padding-bottom:2px}
.p-net-icon{width:38px;height:38px;flex:none;border-radius:9px;background:#eef1f7;color:#374151;display:flex;align-items:center;justify-content:center;font-size:16px}
.p-net-icon.tun{font-size:10px;font-weight:800;line-height:1.1;text-align:center}
.p-net-text{flex:1;display:flex;flex-direction:column;gap:2px;min-width:0}.p-net-text b{font-size:14px}.p-net-text small{color:#6b7280;font-size:12px;white-space:nowrap;overflow:hidden;text-overflow:ellipsis}
.p-dns-select{min-height:32px;height:32px;padding:3px 8px;font-size:13px;border-radius:8px}
.p-mode-card{padding-bottom:10px}.p-mode-seg{display:flex;background:#eef1f7;border-radius:10px;padding:4px;gap:4px}
.p-mode-seg button{flex:1;border:0;background:transparent;border-radius:8px;padding:5px 2px;font-size:13.5px;color:#111827;cursor:pointer;white-space:nowrap}
.p-mode-seg button.active{background:#1668e8;color:#fff;font-weight:600;box-shadow:0 3px 8px #1668e844}
.p-exit-row{display:flex;gap:10px;align-items:stretch}
.p-exit-info{flex:1;display:flex;flex-direction:column;gap:3px;font-size:12.5px;color:#374151;min-width:0}
.p-exit-info>div{white-space:nowrap;overflow:hidden;text-overflow:ellipsis}
.p-exit-info>div.p-provider{white-space:normal;word-break:break-word}
.p-exit-info>div.p-ip-error{white-space:normal;word-break:break-word;color:#b91c1c;font-size:12px}
.p-exit-ip{font-size:15px;font-weight:800;color:#111827;display:flex;align-items:center;gap:8px;white-space:nowrap}
.p-exit-ip i{font-style:normal;background:#dbeafe;color:#2563eb;border-radius:5px;padding:1px 7px;font-size:11px;font-weight:600}
.p-exit-foot{display:flex;gap:14px;background:#f5f8ff;border-radius:8px;padding:7px 10px;font-size:11.5px;color:#4b5563;white-space:nowrap;overflow:hidden;margin-top:auto}
.p-pill{border-radius:7px;padding:2px 9px;font-size:12px;font-weight:600;white-space:nowrap;flex:none}.p-pill.green{background:#dcfce7;color:#16a34a}.p-pill.grey{background:#e5e7eb;color:#6b7280}
.p-kernel-name{font-size:16px;font-weight:800}.p-kernel-name i{font-style:normal;background:#eef1f7;color:#4b5563;border-radius:5px;padding:1px 7px;font-size:11px;font-weight:600;vertical-align:middle}
.p-kernel-ver{color:#6b7280;font-size:12.5px;margin-top:-4px}
.p-mem-bar{flex:1;height:7px;background:#e5e9f2;border-radius:4px;overflow:hidden;margin:0 4px}.p-mem-bar i{display:block;height:100%;background:#1668e8}
.p-port-row{display:flex;justify-content:space-between;align-items:center;font-size:13px;padding:3px 0}
.p-port-row span{display:flex;align-items:center;gap:8px}
.dot-blue,.dot-purple,.dot-green,.dot-orange{width:9px;height:9px;border-radius:50%;display:inline-block}
.dot-blue{background:#1668e8}.dot-purple{background:#7c3aed}.dot-green{background:#22c55e}.dot-orange{background:#f59e0b}
.p-port-foot{display:flex;justify-content:space-between;align-items:center;border-top:1px solid #eef1f7;padding-top:9px;font-size:12.5px;color:#4b5563;margin-top:auto}
.p-port-foot i{font-style:normal;background:#eef1f7;border-radius:6px;padding:2px 8px}
.p-proto-count{font-size:12.5px;font-weight:600}
.p-protos{display:flex;flex-wrap:wrap;gap:5px}
.p-protos button{border:1px solid #e3e8f2;background:#f8fafc;color:#111827;border-radius:8px;padding:3px 7px;font-size:12px;cursor:pointer;white-space:nowrap}
.p-protos button.active{border-color:#1668e8;background:#eaf1ff;color:#1668e8;font-weight:600}
.p-node-item-group{color:#6b7280;font-size:11px;margin-left:6px}
.p-ip-err{color:#b91c1c;font-size:12px;line-height:1.5}
.p-proto-note{color:#4b5563;font-size:12px;line-height:1.55}
.p-protos button.absent{color:#9ca3af;background:#fff}
.p-proto-num{color:#6b7280;font-size:11px;margin-left:5px}
.p-protos button.active .p-proto-num{color:#2563eb}
.p-proto-now{background:#1668e8;color:#fff;border-radius:4px;padding:0 4px;font-size:10px;margin-left:5px}
.p-proto-foot{color:#4b5563;font-size:12px;border-top:1px solid #eef1f7;padding-top:8px;margin-top:auto}
@media(max-width:1050px){.p-node-name b{font-size:16px}.p-flag{width:42px;height:42px;font-size:23px}.p-bottom-grid{grid-template-columns:repeat(2,minmax(0,1fr))}}

.delay.testing{color:#1D4ED8;background:#dbeafe;animation:testPulse .6s ease-in-out infinite alternate}
@keyframes testPulse{from{opacity:.45}to{opacity:1}}
.testing-num{color:#1D4ED8;animation:testPulse .6s ease-in-out infinite alternate}


/* 窗口自适应：菜单文字永不换行，窄窗侧栏收窄、首页改单列 */
.p-aside .menu-text{white-space:nowrap;flex:none}.p-aside .menu-icon{flex:none}.p-aside .menu-badge{flex:none}
@media(max-width:1050px){.p-aside{width:138px;flex-basis:138px;padding:12px 8px 10px}.p-aside nav button,.p-side-set{gap:7px;padding:9px 8px;font-size:13.5px}.p-top-grid{grid-template-columns:minmax(0,1.7fr) minmax(220px,1fr)}}
@media(max-width:900px){.p-aside{width:122px;flex-basis:122px;padding:10px 6px}.p-aside nav button,.p-side-set{gap:5px;padding:8px 6px;font-size:13px}.p-aside .menu-icon{width:15px;font-size:13px}.p-top-grid{grid-template-columns:minmax(0,1fr)}.p-bottom-grid{grid-template-columns:minmax(0,1fr)}}
.node-swap{animation:nodeSwap .45s ease both}.p-node-delay{transition:background .35s,color .35s}@keyframes nodeSwap{from{opacity:0;transform:translateY(4px)}to{opacity:1;transform:none}}

/* 当前节点紧凑 + 自动选择下拉（2026-12-21） */
.p-top-grid{align-items:start}
.p-node-card{padding:7px 10px;gap:3px;overflow:visible}
.p-node-grid{overflow:visible}
.p-node-head{min-height:44px;gap:7px}
.p-node-card .p-off-note{margin:0;padding:4px 8px;font-size:11px;line-height:1.35}
.p-node-info{padding:4px 8px;gap:2px}
.p-node-name-row{gap:7px;margin-bottom:0}
.p-flag{width:30px;height:30px;border-radius:9px;font-size:17px}
.p-node-name{gap:2px}.p-node-name b{font-size:14px}
.p-tags i{padding:1px 4px;font-size:9.5px}
.p-fastest{margin-top:1px;padding-top:2px}
.p-fastest-item{padding:1.5px 8px;font-size:12px;max-width:430px}
.p-auto-wrap{position:relative;padding:2px 2px 6px}
.p-auto-btn{width:100%;min-height:46px;border:1.5px solid #bfd4f5;background:linear-gradient(135deg,#eef5ff,#e3edff);color:#174a9c;font:inherit;font-size:16px;font-weight:700;padding:11px 16px;border-radius:12px;cursor:pointer;display:flex;align-items:center;justify-content:space-between;gap:8px;box-shadow:0 2px 8px #2563eb1f;transition:background .25s,color .25s,transform .15s,box-shadow .25s}.p-auto-btn:active{transform:scale(.99)}
.p-auto-btn:hover,.p-auto-btn.open{background:linear-gradient(135deg,#dbeafe,#bfdbfe);color:#0f3f8f;box-shadow:0 4px 14px #2563eb33}
.p-auto-chev{display:inline-flex;align-items:center;justify-content:center;width:28px;height:28px;border-radius:999px;background:#fff;color:#2563eb;transition:transform .3s ease;font-size:16px;flex:none}
.p-auto-btn.open .p-auto-chev{transform:rotate(180deg)}
.p-auto-menu{position:absolute;left:0;right:0;top:calc(100% + 6px);z-index:40;width:100%;min-width:min(380px,92vw);max-height:440px;overflow:auto;background:#fff;border:1px solid #dbe2ef;border-radius:10px;box-shadow:0 12px 32px #1118272b;padding:4px;transform-origin:top left}
@keyframes autoDrop{from{opacity:0;transform:translateY(-5px) scale(.98)}to{opacity:1;transform:none}}
.p-auto-item{min-height:44px;padding:10px 14px;font-size:15px;cursor:pointer;border-radius:10px}
@media(max-width:1050px){.p-flag{width:30px;height:30px;font-size:17px}.p-node-name b{font-size:14px}}

/* logo/名字只占左侧菜单栏列，不占顶部整行，下方整体上挪（2026-12-21） */
.p-aside{padding-top:10px}
.p-aside .p-brand{gap:7px;padding:2px 4px 12px;min-width:0}
.p-aside .p-brand-icon,.p-aside .p-brand-icon img{width:30px;height:30px}
.p-aside .p-brand-text b{font-size:14px;white-space:nowrap}
@media(max-width:900px){.p-aside .p-brand{gap:5px;padding:2px 2px 10px}.p-aside .p-brand-icon,.p-aside .p-brand-icon img{width:26px;height:26px}.p-aside .p-brand-text b{font-size:12.5px}}

/* 首页两列（2026-12-21）：删圆形电源按钮，只点系统代理开关；左列网络设置+代理模式+内核，右列当前节点+代理IP紧贴 */
.p-home-cols{display:grid;grid-template-columns:minmax(250px,1fr) minmax(0,2.18fr);gap:8px;align-items:start}
.p-left-col{order:2}.p-right-col{order:1}
.p-left-col{display:flex;flex-direction:column;gap:8px;min-width:0}
.p-node-head{min-height:24px}
@media(max-width:1050px){.p-home-cols{grid-template-columns:minmax(220px,1fr) minmax(0,1.7fr)}}
@media(max-width:900px){.p-home-cols{grid-template-columns:minmax(0,1fr)}.p-left-col{order:2}.p-right-col{order:1}}
.p-traffic-card{margin-top:8px}
.p-down-now{font-size:20px;color:#2563eb;font-variant-numeric:tabular-nums}
.p-traffic-svg{width:100%;height:90px;display:block}
.p-down-area{fill:#2563eb22;stroke:none}
.p-down-line{fill:none;stroke:#2563eb;stroke-width:2.5;stroke-linejoin:round;stroke-linecap:round}
.p-traffic-foot{display:flex;justify-content:space-between;color:#64748b;font-size:12px}

/* 统一 SVG 图标尺寸（2026-12-21 全图标重做）：颜色跟随 currentColor，hover 只加浅底不变白 */
.ui-icon{width:1.12em;height:1.12em;flex:none;vertical-align:-.18em}
.menu-icon{display:inline-flex;align-items:center;justify-content:center}
.menu-icon .ui-icon{width:18px;height:18px}
.p-head-icon{display:inline-flex;align-items:center}
.p-head-icon .ui-icon{width:17px;height:17px}
.head-icon{display:inline-flex;align-items:center;justify-content:center}
.head-icon .ui-icon{width:19px;height:19px}
.head-icon:hover{color:#111827}
.p-copy{display:inline-flex;align-items:center}
.p-copy .ui-icon{width:14px;height:14px}
.p-copy:hover{color:#2563eb}
.url-icon{display:inline-flex;align-items:center}
.url-icon .ui-icon{width:16px;height:16px}
.url-icon:hover{color:#111827}
.p-net-icon .ui-icon{width:27px;height:27px}
.icon-box .ui-icon{width:20px;height:20px}
.p-auto-chev .ui-icon{width:16px;height:16px}
.grp-chev{display:inline-flex;vertical-align:-.2em;transition:transform .2s ease}
.grp-chev .ui-icon{width:15px;height:15px}
.grp-chev.open{transform:rotate(90deg)}
.drag{display:inline-flex;align-items:center}
.drag .ui-icon{width:16px;height:16px}
.chev{display:inline-flex;align-items:center;gap:2px}
.chev .ui-icon{width:15px;height:15px}
.p-link .ui-icon{width:15px;height:15px}
.p-config-link{display:inline-flex;align-items:center;gap:4px}
.p-config-link .ui-icon{width:14px;height:14px}
.p-proto-foot .ui-icon{width:14px;height:14px;color:#06943d}

/* 全字体字号优化（2026-12-21）：正文基准放大，左菜单重点放大，标题/正文/辅助三档拉开 */
body{font-size:15px;line-height:1.45}
.p-aside{width:172px;flex-basis:172px;padding:14px 12px 12px}
.p-aside .p-brand{gap:9px;padding:4px 6px 16px}
.p-aside .p-brand-icon,.p-aside .p-brand-icon img{width:38px;height:38px}
.p-aside .p-brand-text b{font-size:17px;letter-spacing:.2px}
.p-aside .p-brand-text small{font-size:12px}
.p-aside nav button,.p-side-set{gap:12px;margin:4px 0;padding:12px 14px;border-radius:11px;font-size:16.5px;line-height:1.25}
.p-aside .menu-icon{width:22px;font-size:18px}
.menu-icon .ui-icon{width:21px;height:21px}
.p-aside .menu-badge{font-size:12px;padding:1px 8px}
.page-head h1{font-size:21px}.ver{font-size:14px}
.card-head h2,.p-card-head h2{font-size:16.5px;font-weight:650}
.p-head-icon .ui-icon{width:19px;height:19px}
.p-home{font-size:14.5px;gap:10px}
.p-card{padding:12px 16px;gap:7px}
.p-link{font-size:14px}.p-conn{font-size:13px;padding:4px 11px}
.p-node-name b{font-size:16.5px}.p-tags i{font-size:11px;padding:2px 6px}
.p-fastest-head{font-size:12.5px}.p-fastest-item{font-size:13.5px;padding:3.5px 9px}
.p-auto-btn{font-size:17px;min-height:50px}.p-auto-item{font-size:15.5px}
.p-net-text b{font-size:15.5px}.p-net-text small{font-size:13px}
.p-mode-seg button{font-size:15px;padding:8px 2px}
.p-exit-info{font-size:14px;gap:5px}.p-exit-ip{font-size:17px}.p-exit-ip i{font-size:12px}
.p-exit-foot{font-size:12.5px}.p-pill{font-size:13px}
.p-kernel-name{font-size:18px}.p-kernel-ver{font-size:13.5px}
.p-port-row{font-size:14.5px;padding:5px 0}.p-port-foot{font-size:13.5px}
.p-proto-count{font-size:13.5px}.p-protos button{font-size:13px;padding:5px 9px}
.p-proto-note,.p-proto-foot{font-size:13px}.p-ip-err{font-size:13px}
.p-down-now{font-size:23px}.p-traffic-foot{font-size:13px}
.kv,.switch-row,.setting-row,.sub-line,.tbl{font-size:15px}
button,input{font-size:15px}select{font-size:14.5px}
.btn-group.small button{font-size:14px}.mini{font-size:13px}
.group-head b{font-size:16px}.group-now{font-size:14px}
.node-name{font-size:15.5px}.node-type{font-size:12px}.delay{font-size:13px;padding:3px 9px}
.p-node-item{font-size:14.5px;padding:9px 10px}.p-node-empty{font-size:14px}
.ctx-menu button{font-size:14.5px;padding:10px 12px}
.sub-head h2{font-size:19px}.setting-box h3{font-size:17px}
.log-box{font-size:13px}.rule-row{font-size:14px;min-height:44px}
.chk{font-size:14px}.chip{font-size:13px}.mode-btn{font-size:15px}
@media(max-width:1050px){.p-aside{width:154px;flex-basis:154px;padding:12px 9px 10px}.p-aside nav button,.p-side-set{gap:9px;padding:11px 10px;font-size:15.5px}.p-aside .p-brand-text b{font-size:15.5px}}
@media(max-width:900px){.p-aside{width:140px;flex-basis:140px;padding:11px 7px}.p-aside nav button,.p-side-set{gap:7px;padding:10px 8px;font-size:14.5px}.p-aside .menu-icon{width:19px;font-size:16px}.menu-icon .ui-icon{width:19px;height:19px}.p-aside .p-brand{gap:6px;padding:3px 3px 12px}.p-aside .p-brand-icon,.p-aside .p-brand-icon img{width:30px;height:30px}.p-aside .p-brand-text b{font-size:14px}}

/* 菜单栏照 Clash Verge 比例（2026-12-21）：只改菜单栏，首页布局/字体恢复原样不动 */
.p-home{font-size:13px;gap:8px}
.p-home .p-card{padding:9px 14px;gap:5px}
.p-home .p-card-head h2{font-size:14px}
.p-home .p-link{font-size:13px}.p-home .p-conn{font-size:12px;padding:3px 10px}
.p-home .p-node-name b{font-size:14px}.p-home .p-tags i{font-size:9.5px;padding:1px 4px}
.p-home .p-fastest-head{font-size:11px}.p-home .p-fastest-item{font-size:12px;padding:1.5px 8px}
.p-home .p-auto-btn{font-size:16px;min-height:46px}.p-home .p-auto-item{font-size:15px}
.p-home .p-net-text b{font-size:14px}.p-home .p-net-text small{font-size:12px}
.p-home .p-mode-seg button{font-size:13.5px;padding:5px 2px}
.p-home .p-exit-info{font-size:12.5px;gap:3px}.p-home .p-exit-ip{font-size:15px}.p-home .p-exit-ip i{font-size:11px}
.p-home .p-exit-foot{font-size:11.5px}.p-home .p-pill{font-size:12px}
.p-home .p-kernel-name{font-size:16px}.p-home .p-kernel-ver{font-size:12.5px}
.p-home .p-down-now{font-size:20px}.p-home .p-traffic-foot{font-size:12px}
.p-aside{width:210px;flex-basis:210px;padding:16px 14px 14px}
.p-aside .p-brand{gap:10px;padding:4px 8px 20px}
.p-aside .p-brand-icon,.p-aside .p-brand-icon img{width:42px;height:42px}
.p-aside .p-brand-text b{font-size:19px;letter-spacing:.3px}
.p-aside nav button{gap:14px;margin:5px 0;padding:13px 16px;min-height:52px;border-radius:13px;font-size:19.5px;font-weight:600;letter-spacing:.18em;line-height:1.2}
.p-aside .menu-icon{width:26px;font-size:20px}
.p-aside .menu-icon .ui-icon{width:25px;height:25px;stroke-width:2.2}
.p-aside .menu-badge{font-size:13px;padding:2px 9px;letter-spacing:0}
@media(max-width:1050px){.p-aside{width:178px;flex-basis:178px;padding:14px 10px 12px}.p-aside nav button{gap:11px;padding:12px 12px;min-height:50px;font-size:17.5px}.p-aside .menu-icon .ui-icon{width:23px;height:23px}.p-aside .p-brand-text b{font-size:17px}}
@media(max-width:900px){.p-aside{width:156px;flex-basis:156px;padding:12px 8px}.p-aside nav button{gap:9px;padding:11px 9px;min-height:48px;font-size:16px;letter-spacing:.12em}.p-aside .menu-icon{width:22px}.p-aside .menu-icon .ui-icon{width:21px;height:21px}.p-aside .p-brand-icon,.p-aside .p-brand-icon img{width:34px;height:34px}.p-aside .p-brand-text b{font-size:15px}}

/* 下行流量移到菜单栏「设置」下方小展示（2026-12-21）：首页不再占一整行大图，菜单空处紧凑显示当前/峰值/近60秒曲线 */
.p-aside nav{flex:0 0 auto}
/* 订阅页流量按原大卡显示（2026-12-21 恢复）；一行显示的是订阅卡（订阅1），不是流量 */
.p-sub-traffic-card{margin:8px 10px 4px;padding:12px 16px 10px;background:#fff;border:1px solid #e3e8f2;border-radius:12px;box-shadow:0 1px 6px #1e3a5f08;font-variant-numeric:tabular-nums}
.p-sub-traffic-head{display:flex;align-items:baseline;justify-content:space-between;color:#475569;font-size:13px;font-weight:600}
.p-sub-traffic-head b{color:#2563eb;font-size:15px}
.p-sub-traffic-stats{display:grid;grid-template-columns:repeat(4,1fr);gap:12px;margin-top:8px}
.p-sub-traffic-stats span{display:block;color:#94a3b8;font-size:12px}
.p-sub-traffic-stats b{display:block;margin-top:2px;color:#1e293b;font-size:17px;min-height:21px}
.p-sub-traffic-card .p-traffic-svg{height:64px;margin-top:4px}
.p-sub-traffic-log{margin-top:4px;color:#94a3b8;font-size:12px;white-space:nowrap;display:flex;align-items:center;gap:10px}.open-log-btn{padding:2px 10px;border:1px solid #cbd5e1;border-radius:999px;background:#fff;color:#2563eb;font-size:12px;cursor:pointer}.open-log-btn:hover{background:#eff6ff}
.p-sub-traffic-time{margin-top:6px;padding-top:6px;border-top:1px solid #eef2f7;text-align:center;color:#64748b;font-size:12px;font-weight:600}
/* 订阅卡数据分行：来自/更新时间/已使用总量/到期时间 各一行，不挤一行 */
.sub-grid{display:flex;flex-direction:column;gap:8px}
.sub-card{display:block;padding:10px 16px 12px}
.sub-card .sub-line{justify-content:flex-start;gap:16px}
.sub-data{margin-top:2px;font-size:14px;line-height:1.9;color:#475569;font-variant-numeric:tabular-nums}
.sub-data-row{display:flex;gap:4px;min-width:0}
.sub-data-row>span:first-child{flex:none}
.sub-url{min-width:0;white-space:nowrap;overflow:hidden;text-overflow:ellipsis}
.sub-card .sub-progress{margin:8px 0 2px}
.p-side-traffic{margin:14px 2px 0;padding:10px 12px 8px;background:#fff;border:1px solid #e3e8f2;border-radius:12px;box-shadow:0 1px 6px #1e3a5f08}
.p-side-traffic-head{display:flex;align-items:baseline;justify-content:space-between;gap:8px;color:#475569;font-size:13px;font-weight:600;white-space:nowrap}
.p-side-traffic-head b{color:#2563eb;font-size:15px;font-variant-numeric:tabular-nums}
.p-side-traffic-svg{width:100%;height:52px;display:block;margin-top:4px}
.p-side-traffic-svg .p-down-line{stroke-width:5;vector-effect:non-scaling-stroke}
.p-side-traffic-foot{display:flex;justify-content:space-between;gap:8px;color:#94a3b8;font-size:11px;white-space:nowrap;font-variant-numeric:tabular-nums}
.p-side-traffic-time{margin-top:5px;padding-top:5px;border-top:1px solid #eef2f7;text-align:center;color:#64748b;font-size:12px;font-weight:600;white-space:nowrap;font-variant-numeric:tabular-nums}
@media(max-width:900px){.p-side-traffic{padding:9px 9px 7px}.p-side-traffic-head{font-size:12px}.p-side-traffic-head b{font-size:13px}.p-side-traffic-foot{font-size:10px}}

/* 首页上下均分填满（2026-12-21）：下行流量挪走后首页底部空一大截，改两列等高拉满窗口、卡片按比例分高、卡内行距均分；字号不动，只调高度/间距 */
.page-body:has(>.p-home){display:flex;flex-direction:column}
.p-home{flex:1;min-height:0}
.p-home-cols{flex:1;min-height:0;align-items:stretch;gap:12px}
.p-home .p-left-col,.p-home .p-right-col{gap:12px;min-height:0}
.p-home .p-card{padding:14px 16px;gap:8px}
/* 右列（当前节点+代理IP）：节点卡占大头，IP 卡占小头 */
.p-home .p-left-col>.p-node-card{flex:2.15 1 0;min-height:0}
.p-home .p-left-col>.p-card:last-child{flex:1 1 0;min-height:0;justify-content:space-evenly}
.p-home .p-node-grid{flex:1;min-height:0;display:flex}
.p-home .p-node-info{flex:1;min-height:0;padding:10px 12px;gap:8px}
.p-home .p-fastest{flex:1;min-height:0;justify-content:space-evenly;padding-top:6px}
.p-home .p-fastest-item{padding:6px 8px}
.p-home .p-auto-btn{min-height:54px}
.p-home .p-exit-row{flex:1;min-height:0}
.p-home .p-exit-info{justify-content:space-evenly;gap:6px}
/* 左列（系统代理/TUN+代理模式+内核）：三卡按内容比例分高，卡内上下均分 */
.p-home .p-right-col>.p-card:nth-child(1){flex:1.15 1 0;min-height:0;justify-content:space-evenly}
.p-home .p-right-col>.p-card:nth-child(2){flex:.8 1 0;min-height:0;justify-content:space-evenly}
.p-home .p-right-col>.p-card:nth-child(3){flex:1.45 1 0;min-height:0;justify-content:space-evenly}
.p-home .p-net-row{padding:10px 0}
.p-home .p-net-row.last{padding-bottom:10px}
.p-home .p-mode-seg button{padding:10px 2px}
.p-home .p-kv{padding:3px 0}
@media(max-width:900px){
  .page-body:has(>.p-home){display:block}
  .p-home-cols{align-items:start}
  .p-home{flex:none;height:auto}.p-home .p-left-col>.p-card,.p-home .p-right-col>.p-card,.p-home .p-left-col>.p-node-card,.p-home .p-left-col>.p-card:last-child,.p-home .p-right-col>.p-card:nth-child(1),.p-home .p-right-col>.p-card:nth-child(2),.p-home .p-right-col>.p-card:nth-child(3){flex:none!important;min-height:auto}
  .p-home .p-node-grid,.p-home .p-node-info,.p-home .p-fastest,.p-home .p-exit-row{flex:none}
}

/* 首页自适应+流量高亮（2026-12-21）：小窗口不硬挤——窄/矮时单列自然高度滚动；流量数字分色，波形带速度刻度与当前速度 */
.p-home-cols{grid-template-columns:minmax(230px,.95fr) minmax(0,1.75fr)}
.p-home .p-card{min-width:0}.p-home .p-fastest-item{max-width:none}.p-exit-foot{flex-wrap:wrap}
.p-sub-traffic-stats{grid-template-columns:repeat(auto-fit,minmax(118px,1fr))}
.p-sub-traffic-stats b.hl-today{color:#059669}.p-sub-traffic-stats b.hl-yesterday{color:#2563eb}.p-sub-traffic-stats b.hl-hour{color:#0891b2}.p-sub-traffic-stats b.hl-total{color:#0f766e}
.p-sub-traffic-head b{color:#059669}
.p-wave{position:relative;margin-top:4px}.p-wave .p-traffic-svg{margin-top:0}
.p-wave-grid{stroke:#e2e8f0;stroke-width:1;vector-effect:non-scaling-stroke}
.p-wave-scale{position:absolute;left:2px;font-size:10px;color:#94a3b8;font-variant-numeric:tabular-nums;pointer-events:none}
.p-wave-scale.top{top:0}.p-wave-scale.mid{top:42%}.p-wave-scale.bot{bottom:0}
.p-wave-now{position:absolute;right:4px;top:2px;padding:1px 9px;border-radius:999px;background:#ecfdf5;color:#059669;font-size:13px;font-weight:800;font-variant-numeric:tabular-nums;pointer-events:none}
.p-traffic-foot b{font-variant-numeric:tabular-nums}.hl-speed{color:#059669;font-size:15px}.hl-peak{color:#2563eb;font-size:14px}
.hl-speed.sp-fast,.p-wave-now.sp-fast{color:#047857}.hl-speed.sp-mid,.p-wave-now.sp-mid{color:#059669}.hl-speed.sp-low,.p-wave-now.sp-low{color:#0284c7}.hl-speed.sp-zero,.p-wave-now.sp-zero{color:#94a3b8}
.p-wave-now.sp-low{background:#f0f9ff}.p-wave-now.sp-zero{background:#f8fafc}
@media(max-width:1080px){.p-aside{width:172px;flex-basis:172px}.p-aside nav button{font-size:17px;padding:12px 12px}.page-body{padding:12px 16px 18px}.p-home-cols{grid-template-columns:minmax(210px,.9fr) minmax(0,1.5fr)}}
@media(max-width:960px){
  .p-aside{width:148px;flex-basis:148px;padding:12px 8px}.p-aside nav button{font-size:15px;letter-spacing:.06em;padding:10px 9px;min-height:46px;gap:8px}.p-aside .p-brand-text b{font-size:14px}.p-aside .p-brand-icon,.p-aside .p-brand-icon img{width:32px;height:32px}
  .page-body:has(>.p-home){display:block}.p-home-cols{grid-template-columns:minmax(0,1fr);align-items:start}
  .p-home{flex:none;height:auto}.p-home .p-left-col>.p-card,.p-home .p-right-col>.p-card,.p-home .p-left-col>.p-node-card,.p-home .p-left-col>.p-card:last-child,.p-home .p-right-col>.p-card:nth-child(1),.p-home .p-right-col>.p-card:nth-child(2),.p-home .p-right-col>.p-card:nth-child(3){flex:none!important;min-height:auto}
  .p-home .p-node-grid,.p-home .p-node-info,.p-home .p-fastest,.p-home .p-exit-row{flex:none}
  .p-home .p-auto-btn{min-height:46px}
}
@media(max-height:680px){
  .page-body:has(>.p-home){display:block}.p-home-cols{align-items:start}
  .p-home{flex:none;height:auto}.p-home .p-left-col>.p-card,.p-home .p-right-col>.p-card,.p-home .p-left-col>.p-node-card,.p-home .p-left-col>.p-card:last-child,.p-home .p-right-col>.p-card:nth-child(1),.p-home .p-right-col>.p-card:nth-child(2),.p-home .p-right-col>.p-card:nth-child(3){flex:none!important;min-height:auto}
  .p-home .p-node-grid,.p-home .p-node-info,.p-home .p-fastest,.p-home .p-exit-row{flex:none}
  .p-home .p-card{padding:10px 14px}.p-home .p-auto-btn{min-height:44px}.p-home .p-fastest-item{padding:3px 8px}.p-home .p-net-row{padding:6px 0}
}

/* 品牌图标+名字不超侧栏边框（2026-12-21 ClashMimoV2） */
.p-aside .p-brand{width:100%;max-width:100%;box-sizing:border-box;overflow:hidden;gap:8px;padding:4px 4px 18px}
.p-aside .p-brand-icon,.p-aside .p-brand-icon img{width:36px;height:36px;flex:none}
.p-aside .p-brand-text{min-width:0;overflow:hidden}
.p-aside .p-brand-text b{font-size:16.5px;letter-spacing:0;white-space:nowrap}
@media(max-width:1080px){.p-aside .p-brand{gap:7px;padding:4px 2px 16px}.p-aside .p-brand-icon,.p-aside .p-brand-icon img{width:32px;height:32px}.p-aside .p-brand-text b{font-size:14.5px}}
@media(max-width:960px){.p-aside .p-brand{gap:6px;padding:3px 0 12px}.p-aside .p-brand-icon,.p-aside .p-brand-icon img{width:28px;height:28px}.p-aside .p-brand-text b{font-size:12.5px}}
.confirm-mask{position:fixed;inset:0;background:rgba(15,23,42,.45);display:flex;align-items:center;justify-content:center;z-index:99}.confirm-box{background:#fff;color:#1e293b;border-radius:14px;padding:20px;max-width:420px;width:90%;box-shadow:0 18px 50px rgba(0,0,0,.25)}.confirm-box p{margin:0 0 16px;line-height:1.6;font-size:14px}.confirm-btns{display:flex;gap:10px;justify-content:flex-end}

/* 窗口紧凑（2026-12-21 用户：窗口太大）：默认980x660，侧栏176，菜单16px/44px，卡片收紧，首页结构不变 */
.p-aside{width:176px;flex-basis:176px;padding:12px 10px 10px}
.p-aside .p-brand{gap:7px;padding:2px 4px 12px}
.p-aside .p-brand-icon,.p-aside .p-brand-icon img{width:32px;height:32px}
.p-aside .p-brand-text b{font-size:15px}
.p-aside nav button{gap:10px;margin:3px 0;padding:10px 12px;min-height:44px;border-radius:11px;font-size:16px;letter-spacing:.08em}
.p-aside .menu-icon{width:22px}.p-aside .menu-icon .ui-icon{width:21px;height:21px}
.page-body{padding:8px 10px}
.p-home-cols{gap:10px}.p-home .p-left-col,.p-home .p-right-col{gap:10px}
.p-home .p-card{padding:10px 13px;gap:6px}
.p-home .p-auto-btn{min-height:44px;font-size:15px;padding:8px 14px}
.p-home .p-fastest-item{padding:3px 8px}
.p-home .p-net-row{padding:6px 0}.p-home .p-net-row.last{padding-bottom:6px}
.p-home .p-mode-seg button{padding:7px 2px}
.p-home .p-node-info{padding:6px 10px;gap:5px}
@media(max-width:960px){.p-aside{width:148px;flex-basis:148px}}

/* 代理IP卡与内核卡上下边框对齐（2026-12-21 用户）：两列flex比例不同+矮窗断点使底边错位；改同一网格，IP与内核同放第3行，顶/底边严格同线，节点卡跨1-2行对齐开关+模式 */
@media(min-width:961px){
  .page-body:has(>.p-home){display:flex;flex-direction:column}
  .p-home{flex:1;min-height:0}
  /* 当前节点/代理IP右侧空白减小（2026-12-22 用户）：右列内容短（节点名/IP/服务商左对齐），1.75fr 约502px 右半边空；改 1.18/1.32，980窗右列约409px（-93px），宽度匀给左列开关/模式/内核（内容两端对齐能填满），行对齐不变 */
  .p-home-cols{flex:1;min-height:0;display:grid;grid-template-columns:minmax(300px,1.18fr) minmax(0,1.32fr);grid-template-rows:minmax(0,1.15fr) minmax(0,.8fr) minmax(0,1.45fr);gap:10px;align-items:stretch}
  .p-home .p-left-col,.p-home .p-right-col{display:contents}
  .p-home .p-right-col>.p-card:nth-child(1){grid-column:1;grid-row:1;min-height:0;justify-content:space-evenly}
  .p-home .p-right-col>.p-card:nth-child(2){grid-column:1;grid-row:2;min-height:0;justify-content:space-evenly}
  .p-home .p-kernel-card{grid-column:1;grid-row:3;min-height:0;justify-content:space-evenly}
  .p-home .p-node-card{grid-column:2;grid-row:1/3;min-height:0}
  .p-home .p-ip-card{grid-column:2;grid-row:3;min-height:0;justify-content:space-evenly}
}

/* 六页系统性紧凑（2026-12-22 用户：6个菜单页都太大）：只收 padding/gap/字号/行高/按钮开关/列表行高，
   结构/颜色/延迟浅色/首页1.18+1.32列宽/IP与内核同行对齐全不变；980x660 与最小880x600 截图验证 */
body{font-size:14px;line-height:1.4}
.page-head{flex-basis:46px;padding:0 14px}
.page-head h1{font-size:18px}
.head-actions{gap:6px}
.head-icon{padding:4px}.head-icon .ui-icon{width:17px;height:17px}
.page-body{padding:6px 8px}
button{padding:5px 12px;font-size:13.5px;border-radius:7px}
.btn-group button:first-child{border-radius:7px 0 0 7px}.btn-group button:last-child{border-radius:0 7px 7px 0}
.btn-group.small button{padding:3px 10px;font-size:13px}
input{padding:6px 10px;font-size:13.5px;border-radius:7px}
select{padding:6px 10px;min-height:34px;font-size:13.5px;border-radius:7px}
.switch{width:42px;height:25px}.switch i{width:21px;height:21px}.switch.on i{transform:translateX(17px)}
.switch.big{width:50px;height:30px}.switch.big i{width:26px;height:26px}.switch.big.on i{transform:translateX(20px)}
.chip{font-size:11.5px;padding:1px 8px}
.mini{padding:2px 8px;font-size:12px}
.open-log-btn{padding:2px 8px;font-size:11.5px}
.kv,.switch-row,.setting-row,.sub-line,.tbl{font-size:13.5px}
.hint{font-size:13px}
.chk{font-size:13px;gap:3px}.chk input{width:14px;height:14px}
.search-row{gap:6px;margin:6px 8px 2px;min-height:32px}
.search-row input[type=text],.search-row>input{height:32px}
.log-level-select{min-height:32px;height:32px;padding:3px 6px}
.toggle-error{margin:4px 0;padding:8px 10px;font-size:12.5px;line-height:1.45}
.hidden-reason{margin:3px 8px 6px;padding:6px 10px;font-size:12px;line-height:1.45}
.delay{font-size:12px;padding:2px 7px}
.card{border-radius:12px}
.card-head{gap:9px;padding:6px 13px}.card-head h2{font-size:15px}
.icon-box{width:34px;height:34px;border-radius:10px}.icon-box .ui-icon{width:18px;height:18px}
.icon-btn{font-size:24px;padding:6px 10px;min-width:40px;min-height:36px}
.card-body{padding:12px;gap:6px}
.mode-btn{padding:7px 12px;font-size:13.5px;border-radius:10px}
.mode-row{gap:6px;padding:6px 0}
.tbl{margin:8px 0}.tbl th,.tbl td{padding:6px}
.node-box{padding:10px 12px;border-radius:10px}.field select{height:36px;font-size:14px}
/* 侧栏：宽176不变，内部收紧 */
.p-aside{padding:10px 8px 8px}
.p-aside .p-brand{gap:7px;padding:2px 4px 9px}
.p-aside .p-brand-icon,.p-aside .p-brand-icon img{width:30px;height:30px}
.p-aside .p-brand-text b{font-size:14.5px}
.p-aside nav button{gap:9px;margin:2px 0;padding:8px 10px;min-height:38px;border-radius:10px;font-size:15px}
.p-aside .menu-icon{width:20px}.p-aside .menu-icon .ui-icon{width:20px;height:20px}
.p-aside .menu-badge{font-size:11px;padding:0 7px}
/* 首页 */
.p-home{font-size:12.5px;gap:8px}
.p-home-cols{gap:8px}.p-home .p-left-col,.p-home .p-right-col{gap:8px}
.p-card{padding:8px 12px;gap:5px;border-radius:11px}
.p-home .p-card{padding:8px 11px;gap:5px}
.p-card-head{gap:7px;min-height:22px}.p-card-head h2,.p-home .p-card-head h2{font-size:13.5px}
.p-head-icon .ui-icon{width:16px;height:16px}
.p-link,.p-home .p-link{font-size:12.5px;padding:2px 3px}.p-link .ui-icon{width:14px;height:14px}
.p-conn,.p-home .p-conn{font-size:11.5px;padding:2px 8px;border-radius:6px}
.p-home .p-net-row{padding:4px 0;gap:9px}.p-home .p-net-row.last{padding-bottom:4px}
.p-home .p-net-text b{font-size:13.5px}.p-home .p-net-text small{font-size:11.5px}
.p-net-text{gap:1px}
.p-mode-seg{padding:3px;gap:3px;border-radius:9px}
.p-home .p-mode-seg button{padding:6px 2px;font-size:13px;border-radius:7px}
.p-mode-card{padding-bottom:8px}
.p-home .p-node-info{padding:5px 8px;gap:4px}
.p-node-name-row{gap:6px}
.p-flag{width:28px;height:28px;border-radius:8px;font-size:16px}
.p-home .p-node-name b{font-size:13.5px}
.p-node-name{gap:3px}
.p-home .p-tags i{font-size:9px;padding:1px 4px}
.green-text{font-size:11.5px}
.p-home .p-off-note{padding:4px 8px;font-size:11px}
.p-auto-wrap{padding:2px 2px 4px}
.p-home .p-auto-btn{min-height:38px;font-size:14px;padding:7px 12px;border-radius:10px}
.p-auto-chev{width:24px;height:24px}.p-auto-chev .ui-icon{width:14px;height:14px}
.p-auto-menu{max-height:380px;padding:3px}
.p-home .p-auto-item{min-height:36px;padding:7px 11px;font-size:13.5px;border-radius:8px}
.p-node-item{font-size:13px;padding:6px 8px}
.p-home .p-fastest-head{font-size:11px;padding:1px 8px}
.p-home .p-fastest-item{font-size:11.5px;padding:2px 8px}
.p-node-empty{padding:8px;font-size:13px}
.p-home .p-exit-info{font-size:12px;gap:3px}
.p-home .p-exit-ip{font-size:14px;gap:6px}.p-home .p-exit-ip i{font-size:10.5px;padding:1px 6px}
.p-ip-error,.p-home .p-ip-err{font-size:11.5px}
.p-home .p-kernel-name{font-size:15px}.p-kernel-name i{font-size:10.5px;padding:1px 6px}
.p-home .p-kernel-ver{font-size:12px;margin-top:-3px}
.p-kv{font-size:12px;gap:8px}.p-home .p-kv{padding:2px 0}
.p-mem-bar{height:6px}
.p-config-link{font-size:12.5px}.p-config-link .ui-icon{width:13px;height:13px}
.p-home .p-pill{font-size:11.5px;padding:2px 8px}
.p-copy{padding:1px 2px}.p-copy .ui-icon{width:13px;height:13px}
@media(min-width:961px){.p-home-cols{gap:8px}}
/* 节点页 */
.p-proto-count{font-size:12.5px}
.p-proto-note{font-size:12px;line-height:1.45}
.p-protos{gap:4px}.p-protos button{font-size:12px;padding:4px 7px;border-radius:7px}
.p-proto-num{font-size:10.5px;margin-left:4px}.p-proto-now{font-size:9.5px;margin-left:4px}
.p-proto-foot{font-size:12px;padding-top:6px}
.group{border-radius:12px;margin-bottom:8px;padding:6px 12px 10px}
.group-head{gap:8px;padding:6px 0}.group-head b{font-size:14.5px}
.group-now{font-size:12.5px}
.group .hidden-reason{margin:0 0 6px}
.nodes{grid-template-columns:repeat(auto-fill,minmax(200px,1fr));gap:6px}
.node{height:48px;border-radius:10px;padding:0 7px 0 10px;gap:6px}
.node.active{padding-left:7px}
.node-name{font-size:14px;line-height:1.3}.node-type{font-size:11px;margin-top:2px}
/* 订阅页 */
.import-row{gap:6px;margin:0 8px 2px;padding-top:6px;height:38px}
.import-row.name-row{height:32px}
.url-box input{height:32px;padding-right:30px}
.url-icon{padding:3px}.url-icon .ui-icon{width:15px;height:15px}
.import-btn{height:32px;padding:0 13px}
.p-sub-traffic-card{margin:6px 8px 2px;padding:9px 12px 8px;border-radius:11px}
.p-sub-traffic-head{font-size:12.5px}.p-sub-traffic-head b{font-size:14px}
.p-sub-traffic-stats{gap:10px;margin-top:6px}
.p-sub-traffic-stats span{font-size:11.5px}
.p-sub-traffic-stats b{font-size:15px;min-height:19px;margin-top:1px}
.p-sub-traffic-card .p-traffic-svg{height:52px}
.p-wave-now{font-size:12px;padding:1px 8px}
.p-traffic-foot{font-size:12px}.hl-speed{font-size:13.5px}.hl-peak{font-size:13px}
.p-sub-traffic-log{margin-top:3px;gap:8px;font-size:11.5px}
.p-sub-traffic-time{margin-top:4px;padding-top:4px;font-size:11.5px}
.sub-grid{gap:6px;padding:6px 2px 8px;margin:0 4px}
.sub-card{padding:8px 13px 9px}
.sub-card.selected{padding-left:10px}
.sub-head h2{font-size:16.5px;line-height:22px;width:calc(100% - 30px)}
.sub-head .drag{margin-left:-4px}.drag .ui-icon{width:14px;height:14px}
.sub-refresh{padding:2px}
.sub-line{height:22px;gap:12px}
.sub-data{font-size:13px;line-height:1.65;margin-top:1px}
.sub-card .sub-progress{margin:6px 0 1px}
.ctx-menu{width:188px;padding:5px;border-radius:10px}
.ctx-menu button{padding:7px 9px;font-size:13px;border-radius:7px}
.rename-box{padding:14px;gap:10px;border-radius:13px}
.rename-box input{height:34px;padding:0 10px;border-radius:8px}
/* 规则页 */
.rule-list{border-radius:12px;margin:6px 8px;padding:6px 12px;max-height:calc(100vh - 190px)}
.rule-row{gap:8px;min-height:36px;font-size:13px}
.rule-no{width:30px}.rule-type{width:118px}.rule-src{width:64px}
/* 日志页 */
.log-box{font-size:12.5px;line-height:1.55;max-height:calc(100vh - 205px)}
.log-lv{width:56px}
/* 设置页 */
.grid{gap:10px}
.setting-box{padding:6px 13px 9px;margin-bottom:10px}
.setting-box h3{font-size:15px;margin:6px 0 3px}
.setting-row{padding:4px 7px;border-radius:7px;gap:10px}
.chev{font-size:16px}.chev .ui-icon{width:14px;height:14px}
.port-edit{gap:5px}.port-edit input{width:88px;padding:4px 7px}
.p-port-row{font-size:13px;padding:3.5px 0}
.p-port-foot{font-size:12.5px;padding-top:7px}
.dot-blue,.dot-purple,.dot-green,.dot-orange{width:8px;height:8px}
/* 编辑器/确认框 */
.editor{border-radius:14px;padding:13px;gap:10px}
.code-wrap{font-size:12.5px;line-height:1.55;border-radius:10px}
.line-nos{padding:10px 7px}.code-hl{left:40px;padding:10px;min-width:calc(100% - 40px)}
.code-wrap textarea{padding:10px}
.confirm-box{border-radius:12px;padding:16px}
.confirm-box p{margin:0 0 12px;line-height:1.55;font-size:13.5px}
.confirm-btns{gap:8px}
/* 最小窗880：侧栏148，品牌/菜单再收一档，品牌名不超边框 */
@media(max-width:960px){
  .p-aside{padding:10px 7px 8px}
  .p-aside .p-brand{gap:6px;padding:2px 2px 9px}
  .p-aside .p-brand-icon,.p-aside .p-brand-icon img{width:26px;height:26px}
  .p-aside .p-brand-text b{font-size:12px}
  .p-aside nav button{gap:7px;padding:7px 8px;min-height:36px;font-size:14px;letter-spacing:.04em}
  .p-aside .menu-icon{width:19px}.p-aside .menu-icon .ui-icon{width:19px;height:19px}
  .page-head{padding:0 12px}
}

/* 最小窗首页两列（2026-12-23 用户：窗口缩到最小后一行一个，要一行 2 个排版）：
   880×600 最小窗仍保留两列——左列 系统代理/TUN + 代理模式 + 内核，右列 当前节点 + 代理 IP（与桌面 961+ 左右一致），
   卡片自然高度、整体纵向可滚动；961+ 桌面网格区不变 */
@media (min-width:760px) and (max-width:960px){
  .page-body:has(>.p-home){display:block;flex:1;min-height:0;overflow-y:auto;padding:6px 8px}
  .p-home{flex:none;height:auto}
  .p-home-cols{display:grid;grid-template-columns:minmax(0,1.05fr) minmax(0,1fr);gap:8px;align-items:start}
  .p-home .p-left-col,.p-home .p-right-col{display:flex;flex-direction:column;gap:8px;min-width:0;min-height:0}
  .p-home .p-left-col{order:2}.p-home .p-right-col{order:1}
  .p-home .p-left-col>.p-card,.p-home .p-right-col>.p-card{flex:none!important;min-height:auto!important;justify-content:flex-start}
  .p-home .p-node-grid,.p-home .p-node-info,.p-home .p-fastest,.p-home .p-exit-row{flex:none}
  .p-home .p-card{padding:8px 10px;gap:4px}
  .p-home .p-card-head h2{font-size:13.5px}
  .p-home .p-auto-btn{min-height:38px;font-size:14px;padding:6px 10px}
  .p-home .p-fastest-item{padding:2px 7px;font-size:12.5px}
  .p-home .p-net-row{padding:4px 0}
  .p-home .p-mode-seg button{padding:6px 2px;font-size:13px}
  .p-home .p-kv{font-size:12px;padding:2px 0}
  .p-home .p-node-info{padding:5px 8px;gap:4px}
  .p-home .p-flag{width:30px;height:30px;font-size:17px}
  .p-home .p-node-name b{font-size:14px}
}
</style>
