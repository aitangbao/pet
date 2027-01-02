/** 角色包协议包含网格、状态动画、显示名和聊天性格。 */
export interface Manifest {
  id: string;
  displayName: string;
  spokenName?: string;
  pixelArt: boolean;
  grid: { columns: number; rows: number };
  stateFrames: Record<string, number[]>;
  frameDuration: number;
  walkFrameDuration?: number;
  persona: { greeting: string; systemPrompt: string };
}

export interface Character {
  manifest: Manifest;
  spriteUrl: string;
}

export interface Message {
  id: string;
  role: 'user' | 'assistant';
  content: string;
  createdAt: number;
  attachmentNames?: string[];
  searchStatus?: string;
}

export interface ChatOptions {
  webSearch: boolean;
  deepThinking: boolean;
}

export interface Preferences extends ChatOptions {
  shortcut: string | null;
  autoCheckUpdates: boolean;
  systemPrompt: string;
}

export interface Snapshot {
  conversationId: string;
  conversations: { id: string; title: string; customTitle: string; pinned: boolean }[];
  characters: Character[];
  selectedId: string;
  messages: Message[];
  preferences: Preferences;
  shortcutWarning: string | null;
}

/** 设置接口只返回密钥是否已配置，已有密钥不会回传给前端。 */
export interface Settings {
  baseUrl: string;
  model: string;
  advancedModel: string;
  keyConfigured: boolean;
}

/** 按币种保留服务端金额精度，不参与前端浮点运算。 */
export interface AccountBalance {
  is_available: boolean;
  balance_infos: Array<{
    currency: string;
    total_balance: string;
    granted_balance: string;
    topped_up_balance: string;
  }>;
}

export interface SettingsInput {
  baseUrl: string;
  model: string;
  advancedModel: string;
  apiKey: string;
  clearKey: boolean;
}

export interface AttachmentInfo {
  id: string;
  name: string;
  size: number;
  kind: string;
}

export type PreferenceSection = 'general' | 'model' | 'role';

/** 发送中的本地占位消息，只用于界面即时反馈，不写入持久化历史。 */
export interface PendingMessage {
  content: string;
  attachmentNames: string[];
  answer: string;
  waitingText: string;
  baseLastMessageId: string | null;
}

/** 自动启动状态直接读取操作系统；warning 用于展示首次注册未完成的原因。 */
export interface StartupStatus {
  enabled: boolean;
  warning: string | null;
}
