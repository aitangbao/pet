<script setup lang="ts">
import { NAlert, NModal } from 'naive-ui';
import { computed, ref, watch } from 'vue';
import { api, errorText } from '../api';

const props = defineProps<{ show: boolean }>();
const emit = defineEmits<{
  'update:show': [value: boolean];
  cleared: [];
}>();

const showModel = computed({
  get: () => props.show,
  set: (value: boolean) => {
    if (!busy.value) emit('update:show', value);
  },
});

const busy = ref(false);
const error = ref('');

watch(
  () => props.show,
  visible => {
    if (!visible) error.value = '';
  },
);

async function confirm() {
  if (busy.value) return false;
  busy.value = true;
  error.value = '';
  try {
    await api.clearHistory();
    emit('cleared');
    emit('update:show', false);
    return true;
  } catch (value) {
    error.value = errorText(value);
    return false;
  } finally {
    busy.value = false;
  }
}
</script>

<template>
  <NModal
    v-model:show="showModel"
    preset="dialog"
    type="warning"
    title="清空这段对话？"
    positive-text="清空"
    negative-text="取消"
    :loading="busy"
    :closable="!busy"
    :mask-closable="!busy"
    :close-on-esc="!busy"
    @positive-click="confirm"
    @negative-click="showModel = false"
  >
    <p class="clear-copy">
      将删除本地聊天记录，无法撤销。API 配置、角色和当前偏好不会被更改。
    </p>
    <NAlert
      v-if="error"
      class="modal-error"
      type="error"
      :bordered="false"
      :show-icon="true"
    >
      {{ error }}
    </NAlert>
  </NModal>
</template>

<style scoped>
.clear-copy {
  margin: 0;
  color: var(--text-muted);
  font-size: 13px;
  line-height: 1.7;
}
</style>
