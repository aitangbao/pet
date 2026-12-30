import { invoke } from '@tauri-apps/api/core';
import { getCurrentWindow } from '@tauri-apps/api/window';
import { shortcutFromEvent, displayShortcut, fileSize } from './chat-utils.mjs';
import type { AttachmentInfo, Settings, Snapshot } from './types';

const mac = /Mac/.test(navigator.platform);

/** 聊天视图只接收受限快照；所有模型、文件名、提示词和错误均按文本显示。 */
export function mountChat(root: HTMLElement, refresh: () => Promise<void>) {
  let snapshot: Snapshot;
  let attachments: AttachmentInfo[] = [];
  let busy = false;
  let choosing = false;
  let savingMode = false;
  document.body.className = 'chat-page';
  // 静态模板不含用户数据；动态内容统一使用 textContent/value。
  root.innerHTML = `
    <header><div class="brand-mark">≈</div><div><h1>pet</h1><p>桌面上的小小陪伴</p></div><button id="settings-open" class="icon-button" title="API 设置" aria-label="打开 API 设置">⚙</button></header>
    <section class="toolbar"><select id="character" aria-label="选择角色"></select><button id="import">导入角色</button><button id="preferences-open">聊天设置</button><button id="clear" class="subtle">清空对话</button></section>
    <div id="shortcut-warning" role="status"></div><main id="messages" aria-live="polite" aria-label="聊天记录"></main>
    <div id="error" role="alert"></div>
    <section class="mode-toolbar" aria-label="对话模式"><button id="web-search" type="button" aria-pressed="false">🌐 联网搜索</button><button id="deep-thinking" type="button" aria-pressed="false">◉ 深度思考</button></section>
    <form id="composer"><div id="attachments" aria-label="待发送附件"></div><div class="input-row"><button id="attach" type="button" class="icon-button" title="添加附件，也可将文件拖入窗口" aria-label="添加文件附件">📎</button><textarea id="input" rows="3" maxlength="16000" placeholder="和小蓝泡说点什么…" aria-label="消息内容"></textarea></div><p id="attachment-notice" hidden>附件随发送提交给配置的 API；文档解析可能产生费用。</p><div class="compose-footer"><span>Enter 发送 · Shift + Enter 换行</span><button id="send" type="submit">发送 ↗</button></div></form>
    <div id="drop-hint" hidden>松开以添加文件</div>
    <dialog id="settings"><form id="settings-form"><div class="dialog-title"><h2>连接 DeepSeek</h2><button id="settings-close" type="button" class="icon-button" aria-label="关闭 API 设置">×</button></div><p class="muted">密钥只保存在当前电脑，由 Rust 后端发送请求。</p><label>API 地址<input id="base-url" type="url" required></label><label>聊天模型<input id="model" required maxlength="128"></label><label>联网 / 附件模型<input id="advanced-model" required maxlength="128" placeholder="deepseek-flash"></label><p class="muted">增强功能需 API 和模型支持；默认使用 deepseek-flash。</p><label>API Key<input id="api-key" type="password" autocomplete="off" placeholder="留空保留已有密钥"></label><label class="check-label"><input id="clear-key" type="checkbox">清除已保存的密钥</label><p id="key-status" class="muted"></p><p class="muted">DEEPSEEK_* 环境变量优先于文件配置。</p><div id="settings-error" role="alert"></div><button id="settings-save" type="submit">保存 API 配置</button></form></dialog>
    <dialog id="preferences"><form id="preferences-form"><div class="dialog-title"><h2>聊天设置</h2><button id="preferences-close" type="button" class="icon-button" aria-label="关闭聊天设置">×</button></div><label>全局聊天快捷键<select id="shortcut-preset"><option value="Alt+B">${mac ? '⌥ B' : 'Alt + B'}</option><option value="Ctrl+Shift+Space">${mac ? '⌃ ⇧ 空格' : 'Ctrl + Shift + 空格'}</option><option value="CommandOrControl+Shift+J">${mac ? '⌘ ⇧ J' : 'Ctrl + Shift + J'}</option><option value="off">关闭</option><option value="custom">自定义…</option></select></label><label id="custom-shortcut-row" hidden>点击后按下新的组合键<input id="custom-shortcut" readonly placeholder="例如 Alt+B" aria-label="录入自定义快捷键"></label><p class="muted">在其他应用中按下即可打开或隐藏聊天。自定义组合需包含 Ctrl、Command 或 Alt/Option。</p><label>聊天提示词<textarea id="system-prompt" rows="7" maxlength="16000" placeholder="留空使用当前角色的默认提示词"></textarea></label><button id="reset-prompt" type="button">恢复角色默认</button><p id="prompt-status" class="muted"></p><div id="preferences-error" role="alert"></div><button id="preferences-save" type="submit">保存聊天设置</button></form></dialog>
    <dialog id="clear-dialog"><h2>清空这段对话？</h2><p>将删除本地聊天记录，无法撤销。</p><div class="dialog-actions"><button id="clear-cancel">取消</button><button id="clear-confirm" class="danger">清空</button></div></dialog>`;

  const el = <T extends HTMLElement>(id: string) => document.getElementById(id) as T;
  const input = el<HTMLTextAreaElement>('input');
  const preferencesDialog = el<HTMLDialogElement>('preferences');
  const settingsDialog = el<HTMLDialogElement>('settings');
  const prompt = el<HTMLTextAreaElement>('system-prompt');
  const preset = el<HTMLSelectElement>('shortcut-preset');
  const custom = el<HTMLInputElement>('custom-shortcut');
  const selected = () => snapshot.characters.find(c => c.manifest.id === snapshot.selectedId) ?? snapshot.characters[0];
  const error = (value: unknown) => { el('error').textContent = typeof value === 'string' ? value : '操作失败，请重试。'; };
  const perform = async (action: () => Promise<unknown>) => { try { error(''); await action(); } catch (value) { error(value); } };

  function controls() {
    for (const id of ['send', 'attach', 'character', 'clear', 'import', 'settings-open', 'preferences-open', 'input']) {
      (el(id) as HTMLButtonElement).disabled = busy || choosing;
    }
    for (const id of ['web-search', 'deep-thinking']) (el(id) as HTMLButtonElement).disabled = busy || choosing || savingMode;
    el('send').textContent = busy ? '等待回复…' : '发送 ↗';
    el('attach').textContent = choosing ? '…' : '📎';
    renderAttachments();
  }

  function renderAttachments() {
    el('attachments').replaceChildren(...attachments.map(a => {
      const chip = document.createElement('div'); chip.className = 'attachment-chip';
      const name = document.createElement('span'); name.textContent = `${a.name} · ${fileSize(a.size)}`; name.title = a.name;
      const remove = document.createElement('button'); remove.type = 'button'; remove.textContent = '×'; remove.setAttribute('aria-label', `移除附件 ${a.name}`); remove.disabled = busy || choosing;
      remove.addEventListener('click', () => { void perform(async () => { await invoke('remove_attachment', { id: a.id }); await reloadAttachments(); }); });
      chip.append(name, remove); return chip;
    }));
    el('attachment-notice').hidden = attachments.length === 0;
  }

  async function reloadAttachments() {
    attachments = await invoke<AttachmentInfo[]>('pending_attachments'); renderAttachments();
  }

  async function send() {
    const content = input.value.trim();
    if (busy || choosing || savingMode || (!content && !attachments.length)) return;
    busy = true; input.value = ''; controls(); renderHistory();
    const pending = document.createElement('article'); pending.className = 'bubble user';
    pending.textContent = (attachments.length ? attachments.map(a => `📎 ${a.name}`).join('\n') + '\n' : '') + (content || '请分析附件内容。');
    const waiting = document.createElement('p'); waiting.className = 'waiting'; waiting.textContent = snapshot.preferences.deepThinking ? '正在深度思考并整理回答…' : '正在处理消息和附件…';
    el('messages').append(pending, waiting); waiting.scrollIntoView({ block: 'end' }); error('');
    try { await invoke('send_message', { content }); }
    catch (value) { input.value = content; error(value); }
    finally { busy = false; controls(); await perform(async () => { await refresh(); await reloadAttachments(); }); input.focus(); }
  }

  function renderHistory() {
    const character = selected();
    const select = el<HTMLSelectElement>('character');
    select.replaceChildren(...snapshot.characters.map(c => { const option = document.createElement('option'); option.value = c.manifest.id; option.textContent = c.manifest.displayName; return option; }));
    select.value = snapshot.selectedId;
    input.placeholder = `和${character.manifest.spokenName ?? character.manifest.displayName}说点什么…`;
    el('shortcut-warning').textContent = snapshot.shortcutWarning ?? '';
    el('web-search').setAttribute('aria-pressed', String(snapshot.preferences.webSearch));
    el('deep-thinking').setAttribute('aria-pressed', String(snapshot.preferences.deepThinking));
    el('preferences-open').title = `聊天快捷键：${displayShortcut(snapshot.preferences.shortcut, mac)}`;
    const messages = el('messages'); messages.replaceChildren();
    if (!snapshot.messages.length) {
      const welcome = document.createElement('section'); welcome.className = 'welcome';
      const mark = document.createElement('div'); mark.className = 'welcome-mark'; mark.textContent = '≈';
      const title = document.createElement('h2'); title.textContent = '今天，一起琢磨点什么？';
      const greeting = document.createElement('p'); greeting.textContent = character.manifest.persona.greeting;
      welcome.append(mark, title, greeting); messages.append(welcome);
    }
    for (const message of snapshot.messages) {
      const bubble = document.createElement('article'); bubble.className = `bubble ${message.role}`;
      if (message.attachmentNames?.length) { const files = document.createElement('div'); files.className = 'message-files'; files.textContent = message.attachmentNames.map(n => `📎 ${n}`).join('\n'); bubble.append(files); }
      const content = document.createElement('div'); content.textContent = message.content; bubble.append(content);
      if (message.searchStatus) { const status = document.createElement('small'); status.className = 'search-status'; status.textContent = message.searchStatus; bubble.append(status); }
      messages.append(bubble);
    }
    messages.scrollTop = messages.scrollHeight;
  }

  async function openPreferences(section = '') {
    if (!snapshot || busy) return;
    settingsDialog.close();
    const shortcut = snapshot.preferences.shortcut;
    const known = ['Alt+B', 'Ctrl+Shift+Space', 'CommandOrControl+Shift+J'];
    preset.value = shortcut === null ? 'off' : known.includes(shortcut) ? shortcut : 'custom';
    custom.value = shortcut ?? '';
    el('custom-shortcut-row').hidden = preset.value !== 'custom';
    prompt.value = snapshot.preferences.systemPrompt;
    el('prompt-status').textContent = `留空使用「${selected().manifest.displayName}」的默认性格提示词；自定义内容对全部角色生效。`;
    el('preferences-error').textContent = '';
    if (!preferencesDialog.open) preferencesDialog.showModal();
    if (section === 'prompt') prompt.focus(); else preset.focus();
  }

  document.querySelector('#composer')!.addEventListener('submit', event => { event.preventDefault(); void send(); });
  input.addEventListener('keydown', event => { if (event.key === 'Enter' && !event.shiftKey && !event.isComposing) { event.preventDefault(); void send(); } });
  el('attach').addEventListener('click', () => { void perform(async () => {
    choosing = true; controls();
    try { await invoke('pick_attachments'); await reloadAttachments(); } finally { choosing = false; controls(); }
  }); });
  el('character').addEventListener('change', event => { void perform(async () => { try { await invoke('select_character', { id: (event.target as HTMLSelectElement).value }); } finally { await refresh(); } }); });
  el('import').addEventListener('click', () => { void perform(async () => { await invoke('import_character'); await refresh(); }); });
  el('preferences-open').addEventListener('click', () => { void openPreferences(); });
  el('preferences-close').addEventListener('click', () => preferencesDialog.close());
  preset.addEventListener('change', () => { el('custom-shortcut-row').hidden = preset.value !== 'custom'; if (preset.value === 'custom') custom.focus(); });
  custom.addEventListener('keydown', event => {
    if (event.key === 'Escape') { custom.blur(); return; }
    event.preventDefault(); event.stopPropagation();
    const value = shortcutFromEvent(event);
    if (value) { custom.value = value; el('preferences-error').textContent = ''; }
  });
  el('reset-prompt').addEventListener('click', () => { prompt.value = ''; prompt.focus(); });
  el('preferences-form').addEventListener('submit', event => {
    event.preventDefault();
    const button = el<HTMLButtonElement>('preferences-save'); button.disabled = true;
    const shortcut = preset.value === 'off' ? null : preset.value === 'custom' ? custom.value : preset.value;
    void invoke('save_preferences', { preferences: { ...snapshot.preferences, shortcut, systemPrompt: prompt.value.trim() } })
      .then(async () => { preferencesDialog.close(); await refresh(); })
      .catch(value => { el('preferences-error').textContent = String(value); }).finally(() => { button.disabled = false; });
  });
  for (const [id, field] of [['web-search', 'webSearch'], ['deep-thinking', 'deepThinking']] as const) {
    el(id).addEventListener('click', () => { void perform(async () => {
      savingMode = true; controls();
      try { await invoke('save_chat_options', { options: { webSearch: snapshot.preferences.webSearch, deepThinking: snapshot.preferences.deepThinking, [field]: !snapshot.preferences[field] } }); await refresh(); }
      finally { savingMode = false; controls(); }
    }); });
  }
  const clearDialog = el<HTMLDialogElement>('clear-dialog');
  el('clear').addEventListener('click', () => clearDialog.showModal());
  el('clear-cancel').addEventListener('click', () => clearDialog.close());
  el('clear-confirm').addEventListener('click', () => { clearDialog.close(); void perform(async () => { await invoke('clear_history'); await refresh(); }); });
  el('settings-open').addEventListener('click', () => { void perform(async () => {
    const config = await invoke<Settings>('get_settings');
    el<HTMLInputElement>('base-url').value = config.baseUrl; el<HTMLInputElement>('model').value = config.model;
    el<HTMLInputElement>('advanced-model').value = config.advancedModel; el<HTMLInputElement>('api-key').value = '';
    el<HTMLInputElement>('clear-key').checked = false;
    el('key-status').textContent = config.keyConfigured ? '✓ 已配置密钥，留空即可保留。' : '尚未配置 API Key。';
    el('settings-error').textContent = ''; settingsDialog.showModal();
  }); });
  el('settings-close').addEventListener('click', () => settingsDialog.close());
  settingsDialog.addEventListener('close', () => { el<HTMLInputElement>('api-key').value = ''; });
  el('settings-form').addEventListener('submit', event => {
    event.preventDefault(); const button = el<HTMLButtonElement>('settings-save'); button.disabled = true;
    void invoke('save_settings', { input: { baseUrl: el<HTMLInputElement>('base-url').value, model: el<HTMLInputElement>('model').value, advancedModel: el<HTMLInputElement>('advanced-model').value, apiKey: el<HTMLInputElement>('api-key').value, clearKey: el<HTMLInputElement>('clear-key').checked } })
      .then(() => settingsDialog.close()).catch(value => { el('settings-error').textContent = String(value); }).finally(() => { button.disabled = false; });
  });
  document.addEventListener('keydown', event => { if (event.key === 'Escape' && !document.querySelector('dialog[open]')) void perform(() => getCurrentWindow().hide()); });
  void getCurrentWindow().onDragDropEvent(event => { el('drop-hint').hidden = event.payload.type !== 'over' && event.payload.type !== 'enter'; }).catch(error);

  return { render(value: Snapshot) { snapshot = value; renderHistory(); }, reloadAttachments, openPreferences, error };
}
