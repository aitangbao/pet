import { invoke, isTauri } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { getCurrentWindow } from '@tauri-apps/api/window';
import type { Character, Snapshot } from './types';
import { advanceWalk, frameAt, alphaBounds } from './engine.mjs';
import { mountChat } from './chat';
import { displayShortcut } from './chat-utils.mjs';
import './style.css';

const root = document.querySelector<HTMLDivElement>('#app')!;
const native = isTauri();
const view = new URLSearchParams(location.search).get('view') ?? 'chat';
const petView = view === 'pet';
let chat: ReturnType<typeof mountChat> | undefined;
let snapshot: Snapshot;
let syncing = Promise.resolve();

/** 后端始终是状态来源，两个窗口通过无内容事件刷新快照，避免在事件中泄露对话。 */
async function refresh() {
  snapshot = await invoke<Snapshot>('bootstrap');
  if (petView) {
    await updatePet();
    const shortcut = document.getElementById('pet-shortcut');
    if (shortcut) shortcut.textContent = `聊天快捷键（${displayShortcut(snapshot.preferences.shortcut, /Mac/.test(navigator.platform))}）…`;
  } else chat?.render(snapshot);
}

function selected(): Character {
  return snapshot.characters.find(c => c.manifest.id === snapshot.selectedId) ?? snapshot.characters[0];
}

/** 所有错误均作为文本渲染，模型正文及导入角色内容不会作为 HTML 执行。 */
function showError(error: unknown) {
  const target = document.querySelector<HTMLElement>('#error');
  if (target) target.textContent = typeof error === 'string' ? error : '操作失败，请重试。';
}

async function perform(action: () => Promise<unknown>) {
  try { showError(''); await action(); } catch (error) { showError(error); }
}

let image = new Image();
let activeSprite = '';
let animationState = 'idle';
let stateUntil = 0;
let walk = { x: 0, velocity: 0 };
let walkTarget = 0;
let nextWalk = 0;
let dragging = false;
let contextOpen = false;

function buildPet() {
  document.body.className = 'pet-page';
  root.innerHTML = `<canvas id="pet" width="480" height="440" tabindex="0" role="button" aria-label="桌宠，双击打开聊天，拖动搬家，右键菜单"></canvas><nav id="pet-menu" hidden><button id="open-chat">打开聊天</button><button id="pet-shortcut">聊天快捷键…</button><button id="pet-prompt">聊天提示词…</button><button id="walk-toggle">暂停散步</button><button id="pet-quit">退出 pet</button></nav><div id="error" role="alert"></div>`;
  const canvas = document.querySelector<HTMLCanvasElement>('#pet')!;
  canvas.addEventListener('dblclick', () => { void perform(() => invoke('show_chat')); });
  canvas.addEventListener('keydown', event => { if (event.key === 'Enter') void perform(() => invoke('show_chat')); });
  let origin: { x: number; y: number } | null = null;
  canvas.addEventListener('pointerdown', event => {
    if (event.button !== 0) return;
    origin = { x: event.clientX, y: event.clientY };
    canvas.setPointerCapture(event.pointerId);
    animationState = 'happy'; stateUntil = performance.now() + 1400;
  });
  canvas.addEventListener('pointermove', event => {
    if (!origin || dragging || Math.hypot(event.clientX - origin.x, event.clientY - origin.y) < 5) return;
    origin = null; dragging = true;
    void perform(async () => {
      try { await getCurrentWindow().startDragging(); }
      finally { dragging = false; walkTarget = 0; }
    });
  });
  canvas.addEventListener('pointerup', () => { origin = null; });
  canvas.addEventListener('pointercancel', () => { origin = null; dragging = false; });
  const menu = document.querySelector<HTMLElement>('#pet-menu')!;
  canvas.addEventListener('contextmenu', event => {
    event.preventDefault(); menu.hidden = false; contextOpen = true;
  });
  document.addEventListener('pointerdown', event => {
    if (!menu.contains(event.target as Node)) { menu.hidden = true; contextOpen = false; }
  });
  document.querySelector('#open-chat')!.addEventListener('click', () => {
    menu.hidden = true; contextOpen = false; void perform(() => invoke('show_chat'));
  });
  let paused = false;
  document.querySelector('#walk-toggle')!.addEventListener('click', event => {
    paused = !paused; walkTarget = 0; nextWalk = paused ? Infinity : 0;
    (event.target as HTMLElement).textContent = paused ? '继续散步' : '暂停散步';
    menu.hidden = true; contextOpen = false;
  });
  for (const [id, section] of [['pet-shortcut', 'shortcut'], ['pet-prompt', 'prompt']]) {
    document.getElementById(id)!.addEventListener('click', () => {
      menu.hidden = true; contextOpen = false;
      void perform(() => invoke('open_preferences', { section }));
    });
  }
  let dockTimer: ReturnType<typeof setTimeout> | undefined;
  void getCurrentWindow().onMoved(() => {
    clearTimeout(dockTimer);
    const checkDock = () => {
      if (dragging) { dockTimer = setTimeout(checkDock, 150); return; }
      const pixels = context.getImageData(0, 0, canvas.width, canvas.height);
      const body = alphaBounds(pixels.data, canvas.width, canvas.height);
      if (body) {
        const ratio = canvas.getBoundingClientRect().width / canvas.width;
        void perform(() => invoke('dock_pet', { bodyLeft: body.left * ratio, bodyRight: body.right * ratio }));
      }
    };
    dockTimer = setTimeout(checkDock, 500);
  }).catch(showError);
  document.querySelector('#pet-quit')!.addEventListener('click', () => { void invoke('quit_app'); });
  let last = performance.now();
  const context = canvas.getContext('2d')!;
  // 30fps 足以播放角色帧；空闲页面不发起后端轮询或跨进程窗口位移。
  setInterval(() => {
    if (!snapshot || !image.complete || !image.naturalWidth) return;
    const now = performance.now(); const dt = (now - last) / 1000; last = now;
    if (now > nextWalk && !dragging && !contextOpen) {
      walkTarget = Math.random() > 0.5 ? 0 : (Math.random() - 0.5) * 60;
      nextWalk = now + 4000 + Math.random() * 5000;
    }
    if (!dragging && !contextOpen) walk = advanceWalk(walk, dt, walkTarget);
    const state = now < stateUntil ? animationState : Math.abs(walk.velocity) > 1 ? (walk.velocity < 0 ? 'walkLeft' : 'walkRight') : 'idle';
    const m = selected().manifest;
    const frame = frameAt(m, state, now / 1000);
    const width = image.naturalWidth / m.grid.columns; const height = image.naturalHeight / m.grid.rows;
    context.clearRect(0, 0, canvas.width, canvas.height);
    context.imageSmoothingEnabled = !m.pixelArt;
    context.drawImage(image, (frame % m.grid.columns) * width, Math.floor(frame / m.grid.columns) * height, width, height,
      60 + walk.x * 2, 40, 360, 360);
  }, 1000 / 30);
}

async function updatePet() {
  const url = selected().spriteUrl;
  if (activeSprite === url) return;
  const next = new Image(); next.src = url; await next.decode();
  image = next; activeSprite = url;
  walk = { x: 0, velocity: 0 }; walkTarget = 0;
}

async function start() {
  if (!native) {
    document.body.className = 'chat-page';
    root.innerHTML = '<section class="preview-note"><h1>pet</h1><p>这是桌面应用。请在终端运行 <code>npm run tauri dev</code>，打开透明桌宠和聊天窗口。</p><p>浏览器预览不连接 API，也不能读写本地数据。</p></section>';
    return;
  }
  if (view === 'edge') {
    document.body.className = 'edge-page';
    root.innerHTML = '<button id="edge-tab" aria-label="展开 pet 并打开聊天" title="点击展开并打开聊天；右键仅展开">≈</button><div id="error" role="alert"></div>';
    document.getElementById('edge-tab')!.addEventListener('click', () => { void perform(() => invoke('show_chat')); });
    document.getElementById('edge-tab')!.addEventListener('contextmenu', event => { event.preventDefault(); void perform(() => invoke('restore_pet')); });
    return;
  }
  if (petView) buildPet(); else chat = mountChat(root, refresh);
  await listen('session-changed', () => { syncing = syncing.then(refresh).catch(showError); });
  await listen('preferences-changed', () => { syncing = syncing.then(refresh).catch(showError); });
  if (chat) {
    await listen('attachments-changed', () => { void chat?.reloadAttachments().catch(showError); });
    await listen<string>('attachment-error', event => showError(event.payload));
    await listen<string>('open-preferences', event => { void chat?.openPreferences(event.payload).catch(showError); });
    await chat.reloadAttachments();
  }
  if (petView) await listen<string>('pet-emotion', event => {
    animationState = event.payload; stateUntil = performance.now() + 3500;
  });
  await refresh();
}

void start().catch(showError);
