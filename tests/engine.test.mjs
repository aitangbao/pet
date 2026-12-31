import test from 'node:test';
import assert from 'node:assert/strict';
import { advanceWalk, frameAt, alphaBounds } from '../src/engine.mjs';

test('漫步始终留在家附近，恢复挂起不会瞬移，并可平滑回家', () => {
  let current = { x: 0, velocity: 0 };
  const resumed = advanceWalk(current, 3600, 100);
  assert.ok(resumed.x < 2);
  for (let i = 0; i < 1200; i++) {
    current = advanceWalk(current, 1 / 60, 100);
    assert.ok(Math.abs(current.x) <= 30);
  }
  for (let i = 0; i < 1200; i++) current = advanceWalk(current, 1 / 60, 0);
  assert.ok(Math.abs(current.x) < 0.5);
  assert.ok(Math.abs(current.velocity) < 0.1);
});

test('动画按角色状态循环，缺失状态回退待机，走路使用独立间隔', () => {
  const manifest = { stateFrames: { idle: [0, 1], walkLeft: [4, 5] }, frameDuration: 0.2, walkFrameDuration: 0.1 };
  assert.equal(frameAt(manifest, 'unknown', 0.25), 1);
  assert.equal(frameAt(manifest, 'idle', 0.4), 0);
  assert.equal(frameAt(manifest, 'walkLeft', 0.15), 5);
});

test('可见边界忽略透明留白和低透明度阴影，完全透明时不触发收纳', () => {
  const data = new Uint8ClampedArray(4 * 4 * 2);
  assert.equal(alphaBounds(data, 4, 2), null);
  data[3] = 10;
  data[(1 * 4 + 1) * 4 + 3] = 255;
  data[(1 * 4 + 2) * 4 + 3] = 255;
  assert.deepEqual(alphaBounds(data, 4, 2), { left: 1, right: 3, top: 1, bottom: 2 });
});
