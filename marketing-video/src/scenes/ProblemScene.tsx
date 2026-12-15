import React from 'react';
import {AbsoluteFill, useCurrentFrame, useVideoConfig} from 'remotion';
import {AuroraBackground} from '../components/AuroraBackground';
import {SpringText} from '../components/Text';
import {COLORS, FONT_MONO, FONT_UI} from '../theme';
import {SPRING, clamp01, eased, springAt} from '../anim';
import {Icon} from '../components/Icon';

const MaskedToken: React.FC<{
  frame: number;
  seed: number;
  color?: string;
  width?: number;
}> = ({frame, seed, color = COLORS.rose, width = 150}) => {
  const flicker = 0.52 + 0.48 * Math.sin(frame * 0.82 + seed * 2.4);
  const glitch = frame > 0 && (frame + seed * 7) % 31 < 4;
  return (
    <span
      style={{
        display: 'inline-flex',
        alignItems: 'center',
        gap: 1.5,
        padding: '2px 10px',
        borderRadius: 7,
        minWidth: width,
        justifyContent: 'center',
        background: glitch ? 'rgba(251,113,133,0.23)' : 'rgba(251,113,133,0.10)',
        border: `1px solid rgba(251,113,133,${glitch ? 0.45 : 0.20})`,
        color: glitch ? '#FFD6DC' : color,
        opacity: 0.74 + 0.26 * flicker,
        fontFamily: FONT_MONO,
        fontSize: 14.5,
        letterSpacing: 2.4,
        textShadow: glitch ? '0 0 12px rgba(251,113,133,0.6)' : 'none',
      }}
    >
      <span>••••••••</span>
      <span
        style={{
          display: 'inline-block',
          width: 14,
          height: 5,
          borderRadius: 2,
          background: glitch ? COLORS.rose : 'rgba(251,113,133,0.35)',
          marginLeft: 4,
          transform: `translateX(${(frame + seed * 3) % 9 - 4}px)`,
        }}
      />
    </span>
  );
};

const CardShell: React.FC<{
  title: string;
  icon: React.ReactNode;
  children: React.ReactNode;
  style: React.CSSProperties;
  glow?: number;
}> = ({title, icon, children, style, glow = 0}) => {
  return (
    <div
      style={{
        position: 'absolute',
        borderRadius: 20,
        overflow: 'hidden',
        background: 'linear-gradient(160deg, rgba(11,18,31,0.94), rgba(5,9,16,0.96))',
        border: `1px solid rgba(251,113,133,${0.14 + 0.2 * glow})`,
        boxShadow: `0 34px 90px rgba(0,0,0,0.62), 0 0 ${40 + 50 * glow}px rgba(251,113,133,${0.04 + 0.10 * glow}), inset 0 1px 0 rgba(255,255,255,0.07)`,
        fontFamily: FONT_UI,
        color: COLORS.text,
        ...style,
      }}
    >
      <div
        style={{
          height: 46,
          display: 'flex',
          alignItems: 'center',
          gap: 9,
          padding: '0 16px',
          borderBottom: '1px solid rgba(255,255,255,0.06)',
          background: 'rgba(255,255,255,0.018)',
          color: COLORS.muted,
          fontSize: 12.5,
          fontWeight: 600,
        }}
      >
        {icon}
        <span>{title}</span>
      </div>
      <div style={{padding: '16px 18px'}}>{children}</div>
    </div>
  );
};

export const ProblemScene: React.FC = () => {
  const frame = useCurrentFrame();
  const {fps} = useVideoConfig();

  const headline = springAt(frame, fps, 60, SPRING.slam);
  const backDim = clamp01(headline);
  const zoom = 1 + eased(frame, 0, 150, 0, 0.035);
  const topCards = (delay: number, config = SPRING.modal) => springAt(frame, fps, delay, config);

  const leakChip = (delay: number, left: number, top: number, rotate: number, seed: number) => {
    const s = springAt(frame, fps, delay, SPRING.bouncy);
    const dx = Math.sin((frame + seed * 13) * 0.055) * 9;
    const dy = Math.cos((frame + seed * 17) * 0.05) * 7;
    return (
      <div
        key={seed}
        style={{
          position: 'absolute',
          left: left + dx,
          top: top + dy,
          opacity: clamp01(s * 1.5) * (1 - 0.45 * backDim),
          transform: `translateY(${(1 - s) * 28}px) rotate(${rotate + Math.sin(frame * 0.04 + seed) * 2.5}deg) scale(${0.86 + 0.14 * s})`,
          padding: '8px 14px',
          borderRadius: 999,
          border: '1px solid rgba(251,113,133,0.22)',
          background: 'rgba(20,10,16,0.65)',
          boxShadow: '0 12px 32px rgba(0,0,0,0.35)',
          fontFamily: FONT_MONO,
          fontSize: 12.5,
          color: COLORS.rose,
          letterSpacing: 2.8,
          zIndex: 2,
        }}
      >
        ••••••••
      </div>
    );
  };

  const sChat = topCards(0);
  const sLogs = topCards(15);
  const sPrompt = topCards(30);
  const glitchBeat = frame >= 45 && frame < 53 ? 1 : 0;

  return (
    <AbsoluteFill style={{backgroundColor: COLORS.bg, overflow: 'hidden'}}>
      <AbsoluteFill style={{transform: `scale(${zoom})`}}>
        <AuroraBackground frame={frame} fps={fps} accent="problem" intensity={0.78 + glitchBeat * 0.18} showGrid particles />

        <AbsoluteFill
          style={{
            transform: `scale(${1 - 0.035 * backDim})`,
            filter: `blur(${backDim * 1.8}px)`,
            opacity: 1 - 0.62 * backDim,
          }}
        >
          {/* Chat leak */}
          <CardShell
            title="Agent chat"
            icon={<Icon name="agent" size={15} color={COLORS.rose} />}
            glow={glitchBeat * 0.7}
            style={{
              left: 130,
              top: 146,
              width: 540,
              height: 306,
              opacity: clamp01(sChat * 1.5),
              transform: `translateY(${(1 - sChat) * 40}px) rotate(${-2.2 + (1 - sChat) * -2}deg) scale(${0.92 + 0.08 * sChat})`,
            }}
          >
            <div style={{display: 'flex', flexDirection: 'column', gap: 12}}>
              <div
                style={{
                  alignSelf: 'flex-start',
                  maxWidth: 400,
                  padding: '10px 13px',
                  borderRadius: '13px 13px 13px 4px',
                  background: 'rgba(255,255,255,0.045)',
                  border: '1px solid rgba(255,255,255,0.065)',
                  fontSize: 13.5,
                  color: COLORS.textSoft,
                }}
              >
                Can you call the billing API for me?
              </div>
              <div
                style={{
                  alignSelf: 'flex-end',
                  maxWidth: 455,
                  padding: '11px 14px',
                  borderRadius: '13px 13px 4px 13px',
                  background: 'rgba(251,113,133,0.085)',
                  border: '1px solid rgba(251,113,133,0.22)',
                  fontSize: 13.5,
                  color: COLORS.text,
                  display: 'flex',
                  alignItems: 'center',
                  gap: 8,
                  flexWrap: 'wrap',
                }}
              >
                <span>Sure, using</span>
                <MaskedToken frame={frame} seed={1} width={132} />
              </div>
              <div style={{display: 'flex', alignItems: 'center', gap: 7, color: COLORS.rose, fontSize: 11.5, fontFamily: FONT_MONO, marginTop: 2}}>
                <span style={{width: 6, height: 6, borderRadius: '50%', background: COLORS.rose, boxShadow: `0 0 8px ${COLORS.rose}`}} />
                secret pasted into chat history
              </div>
            </div>
          </CardShell>

          {/* Logs leak */}
          <CardShell
            title="app.log"
            icon={<Icon name="terminal" size={15} color={COLORS.rose} />}
            glow={glitchBeat * 0.5}
            style={{
              left: 1190,
              top: 110,
              width: 620,
              height: 340,
              opacity: clamp01(sLogs * 1.5),
              transform: `translateY(${(1 - sLogs) * 40}px) rotate(${1.9 + (1 - sLogs) * 2}deg) scale(${0.92 + 0.08 * sLogs})`,
            }}
          >
            <div style={{display: 'flex', flexDirection: 'column', gap: 9, fontFamily: FONT_MONO, fontSize: 13, color: COLORS.muted, lineHeight: 1.4}}>
              {[
                ['12:04:07', 'request', 'POST /v1/billing'],
                ['12:04:09', 'prompt', 'Call the API with key below'],
                ['12:04:10', 'debug', 'headers.authorization = '],
                ['12:04:11', 'debug', 'OPENAI_API_KEY=••••••••'],
                ['12:04:12', 'error', 'response logged to disk'],
              ].map(([time, level, msg], i) => {
                const rowIn = springAt(frame, fps, 18 + i * 4, SPRING.smooth);
                const isSecret = i === 3;
                return (
                  <div
                    key={time}
                    style={{
                      opacity: clamp01(rowIn * 1.5),
                      transform: `translateX(${(1 - rowIn) * 18}px)`,
                      display: 'flex',
                      gap: 10,
                      padding: isSecret ? '6px 9px' : '0',
                      borderRadius: 8,
                      background: isSecret ? 'rgba(251,113,133,0.08)' : 'transparent',
                      whiteSpace: 'nowrap',
                    }}
                  >
                    <span style={{color: COLORS.faint}}>{time}</span>
                    <span style={{color: level === 'error' ? COLORS.rose : COLORS.muted, width: 48}}>{level}</span>
                    {isSecret ? (
                      <span style={{color: COLORS.rose, display: 'inline-flex', alignItems: 'center', gap: 6}}>
                        OPENAI_API_KEY=<MaskedToken frame={frame} seed={7} width={110} />
                      </span>
                    ) : (
                      <span style={{color: COLORS.textSoft}}>{msg}</span>
                    )}
                  </div>
                );
              })}
            </div>
          </CardShell>

          {/* Prompt leak */}
          <CardShell
            title="system prompt"
            icon={<Icon name="note" size={15} color={COLORS.rose} />}
            glow={glitchBeat * 0.9}
            style={{
              left: 590,
              top: 566,
              width: 760,
              height: 300,
              opacity: clamp01(sPrompt * 1.5),
              transform: `translateY(${(1 - sPrompt) * 48}px) rotate(${-0.8}deg) scale(${0.94 + 0.06 * sPrompt})`,
            }}
          >
            <div style={{display: 'flex', flexDirection: 'column', gap: 11, fontFamily: FONT_MONO, fontSize: 14.5, color: COLORS.textSoft}}>
              <div>
                <span style={{color: COLORS.faint}}>system ›</span> You are a helpful coding agent.
              </div>
              <div
                style={{
                  padding: '10px 12px',
                  borderRadius: 10,
                  background: 'rgba(251,113,133,0.075)',
                  border: `1px solid rgba(251,113,133,${0.18 + glitchBeat * 0.2})`,
                  display: 'flex',
                  alignItems: 'center',
                  gap: 10,
                  color: COLORS.rose,
                }}
              >
                <span>Use this credential:</span>
                <MaskedToken frame={frame} seed={11} width={145} />
                <span style={{marginLeft: 'auto', display: 'flex', alignItems: 'center', gap: 6, fontSize: 11.5}}>
                  <Icon name="lock" size={13} color={COLORS.rose} />
                  leaked in context
                </span>
              </div>
              <div style={{color: COLORS.muted, fontSize: 13.5}}>
                <span style={{color: COLORS.faint}}>assistant ›</span> Calling the API with the provided key
                <span style={{opacity: Math.floor(frame / 8) % 2 ? 1 : 0.2}}>▍</span>
              </div>
            </div>
          </CardShell>
        </AbsoluteFill>

        {/* Floating leaked chips */}
        {leakChip(6, 700, 190, 7, 1)}
        {leakChip(20, 1090, 512, -8, 2)}
        {leakChip(32, 210, 520, -5, 3)}
        {leakChip(38, 1660, 520, 9, 4)}
        {leakChip(42, 420, 480, 4, 5)}

        {/* Headline */}
        {frame >= 58 ? (
          <AbsoluteFill
            style={{
              alignItems: 'center',
              justifyContent: 'center',
              paddingBottom: 80,
              zIndex: 10,
            }}
          >
            <div
              style={{
                position: 'absolute',
                width: 1450,
                height: 420,
                borderRadius: '50%',
                background:
                  'radial-gradient(ellipse at center, rgba(251,113,133,0.13) 0%, rgba(154,168,255,0.14) 42%, transparent 72%)',
                filter: 'blur(44px)',
                opacity: clamp01(headline) * 0.95,
              }}
            />
            <div
              style={{
                fontFamily: FONT_UI,
                fontWeight: 700,
                fontSize: 134,
                letterSpacing: -5.5,
                lineHeight: 1,
                color: COLORS.text,
                textShadow: '0 24px 70px rgba(0,0,0,0.6)',
                position: 'relative',
              }}
            >
              <SpringText text="It should never see them." frame={frame} fps={fps} start={60} config={SPRING.slam} from="slam" staggerWords={1.4} />
            </div>
            <div
              style={{
                position: 'absolute',
                top: 656,
                width: 820 * clamp01(springAt(frame, fps, 66, SPRING.smooth)),
                height: 2,
                background: 'linear-gradient(90deg, transparent, rgba(251,113,133,0.7), rgba(154,168,255,0.7), transparent)',
                boxShadow: '0 0 26px rgba(251,113,133,0.35)',
              }}
            />
          </AbsoluteFill>
        ) : null}
      </AbsoluteFill>
    </AbsoluteFill>
  );
};
