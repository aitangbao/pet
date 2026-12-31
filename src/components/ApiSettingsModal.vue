<script setup lang="ts">
import {
  NAlert,
  NButton,
  NCheckbox,
  NForm,
  NFormItem,
  NInput,
  NModal,
  NSpin,
} from 'naive-ui';
import { computed, onBeforeUnmount, reactive, ref, watch } from 'vue';
import { createRequestGate } from '../request-gate.mjs';
import { api, errorText } from '../api';
import type { SettingsInput } from '../types';
import AppVersion from './AppVersion.vue';

const props = defineProps<{ show: boolean }>();
const emit = defineEmits<{ 'update:show': [value: boolean] }>();

const showModel = computed({
  get: () => props.show,
  set: (value: boolean) => { if (!saving.value) emit('update:show', value); },
});

const form = reactive<SettingsInput>({
  baseUrl: '',
  model: '',
  advancedModel: '',
  apiKey: '',
  clearKey: false,
});
const loading = ref(false);
const loaded = ref(false);
const saving = ref(false);
const keyConfigured = ref(false);
const error = ref('');
const requests = createRequestGate();
onBeforeUnmount(() => requests.cancel());

async function load() {
  const ticket = requests.begin();
  loading.value = true;
  loaded.value = false;
  error.value = '';
  try {
    const settings = await api.getSettings();
    if (!props.show || !requests.isCurrent(ticket)) return;
    form.baseUrl = settings.baseUrl;
    form.model = settings.model;
    form.advancedModel = settings.advancedModel;
    form.apiKey = '';
    form.clearKey = false;
    keyConfigured.value = settings.keyConfigured;
    loaded.value = true;
  } catch (value) {
    if (props.show && requests.isCurrent(ticket)) error.value = errorText(value);
  } finally {
    if (requests.isCurrent(ticket)) loading.value = false;
  }
}

watch(
  () => props.show,
  visible => {
    if (visible) {
      void load();
    } else {
      requests.cancel();
      loaded.value = false;
      loading.value = false;
      // 关闭弹窗即丢弃本次输入的密钥，不把它留在内存中的表单对象里。
      form.apiKey = '';
      form.clearKey = false;
      error.value = '';
    }
  },
);

watch(
  () => form.clearKey,
  clear => {
    if (clear) form.apiKey = '';
  },
);

function close() {
  if (saving.value) return;
  showModel.value = false;
}

async function save() {
  if (saving.value || loading.value || !loaded.value) return;
  saving.value = true;
  error.value = '';
  try {
    await api.saveSettings({
      baseUrl: form.baseUrl.trim(),
      model: form.model.trim(),
      advancedModel: form.advancedModel.trim(),
      apiKey: form.apiKey,
      clearKey: form.clearKey,
    });
    emit('update:show', false);
  } catch (value) {
    error.value = errorText(value);
  } finally {
    saving.value = false;
  }
}
</script>

<template>
  <NModal
    v-model:show="showModel"
    preset="card"
    title="连接 DeepSeek"
    :style="{ width: 'min(430px, calc(100vw - 24px))' }"
    :closable="!saving"
    :mask-closable="!saving"
    :close-on-esc="!saving"
  >
    <AppVersion class="settings-version" />
    <div class="modal-scroll">
      <div
        v-if="loading"
        class="modal-loading"
        role="status"
      >
        <NSpin size="small" />
        <span>正在读取本地配置…</span>
      </div>

      <div
        v-else-if="!loaded"
        class="modal-load-failed"
      >
        <NAlert
          type="error"
          :bordered="false"
          :show-icon="true"
        >
          {{ error || '暂时无法读取配置。' }}
        </NAlert>
        <div class="modal-actions">
          <NButton @click="close">
            关闭
          </NButton>
          <NButton
            type="primary"
            @click="load"
          >
            重试
          </NButton>
        </div>
      </div>

      <div
        v-else
        class="modal-form"
      >
        <p class="modal-intro">
          密钥只保存在当前电脑，由 Rust 后端发送请求。保存后，下次发送即生效。
        </p>

        <NForm
          size="small"
          label-placement="top"
          :show-feedback="false"
          @submit.prevent="save"
        >
          <NFormItem label="API 地址">
            <NInput
              v-model:value="form.baseUrl"
              :disabled="saving"
              placeholder="https://api.deepseek.com"
              :input-props="{ 'aria-label': 'API 地址', autocomplete: 'off' }"
            />
          </NFormItem>
          <NFormItem label="聊天模型">
            <NInput
              v-model:value="form.model"
              :disabled="saving"
              placeholder="deepseek-v4-flash"
              :maxlength="128"
              :input-props="{ 'aria-label': '聊天模型', autocomplete: 'off' }"
            />
          </NFormItem>
          <NFormItem label="联网 / 附件模型">
            <NInput
              v-model:value="form.advancedModel"
              :disabled="saving"
              placeholder="deepseek-flash"
              :maxlength="128"
              :input-props="{ 'aria-label': '联网与附件模型', autocomplete: 'off' }"
            />
            <p class="field-hint">
              增强功能需 API 和模型支持；默认使用 deepseek-flash。
            </p>
          </NFormItem>
          <NFormItem label="API Key">
            <NInput
              v-model:value="form.apiKey"
              type="password"
              show-password-on="click"
              placeholder="留空保留已有密钥"
              autocomplete="off"
              :disabled="form.clearKey || saving"
              :input-props="{ 'aria-label': 'API Key', autocomplete: 'new-password' }"
            />
          </NFormItem>
        <p
          class="key-status"
          :class="{ configured: keyConfigured }"
        >
          <span class="status-dot" />
          <span>{{ keyConfigured ? '已配置密钥，留空即可保留。' : '尚未配置 API Key。' }}</span>
        </p>

        <NCheckbox
          v-model:checked="form.clearKey"
          :disabled="!keyConfigured || saving"
        >
          清除已保存的密钥
        </NCheckbox>
        <p class="field-hint">
          DEEPSEEK_* 环境变量优先于文件配置。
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

          <div class="modal-actions">
            <NButton
              :disabled="saving"
              @click="close"
            >
              取消
            </NButton>
            <NButton
              type="primary"
              attr-type="submit"
              :loading="saving"
            >
              保存 API 配置
            </NButton>
          </div>
        </NForm>
      </div>
    </div>
  </NModal>
</template>

<style scoped>
.settings-version { display: block; margin-bottom: 12px; }
.modal-loading {
  display: flex;
  align-items: center;
  justify-content: center;
  gap: 9px;
  min-height: 150px;
  color: var(--text-muted);
  font-size: 12px;
}

.key-status {
  display: flex;
  align-items: center;
  gap: 6px;
  margin: 4px 0 12px;
  color: var(--text-muted);
  font-size: 11px;
  line-height: 1.5;
}

.key-status.configured {
  color: var(--brand-strong);
}

.status-dot {
  width: 6px;
  height: 6px;
  flex: none;
  border-radius: 50%;
  background: var(--text-faint);
}

.key-status.configured .status-dot {
  background: var(--brand);
  box-shadow: 0 0 0 3px var(--brand-soft);
}

.modal-form :deep(.n-form-item) {
  margin-bottom: 13px;
}

.modal-form :deep(.n-form-item-label) {
  color: var(--text-muted);
  font-size: 12px;
  font-weight: 600;
}
</style>
