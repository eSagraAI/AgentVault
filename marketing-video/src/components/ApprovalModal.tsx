import React from 'react';
import {COLORS, FONT_UI} from '../theme';
import {Icon} from './Icon';

export const MODAL_RECT = {left: 580, top: 242, width: 760, height: 596};
export const APPROVE_BUTTON = {x: 1204, y: 773};

type Props = {
  hover: number;
  pressed: number;
  clicked: boolean;
};

const FieldRow: React.FC<{
  label: string;
  value: string;
  icon: React.ReactNode;
  accent?: string;
}> = ({label, value, icon, accent = COLORS.mint}) => {
  return (
    <div
      style={{
        display: 'flex',
        alignItems: 'center',
        gap: 14,
        padding: '13px 15px',
        borderRadius: 13,
        background: 'rgba(255,255,255,0.026)',
        border: '1px solid rgba(255,255,255,0.065)',
      }}
    >
      <div
        style={{
          width: 36,
          height: 36,
          borderRadius: 10,
          backgroundColor: `${accent}16`,
          border: `1px solid ${accent}28`,
          display: 'flex',
          alignItems: 'center',
          justifyContent: 'center',
          color: accent,
          flexShrink: 0,
        }}
      >
        {icon}
      </div>
      <div style={{flex: 1, minWidth: 0}}>
        <div style={{fontSize: 10.5, fontWeight: 600, letterSpacing: 1.25, color: COLORS.faint, marginBottom: 3}}>
          {label.toUpperCase()}
        </div>
        <div style={{fontSize: 15, fontWeight: 550, color: COLORS.text, letterSpacing: -0.1}}>{value}</div>
      </div>
    </div>
  );
};

export const ApprovalModal: React.FC<Props> = ({hover, pressed, clicked}) => {
  const hoverScale = 1 + 0.035 * hover - 0.065 * pressed;
  const approveGlow = 0.25 + 0.42 * hover + 0.35 * pressed;
  return (
    <div
      style={{
        position: 'absolute',
        left: MODAL_RECT.left,
        top: MODAL_RECT.top,
        width: MODAL_RECT.width,
        height: MODAL_RECT.height,
        borderRadius: 26,
        padding: 2,
        background: 'linear-gradient(140deg, rgba(125,243,228,0.65), rgba(154,168,255,0.24) 42%, rgba(184,162,255,0.62))',
        boxShadow: '0 50px 140px rgba(0,0,0,0.72), 0 0 110px rgba(154,168,255,0.20)',
        fontFamily: FONT_UI,
        color: COLORS.text,
      }}
    >
      <div
        style={{
          width: '100%',
          height: '100%',
          borderRadius: 24,
          background: 'linear-gradient(165deg, #0B1527 0%, #070E1A 56%, #08101D 100%)',
          padding: '30px 32px 28px',
          display: 'flex',
          flexDirection: 'column',
          position: 'relative',
          overflow: 'hidden',
        }}
      >
        {/* inner glow */}
        <div
          style={{
            position: 'absolute',
            inset: 0,
            background:
              'radial-gradient(420px 240px at 10% 0%, rgba(125,243,228,0.11), transparent 72%), radial-gradient(520px 320px at 96% 98%, rgba(154,168,255,0.13), transparent 72%)',
            pointerEvents: 'none',
          }}
        />

        {/* header */}
        <div style={{display: 'flex', alignItems: 'center', gap: 15, position: 'relative'}}>
          <div
            style={{
              width: 50,
              height: 50,
              borderRadius: 15,
              display: 'flex',
              alignItems: 'center',
              justifyContent: 'center',
              background: 'linear-gradient(145deg, rgba(154,168,255,0.26), rgba(125,243,228,0.12))',
              border: '1px solid rgba(154,168,255,0.36)',
              color: COLORS.violet,
              boxShadow: '0 12px 30px rgba(154,168,255,0.18)',
            }}
          >
            <Icon name="shield" size={25} color={COLORS.violet} strokeWidth={1.85} />
          </div>
          <div style={{flex: 1}}>
            <div style={{fontSize: 25, fontWeight: 700, letterSpacing: -0.55}}>Approval request</div>
            <div style={{fontSize: 13.5, color: COLORS.muted, marginTop: 4}}>Coding Agent is asking to use a secret.</div>
          </div>
          <div
            style={{
              padding: '6px 11px',
              borderRadius: 999,
              border: '1px solid rgba(184,162,255,0.24)',
              background: 'rgba(184,162,255,0.09)',
              fontSize: 11,
              fontWeight: 600,
              color: COLORS.violet,
              letterSpacing: 0.35,
            }}
          >
            ACTION REQUIRED
          </div>
        </div>

        <div style={{height: 1, margin: '20px 0 18px', background: 'linear-gradient(90deg, rgba(255,255,255,0.12), rgba(255,255,255,0.025))'}} />

        {/* fields */}
        <div style={{display: 'flex', flexDirection: 'column', gap: 10, position: 'relative'}}>
          <div style={{display: 'flex', gap: 10}}>
            <div style={{flex: 1}}>
              <FieldRow
                label="Agent"
                value="Coding Agent"
                accent={COLORS.violet}
                icon={<Icon name="agent" size={17} color={COLORS.violet} />}
              />
            </div>
            <div style={{flex: 1}}>
              <FieldRow
                label="Item"
                value="OpenAI API"
                accent={COLORS.iris}
                icon={<Icon name="key" size={17} color={COLORS.iris} />}
              />
            </div>
          </div>
          <FieldRow
            label="Field"
            value="API key"
            accent={COLORS.mint}
            icon={<Icon name="lock" size={17} color={COLORS.mint} />}
          />
          <div
            style={{
              padding: '13px 15px',
              borderRadius: 13,
              background: 'rgba(125,243,228,0.045)',
              border: '1px solid rgba(125,243,228,0.14)',
            }}
          >
            <div style={{fontSize: 10.5, fontWeight: 600, letterSpacing: 1.25, color: COLORS.faint, marginBottom: 4}}>REASON</div>
            <div style={{fontSize: 15, fontWeight: 550, color: COLORS.text}}>Insert API key into terminal</div>
          </div>
        </div>

        <div style={{display: 'flex', alignItems: 'center', gap: 8, marginTop: 15, color: COLORS.muted, fontSize: 12.5}}>
          <Icon name="shield" size={14} color={COLORS.mint} />
          <span>The agent never sees this value.</span>
        </div>

        {/* footer buttons */}
        <div
          style={{
            marginTop: 'auto',
            display: 'flex',
            justifyContent: 'flex-end',
            alignItems: 'center',
            gap: 12,
            position: 'relative',
          }}
        >
          <div
            style={{
              width: 122,
              height: 54,
              borderRadius: 14,
              display: 'flex',
              alignItems: 'center',
              justifyContent: 'center',
              background: 'rgba(255,255,255,0.035)',
              border: '1px solid rgba(255,255,255,0.10)',
              color: COLORS.textSoft,
              fontSize: 15,
              fontWeight: 600,
            }}
          >
            Deny
          </div>
          <div
            style={{
              width: 188,
              height: 54,
              borderRadius: 14,
              display: 'flex',
              alignItems: 'center',
              justifyContent: 'center',
              gap: 8,
              background: 'linear-gradient(135deg, #7DF3E4 0%, #7DD3FC 48%, #B8A2FF 112%)',
              color: '#051019',
              fontSize: 15.5,
              fontWeight: 700,
              letterSpacing: -0.15,
              transform: `scale(${hoverScale})`,
              boxShadow: `0 ${10 + 6 * hover}px ${28 + 16 * hover}px rgba(125,243,228,${approveGlow}), inset 0 1px 0 rgba(255,255,255,0.55)`,
            }}
          >
            <Icon name={clicked ? 'check' : 'shield'} size={17} color="#051019" strokeWidth={2.1} />
            {clicked ? 'Approved' : 'Approve'}
          </div>
        </div>
      </div>
    </div>
  );
};

export const CursorIcon: React.FC<{clicked: boolean; pressed: number}> = ({clicked, pressed}) => {
  const scale = 1.22 - 0.16 * pressed + (clicked ? 0.04 : 0);
  return (
    <svg
      width="34"
      height="44"
      viewBox="0 0 24 32"
      style={{
        display: 'block',
        transform: `scale(${scale})`,
        transformOrigin: '0 0',
        filter: 'drop-shadow(0 6px 10px rgba(0,0,0,0.55)) drop-shadow(0 0 2px rgba(255,255,255,0.65))',
      }}
    >
      <path
        d="M2 2 L2 25 L8.4 19.2 L12.6 29 L16.6 27.2 L12.4 17.7 L21 17.2 Z"
        fill="#F7FBFF"
        stroke="#06101C"
        strokeWidth="1.7"
        strokeLinejoin="round"
      />
    </svg>
  );
};
