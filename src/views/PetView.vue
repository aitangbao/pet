<script setup lang="ts">
import { listen, type UnlistenFn } from '@tauri-apps/api/event';
import { getCurrentWindow } from '@tauri-apps/api/window';
import {
  ChatbubbleEllipsesOutline,
  CheckmarkOutline,
  LogInOutline,
  KeyOutline,
  OptionsOutline,
  PauseOutline,
  PlayOutline,
  PowerOutline,
} from '@vicons/ionicons5';
import {
  NDropdown,
  NIcon,
  type DropdownOption,
} from 'naive-ui';
import {
  type Component,
  computed,
  h,
  nextTick,
  onBeforeUnmount,
  onMounted,
  ref,
  shallowRef,
} from 'vue';
import { api, errorText } from '../api';
import { displayShortcut } from '../chat-utils.mjs';
import { advanceWalk, alphaBounds, frameAt } from '../engine.mjs';
import { createRequestGate } from '../request-gate.mjs';
import type { Manifest, Snapshot } from '../types';

const mac = /Mac/.test(navigator.platform);
const canvasRef = ref<HTMLCanvasElement | null>(null);
const snapshot = shallowRef<Snapshot | null>(null);
const error = ref('');
const menuOpen = ref(false);
// 气泡仅显示完成状态，十秒后缩成提示点，重新打开聊天时清除。
const replyReady = ref(false);
const expandedNotice = ref(false);
let noticeTimer: number | undefined;
const menuRequests = createRequestGate();
const menuX = ref(0);
const menuY = ref(0);
const paused = ref(false);
const startupEnabled = ref<boolean | null>(null);
const startupLoading = ref(false);
const startupBusy = ref(false);
const startupRequests = createRequestGate();
const dockHint = ref(false);
const dockHintPosition = ref({ top: 34, left: 120 });

const selected = computed(() => {
  const current = snapshot.value;
  if (!current) return null;
  return current.characters.find(
    character => character.manifest.id === current.selectedId,
  ) ?? current.characters[0] ?? null;
});

const shortcutLabel = computed(() =>
  displayShortcut(snapshot.value?.preferences.shortcut ?? null, mac),
);

function renderIcon(component: Component) {
  return () => h(NIcon, { size: 16 }, { default: () => h(component) });
}

const menuOptions = computed<DropdownOption[]>(() => [
  {
    label: '打开聊天',
    key: 'chat',
    icon: renderIcon(ChatbubbleEllipsesOutline),
  },
  {
    label: `聊天快捷键（${shortcutLabel.value}）…`,
    key: 'shortcut',
    icon: renderIcon(KeyOutline),
  },
  {
    label: '聊天提示词…',
    key: 'prompt',
    icon: renderIcon(OptionsOutline),
  },
  {
    label: startupBusy.value ? '登录时自动启动（设置中…）'
      : startupLoading.value ? '登录时自动启动（读取中…）'
        : startupEnabled.value === null ? '登录时自动启动（不可用）'
          : `登录时自动启动（${startupEnabled.value ? '已开启' : '已关闭'}）`,
    key: 'startup',
    disabled: startupLoading.value || startupBusy.value || startupEnabled.value === null,
    icon: renderIcon(startupEnabled.value ? CheckmarkOutline : LogInOutline),
  },
  { type: 'divider', key: 'divider' },
  {
    label: paused.value ? '继续散步' : '暂停散步',
    key: 'walk',
    icon: renderIcon(paused.value ? PlayOutline : PauseOutline),
  },
  {
    label: '退出 pet',
    key: 'quit',
    icon: renderIcon(PowerOutline),
  },
]);

let disposed = false;
let refreshQueue: Promise<void> = Promise.resolve();
const unlisteners: UnlistenFn[] = [];
let image = new Image();
let activeSprite = '';
let activeManifest: Manifest | null = null;
let spriteToken = 0;
let animationState = 'idle';
let stateUntil = 0;
let walk = { x: 0, velocity: 0 };
let walkTarget = 0;
let nextWalk = 0;
let dragging = false;
let dragSequence = 0;
let origin: { x: number; y: number } | null = null;
let animationTimer: number | undefined;
let dockTimer: ReturnType<typeof setTimeout> | undefined;
let drawing: CanvasRenderingContext2D | null = null;
let last = performance.now();

function report(value: unknown) {
  if (!disposed) error.value = errorText(value);
}

async function perform(action: () => Promise<unknown>) {
  try {
    error.value = '';
    await action();
  } catch (value) {
    report(value);
  }
}

async function updatePet() {
  const character = selected.value;
  if (!character) return;
  const url = character.spriteUrl;
  if (
    activeSprite === url
    && activeManifest?.id === character.manifest.id
    && image.complete
    && image.naturalWidth
  ) return;

  const token = ++spriteToken;
  try {
    const next = new Image();
    next.src = url;
    await next.decode();
    if (disposed || token !== spriteToken) return;
    image = next;
    activeSprite = url;
    activeManifest = character.manifest;
    walk = { x: 0, velocity: 0 };
    walkTarget = 0;
    nextWalk = paused.value ? Number.POSITIVE_INFINITY : 0;
  } catch {
    if (!disposed && token === spriteToken) {
      error.value = '角色图片载入失败，请重新导入角色。';
    }
  }
}

async function refreshNow() {
  snapshot.value = await api.bootstrap();
  await updatePet();
}

function refresh(): Promise<void> {
  const job = refreshQueue.then(refreshNow, refreshNow);
  refreshQueue = job.catch(() => {});
  return job;
}

function scheduleRefresh() {
  void refresh().catch(report);
}

function scheduleDockCheck() {
  clearTimeout(dockTimer);
  dockTimer = setTimeout(checkDock, 500);
}

function checkDock() {
  if (dragging) {
    dockTimer = setTimeout(checkDock, 150);
    return;
  }
  try {
    const body = visibleBody();
    if (body) void perform(() => api.dockPet(body.left, body.right, body.centerY));
  } catch (value) {
    report(value);
  }
}

/** 角色透明留白不参与吸附；拖动预览与收纳使用同一份可见边界。 */
function visibleBody() {
  const canvas = canvasRef.value;
  if (!canvas || !drawing || !activeManifest || !image.naturalWidth) return null;
  const pixels = drawing.getImageData(0, 0, canvas.width, canvas.height);
  const body = alphaBounds(pixels.data, canvas.width, canvas.height);
  if (!body) return null;
  const ratio = canvas.getBoundingClientRect().width / canvas.width;
  return {
    left: body.left * ratio,
    right: body.right * ratio,
    // 使用窗口内的实际角色中心高度，使贴边标签与桌宠在同一水平线上。
    centerY: canvas.offsetTop + (body.top + body.bottom) * ratio / 2,
    // 提示底边位于实际头顶上方 8px，不再固定在透明窗口顶部。
    hintTop: Math.max(34, canvas.offsetTop + body.top * ratio - 8),
    hintLeft: Math.max(45, Math.min(window.innerWidth - 45,
      canvas.offsetLeft + (body.left + body.right) * ratio / 2)),
  };
}

function drawPet() {
  const canvas = canvasRef.value;
  if (!canvas) return;
  if (!drawing) drawing = canvas.getContext('2d');
  const context = drawing;
  if (!context) return;

  const now = performance.now();
  const dt = (now - last) / 1000;
  last = now;
  if (
    !activeManifest
    || !image.complete
    || !image.naturalWidth
  ) return;

  if (
    !paused.value
    && !dragging
    && !menuOpen.value
    && now > nextWalk
  ) {
    walkTarget = Math.random() > 0.5
      ? 0
      : (Math.random() - 0.5) * 60;
    nextWalk = now + 4000 + Math.random() * 5000;
  }
  if (!dragging && !menuOpen.value) {
    walk = advanceWalk(walk, dt, walkTarget);
  }
  const state = now < stateUntil
    ? animationState
    : Math.abs(walk.velocity) > 1
      ? (walk.velocity < 0 ? 'walkLeft' : 'walkRight')
      : 'idle';
  const manifest = activeManifest;
  const frame = frameAt(manifest, state, now / 1000);
  const width = image.naturalWidth / manifest.grid.columns;
  const height = image.naturalHeight / manifest.grid.rows;
  context.clearRect(0, 0, canvas.width, canvas.height);
  context.imageSmoothingEnabled = !manifest.pixelArt;
  context.drawImage(
    image,
    (frame % manifest.grid.columns) * width,
    Math.floor(frame / manifest.grid.columns) * height,
    width,
    height,
    60 + walk.x * 2,
    40,
    360,
    360,
  );
}

/** 每次打开右键菜单读取系统注册状态；旧请求不能覆盖后续切换结果。 */
async function loadStartup() {
  if (startupBusy.value) return;
  const ticket = startupRequests.begin();
  startupLoading.value = true;
  try {
    const status = await api.getStartupStatus();
    if (disposed || !startupRequests.isCurrent(ticket)) return;
    startupEnabled.value = status.enabled;
    if (status.warning) report(status.warning);
  } catch (value) {
    if (!disposed && startupRequests.isCurrent(ticket)) {
      startupEnabled.value = null;
      report(value);
    }
  } finally {
    if (!disposed && startupRequests.isCurrent(ticket)) startupLoading.value = false;
  }
}

/** 菜单点击后立即设置；成功前保持原显示状态，防止重复点击和错误提示已开启。 */
async function toggleStartup() {
  if (startupBusy.value || startupLoading.value || startupEnabled.value === null) return;
  const enabled = !startupEnabled.value;
  startupBusy.value = true;
  startupRequests.cancel();
  try {
    const status = await api.setStartupEnabled(enabled);
    if (!disposed) startupEnabled.value = status.enabled;
  } catch (value) {
    if (!disposed) {
      startupEnabled.value = null;
      report(value);
    }
  } finally {
    if (!disposed) startupBusy.value = false;
  }
}

/** 右击不一定激活透明窗口；先获得原生焦点，才能可靠接收点击桌面后的失焦事件。 */
async function openMenu(x: number, y: number) {
  const ticket = menuRequests.begin();
  try {
    await getCurrentWindow().setFocus();
    // 等待焦点期间如果用户已点到别处，旧请求不能重新打开菜单。
    if (disposed || !menuRequests.isCurrent(ticket)) return;
    menuX.value = Math.max(8, Math.min(Math.round(x) - 28, window.innerWidth - 224));
    menuY.value = Math.max(8, Math.min(Math.round(y), window.innerHeight - 232));
    menuOpen.value = true;
    void loadStartup();
  } catch (value) {
    if (!disposed && menuRequests.isCurrent(ticket)) {
      closeMenu();
      report(value);
    }
  }
}

function closeMenu() {
  menuRequests.cancel();
  menuOpen.value = false;
}

/** 手动控制的下拉菜单需要接收组件的关闭请求，否则 Esc 等行为无法同步可见状态。 */
function handleMenuVisibility(visible: boolean) {
  if (!visible) closeMenu();
}

function handleMenuKeydown(event: KeyboardEvent) {
  if (event.key !== 'Escape' || !menuOpen.value) return;
  event.preventDefault();
  event.stopPropagation();
  closeMenu();
  canvasRef.value?.focus();
}

function handleCanvasContextMenu(event: MouseEvent) {
  event.preventDefault();
  void openMenu(event.clientX, event.clientY);
}

function handleCanvasKeydown(event: KeyboardEvent) {
  if (event.key === 'Enter') {
    event.preventDefault();
    void perform(() => api.showChat());
    return;
  }
  if (event.key === 'ContextMenu' || (event.shiftKey && event.key === 'F10')) {
    event.preventDefault();
    const rect = canvasRef.value?.getBoundingClientRect();
    void openMenu(rect ? rect.width / 2 : 120, rect ? rect.height / 2 : 110);
  }
}

function handlePointerDown(event: PointerEvent) {
  if (event.button !== 0) return;
  origin = { x: event.clientX, y: event.clientY };
  canvasRef.value?.setPointerCapture(event.pointerId);
  animationState = 'happy';
  stateUntil = performance.now() + 1400;
}

function handlePointerMove(event: PointerEvent) {
  if (
    !origin
    || dragging
    || Math.hypot(event.clientX - origin.x, event.clientY - origin.y) < 5
  ) return;
  origin = null;
  dragging = true;
  dockHint.value = false;
  closeMenu();
  const sequence = ++dragSequence;
  // 保留指针捕获，应用内移动不会进入系统窗口平铺；每轮等待 IPC 完成，避免堆积移动请求。
  void perform(async () => {
    let token: string | undefined;
    try {
      const body = visibleBody();
      if (!body) return;
      dockHintPosition.value = { top: body.hintTop, left: body.hintLeft };
      token = await api.beginPetDrag();
      while (!disposed && dragging && sequence === dragSequence) {
        const ready = await api.movePetDrag(token, body.left, body.right, body.centerY);
        if (!disposed && dragging && sequence === dragSequence) dockHint.value = ready;
        await new Promise(resolve => window.setTimeout(resolve, 16));
      }
    } finally {
      try {
        if (token) await api.endPetDrag(token);
      } finally {
        // 结束请求失败时也恢复本地状态，避免后续拖动被永久阻塞。
        if (sequence === dragSequence) {
          dragging = false;
          dockHint.value = false;
          walkTarget = 0;
          clearTimeout(dockTimer);
          if (!disposed) checkDock();
        }
      }
    }
  });
}

function handlePointerEnd() {
  origin = null;
  dragging = false;
  dockHint.value = false;
}

/** 失焦时只收起本窗口菜单并结束拖动，不把焦点抢回桌宠。 */
function handleWindowBlur() {
  closeMenu();
  handlePointerEnd();
}

function handleMenuSelect(key: string | number) {
  closeMenu();
  // 手动下拉菜单关闭后把焦点还给桌宠，键盘用户可以继续用 Enter 或 Shift+F10。
  void nextTick(() => canvasRef.value?.focus());
  switch (key) {
    case 'chat':
      void perform(() => api.showChat());
      break;
    case 'shortcut':
      void perform(() => api.openPreferences('shortcut'));
      break;
    case 'prompt':
      void perform(() => api.openPreferences('prompt'));
      break;
    case 'startup':
      void perform(toggleStartup);
      break;
    case 'walk':
      paused.value = !paused.value;
      walkTarget = 0;
      nextWalk = paused.value ? Number.POSITIVE_INFINITY : 0;
      break;
    case 'quit':
      void perform(() => api.quitApp());
      break;
    default:
      break;
  }
}

async function registerEvents() {
  const register = async (pendingListener: Promise<UnlistenFn>) => {
    const unlisten = await pendingListener;
    if (disposed) unlisten();
    else unlisteners.push(unlisten);
  };
  await Promise.all([
    register(listen('session-changed', scheduleRefresh)),
    register(listen('preferences-changed', scheduleRefresh)),
    register(listen<boolean>('reply-ready', event => {
      window.clearTimeout(noticeTimer);
      replyReady.value = event.payload;
      expandedNotice.value = event.payload;
      if (event.payload) {
        noticeTimer = window.setTimeout(() => { expandedNotice.value = false; }, 10000);
      }
    })),
    register(listen<string>('pet-emotion', event => {
      animationState = event.payload;
      stateUntil = performance.now() + 3500;
    })),
    register(getCurrentWindow().onMoved(scheduleDockCheck)),
    register(getCurrentWindow().onFocusChanged(event => {
      if (!event.payload) handleWindowBlur();
    })),
  ]);
}

onMounted(() => {
  window.addEventListener('blur', handleWindowBlur);
  window.addEventListener('keydown', handleMenuKeydown, true);
  const canvas = canvasRef.value;
  if (canvas) drawing = canvas.getContext('2d');
  animationTimer = window.setInterval(drawPet, 1000 / 30);
  void (async () => {
    try {
      await registerEvents();
    } catch (value) {
      report(value);
    }
    try {
      await refresh();
      error.value = '';
    } catch (value) {
      report(value);
    }
  })();
});

onBeforeUnmount(() => {
  disposed = true;
  window.clearTimeout(noticeTimer);
  startupRequests.cancel();
  dragging = false;
  dragSequence++;
  closeMenu();
  window.removeEventListener('blur', handleWindowBlur);
  window.removeEventListener('keydown', handleMenuKeydown, true);
  if (animationTimer !== undefined) window.clearInterval(animationTimer);
  clearTimeout(dockTimer);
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
  <div class="pet-view">
    <div
      v-if="dockHint"
      class="dock-hint"
      :style="{ top: `${dockHintPosition.top}px`, left: `${dockHintPosition.left}px` }"
      role="status"
    >松开收纳</div>
    <button
      v-if="replyReady && !dockHint && !menuOpen"
      type="button"
      class="reply-notice"
      :class="{ compact: !expandedNotice }"
      title="回复已完成，点击查看"
      aria-label="回复已完成，点击查看"
      @click="perform(() => api.showChat())"
    >
      <NIcon :component="ChatbubbleEllipsesOutline" :size="15" />
      <span v-if="expandedNotice">回复好啦，点击查看</span>
    </button>
    <canvas
      ref="canvasRef"
      class="pet-canvas"
      width="480"
      height="440"
      tabindex="0"
      role="button"
      aria-label="桌宠，双击打开聊天，拖动搬家，右键菜单"
      @dblclick="perform(() => api.showChat())"
      @keydown="handleCanvasKeydown"
      @pointerdown="handlePointerDown"
      @pointermove="handlePointerMove"
      @pointerup="handlePointerEnd"
      @pointercancel="handlePointerEnd"
      @contextmenu="handleCanvasContextMenu"
    />
    <NDropdown
      size="small"
      scrollable
      :style="{ maxHeight: '244px', maxWidth: '224px' }"
      trigger="manual"
      placement="bottom-start"
      :show="menuOpen"
      :x="menuX"
      :y="menuY"
      :options="menuOptions"
      @select="handleMenuSelect"
      @update:show="handleMenuVisibility"
      @clickoutside="closeMenu"
    />
    <div
      v-if="error"
      class="pet-error"
      role="alert"
    >
      {{ error }}
    </div>
  </div>
</template>

<style scoped>
.pet-view {
  position: relative;
  width: 100%;
  height: 100%;
  padding-top: 24px;
  user-select: none;
}

.reply-notice {
  position: absolute;
  z-index: 1;
  top: 12px;
  left: 50%;
  transform: translateX(-50%);
  display: flex;
  align-items: center;
  gap: 5px;
  padding: 7px 12px;
  color: white;
  font-size: 12px;
  white-space: nowrap;
  cursor: pointer;
  border: 1px solid rgb(255 255 255 / 75%);
  border-radius: 18px;
  background: #207b9e;
  box-shadow: 0 3px 9px rgb(10 69 95 / 20%);
}

.reply-notice::after {
  content: '';
  position: absolute;
  bottom: -4px;
  left: calc(50% - 4px);
  width: 8px;
  height: 8px;
  transform: rotate(45deg);
  background: inherit;
}

.reply-notice.compact { padding: 5px; }
.reply-notice:hover { background: #146583; }

.dock-hint {
  position: absolute;
  transform: translate(-50%, -100%);
  padding: 4px 9px;
  border: 1px solid rgb(255 255 255 / 65%);
  border-radius: 12px;
  background: #237da0;
  color: white;
  font-size: 12px;
  line-height: 16px;
  white-space: nowrap;
  pointer-events: none;
}

.pet-canvas {
  display: block;
  width: 240px;
  height: 220px;
  cursor: grab;
  outline: none;
  touch-action: none;
}

.pet-canvas:active {
  cursor: grabbing;
}

.pet-canvas:focus-visible {
  border-radius: 28px;
  outline: 2px solid var(--brand);
  outline-offset: -8px;
}

.pet-error {
  position: absolute;
  right: 0;
  bottom: 0;
  left: 0;
  max-width: 240px;
  padding: 4px 7px;
  border-radius: 6px 6px 0 0;
  background: var(--surface);
  color: var(--danger);
  font-size: 10px;
  line-height: 1.45;
  text-align: center;
}
</style>
