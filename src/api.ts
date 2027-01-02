import { Channel, invoke } from '@tauri-apps/api/core';
import { getVersion } from '@tauri-apps/api/app';
import type {
  AccountBalance,
  AttachmentInfo,
  ChatOptions,
  Preferences,
  Settings,
  SettingsInput,
  Snapshot,
  StartupStatus,
} from './types';

/**
 * 所有 Tauri 命令的唯一前端入口。
 * 密钥仅用于保存或主动查询，已有密钥始终留在 Rust 端。
 */
export const api = {
  getAppVersion: () => getVersion(),
  checkForUpdates: () => invoke<string | null>('check_for_updates'),
  /** 更新通道仅接收已下载字节数和总长度，不向前端传递安装包。 */
  installUpdate(version: string, progress: (bytes: [number, number | null]) => void) {
    const channel = new Channel<[number, number | null]>();
    channel.onmessage = progress;
    return invoke<void>('install_update', { version, progress: channel });
  },
  bootstrap: () => invoke<Snapshot>('bootstrap'),
  getStartupStatus: () => invoke<StartupStatus>('get_startup_status'),
  setStartupEnabled: (enabled: boolean) => invoke<StartupStatus>('set_startup_enabled', { enabled }),
  openExternalUrl: (url: string) => invoke<void>('open_external_url', { url }),
  showChat: () => invoke<void>('show_chat'),
  hideChat: () => invoke<void>('hide_chat'),
  selectCharacter: (id: string) => invoke<void>('select_character', { id }),
  importCharacter: () => invoke<boolean>('import_character'),
  /** 每轮独立通道，正文增量不会流入其他会话。 */
  sendMessage(input: {
    content: string;
    conversationId: string;
    requestId: string;
    attachmentIds: string[];
    editId: string | null;
  }, append: (part: string) => void) {
    const onDelta = new Channel<string>();
    onDelta.onmessage = append;
    return invoke<boolean>('send_message', { input, onDelta });
  },
  stopGeneration: (requestId: string) => invoke<void>('stop_generation', { requestId }),
  saveConversation: (current: string, title: string, pinned: boolean) =>
    invoke<void>('save_conversation', { current, title, pinned }),
  switchConversation: (current: string, target: string | null, remove = false) =>
    invoke<string>('switch_conversation', { current, target, delete: remove }),
  pasteImage: (bytes: ArrayBuffer) => invoke<void>('paste_image', bytes),
  previewImage: (id: string) => invoke<string>('preview_image', { id }),
  getSettings: () => invoke<Settings>('get_settings'),
  listModels: (baseUrl: string, apiKey: string) =>
    invoke<string[]>('list_models', { baseUrl, apiKey }),
  queryBalance: (baseUrl: string, apiKey: string) =>
    invoke<AccountBalance>('query_balance', { baseUrl, apiKey }),
  saveSettings: (input: SettingsInput) => invoke<void>('save_settings', { input }),
  openChatAction: (action: 'general' | 'role' | 'new') =>
    invoke<void>('open_chat_action', { action }),
  savePreferences: (preferences: Preferences) =>
    invoke<void>('save_preferences', { preferences }),
  saveChatOptions: (options: ChatOptions) =>
    invoke<void>('save_chat_options', { options }),
  pendingAttachments: () => invoke<AttachmentInfo[]>('pending_attachments'),
  pickAttachments: () => invoke<void>('pick_attachments'),
  removeAttachment: (id: string) => invoke<void>('remove_attachment', { id }),
  quitApp: () => invoke<void>('quit_app'),
  beginPetDrag: () => invoke<string>('begin_pet_drag'),
  movePetDrag: (token: string, bodyLeft: number, bodyRight: number, bodyCenterY: number) =>
    invoke<boolean>('move_pet_drag', { token, bodyLeft, bodyRight, bodyCenterY }),
  endPetDrag: (token: string) => invoke<void>('end_pet_drag', { token }),
  dockPet: (bodyLeft: number, bodyRight: number, bodyCenterY: number) =>
    invoke<boolean>('dock_pet', { bodyLeft, bodyRight, bodyCenterY }),
  restorePet: () => invoke<void>('restore_pet'),
};

/** 后端返回的中文错误可以直接提示；未知异常不回显对象详情。 */
export function errorText(error: unknown): string {
  return typeof error === 'string' && error.trim()
    ? error
    : '操作失败，请重试。';
}
