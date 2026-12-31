/** WebKit 确认候选词时可能已结束组词，此时仍通过键码 229 标识输入法处理的按键。 */
export function composerEnterAction(event, composing) {
  if (event.key !== 'Enter' || event.shiftKey || event.defaultPrevented
    || composing || event.isComposing || event.keyCode === 229) return 'native';
  // 确认候选词后继续按住回车时，既不发送也不插入换行。
  return event.repeat ? 'ignore' : 'send';
}

/** 只从物理按键编码生成组合键，避免 Option 下输入特殊字符导致注册不一致。 */
export function shortcutFromEvent(event) {
  if (!(event.ctrlKey || event.altKey || event.metaKey)) return null;
  let key = event.code;
  if (/^Key[A-Z]$/.test(key)) key = key.slice(3);
  else if (/^Digit[0-9]$/.test(key)) key = key.slice(5);
  else if (!/^(Space|Enter|Tab|Backspace|Delete|Home|End|PageUp|PageDown|ArrowUp|ArrowDown|ArrowLeft|ArrowRight|F([1-9]|1[0-9]|2[0-4]))$/.test(key)) return null;
  return [event.ctrlKey && 'Ctrl', event.altKey && 'Alt', event.shiftKey && 'Shift', event.metaKey && 'Super', key].filter(Boolean).join('+');
}

/** 组合键的显示按当前平台转换，保存值仍使用跨平台插件接受的语法。 */
export function displayShortcut(value, mac = false) {
  if (!value) return '已关闭';
  return value.replaceAll('CommandOrControl', mac ? '⌘' : 'Ctrl').replaceAll('Super', mac ? '⌘' : 'Win').replaceAll('Alt', mac ? '⌥' : 'Alt').replaceAll('Ctrl', mac ? '⌃' : 'Ctrl').replaceAll('Shift', mac ? '⇧' : 'Shift').replaceAll('Space', '空格');
}

export function fileSize(size) { return size >= 1024 * 1024 ? `${(size / 1024 / 1024).toFixed(1)} MiB` : `${Math.max(1, Math.ceil(size / 1024))} KiB`; }
