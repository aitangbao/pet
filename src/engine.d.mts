import type { Manifest } from './types';

export interface WalkState {
  x: number;
  velocity: number;
}

export function advanceWalk(
  current: WalkState,
  dt: number,
  target: number,
  radius?: number,
): WalkState;

export function frameAt(
  manifest: Pick<Manifest, 'stateFrames' | 'frameDuration' | 'walkFrameDuration'>,
  state: string,
  elapsed: number,
): number;

export function alphaBounds(
  data: Uint8ClampedArray,
  width: number,
  height: number,
): { left: number; right: number; top: number; bottom: number } | null;
