<!-- HomePage：模板自 App.vue 原样拆出（布局/文案/颜色/行为不变），状态与逻辑仍在 App.vue，经 props / v-model 传入；样式仍用 App.vue 全局 <style> -->
<template>
            <section class="p-home">
        <div class="p-home-cols">
          <div class="p-left-col">
          <!-- 右列：当前节点 + 代理 IP -->
          <div class="p-card p-node-card">
            <div class="p-card-head p-node-head">
              
              <h2>当前节点</h2>
              <span class="p-conn" :class="running ? 'on' : 'off'">● {{ switching ? '切换中…' : running ? '已连接' : '未连接' }}<template v-if="running">　{{ coreUptime }}</template></span>
              <span class="p-head-spacer"></span>
              <button class="p-link" :disabled="busy" @click="testCurrentNode"><Icon name="gauge"/> 测速</button>
            </div>
            <div v-if="!running && !tun && !proxyOther && proxyState === 'yielded'" class="p-off-note conflict-on">本软件已让出 · 系统代理未由本软件接管，等待手动点击开启</div>
            <div v-else-if="!running && !tun && !proxyOther" class="p-off-note">系统代理未开启 · 当前流量没有走这个节点；延迟是上次测速记录</div>
            <div v-else-if="!running && !tun && proxyOther" class="p-off-note conflict-on">系统代理正由其他代理软件占用（{{ proxyOther }}）· 本软件与它互斥未抢占，要用本软件请先关闭对方</div>
            <div v-else-if="!running && tun" class="p-off-note tun-on">系统代理未开启，但 TUN 已开启 · 流量经虚拟网卡走这个节点</div>
            <div class="p-proxy-state" :class="'st-' + proxyState">
              <span>当前主用服务：<b>{{ activeService || '无法识别' }}</b></span>
              <span>系统代理归属：<b>{{ proxyOwnerText }}</b></span>
              <span>V2 状态：<b>{{ proxyStateText }}</b></span>
            </div>
            <div v-if="externalReleased && proxyState === 'yielded'" class="p-proxy-tip manual">外部代理已释放，V2 未自动恢复，请手动点击开启。</div>
            <div v-else-if="manualRequired && proxyState === 'yielded'" class="p-proxy-tip manual">已让出：请手动点击「系统代理」开关重新检查并开启。</div>
            <div v-else-if="proxyState === 'failed' && proxyError" class="p-proxy-tip fail">{{ proxyError }}</div>
            <div class="p-node-grid">
              <div class="p-node-info">
                <div class="p-node-name-row">
                  <span class="p-flag">{{ flagText }}</span>
                  <span class="p-node-name"><span class="p-node-title node-swap" :key="currentNode"><b :title="displayNode(currentNode)">{{ displayNode(currentNode) ? cleanNodeName(currentNode) : '全球智能' }}</b><button class="delay p-node-delay" :class="testing.has(currentNode) ? 'testing' : delayClass(delayMs)" title="测速当前节点" @click="testCurrentNode">{{ testing.has(currentNode) ? 'test…' : (delayMs ? delayMs + 'ms' : 'Timeout') }}</button></span>
                    <span class="p-tags"><i class="blue">{{ (nodeDetail?.type || nodeTypes[currentNode] || 'Http').toUpperCase() }}</i><i v-if="nodeDetail?.reality">REALITY</i><i v-else-if="nodeDetail?.network">{{ nodeDetail.network.toUpperCase() }}</i><i v-if="delayMs && delayMs<=300" class="green-text">● 优选节点</i></span>
                  </span>
                </div>
                <div class="p-fastest">
                  <div class="p-auto-wrap">
                    <button class="p-auto-btn" :class="{open:autoMenuOpen}" @click.stop="autoMenuOpen=!autoMenuOpen">自动选择<span class="p-auto-chev"><Icon name="chevDown"/></span></button>
                    <div v-if="autoMenuOpen" class="p-auto-menu" @click.stop>
                      <button v-for="n in autoSelectNodes" :key="n" class="p-node-item p-auto-item" :class="{active:currentNode===n}" @click="pickAutoNode(n)">
                        <span class="p-node-item-name" :title="displayNode(n)">{{ nodeLabel(n) }}<small v-if="currentNode===n" class="p-node-item-group">当前</small></span>
                        <span v-if="testing.has(n)" class="delay testing">test…</span>
                        <span v-else class="delay" :class="delayClass(delays[n])">{{ delays[n] ? delays[n] + 'ms' : '未测' }}</span>
                      </button>
                      <div v-if="!autoSelectNodes.length" class="p-node-empty">暂无节点，先导入订阅</div>
                    </div>
                  </div>
                  <div v-for="n in homeFastestNodes" :key="n" class="p-node-item p-fastest-item" :class="{active:currentNode===n}">
                    <span class="p-node-item-name" :title="displayNode(n)">{{ nodeLabel(n) }}<small v-if="currentNode===n" class="p-node-item-group">当前</small></span>
                    <span v-if="testing.has(n)" class="delay testing">test…</span>
                    <span v-else class="delay" :class="delayClass(delays[n])">{{ delays[n] ? delays[n] + 'ms' : '未测' }}</span>
                  </div>
                  <div v-if="!homeFastestNodes.length" class="p-node-empty">暂无节点，先导入订阅</div>
                </div>
              </div>
            </div>
          </div>

          <div class="p-card p-ip-card">
            <div class="p-card-head"><span class="p-head-icon"><Icon name="globe"/></span><h2>代理 IP</h2><span class="p-head-spacer"></span><button class="p-link" :disabled="ipLoading" title="经当前节点重新查询代理 IP" @click="loadIpInfo(true)"><svg v-if="ipLoading" class="refresh-icon spin" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M21 12a9 9 0 1 1-2.64-6.36"/><path d="M21 3v6h-6"/></svg><svg v-else class="refresh-icon" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M21 12a9 9 0 1 1-2.64-6.36"/><path d="M21 3v6h-6"/></svg> {{ ipLoading ? '查询中…' : '刷新' }}</button><button class="p-copy" title="复制" @click="copyText(ipInfo?.ip || '')"><Icon name="copy"/></button></div>
            <div class="p-exit-row">
              <div class="p-exit-info">
                <div class="p-exit-ip node-swap" :key="ipInfo?.ip || ''">{{ ipInfo?.ip || (ipLoading ? '查询中…' : '') }}<i v-if="ipInfo?.ip">IPv4</i></div>
                <div v-if="!ipInfo?.ip && ipError" class="p-ip-error">{{ ipError }}</div>
                <div>{{ [ipInfo?.city, ipInfo?.country].filter(Boolean).join(', ') }}</div>
                <div v-if="ipPlaceCn">{{ ipPlaceCn }}</div>
                <div v-if="ipInfo?.provider" class="p-provider">服务商：{{ ipInfo.provider }}</div>
              </div>
            </div>
          </div>
          </div>
          <!-- 左列：网络设置 + 代理模式 + 内核 -->
          <div class="p-right-col">
            <div class="p-card">
              <div class="p-net-row"><span class="p-net-text"><b>系统代理</b><small>开机自动接管系统代理</small></span><button class="switch" :class="{on:running,pending:busy}" @click="toggle"><i></i></button></div>
              <div class="p-net-row last"><span class="p-net-text"><b>TUN 模式</b><small>虚拟网卡 · 全局接管流量</small></span><button class="switch" :class="{on:tun,pending:busy}" @click="toggleTun"><i></i></button></div>
              <p v-if="toggleError" class="toggle-error">{{ toggleError }}</p>
            </div>
            <div class="p-card p-mode-card">
              <div class="p-card-head"><h2>代理模式</h2></div>
              <div class="p-mode-seg">
                <button v-for="m in modeTiles" :key="m[0]" :class="{active:mode===m[0]}" @click="setMode(m[0])">{{ m[1] }}</button>
              </div>
            </div>
          <div class="p-card p-kernel-card">
            <div class="p-card-head"><span class="p-head-icon"><Icon name="kernel"/></span><h2>内核</h2><span class="p-head-spacer"></span><span class="p-pill" :class="coreRunning?'green':'grey'">● {{ coreRunning ? '运行中' : '未运行' }}</span></div>
            <div class="p-kernel-name">Mihomo <i>Meta</i></div>
            <div class="p-kernel-ver">{{ version }}　{{ coreRunning ? '正常运行' : '未运行' }}</div>
            <div class="p-kv"><span>状态</span><b class="green-text">{{ coreRunning ? '● 正常运行' : '● 未运行' }}</b></div>
            <div class="p-kv"><span>运行时长</span><b>{{ coreUptime }}</b></div>
            <div class="p-kv"><span>规则数量</span><span class="p-mem-bar"><i :style="{width: Math.min(100,(rulesInfo?.total||0)/3) + '%'}"></i></span><b>{{ rulesInfo?.total || 0 }}</b></div>
            <div class="p-kv"><span>配置文件</span><button class="p-config-link" title="点开修改，保存后热更新" @click="openKernelConfig"><Icon name="file"/> config.yaml <Icon name="chevRight"/></button></div>
          </div>
          </div>
        </div>
      </section>
</template>
<script setup>
import { computed } from 'vue'
import Icon from './Icon.vue'
const props = defineProps(['running', 'switching', 'coreUptime', 'busy', 'testCurrentNode', 'tun', 'flagText', 'currentNode', 'displayNode', 'cleanNodeName', 'testing', 'delayClass', 'delayMs', 'nodeDetail', 'nodeTypes', 'autoSelectNodes', 'pickAutoNode', 'nodeLabel', 'delays', 'homeFastestNodes', 'ipLoading', 'loadIpInfo', 'copyText', 'ipInfo', 'ipError', 'ipPlaceCn', 'toggle', 'toggleTun', 'toggleError', 'proxyOther', 'activeService', 'proxyOwner', 'proxyState', 'proxyError', 'externalReleased', 'manualRequired', 'modeTiles', 'mode', 'setMode', 'coreRunning', 'version', 'rulesInfo', 'openKernelConfig'])
// 只展示后端下发的状态文案，不在前端判断代理所有权/互斥
const proxyOwnerText = computed(() => ({ ours: '本软件', off: '未启用', other: (props.proxyOther || '其他代理软件'), unknown: '未知（无法识别主用服务）' }[props.proxyOwner] || '未知'))
const proxyStateText = computed(() => ({ off: '已关闭', starting: '启动中', active: '已接管', yielded: '已让出', failed: '失败' }[props.proxyState] || '未知'))
const autoMenuOpen = defineModel('autoMenuOpen')
</script>
