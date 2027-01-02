<script setup lang="ts">
import { ChatbubbleEllipsesOutline } from '@vicons/ionicons5';
import { NIcon } from 'naive-ui';
import { onBeforeUnmount, onMounted, ref } from 'vue';
import { listen, type UnlistenFn } from '@tauri-apps/api/event';
import { api, errorText } from '../api';

const error = ref('');
const replyReady = ref(false);
let disposed = false;
let unlisten: UnlistenFn | undefined;

// 贴边时不展开桌宠、不改变收纳锚点；只在窄标签上显示未读标记。
onMounted(async () => {
  try {
    const remove = await listen<boolean>('reply-ready', event => { replyReady.value = event.payload; });
    if (disposed) remove();
    else unlisten = remove;
  } catch (value) {
    error.value = errorText(value);
  }
});
onBeforeUnmount(() => {
  disposed = true;
  unlisten?.();
});

async function perform(action: () => Promise<unknown>) {
  try {
    error.value = '';
    await action();
  } catch (value) {
    error.value = errorText(value);
  }
}
</script>

<template>
  <div class="edge-view">
    <button
      class="edge-tab"
      type="button"
      :aria-label="replyReady ? '回复已完成，点击查看' : '展开 pet 并打开聊天'"
      :title="error || (replyReady ? '回复已完成，点击查看' : '点击展开并打开聊天；右键仅展开')"
      @click="void perform(() => api.showChat())"
      @contextmenu.prevent="void perform(() => api.restorePet())"
    >
      <span v-if="replyReady" class="unread" aria-hidden="true" />
      <NIcon
        :component="ChatbubbleEllipsesOutline"
        :size="15"
      />
      <span
        v-if="error"
        class="edge-error"
        role="alert"
      >!</span>
    </button>
  </div>
</template>

<style scoped>
.edge-view {
  width: 100vw;
  height: 100vh;
}

.edge-tab {
  position: relative;
  display: grid;
  /* 点击区域跟随贴边窗口，避免缩放后出现空白或裁切。 */
  width: 100%;
  height: 100%;
  padding: 0;
  place-items: center;
  border: 0;
  border-radius: 10px;
  background: linear-gradient(#5796ff, #3174ec);
  box-shadow:
    0 3px 10px rgb(37 99 214 / 24%),
    inset 0 1px 0 rgb(255 255 255 / 25%);
  color: #fff;
  cursor: pointer;
  outline: none;
}

.edge-tab:hover {
  background: linear-gradient(#3c82f6, #2563d6);
}

.edge-tab:focus-visible {
  outline: 2px solid #fff;
  outline-offset: -3px;
}

.unread {
  position: absolute;
  top: 6px;
  width: 8px;
  height: 8px;
  border-radius: 50%;
  background: #ffb14a;
  border: 1px solid white;
}

.edge-error {
  position: absolute;
  right: 1px;
  bottom: 5px;
  display: grid;
  width: 10px;
  height: 10px;
  place-items: center;
  border-radius: 50%;
  background: #fff4e8;
  color: #a35b22;
  font-size: 8px;
  font-weight: 800;
  line-height: 1;
}
</style>
