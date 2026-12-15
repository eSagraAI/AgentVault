import React from 'react';
import {AbsoluteFill, useCurrentFrame, useVideoConfig} from 'remotion';
import {AuroraBackground} from '../components/AuroraBackground';
import {SpringText} from '../components/Text';
import {COLORS, FONT_UI} from '../theme';
import {SPRING, clamp01, eased, springAt} from '../anim';

const HouseVisual: React.FC<{frame: number; fps: number; start: number}> = ({frame, fps, start}) => {
  const draw = clamp01(springAt(frame, fps, start, {damping: 14, stiffness: 200, mass: 0.7}));
  const door = clamp01(springAt(frame, fps, start + 5, SPRING.bouncy));
  const pulse = 0.55 + 0.45 * Math.sin(((frame - start) / fps) * Math.PI * 2 * 1.7);
  const dash = (value: number): React.CSSProperties => ({
    strokeDasharray: 1,
    strokeDashoffset: 1 - value,
  });
  return (
    <svg width="360" height="300" viewBox="0 0 360 300" fill="none" style={{overflow: 'visible'}}>
      <defs>
        <linearGradient id="houseAurora" x1="44" y1="30" x2="318" y2="274" gradientUnits="userSpaceOnUse">
          <stop stopColor="#9BFBEF" />
          <stop offset="0.5" stopColor="#7DD3FC" />
          <stop offset="1" stopColor="#B8A2FF" />
        </linearGradient>
        <radialGradient id="houseGlow" cx="0" cy="0" r="1" gradientUnits="userSpaceOnUse" gradientTransform="translate(180 155) rotate(90) scale(145)">
          <stop stopColor="#7DF3E4" stopOpacity="0.22" />
          <stop offset="1" stopColor="#7DF3E4" stopOpacity="0" />
        </radialGradient>
      </defs>
      <ellipse cx="180" cy="158" rx="168" ry="132" fill="url(#houseGlow)" opacity={draw} />
      <circle cx="180" cy="150" r="132" stroke="rgba(125,243,228,0.18)" strokeWidth="1.2" strokeDasharray="3 12" />
      {/* roof */}
      <path
        d="M42 138 L180 28 L318 138"
        pathLength={1}
        stroke="url(#houseAurora)"
        strokeWidth="8"
        strokeLinecap="round"
        strokeLinejoin="round"
        style={dash(clamp01(draw * 1.3))}
      />
      {/* walls */}
      <path
        d="M72 118 V254 H288 V118"
        pathLength={1}
        stroke="url(#houseAurora)"
        strokeWidth="7.5"
        strokeLinecap="round"
        strokeLinejoin="round"
        style={dash(clamp01((draw - 0.12) * 1.3))}
      />
      {/* inner floor */}
      <path d="M94 254 V134 H266 V254" stroke="#FFFFFF" strokeOpacity="0.16" strokeWidth="1.6" />
      {/* door */}
      <g style={{opacity: clamp01(door * 1.5)}}>
        <rect
          x="154"
          y="174"
          width="52"
          height="80"
          rx="8"
          fill="rgba(125,243,228,0.10)"
          stroke="url(#houseAurora)"
          strokeWidth="5"
          transform={`translate(180 214) scale(${0.8 + 0.2 * door}) translate(-180 -214)`}
        />
        <circle cx="192" cy="216" r="4" fill="#9BFBEF" opacity={pulse} style={{filter: 'drop-shadow(0 0 7px #7DF3E4)'}} />
      </g>
      {/* local core glow */}
      <circle cx="120" cy="164" r="10" fill="#7DF3E4" opacity={0.72 * draw} style={{filter: 'drop-shadow(0 0 16px #7DF3E4)'}} />
      <circle cx="120" cy="164" r="22" stroke="#7DF3E4" strokeOpacity={0.38 * pulse} strokeWidth="1.5" />
      <circle cx="240" cy="164" r="6" fill="#9AA8FF" opacity={0.8 * draw} style={{filter: 'drop-shadow(0 0 12px #9AA8FF)'}} />
      {/* ground line */}
      <path d="M18 254 H342" stroke="url(#houseAurora)" strokeOpacity="0.4" strokeWidth="2" strokeLinecap="round" />
    </svg>
  );
};

const LockVisual: React.FC<{frame: number; fps: number; start: number}> = ({frame, fps, start}) => {
  const bodyIn = clamp01(springAt(frame, fps, start, SPRING.snap));
  const shackle = clamp01(springAt(frame, fps, start + 7, SPRING.bouncy));
  const snap = springAt(frame, fps, start + 8, SPRING.bouncy);
  const pulse = 0.55 + 0.45 * Math.sin(((frame - start) / fps) * Math.PI * 2 * 1.8);
  return (
    <svg width="320" height="310" viewBox="0 0 320 310" fill="none" style={{overflow: 'visible'}}>
      <defs>
        <linearGradient id="lockAurora" x1="48" y1="34" x2="270" y2="280" gradientUnits="userSpaceOnUse">
          <stop stopColor="#9BFBEF" />
          <stop offset="0.5" stopColor="#9AA8FF" />
          <stop offset="1" stopColor="#B8A2FF" />
        </linearGradient>
        <radialGradient id="lockGlow" cx="0" cy="0" r="1" gradientUnits="userSpaceOnUse" gradientTransform="translate(160 160) rotate(90) scale(150)">
          <stop stopColor="#9AA8FF" stopOpacity="0.26" />
          <stop offset="0.55" stopColor="#7DF3E4" stopOpacity="0.10" />
          <stop offset="1" stopColor="#9AA8FF" stopOpacity="0" />
        </radialGradient>
      </defs>
      <circle cx="160" cy="155" r="135" fill="url(#lockGlow)" opacity={bodyIn} />
      <circle cx="160" cy="155" r="130" stroke="rgba(154,168,255,0.22)" strokeWidth="1.2" strokeDasharray="4 14" />
      <circle cx="160" cy="155" r="152" stroke="rgba(125,243,228,0.12)" strokeWidth="1" />
      {/* shackle */}
      <path
        d="M96 140 V102 C96 66 124 40 160 40 C196 40 224 66 224 102 V140"
        stroke="url(#lockAurora)"
        strokeWidth="15"
        strokeLinecap="round"
        transform={`translate(0 ${(1 - shackle) * -28})`}
        opacity={clamp01(shackle * 1.5)}
        style={{filter: 'drop-shadow(0 0 14px rgba(125,243,228,0.35))'}}
      />
      {/* shackle join snap ring */}
      <circle cx="160" cy="128" r={20 + 18 * clamp01(snap)} stroke="#7DF3E4" strokeOpacity={0.4 * (1 - clamp01(snap))} strokeWidth="2" />
      {/* body */}
      <g
        style={{
          opacity: clamp01(bodyIn * 1.5),
          transform: `translateY(${(1 - bodyIn) * 24}px) scale(${0.82 + 0.18 * bodyIn + 0.025 * snap})`,
          transformOrigin: '160px 190px',
        }}
      >
        <rect x="58" y="122" width="204" height="156" rx="34" fill="rgba(12,22,38,0.88)" stroke="url(#lockAurora)" strokeWidth="7" />
        <rect x="70" y="134" width="180" height="132" rx="25" stroke="#FFFFFF" strokeOpacity="0.08" strokeWidth="1.4" />
        <circle cx="160" cy="188" r="21" fill="rgba(125,243,228,0.14)" style={{filter: 'drop-shadow(0 0 16px rgba(125,243,228,0.35))'}} />
        <circle cx="160" cy="186" r="7.5" fill="#F0F6FD" />
        <rect x="156.6" y="188" width="6.8" height="27" rx="3.4" fill="#F0F6FD" />
        <circle cx="160" cy="218" r="30" stroke="#7DF3E4" strokeOpacity={0.28 * pulse} strokeWidth="1.5" />
      </g>
    </svg>
  );
};

const BranchVisual: React.FC<{frame: number; fps: number; start: number}> = ({frame, fps, start}) => {
  const local = frame - start;
  const line = clamp01(springAt(frame, fps, start, {damping: 16, stiffness: 130, mass: 0.8}));
  const branchDraw = clamp01(springAt(frame, fps, start + 8, {damping: 16, stiffness: 140, mass: 0.8}));
  const mergeDraw = clamp01(springAt(frame, fps, start + 28, {damping: 16, stiffness: 140, mass: 0.8}));
  const nodes = [
    {x: 128, y: 52, delay: 0, color: '#7DF3E4', r: 12},
    {x: 128, y: 112, delay: 4, color: '#7DD3FC', r: 13},
    {x: 128, y: 208, delay: 16, color: '#7DD3FC', r: 13},
    {x: 128, y: 264, delay: 22, color: '#7DF3E4', r: 12},
    {x: 254, y: 152, delay: 16, color: '#9AA8FF', r: 12},
    {x: 254, y: 220, delay: 38, color: '#B8A2FF', r: 12},
  ];
  // extra nodes appear over the 4-second hold for continuous motion
  const lateNodes = [
    {x: 128, y: 318, delay: 62, color: '#7DF3E4', r: 10},
    {x: 254, y: 286, delay: 78, color: '#B8A2FF', r: 10},
    {x: 128, y: 64, delay: 94, color: '#7DD3FC', r: 9},
  ];
  const allNodes = [...nodes, ...lateNodes];
  const pulse = 0.55 + 0.45 * Math.sin(local * 0.16);
  return (
    <svg width="380" height="360" viewBox="0 0 380 360" fill="none" style={{overflow: 'visible'}}>
      <defs>
        <linearGradient id="branchAurora" x1="70" y1="30" x2="320" y2="330" gradientUnits="userSpaceOnUse">
          <stop stopColor="#9BFBEF" />
          <stop offset="0.5" stopColor="#9AA8FF" />
          <stop offset="1" stopColor="#B8A2FF" />
        </linearGradient>
        <radialGradient id="branchGlow" cx="0" cy="0" r="1" gradientUnits="userSpaceOnUse" gradientTransform="translate(190 180) rotate(90) scale(180)">
          <stop stopColor="#9AA8FF" stopOpacity="0.18" />
          <stop offset="1" stopColor="#9AA8FF" stopOpacity="0" />
        </radialGradient>
      </defs>
      <circle cx="190" cy="180" r="160" fill="url(#branchGlow)" />
      {/* main branch */}
      <path
        d="M128 30 V330"
        pathLength={1}
        stroke="url(#branchAurora)"
        strokeWidth="7"
        strokeLinecap="round"
        style={{strokeDasharray: 1, strokeDashoffset: 1 - line}}
      />
      {/* feature branch out */}
      <path
        d="M128 148 C188 148 222 128 254 158 V220 C254 260 196 252 128 252"
        pathLength={1}
        stroke="url(#branchAurora)"
        strokeWidth="7"
        strokeLinecap="round"
        fill="none"
        style={{strokeDasharray: 1, strokeDashoffset: 1 - branchDraw}}
      />
      {/* merge path glow */}
      <path
        d="M254 220 C254 260 196 252 128 252"
        pathLength={1}
        stroke="#7DF3E4"
        strokeOpacity="0.65"
        strokeWidth="3"
        strokeLinecap="round"
        fill="none"
        style={{strokeDasharray: 1, strokeDashoffset: 1 - mergeDraw, filter: 'drop-shadow(0 0 10px rgba(125,243,228,0.6))'}}
      />
      {allNodes.map((node, i) => {
        const s = springAt(frame, fps, start + node.delay, SPRING.bouncy);
        const show = frame >= start + node.delay;
        return (
          <g key={i} style={{opacity: show ? clamp01(s * 1.4) : 0}}>
            <circle cx={node.x} cy={node.y} r={node.r + 9 + 4 * pulse} stroke={node.color} strokeOpacity={0.20} strokeWidth="1.5" />
            <circle cx={node.x} cy={node.y} r={node.r * (0.5 + 0.5 * s)} fill={node.color} />
            <circle cx={node.x} cy={node.y} r={node.r * 0.38} fill="#06101C" />
          </g>
        );
      })}
      {/* tiny branch label chevrons / code ticks */}
      <path d="M300 152 l10 8 -10 8" stroke="#9AA8FF" strokeOpacity={branchDraw * 0.7} strokeWidth="3" strokeLinecap="round" strokeLinejoin="round" />
      <path d="M292 286 l10 8 -10 8" stroke="#B8A2FF" strokeOpacity={mergeDraw * 0.7} strokeWidth="3" strokeLinecap="round" strokeLinejoin="round" />
    </svg>
  );
};

type Statement = {
  label: string;
  accent: 'mint' | 'violet' | 'cool';
  start: number;
  end: number;
  icon: (frame: number, fps: number, start: number) => React.ReactNode;
  fontSize: number;
};

const STATEMENTS: Statement[] = [
  {
    label: 'Local-first.',
    accent: 'mint',
    start: 0,
    end: 30,
    icon: (frame, fps, start) => <HouseVisual frame={frame} fps={fps} start={start} />,
    fontSize: 176,
  },
  {
    label: 'Zero-knowledge.',
    accent: 'violet',
    start: 30,
    end: 60,
    icon: (frame, fps, start) => <LockVisual frame={frame} fps={fps} start={start} />,
    fontSize: 168,
  },
  {
    label: 'Open source.',
    accent: 'cool',
    start: 60,
    end: 180,
    icon: (frame, fps, start) => <BranchVisual frame={frame} fps={fps} start={start} />,
    fontSize: 176,
  },
];

export const ProofScene: React.FC = () => {
  const frame = useCurrentFrame();
  const {fps} = useVideoConfig();
  const active = STATEMENTS.find((s) => frame >= s.start && frame < s.end) ?? STATEMENTS[STATEMENTS.length - 1];
  const local = frame - active.start;
  const zoom = 1 + eased(local, 0, active.end - active.start, 0, 0.028) + eased(frame, 60, 180, 0, 0.012);
  const underline = clamp01(springAt(frame, fps, active.start + 3, SPRING.smooth));
  const pulseRing = 0.55 + 0.45 * Math.sin((frame / fps) * Math.PI * 2 * 2);
  const isLast = active === STATEMENTS[2];
  const lastBeat = isLast ? (local % 15) / 15 : 0;

  return (
    <AbsoluteFill style={{backgroundColor: COLORS.bg, overflow: 'hidden'}}>
      <AbsoluteFill style={{transform: `scale(${zoom})`}}>
        <AuroraBackground
          frame={frame}
          fps={fps}
          accent={active.accent}
          intensity={active.accent === 'violet' ? 1.0 : 0.92}
          showGrid
          particles
        />

        {/* subtle beat pulse halo */}
        <AbsoluteFill
          style={{
            background:
              active.accent === 'mint'
                ? 'radial-gradient(circle at 50% 38%, rgba(125,243,228,0.13), transparent 48%)'
                : active.accent === 'violet'
                  ? 'radial-gradient(circle at 50% 38%, rgba(154,168,255,0.16), transparent 48%)'
                  : 'radial-gradient(circle at 50% 38%, rgba(125,215,252,0.14), transparent 50%)',
            opacity: 0.78 + 0.22 * pulseRing,
          }}
        />

        {/* giant illustrated icon */}
        <div
          style={{
            position: 'absolute',
            left: 0,
            right: 0,
            top: 94,
            display: 'flex',
            justifyContent: 'center',
            alignItems: 'center',
            height: 360,
            opacity: clamp01(springAt(frame, fps, active.start, SPRING.modal) * 1.5),
            transform: `translateY(${(1 - clamp01(springAt(frame, fps, active.start, SPRING.modal))) * 22}px) scale(${0.94 + 0.06 * clamp01(springAt(frame, fps, active.start, SPRING.modal))})`,
          }}
        >
          <div style={{position: 'absolute', width: 360, height: 360, borderRadius: '50%', border: `1px solid rgba(255,255,255,${0.05 + 0.05 * pulseRing})`, transform: `scale(${1 + 0.08 * lastBeat})`}} />
          {active.icon(frame, fps, active.start)}
        </div>

        {/* huge typography */}
        <div
          style={{
            position: 'absolute',
            left: 0,
            right: 0,
            top: 546,
            display: 'flex',
            flexDirection: 'column',
            alignItems: 'center',
            gap: 28,
          }}
        >
          <div
            style={{
              fontFamily: FONT_UI,
              fontWeight: 700,
              fontSize: active.fontSize,
              letterSpacing: -6.4,
              lineHeight: 1,
              color: COLORS.text,
              textShadow: '0 26px 80px rgba(0,0,0,0.54)',
              whiteSpace: 'nowrap',
            }}
          >
            <SpringText text={active.label} frame={frame} fps={fps} start={active.start} config={SPRING.slam} from="slam" staggerWords={1.8} />
          </div>
          <div
            style={{
              width: 620 * underline,
              height: 3,
              borderRadius: 99,
              background: 'linear-gradient(90deg, transparent, #7DF3E4 24%, #7DD3FC 52%, #B8A2FF 78%, transparent)',
              boxShadow: '0 0 28px rgba(125,243,228,0.35)',
            }}
          />
        </div>

        {/* 3-step progress rail */}
        <div
          style={{
            position: 'absolute',
            bottom: 64,
            left: 0,
            right: 0,
            display: 'flex',
            justifyContent: 'center',
            alignItems: 'center',
            gap: 10,
          }}
        >
          {STATEMENTS.map((statement, i) => {
            const isActive = statement === active;
            const isDone = frame >= statement.end;
            return (
              <div
                key={statement.label}
                style={{
                  width: isActive ? 54 : 22,
                  height: 5,
                  borderRadius: 99,
                  background: isActive
                    ? 'linear-gradient(90deg, #7DF3E4, #9AA8FF)'
                    : isDone
                      ? 'rgba(125,243,228,0.55)'
                      : 'rgba(255,255,255,0.14)',
                  boxShadow: isActive ? '0 0 16px rgba(125,243,228,0.45)' : 'none',
                }}
              />
            );
          })}
        </div>
      </AbsoluteFill>
    </AbsoluteFill>
  );
};
