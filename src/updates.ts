import { reactive, watch } from 'vue';
import { api, errorText } from './api';

/** 聊天页和设置弹窗共享一次检查；关闭提醒只影响本次运行中已看到的版本。 */
export const updates = reactive({
  checking: false,
  prompt: '',
  installing: false,
  downloaded: 0,
  total: 0,
  failure: '',
  version: '',
  dismissed: '',
  status: '',
});

let pending: Promise<boolean> | null = null;

/** 手动和定时检查复用同一个请求，失败只在设置中提示，不打断聊天。 */
export async function checkUpdates(manual = false): Promise<boolean> {
  if (updates.prompt) return true;
  const ok = await checkOnce();
  if (ok && updates.version && (manual || updates.version !== updates.dismissed)) {
    updates.prompt = updates.version;
  }
  return ok;
}

function checkOnce(): Promise<boolean> {
  if (pending) return pending;
  updates.checking = true;
  updates.status = '';
  pending = api.checkForUpdates().then(version => {
    updates.version = version ?? '';
    updates.status = version ? '' : '未发现新版本';
    return true;
  }).catch(error => {
    updates.status = errorText(error);
    return false;
  }).finally(() => {
    pending = null;
    updates.checking = false;
  });
  return pending;
}

/** 仅由常驻聊天窗口调度；关闭开关或卸载时取消计时，失败一小时后再试。 */
export function useAutoUpdates(enabled: () => boolean | undefined) {
  watch(enabled, (active, _, onCleanup) => {
    if (!active) return;
    let stopped = false;
    let timer: number | undefined;
    onCleanup(() => {
      stopped = true;
      window.clearTimeout(timer);
    });
    async function run() {
      const ok = await checkUpdates();
      if (!stopped) timer = window.setTimeout(run, (ok ? 24 : 1) * 3600000);
    }
    void run();
  }, { immediate: true });
}

/** 锁定用户确认的版本，下载期间禁止重复提交或关闭确认框。 */
export async function installUpdate() {
  if (updates.installing || !updates.prompt) return;
  updates.installing = true;
  updates.failure = '';
  updates.downloaded = updates.total = 0;
  try {
    await api.installUpdate(updates.prompt, ([received, total]) => {
      updates.downloaded = received;
      updates.total = total ?? 0;
    });
  } catch (error) {
    updates.failure = errorText(error);
    updates.installing = false;
  }
}

export function postponeUpdate() {
  if (updates.installing) return;
  updates.dismissed = updates.prompt;
  updates.prompt = updates.failure = '';
}

/** 只拼接后端校验过的版本号，用户主动点击后在系统浏览器打开。 */
export function openRelease() {
  return api.openExternalUrl('https://github.com/aitangbao/pet/releases/tag/v' + updates.version);
}
