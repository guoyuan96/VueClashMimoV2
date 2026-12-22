<!-- NodesPage：模板自 App.vue 原样拆出（布局/文案/颜色/行为不变），状态与逻辑仍在 App.vue，经 props / v-model 传入；样式仍用 App.vue 全局 <style> -->
<template>
            <!-- 代理照 Clash proxies：页头模式按钮组，分组一行头（组名/当前节点/延迟测试/折叠）+ 节点小卡网格；只显示订阅分组 -->
      <section>
        <div class="p-card" style="margin-bottom:6px">
          <div class="p-card-head"><span class="p-head-icon"><Icon name="code"/></span><h2>节点协议</h2><span class="p-head-spacer"></span><span class="p-proto-count">订阅 {{ subProtocolKinds }} 种 · 支持 {{ protocols.length }} 种</span></div>
          <div class="p-proto-note">订阅决定协议，内核按它跟节点服务器说话；高亮=当前节点，数字=订阅节点数。</div>
          <div class="p-protos">
            <button v-for="pr in protocols" :key="pr.type" :class="{active:currentProtocol===pr.type, absent:!subProtocolCounts[pr.type]}" :title="'点击复制 ' + pr.label + ' 配置模板'" @click="copyProtocol(pr)">{{ pr.label }}<span v-if="currentProtocol===pr.type" class="p-proto-now">当前</span><span class="p-proto-num">{{ subProtocolCounts[pr.type] ? subProtocolCounts[pr.type] + ' 个' : '订阅无' }}</span></button>
          </div>
          <div class="p-proto-foot"><template v-if="copiedProto"><Icon name="check"/> 已复制 {{ copiedProto }} 配置模板</template><template v-else>点击协议复制配置模板</template></div>
        </div>
        <div class="search-row"><input v-model="nodeSearch" placeholder="过滤搜索（支持 delay<300）"><span class="hint">延迟低在前</span><span class="hint">{{ pageHidden.visible }} 个可用节点</span><span v-if="pageHidden.hidden" class="hint hidden-hint">{{ hiddenSummary(pageHidden) }}</span></div>
        <p v-if="!proxyGroups.length" class="hint">还没有订阅节点，先去订阅页导入。</p>
        <p v-else-if="pageHidden.allHidden" class="hidden-reason">{{ allHiddenReason(pageHidden) }}</p>
        <p v-else-if="nodeSearch.trim() && !pageHidden.total" class="hint">没有符合搜索的节点，清空搜索再看。</p>
        <div v-for="g in proxyGroups" :key="g.name" class="group">
          <div class="group-head" @click="collapsed[g.name]=!collapsed[g.name]">
            <b><span class="grp-chev" :class="{open:!collapsed[g.name]}"><Icon name="chevRight"/></span> {{ g.name }}</b>
            <span class="hint">{{ usableCount(g) }} 个可用</span><span v-if="groupHidden(g).hidden" class="hint hidden-hint">{{ hiddenSummary(groupHidden(g)) }}</span><span class="group-now" :title="displayNode(g.now)">{{ nodeLabel(g.now) }}{{ delays[g.now] ? ' · ' + delays[g.now] + 'ms' : '' }}</span>
            <button :disabled="testing.size>0" @click.stop="testDelay(g.name)">{{ testing.size ? 'test…' : '延迟测试' }}</button>
          </div>
          <p v-if="!collapsed[g.name] && groupHidden(g).allHidden" class="hidden-reason">{{ allHiddenReason(groupHidden(g)) }}</p>
          <div v-if="!collapsed[g.name]" class="nodes">
            <button v-for="n in visibleNodes(g)" :key="n" class="node" :class="{active:isActiveNode(g,n)}" @click="select(g.name,n)">
              <span class="node-main"><span class="node-name" :title="displayNode(n)">{{ nodeLabel(n) }}</span><span class="node-type">{{ nodeTypes[n] || '' }}</span></span>
              <span v-if="testing.has(n)" class="delay testing">test…</span>
              <span v-else class="delay" :class="effDelay(n) ? delayClass(effDelay(n)) : 'untested'">{{ effDelay(n) ? effDelay(n)+"ms" : "未测" }}</span>
            </button>
          </div>
        </div>
      </section>
</template>
<script setup>
import Icon from './Icon.vue'
import { hiddenSummary, allHiddenReason } from '../node-visibility.js'
defineProps(['protocols', 'subProtocolKinds', 'subProtocolCounts', 'currentProtocol', 'copyProtocol', 'copiedProto', 'pageHidden', 'proxyGroups', 'collapsed', 'usableCount', 'groupHidden', 'displayNode', 'nodeLabel', 'delays', 'testing', 'testDelay', 'visibleNodes', 'isActiveNode', 'select', 'nodeTypes', 'effDelay', 'delayClass'])
const nodeSearch = defineModel('nodeSearch')
</script>
