import test from 'node:test';
import assert from 'node:assert/strict';
import {
  APPLE_EPOCH_OFFSET_SECONDS,
  messageDate,
  messageTime,
  messageDateTime,
} from '../src/message-time.mjs';

function fromLocalDate(date) {
  return date.getTime() / 1000 - APPLE_EPOCH_OFFSET_SECONDS;
}

test('聊天时间把 2001 纪元秒还原为本地时间', () => {
  const local = new Date(2026, 4, 1, 12, 5, 6);
  assert.equal(messageDate(fromLocalDate(local)).getTime(), local.getTime());
  assert.equal(messageDateTime(fromLocalDate(local)), local.toISOString());
  assert.equal(messageTime(Number.NaN), '');
  assert.equal(messageDateTime(Number.NaN), '');
});

test('当天、当年和跨年消息使用不同的可读格式', () => {
  const now = new Date(2026, 4, 1, 18, 0, 0);
  const today = messageTime(fromLocalDate(new Date(2026, 4, 1, 12, 5, 0)), now);
  assert.match(today, /^今天 \d{2}:\d{2}$/);
  const earlier = messageTime(fromLocalDate(new Date(2026, 0, 2, 9, 4, 0)), now);
  assert.match(earlier, /^1月2日 \d{2}:\d{2}$/);
  assert.equal(messageTime(fromLocalDate(new Date(2025, 11, 31, 23, 0, 0)), now), '2025年12月31日');
});
