import React from 'react';
import {AbsoluteFill, useCurrentFrame, useVideoConfig} from 'remotion';
import {AuroraBackground} from '../components/AuroraBackground';
import {AgentVaultMark} from '../components/AgentVaultMark';
import {SpringText} from '../components/Text';
import {Icon} from '../components/Icon';
import {COLORS, FONT_UI} from '../theme';
import {SPRING, clamp01, eased, springAt} from '../anim';

const AuroraWave: React.FC<{frame: number; fps: number}> = ({frame, fps}) => {
  const t = frame / fps;
  const enter = eased(frame, 0, 58, 0, 1);
  const shift = Math.sin(t * 0.55) * 90 + (1 - enter) * -180;
  const shift2 = Math.cos(t * 0.42 + 0.8) * 120 + (1 - enter) * 200;
  return (
    <svg
      width="1920"
      height="720"
      viewBox="0 0 1920 720"
      fill="none"
      style={{position: 'absolute', left: 0, top: 70, overflow: 'visible', opacity: enter}}
    >
      <defs>
        <linearGradient id="waveA" x1="60" y1="220" x2="1860" y2="480" gradientUnits="userSpaceOnUse">
          <stop stopColor="#7DF3E4" stopOpacity="0" />
          <stop offset="0.22" stopColor="#7DF3E4" stopOpacity="0.8" />
          <stop offset="0.5" stopColor="#7DD3FC" stopOpacity="0.95" />
          <stop offset="0.78" stopColor="#B8A2FF" stopOpacity="0.8" />
          <stop offset="1" stopColor="#B8A2FF" stopOpacity="0" />
        </linearGradient>
        <linearGradient id="waveFill" x1="120" y1="300" x2="1800" y2="520" gradientUnits="userSpaceOnUse">
          <stop stopColor="#7DF3E4" stopOpacity="0" />
          <stop offset="0.3" stopColor="#7DF3E4" stopOpacity="0.18" />
          <stop offset="0.62" stopColor="#9AA8FF" stopOpacity="0.22" />
          <stop offset="1" stopColor="#B8A2FF" stopOpacity="0" />
        </linearGradient>
        <filter id="waveBlur" x="-20%" y="-50%" width="140%" height="200%">
          <feGaussianBlur stdDeviation="18" />
        </filter>
        <filter id="waveSoft" x="-20%" y="-50%" width="140%" height="200%">
          <feGaussianBlur stdDeviation="5" />
        </filter>
      </defs>

      {/* broad soft ribbon */}
      <g style={{transform: `translateX(${shift * 0.55}px)`}} filter="url(#waveBlur)" opacity="0.72">
        <path
          d="M-80 420 C 260 200, 560 520, 930 372 C 1270 238, 1510 126, 2010 304 L 2010 470 C 1540 318, 1280 412, 930 530 C 555 658, 240 344, -80 560 Z"
          fill="url(#waveFill)"
        />
      </g>

      {/* crisp aurora lines */}
      <g style={{transform: `translateX(${shift}px)`}}>
        <path
          d="M-120 448 C 290 244, 602 512, 960 386 C 1320 260, 1550 182, 2040 322"
          stroke="url(#waveA)"
          strokeWidth="3.2"
          strokeLinecap="round"
          filter="url(#waveSoft)"
        />
        <path
          d="M-120 472 C 312 286, 620 548, 978 420 C 1328 296, 1560 236, 2040 354"
          stroke="url(#waveA)"
          strokeWidth="1.6"
          strokeLinecap="round"
          opacity="0.8"
        />
      </g>
      <g style={{transform: `translateX(${shift2}px)`}} opacity="0.58">
        <path
          d="M-120 520 C 304 388, 620 606, 1020 466 C 1390 338, 1630 330, 2040 448"
          stroke="url(#waveA)"
          strokeWidth="2.2"
          strokeLinecap="round"
          filter="url(#waveSoft)"
        />
      </g>
    </svg>
  );
};

export const ClosingScene: React.FC = () => {
  const rawFrame = useCurrentFrame();
  const {fps} = useVideoConfig();
  // Hold the final composition perfectly still for the last 2 seconds (38.0-40.0s).
  const frame = Math.min(rawFrame, 180);

  const logoIn = clamp01(springAt(frame, fps, 0, SPRING.bouncy));
  const nameIn = clamp01(springAt(frame, fps, 15, SPRING.bouncy));
  const sloganIn = clamp01(springAt(frame, fps, 45, SPRING.modal));
  const ctaIn = clamp01(springAt(frame, fps, 75, SPRING.modal));
  const ringPulse = 0.55 + 0.45 * Math.sin((frame / fps) * Math.PI * 2 * 0.7);
  const ctaGlow = 0.32 + 0.16 * Math.sin((frame / fps) * Math.PI * 2 * 0.6);

  return (
    <AbsoluteFill style={{backgroundColor: COLORS.bg, overflow: 'hidden'}}>
      <AuroraBackground frame={frame} fps={fps} accent="closing" intensity={1.05} showGrid={false} particles />
      <AuroraWave frame={frame} fps={fps} />

      {/* radial logo glow */}
      <div
        style={{
          position: 'absolute',
          left: 960 - 420,
          top: 268 - 420,
          width: 840,
          height: 840,
          borderRadius: '50%',
          background:
            'radial-gradient(circle, rgba(125,243,228,0.22) 0%, rgba(125,215,252,0.15) 34%, rgba(154,168,255,0.12) 54%, transparent 72%)',
          filter: 'blur(36px)',
          opacity: logoIn * (0.7 + 0.3 * ringPulse),
        }}
      />

      {/* shockwave rings from logo */}
      {[0, 1, 2].map((i) => {
        const p = clamp01((frame - i * 6) / 46);
        if (frame < i * 6 || p >= 1) {
          return null;
        }
        const size = 180 + p * 520;
        return (
          <div
            key={i}
            style={{
              position: 'absolute',
              left: 960 - size / 2,
              top: 286 - size / 2,
              width: size,
              height: size,
              borderRadius: '50%',
              border: `1.5px solid rgba(125,243,228,${0.34 * (1 - p) * (1 - i * 0.2)})`,
              boxShadow: `0 0 36px rgba(125,243,228,${0.16 * (1 - p)})`,
              pointerEvents: 'none',
            }}
          />
        );
      })}

      <div
        style={{
          position: 'absolute',
          inset: 0,
          display: 'flex',
          flexDirection: 'column',
          alignItems: 'center',
          justifyContent: 'center',
          paddingBottom: 34,
          fontFamily: FONT_UI,
        }}
      >
        {/* logo mark */}
        <div
          style={{
            opacity: clamp01(logoIn * 1.5),
            transform: `scale(${0.42 + 0.58 * logoIn}) rotate(${(1 - logoIn) * -9}deg)`,
            marginBottom: 30,
          }}
        >
          <AgentVaultMark size={168} tile glow={1.25} rotateRing={frame * 0.65} />
        </div>

        {/* wordmark — exact visible word AgentVault */}
        <div
          style={{
            display: 'flex',
            alignItems: 'baseline',
            fontSize: 158,
            fontWeight: 700,
            letterSpacing: -6.4,
            lineHeight: 1,
            marginBottom: 26,
            opacity: clamp01(nameIn * 1.5),
            transform: `translateY(${(1 - nameIn) * 26}px) scale(${0.82 + 0.18 * nameIn})`,
            transformOrigin: '50% 70%',
          }}
        >
          <span style={{color: COLORS.text, textShadow: '0 20px 60px rgba(0,0,0,0.45)'}}>Agent</span>
          <span
            style={{
              backgroundImage: 'linear-gradient(100deg, #7DF3E4 0%, #7DD3FC 54%, #B8A2FF 100%)',
              WebkitBackgroundClip: 'text',
              backgroundClip: 'text',
              color: 'transparent',
              filter: 'drop-shadow(0 0 28px rgba(125,243,228,0.25))',
            }}
          >
            Vault
          </span>
        </div>

        {/* slogan */}
        <div
          style={{
            fontSize: 44,
            fontWeight: 500,
            letterSpacing: -0.85,
            color: COLORS.textSoft,
            marginBottom: 54,
            opacity: clamp01(sloganIn * 1.5),
            transform: `translateY(${(1 - sloganIn) * 22}px)`,
            textShadow: '0 12px 36px rgba(0,0,0,0.35)',
          }}
        >
          <SpringText
            text="Your vault. For you and your agents."
            frame={frame}
            fps={fps}
            start={45}
            config={SPRING.modal}
            from="up"
            staggerWords={1.35}
          />
        </div>

        {/* CTA */}
        <div
          style={{
            display: 'flex',
            alignItems: 'center',
            gap: 14,
            height: 76,
            padding: '0 32px 0 27px',
            borderRadius: 20,
            background: 'linear-gradient(180deg, rgba(13,25,42,0.88), rgba(7,15,27,0.92))',
            border: '1px solid rgba(125,243,228,0.33)',
            boxShadow: `0 28px 70px rgba(0,0,0,0.5), 0 0 ${38 + 18 * ringPulse}px rgba(125,243,228,${ctaGlow}), inset 0 1px 0 rgba(255,255,255,0.12)`,
            opacity: clamp01(ctaIn * 1.5),
            transform: `translateY(${(1 - ctaIn) * 26}px) scale(${0.9 + 0.1 * ctaIn})`,
          }}
        >
          <div
            style={{
              width: 42,
              height: 42,
              borderRadius: 12,
              display: 'flex',
              alignItems: 'center',
              justifyContent: 'center',
              background: 'rgba(125,243,228,0.11)',
              border: '1px solid rgba(125,243,228,0.22)',
              color: COLORS.mint,
            }}
          >
            <Icon name="github" size={23} color={COLORS.mint} strokeWidth={0} />
          </div>
          <span
            style={{
              fontSize: 31,
              fontWeight: 600,
              letterSpacing: -0.55,
              color: COLORS.text,
            }}
          >
            <SpringText
              text="github.com/eSagraAI/AgentVault"
              frame={frame}
              fps={fps}
              start={75}
              config={SPRING.modal}
              from="up"
              staggerWords={1}
            />
          </span>
          <Icon name="arrow" size={23} color={COLORS.mint} strokeWidth={1.9} />
        </div>
      </div>
    </AbsoluteFill>
  );
};
