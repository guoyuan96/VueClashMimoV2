<!-- SettingsPage：模板自 App.vue 原样拆出（布局/文案/颜色/行为不变），状态与逻辑仍在 App.vue，经 props / v-model 传入；样式仍用 App.vue 全局 <style> -->
<template>
      <!-- 设置：照 Clash settings 两列网格，左系统/Clash、右基础/高级，分组标题+行式设置项 -->
      <section class="grid">
        <div>
          <div class="card setting-box">
            <h3>系统设置</h3>
            <div class="setting-row"><span>系统代理</span><button class="switch" :class="{on:running,pending:busy}" @click="toggle"><i></i></button></div>
            <div class="setting-row"><span>TUN 模式</span><button class="switch" :class="{on:tun,pending:busy}" @click="toggleTun"><i></i></button></div>
            <p v-if="toggleError" class="toggle-error">{{ toggleError }}</p>
            <div class="setting-row clickable" @click="scanLeftovers"><span>旧版代理残留诊断（只读扫描）</span><span class="chev">仅诊断，不自动清理 <Icon name="chevRight"/></span></div>
            <div v-if="leftoverMsg" class="setting-row"><span>{{ leftoverMsg }}</span></div>
            <template v-if="leftoverChecked && leftoverItems.length">
              <div v-for="it in leftoverItems" :key="it.service" class="setting-row"><span>{{ it.service }}</span><b>{{ (it.protocols || []).join(' / ') }}</b></div>
              <div class="setting-row"><span>确认清理以上服务中仍指向本软件的旧版协议（不碰其他软件写入的值）</span><button @click="cleanLeftovers">确认清理</button></div>
            </template>
            <div class="setting-row"><span>开机自启</span><button class="switch" :class="{on:autostart}" @click="autostart=!autostart; saveSettings()"><i></i></button></div>
            <div class="setting-row"><span>终端注入</span><b>{{ running ? '已注入（新开终端走规则）' : '未注入' }}</b></div>
          </div>
          <div class="card setting-box">
            <h3>代理设置</h3>
            <div class="setting-row"><span>代理模式</span>
              <div class="btn-group small">
                <button v-for="m in modeList" :key="m[0]" :class="{contained:mode===m[0]}" @click="setMode(m[0])">{{ m[1] }}</button>
              </div></div>
            <div class="setting-row"><span>端口</span>
              <span class="port-edit"><input type="number" v-model.number="port"><button @click="saveSettings">保存</button></span></div>
            <div class="setting-row clickable" @click="call('geo-update')"><span>更新 GeoData</span><span class="chev"><Icon name="chevRight"/></span></div>
            <div v-if="forcedApps.length" class="setting-row"><span>强制代理应用</span><b>{{ forcedApps.map(x=>x.process).filter((v,i,a)=>a.indexOf(v)===i).join('、') }}</b></div>
            <div class="setting-row"><span>DNS 覆写</span><span class="port-edit"><input v-model="dnsOverride" placeholder="https://223.5.5.5/dns-query" style="width:220px"><button @click="saveDns">保存</button></span></div>
            <div class="setting-row"><span>IPv6</span><button class="switch" :class="{on:ipv6}" @click="ipv6=!ipv6; saveDns()"><i></i></button></div>
            <div class="setting-row"><span>日志等级</span><select v-model="logLevel" @change="saveLogLevel"><option value="debug">debug</option><option value="info">info</option><option value="warning">warning</option><option value="error">error</option></select></div>
            <div class="setting-row clickable" @click="call('open-log-dir')"><span>打开日志目录</span><span class="chev"><Icon name="chevRight"/></span></div>
          </div>
        </div>
        <div>
          <div class="card setting-box">
            <h3>内核 / 技术栈</h3>
            <div class="setting-row"><span>软件版本</span><b>v{{ appVersion }}</b></div>
            <div class="setting-row"><span>检查更新</span><span><button :disabled="updateChecking" @click="checkUpdate">{{ updateChecking ? '检查中…' : '检查更新' }}</button><button v-if="updateUrl" @click="openUpdateDownload">打开下载</button></span></div>
            <div v-if="updateMsg" class="setting-row"><span></span><span>{{ updateMsg }}</span></div>
            <div class="setting-row"><span>代理内核</span><b>mihomo {{ version }}</b></div>
            <div class="setting-row"><span>界面</span><b>Tauri 2 + Rust + Vue 3 + Vite 6</b></div>
            <div class="setting-row"><span>打包</span><b>Tauri CLI（V2）</b></div>
            <div class="setting-row"><span>配置解析</span><b>yaml</b></div>
            <div class="setting-row"><span>规则/DNS</span><b>fake-ip · 国内 DoH · GeoIP/GeoSite</b></div>
            <div class="setting-row clickable" @click="openKernelConfig"><span>内核配置文件 config.yaml</span><span class="chev">点开修改 <Icon name="chevRight"/></span></div>
          </div>
          <div class="p-card">
            <div class="p-card-head"><span class="p-head-icon"><Icon name="mode"/></span><h2>端口监听</h2><span class="p-head-spacer"></span><button class="p-link" @click="copyPort">全部复制</button></div>
            <div class="p-port-row"><span><i class="dot-blue"></i>混合端口 Mixed</span><b>{{ port }}<button class="p-copy" title="复制" @click="copyText(String(port))"><Icon name="copy"/></button></b></div>
            <div class="p-port-row"><span><i class="dot-purple"></i>HTTP</span><b>{{ port }}<button class="p-copy" title="复制" @click="copyText(String(port))"><Icon name="copy"/></button></b></div>
            <div class="p-port-row"><span><i class="dot-green"></i>SOCKS5</span><b>{{ port }}<button class="p-copy" title="复制" @click="copyText(String(port))"><Icon name="copy"/></button></b></div>
            <div class="p-port-row"><span><i class="dot-orange"></i>TUN 网卡</span><b>{{ tun ? '已开启' : '未开启' }}</b></div>
            <div class="p-port-foot"><span>监听地址　{{ allowLan ? '0.0.0.0' : '127.0.0.1' }}</span><i>{{ allowLan ? '局域网' : '仅本机' }}</i></div>
          </div>
        </div>
      </section>
</template>
<script setup>
import Icon from './Icon.vue'
defineProps(['running', 'busy', 'toggle', 'tun', 'toggleTun', 'toggleError', 'saveSettings', 'modeList', 'mode', 'setMode', 'call', 'forcedApps', 'saveDns', 'saveLogLevel', 'appVersion', 'updateChecking', 'checkUpdate', 'updateUrl', 'openUpdateDownload', 'updateMsg', 'version', 'openKernelConfig', 'copyPort', 'copyText', 'allowLan', 'leftoverItems', 'leftoverChecked', 'leftoverMsg', 'scanLeftovers', 'cleanLeftovers'])
const autostart = defineModel('autostart')
const port = defineModel('port')
const dnsOverride = defineModel('dnsOverride')
const ipv6 = defineModel('ipv6')
const logLevel = defineModel('logLevel')
</script>
