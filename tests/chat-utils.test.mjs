import test from 'node:test';
import assert from 'node:assert/strict';
import { composerEnterAction, shortcutFromEvent, displayShortcut, fileSize } from '../src/chat-utils.mjs';

test('快捷键使用物理按键并且要求修饰键，兼容 Option 产生的特殊字符', () => {
  const plain = { code: 'KeyB', key: '∫', ctrlKey: false, altKey: false, metaKey: false, shiftKey: false };
  assert.equal(shortcutFromEvent(plain), null);
  assert.equal(shortcutFromEvent({ ...plain, altKey: true }), 'Alt+B');
  assert.equal(shortcutFromEvent({ ...plain, code: 'Space', ctrlKey: true, shiftKey: true }), 'Ctrl+Shift+Space');
  assert.equal(shortcutFromEvent({ ...plain, code: 'MetaLeft', metaKey: true }), null);
  assert.equal(shortcutFromEvent({ ...plain, code: 'F24', metaKey: true }), 'Super+F24');
});

test('快捷键显示和附件单位明确', () => {
  assert.equal(displayShortcut(null), '已关闭');
  assert.equal(displayShortcut('Alt+B', true), '⌥+B');
  assert.equal(fileSize(10 * 1024 * 1024), '10.0 MiB');
});

test('回车确认候选词后，松开再按才发送', () => {
  const enter = { key: 'Enter', keyCode: 13, isComposing: false, repeat: false };
  assert.equal(composerEnterAction(enter, true), 'native');
  assert.equal(composerEnterAction({ ...enter, isComposing: true }, false), 'native');
  assert.equal(composerEnterAction({ ...enter, keyCode: 229 }, false), 'native');
  assert.equal(composerEnterAction({ ...enter, repeat: true }, false), 'ignore');
  assert.equal(composerEnterAction(enter, false), 'send');
});

test('保留换行、普通输入和已处理的按键', () => {
  assert.equal(composerEnterAction({ key: 'Enter', shiftKey: true }, false), 'native');
  assert.equal(composerEnterAction({ key: 'a' }, false), 'native');
  assert.equal(composerEnterAction({ key: 'Enter', defaultPrevented: true }, false), 'native');
});
