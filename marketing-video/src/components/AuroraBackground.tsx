import React from 'react';
import {AbsoluteFill, staticFile} from 'remotion';
import {COLORS} from '../theme';
import {drift} from '../anim';

type Accent = 'cool' | 'mint' | 'violet' | 'problem' | 'closing';

type Props = {
  frame: number;
  fps: number;
  accent?: Accent;
  intensity?: number;
  showGrid?: boolean;
  particles?: boolean;
  children?: React.ReactNode;
};

const ACCENT_COLORS: Record<Accent, {a: string; b: string; c: string}> = {
  cool: {a: COLORS.mint, b: COLORS.sky, c: COLORS.violet},
  mint: {a: COLORS.mint, b: COLORS.sky, c: COLORS.iris},
  violet: {a: COLORS.iris, b: COLORS.violet, c: COLORS.sky},
  problem: {a: COLORS.rose, b: COLORS.violet, c: COLORS.sky},
  closing: {a: COLORS.mint, b: COLORS.sky, c: COLORS.violet},
};

export const AuroraBackground: React.FC<Props> = ({
  frame,
  fps,
  accent = 'cool',
  intensity = 1,
  showGrid = false,
  particles = true,
  children,
}) => {
  const colors = ACCENT_COLORS[accent];
  const t = frame / fps;

  const blob1X = 16 + drift(t, 1, 7, 9, 0.2);
  const blob1Y = 8 + drift(t, 1, 5, 11, 1.1);
  const blob2X = 82 + drift(t, 1, 6, 10, 2.0);
  const blob2Y = 22 + drift(t, 1, 7, 13, 0.4);
  const blob3X = 68 + drift(t, 1, 8, 12, 1.7);
  const blob3Y = 86 + drift(t, 1, 5, 8, 2.9);
  const blob4X = 25 + drift(t, 1, 5, 14, 4.0);
  const blob4Y = 88 + drift(t, 1, 4, 9, 0.9);

  const beamShift = drift(t, 1, 140, 7, 0.5);

  return (
    <AbsoluteFill
      style={{
        backgroundColor: COLORS.bg,
        backgroundImage: `linear-gradient(135deg, #03060C 0%, #07101C 46%, #04070D 100%)`,
        overflow: 'hidden',
      }}
    >
      {/* Aurora color fields */}
      <div
        style={{
          position: 'absolute',
          left: `${blob1X}%`,
          top: `${blob1Y}%`,
          width: 1050,
          height: 1050,
          marginLeft: -525,
          marginTop: -525,
          borderRadius: '50%',
          background: `radial-gradient(circle, ${colors.a}55 0%, ${colors.a}22 32%, transparent 68%)`,
          filter: 'blur(48px)',
          opacity: 0.95 * intensity,
        }}
      />
      <div
        style={{
          position: 'absolute',
          left: `${blob2X}%`,
          top: `${blob2Y}%`,
          width: 980,
          height: 980,
          marginLeft: -490,
          marginTop: -490,
          borderRadius: '50%',
          background: `radial-gradient(circle, ${colors.b}4D 0%, ${colors.b}1E 34%, transparent 68%)`,
          filter: 'blur(56px)',
          opacity: 0.85 * intensity,
        }}
      />
      <div
        style={{
          position: 'absolute',
          left: `${blob3X}%`,
          top: `${blob3Y}%`,
          width: 1120,
          height: 1120,
          marginLeft: -560,
          marginTop: -560,
          borderRadius: '50%',
          background: `radial-gradient(circle, ${colors.c}5C 0%, ${colors.c}24 34%, transparent 70%)`,
          filter: 'blur(58px)',
          opacity: 0.9 * intensity,
        }}
      />
      <div
        style={{
          position: 'absolute',
          left: `${blob4X}%`,
          top: `${blob4Y}%`,
          width: 760,
          height: 760,
          marginLeft: -380,
          marginTop: -380,
          borderRadius: '50%',
          background: `radial-gradient(circle, ${colors.b}30 0%, transparent 66%)`,
          filter: 'blur(60px)',
          opacity: 0.7 * intensity,
        }}
      />

      {/* Diagonal aurora ribbon */}
      <div
        style={{
          position: 'absolute',
          left: -200 + beamShift,
          top: -180,
          width: 2400,
          height: 340,
          transform: 'rotate(-16deg)',
          background: `linear-gradient(90deg, transparent 0%, ${colors.a}00 12%, ${colors.a}28 38%, ${colors.b}30 56%, ${colors.c}22 72%, transparent 92%)`,
          filter: 'blur(38px)',
          opacity: 0.55 * intensity,
        }}
      />

      {showGrid ? (
        <AbsoluteFill
          style={{
            backgroundImage:
              'linear-gradient(rgba(148,198,255,0.055) 1px, transparent 1px), linear-gradient(90deg, rgba(148,198,255,0.055) 1px, transparent 1px)',
            backgroundSize: '86px 86px',
            maskImage: 'radial-gradient(circle at 50% 45%, black 0%, transparent 74%)',
            WebkitMaskImage: 'radial-gradient(circle at 50% 45%, black 0%, transparent 74%)',
          }}
        />
      ) : null}

      {/* Floating dust */}
      {particles ? (
        <AbsoluteFill>
          {Array.from({length: 42}).map((_, i) => {
            const baseX = ((i * 197.13 + 37) % 1000) / 10;
            const baseY = ((i * 311.7 + 91) % 1000) / 10;
            const speed = 0.06 + (i % 5) * 0.015;
            const x = baseX + drift(t, 1, 1.8, 9 + (i % 4), i * 0.7) * 2;
            const y = baseY + drift(t, 1, 1.4, 11 + (i % 5), i * 1.1) * 2;
            const twinkle = 0.35 + 0.35 * Math.sin(t * (0.7 + (i % 3) * 0.25) * speed * 14 + i * 1.6);
            const size = i % 9 === 0 ? 3.5 : i % 4 === 0 ? 2.4 : 1.7;
            const color = i % 3 === 0 ? colors.a : i % 3 === 1 ? colors.b : colors.c;
            return (
              <div
                key={i}
                style={{
                  position: 'absolute',
                  left: `${x}%`,
                  top: `${y}%`,
                  width: size,
                  height: size,
                  borderRadius: '50%',
                  backgroundColor: color,
                  opacity: twinkle * 0.55 * intensity,
                  boxShadow: `0 0 ${size * 3}px ${color}`,
                }}
              />
            );
          })}
        </AbsoluteFill>
      ) : null}

      {/* Film grain */}
      <AbsoluteFill
        style={{
          backgroundImage: `url(${staticFile('noise.png')})`,
          backgroundSize: '256px 256px',
          opacity: 0.07,
          mixBlendMode: 'overlay',
          pointerEvents: 'none',
        }}
      />

      {/* Vignette */}
      <AbsoluteFill
        style={{
          background:
            'radial-gradient(ellipse at center, transparent 38%, rgba(1,3,7,0.34) 72%, rgba(1,3,7,0.78) 100%)',
        }}
      />

      {children}
    </AbsoluteFill>
  );
};
