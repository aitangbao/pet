<script setup lang="ts">
import { ChatbubbleEllipsesOutline } from '@vicons/ionicons5';
import { NIcon } from 'naive-ui';
import { ref } from 'vue';
import { api, errorText } from '../api';

const error = ref('');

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
      aria-label="展开 pet 并打开聊天"
      :title="error || '点击展开并打开聊天；右键仅展开'"
      @click="void perform(() => api.showChat())"
      @contextmenu.prevent="void perform(() => api.restorePet())"
    >
      <NIcon
        :component="ChatbubbleEllipsesOutline"
        :size="11"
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
  width: 100%;
  height: 100%;
}

.edge-tab {
  position: relative;
  display: grid;
  width: 14px;
  height: 40px;
  padding: 0;
  place-items: center;
  border: 0;
  border-radius: 7px;
  background: linear-gradient(#58b6d5, #2c86b2);
  box-shadow:
    0 3px 10px rgb(25 104 139 / 24%),
    inset 0 1px 0 rgb(255 255 255 / 25%);
  color: #fff;
  cursor: pointer;
  outline: none;
}

.edge-tab:hover {
  background: linear-gradient(#4aaccc, #247ca6);
}

.edge-tab:focus-visible {
  outline: 2px solid #fff;
  outline-offset: -3px;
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
