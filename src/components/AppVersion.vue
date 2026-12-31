<script setup lang="ts">
import { onBeforeUnmount, onMounted, ref } from 'vue';
import { api } from '../api';

const version = ref('');
const failed = ref(false);
const loading = ref(false);
let disposed = false;

/** 读取当前安装包的版本，不使用手写版本常量；失败时允许用户重试。 */
async function load() {
  if (loading.value) return;
  loading.value = true;
  failed.value = false;
  try {
    const value = await api.getAppVersion();
    if (!disposed) version.value = value;
  } catch {
    if (!disposed) failed.value = true;
  } finally {
    if (!disposed) loading.value = false;
  }
}

onMounted(() => { void load(); });
onBeforeUnmount(() => { disposed = true; });
</script>

<template>
  <span class="app-version" aria-live="polite">
    <span v-if="version" :title="`当前应用版本：${version}`">v{{ version }}</span>
    <button v-else-if="failed" type="button" @click="load">读取版本失败，点击重试</button>
    <span v-else>读取版本…</span>
  </span>
</template>

<style scoped>
.app-version { color: var(--text-faint); font-size: 11px; font-weight: 400; letter-spacing: normal; }
button { padding: 0; border: 0; background: transparent; color: var(--text-muted); font-size: inherit; cursor: pointer; }
button:focus-visible { outline: 2px solid var(--brand); outline-offset: 2px; }
</style>
