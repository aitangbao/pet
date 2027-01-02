<script setup lang="ts">
import { computed } from 'vue';
import { NAlert, NButton, NModal, NProgress } from 'naive-ui';
import { installUpdate, openRelease, postponeUpdate, updates } from '../updates';
import { errorText } from '../api';

defineProps<{ busy: boolean }>();
// 服务端未返回长度时只显示实际下载量，避免虚构百分比。
const percent = computed(() => updates.total
  ? Math.min(100, Math.floor(updates.downloaded * 100 / updates.total)) : 0);

async function manualDownload() {
  try {
    await openRelease();
  } catch (error) {
    updates.failure = errorText(error);
  }
}
</script>

<template>
  <NModal :show="true" preset="dialog" :title="'更新到 pet v' + updates.prompt + '？'"
    :show-icon="false" :closable="false" :mask-closable="false" :close-on-esc="!updates.installing"
    @esc="postponeUpdate">
    <div aria-live="polite">
      <template v-if="updates.installing">
        <p v-if="percent === 100">正在校验并安装，请勿退出应用…</p>
        <p v-else-if="updates.downloaded">正在下载 {{ (updates.downloaded / 1048576).toFixed(1) }} MB</p>
        <p v-else>正在获取更新包…</p>
        <NProgress v-if="updates.total" type="line" :percentage="percent" processing />
      </template>
      <template v-else>
        <p>确认后下载并校验更新，安装时会退出应用。请先保存草稿和设置，已保存的聊天记录会保留。</p>
        <p v-if="busy">请等待当前操作完成。</p>
        <NAlert v-if="updates.failure" type="error">{{ updates.failure }}</NAlert>
      </template>
    </div>
    <template v-if="!updates.installing" #action>
      <NButton v-if="updates.failure" text @click="manualDownload">手动下载</NButton>
      <NButton @click="postponeUpdate">稍后</NButton>
      <NButton type="primary" :disabled="busy" @click="installUpdate">下载并更新</NButton>
    </template>
  </NModal>
</template>
