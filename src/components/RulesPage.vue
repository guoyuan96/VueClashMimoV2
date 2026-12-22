<!-- RulesPage：模板自 App.vue 原样拆出（布局/文案/颜色/行为不变），状态与逻辑仍在 App.vue，经 props / v-model 传入；样式仍用 App.vue 全局 <style> -->
<template>
      <!-- 规则照 Clash rules 页：搜索行 + 全量列表（行号/类型/内容/目标/来源），每条可删 -->
      <section>
        <div class="search-row">
          <input v-model="ruleSearch" placeholder="搜索规则">
          <label class="chk"><input type="checkbox" v-model="ruleRegex">正则</label>
          <label class="chk"><input type="checkbox" v-model="ruleCase">区分大小写</label>
          <span class="hint">共 {{ rulesInfo?.total || 0 }} 条（订阅自带 {{ rulesInfo?.subscription || 0 }} 条，本软件内置/强制 {{ (rulesInfo?.total || 0) - (rulesInfo?.subscription || 0) }} 条）· 显示 {{ filteredRules.length }} 条</span>
        </div>
        <div class="search-row">
          <input v-model="newRule" placeholder="加规则，如 DOMAIN-SUFFIX,example.com,PROXY" style="flex:1;min-width:260px" @keyup.enter="addRule">
          <button class="contained import-btn" @click="addRule">添加规则</button>
          <button class="open-log-btn" @click="restoreRules">恢复已删规则</button>
        </div>
        <div class="kv" style="margin:3px 8px"><span>走代理 / 直连 / 拒绝</span><b>{{ rulesInfo?.byTarget?.PROXY || 0 }} / {{ rulesInfo?.byTarget?.DIRECT || 0 }} / {{ rulesInfo?.byTarget?.REJECT || 0 }}</b></div>
        <div class="rule-list">
          <div v-for="r in filteredRules" :key="r.index + r.rule" class="rule-row">
            <span class="rule-no">{{ r.index }}</span>
            <span class="rule-type">{{ r.type }}</span>
            <span class="rule-payload" :title="r.rule">{{ r.payload || r.rule }}</span>
            <span class="chip" :class="r.target==='PROXY'?'yes':r.target==='DIRECT'?'pending':'no'">{{ r.target }}</span>
            <span class="rule-src">{{ r.source }}</span>
            <button class="open-log-btn" title="删除这条规则" @click="delRule(r.rule)">删除</button>

          </div>
          <small v-if="!filteredRules.length" class="hint">没有匹配的规则。</small>
        </div>
      </section>
</template>
<script setup>
defineProps(['rulesInfo', 'filteredRules', 'addRule', 'delRule', 'restoreRules'])
const ruleSearch = defineModel('ruleSearch')
const ruleRegex = defineModel('ruleRegex')
const ruleCase = defineModel('ruleCase')
const newRule = defineModel('newRule')
</script>
