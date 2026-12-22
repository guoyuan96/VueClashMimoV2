<!-- LogsPage：模板自 App.vue 原样拆出（布局/文案/颜色/行为不变），状态与逻辑仍在 App.vue，经 props / v-model 传入；样式仍用 App.vue 全局 <style> -->
<template>
      <!-- 日志照 Clash logs 页：等级下拉（全部/debug/info/警告/错误）+ 搜索框（正则/区分大小写）+ 暂停/排序/清空 -->
      <section>
        <div class="search-row">
          <select v-model="logFilter" class="log-level-select">
            <option value="all">全部</option><option value="debug">debug</option><option value="info">info</option>
            <option value="warning">警告</option><option value="error">错误</option>
          </select>
          <input v-model="logSearch" placeholder="搜索日志">
          <label class="chk"><input type="checkbox" v-model="logRegex">正则</label>
          <label class="chk"><input type="checkbox" v-model="logCase">区分大小写</label>
          <button @click="logPaused=!logPaused">{{ logPaused ? '继续' : '暂停' }}</button>
          <button @click="logDesc=!logDesc">{{ logDesc ? '最新在上' : '最旧在上' }}</button>
          <button @click="clearLogs">清空</button>
          <button @click="loadLogs">刷新</button>
        </div>
        <div class="kv" style="margin:3px 8px"><span>V2 core.log（内核全级别：debug/info/警告/错误）</span><b>{{ paths?.dataDir || '~/Library/Application Support/VueClashMimoV2' }}/logs/core.log</b></div>
        <div class="kv" style="margin:3px 8px"><span>V2 error.log（只记错误，找错误看这个）</span><b>{{ paths?.errorLog || '~/Library/Application Support/VueClashMimoV2/logs/error.log' }}</b></div>
        <div class="kv" style="margin:3px 8px"><span>V2 traffic.log（流量，每小时整点追加上一小时）</span><b>{{ trafficLogPath }}</b></div>
        <div class="kv" style="margin:3px 8px"><span>错误 / 警告 / info / debug</span><b>{{ logCounts.error||0 }} / {{ logCounts.warning||0 }} / {{ logCounts.info||0 }} / {{ logCounts.debug||0 }} · 显示 {{ filteredLogs.length }} 条</b></div>
        <div class="log-box">
          <div v-for="(l,i) in filteredLogs" :key="i" class="log-line" :class="l.level"><span class="log-lv">{{ l.level }}</span>{{ l.line }}</div>
          <small v-if="!filteredLogs.length">没有匹配的日志。</small>
        </div>
      </section>
</template>
<script setup>
defineProps(['clearLogs', 'loadLogs', 'paths', 'trafficLogPath', 'logCounts', 'filteredLogs'])
const logFilter = defineModel('logFilter')
const logSearch = defineModel('logSearch')
const logRegex = defineModel('logRegex')
const logCase = defineModel('logCase')
const logPaused = defineModel('logPaused')
const logDesc = defineModel('logDesc')
</script>
