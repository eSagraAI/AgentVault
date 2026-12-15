import React from 'react';
import {COLORS, FONT_UI} from '../theme';
import {SPRING, SpringPreset, clamp01, springAt} from '../anim';

type SpringTextProps = {
  text: string;
  frame: number;
  fps: number;
  start: number;
  style?: React.CSSProperties;
  config?: SpringPreset;
  from?: 'up' | 'down' | 'scale' | 'slam' | 'left' | 'right';
  staggerWords?: number;
};

export const SpringText: React.FC<SpringTextProps> = ({
  text,
  frame,
  fps,
  start,
  style,
  config = SPRING.smooth,
  from = 'up',
  staggerWords = 0,
}) => {
  const words = text.split(' ');
  return (
    <span style={{display: 'inline', ...style}}>
      {words.map((word, i) => {
        const s = springAt(frame, fps, start + i * staggerWords, config);
        const y =
          from === 'up'
            ? (1 - s) * 34
            : from === 'down'
              ? -(1 - s) * 34
              : from === 'slam'
                ? (1 - s) * 12
                : 0;
        const x =
          from === 'left'
            ? -(1 - s) * 46
            : from === 'right'
              ? (1 - s) * 46
              : 0;
        const scale =
          from === 'scale'
            ? 0.72 + 0.28 * s
            : from === 'slam'
              ? 1.18 - 0.18 * s
              : 1;
        const opacity = from === 'scale' ? clamp01(s * 1.5) : clamp01(s * 1.8);
        return (
          <span
            key={`${word}-${i}`}
            style={{
              display: 'inline-block',
              whiteSpace: 'pre',
              opacity,
              transform: `translate3d(${x}px, ${y}px, 0) scale(${scale})`,
              transformOrigin: from === 'slam' ? '50% 50%' : '0% 70%',
              willChange: 'transform, opacity',
            }}
          >
            {word}
            {i < words.length - 1 ? ' ' : ''}
          </span>
        );
      })}
    </span>
  );
};

type SpringLinesProps = {
  lines: string[];
  frame: number;
  fps: number;
  start: number;
  style?: React.CSSProperties;
  lineStyle?: React.CSSProperties;
  lineStagger?: number;
  config?: SpringPreset;
  from?: 'up' | 'down' | 'scale' | 'slam';
  staggerWords?: number;
};

export const SpringLines: React.FC<SpringLinesProps> = ({
  lines,
  frame,
  fps,
  start,
  style,
  lineStyle,
  lineStagger = 4,
  config = SPRING.smooth,
  from = 'up',
  staggerWords = 0,
}) => {
  return (
    <div style={{display: 'flex', flexDirection: 'column', ...style}}>
      {lines.map((line, i) => (
        <div key={`${line}-${i}`} style={{whiteSpace: 'nowrap', ...lineStyle}}>
          <SpringText
            text={line}
            frame={frame}
            fps={fps}
            start={start + i * lineStagger}
            config={config}
            from={from}
            staggerWords={staggerWords}
          />
        </div>
      ))}
    </div>
  );
};

type SpringCharRevealProps = {
  text: string;
  frame: number;
  fps: number;
  start: number;
  charStagger?: number;
  style?: React.CSSProperties;
  charStyle?: React.CSSProperties;
  preserveSpaces?: boolean;
};

/**
 * Self-typing text where every character enters with a small spring pop
 * (not a linear step reveal).
 */
export const SpringChars: React.FC<SpringCharRevealProps> = ({
  text,
  frame,
  fps,
  start,
  charStagger = 1.05,
  style,
  charStyle,
  preserveSpaces = true,
}) => {
  return (
    <span style={{fontFamily: FONT_UI, ...style}}>
      {Array.from(text).map((ch, i) => {
        const s = springAt(frame, fps, start + i * charStagger, SPRING.reveal);
        const shown = frame >= start + i * charStagger - 0.5;
        const display = ch === ' ' && preserveSpaces ? '\u00A0' : ch;
        return (
          <span
            key={i}
            style={{
              display: 'inline-block',
              whiteSpace: 'pre',
              opacity: shown ? clamp01(s * 1.4 + 0.1) : 0,
              transform: `translateY(${(1 - s) * 4}px) scale(${0.94 + 0.06 * s})`,
              ...charStyle,
            }}
          >
            {display}
          </span>
        );
      })}
    </span>
  );
};

export const CursorBar: React.FC<{frame: number; fps: number; height?: number; color?: string}> = ({
  frame,
  fps,
  height = 34,
  color = COLORS.mint,
}) => {
  const visible = Math.floor(frame / 9) % 2 === 0;
  return (
    <span
      style={{
        display: 'inline-block',
        width: 11,
        height,
        marginLeft: 5,
        verticalAlign: 'middle',
        backgroundColor: color,
        opacity: visible ? 0.9 : 0.12,
        borderRadius: 2,
        boxShadow: `0 0 14px ${color}88`,
      }}
    />
  );
};
