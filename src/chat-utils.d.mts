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
