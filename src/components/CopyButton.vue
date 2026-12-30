<script setup lang="ts">
import { CheckmarkOutline, CopyOutline } from '@vicons/ionicons5';
import { NIcon } from 'naive-ui';
import { onBeforeUnmount, ref } from 'vue';

const props = withDefaults(defineProps<{ text: string; label?: string }>(), { label: '复制' });
const copied = ref(false);
const failed = ref(false);
const busy = ref(false);
let timer: ReturnType<typeof setTimeout> | undefined;
let disposed = false;

/** 仅在用户点击时写入剪贴板；复制失败明确提示，允许重试或手动选择文本。 */
async function copy() {
  if (busy.value) return;
  busy.value = true;
  failed.value = false;
  copied.value = false;
  clearTimeout(timer);
  try {
    await navigator.clipboard.writeText(props.text);
    if (!disposed) {
      copied.value = true;
      timer = setTimeout(() => { copied.value = false; }, 2000);
    }
  } catch {
    if (!disposed) failed.value = true;
  } finally {
    if (!disposed) busy.value = false;
  }
}

onBeforeUnmount(() => { disposed = true; clearTimeout(timer); });
</script>

<template>
  <span class="copy-control">
    <button
      class="copy-button"
      type="button"
      :disabled="busy"
      :aria-label="label"
      :title="label"
      @click="copy"
    >
      <NIcon :component="copied ? CheckmarkOutline : CopyOutline" :size="13" />
      <span aria-live="polite">{{ copied ? '已复制' : label }}</span>
    </button>
    <span v-if="failed" class="copy-error" role="alert">复制失败，请重试或手动选择文本</span>
  </span>
</template>

<style scoped>
.copy-control { display: inline-flex; flex-wrap: wrap; align-items: center; gap: 5px; }
.copy-button {
  display: inline-flex; align-items: center; gap: 4px; padding: 3px 6px;
  border: 1px solid transparent; border-radius: 5px; background: transparent;
  color: var(--text-muted); font-size: 11px; line-height: 1.5; cursor: pointer;
}
.copy-button:hover { background: var(--brand-soft); color: var(--brand-strong); }
.copy-button:focus-visible { outline: 2px solid var(--brand); outline-offset: 1px; }
.copy-button:disabled { cursor: wait; opacity: .6; }
.copy-error { color: var(--danger); font-size: 11px; }
</style>
