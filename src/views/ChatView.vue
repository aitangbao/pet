<script setup lang="ts">
import { listen, type UnlistenFn } from '@tauri-apps/api/event';
import { getCurrentWindow } from '@tauri-apps/api/window';
import {
  AddOutline,
  CreateOutline,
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
  NInput,
  NModal,
  NSwitch,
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
import { openRelease, updates, useAutoUpdates } from '../updates';
import { displayShortcut } from '../chat-utils.mjs';
import type {
  AttachmentInfo,
  Character,
  Message,
  PendingMessage,
  PreferenceSection,
  Snapshot,
} from '../types';

const mac = /Mac/.test(navigator.platform);

const snapshot = ref<Snapshot | null>(null);
const attachments = ref<AttachmentInfo[]>([]);
const draft = ref('');
useAutoUpdates(() => snapshot.value?.preferences.autoCheckUpdates);

// 历史编辑和原会话草稿分开，取消编辑或回到原会话时保留未发送的草稿。
const editing = ref<{ id: string; text: string; hadFiles: boolean } | null>(null);
const composerText = computed({
  get: () => editing.value?.text ?? draft.value,
  set: (value: string) => {
    if (editing.value) editing.value.text = value;
    else draft.value = value;
  },
});
const conversationOpen = ref(false);
const conversationTitle = ref('');
const conversationPinned = ref(false);
const conversationError = ref('');
const conversationId = ref('');
// 文字草稿仅在应用运行期间按会话保留。
const drafts = new Map<string, string>();
const activeRequest = ref('');
const stopping = ref(false);
const canStop = ref(false);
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
    const previous = snapshot.value?.conversationId;
    if (previous && previous !== next.conversationId) {
      if (next.conversations.some(item => item.id === previous)) {
        drafts.set(previous, draft.value);
      } else {
        drafts.delete(previous);
      }
      editing.value = null;
      draft.value = drafts.get(next.conversationId) ?? '';
      drafts.delete(next.conversationId);
    }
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
  [focusRequested, composerRef, locked, settingsOpen, preferencesOpen, conversationOpen, clearOpen],
  () => {
    if (!focusRequested.value) return;
    // 设置和确认弹窗优先处理键盘输入，关闭后也不补执行过期的聚焦请求。
    if (settingsOpen.value || preferencesOpen.value || conversationOpen.value || clearOpen.value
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

/** 保存时携带打开弹窗时的编号，防止异步刷新后写错会话。 */
function manageConversation() {
  const current = snapshot.value?.conversations.find(item => item.id === snapshot.value?.conversationId);
  if (!current || locked.value) return;
  conversationId.value = current.id;
  conversationTitle.value = current.customTitle;
  conversationPinned.value = current.pinned;
  conversationError.value = '';
  conversationOpen.value = true;
}

async function saveConversation() {
  if (locked.value) return false;
  switching.value = true;
  try {
    await api.saveConversation(conversationId.value, conversationTitle.value.trim(), conversationPinned.value);
    await refresh();
    conversationOpen.value = false;
    return true;
  } catch (failure) {
    conversationError.value = errorText(failure);
    return false;
  } finally {
    switching.value = false;
  }
}

/** 编辑只带回用户正文；未提交附件不自动混入历史问题。 */
function editQuestion(message: Message) {
  if (locked.value || editing.value || message.role !== 'user') return;
  if (attachments.value.length) {
    report('请先发送或移除当前草稿的附件，再编辑历史问题。');
    return;
  }
  editing.value = { id: message.id, text: message.content, hadFiles: !!message.attachmentNames?.length };
  error.value = '';
  focusRequested.value = true;
}

function cancelEdit() {
  if (locked.value) return;
  if (attachments.value.length) {
    report('请先移除编辑期间添加的附件。');
    return;
  }
  editing.value = null;
  error.value = '';
  focusRequested.value = true;
}

/** 生成期间仅展示重发所用的上下文，失败后恢复显示完整原对话。 */
const displayedMessages = computed(() => {
  const messages = snapshot.value?.messages ?? [];
  if (!editing.value || !visiblePending.value) return messages;
  const index = messages.findIndex(item => item.id === editing.value?.id);
  return index < 0 ? messages : messages.slice(0, index);
});

/** 服务端串行切换并校验原会话编号，成功后再更新草稿。 */
async function changeConversation(target: string | null) {
  const current = snapshot.value?.conversationId;
  if (!current || locked.value || editing.value || current === target) return;
  switching.value = true;
  error.value = '';
  try {
    await api.switchConversation(current, target);
    await refresh();
    focusRequested.value = true;
  } catch (failure) {
    report(failure);
  } finally {
    switching.value = false;
  }
}

/** 浏览器粘贴事件只传递本次选中的图片，大小与格式由 Rust 再次检查。 */
async function pasteImages(files: File[]) {
  if (locked.value) return;
  choosing.value = true;
  error.value = '';
  try {
    if (files.length + attachments.value.length > 5) throw '每次最多添加 5 个附件。';
    for (const file of files) {
      if (file.size > 10 * 1024 * 1024) throw '单张图片不能超过 10 MiB。';
      await api.pasteImage(await file.arrayBuffer());
    }
    await reloadAttachments();
  } catch (failure) {
    report(failure);
  } finally {
    choosing.value = false;
    focusRequested.value = true;
  }
}

/** 取消只作用于当前编号；请求结束前仍禁止重复发送。 */
async function stopGeneration() {
  if (!canStop.value || !activeRequest.value || stopping.value) return;
  stopping.value = true;
  try {
    await api.stopGeneration(activeRequest.value);
  } catch (failure) {
    stopping.value = false;
    report(failure);
  }
}

async function sendMessage() {
  if (locked.value || !snapshot.value) return;
  const original = composerText.value;
  const editId = editing.value?.id ?? null;
  const content = original.trim();
  if (!content && !attachments.value.length) return;
  if (Array.from(content).length > 16000) {
    report('消息不能超过 16000 个字符。');
    return;
  }
  const current = snapshot.value;
  const requestId = crypto.randomUUID();
  activeRequest.value = requestId;
  pending.value = {
    answer: '',
    content: content || '请分析附件内容。',
    attachmentNames: attachments.value.map(attachment => attachment.name),
    waitingText: current.preferences.deepThinking
      ? '正在深度思考并整理回答…'
      : '正在处理消息和附件…',
    baseLastMessageId: current.messages.at(-1)?.id ?? null,
  };
  composerText.value = '';
  error.value = '';
  busy.value = true;
  try {
    const saved = await api.sendMessage(
      {
        content,
        conversationId: current.conversationId,
        requestId,
        editId,
        attachmentIds: attachments.value.map(item => item.id),
      },
      part => {
        if (activeRequest.value !== requestId || !pending.value) return;
        canStop.value = true;
        pending.value.answer += part;
      },
    );
    canStop.value = false;
    if (!saved) {
      composerText.value = original;
      return;
    }
    try {
      await Promise.all([refresh(), reloadAttachments()]);
    } catch (failure) {
      report(failure);
    }
  } catch (failure) {
    // 发送失败时恢复原文；附件由后端保留，并同步回界面。
    composerText.value = original;
    report(failure);
    void reloadAttachments().catch(report);
  } finally {
    activeRequest.value = '';
    canStop.value = false;
    stopping.value = false;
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
  error.value = '';
  void refresh().then(() => { focusRequested.value = true; }).catch(report);
}

function handleWindowKeydown(event: KeyboardEvent) {
  if (event.key !== 'Escape' || event.defaultPrevented || event.isComposing) return;
  // 捕获阶段先于 Naive UI 的弹窗 Esc 处理，弹窗打开时不能连带隐藏整个聊天窗口。
  if (settingsOpen.value || preferencesOpen.value || conversationOpen.value || clearOpen.value) return;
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
        <NSelect
          class="conversation-select"
          size="small"
          :value="snapshot.conversationId"
          :options="snapshot.conversations.map(item => ({ value: item.id, label: (item.pinned ? '📌 ' : '') + item.title }))"
          :disabled="locked || !!editing"
          :input-props="{ 'aria-label': '切换会话' }"
          @update:value="changeConversation"
        />
        <NButton size="small" circle quaternary :disabled="locked"
          title="重命名或置顶当前会话" aria-label="重命名或置顶当前会话" @click="manageConversation">
          <template #icon><NIcon :component="CreateOutline" /></template>
        </NButton>
        <NButton size="small" circle secondary type="primary" :disabled="locked || !!editing"
          title="新建会话" aria-label="新建会话" @click="changeConversation(null)">
          <template #icon><NIcon :component="AddOutline" /></template>
        </NButton>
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
              aria-label="删除当前会话"
              title="删除当前会话"
              :disabled="locked || !!editing"
              @click="clearOpen = true"
            >
              <template #icon>
                <NIcon :component="TrashOutline" />
              </template>
            </NButton>
          </template>
          删除当前会话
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

      <div v-if="snapshot.preferences.autoCheckUpdates && updates.version && updates.dismissed !== updates.version"
        class="info-strip" role="status">
        <span>发现新版 pet v{{ updates.version }}</span>
        <NButton size="tiny" type="primary" secondary @click="openRelease().catch(report)">查看更新</NButton>
        <NButton size="tiny" quaternary @click="updates.dismissed = updates.version">稍后</NButton>
      </div>
      <MessageList
        :messages="displayedMessages"
        :edit-disabled="locked || !!editing"
        @edit="editQuestion"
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

      <div v-if="editing && !busy" class="info-strip" role="status">
        <span>编辑历史问题 · 发送后另存为新会话{{ editing.hadFiles ? '。原附件需重新添加。' : '' }}</span>
        <NButton size="tiny" quaternary :disabled="locked" @click="cancelEdit">取消编辑</NButton>
      </div>
      <ComposerBox
        ref="composerRef"
        v-model="composerText"
        :attachments="attachments"
        :disabled="locked"
        :busy="busy"
        :stopping="stopping || !canStop"
        @stop="stopGeneration"
        @paste-images="pasteImages"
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

      <NModal v-model:show="conversationOpen" preset="dialog" title="管理当前会话"
        :show-icon="false" positive-text="保存" negative-text="取消"
        :loading="switching" :closable="!switching" :mask-closable="!switching"
        :close-on-esc="!switching" :negative-button-props="{ disabled: switching }"
        @positive-click="saveConversation">
        <NInput v-model:value="conversationTitle" :maxlength="60" :disabled="switching"
          placeholder="会话名称，留空使用首条问题" :input-props="{ 'aria-label': '会话名称' }" />
        <div class="pin-setting">
          置顶此会话
          <NSwitch v-model:value="conversationPinned" :disabled="switching" size="small" aria-label="置顶此会话" />
        </div>
        <NAlert v-if="conversationError" type="error">{{ conversationError }}</NAlert>
      </NModal>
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
        :current="snapshot.conversationId"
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

.info-strip, .pin-setting {
  display: flex;
  align-items: center;
  gap: 8px;
  font-size: 12px;
}
.pin-setting { justify-content: space-between; margin: 14px 0; }
.info-strip {
  background: var(--surface-muted);
  color: var(--text-muted);
  border-radius: 10px;
  padding: 6px 10px;
  margin: 6px 14px 0;
}
.info-strip > span { flex: 1; }
.conversation-select {
  flex: 1;
  min-width: 75px;
  max-width: 230px;
  margin-left: auto;
}

@media (max-width: 490px) {
  .brand-lockup > div { display: none; }
  .chat-header { gap: 6px; }
}

.chat-header > :last-child {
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
