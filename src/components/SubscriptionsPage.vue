<!-- SubscriptionsPage：模板自 App.vue 原样拆出（布局/文案/颜色/行为不变），状态与逻辑仍在 App.vue，经 props / v-model 传入；样式仍用 App.vue 全局 <style> -->
<template>
      <!-- 订阅：1:1 照 Clash profiles.tsx + profile-item/profile-box（导入行高36、卡网格gap8、卡padding 8px 16px圆角8、标题18/600行高26、选中左侧3px主色条+标题主色、右上刷新图标、两行26px信息+底部进度条） -->
      <section>
        <div class="import-row">
          <div class="url-box">
            <input v-model="subUrl" placeholder="订阅链接" @keydown.enter="importSub">
            <button v-if="!subUrl" class="url-icon" title="粘贴" @click="pasteSub"><Icon name="paste"/></button>
            <button v-else class="url-icon" title="清空" @click="subUrl=''"><Icon name="x"/></button>
          </div>
          <button class="contained import-btn" :disabled="busy || !subUrl" @click="importSub">导入</button>
          <button class="contained import-btn" :disabled="busy" @click="showName=!showName">新建</button>
        </div>
        <div v-if="showName" class="import-row name-row">
          <input v-model="subName" placeholder="名字（可不填，填了再点导入）">
        </div>
        <div class="p-sub-traffic-card" aria-label="下载流量">
          <div class="p-sub-traffic-head"><span>下载流量</span><b>今日 {{ todayDownText }}</b></div>
          <div class="p-sub-traffic-stats">
            <div><span>今日下载</span><b class="hl-today">{{ todayDownText }}</b></div>
            <div><span>昨日下载</span><b class="hl-yesterday">{{ yesterdayDownText }}</b></div>
            <div><span>本小时</span><b class="hl-hour">{{ hourDownText }}</b></div>
            <div><span>内核累计</span><b class="hl-total">{{ downTotalText }}</b></div>
          </div>
          <div class="p-wave"><svg class="p-traffic-svg" viewBox="0 0 600 90" preserveAspectRatio="none" aria-hidden="true"><line class="p-wave-grid" x1="0" y1="6" x2="600" y2="6"/><line class="p-wave-grid" x1="0" y1="46" x2="600" y2="46"/><line class="p-wave-grid" x1="0" y1="86" x2="600" y2="86"/><polygon class="p-down-area" :points="downAreaPoints"/><polyline class="p-down-line" :points="downLinePoints"/></svg><span class="p-wave-scale top">{{ downPeakMBs }} MB/s</span><span class="p-wave-scale mid">{{ downHalfMBs }} MB/s</span><span class="p-wave-scale bot">0</span><span class="p-wave-now" :class="downSpeedClass">↓ {{ downMBs }} MB/s</span></div>
          <div class="p-traffic-foot"><span>当前下载速度 <b class="hl-speed" :class="downSpeedClass">{{ downMBs }} MB/s</b></span><span>峰值 <b class="hl-peak">{{ downPeakMBs }} MB/s</b></span></div>
          <div class="p-sub-traffic-log" :title="trafficLogPath"><span>traffic.log {{ trafficLogSizeText || '0.00 MB' }} · {{ trafficLogTimeText }}</span><button class="open-log-btn" @click="openTrafficLog">打开日志</button></div>
          <div class="p-sub-traffic-time">{{ nowText }}</div>
        </div>
        <div class="sub-grid">
          <div class="sub-card" :class="{selected:s.id===currentSubId}" v-for="(s,idx) in subs" :key="s.id" draggable="true" @dragstart="dragIdx=idx" @dragover.prevent @drop="dropSub(idx)" @click="s.id!==currentSubId && subAction('switch-sub', s.id)" @contextmenu.prevent.stop="openSubMenu($event, s)">
            <div class="sub-head">
              <span class="drag" title="拖动排序"><Icon name="drag"/></span>
              <h2 :title="s.name">{{ s.name }}</h2>
              <button class="sub-refresh" :disabled="busy" title="刷新" @click.stop="subAction('refresh-sub', s.id)"><svg class="refresh-icon" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M21 12a9 9 0 1 1-2.64-6.36"/><path d="M21 3v6h-6"/></svg></button>
            </div>
            <div class="sub-line"><span>{{ s.count }} 个节点</span><span class="sub-types" v-if="s.types">{{ fmtTypes(s.types) }}</span></div>
            <div class="sub-data">
              <div class="sub-data-row"><span>来自：</span><span class="sub-url" :title="subUrls[s.id] || ''">{{ subUrls[s.id] || 0 }}</span></div>
              <div class="sub-data-row"><span>更新时间：</span><span>{{ s.updated || 0 }}</span></div>
              <div class="sub-data-row"><span>已使用/总量：</span><span>{{ fmtGB(s.used) }}/{{ fmtGB(s.total) }}</span></div>
              <div class="sub-data-row"><span>到期时间：</span><span>{{ fmtExpire(s.expire) || 0 }}</span></div>
            </div>
            <div class="progress sub-progress" :style="{opacity:s.total?1:0}"><i :style="{width: pct(s) + '%'}"></i></div>
          </div>
        </div>
        <p class="hint" v-if="!subs.length">还没有订阅，粘贴链接导入。</p>
        <div v-if="subMenu" class="ctx-mask" @click="subMenu=null" @contextmenu.prevent="subMenu=null">
          <div class="ctx-menu" :style="{left:subMenu.x+'px',top:subMenu.y+'px'}" @click.stop>
            <button v-if="subMenu.s.id!==currentSubId" @click="ctxAction('switch-sub')">切换到此订阅</button>
            <button @click="ctxAction('refresh-sub')">更新订阅</button>
            <button @click="ctxRename">修改名称</button>
            <button @click="ctxNodes">查看节点</button>
            <button @click="ctxEditProfile">编辑配置文件</button>
            <button @click="ctxCopyUrl">复制订阅链接</button>
            <div class="ctx-sep"></div>
            <button class="ctx-danger" @click="ctxAction('delete-sub')">删除订阅</button>
          </div>
        </div>
        <div v-if="renameSub" class="modal-mask"><div class="rename-box">
          <b>修改订阅名称</b>
          <input v-model="renameText" @keydown.enter="saveRename">
          <div class="rename-foot"><button @click="renameSub=null">取消</button><button class="contained" :disabled="!renameText.trim()" @click="saveRename">保存</button></div>
        </div></div>
      </section>
</template>
<script setup>
import Icon from './Icon.vue'
defineProps(['busy', 'pasteSub', 'importSub', 'todayDownText', 'yesterdayDownText', 'hourDownText', 'downTotalText', 'downAreaPoints', 'downLinePoints', 'downPeakMBs', 'downHalfMBs', 'downSpeedClass', 'downMBs', 'trafficLogPath', 'trafficLogSizeText', 'trafficLogTimeText', 'openTrafficLog', 'nowText', 'subs', 'currentSubId', 'dropSub', 'subAction', 'openSubMenu', 'fmtTypes', 'subUrls', 'fmtGB', 'fmtExpire', 'pct', 'ctxAction', 'ctxRename', 'ctxNodes', 'ctxEditProfile', 'ctxCopyUrl', 'saveRename'])
const subUrl = defineModel('subUrl')
const subName = defineModel('subName')
const showName = defineModel('showName')
const dragIdx = defineModel('dragIdx')
const subMenu = defineModel('subMenu')
const renameSub = defineModel('renameSub')
const renameText = defineModel('renameText')
</script>
