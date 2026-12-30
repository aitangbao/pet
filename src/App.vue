<script setup lang="ts">
import { isTauri } from '@tauri-apps/api/core';
import {
  darkTheme,
  dateZhCN,
  NConfigProvider,
  NGlobalStyle,
  zhCN,
} from 'naive-ui';
import {
  computed,
  defineAsyncComponent,
  onBeforeUnmount,
  onMounted,
  ref,
  watchEffect,
} from 'vue';
import { darkThemeOverrides, lightThemeOverrides } from './theme';

const ChatView = defineAsyncComponent(() => import('./views/ChatView.vue'));
const PetView = defineAsyncComponent(() => import('./views/PetView.vue'));
const EdgeView = defineAsyncComponent(() => import('./views/EdgeView.vue'));
const PreviewView = defineAsyncComponent(() => import('./views/PreviewView.vue'));

const requested = new URLSearchParams(window.location.search).get('view');
/** 浏览器只展示说明页；桌面窗口按查询参数选择视图，未知参数回到聊天。 */
const view = !isTauri()
  ? 'preview'
  : requested === 'pet'
    ? 'pet'
    : requested === 'edge'
      ? 'edge'
      : 'chat';

watchEffect(() => {
  document.body.dataset.view = view;
});

// 主题只跟随系统外观，不改写任何后端偏好或配置文件。
const colorScheme = window.matchMedia('(prefers-color-scheme: dark)');
const isDark = ref(colorScheme.matches);
const handleColorScheme = (event: MediaQueryListEvent) => {
  isDark.value = event.matches;
};
let stopColorScheme: (() => void) | undefined;
onMounted(() => {
  if (typeof colorScheme.addEventListener === 'function') {
    colorScheme.addEventListener('change', handleColorScheme);
    stopColorScheme = () => colorScheme.removeEventListener('change', handleColorScheme);
  } else {
    // 兼容旧版 WKWebView 只提供已废弃的 MediaQueryList 监听接口。
    colorScheme.addListener(handleColorScheme);
    stopColorScheme = () => colorScheme.removeListener(handleColorScheme);
  }
});
onBeforeUnmount(() => stopColorScheme?.());
watchEffect(() => {
  document.documentElement.dataset.theme = isDark.value ? 'dark' : 'light';
});

const theme = computed(() => (isDark.value ? darkTheme : null));
const themeOverrides = computed(() =>
  isDark.value ? darkThemeOverrides : lightThemeOverrides,
);
</script>

<template>
  <NConfigProvider
    :theme="theme"
    :theme-overrides="themeOverrides"
    :locale="zhCN"
    :date-locale="dateZhCN"
  >
    <NGlobalStyle />
    <ChatView v-if="view === 'chat'" />
    <PetView v-else-if="view === 'pet'" />
    <EdgeView v-else-if="view === 'edge'" />
    <PreviewView v-else />
  </NConfigProvider>
</template>
