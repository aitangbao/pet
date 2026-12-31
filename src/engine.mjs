/** 桌宠在自身窗口内围绕“家”散步；dt 单位为秒，长时间挂起后限制积分步长。 */
export function advanceWalk(current, dt, target, radius = 30) {
  const step = Math.max(0, Math.min(dt, 0.05));
  const destination = Math.max(-radius, Math.min(radius, target));
  const desired = Math.abs(destination - current.x) < 0.5 ? 0 : Math.sign(destination - current.x) * Math.min(22, Math.abs(destination - current.x) * 3);
  const velocity = current.velocity + (desired - current.velocity) * (1 - Math.exp(-8 * step));
  const x = Math.max(-radius, Math.min(radius, current.x + velocity * step));
  return { x, velocity: Math.abs(x) >= radius ? 0 : velocity };
}

/** 缺失状态回退待机；索引由后端校验，elapsed 单位为秒。 */
export function frameAt(manifest, state, elapsed) {
  const frames = manifest.stateFrames[state] ?? manifest.stateFrames.idle ?? [0];
  const duration = state.startsWith('walk') ? (manifest.walkFrameDuration ?? manifest.frameDuration) : manifest.frameDuration;
  return frames[Math.floor(Math.max(0, elapsed) / duration) % frames.length];
}

/** 计算实际不透明像素的边界；用于贴边判断和头顶提示定位，忽略透明留白。 */
export function alphaBounds(data, width, height) {
  let left = width;
  let right = -1;
  let top = height;
  let bottom = -1;
  for (let y = 0; y < height; y++) {
    for (let x = 0; x < width; x++) {
      if (data[(y * width + x) * 4 + 3] > 20) {
        left = Math.min(left, x);
        right = Math.max(right, x);
        top = Math.min(top, y);
        bottom = Math.max(bottom, y);
      }
    }
  }
  return right < left ? null : { left, right: right + 1, top, bottom: bottom + 1 };
}
