// 全站小图标统一内联 SVG：24 viewBox、stroke currentColor、线宽 1.8、圆头圆角；尺寸/颜色由 CSS 控制，hover 不变白。品牌 logo 仍用 cat.png（用户批准的 猫图标，桌面图标同图），不在此列。
<template>
<svg class="ui-icon" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true" v-html="ICON_PATHS[name] || ''"></svg>
</template>
<script setup>
defineProps({ name: { type: String, required: true } })
const ICON_PATHS = {
  home: '<path d="M4 11.2 12 4l8 7.2"/><path d="M6.2 9.6V20h11.6V9.6"/><path d="M9.8 20v-5h4.4v5"/>',
  nodes: '<circle cx="6" cy="6" r="2.6"/><circle cx="18" cy="7" r="2.6"/><circle cx="12" cy="18" r="2.6"/><path d="M8.3 7.2 15.5 7M7.3 8.4l3.2 7M16.7 9.3l-3.2 6.2"/>',
  sub: '<path d="m12 3.5 8.5 4.7L12 12.9 3.5 8.2z"/><path d="m4.3 12.8 7.7 4.2 7.7-4.2"/><path d="m4.3 16.8 7.7 4.2 7.7-4.2"/>',
  rules: '<circle cx="6" cy="5" r="2.4"/><circle cx="6" cy="19" r="2.4"/><circle cx="18" cy="8" r="2.4"/><path d="M6 7.4v9.2M18 10.4c0 4.5-6.5 3.8-9.5 6"/>',
  logs: '<path d="M7 3.5h7L19 8v12.5H7z"/><path d="M14 3.5V8h5"/><path d="M9.8 12.5h4.6M9.8 16h4.6"/>',
  settings: '<circle cx="12" cy="12" r="3"/><path d="M19.4 15a1.7 1.7 0 0 0 .3 1.9l.1.1a2 2 0 1 1-2.9 2.9l-.1-.1a1.7 1.7 0 0 0-1.9-.3 1.7 1.7 0 0 0-1 1.5V21a2 2 0 1 1-4 0v-.2a1.7 1.7 0 0 0-1.1-1.5 1.7 1.7 0 0 0-1.9.3l-.1.1a2 2 0 1 1-2.9-2.9l.1-.1a1.7 1.7 0 0 0 .3-1.9 1.7 1.7 0 0 0-1.5-1H3a2 2 0 1 1 0-4h.2a1.7 1.7 0 0 0 1.5-1.1 1.7 1.7 0 0 0-.3-1.9l-.1-.1a2 2 0 1 1 2.9-2.9l.1.1a1.7 1.7 0 0 0 1.9.3h0a1.7 1.7 0 0 0 1-1.5V3a2 2 0 1 1 4 0v.2a1.7 1.7 0 0 0 1 1.5h0a1.7 1.7 0 0 0 1.9-.3l.1-.1a2 2 0 1 1 2.9 2.9l-.1.1a1.7 1.7 0 0 0-.3 1.9v0a1.7 1.7 0 0 0 1.5 1h.2a2 2 0 1 1 0 4h-.2a1.7 1.7 0 0 0-1.4 1z"/>',
  globe: '<circle cx="12" cy="12" r="8.6"/><path d="M3.4 12h17.2M12 3.4c2.5 2.4 3.7 5.3 3.7 8.6s-1.2 6.2-3.7 8.6c-2.5-2.4-3.7-5.3-3.7-8.6S9.5 5.8 12 3.4z"/>',
  router: '<rect x="3.5" y="13.5" width="17" height="6.5" rx="2"/><path d="M7 13.5V8M17 13.5V8"/><circle cx="7.2" cy="16.8" r="1" fill="currentColor" stroke="none"/><path d="M11 16.8h6"/>',
  mode: '<circle cx="6" cy="18" r="2.4"/><circle cx="18" cy="6" r="2.4"/><path d="M8 16.6C12 14 12 10 15.8 7.6"/><path d="M15.5 3.8 18.2 6l-2.9 1.6"/>',
  kernel: '<rect x="7" y="7" width="10" height="10" rx="2"/><rect x="10.2" y="10.2" width="3.6" height="3.6" rx="1"/><path d="M10 7V4M14 7V4M10 20v-3M14 20v-3M7 10H4M7 14H4M20 10h-3M20 14h-3"/>',
  download: '<path d="M12 4v10.5M7.5 10.5 12 15l4.5-4.5"/><path d="M4.5 19.5h15"/>',
  code: '<path d="M8.5 6 4.5 12l4 6M15.5 6l4 6-4 6"/>',
  wifi: '<path d="M3.5 10a13 13 0 0 1 17 0"/><path d="M6.5 13.5a8.5 8.5 0 0 1 11 0"/><path d="M9.6 16.8a4.2 4.2 0 0 1 4.8 0"/><circle cx="12" cy="19.6" r="1.1" fill="currentColor" stroke="none"/>',
  ethernet: '<rect x="4" y="4.5" width="16" height="6" rx="2"/><rect x="4" y="13.5" width="16" height="6" rx="2"/><circle cx="7.5" cy="7.5" r="1" fill="currentColor" stroke="none"/><circle cx="7.5" cy="16.5" r="1" fill="currentColor" stroke="none"/><path d="M11 7.5h6M11 16.5h6"/>',
  gauge: '<path d="M4.5 18a9 9 0 1 1 15 0"/><path d="M12 15.5 15.8 9"/><circle cx="12" cy="15.8" r="1.2" fill="currentColor" stroke="none"/>',
  copy: '<rect x="9" y="9" width="11" height="11" rx="2"/><path d="M5 15H4a2 2 0 0 1-2-2V4a2 2 0 0 1 2-2h9a2 2 0 0 1 2 2v1"/>',
  paste: '<rect x="5.5" y="4.5" width="13" height="17" rx="2"/><rect x="9" y="2.8" width="6" height="3.6" rx="1.2"/><path d="M9 12h6M9 15.8h4"/>',
  x: '<path d="M6 6l12 12M18 6 6 18"/>',
  plus: '<path d="M12 5v14M5 12h14"/>',
  layers: '<path d="m12 3.5 8.5 4.7L12 12.9 3.5 8.2z"/><path d="m4.3 12.8 7.7 4.2 7.7-4.2"/><path d="m4.3 16.8 7.7 4.2 7.7-4.2"/>',
  terminal: '<rect x="3.5" y="5" width="17" height="14" rx="2"/><path d="m7 9.5 3 2.7-3 2.7M12.5 15.2H17"/>',
  sysProxy: '<rect x="2.6" y="3.8" width="14.6" height="11.4" rx="1.8"/><path d="M6.6 20h6.6M9.9 15.2V20"/><path d="M5.8 9.5h5.4M9.2 7l2.5 2.5-2.5 2.5"/><circle cx="17.9" cy="16.9" r="3.7"/><path d="M14.2 16.9h7.4M17.9 13.2c1.2 1.1 1.8 2.3 1.8 3.7s-.6 2.6-1.8 3.7c-1.2-1.1-1.8-2.3-1.8-3.7s.6-2.6 1.8-3.7z"/>',
  nic: '<path d="M3.6 3.6v16.8"/><rect x="3.6" y="5.8" width="17.6" height="10.6" rx="1.4"/><rect x="6.6" y="8.6" width="5.2" height="5.2" rx="1"/><rect x="15.2" y="7.9" width="4.4" height="5.8" rx=".8"/><path d="M16.7 7.9v2.2M18.3 7.9v2.2"/><path d="M7 16.4v3M10.2 16.4v3M13.4 16.4v3M16.6 16.4v2.4"/>',
  file: '<path d="M7 3.5h7L19 8v12.5H7z"/><path d="M14 3.5V8h5"/>',
  chevDown: '<path d="m6 9.5 6 6 6-6"/>',
  chevRight: '<path d="m9.5 6 6 6-6 6"/>',
  check: '<path d="m4.5 12.5 5 5 10-11"/>',
  drag: '<circle cx="9" cy="6" r="1.15" fill="currentColor" stroke="none"/><circle cx="15" cy="6" r="1.15" fill="currentColor" stroke="none"/><circle cx="9" cy="12" r="1.15" fill="currentColor" stroke="none"/><circle cx="15" cy="12" r="1.15" fill="currentColor" stroke="none"/><circle cx="9" cy="18" r="1.15" fill="currentColor" stroke="none"/><circle cx="15" cy="18" r="1.15" fill="currentColor" stroke="none"/>',
}
</script>
