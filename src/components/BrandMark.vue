<script setup lang="ts">
// 全部界面共用蓝鲸 Mini 的微笑图标，切换聊天角色不改变应用标识。
withDefaults(defineProps<{ size?: number }>(), { size: 44 });
</script>

<template>
  <img
    class="brand-mark"
    src="/favicon.png"
    :width="size"
    :height="size"
    alt=""
    draggable="false"
  />
</template>

<style scoped>
.brand-mark {
  display: block;
  flex: none;
  object-fit: contain;
}
</style>
