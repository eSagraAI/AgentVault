export const COLORS = {
  ink: '#03060C',
  bg: '#04070D',
  surface: '#08101B',
  surfaceHi: '#0C1624',
  input: '#0B1422',
  text: '#F0F6FD',
  textSoft: '#B4C4D8',
  muted: '#7A8DA6',
  faint: '#55677F',
  mint: '#7DF3E4',
  sky: '#7DD3FC',
  iris: '#9AA8FF',
  violet: '#B8A2FF',
  amber: '#FDBA74',
  rose: '#FDA4AF',
  danger: '#FB7185',
  success: '#4ADE80',
  white: '#FFFFFF',
} as const;

export const FONT_UI = '"Geist", "Segoe UI", system-ui, sans-serif';
export const FONT_MONO = '"Geist Mono", "Cascadia Code", Consolas, monospace';

export const FPS = 30;
export const WIDTH = 1920;
export const HEIGHT = 1080;
export const TOTAL_FRAMES = 1200;

/** Global beat grid: 120 BPM at 30fps -> one beat = 15 frames, one bar = 60 frames. */
export const BEAT_FRAMES = 15;
export const BAR_FRAMES = 60;
