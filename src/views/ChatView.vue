<script setup lang="ts">
import { listen, type UnlistenFn } from '@tauri-apps/api/event';
import { getCurrentWindow } from '@tauri-apps/api/window';
import {
  AttachOutline,
  BulbOutline,
  FolderOpenOutline,
  GlobeOutline,
  OptionsOutline,
  RefreshOutline,
  SettingsOutline,
  TrashOutline,
} from '@vicons/ionicons5';
import {
  NAlert,
  NButton,
  NIcon,
  NSelect,
  NSpin,
  NTooltip,
  type SelectOption,
} from 'naive-ui';
import {
  computed,
  nextTick,
  onBeforeUnmount,
  onMounted,
  ref,
  watch,
} from 'vue';
import { api, errorText } from '../api';
import ApiSettingsModal from '../components/ApiSettingsModal.vue';
import BrandMark from '../components/BrandMark.vue';
import AppVersion from '../components/AppVersion.vue';
import ClearHistoryModal from '../components/ClearHistoryModal.vue';
import ComposerBox from '../components/ComposerBox.vue';
import MessageList from '../components/MessageList.vue';
import PreferencesModal from '../components/PreferencesModal.vue';
import { displayShortcut } from '../chat-utils.mjs';
import type {
  AttachmentInfo,
  Character,
  PendingMessage,
  PreferenceSection,
  Snapshot,
} from '../types';

const mac = /Mac/.test(navigator.platform);

const snapshot = ref<Snapshot | null>(null);
const attachments = ref<AttachmentInfo[]>([]);
const draft = ref('');
const busy = ref(false);
const choosing = ref(false);
const importing = ref(false);
const savingMode = ref(false);
const switching = ref(false);
const removing = ref(false);
const error = ref('');
const loadError = ref('');
const pending = ref<PendingMessage | null>(null);
const characterId = ref<string | null>(null);
const settingsOpen = ref(false);
const preferencesOpen = ref(false);
const preferencesSection = ref<PreferenceSection>('');
const pendingPreferenceSection = ref<PreferenceSection | null>(null);
const clearOpen = ref(false);
const dropHint = ref(false);
const composerRef = ref<InstanceType<typeof ComposerBox> | null>(null);

const locked = computed(
  () => busy.value || choosing.value || importing.value
    || savingMode.value || switching.value || removing.value,
);
const modeLocked = locked;

const selected = computed<Character | null>(() => {
  const current = snapshot.value;
  if (!current) return null;
  return current.characters.find(
    character => character.manifest.id === current.selectedId,
  ) ?? current.characters[0] ?? null;
});

const characterOptions = computed<SelectOption[]>(() =>
  (snapshot.value?.characters ?? []).map(character => ({
    label: character.manifest.displayName,
    value: character.manifest.id,
  })),
);

const placeholder = computed(() => {
  const character = selected.value;
  if (!character) return '说点什么…';
  return `和${character.manifest.spokenName ?? character.manifest.displayName}说点什么…`;
});

const shortcutTooltip = computed(() => {
  const preferences = snapshot.value?.preferences;
  return preferences
    ? `聊天快捷键：${displayShortcut(preferences.shortcut, mac)}`
    : '聊天设置';
});

// 发送完成后后端会先广播 session-changed；一旦历史末尾变化就隐藏本地占位，避免重复气泡。
const visiblePending = computed<PendingMessage | null>(() => {
  const current = pending.value;
  if (!current || !snapshot.value) return current;
  const lastId = snapshot.value.messages.at(-1)?.id ?? null;
  return lastId === current.baseLastMessageId ? current : null;
});

let disposed = false;
let refreshQueue: Promise<void> = Promise.resolve();
let attachmentsQueue: Promise<void> = Promise.resolve();
const unlisteners: UnlistenFn[] = [];

function report(value: unknown) {
  if (disposed) return;
  const text = errorText(value);
  if (!snapshot.value) loadError.value = text;
  else error.value = text;
}

/** 后端事件只带空载荷；前端串行取快照，避免快速连续事件用旧结果覆盖新结果。 */
function refresh(): Promise<void> {
  const run = async () => {
    if (disposed) return;
    const next = await api.bootstrap();
    if (disposed) return;
    snapshot.value = next;
    loadError.value = '';
  };
  const job = refreshQueue.then(run, run);
  refreshQueue = job.catch(() => {});
  return job;
}

function reloadAttachments(): Promise<void> {
  const run = async () => {
    if (disposed) return;
    const next = await api.pendingAttachments();
    if (!disposed) attachments.value = next;
  };
  const job = attachmentsQueue.then(run, run);
  attachmentsQueue = job.catch(() => {});
  return job;
}

function scheduleRefresh() {
  void refresh().catch(report);
}

// 每次打开聊天只请求一次聚焦。若窗口在事件注册前已打开，首次挂载时补上请求。
const focusRequested = ref(false);
watch(composerRef, composer => {
  if (composer && document.hasFocus()) focusRequested.value = true;
});

watch(
  [focusRequested, composerRef, locked, settingsOpen, preferencesOpen, clearOpen],
  () => {
    if (!focusRequested.value) return;
    // 设置和确认弹窗优先处理键盘输入，关闭后也不补执行过期的聚焦请求。
    if (settingsOpen.value || preferencesOpen.value || clearOpen.value
      || pendingPreferenceSection.value !== null) {
      focusRequested.value = false;
      return;
    }
    // 等待首次加载或禁用状态解除，DOM 更新后再定位光标，保留原草稿和选区。
    if (!composerRef.value || locked.value) return;
    focusRequested.value = false;
    composerRef.value.focus();
  },
  { flush: 'post' },
);

async function registerEvents() {
  const register = async (pendingListener: Promise<UnlistenFn>) => {
    const unlisten = await pendingListener;
    if (disposed) unlisten();
    else unlisteners.push(unlisten);
  };
  await Promise.all([
    register(listen('focus-composer', () => {
      focusRequested.value = true;
    })),
    register(listen('session-changed', scheduleRefresh)),
    register(listen('preferences-changed', scheduleRefresh)),
    register(listen('attachments-changed', () => {
      void reloadAttachments().catch(report);
    })),
    register(listen<string>('attachment-error', event => report(event.payload))),
    register(listen<string>('open-preferences', event => {
      const section: PreferenceSection = event.payload === 'prompt'
        ? 'prompt'
        : event.payload === 'shortcut'
          ? 'shortcut'
          : '';
      openPreferences(section);
    })),
    register(getCurrentWindow().onDragDropEvent(event => {
      dropHint.value = event.payload.type === 'over'
        || event.payload.type === 'enter';
    })),
  ]);
}

async function loadInitial() {
  loadError.value = '';
  try {
    await Promise.all([refresh(), reloadAttachments()]);
  } catch (value) {
    report(value);
  }
  if (snapshot.value) {
    const section = pendingPreferenceSection.value;
    pendingPreferenceSection.value = null;
    if (section !== null) {
      await nextTick();
      openPreferences(section);
    }
  }
}

watch(
  () => snapshot.value?.selectedId,
  selectedId => {
    if (selectedId) characterId.value = selectedId;
  },
  { immediate: true },
);

function openPreferences(section: PreferenceSection = '') {
  if (!snapshot.value) {
    pendingPreferenceSection.value = section;
    return;
  }
  if (locked.value) return;
  settingsOpen.value = false;
  preferencesSection.value = section;
  preferencesOpen.value = true;
}

async function changeCharacter(value: string | number | null) {
  if (typeof value !== 'string' || !snapshot.value || locked.value) return;
  if (value === snapshot.value.selectedId) return;
  switching.value = true;
  error.value = '';
  try {
    await api.selectCharacter(value);
    await refresh();
  } catch (failure) {
    report(failure);
  } finally {
    switching.value = false;
  }
}

async function importCharacter() {
  if (locked.value) return;
  importing.value = true;
  error.value = '';
  try {
    await api.importCharacter();
    await refresh();
  } catch (failure) {
    report(failure);
  } finally {
    importing.value = false;
  }
}

async function pickAttachments() {
  if (locked.value) return;
  choosing.value = true;
  error.value = '';
  try {
    await api.pickAttachments();
    await reloadAttachments();
  } catch (failure) {
    report(failure);
  } finally {
    choosing.value = false;
  }
}

async function removeAttachment(attachment: AttachmentInfo) {
  if (locked.value) return;
  error.value = '';
  removing.value = true;
  try {
    await api.removeAttachment(attachment.id);
    await reloadAttachments();
  } catch (failure) {
    report(failure);
  } finally {
    removing.value = false;
  }
}

async function toggleMode(field: 'webSearch' | 'deepThinking') {
  if (!snapshot.value || modeLocked.value) return;
  const preferences = snapshot.value.preferences;
  const options = {
    webSearch: preferences.webSearch,
    deepThinking: preferences.deepThinking,
    [field]: !preferences[field],
  };
  savingMode.value = true;
  error.value = '';
  try {
    await api.saveChatOptions(options);
    await refresh();
  } catch (failure) {
    report(failure);
  } finally {
    savingMode.value = false;
  }
}

async function sendMessage() {
  if (locked.value || !snapshot.value) return;
  const content = draft.value.trim();
  if (!content && !attachments.value.length) return;
  const current = snapshot.value;
  pending.value = {
    content: content || '请分析附件内容。',
    attachmentNames: attachments.value.map(attachment => attachment.name),
    waitingText: current.preferences.deepThinking
      ? '正在深度思考并整理回答…'
      : '正在处理消息和附件…',
    baseLastMessageId: current.messages.at(-1)?.id ?? null,
  };
  draft.value = '';
  error.value = '';
  busy.value = true;
  try {
    await api.sendMessage(content);
    try {
      await Promise.all([refresh(), reloadAttachments()]);
    } catch (failure) {
      report(failure);
    }
  } catch (failure) {
    // 发送失败时恢复原文；附件由后端保留，并同步回界面。
    draft.value = content;
    report(failure);
    void reloadAttachments().catch(report);
  } finally {
    pending.value = null;
    busy.value = false;
    focusRequested.value = true;
  }
}

function useSuggestion(text: string) {
  if (locked.value) return;
  draft.value = text;
  void nextTick(() => composerRef.value?.focus());
}

function handlePreferencesSaved() {
  scheduleRefresh();
}

function handleCleared() {
  scheduleRefresh();
  void nextTick(() => composerRef.value?.focus());
}

function handleWindowKeydown(event: KeyboardEvent) {
  if (event.key !== 'Escape' || event.defaultPrevented || event.isComposing) return;
  // 捕获阶段先于 Naive UI 的弹窗 Esc 处理，弹窗打开时不能连带隐藏整个聊天窗口。
  if (settingsOpen.value || preferencesOpen.value || clearOpen.value) return;
  // 下拉菜单开着时先让 Naive UI 收起菜单；下一次 Esc 才隐藏聊天窗口。
  const popupOpen = Array.from(
    document.querySelectorAll('.n-base-select-menu, .n-dropdown-menu'),
  ).some(element => element.getClientRects().length > 0);
  if (popupOpen) return;
  // 隐藏聊天走 Rust 命令，让此前因打开聊天而临时展开的桌宠恢复贴边收纳。
  void api.hideChat().catch(report);
}

onMounted(() => {
  window.addEventListener('keydown', handleWindowKeydown, true);
  void (async () => {
    try {
      await registerEvents();
    } catch (failure) {
      report(failure);
    }
    await loadInitial();
  })();
});

onBeforeUnmount(() => {
  disposed = true;
  window.removeEventListener('keydown', handleWindowKeydown, true);
  for (const unlisten of unlisteners.splice(0)) {
    try {
      unlisten();
    } catch {
      // 窗口销毁阶段不阻断其他监听器的清理。
    }
  }
});
</script>

<template>
  <div class="chat-view">
    <div
      v-if="!snapshot"
      class="chat-state"
    >
      <BrandMark
        :size="68"
        class="state-mark"
      />
      <template v-if="loadError">
        <h2>暂时无法载入聊天</h2>
        <p class="state-copy">{{ loadError }}</p>
        <NButton
          type="primary"
          round
          @click="loadInitial"
        >
          <template #icon>
            <NIcon :component="RefreshOutline" />
          </template>
          重新尝试
        </NButton>
      </template>
      <template v-else>
        <NSpin size="small" />
        <p class="state-copy">正在唤醒小蓝鲸…</p>
      </template>
    </div>

    <template v-else-if="selected">
      <header class="chat-header">
        <div class="brand-lockup">
          <BrandMark :size="42" />
          <div>
            <h1>pet <AppVersion /></h1>
            <p>桌面上的小小陪伴</p>
          </div>
        </div>
        <NTooltip>
          <template #trigger>
            <NButton
              quaternary
              circle
              aria-label="打开 API 设置"
              title="API 设置"
              :disabled="locked"
              @click="settingsOpen = true"
            >
              <template #icon>
                <NIcon :component="SettingsOutline" />
              </template>
            </NButton>
          </template>
          API 设置
        </NTooltip>
      </header>

      <section
        class="chat-toolbar"
        aria-label="角色与聊天工具"
      >
        <NSelect
          class="character-select"
          size="small"
          :value="characterId"
          :options="characterOptions"
          :disabled="locked"
          :input-props="{ 'aria-label': '选择角色' }"
          @update:value="value => void changeCharacter(value)"
        />
        <NTooltip>
          <template #trigger>
            <NButton
              quaternary
              circle
              size="small"
              aria-label="导入角色"
              title="导入角色"
              :loading="importing"
              :disabled="locked"
              @click="importCharacter"
            >
              <template #icon>
                <NIcon :component="FolderOpenOutline" />
              </template>
            </NButton>
          </template>
          从文件夹导入自定义角色
        </NTooltip>
        <NTooltip>
          <template #trigger>
            <NButton
              quaternary
              size="small"
              :disabled="locked"
              :title="shortcutTooltip"
              aria-label="打开聊天设置"
              @click="openPreferences()"
            >
              <template #icon>
                <NIcon :component="OptionsOutline" />
              </template>
              聊天设置
            </NButton>
          </template>
          {{ shortcutTooltip }}
        </NTooltip>
        <NTooltip>
          <template #trigger>
            <NButton
              quaternary
              circle
              size="small"
              aria-label="清空对话"
              title="清空对话"
              :disabled="locked"
              @click="clearOpen = true"
            >
              <template #icon>
                <NIcon :component="TrashOutline" />
              </template>
            </NButton>
          </template>
          清空当前聊天记录
        </NTooltip>
      </section>

      <NAlert
        v-if="snapshot.shortcutWarning"
        class="shortcut-alert"
        type="warning"
        :bordered="false"
        :show-icon="true"
      >
        {{ snapshot.shortcutWarning }}
      </NAlert>

      <MessageList
        :messages="snapshot.messages"
        :character="selected"
        :pending="visiblePending"
        @suggest="useSuggestion"
      />

      <NAlert
        v-if="error"
        class="chat-error"
        type="error"
        :bordered="false"
        :show-icon="true"
        closable
        @close="error = ''"
      >
        {{ error }}
      </NAlert>

      <section
        class="mode-bar"
        aria-label="对话模式"
      >
        <NTooltip>
          <template #trigger>
            <NButton
              class="mode-button"
              size="small"
              round
              :type="snapshot.preferences.webSearch ? 'primary' : 'default'"
              :secondary="!snapshot.preferences.webSearch"
              :disabled="modeLocked"
              :aria-pressed="snapshot.preferences.webSearch ? 'true' : 'false'"
              @click="void toggleMode('webSearch')"
            >
              <template #icon>
                <NIcon :component="GlobeOutline" />
              </template>
              联网搜索
            </NButton>
          </template>
          允许模型按需查询最新信息；是否搜索由模型判断。
        </NTooltip>
        <NTooltip>
          <template #trigger>
            <NButton
              class="mode-button"
              size="small"
              round
              :type="snapshot.preferences.deepThinking ? 'primary' : 'default'"
              :secondary="!snapshot.preferences.deepThinking"
              :disabled="modeLocked"
              :aria-pressed="snapshot.preferences.deepThinking ? 'true' : 'false'"
              @click="void toggleMode('deepThinking')"
            >
              <template #icon>
                <NIcon :component="BulbOutline" />
              </template>
              深度思考
            </NButton>
          </template>
          使用服务端思考模式；界面仅展示最终回答。
        </NTooltip>
      </section>

      <ComposerBox
        ref="composerRef"
        v-model="draft"
        :attachments="attachments"
        :disabled="locked"
        :busy="busy"
        :choosing="choosing"
        :placeholder="placeholder"
        @send="sendMessage"
        @attach="pickAttachments"
        @remove="removeAttachment"
      />

      <Transition name="drop">
        <div
          v-if="dropHint"
          class="drop-hint"
          role="status"
        >
          <div class="drop-card">
            <NIcon
              :component="AttachOutline"
              :size="30"
            />
            <strong>松开以添加文件</strong>
          </div>
        </div>
      </Transition>

      <ApiSettingsModal v-model:show="settingsOpen" />
      <PreferencesModal
        v-model:show="preferencesOpen"
        :preferences="snapshot.preferences"
        :character-name="selected.manifest.displayName"
        :initial-section="preferencesSection"
        @saved="handlePreferencesSaved"
      />
      <ClearHistoryModal
        v-model:show="clearOpen"
        @cleared="handleCleared"
      />
    </template>

    <div
      v-else
      class="chat-state"
    >
      <BrandMark
        :size="68"
        class="state-mark"
      />
      <h2>还没有可用的角色</h2>
      <p class="state-copy">
        请从托盘重新打开 pet，或检查本机角色目录后重试。
      </p>
      <NButton
        type="primary"
        round
        @click="loadInitial"
      >
        重新尝试
      </NButton>
    </div>
  </div>
</template>

<style scoped>
.chat-view {
  position: relative;
  display: flex;
  flex-direction: column;
  height: 100dvh;
  min-height: 0;
  overflow: hidden;
  background:
    radial-gradient(circle at 50% -18%, var(--page-glow), transparent 48%),
    var(--page-bg);
}

.chat-state {
  display: flex;
  flex: 1;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 12px;
  padding: 32px;
  text-align: center;
}

.chat-state .state-mark {
  margin-bottom: 4px;
}

.chat-state h2 {
  margin: 0;
  color: var(--text-strong);
  font-size: 18px;
}

.state-copy {
  max-width: 300px;
  margin: 0;
  color: var(--text-muted);
  font-size: 12px;
  line-height: 1.7;
}

.chat-header {
  display: flex;
  align-items: center;
  gap: 12px;
  padding: 14px 18px 12px;
  border-bottom: 1px solid var(--border);
  background: var(--header-bg);
}

.brand-lockup {
  display: flex;
  align-items: center;
  gap: 11px;
  min-width: 0;
}

.brand-lockup h1 {
  margin: 0;
  color: var(--text-strong);
  font-size: 19px;
  font-weight: 750;
  letter-spacing: -.03em;
  line-height: 1.25;
}

.brand-lockup p {
  margin: 1px 0 0;
  color: var(--text-faint);
  font-size: 10.5px;
  line-height: 1.4;
}

.chat-header > :last-child {
  margin-left: auto;
  color: var(--text-muted);
}

.chat-toolbar {
  display: flex;
  align-items: center;
  gap: 2px;
  padding: 8px 14px 3px;
}

.character-select {
  flex: 1;
  min-width: 100px;
  max-width: 220px;
  margin-right: 2px;
}

.chat-toolbar :deep(.n-base-selection) {
  --n-border-radius: 10px;
}

.chat-toolbar > :last-child {
  color: var(--text-faint);
}

.shortcut-alert,
.chat-error {
  margin: 7px 14px 0;
  padding: 8px 11px;
  border-radius: 11px;
  font-size: 11px;
  line-height: 1.55;
}

.chat-error {
  margin-top: 5px;
  margin-bottom: 2px;
}

.mode-bar {
  display: flex;
  align-items: center;
  gap: 7px;
  padding: 6px 16px 0;
}

.mode-bar :deep(.n-button) {
  font-size: 11.5px;
}

.drop-hint {
  position: absolute;
  z-index: 60;
  inset: 10px;
  display: grid;
  place-items: center;
  border: 2px dashed var(--brand);
  border-radius: 18px;
  background: var(--drop-bg);
  color: var(--brand-strong);
  pointer-events: none;
}

.drop-card {
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 8px;
  font-size: 15px;
}

.drop-enter-active,
.drop-leave-active {
  transition: opacity .16s ease;
}

.drop-enter-from,
.drop-leave-to {
  opacity: 0;
}

@media (max-width: 380px) {
  .chat-header {
    padding-right: 13px;
    padding-left: 13px;
  }

  .chat-toolbar {
    padding-right: 11px;
    padding-left: 11px;
  }

  .mode-bar {
    padding-right: 12px;
    padding-left: 12px;
  }

  .chat-toolbar :deep(.n-button__content) {
    gap: 4px;
  }
}

@media (prefers-reduced-motion: reduce) {
  .drop-enter-active,
  .drop-leave-active {
    transition: none;
  }
}
</style>
