<script setup lang="ts">
import {
  ChatbubbleEllipsesOutline,
  CheckmarkOutline,
  CopyOutline,
  DesktopOutline,
  ShieldCheckmarkOutline,
} from '@vicons/ionicons5';
import { NAlert, NButton, NIcon } from 'naive-ui';
import { onBeforeUnmount, ref } from 'vue';
import BrandMark from '../components/BrandMark.vue';

const command = 'npm run tauri dev';
const copied = ref(false);
const copyError = ref('');
let copyTimer: ReturnType<typeof setTimeout> | undefined;

async function copyCommand() {
  copyError.value = '';
  try {
    await navigator.clipboard.writeText(command);
    copied.value = true;
    clearTimeout(copyTimer);
    copyTimer = setTimeout(() => {
      copied.value = false;
    }, 1800);
  } catch {
    copyError.value = '复制失败，请手动选择命令。';
  }
}

onBeforeUnmount(() => clearTimeout(copyTimer));
</script>

<template>
  <main class="preview-view">
    <div
      class="preview-glow"
      aria-hidden="true"
    />
    <section class="preview-card">
      <div class="preview-hero">
        <BrandMark
          :size="78"
          class="preview-mark"
        />
        <p class="eyebrow">桌面上的蓝鲸 AI 伙伴</p>
        <h1>pet</h1>
        <p class="lead">
          散步、眨眼，陪你聊聊今天的问题。
        </p>
      </div>

      <NAlert
        type="info"
        :bordered="false"
        :show-icon="true"
      >
        这是桌面应用。浏览器预览不连接 API，也不能读写本地数据。
      </NAlert>

      <div class="command-block">
        <div class="command-copy">
          <span>在项目根目录运行</span>
          <code>{{ command }}</code>
        </div>
        <NButton
          type="primary"
          round
          :title="copied ? '已复制' : '复制启动命令'"
          @click="copyCommand"
        >
          <template #icon>
            <NIcon :component="copied ? CheckmarkOutline : CopyOutline" />
          </template>
          {{ copied ? '已复制' : '复制' }}
        </NButton>
      </div>
      <p
        v-if="copyError"
        class="copy-error"
        role="alert"
      >
        {{ copyError }}
      </p>

      <div class="feature-grid">
        <article>
          <span class="feature-icon"><NIcon :component="DesktopOutline" /></span>
          <div>
            <h2>住在桌面上</h2>
            <p>透明悬浮窗口，角色动画、附近散步和表情回应。</p>
          </div>
        </article>
        <article>
          <span class="feature-icon"><NIcon :component="ChatbubbleEllipsesOutline" /></span>
          <div>
            <h2>随时聊两句</h2>
            <p>DeepSeek 对话、联网搜索、深度思考和文件分析。</p>
          </div>
        </article>
        <article>
          <span class="feature-icon"><NIcon :component="ShieldCheckmarkOutline" /></span>
          <div>
            <h2>数据留在本机</h2>
            <p>配置与聊天记录在本地保存，API Key 不回显到界面。</p>
          </div>
        </article>
      </div>

      <footer class="preview-footer">
        <span>Rust</span>
        <span>Tauri 2</span>
        <span>Vue 3</span>
        <span>TypeScript</span>
        <span>Naive UI</span>
      </footer>
    </section>
  </main>
</template>

<style scoped>
.preview-view {
  position: relative;
  display: grid;
  min-height: 100dvh;
  padding: 40px 20px;
  overflow: hidden auto;
  place-items: center;
  background:
    radial-gradient(circle at 15% 5%, rgb(97 162 255 / 18%), transparent 30rem),
    radial-gradient(circle at 95% 90%, rgb(60 130 246 / 13%), transparent 26rem),
    var(--page-bg);
}

.preview-glow {
  position: fixed;
  top: 8%;
  left: 50%;
  width: 480px;
  height: 480px;
  border-radius: 50%;
  background: rgb(60 130 246 / 10%);
  filter: blur(70px);
  pointer-events: none;
  transform: translateX(-50%);
}

.preview-card {
  position: relative;
  width: min(100%, 610px);
  padding: 38px 40px 28px;
  border: 1px solid var(--border);
  border-radius: 28px;
  background: var(--surface);
  box-shadow: 0 28px 80px rgb(32 65 120 / 12%);
}

.preview-hero {
  margin-bottom: 24px;
  text-align: center;
}

.preview-mark {
  margin-bottom: 17px;
  animation: preview-float 6s ease-in-out infinite;
  filter: drop-shadow(0 15px 24px rgb(60 130 246 / 18%));
}

.eyebrow {
  margin: 0 0 3px;
  color: var(--brand-strong);
  font-size: 11px;
  font-weight: 700;
  letter-spacing: .12em;
}

.preview-hero h1 {
  margin: 0;
  color: var(--text-strong);
  font-size: 37px;
  font-weight: 800;
  letter-spacing: -.045em;
  line-height: 1.15;
}

.lead {
  margin: 8px 0 0;
  color: var(--text-muted);
  font-size: 14px;
}

.command-block {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 14px;
  margin-top: 18px;
  padding: 14px 14px 14px 18px;
  border: 1px solid var(--border);
  border-radius: 16px;
  background: var(--surface-muted);
}

.command-copy {
  display: flex;
  flex-direction: column;
  gap: 3px;
  min-width: 0;
}

.command-copy span {
  color: var(--text-faint);
  font-size: 10.5px;
}

.command-copy code {
  overflow-wrap: anywhere;
  color: var(--text-strong);
  font-family: var(--font-mono);
  font-size: 14px;
  font-weight: 650;
}

.copy-error {
  margin: 7px 3px 0;
  color: var(--danger);
  font-size: 11px;
}

.feature-grid {
  display: grid;
  gap: 13px;
  margin-top: 25px;
}

.feature-grid article {
  display: flex;
  align-items: flex-start;
  gap: 13px;
}

.feature-icon {
  display: grid;
  flex: none;
  width: 37px;
  height: 37px;
  place-items: center;
  border-radius: 12px;
  background: var(--brand-soft);
  color: var(--brand-strong);
  font-size: 20px;
}

.feature-grid h2 {
  margin: 1px 0 2px;
  color: var(--text-strong);
  font-size: 13.5px;
  font-weight: 700;
}

.feature-grid p {
  margin: 0;
  color: var(--text-muted);
  font-size: 12px;
  line-height: 1.65;
}

.preview-footer {
  display: flex;
  flex-wrap: wrap;
  justify-content: center;
  gap: 8px;
  margin-top: 27px;
  padding-top: 18px;
  border-top: 1px solid var(--border);
  color: var(--text-faint);
  font-size: 10.5px;
}

.preview-footer span + span::before {
  margin-right: 8px;
  color: var(--border-strong);
  content: "·";
}

@keyframes preview-float {
  0%,
  100% {
    transform: translateY(0) rotate(-1deg);
  }
  50% {
    transform: translateY(-5px) rotate(1deg);
  }
}

@media (max-width: 540px) {
  .preview-card {
    padding: 30px 22px 24px;
    border-radius: 23px;
  }

  .command-block {
    align-items: flex-start;
    flex-direction: column;
  }
}

@media (prefers-reduced-motion: reduce) {
  .preview-mark {
    animation: none;
  }
}
</style>
