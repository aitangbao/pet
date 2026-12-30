import test from 'node:test';
import assert from 'node:assert/strict';
import { createRequestGate } from '../src/request-gate.mjs';

test('后发请求先返回时，先发请求不能覆盖新结果', async () => {
  const gate = createRequestGate();
  let resolveOld;
  const oldResponse = new Promise(resolve => { resolveOld = resolve; });
  let state = '';
  const old = gate.begin();
  const oldJob = oldResponse.then(value => { if (gate.isCurrent(old)) state = value; });
  const current = gate.begin();
  if (gate.isCurrent(current)) state = '新表单';
  resolveOld('旧表单');
  await oldJob;
  assert.equal(state, '新表单');
});

test('关闭后旧请求失效，重新打开只接受当前请求', () => {
  const gate = createRequestGate();
  const first = gate.begin();
  gate.cancel();
  assert.equal(gate.isCurrent(first), false);
  const reopened = gate.begin();
  assert.equal(gate.isCurrent(first), false);
  assert.equal(gate.isCurrent(reopened), true);
});
