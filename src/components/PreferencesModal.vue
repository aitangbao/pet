<script setup lang="ts">
import {
  NAlert,
  NButton,
  NForm,
  NFormItem,
  NInput,
  NModal,
  NSelect,
  NSwitch,
  type InputInst,
  type SelectInst,
  type SelectOption,
} from 'naive-ui';
import { computed, nextTick, onBeforeUnmount, ref, watch } from 'vue';
import { createRequestGate } from '../request-gate.mjs';
import { api, errorText } from '../api';
import { displayShortcut, shortcutFromEvent } from '../chat-utils.mjs';
import type { PreferenceSection, Preferences } from '../types';

const props = defineProps<{
  show: boolean;
  preferences: Preferences;
  characterName: string;
  initialSection: PreferenceSection;
}>();

const emit = defineEmits<{
  'update:show': [value: boolean];
  saved: [];
}>();

const showModel = computed({
  get: () => props.show,
  set: (value: boolean) => { if (!saving.value && !startupSaving.value) emit('update:show', value); },
});

const mac = /Mac/.test(navigator.platform);
const knownShortcuts = ['Alt+B', 'Ctrl+Shift+Space', 'CommandOrControl+Shift+J'];
const shortcutOptions = computed<SelectOption[]>(() => [
  { label: displayShortcut('Alt+B', mac), value: 'Alt+B' },
  { label: displayShortcut('Ctrl+Shift+Space', mac), value: 'Ctrl+Shift+Space' },
  {
    label: displayShortcut('CommandOrControl+Shift+J', mac),
    value: 'CommandOrControl+Shift+J',
  },
  { label: '关闭', value: 'off' },
  { label: '自定义…', value: 'custom' },
]);

const shortcutChoice = ref('off');
const customShortcut = ref('');
const systemPrompt = ref('');
const error = ref('');
const saving = ref(false);
const startupEnabled = ref(false);
const startupLoading = ref(false);
const startupLoaded = ref(false);
const startupSaving = ref(false);
const startupError = ref('');
const startupWarning = ref('');
const startupRequests = createRequestGate();
onBeforeUnmount(() => startupRequests.cancel());

/** 每次打开设置读取系统状态，旧请求在关闭或重新打开后失效。 */
async function loadStartup() {
  const ticket = startupRequests.begin();
  startupLoading.value = true;
  startupLoaded.value = false;
  startupError.value = '';
  startupWarning.value = '';
  try {
    const status = await api.getStartupStatus();
    if (!props.show || !startupRequests.isCurrent(ticket)) return;
    startupEnabled.value = status.enabled;
    startupWarning.value = status.warning ?? '';
    startupLoaded.value = true;
  } catch (value) {
    if (props.show && startupRequests.isCurrent(ticket)) startupError.value = errorText(value);
  } finally {
    if (startupRequests.isCurrent(ticket)) startupLoading.value = false;
  }
}

/** 系统操作立即生效，成功前不切换开关；失败后读回真实状态，避免误报已设置。 */
async function changeStartup(enabled: boolean) {
  if (saving.value || startupSaving.value || !startupLoaded.value) return;
  startupSaving.value = true;
  startupError.value = '';
  try {
    const status = await api.setStartupEnabled(enabled);
    startupEnabled.value = status.enabled;
    startupWarning.value = status.warning ?? '';
  } catch (value) {
    const message = errorText(value);
    await loadStartup();
    startupError.value = message;
  } finally {
    startupSaving.value = false;
  }
}
const selectRef = ref<SelectInst | null>(null);
const customInputRef = ref<InputInst | null>(null);
const promptRef = ref<InputInst | null>(null);

const isCustom = computed(() => shortcutChoice.value === 'custom');
const promptStatus = computed(() =>
  `留空使用「${props.characterName}」的默认性格提示词；自定义内容对全部角色生效。`,
);

function hydrate() {
  const shortcut = props.preferences.shortcut;
  shortcutChoice.value = shortcut === null
    ? 'off'
    : knownShortcuts.includes(shortcut)
      ? shortcut
      : 'custom';
  customShortcut.value = shortcut && !knownShortcuts.includes(shortcut) ? shortcut : '';
  systemPrompt.value = props.preferences.systemPrompt;
  error.value = '';
  saving.value = false;
}

watch(
  () => props.show,
  visible => {
    if (visible) {
      hydrate();
      void loadStartup();
    } else {
      error.value = '';
      startupRequests.cancel();
      startupLoaded.value = false;
      startupLoading.value = false;
      startupError.value = '';
      startupWarning.value = '';
    }
  },
);

function selectShortcut(value: string) {
  shortcutChoice.value = value;
  error.value = '';
  if (value === 'custom') {
    void nextTick(() => customInputRef.value?.focus());
  }
}

function captureShortcut(event: KeyboardEvent) {
  const value = shortcutFromEvent(event);
  if (!value) return;
  event.preventDefault();
  event.stopPropagation();
  customShortcut.value = value;
  error.value = '';
}

function resetPrompt() {
  systemPrompt.value = '';
  error.value = '';
  void nextTick(() => promptRef.value?.focus());
}

function focusSection() {
  void nextTick(() => {
    if (props.initialSection === 'prompt') {
      promptRef.value?.focus();
    } else if (shortcutChoice.value === 'custom') {
      customInputRef.value?.focus();
    } else {
      selectRef.value?.focus();
    }
  });
}

watch(
  () => props.initialSection,
  () => {
    if (props.show) focusSection();
  },
);

function close() {
  if (saving.value || startupSaving.value) return;
  showModel.value = false;
}

async function save() {
  if (saving.value || startupSaving.value) return;
  if (shortcutChoice.value === 'custom' && !customShortcut.value) {
    error.value = '请先点击输入框并按下新的组合键。';
    return;
  }
  const shortcut = shortcutChoice.value === 'off'
    ? null
    : shortcutChoice.value === 'custom'
      ? customShortcut.value
      : shortcutChoice.value;
  saving.value = true;
  error.value = '';
  try {
    await api.savePreferences({
      ...props.preferences,
      shortcut,
      systemPrompt: systemPrompt.value.trim(),
    });
    emit('saved');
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
    title="聊天设置"
    :style="{ width: 'min(445px, calc(100vw - 24px))' }"
    :closable="!saving && !startupSaving"
    :mask-closable="!saving && !startupSaving"
    :close-on-esc="!saving && !startupSaving"
    @after-enter="focusSection"
  >
    <div class="modal-scroll">
      <div
        class="modal-form"
      >
        <NForm
          size="small"
          label-placement="top"
          :show-feedback="false"
          @submit.prevent="save"
        >
          <NFormItem label="开机自动启动">
            <NSwitch
              :value="startupEnabled"
              :loading="startupLoading || startupSaving"
              :disabled="saving || startupLoading || startupSaving || !startupLoaded"
              aria-label="开机自动启动"
              @update:value="changeStartup"
            />
            <p class="field-hint">首次打开默认开启，在登录系统后启动桌宠。此开关立即生效，主动关闭后会记住你的选择。</p>
            <NAlert v-if="startupWarning" type="warning" :bordered="false" class="modal-error">{{ startupWarning }}</NAlert>
            <NAlert v-if="startupError" type="error" :bordered="false" class="modal-error">
              {{ startupError }}
              <NButton text type="primary" size="small" :disabled="startupLoading || startupSaving" @click="loadStartup">重新读取</NButton>
            </NAlert>
          </NFormItem>

          <NFormItem label="全局聊天快捷键">
            <NSelect
              ref="selectRef"
              :value="shortcutChoice"
              :options="shortcutOptions"
              :disabled="saving || startupSaving"
              :input-props="{ 'aria-label': '全局聊天快捷键' }"
              @update:value="selectShortcut"
            />
            <p class="field-hint">
              在其他应用中按下即可打开或隐藏聊天。自定义组合需包含 Ctrl、Command 或 Alt/Option。
            </p>
          </NFormItem>

          <NFormItem
            v-if="isCustom"
            label="自定义快捷键"
          >
            <NInput
              ref="customInputRef"
              :value="customShortcut"
              :disabled="saving || startupSaving"
              readonly
              placeholder="例如 Alt+B"
              :input-props="{ 'aria-label': '录入自定义快捷键' }"
              @keydown="captureShortcut"
            />
            <p class="field-hint">
              点击输入框后按下新的组合键；按 Esc 可退出当前弹窗。
            </p>
          </NFormItem>

          <NFormItem label="聊天提示词">
            <NInput
              ref="promptRef"
              v-model:value="systemPrompt"
              type="textarea"
              :autosize="{ minRows: 5, maxRows: 9 }"
              :maxlength="16000"
              placeholder="留空使用当前角色的默认提示词"
              :disabled="saving || startupSaving"
              :input-props="{ 'aria-label': '聊天提示词' }"
            />
          </NFormItem>
        <div class="prompt-meta">
          <p class="field-hint">
            {{ promptStatus }}
          </p>
          <NButton
            text
            type="primary"
            size="small"
            :disabled="saving || startupSaving"
            @click="resetPrompt"
          >
            恢复角色默认
          </NButton>
        </div>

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
              :disabled="saving || startupSaving"
              @click="close"
            >
              取消
            </NButton>
            <NButton
              type="primary"
              attr-type="submit"
              :loading="saving"
              :disabled="startupSaving"
            >
              保存聊天设置
            </NButton>
          </div>
        </NForm>
      </div>
    </div>
  </NModal>
</template>

<style scoped>
.prompt-meta {
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  gap: 12px;
  margin-top: 1px;
}

.prompt-meta .field-hint {
  flex: 1;
  margin-top: 0;
}

.prompt-meta :deep(.n-button) {
  flex: none;
  padding-right: 0;
}

.modal-form :deep(.n-form-item) {
  margin-bottom: 14px;
}

.modal-form :deep(.n-form-item-label) {
  color: var(--text-muted);
  font-size: 12px;
  font-weight: 600;
}

.modal-form :deep(.n-input__textarea-el) {
  line-height: 1.65;
}
</style>
