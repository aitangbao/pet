/** 角色包协议包含网格、状态动画、显示名和聊天性格。 */
export interface Manifest {
  id: string; displayName: string; spokenName?: string; pixelArt: boolean;
  grid: { columns: number; rows: number }; stateFrames: Record<string, number[]>;
  frameDuration: number; walkFrameDuration?: number;
  persona: { greeting: string; systemPrompt: string };
}
export interface Character { manifest: Manifest; spriteUrl: string }
export interface Message { id: string; role: 'user' | 'assistant'; content: string; createdAt: number; attachmentNames?: string[]; searchStatus?: string }
export interface ChatOptions { webSearch: boolean; deepThinking: boolean }
export interface Preferences extends ChatOptions { shortcut: string | null; systemPrompt: string }
export interface Snapshot { characters: Character[]; selectedId: string; messages: Message[]; preferences: Preferences; shortcutWarning: string | null }
export interface Settings { baseUrl: string; model: string; advancedModel: string; keyConfigured: boolean }
export interface AttachmentInfo { id: string; name: string; size: number; kind: string }
