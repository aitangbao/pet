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
import { computed, nextTick, ref, watch } from 'vue';
import { api, errorText } from '../api';
import { checkUpdates, openRelease, updates } from '../updates';
import AppVersion from './AppVersion.vue';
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
  set: (value: boolean) => { if (!saving.value) emit('update:show', value); },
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
const autoCheckUpdates = ref(true);
const error = ref('');
const saving = ref(false);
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
  autoCheckUpdates.value = props.preferences.autoCheckUpdates;
  systemPrompt.value = props.preferences.systemPrompt;
  error.value = '';
  saving.value = false;
}

watch(
  () => props.show,
  visible => {
    if (visible) hydrate();
    else error.value = '';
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

/** 打开失败时让用户在当前设置页重试。 */
async function viewUpdate() {
  try {
    await openRelease();
  } catch (value) {
    error.value = errorText(value);
  }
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
  if (saving.value) return;
  showModel.value = false;
}

async function save() {
  if (saving.value) return;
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
      autoCheckUpdates: autoCheckUpdates.value,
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
    :closable="!saving"
    :mask-closable="!saving"
    :close-on-esc="!saving"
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
          <div class="update-row">
            <AppVersion />
            <NButton size="tiny" secondary :loading="updates.checking" @click="checkUpdates()">立即检查</NButton>
            <NButton v-if="updates.version" text type="primary" @click="viewUpdate">
              查看 v{{ updates.version }}
            </NButton>
          </div>
          <p v-if="updates.status" class="field-hint" role="status">{{ updates.status }}</p>
          <div class="update-row">
            <span>自动检查更新</span>
            <NSwitch v-model:value="autoCheckUpdates" size="small" :disabled="saving" aria-label="自动检查更新" />
          </div>
          <p class="field-hint update-hint">启动时及每 24 小时查询 GitHub 正式版，仅提醒，不自动安装。</p>
          <NFormItem label="全局聊天快捷键">
            <NSelect
              ref="selectRef"
              :value="shortcutChoice"
              :options="shortcutOptions"
              :disabled="saving"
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
              :disabled="saving"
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
              :disabled="saving"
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
            :disabled="saving"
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
              保存聊天设置
            </NButton>
          </div>
        </NForm>
      </div>
    </div>
  </NModal>
</template>

<style scoped>
.update-row {
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  gap: 10px;
  margin-top: 8px;
  color: var(--text-muted);
  font-size: 12px;
}
.update-row > :first-child { margin-right: auto; }
.update-hint { margin-bottom: 14px; }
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
