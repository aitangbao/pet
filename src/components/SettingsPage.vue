<script setup lang="ts">
import { ArrowBackOutline, ChevronDownOutline, CloseOutline, FishOutline, HardwareChipOutline, OptionsOutline } from '@vicons/ionicons5';
import { NAlert, NAutoComplete, NButton, NCheckbox, NIcon, NInput, NModal, NSelect, NSwitch, type InputInst } from 'naive-ui';
import { computed, nextTick, onBeforeUnmount, onMounted, reactive, ref, watch } from 'vue';
import { api, errorText } from '../api';
import { displayShortcut, shortcutFromEvent } from '../chat-utils.mjs';
import { checkUpdates, updates } from '../updates';
import type { AccountBalance, PreferenceSection, Settings, SettingsInput, Snapshot } from '../types';
import AppVersion from './AppVersion.vue';
import BrandMark from './BrandMark.vue';

// 设置页按打开周期挂载，切换栏目保留未提交内容，返回聊天时销毁所有临时输入。
const props = defineProps<{ snapshot: Snapshot; notice: string }>();
const emit = defineEmits<{ close: []; refresh: [] }>();
const sections = [
  { id: 'general', label: '通用', icon: OptionsOutline },
  { id: 'model', label: '模型连接', icon: HardwareChipOutline },
  { id: 'role', label: '角色与提示词', icon: FishOutline },
] as const;
const section = defineModel<PreferenceSection>('section', { required: true });
const error = ref('');
const saving = ref(false);
const importing = ref(false);
const busy = computed(() => saving.value || importing.value);
const initial = props.snapshot.preferences;
const autoCheck = ref(initial.autoCheckUpdates);
const prompt = ref(initial.systemPrompt);
const role = ref(props.snapshot.selectedId);
const character = computed(() => props.snapshot.characters.find(c => c.manifest.id === role.value));
const roles = computed(() => props.snapshot.characters.map(c => ({ value: c.manifest.id, label: c.manifest.displayName })));
const startup = ref<boolean | null>(null);
const startupWarning = ref('');
let originalStartup: boolean | null = null;
let disposed = false;
const mac = /Mac/.test(navigator.platform);
const presets = ['Alt+B', 'Ctrl+Shift+Space', 'CommandOrControl+Shift+J'];
const shortcuts = [
  ...presets.map(value => ({ value, label: displayShortcut(value, mac) })),
  { label: '关闭', value: 'off' },
  { label: '自定义…', value: 'custom' },
];
const choice = ref(!initial.shortcut ? 'off' : presets.includes(initial.shortcut) ? initial.shortcut : 'custom');
const custom = ref(choice.value === 'custom' ? initial.shortcut ?? '' : '');
const input = ref<InputInst | null>(null);
const model = reactive<SettingsInput>({ baseUrl: '', model: '', advancedModel: '', apiKey: '', clearKey: false });
const originalModel = ref<Settings | null>(null);
const modelError = ref('');
const replaceKey = ref(false);
const modelFields = [
  { key: 'model', label: '聊天模型' },
  { key: 'advancedModel', label: '联网 / 附件模型' },
] as const;
const available = ref<string[]>([]);
const balance = ref<AccountBalance | null>(null);
const loadingModels = ref(false);
const loadingBalance = ref(false);
const listError = ref('');
const balanceError = ref('');
const canQuery = computed(() => !busy.value && !model.clearKey && !!model.baseUrl.trim()
  && (!!model.apiKey.trim() || originalModel.value?.keyConfigured));
const official = computed(() => {
  try {
    return new URL(model.baseUrl).origin === 'https://api.deepseek.com';
  } catch {
    return false;
  }
});

// 地址或密钥变更即失效，旧请求的结果和加载状态都不能覆盖新连接。
let revision = 0;
watch(() => [model.baseUrl, model.apiKey, model.clearKey], () => {
  revision++;
  available.value = [];
  balance.value = null;
  loadingModels.value = loadingBalance.value = false;
  listError.value = balanceError.value = '';
});

/** 首次聚焦时获取一次，两个输入框共享列表，手动刷新不改动已选模型。 */
async function loadModels(refresh = false) {
  if (!canQuery.value || loadingModels.value || (!refresh && (available.value.length || listError.value))) return;
  const current = revision;
  loadingModels.value = true;
  listError.value = '';
  try {
    const ids = await api.listModels(model.baseUrl.trim(), model.apiKey);
    if (!disposed && current === revision) available.value = ids;
  } catch (failure) {
    if (!disposed && current === revision) listError.value = errorText(failure);
  } finally {
    if (!disposed && current === revision) loadingModels.value = false;
  }
}

/** 仅点击查询时读取官方账户，不自动轮询、不持久化余额。 */
async function loadBalance() {
  if (!canQuery.value || !official.value || loadingBalance.value) return;
  const current = revision;
  loadingBalance.value = true;
  balance.value = null;
  balanceError.value = '';
  try {
    const data = await api.queryBalance(model.baseUrl.trim(), model.apiKey);
    if (!disposed && current === revision) balance.value = data;
  } catch (failure) {
    if (!disposed && current === revision) balanceError.value = errorText(failure);
  } finally {
    if (!disposed && current === revision) loadingBalance.value = false;
  }
}

// 展开时展示全部可用项，编辑后按关键词筛选，允许手动输入未列出的名称。
const focusedValue = ref('');
function modelOptions(value: string) {
  const term = value === focusedValue.value ? '' : value.trim().toLowerCase();
  return available.value.filter(id => id.toLowerCase().includes(term));
}

// 右键直接切换角色后同步选择，避免保存其他设置时把角色改回旧值。
watch(() => props.snapshot.selectedId, id => { role.value = id; });
watch(() => model.clearKey, clear => { if (clear) model.apiKey = ''; });

/** 系统登录项与模型配置独立加载，任一读取失败仍允许编辑其他栏目。 */
async function loadStartup() {
  startupWarning.value = '';
  try {
    const status = await api.getStartupStatus();
    if (disposed) return;
    startup.value = originalStartup = status.enabled;
    startupWarning.value = status.warning ?? '';
  } catch (failure) {
    if (!disposed) startupWarning.value = errorText(failure);
  }
}

/** 仅读取模型名称、地址和密钥是否已配置，已有密钥不进入前端。 */
async function loadModel() {
  modelError.value = '';
  try {
    const data = await api.getSettings();
    if (disposed) return;
    originalModel.value = data;
    model.baseUrl = data.baseUrl;
    model.model = data.model;
    model.advancedModel = data.advancedModel;
    replaceKey.value = !data.keyConfigured;
  } catch (failure) {
    if (!disposed) modelError.value = errorText(failure);
  }
}
onMounted(() => { void loadStartup(); void loadModel(); });
onBeforeUnmount(() => { disposed = true; model.apiKey = ''; });

function close() {
  if (!busy.value) emit('close');
}

function selectShortcut(value: string) {
  choice.value = value;
  if (value === 'custom') void nextTick(() => input.value?.focus());
}

/** 按物理按键录入，避免 Option 键转换成特殊字符。 */
function capture(event: KeyboardEvent) {
  const key = shortcutFromEvent(event);
  if (!key) return;
  event.preventDefault();
  event.stopPropagation();
  custom.value = key;
  error.value = '';
}

/** 角色包导入是独立的本地文件操作，成功后立即刷新可选列表。 */
async function importRole() {
  if (busy.value) return;
  importing.value = true;
  error.value = '';
  try {
    if (await api.importCharacter()) emit('refresh');
  } catch (failure) {
    error.value = errorText(failure);
  } finally {
    importing.value = false;
  }
}

/** 只提交发生变化的栏目。每项沿用后端独立保存边界，部分失败时明确已生效的内容。 */
async function save() {
  if (busy.value) return;
  const shortcut = choice.value === 'off' ? null : choice.value === 'custom' ? custom.value : choice.value;
  if (shortcut === '') {
    section.value = 'general';
    error.value = '请录入自定义快捷键。';
    return;
  }
  const original = originalModel.value;
  const changedModel = original && (model.baseUrl !== original.baseUrl || model.model !== original.model
    || model.advancedModel !== original.advancedModel || !!model.apiKey.trim() || model.clearKey);
  if (changedModel && (!model.baseUrl.trim() || !model.model.trim() || !model.advancedModel.trim())) {
    section.value = 'model';
    error.value = '请填写 API 地址、聊天模型和联网 / 附件模型。';
    return;
  }
  const completed: string[] = [];
  let target: PreferenceSection = 'general';
  error.value = '';
  saving.value = true;
  try {
    const previous = props.snapshot.preferences;
    if (shortcut !== previous.shortcut || prompt.value.trim() !== previous.systemPrompt
        || autoCheck.value !== previous.autoCheckUpdates) {
      await api.savePreferences({ ...previous, shortcut, systemPrompt: prompt.value.trim(), autoCheckUpdates: autoCheck.value });
      completed.push('聊天偏好');
    }
    if (changedModel) {
      target = 'model';
      await api.saveSettings({ ...model, baseUrl: model.baseUrl.trim() });
      model.apiKey = '';
      model.clearKey = false;
      originalModel.value = null;
      await loadModel();
      completed.push('模型连接');
    }
    if (role.value !== props.snapshot.selectedId) {
      target = 'role';
      await api.selectCharacter(role.value);
      completed.push('角色');
    }
    if (startup.value !== null && startup.value !== originalStartup) {
      target = 'general';
      await api.setStartupEnabled(startup.value);
    }
    emit('close');
  } catch (failure) {
    section.value = target;
    error.value = (completed.length ? completed.join('、') + '已保存。' : '') + errorText(failure);
  } finally {
    saving.value = false;
    emit('refresh');
  }
}
</script>

<template>
  <NModal :show="true" :mask-closable="false" :close-on-esc="!busy"
    :block-scroll="false" @esc="close">
    <div class="settings-page" role="dialog" aria-label="设置" aria-modal="true">
      <nav aria-label="设置分类">
        <div class="identity"><BrandMark :size="36" /><div><strong>pet</strong><AppVersion /></div></div>
        <button v-for="item in sections" :key="item.id" type="button" :disabled="busy"
          :aria-pressed="section === item.id" @click="section = item.id">
          <NIcon :component="item.icon" :size="17" />{{ item.label }}
        </button>
        <button class="back" :disabled="busy" @click="close"><NIcon :component="ArrowBackOutline" />返回聊天</button>
      </nav>
      <main>
        <header>
          <h2>{{ sections.find(item => item.id === section)?.label }}</h2>
          <NButton quaternary circle size="small" aria-label="关闭设置" :disabled="busy" @click="close">
            <NIcon :component="CloseOutline" :size="18" />
          </NButton>
        </header>
        <div :key="section" class="scroll">
          <section v-if="section === 'general'">
            <h3>启动与快捷键</h3>
            <div class="group">
              <div class="row">
                登录时自动启动
                <NSwitch :value="startup === true" :disabled="busy || startup === null" aria-label="登录时自动启动"
                  @update:value="value => startup = value" />
              </div>
              <div v-if="startupWarning" class="row">
                <small>{{ startupWarning }}</small>
                <NButton v-if="startup === null" size="tiny" @click="loadStartup">重试</NButton>
              </div>
              <div class="row">
                打开或隐藏聊天
                <NSelect class="shortcut" :value="choice" :options="shortcuts" :disabled="busy" size="small"
                  :input-props="{ 'aria-label': '全局聊天快捷键' }" @update:value="selectShortcut" />
              </div>
              <div v-if="choice === 'custom'" class="row">
                <NInput ref="input" readonly :value="custom ? displayShortcut(custom, mac) : ''"
                  placeholder="按下包含 Ctrl、Command 或 Alt 的组合键" :disabled="busy" @keydown="capture" />
              </div>
            </div>
            <h3>软件更新</h3>
            <div class="group">
              <div class="row">
                <div>自动检查更新<small>启动时及每 24 小时检查，确认后下载</small></div>
                <NSwitch v-model:value="autoCheck" aria-label="自动检查更新" :disabled="busy" />
              </div>
              <div class="row">
                <span>当前版本 <AppVersion /></span>
                <NButton size="small" :loading="updates.checking" :disabled="busy" @click="checkUpdates(true)">检查更新</NButton>
              </div>
              <div v-if="updates.version || updates.status" class="row" role="status">
                <NButton v-if="updates.version" text type="primary" @click="updates.prompt = updates.version">更新至 v{{ updates.version }}</NButton>
                <small>{{ updates.status }}</small>
              </div>
            </div>
          </section>
          <section v-else-if="section === 'model'">
            <div v-if="modelError">{{ modelError }} <NButton @click="loadModel">重试</NButton></div>
            <small v-else-if="!originalModel">正在读取模型配置…</small>
            <template v-else>
              <div class="row">
                <span>API Key <small>{{ originalModel.keyConfigured ? '已配置，留空保留原密钥' : '尚未配置' }}</small></span>
                <NButton v-if="!replaceKey" size="small" :disabled="busy || model.clearKey" @click="replaceKey = true">更换密钥</NButton>
              </div>
              <NInput v-if="replaceKey" v-model:value="model.apiKey" type="password" autocomplete="off"
                :disabled="busy || model.clearKey" show-password-on="click" placeholder="输入新的 API Key"
                :input-props="{ 'aria-label': 'API Key', autocomplete: 'new-password' }" />
              <label>API 地址<NInput v-model:value="model.baseUrl" :disabled="busy" placeholder="https://api.deepseek.com" /></label>
              <div class="query-actions">
                <NButton size="small" secondary type="primary" :disabled="!canQuery"
                  :loading="loadingModels" @click="loadModels(true)">
                  {{ available.length ? '刷新模型列表' : '获取模型列表' }}
                </NButton>
                <NButton v-if="official" size="small" :loading="loadingBalance" :disabled="!canQuery"
                  @click="loadBalance">{{ balance ? '刷新余额' : '查询余额' }}</NButton>
                <small v-if="available.length">可选 {{ available.length }} 个模型</small>
              </div>
              <small v-if="listError" role="alert">{{ listError }}</small>
              <small v-if="balanceError" role="alert">{{ balanceError }}</small>
              <div v-if="balance" class="balance" role="status">
                <strong>DeepSeek 余额</strong>
                <span v-if="!balance.is_available"> · 账户当前不可用</span>
                <div v-for="info in balance.balance_infos" :key="info.currency">
                  <strong>{{ info.currency }} {{ info.total_balance }}</strong>
                  <small>充值 {{ info.topped_up_balance }}　赠金 {{ info.granted_balance }}</small>
                </div>
                <small v-if="!balance.balance_infos.length">暂无余额明细</small>
              </div>
              <label v-for="field in modelFields" :key="field.key">{{ field.label }}
                <NAutoComplete :value="model[field.key]" :disabled="busy" :options="modelOptions(model[field.key])"
                  :get-show="() => true" :loading="loadingModels" blur-after-select
                  :input-props="{ 'aria-label': field.label, maxlength: 128 }" placeholder="选择或输入模型名称"
                  @focus="focusedValue = model[field.key]; loadModels()"
                  @update:value="value => model[field.key] = value ?? ''">
                  <template #suffix><NIcon :component="ChevronDownOutline" /></template>
                </NAutoComplete>
              </label>
              <NCheckbox v-if="originalModel.keyConfigured" v-model:checked="model.clearKey" :disabled="busy">保存时清除本机密钥</NCheckbox>
              <small>密钥只保存在本机。DEEPSEEK_* 环境变量优先。</small>
            </template>
          </section>
          <section v-else>
            <div class="row">
              <div v-if="character" class="avatar" :style="{
                backgroundImage: 'url(' + character.spriteUrl + ')',
                backgroundSize: character.manifest.grid.columns * 100 + '% ' + character.manifest.grid.rows * 100 + '%',
              }" />
              <NSelect class="roles" v-model:value="role" :options="roles" :disabled="busy" :input-props="{ 'aria-label': '选择角色' }" />
              <NButton size="small" :loading="importing" :disabled="busy" @click="importRole">导入角色</NButton>
            </div>
            <small>导入的角色包会立即保存在本机。</small>
            <div class="row prompt">
              聊天提示词
              <NButton text type="primary" size="small" :disabled="busy" @click="prompt = ''">恢复角色默认</NButton>
            </div>
            <NInput v-model:value="prompt" type="textarea" :autosize="{ minRows: 5, maxRows: 12 }" :maxlength="16000"
              :disabled="busy" placeholder="留空使用当前角色的默认性格" :input-props="{ 'aria-label': '聊天提示词' }" />
            <small>自定义提示词对所有角色生效。</small>
          </section>
        </div>
        <small v-if="notice">{{ notice }}</small>
        <NAlert v-if="error" type="error" closable :show-icon="false" @close="error = ''">{{ error }}</NAlert>
        <footer>
          <NButton :disabled="busy" @click="close">取消</NButton>
          <NButton type="primary" :loading="saving" :disabled="busy" @click="save">保存设置</NButton>
        </footer>
      </main>
    </div>
  </NModal>
</template>

<style scoped>
.settings-page { display: grid; grid-template-columns: 154px minmax(0,1fr); width: 100vw; height: 100dvh; background: var(--surface); color: var(--text-strong); font-size: 13px; }
nav, main { display: flex; flex-direction: column; min-height: 0; }
nav { background: var(--surface-muted); border-right: 1px solid var(--border); padding: 23px 10px 15px; gap: 5px; }
.identity, nav button, header, .row, footer { display: flex; align-items: center; gap: 10px; }
.identity { margin: 0 7px 22px; }
.identity strong { display: block; font-size: 18px; line-height: 1.15; }
nav button { padding: 10px; color: var(--text-muted); font: inherit; background: transparent; border: none; border-radius: 9px; cursor: pointer; }
nav button:hover, nav button[aria-pressed=true] { color: var(--brand-strong); background: var(--brand-soft); }
nav button[aria-pressed=true] { font-weight: 600; }
.back { margin-top: auto; }
main { padding: 0 clamp(16px,4vw,30px); }
header, .row { justify-content: space-between; }
header { padding: 21px 0 14px; }
h2 { font-size: 19px; margin: 0; }
h3 { font-weight: 500; font-size: 12px; color: var(--text-muted); margin: 22px 0 6px; }
h3:first-child { margin-top: 0; }
.scroll { overflow-y: auto; min-height: 0; flex: 1; padding: 2px; }
.group { border-radius: 12px; border: 1px solid var(--border); padding: 0 14px; }
.query-actions { display: flex; align-items: center; flex-wrap: wrap; gap: 8px; }
.balance { margin-top: 10px; padding: 10px 14px; background: var(--brand-soft); border-radius: 10px; overflow-wrap: anywhere; }
.balance div { display: flex; align-items: baseline; justify-content: space-between; flex-wrap: wrap; gap: 4px; }
.row { padding: 12px 0; min-height: 55px; flex-wrap: wrap; }
.row + .row { border-top: 1px solid var(--border); }
.shortcut { width: min(162px,100%); }
small { display: block; color: var(--text-muted); font-size: 12px; margin-top: 4px; }
label { display: grid; gap: 5px; margin: 14px 0; }
.roles { flex: 1; min-width: 100px; }
.avatar { width: 48px; height: 48px; background-repeat: no-repeat; }
.prompt { margin-top: 12px; }
footer { justify-content: flex-end; padding: 16px 0 20px; }
@media(max-width: 525px) {
  .settings-page { grid-template-columns: 1fr; grid-template-rows: auto minmax(0,1fr); }
  nav { flex-direction: row; border-right: none; border-bottom: 1px solid var(--border); padding: 7px; }
  nav button { flex: 1; justify-content: center; white-space: nowrap; padding: 7px 3px; }
  .identity, .back, nav button :deep(.n-icon) { display: none; }
  header { padding: 12px 0; }
  .group { padding: 0 10px; }
  .shortcut { width: 143px; }
  footer { padding: 10px 0; }
  .prompt { margin-top: 2px; min-height: 42px; padding-block: 6px; }
}
</style>
