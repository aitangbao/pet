<script setup lang="ts">
import {
  ArrowUpOutline,
  AttachOutline,
  DocumentAttachOutline,
  StopCircleOutline,
} from '@vicons/ionicons5';
import {
  NButton,
  NIcon,
  NInput,
  NImage,
  NTag,
  NTooltip,
  type InputInst,
} from 'naive-ui';
import { computed, ref, watch } from 'vue';
import { api } from '../api';
import { fileSize, composerEnterAction } from '../chat-utils.mjs';
import type { AttachmentInfo } from '../types';

const props = defineProps<{
  modelValue: string;
  attachments: AttachmentInfo[];
  disabled: boolean;
  busy: boolean;
  stopping: boolean;
  quoted: boolean;
  choosing: boolean;
  placeholder: string;
}>();

const emit = defineEmits<{
  'update:modelValue': [value: string];
  send: [];
  stop: [];
  pasteImages: [files: File[]];
  attach: [];
  remove: [attachment: AttachmentInfo];
}>();

const inputRef = ref<InputInst | null>(null);
const canSend = computed(
  () => props.quoted || props.modelValue.trim().length > 0 || props.attachments.length > 0,
);

// 只为待发送的图片创建预览，移除或发送后释放引用；预览失败仍可移除附件。
const previews = ref<Record<string, string>>({});
watch(() => props.attachments, async (items, _, onCleanup) => {
  let stale = false;
  onCleanup(() => { stale = true; });
  const images = items.filter(item => item.kind === 'image');
  const current = previews.value;
  previews.value = {};
  for (const { id } of images) {
    const url = current[id] || await api.previewImage(id).catch(() => '');
    if (stale) return;
    if (url) previews.value[id] = url;
  }
}, { immediate: true });

/** 只拦截图片文件，普通文本粘贴保持输入框的默认行为。 */
function handlePaste(event: ClipboardEvent) {
  const images = Array.from(event.clipboardData?.files ?? []).filter(file => file.type.startsWith('image/'));
  if (!images.length || props.disabled) return;
  event.preventDefault();
  emit('pasteImages', images);
}

// 在输入框外层跟踪组词状态，失焦时清理，避免切换窗口后无法发送。
const composing = ref(false);

/** 选词和换行交给输入框处理，只有独立按下的回车才允许发送。 */
function handleKeydown(event: KeyboardEvent) {
  if (props.disabled) return;
  const action = composerEnterAction(event, composing.value);
  if (action === 'native') return;
  event.preventDefault();
  if (action === 'send' && canSend.value && !props.busy) emit('send');
}

function focus() {
  inputRef.value?.focus();
}

defineExpose({ focus });
</script>

<template>
  <section
    class="composer"
    aria-label="输入消息"
  >
    <div
      v-if="attachments.length"
      class="attachments"
      aria-label="待发送附件"
    >
      <NTag
        v-for="attachment in attachments"
        :key="attachment.id"
        class="attachment-chip"
        type="info"
        size="small"
        round
        :bordered="false"
        :closable="!disabled"
        @close="emit('remove', attachment)"
      >
        <template #icon>
          <NIcon
            :component="DocumentAttachOutline"
            :size="14"
          />
        </template>
        <NImage v-if="previews[attachment.id]" :src="previews[attachment.id]"
          :alt="attachment.name" width="28" height="28" object-fit="cover" />
        <span
          class="attachment-name"
          :title="attachment.name"
        >{{ attachment.name }}</span>
        <span class="attachment-size">{{ fileSize(attachment.size) }}</span>
      </NTag>
      <p class="attachment-notice">
        附件随发送提交给配置的 API；文档解析可能产生费用。
      </p>
    </div>

    <div
      class="input-row"
      @compositionstart.capture="composing = true"
      @compositionend.capture="composing = false"
      @paste.capture="handlePaste"
      @focusout="composing = false"
    >
      <NTooltip>
        <template #trigger>
          <NButton
            class="attach-button"
            circle
            quaternary
            size="small"
            :disabled="disabled || choosing"
            :loading="choosing"
            aria-label="添加文件附件"
            @click="emit('attach')"
          >
            <template #icon>
              <NIcon :component="AttachOutline" />
            </template>
          </NButton>
        </template>
        添加附件，也可把文件拖入窗口
      </NTooltip>

      <NInput
        ref="inputRef"
        class="composer-input"
        type="textarea"
        :value="modelValue"
        :autosize="{ minRows: 1, maxRows: 5 }"
        :maxlength="16000"
        :disabled="disabled"
        :bordered="false"
        :resizable="false"
        :placeholder="placeholder"
        :input-props="{ 'aria-label': '消息内容', autocomplete: 'off' }"
        @update:value="value => emit('update:modelValue', value)"
        @keydown="handleKeydown"
      />
    </div>

    <div class="compose-footer">
      <span class="compose-hint">
        <span><kbd>Enter</kbd> 发送</span>
        <span
          class="hint-separator"
          aria-hidden="true"
        >·</span>
        <span class="hint-newline"><kbd>Shift</kbd> + <kbd>Enter</kbd> 换行</span>
      </span>
      <NButton v-if="busy" size="small" round secondary type="error"
        :loading="stopping" @click="emit('stop')">
        <template #icon><NIcon :component="StopCircleOutline" /></template>
        停止生成
      </NButton>
      <NButton
        v-else
        type="primary"
        size="small"
        round
        :disabled="disabled || !canSend"
        @click="emit('send')"
      >
        <template #icon>
          <NIcon
            :component="ArrowUpOutline"
          />
        </template>
        发送
      </NButton>
    </div>
  </section>
</template>

<style scoped>
.composer {
  margin: 7px 14px 14px;
  padding: 10px 12px 9px;
  border: 1px solid var(--border);
  border-radius: 18px;
  background: var(--surface);
  box-shadow: var(--composer-shadow);
  transition:
    border-color .18s ease,
    box-shadow .18s ease;
}

.composer:focus-within {
  border-color: var(--brand-border);
  box-shadow: var(--composer-shadow-focus);
}

.attachments {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 5px;
  max-height: 122px;
  margin-bottom: 7px;
  overflow-y: auto;
}

.attachment-chip {
  max-width: 100%;
  height: auto;
  min-height: 24px;
  margin: 0;
  padding-top: 3px;
  padding-bottom: 3px;
  color: var(--brand-strong);
  font-size: 11px;
}

.attachment-chip :deep(.n-tag__content) {
  display: flex;
  min-width: 0;
  align-items: center;
  gap: 4px;
}

.attachment-name {
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.attachment-size {
  flex: none;
  color: var(--text-faint);
  font-size: 10px;
}

.attachment-notice {
  width: 100%;
  margin: 0 2px 1px;
  color: var(--text-faint);
  font-size: 10px;
  line-height: 1.5;
}

.input-row {
  display: flex;
  align-items: flex-end;
  gap: 3px;
}

.attach-button {
  flex: none;
  margin-bottom: -2px;
  color: var(--text-muted);
}

.composer-input {
  flex: 1;
  min-width: 0;
  background: transparent;
}

.composer-input :deep(.n-input-wrapper) {
  padding: 1px 0 1px 2px;
}

.composer-input :deep(.n-input__textarea-el),
.composer-input :deep(.n-input__placeholder) {
  padding: 0 2px;
  font-size: 14px;
  line-height: 1.65;
}

.compose-footer {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
  margin-top: 7px;
  padding-left: 2px;
}

.compose-hint {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  min-width: 0;
  overflow: hidden;
  color: var(--text-faint);
  font-size: 10px;
  line-height: 1.5;
  white-space: nowrap;
}

kbd {
  padding: 1px 5px;
  border: 1px solid var(--border);
  border-radius: 4px;
  background: var(--surface-muted);
  color: var(--text-muted);
  font-family: inherit;
  font-size: 9px;
  line-height: 1.35;
}

@media (max-width: 390px) {
  .hint-newline,
  .hint-separator {
    display: none;
  }
}
</style>
