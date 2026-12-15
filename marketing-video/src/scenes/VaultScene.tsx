import React from 'react';
import {AbsoluteFill, useCurrentFrame, useVideoConfig} from 'remotion';
import {AuroraBackground} from '../components/AuroraBackground';
import {AppWindow, APP_WINDOW_HEIGHT, APP_WINDOW_WIDTH} from '../components/AppWindow';
import {AgentVaultMark} from '../components/AgentVaultMark';
import {SpringText} from '../components/Text';
import {COLORS, FONT_UI} from '../theme';
import {SPRING, clamp01, eased, springAt} from '../anim';

export const VaultScene: React.FC = () => {
  const frame = useCurrentFrame();
  const {fps} = useVideoConfig();

  const drawProgress = clamp01(springAt(frame, fps, 0, {damping: 18, stiffness: 44, mass: 0.85}));
  const heroIn = springAt(frame, fps, 0, SPRING.snap);
  const textIn = springAt(frame, fps, 45, SPRING.modal);
  const heroOut = springAt(frame, fps, 88, SPRING.out);
  const uiFrame = Math.max(0, frame - 90);
  const zoom = 1 + eased(frame, 154, 210, 0, 0.032);
  const pulse = 0.25 + 0.25 * Math.sin((Math.max(0, frame - 154) / fps) * Math.PI * 2 * 0.45);

  const heroVisible = frame < 116;
  const heroOpacity = clamp01(heroIn * 1.5) * (1 - clamp01(heroOut));
  const heroScale = (0.86 + 0.14 * heroIn) * (1 + 0.06 * clamp01(heroOut));
  const heroY = (1 - heroIn) * 28 - 54 * clamp01(heroOut);

  const auraRotate = frame * 0.45;

  return (
    <AbsoluteFill style={{backgroundColor: COLORS.bg, overflow: 'hidden'}}>
      <AuroraBackground
        frame={frame}
        fps={fps}
        accent="mint"
        intensity={0.82 + 0.18 * easeInOut(frame, 0, 210)}
        showGrid={frame >= 90}
        particles
      />

      {/* Hero shield + Meet AgentVault */}
      {heroVisible ? (
        <AbsoluteFill
          style={{
            alignItems: 'center',
            justifyContent: 'flex-start',
            opacity: heroOpacity,
            transform: `translateY(${heroY}px) scale(${heroScale})`,
            zIndex: 5,
          }}
        >
          <div
            style={{
              position: 'absolute',
              top: 92,
              width: 620,
              height: 620,
              borderRadius: '50%',
              background:
                'radial-gradient(circle, rgba(125,243,228,0.24) 0%, rgba(125,215,252,0.15) 34%, rgba(154,168,255,0.12) 54%, transparent 72%)',
              filter: 'blur(38px)',
              opacity: 0.42 + 0.58 * drawProgress,
            }}
          />
          {/* rotating orbital rings */}
          <svg
            width="640"
            height="640"
            viewBox="0 0 640 640"
            style={{position: 'absolute', top: 82, transform: `rotate(${auraRotate}deg)`, opacity: 0.55 * drawProgress}}
          >
            <circle cx="320" cy="320" r="246" stroke="url(#vaultRing)" strokeWidth="1.2" strokeDasharray="3 14" fill="none" strokeLinecap="round" />
            <circle cx="320" cy="320" r="288" stroke="url(#vaultRing)" strokeWidth="0.9" strokeDasharray="1 18" fill="none" opacity="0.65" />
            <defs>
              <linearGradient id="vaultRing" x1="80" y1="80" x2="560" y2="560" gradientUnits="userSpaceOnUse">
                <stop stopColor="#7DF3E4" />
                <stop offset="0.55" stopColor="#7DD3FC" />
                <stop offset="1" stopColor="#B8A2FF" />
              </linearGradient>
            </defs>
          </svg>

          <div style={{position: 'absolute', top: 136}}>
            <AgentVaultMark size={404} progress={drawProgress} tile={false} glow={1.35} rotateRing={frame * 0.8} />
          </div>

          <div
            style={{
              position: 'absolute',
              top: 624,
              display: 'flex',
              flexDirection: 'column',
              alignItems: 'center',
              gap: 20,
            }}
          >
            <div
              style={{
                fontFamily: FONT_UI,
                fontWeight: 700,
                fontSize: 118,
                letterSpacing: -5.2,
                lineHeight: 1,
                color: COLORS.text,
                textShadow: '0 24px 70px rgba(0,0,0,0.45)',
              }}
            >
              <SpringText text="Meet AgentVault." frame={frame} fps={fps} start={45} config={SPRING.modal} from="scale" staggerWords={2} />
            </div>
            <div
              style={{
                width: 520 * clamp01(textIn),
                height: 2,
                borderRadius: 99,
                background: 'linear-gradient(90deg, transparent, rgba(125,243,228,0.85), rgba(154,168,255,0.85), transparent)',
                boxShadow: '0 0 26px rgba(125,243,228,0.35)',
              }}
            />
          </div>
        </AbsoluteFill>
      ) : null}

      {/* Mounting app interface */}
      {frame >= 90 ? (
        <AbsoluteFill style={{alignItems: 'center', justifyContent: 'center', zIndex: 3}}>
          <div
            style={{
              width: APP_WINDOW_WIDTH,
              height: APP_WINDOW_HEIGHT,
              transform: `scale(${zoom})`,
              transformOrigin: '50% 50%',
            }}
          >
            <AppWindow frame={frame} fps={fps} assembleStart={90} highlightPulse={frame >= 154 ? pulse : 0} />
          </div>
          {/* subtle floating platform glow below window */}
          <div
            style={{
              position: 'absolute',
              bottom: 32,
              width: 1280,
              height: 80,
              borderRadius: '50%',
              background: 'radial-gradient(ellipse at center, rgba(125,243,228,0.16), transparent 70%)',
              filter: 'blur(28px)',
              opacity: clamp01(uiFrame / 30) * 0.7,
              pointerEvents: 'none',
            }}
          />
        </AbsoluteFill>
      ) : null}

      {/* small continuity beam during scene */}
      <div
        style={{
          position: 'absolute',
          left: '50%',
          top: 0,
          width: 1,
          height: 120,
          background: 'linear-gradient(180deg, rgba(125,243,228,0.65), transparent)',
          opacity: 0.4 * (1 - clamp01(heroOut)) + 0.12 * clamp01(heroOut),
          transform: 'translateX(-50%)',
        }}
      />
    </AbsoluteFill>
  );
};

const easeInOut = (frame: number, start: number, end: number) => {
  const value = eased(frame, start, end, 0, 1);
  return value * value * (3 - 2 * value);
};
