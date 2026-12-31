<script setup lang="ts">
import {
  NAlert,
  NButton,
  NForm,
  NFormItem,
  NInput,
  NModal,
  NSelect,
  type InputInst,
  type SelectInst,
} from 'naive-ui';
import { computed, nextTick, onBeforeUnmount, onMounted, reactive, ref, watch } from 'vue';
import { listen, type UnlistenFn } from '@tauri-apps/api/event';
import { api, errorText } from '../api';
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
type ShortcutName = 'shortcut' | 'screenshotShortcut' | 'selectionShortcut';

// 录入内容只保存在弹窗内，取消时不修改系统注册；非 macOS 保留原有的聊天设置。
const presets = {
  shortcut: ['Alt+B', 'Ctrl+Shift+Space', 'CommandOrControl+Shift+J'],
  screenshotShortcut: ['Alt+Shift+S'],
  selectionShortcut: ['Alt+Shift+T'],
};
const labels = {
  shortcut: '打开或隐藏聊天',
  screenshotShortcut: '截图提问',
  selectionShortcut: '选中文字提问',
};
const names: ShortcutName[] = mac ? ['shortcut', 'screenshotShortcut', 'selectionShortcut'] : ['shortcut'];
const fields = reactive(names.map(name => ({
  name,
  label: labels[name],
  choice: 'off',
  custom: '',
  options: [
    ...presets[name].map(value => ({ value, label: displayShortcut(value, mac) })),
    { label: '自定义…', value: 'custom' },
    { label: '关闭', value: 'off' },
  ],
})));
type ShortcutField = typeof fields[number];
let recording: ShortcutField | null = null;
let unlisten: UnlistenFn | undefined;
let disposed = false;
const selects = ref<SelectInst[]>([]);

/** 按业务字段定位已渲染的录入框，避免条件渲染改变列表序号。 */
function focusCustom(name: ShortcutName) {
  document.getElementById('shortcut-' + name)?.focus();
}
const systemPrompt = ref('');
const error = ref('');
const saving = ref(false);
const promptRef = ref<InputInst | null>(null);

const promptStatus = computed(() =>
  `留空使用「${props.characterName}」的默认性格提示词；自定义内容对全部角色生效。`,
);

function hydrate() {
  for (const field of fields) {
    const value = props.preferences[field.name];
    field.choice = value === null ? 'off' : presets[field.name].includes(value) ? value : 'custom';
    field.custom = field.choice === 'custom' ? value ?? '' : '';
  }
  systemPrompt.value = props.preferences.systemPrompt;
  error.value = '';
  saving.value = false;
}

watch(
  () => props.show,
  visible => {
    if (visible) hydrate();
    else { setRecording(null); error.value = ''; }
  },
);

/** 只有自定义输入框获焦期间才转发系统已拦截的快捷键。 */
function setRecording(field: ShortcutField | null) {
  if (recording === field) return;
  recording = field;
  void api.setShortcutRecording(!!field).catch(value => { error.value = errorText(value); });
}

onMounted(async () => {
  try {
    const remove = await listen<string>('shortcut-recorded', event => {
      if (!recording || !props.show || saving.value) return;
      recording.custom = event.payload;
      error.value = '';
    });
    if (disposed) remove();
    else unlisten = remove;
  } catch (value) {
    error.value = errorText(value);
  }
});

onBeforeUnmount(() => {
  disposed = true;
  setRecording(null);
  unlisten?.();
});

function selectShortcut(field: ShortcutField, value: string) {
  field.choice = value;
  error.value = '';
  if (value === 'custom') void nextTick(() => focusCustom(field.name));
}

/** 普通组合按物理键编码录入，避免 Option 产生的特殊字符被当成按键名。 */
function captureShortcut(field: ShortcutField, event: KeyboardEvent) {
  const value = shortcutFromEvent(event);
  if (!value) return;
  event.preventDefault();
  event.stopPropagation();
  field.custom = value;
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
    } else if (fields[0].choice === 'custom') {
      focusCustom('shortcut');
    } else {
      selects.value[0]?.focus();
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
  const preferences = { ...props.preferences, systemPrompt: systemPrompt.value.trim() };
  for (const field of fields) {
    if (field.choice === 'custom' && !field.custom) {
      error.value = '请录入「' + field.label + '」的组合键。';
      focusCustom(field.name);
      return;
    }
    preferences[field.name] = field.choice === 'off' ? null
      : field.choice === 'custom' ? field.custom : field.choice;
  }
  saving.value = true;
  error.value = '';
  try {
    await api.savePreferences(preferences);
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
    <AppVersion class="settings-version" />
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
          <NFormItem label="全局快捷键">
            <div v-for="field in fields" :key="field.name" class="shortcut-row">
              <span>{{ field.label }}</span>
              <NSelect
                ref="selects"
                :value="field.choice"
                :options="field.options"
                :disabled="saving"
                :input-props="{ 'aria-label': field.label + '快捷键' }"
                @update:value="value => selectShortcut(field, value)"
              />
              <NInput
                v-if="field.choice === 'custom'"
                class="shortcut-input"
                :value="field.custom ? displayShortcut(field.custom, mac) : ''"
                :disabled="saving"
                readonly
                placeholder="点击后按下组合键"
                :input-props="{ id: 'shortcut-' + field.name, 'aria-label': '录入' + field.label + '快捷键' }"
                @focus="setRecording(field)"
                @blur="setRecording(null)"
                @keydown="event => captureShortcut(field, event)"
              />
            </div>
            <p class="field-hint">在其他应用中也能使用。自定义组合需包含 Ctrl、Command 或 Alt/Option，保存后生效。</p>
            <p v-if="mac" class="field-hint">截图需要屏幕录制权限，读取选中文字需要辅助功能权限。确认发送后才会提交给模型。</p>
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
.shortcut-row {
  display: grid;
  grid-template-columns: 100px minmax(0, 1fr);
  align-items: center;
  gap: 6px 10px;
  width: 100%;
  margin-bottom: 7px;
  font-size: 12px;
}

.shortcut-input { grid-column: 2; }
.settings-version { display: block; margin-bottom: 12px; }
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
