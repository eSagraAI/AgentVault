import React from 'react';
import {COLORS, FONT_MONO, FONT_UI} from '../theme';
import {SPRING, clamp01, springAt} from '../anim';
import {Icon} from './Icon';

type Props = {
  /** Local frame in the magic scene (frame 0 = 16.0s). */
  frame: number;
  fps: number;
  style?: React.CSSProperties;
  /** Highlight state after approval (0..1). */
  active?: number;
};

const BULLETS = '••••••••';

export const TerminalPanel: React.FC<Props> = ({frame, fps, style, active = 0}) => {
  const approved = frame >= 120;
  const working = frame >= 150;
  const requestIn = springAt(frame, fps, 10, SPRING.snap);
  const waitingPulse = 0.62 + 0.38 * Math.sin((frame / fps) * Math.PI * 2 * 1.5);
  const progress = 32 + clamp01((frame - 150) / 150) * 58;
  const approvedIn = springAt(frame, fps, 120, SPRING.snap);
  const continuingIn = springAt(frame, fps, 150, SPRING.smooth);
  const patchIn = springAt(frame, fps, 168, SPRING.smooth);
  const testsIn = springAt(frame, fps, 196, SPRING.smooth);
  const spinnerAngle = (frame * 14) % 360;
  const cursorVisible = Math.floor(frame / 9) % 2 === 0;

  const lineStyle: React.CSSProperties = {
    fontFamily: FONT_MONO,
    fontSize: 15.5,
    lineHeight: 1.75,
    color: COLORS.textSoft,
    whiteSpace: 'nowrap',
  };

  return (
    <div
      style={{
        width: 640,
        height: 560,
        borderRadius: 22,
        overflow: 'hidden',
        background: 'linear-gradient(165deg, #060C16 0%, #040911 100%)',
        border: `1px solid rgba(125,243,228,${0.18 + 0.24 * active})`,
        boxShadow: `0 38px 110px rgba(0,0,0,0.66), 0 0 ${54 + 50 * active}px rgba(125,243,228,${0.06 + 0.10 * active}), inset 0 1px 0 rgba(255,255,255,0.07)`,
        fontFamily: FONT_UI,
        position: 'relative',
        ...style,
      }}
    >
      {/* titlebar */}
      <div
        style={{
          height: 52,
          display: 'flex',
          alignItems: 'center',
          justifyContent: 'space-between',
          padding: '0 18px',
          borderBottom: '1px solid rgba(255,255,255,0.065)',
          background: 'rgba(8,15,26,0.78)',
        }}
      >
        <div style={{display: 'flex', alignItems: 'center', gap: 10}}>
          <div style={{display: 'flex', gap: 6}}>
            <span style={{width: 9, height: 9, borderRadius: '50%', backgroundColor: 'rgba(255,255,255,0.14)'}} />
            <span style={{width: 9, height: 9, borderRadius: '50%', backgroundColor: 'rgba(255,255,255,0.10)'}} />
            <span style={{width: 9, height: 9, borderRadius: '50%', backgroundColor: 'rgba(255,255,255,0.07)'}} />
          </div>
          <span style={{width: 1, height: 14, background: 'rgba(255,255,255,0.1)', margin: '0 4px'}} />
          <Icon name="terminal" size={16} color={COLORS.mint} />
          <span style={{fontSize: 13.5, fontWeight: 600, color: COLORS.textSoft, letterSpacing: -0.1}}>Coding Agent</span>
        </div>
        <div
          style={{
            display: 'flex',
            alignItems: 'center',
            gap: 7,
            padding: '5px 10px',
            borderRadius: 999,
            background: approved ? 'rgba(74,222,128,0.09)' : 'rgba(253,186,116,0.09)',
            border: approved ? '1px solid rgba(74,222,128,0.22)' : '1px solid rgba(253,186,116,0.22)',
            fontSize: 11.5,
            fontWeight: 600,
            color: approved ? COLORS.success : COLORS.amber,
          }}
        >
          <span
            style={{
              width: 6,
              height: 6,
              borderRadius: '50%',
              backgroundColor: approved ? COLORS.success : COLORS.amber,
              opacity: approved ? 1 : waitingPulse,
              boxShadow: `0 0 8px ${approved ? COLORS.success : COLORS.amber}`,
            }}
          />
          {approved ? 'Working' : 'Awaiting approval'}
        </div>
      </div>

      {/* terminal body */}
      <div style={{padding: '22px 24px', display: 'flex', flexDirection: 'column', gap: 2}}>
        <div style={{...lineStyle, color: COLORS.text}}>
          <span style={{color: COLORS.mint}}>$</span> agent run <span style={{color: COLORS.textSoft}}>&quot;fix checkout tests&quot;</span>
        </div>
        <div style={{...lineStyle, color: COLORS.muted}}>
          <span style={{color: COLORS.faint}}>›</span> analyzing repository
          <span style={{color: COLORS.faint}}>...</span>
        </div>
        <div style={{...lineStyle, color: COLORS.muted}}>
          <span style={{color: COLORS.faint}}>›</span> editing <span style={{color: COLORS.textSoft}}>src/checkout.ts</span>
        </div>

        {/* request block */}
        <div
          style={{
            marginTop: 12,
            opacity: clamp01(requestIn * 1.35),
            transform: `translateY(${(1 - requestIn) * 12}px)`,
            padding: '12px 14px',
            borderRadius: 12,
            background: approved ? 'rgba(74,222,128,0.055)' : 'rgba(253,186,116,0.065)',
            border: approved ? '1px solid rgba(74,222,128,0.18)' : '1px solid rgba(253,186,116,0.20)',
            display: 'flex',
            alignItems: 'center',
            gap: 10,
          }}
        >
          <span
            style={{
              width: 7,
              height: 7,
              borderRadius: '50%',
              backgroundColor: approved ? COLORS.success : COLORS.amber,
              boxShadow: `0 0 10px ${approved ? COLORS.success : COLORS.amber}`,
              opacity: approved ? 1 : waitingPulse,
            }}
          />
          <span style={{fontFamily: FONT_MONO, fontSize: 14, color: approved ? COLORS.textSoft : COLORS.amber}}>
            {approved ? 'access approved' : 'requesting access · OpenAI API / API key'}
          </span>
        </div>

        {/* waiting or inserting */}
        {!approved ? (
          <div style={{...lineStyle, color: COLORS.faint, marginTop: 6, opacity: 0.9}}>
            <span>waiting for approval</span>
            <span style={{opacity: Math.floor(frame / 8) % 2 === 0 ? 1 : 0.25}}>_</span>
          </div>
        ) : (
          <div
            style={{
              marginTop: 12,
              opacity: clamp01(approvedIn * 1.3),
              transform: `translateY(${(1 - approvedIn) * 10}px)`,
            }}
          >
            <div style={{...lineStyle, color: COLORS.text}}>
              <span style={{color: COLORS.success}}>✓</span> <span style={{color: COLORS.muted}}>approved by user</span>
            </div>
            <div style={{...lineStyle, marginTop: 6, color: COLORS.text}}>
              <span style={{color: COLORS.mint}}>$</span> export OPENAI_API_KEY=
              <span style={{display: 'inline-flex'}}>
                {Array.from(BULLETS).map((bullet, i) => {
                  const s = springAt(frame, fps, 135 + i * 1.5, SPRING.bouncy);
                  return (
                    <span
                      key={i}
                      style={{
                        display: 'inline-block',
                        opacity: clamp01(s * 1.5),
                        transform: `scale(${0.3 + 0.7 * s}) translateY(${(1 - s) * 4}px)`,
                        color: COLORS.mint,
                        textShadow: '0 0 12px rgba(125,243,228,0.45)',
                        marginLeft: 1.5,
                      }}
                    >
                      {bullet}
                    </span>
                  );
                })}
              </span>
              <span
                style={{
                  display: 'inline-block',
                  width: 9,
                  height: 19,
                  marginLeft: 5,
                  verticalAlign: 'middle',
                  backgroundColor: COLORS.mint,
                  opacity: cursorVisible ? 0.9 : 0.1,
                }}
              />
            </div>
            <div style={{fontFamily: FONT_MONO, fontSize: 12, color: COLORS.faint, marginTop: 5}}>
              inserted directly into terminal · value stays hidden
            </div>

            {/* agent keeps working */}
            <div
              style={{
                marginTop: 16,
                display: 'flex',
                flexDirection: 'column',
                gap: 6,
                opacity: clamp01(continuingIn * 1.3),
                transform: `translateY(${(1 - continuingIn) * 10}px)`,
              }}
            >
              <div style={{...lineStyle, color: COLORS.muted}}>
                <span style={{color: COLORS.faint}}>›</span> continuing task
                <span style={{color: COLORS.faint}}>...</span>
              </div>
              <div style={{...lineStyle, color: COLORS.muted, opacity: clamp01(patchIn * 1.3)}}>
                <span style={{color: COLORS.success}}>✓</span> patch applied
              </div>
              <div style={{...lineStyle, color: COLORS.muted, opacity: clamp01(testsIn * 1.3), display: 'flex', alignItems: 'center', gap: 8}}>
                <span
                  style={{
                    width: 12,
                    height: 12,
                    borderRadius: '50%',
                    border: `1.8px solid rgba(125,243,228,0.24)`,
                    borderTopColor: COLORS.mint,
                    display: 'inline-block',
                    transform: `rotate(${spinnerAngle}deg)`,
                    opacity: working ? 1 : 0.3,
                  }}
                />
                running tests
              </div>
              <div style={{marginTop: 6, display: 'flex', alignItems: 'center', gap: 12}}>
                <div
                  style={{
                    flex: 1,
                    height: 7,
                    borderRadius: 999,
                    background: 'rgba(255,255,255,0.07)',
                    overflow: 'hidden',
                  }}
                >
                  <div
                    style={{
                      width: `${progress}%`,
                      height: '100%',
                      borderRadius: 999,
                      background: 'linear-gradient(90deg, #7DF3E4, #7DD3FC, #B8A2FF)',
                      boxShadow: '0 0 14px rgba(125,243,228,0.45)',
                    }}
                  />
                </div>
                <span style={{fontFamily: FONT_MONO, fontSize: 12.5, color: COLORS.muted, width: 46, textAlign: 'right'}}>
                  {Math.round(progress)}%
                </span>
              </div>
            </div>
          </div>
        )}
      </div>

      {/* subtle inner scanline sheen */}
      <div
        style={{
          position: 'absolute',
          inset: 0,
          background:
            'radial-gradient(500px 250px at 80% 0%, rgba(125,243,228,0.08), transparent 70%), linear-gradient(180deg, transparent 60%, rgba(154,168,255,0.045) 100%)',
          pointerEvents: 'none',
        }}
      />
    </div>
  );
};
