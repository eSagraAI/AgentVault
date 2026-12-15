import React from 'react';
import {AbsoluteFill, useCurrentFrame, useVideoConfig} from 'remotion';
import {AuroraBackground} from '../components/AuroraBackground';
import {CursorBar, SpringChars} from '../components/Text';
import {COLORS, FONT_MONO, FONT_UI} from '../theme';
import {SPRING, clamp01, eased, springAt} from '../anim';

export const HookScene: React.FC = () => {
  const frame = useCurrentFrame();
  const {fps} = useVideoConfig();

  const terminalIn = springAt(frame, fps, 2, SPRING.snap);
  const hero = springAt(frame, fps, 75, SPRING.slam);
  const scenePush = 1 + eased(frame, 0, 120, 0, 0.026);
  const underline = springAt(frame, fps, 84, SPRING.smooth);
  const heroLines = [
    {text: 'Your agent needs', s: springAt(frame, fps, 75, SPRING.slam), gradient: false},
    {text: 'your secrets.', s: springAt(frame, fps, 77, SPRING.slam), gradient: true},
  ];

  return (
    <AbsoluteFill style={{backgroundColor: '#020408', overflow: 'hidden'}}>
      <AbsoluteFill style={{transform: `scale(${scenePush})`}}>
        <AuroraBackground frame={frame} fps={fps} accent="cool" intensity={0.38 + 0.28 * eased(frame, 30, 110, 0, 1)} particles />

        {/* Terminal */}
        <div
          style={{
            position: 'absolute',
            left: 400,
            top: 286,
            width: 1120,
            opacity: clamp01(terminalIn * 1.5) * (1 - 0.66 * clamp01(hero)),
            transform: `translateY(${(1 - terminalIn) * 28 + 30 * clamp01(hero)}px) scale(${(0.955 + 0.045 * terminalIn) * (1 - 0.045 * clamp01(hero))})`,
            filter: `blur(${clamp01(hero) * 5}px)`,
            borderRadius: 20,
            overflow: 'hidden',
            background: 'linear-gradient(165deg, rgba(8,14,24,0.94), rgba(4,8,14,0.97))',
            border: '1px solid rgba(255,255,255,0.10)',
            boxShadow: '0 40px 110px rgba(0,0,0,0.72), 0 0 90px rgba(125,243,228,0.06), inset 0 1px 0 rgba(255,255,255,0.08)',
            fontFamily: FONT_UI,
          }}
        >
          <div
            style={{
              height: 52,
              display: 'flex',
              alignItems: 'center',
              gap: 8,
              padding: '0 20px',
              borderBottom: '1px solid rgba(255,255,255,0.065)',
              background: 'rgba(255,255,255,0.018)',
            }}
          >
            <span style={{width: 10, height: 10, borderRadius: '50%', backgroundColor: 'rgba(255,255,255,0.16)'}} />
            <span style={{width: 10, height: 10, borderRadius: '50%', backgroundColor: 'rgba(255,255,255,0.11)'}} />
            <span style={{width: 10, height: 10, borderRadius: '50%', backgroundColor: 'rgba(255,255,255,0.075)'}} />
            <span style={{marginLeft: 12, fontFamily: FONT_MONO, fontSize: 13.5, color: COLORS.faint}}>terminal — agent</span>
          </div>
          <div style={{padding: '30px 34px 34px', display: 'flex', flexDirection: 'column', gap: 18}}>
            <div
              style={{
                fontFamily: FONT_MONO,
                fontSize: 31,
                lineHeight: 1.35,
                color: COLORS.text,
                whiteSpace: 'pre',
                letterSpacing: -0.55,
              }}
            >
              <span style={{color: COLORS.mint}}>$ </span>
              <SpringChars text={'agent run "fix flaky checkout tests"'} frame={frame} fps={fps} start={8} charStagger={0.74} />
              {frame < 43 ? <CursorBar frame={frame} fps={fps} height={30} /> : null}
            </div>
            <div
              style={{
                display: 'flex',
                alignItems: 'baseline',
                gap: 12,
                fontFamily: FONT_MONO,
                fontSize: 31,
                lineHeight: 1.35,
                color: COLORS.amber,
                letterSpacing: -0.55,
                opacity: frame >= 40 ? 1 : 0,
              }}
            >
              <span
                style={{
                  width: 10,
                  height: 10,
                  borderRadius: '50%',
                  backgroundColor: COLORS.amber,
                  boxShadow: `0 0 14px ${COLORS.amber}`,
                  display: 'inline-block',
                  marginRight: 4,
                }}
              />
              <span>
                <SpringChars text="I need your API key." frame={frame} fps={fps} start={43} charStagger={1.04} />
                {frame >= 43 && frame < 76 ? <CursorBar frame={frame} fps={fps} height={30} color={COLORS.amber} /> : null}
              </span>
            </div>
          </div>
        </div>

        {/* Giant headline */}
        {frame >= 73 ? (
          <div
            style={{
              position: 'absolute',
              inset: 0,
              display: 'flex',
              flexDirection: 'column',
              alignItems: 'center',
              justifyContent: 'center',
              paddingBottom: 44,
            }}
          >
            <div
              style={{
                position: 'absolute',
                width: 1300,
                height: 520,
                borderRadius: '50%',
                background:
                  'radial-gradient(ellipse at center, rgba(125,243,228,0.16) 0%, rgba(154,168,255,0.12) 38%, transparent 72%)',
                filter: 'blur(42px)',
                opacity: clamp01(hero) * 0.9,
              }}
            />
            <div
              style={{
                fontFamily: FONT_UI,
                fontWeight: 700,
                fontSize: 174,
                lineHeight: 0.95,
                letterSpacing: -7,
                textAlign: 'center',
                color: COLORS.text,
                position: 'relative',
              }}
            >
              {heroLines.map((line) => {
                const transform = `translateY(${(1 - line.s) * 14}px) scale(${1.16 - 0.16 * line.s})`;
                const opacity = clamp01(line.s * 1.8);
                if (line.gradient) {
                  return (
                    <div
                      key={line.text}
                      style={{
                        whiteSpace: 'nowrap',
                        backgroundImage: 'linear-gradient(94deg, #7DF3E4 0%, #7DD3FC 48%, #B8A2FF 100%)',
                        WebkitBackgroundClip: 'text',
                        backgroundClip: 'text',
                        color: 'transparent',
                        opacity,
                        transform,
                        transformOrigin: '50% 50%',
                        filter: 'drop-shadow(0 0 34px rgba(125,243,228,0.16))',
                      }}
                    >
                      {line.text}
                    </div>
                  );
                }
                return (
                  <div
                    key={line.text}
                    style={{whiteSpace: 'nowrap', opacity, transform, transformOrigin: '50% 50%'}}
                  >
                    {line.text}
                  </div>
                );
              })}
            </div>
            <div
              style={{
                position: 'absolute',
                top: 712,
                width: 680,
                height: 3,
                borderRadius: 99,
                background: 'linear-gradient(90deg, transparent, #7DF3E4 25%, #7DD3FC 55%, #B8A2FF 80%, transparent)',
                opacity: 0.74 * clamp01(hero),
                transform: `scaleX(${underline})`,
                boxShadow: '0 0 28px rgba(125,243,228,0.45)',
              }}
            />
          </div>
        ) : null}

        {/* subtle seconds counter / timecode? keep clean */}
        <div
          style={{
            position: 'absolute',
            left: 0,
            right: 0,
            bottom: 68,
            display: 'flex',
            justifyContent: 'center',
            opacity: 0.42 * clamp01(hero),
          }}
        >
          <div style={{width: 1, height: 46, background: 'linear-gradient(180deg, transparent, rgba(125,243,228,0.6), transparent)'}} />
        </div>
      </AbsoluteFill>
    </AbsoluteFill>
  );
};
