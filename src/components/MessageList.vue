<script setup lang="ts">
import {
  DocumentAttachOutline,
  GlobeOutline,
} from '@vicons/ionicons5';
import { NButton, NIcon, NSpin } from 'naive-ui';
import {
  nextTick,
  onBeforeUnmount,
  onMounted,
  ref,
  watch,
} from 'vue';
import {
  messageDateTime,
  messageTime,
} from '../message-time.mjs';
import type { Character, Message, PendingMessage } from '../types';
import BrandMark from './BrandMark.vue';
import CopyButton from './CopyButton.vue';
import MarkdownContent from './MarkdownContent.vue';

const props = defineProps<{
  messages: Message[];
  character: Character;
  pending: PendingMessage | null;
  editDisabled: boolean;
}>();

const emit = defineEmits<{
  suggest: [text: string];
  edit: [message: Message];
}>();

const scrollEl = ref<HTMLElement | null>(null);
const stickToBottom = ref(true);
let resizeObserver: ResizeObserver | undefined;

const suggestions = [
  '帮我把今天要做的事排个优先级',
  '用简单的话解释一个我好奇的概念',
  '一起想个有趣的小点子',
];

function scrollToBottom(behavior: ScrollBehavior = 'auto') {
  const target = scrollEl.value;
  if (!target) return;
  target.scrollTo({ top: target.scrollHeight, behavior });
  stickToBottom.value = true;
}

function updateStickToBottom() {
  const target = scrollEl.value;
  if (!target) return;
  stickToBottom.value = target.scrollHeight - target.scrollTop - target.clientHeight < 28;
}

// 消息提交或切换角色后回到最新一条；窗口隐藏期间的刷新不打断用户当前阅读位置。
watch(
  () => [
    props.messages.length,
    props.messages.at(-1)?.id,
    props.pending,
    props.character.manifest.id,
  ],
  () => {
    void nextTick(() => scrollToBottom());
  },
  { immediate: true },
);

// 增量输出时仅跟随贴底阅读的用户，向上翻阅历史时不抢滚动位置。
watch(() => props.pending?.answer, () => {
  if (stickToBottom.value) void nextTick(() => scrollToBottom());
});

onMounted(() => {
  const target = scrollEl.value;
  if (!target || typeof ResizeObserver === 'undefined') return;
  // 输入区增高（多行文本或附件）会压缩消息区；只在用户原本停留底部时跟随到底部。
  resizeObserver = new ResizeObserver(() => {
    if (stickToBottom.value) scrollToBottom();
  });
  resizeObserver.observe(target);
});

onBeforeUnmount(() => resizeObserver?.disconnect());

defineExpose({ scrollToBottom });
</script>

<template>
  <main
    ref="scrollEl"
    class="message-scroll"
    aria-live="polite"
    aria-label="聊天记录"
    @scroll="updateStickToBottom"
  >
    <section v-if="!messages.length && !pending" class="welcome">
      <div class="welcome-art">
        <BrandMark :size="76" />
      </div>
      <p class="eyebrow">与{{ character.manifest.displayName }}聊天</p>
      <h2>今天，一起琢磨点什么？</h2>
      <p class="greeting">{{ character.manifest.persona.greeting }}</p>
      <div class="suggestions" aria-label="试试这样问">
        <NButton
          v-for="suggestion in suggestions"
          :key="suggestion"
          class="suggestion"
          size="small"
          round
          secondary
          :bordered="false"
          @click="emit('suggest', suggestion)"
        >
          {{ suggestion }}
        </NButton>
      </div>
    </section>

    <TransitionGroup
      v-else
      name="message"
      tag="div"
      class="message-flow"
    >
      <article
        v-for="message in messages"
        :key="message.id"
        :class="['message', message.role]"
      >
        <div class="message-avatar">
          <BrandMark
            v-if="message.role === 'assistant'"
            :size="30"
          />
          <span
            v-else
            class="user-avatar"
            aria-hidden="true"
          >你</span>
        </div>
        <div class="message-column">
          <div class="message-meta">
            <span class="message-author">
              {{ message.role === 'assistant' ? character.manifest.displayName : '你' }}
            </span>
            <time
              v-if="messageTime(message.createdAt)"
              :datetime="messageDateTime(message.createdAt)"
            >{{ messageTime(message.createdAt) }}</time>
          </div>
          <div class="message-bubble">
            <div
              v-if="message.attachmentNames?.length"
              class="message-files"
            >
              <span
                v-for="(name, index) in message.attachmentNames"
                :key="`${name}-${index}`"
                class="message-file"
              >
                <NIcon
                  :component="DocumentAttachOutline"
                  :size="13"
                />
                <span>{{ name }}</span>
              </span>
            </div>
            <MarkdownContent v-if="message.role === 'assistant'" :content="message.content" />
            <p v-else class="message-text">{{ message.content }}</p>
            <div
              v-if="message.searchStatus"
              class="search-status"
              role="status"
            >
              <NIcon
                :component="GlobeOutline"
                :size="13"
              />
              <span>{{ message.searchStatus }}</span>
            </div>
          </div>
          <div v-if="message.role === 'assistant'" class="message-actions">
            <CopyButton :text="message.content" label="复制回答" />
          </div>
          <div v-else class="message-actions">
            <NButton text size="tiny" :disabled="editDisabled" @click="emit('edit', message)">
              编辑并重发
            </NButton>
          </div>
        </div>
      </article>

      <article
        v-if="pending"
        key="pending-user"
        class="message user"
      >
        <div class="message-avatar">
          <span
            class="user-avatar"
            aria-hidden="true"
          >你</span>
        </div>
        <div class="message-column">
          <div class="message-meta">
            <span class="message-author">你</span>
            <span>刚刚</span>
          </div>
          <div class="message-bubble">
            <div
              v-if="pending.attachmentNames.length"
              class="message-files"
            >
              <span
                v-for="(name, index) in pending.attachmentNames"
                :key="`${name}-${index}`"
                class="message-file"
              >
                <NIcon
                  :component="DocumentAttachOutline"
                  :size="13"
                />
                <span>{{ name }}</span>
              </span>
            </div>
            <p class="message-text">{{ pending.content }}</p>
          </div>
        </div>
      </article>

      <article
        v-if="pending"
        key="pending-assistant"
        class="message assistant"
      >
        <div class="message-avatar">
          <BrandMark :size="30" />
        </div>
        <div class="message-column">
          <div class="message-meta">
            <span class="message-author">{{ character.manifest.displayName }}</span>
            <span>正在回复</span>
          </div>
          <div v-if="pending.answer" class="message-bubble">
            <p class="message-text">{{ pending.answer }}</p>
          </div>
          <div v-else class="message-bubble waiting-bubble">
            <NSpin size="small" />
            <span>{{ pending.waitingText }}</span>
          </div>
        </div>
      </article>
    </TransitionGroup>
  </main>
</template>

<style scoped>
.message-scroll {
  display: flex;
  flex: 1;
  flex-direction: column;
  min-height: 0;
  padding: 12px 18px 14px;
  overflow-x: hidden;
  overflow-y: auto;
  overscroll-behavior: contain;
  scrollbar-color: var(--scroll-thumb) transparent;
  scrollbar-width: thin;
}

.welcome {
  display: flex;
  flex: 1;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  min-height: 100%;
  padding: 16px 4px 24px;
  text-align: center;
}

.welcome-art {
  margin-bottom: 18px;
  animation: welcome-float 6s ease-in-out infinite;
  filter: drop-shadow(0 14px 24px rgb(60 130 246 / 16%));
}

.eyebrow {
  margin: 0 0 6px;
  color: var(--brand-strong);
  font-size: 11px;
  font-weight: 700;
  letter-spacing: .08em;
}

.welcome h2 {
  margin: 0;
  color: var(--text-strong);
  font-size: 20px;
  font-weight: 700;
  letter-spacing: -.02em;
}

.greeting {
  max-width: 330px;
  margin: 9px 0 0;
  color: var(--text-muted);
  font-size: 12.5px;
  line-height: 1.7;
}

.suggestions {
  display: flex;
  flex-wrap: wrap;
  justify-content: center;
  gap: 7px;
  max-width: 365px;
  margin-top: 19px;
}

.suggestion {
  height: auto;
  max-width: 100%;
  padding-top: 5px;
  padding-bottom: 5px;
  color: var(--text-muted);
  font-size: 11.5px;
  font-weight: 500;
  white-space: normal;
}

.message-flow {
  display: flex;
  flex-direction: column;
  gap: 15px;
  min-height: min-content;
}

.message {
  display: flex;
  align-items: flex-start;
  gap: 9px;
  min-width: 0;
}

.message.user {
  flex-direction: row-reverse;
}

.message-avatar {
  flex: none;
  width: 30px;
  height: 30px;
  margin-top: 20px;
}

.user-avatar {
  display: grid;
  width: 30px;
  height: 30px;
  place-items: center;
  border: 1px solid var(--border);
  border-radius: 50%;
  background: var(--surface-muted);
  color: var(--text-muted);
  font-size: 11px;
  font-weight: 700;
}

.message-column {
  display: flex;
  flex-direction: column;
  align-items: flex-start;
  min-width: 0;
  max-width: calc(100% - 39px);
}

.message.user .message-column {
  align-items: flex-end;
}

.message-meta {
  display: flex;
  align-items: baseline;
  gap: 7px;
  height: 20px;
  padding: 0 2px;
  color: var(--text-faint);
  font-size: 10px;
  line-height: 1;
  white-space: nowrap;
}

.message-author {
  color: var(--text-muted);
  font-size: 11px;
  font-weight: 600;
}

.message-bubble {
  max-width: 100%;
  padding: 10px 13px;
  border: 1px solid var(--border);
  border-radius: 4px 16px 16px 16px;
  background: var(--bubble-assistant);
  box-shadow: var(--bubble-shadow);
  color: var(--text);
  font-size: 13.5px;
}

.message.user .message-bubble {
  border-color: var(--bubble-user-border);
  border-radius: 16px 4px 16px 16px;
  background: var(--bubble-user);
  color: var(--bubble-user-text);
}

.message-actions { margin-top: 4px; }

.message-text {
  margin: 0;
  overflow-wrap: anywhere;
  line-height: 1.65;
  white-space: pre-wrap;
}

.message-files {
  display: flex;
  flex-direction: column;
  gap: 4px;
  margin-bottom: 8px;
  padding-bottom: 8px;
  border-bottom: 1px solid var(--border);
}

.message-file {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  min-width: 0;
  color: var(--text-muted);
  font-size: 10.5px;
  line-height: 1.45;
}

.message-file span {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.message.user .message-file {
  color: var(--bubble-user-muted);
}

.message.user .message-files {
  border-bottom-color: var(--bubble-user-border);
}

.search-status {
  display: flex;
  align-items: center;
  gap: 5px;
  margin-top: 8px;
  padding-top: 7px;
  border-top: 1px dashed var(--border);
  color: var(--brand-strong);
  font-size: 10.5px;
  line-height: 1.4;
}

.waiting-bubble {
  display: flex;
  align-items: center;
  gap: 9px;
  min-height: 41px;
  padding-top: 9px;
  padding-bottom: 9px;
  color: var(--text-muted);
  font-size: 12px;
}

.message-enter-active {
  transition:
    opacity .18s ease,
    transform .18s ease;
}

.message-enter-from {
  opacity: 0;
  transform: translateY(6px);
}

/* 占位的临时消息被快照替换时立即退出布局，避免和新消息短暂重叠。 */
.message-leave-active {
  display: none;
}

.message-move {
  transition: transform .18s ease;
}

@keyframes welcome-float {
  0%,
  100% {
    transform: translateY(0) rotate(-1deg);
  }
  50% {
    transform: translateY(-5px) rotate(1deg);
  }
}

@media (prefers-reduced-motion: reduce) {
  .welcome-art {
    animation: none;
  }

  .message-enter-active,
  .message-move {
    transition: none;
  }
}
</style>
