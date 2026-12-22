<!-- ConfirmDialog：模板自 App.vue 原样拆出（布局/文案/颜色/行为不变），状态与逻辑仍在 App.vue，经 props / v-model 传入；样式仍用 App.vue 全局 <style> -->
<template>
  <div v-if="confirmBox" class="confirm-mask"><div class="confirm-box"><p>{{ confirmBox.text }}</p><div class="confirm-btns"><button @click="confirmBox.resolve(false); confirmBox=null">取消</button><button class="contained" @click="confirmBox.resolve(true); confirmBox=null">确定</button></div></div></div>
</template>
<script setup>
const confirmBox = defineModel('confirmBox')
</script>
