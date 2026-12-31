/** 区分输入框原生行为、长按重复事件和发送操作。 */
export function composerEnterAction(
  event: KeyboardEvent,
  composing: boolean,
): 'native' | 'ignore' | 'send';

export function shortcutFromEvent(event: {
  code: string;
  ctrlKey: boolean;
  altKey: boolean;
  shiftKey: boolean;
  metaKey: boolean;
}): string | null;

export function displayShortcut(
  value: string | null | undefined,
  mac?: boolean,
): string;

export function fileSize(size: number): string;
