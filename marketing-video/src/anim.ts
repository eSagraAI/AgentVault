import {interpolate, spring} from 'remotion';

export type SpringPreset = {
  damping: number;
  stiffness: number;
  mass: number;
};

export const SPRING = {
  soft: {damping: 16, stiffness: 85, mass: 0.95},
  smooth: {damping: 18, stiffness: 120, mass: 0.85},
  snap: {damping: 15, stiffness: 190, mass: 0.72},
  bouncy: {damping: 10.5, stiffness: 155, mass: 0.7},
  slam: {damping: 21, stiffness: 300, mass: 0.62},
  modal: {damping: 13.5, stiffness: 150, mass: 0.78},
  cursor: {damping: 21, stiffness: 118, mass: 1.05},
  reveal: {damping: 17, stiffness: 210, mass: 0.62},
  slow: {damping: 20, stiffness: 60, mass: 1.0},
  out: {damping: 21, stiffness: 240, mass: 0.65},
} satisfies Record<string, SpringPreset>;

export const clamp01 = (v: number) => Math.max(0, Math.min(1, v));

export const springAt = (
  frame: number,
  fps: number,
  start: number,
  config: SpringPreset = SPRING.smooth,
): number => {
  if (frame < start) {
    return 0;
  }
  return spring({
    frame: frame - start,
    fps,
    config,
  });
};

export const springOut = (
  frame: number,
  fps: number,
  start: number,
  config: SpringPreset = SPRING.out,
): number => {
  if (frame < start) {
    return 0;
  }
  return spring({
    frame: frame - start,
    fps,
    config,
  });
};

export const eased = (frame: number, start: number, end: number, from = 0, to = 1) =>
  interpolate(frame, [start, end], [from, to], {
    extrapolateLeft: 'clamp',
    extrapolateRight: 'clamp',
  });

export const drift = (frame: number, fps: number, amplitude: number, periodSeconds: number, phase = 0) =>
  Math.sin((frame / fps / periodSeconds) * Math.PI * 2 + phase) * amplitude;

export const lerp = (a: number, b: number, t: number) => a + (b - a) * t;

export const springProgress = (value: number, start = 0.82, end = 1) => {
  const t = clamp01(value);
  return lerp(start, end, t);
};
