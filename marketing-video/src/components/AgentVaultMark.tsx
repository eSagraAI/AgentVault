import React, {useId} from 'react';
import {COLORS} from '../theme';
import {clamp01} from '../anim';

type Props = {
  size: number;
  /** 0..1 line-drawing progress. */
  progress?: number;
  tile?: boolean;
  glow?: number;
  rotateRing?: number;
  style?: React.CSSProperties;
};

/**
 * AgentVault mark recreated from assets/branding/agentvault-mark.svg.
 * `tile` renders the full app-icon tile; without tile it renders the luminous
 * shield, dial, spark and satellite used for the line-draw reveal.
 */
export const AgentVaultMark: React.FC<Props> = ({
  size,
  progress = 1,
  tile = false,
  glow = 1,
  rotateRing = 0,
  style,
}) => {
  const uid = useId().replace(/[^a-zA-Z0-9_-]/g, '');
  const p = clamp01(progress);
  const shield = clamp01(p * 1.35);
  const inner = clamp01((p - 0.16) * 1.3);
  const dial = clamp01((p - 0.3) * 1.35);
  const spark = clamp01((p - 0.52) * 1.6);
  const tick = clamp01((p - 0.68) * 2.2);
  const satellite = clamp01((p - 0.78) * 2.4);

  const draw = (value: number): React.CSSProperties => ({
    strokeDasharray: 1,
    strokeDashoffset: 1 - value,
    opacity: value <= 0.001 ? 0 : 1,
  });

  const auroraId = `aurora-${uid}`;
  const tileId = `tile-${uid}`;
  const shieldFillId = `shield-${uid}`;
  const sparkId = `spark-${uid}`;
  const edgeId = `edge-${uid}`;
  const tileClipId = `tileclip-${uid}`;

  return (
    <div
      style={{
        width: size,
        height: size,
        position: 'relative',
        filter: `drop-shadow(0 0 ${28 * glow}px rgba(125,243,228,0.36)) drop-shadow(0 0 ${54 * glow}px rgba(154,168,255,0.22))`,
        ...style,
      }}
    >
      <svg viewBox="0 0 256 256" width={size} height={size} fill="none" style={{overflow: 'visible'}}>
        <defs>
          <linearGradient id={auroraId} x1="58" y1="38" x2="204" y2="222" gradientUnits="userSpaceOnUse">
            <stop stopColor="#9BFBEF" />
            <stop offset="0.48" stopColor="#8FD8FF" />
            <stop offset="1" stopColor="#B8A2FF" />
          </linearGradient>
          <linearGradient id={tileId} x1="16" y1="12" x2="240" y2="244" gradientUnits="userSpaceOnUse">
            <stop stopColor="#1B3657" />
            <stop offset="0.5" stopColor="#101B35" />
            <stop offset="1" stopColor="#1D254D" />
          </linearGradient>
          <radialGradient id={shieldFillId} cx="0" cy="0" r="1" gradientUnits="userSpaceOnUse" gradientTransform="translate(128 118) rotate(90) scale(108)">
            <stop stopColor="#D4FFF8" stopOpacity={tile ? 0.16 : 0.06} />
            <stop offset="0.5" stopColor="#8FB4FF" stopOpacity={tile ? 0.12 : 0.045} />
            <stop offset="1" stopColor="#0A1220" stopOpacity={0.2} />
          </radialGradient>
          <linearGradient id={sparkId} x1="104" y1="98" x2="152" y2="152" gradientUnits="userSpaceOnUse">
            <stop stopColor="#FFFFFF" />
            <stop offset="0.5" stopColor="#D8FFFA" />
            <stop offset="1" stopColor="#AEC8FF" />
          </linearGradient>
          <linearGradient id={edgeId} x1="44" y1="22" x2="216" y2="238" gradientUnits="userSpaceOnUse">
            <stop stopColor="#FFFFFF" stopOpacity="0.32" />
            <stop offset="0.5" stopColor="#FFFFFF" stopOpacity="0.08" />
            <stop offset="1" stopColor="#FFFFFF" stopOpacity="0.18" />
          </linearGradient>
          <clipPath id={tileClipId}>
            <rect x="8" y="8" width="240" height="240" rx="62" />
          </clipPath>
        </defs>

        {tile ? (
          <g>
            <g clipPath={`url(#${tileClipId})`}>
              <rect x="8" y="8" width="240" height="240" rx="62" fill={`url(#${tileId})`} />
              <rect x="8" y="8" width="240" height="240" rx="62" fill="#0B1526" opacity="0.2" />
              <circle cx="82" cy="72" r="120" fill="#7DF3E4" opacity="0.08" />
              <circle cx="190" cy="198" r="130" fill="#9AA8FF" opacity="0.11" />
            </g>
            <rect x="9" y="9" width="238" height="238" rx="61" stroke={`url(#${edgeId})`} strokeWidth="1.6" />
          </g>
        ) : null}

        {/* soft interior bloom */}
        <path
          d="M128 32L203 62V123C203 167 173.5 199.5 128 223C82.5 199.5 53 167 53 123V62L128 32Z"
          fill={`url(#${shieldFillId})`}
          opacity={tile ? 1 : shield}
        />

        {/* outer shield */}
        <path
          d="M128 32L203 62V123C203 167 173.5 199.5 128 223C82.5 199.5 53 167 53 123V62L128 32Z"
          pathLength={1}
          stroke={`url(#${auroraId})`}
          strokeWidth={tile ? 8 : 6.5}
          strokeLinejoin="round"
          style={draw(shield)}
        />
        {/* inner shield hairline */}
        <path
          d="M128 46L192 70.5V122C192 158.5 167 187 128 207.5C89 187 64 158.5 64 122V70.5L128 46Z"
          pathLength={1}
          stroke="#FFFFFF"
          strokeOpacity={tile ? 0.1 : 0.18}
          strokeWidth="1.5"
          strokeLinejoin="round"
          style={draw(inner)}
        />

        {/* dial ticks */}
        <g style={{opacity: tick}}>
          <path d="M128 72V85M128 163V176M77 124H90M166 124H179" stroke={`url(#${auroraId})`} strokeWidth="5" strokeLinecap="round" opacity="0.82" />
        </g>

        {/* dial ring */}
        <circle
          cx="128"
          cy="124"
          r="38"
          pathLength={1}
          stroke={`url(#${auroraId})`}
          strokeWidth={tile ? 7.5 : 6.5}
          style={draw(dial)}
          transform={`rotate(${rotateRing} 128 124)`}
        />
        <circle
          cx="128"
          cy="124"
          r="38"
          stroke="#0A1220"
          strokeOpacity="0.38"
          strokeWidth={tile ? 7.5 : 6.5}
          strokeDasharray="3 19.4"
          strokeLinecap="round"
          opacity={dial}
          transform={`rotate(${rotateRing} 128 124)`}
        />

        {/* inner glow + four point spark */}
        <g style={{opacity: spark}}>
          <circle cx="128" cy="124" r="26" fill="#7DF3E4" fillOpacity="0.12" />
          <path
            d="M128 93C132.2 109.5 141.5 118.8 158 124C141.5 129.2 132.2 138.5 128 155C123.8 138.5 114.5 129.2 98 124C114.5 118.8 123.8 109.5 128 93Z"
            fill={`url(#${sparkId})`}
            transform={`translate(128 124) scale(${0.86 + 0.14 * spark}) translate(-128 -124)`}
          />
          <circle cx="128" cy="124" r="4.8" fill="#FFFFFF" />
        </g>

        {/* satellite */}
        <g style={{opacity: satellite}}>
          <circle cx="186" cy="72" r="10" stroke="#8FF8EB" strokeOpacity="0.4" strokeWidth="2" />
          <circle cx="186" cy="72" r="5.2" fill={COLORS.mint} />
        </g>
      </svg>
    </div>
  );
};
