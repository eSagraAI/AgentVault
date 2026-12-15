import React from 'react';
import {COLORS, FONT_MONO, FONT_UI} from '../theme';
import {SPRING, clamp01, springAt} from '../anim';
import {AgentVaultMark} from './AgentVaultMark';
import {Icon, IconName} from './Icon';

export const APP_WINDOW_WIDTH = 1640;
export const APP_WINDOW_HEIGHT = 920;

type ItemRow = {
  title: string;
  kind: string;
  sub: string;
  icon: IconName;
  color: string;
  selected?: boolean;
  count?: string;
};

const ITEMS: ItemRow[] = [
  {title: 'GitHub', kind: 'Login', sub: 'github.com', icon: 'login', color: COLORS.mint},
  {title: 'OpenAI API', kind: 'API key', sub: 'production', icon: 'key', color: COLORS.iris, selected: true},
  {title: 'Stripe', kind: 'API key', sub: 'payments', icon: 'key', color: COLORS.violet},
  {title: 'AWS Production', kind: 'Login', sub: 'console.aws.amazon.com', icon: 'login', color: COLORS.sky},
  {title: 'Production SSH', kind: 'SSH key', sub: 'deploy@prod', icon: 'ssh', color: COLORS.mint},
  {title: 'Recovery codes', kind: 'Secure note', sub: '12 codes', icon: 'note', color: COLORS.amber},
  {title: 'Visa · Personal', kind: 'Card', sub: '•••• 4242', icon: 'card', color: COLORS.violet},
  {title: 'Notion', kind: 'Login', sub: 'notion.so', icon: 'login', color: COLORS.sky},
];

const NAV_ITEMS: Array<{label: string; icon: IconName; count?: string; active?: boolean}> = [
  {label: 'All items', icon: 'grid', count: '8', active: true},
  {label: 'Favorites', icon: 'star', count: '2'},
  {label: 'Agent access', icon: 'agent', count: '1'},
  {label: 'Trash', icon: 'trash'},
];

const CATEGORIES: Array<{label: string; icon: IconName; color: string}> = [
  {label: 'Logins', icon: 'login', color: COLORS.mint},
  {label: 'API keys', icon: 'key', color: COLORS.iris},
  {label: 'Secure notes', icon: 'note', color: COLORS.amber},
  {label: 'Cards', icon: 'card', color: COLORS.violet},
  {label: 'Identities', icon: 'user', color: COLORS.sky},
  {label: 'SSH keys', icon: 'ssh', color: COLORS.mint},
];

type PieceStyle = React.CSSProperties;

const Piece: React.FC<{s: number; children: React.ReactNode; style?: PieceStyle}> = ({s, children, style}) => {
  const op = clamp01(s * 1.55);
  const y = (1 - s) * 18;
  const sc = 0.982 + 0.018 * s;
  return (
    <div
      style={{
        opacity: op,
        transform: `translate3d(0, ${y}px, 0) scale(${sc})`,
        ...style,
      }}
    >
      {children}
    </div>
  );
};

type Props = {
  /** Local frame used only when assembleStart is provided. */
  frame?: number;
  fps?: number;
  /** Local frame at which the window starts mounting piece by piece. */
  assembleStart?: number;
  /** 0..1 extra pulse on the selected API key row. */
  highlightPulse?: number;
};

export const AppWindow: React.FC<Props> = ({frame = 9999, fps = 30, assembleStart, highlightPulse = 0}) => {
  const s = (delay: number, config = SPRING.modal) =>
    assembleStart === undefined ? 1 : springAt(frame, fps, assembleStart + delay, config);
  const shell = s(0, SPRING.snap);
  const sidebar = s(5);
  const topbar = s(9);
  const listHead = s(13);
  const detail = s(28);
  const footer = s(52);
  const pulse = clamp01(highlightPulse);

  return (
    <div
      style={{
        width: APP_WINDOW_WIDTH,
        height: APP_WINDOW_HEIGHT,
        borderRadius: 28,
        overflow: 'hidden',
        position: 'relative',
        color: COLORS.text,
        fontFamily: FONT_UI,
        background: 'linear-gradient(150deg, #07101C 0%, #050B14 55%, #060D1A 100%)',
        border: '1px solid rgba(255,255,255,0.105)',
        boxShadow:
          '0 65px 170px rgba(0,0,0,0.72), 0 0 130px rgba(125,243,228,0.055), inset 0 1px 0 rgba(255,255,255,0.08)',
        transform: `scale(${0.965 + 0.035 * shell})`,
        opacity: clamp01(shell * 1.4),
      }}
    >
      {/* Ambient glows inside window */}
      <div
        style={{
          position: 'absolute',
          inset: 0,
          background:
            'radial-gradient(600px 420px at 14% 8%, rgba(125,243,228,0.10), transparent 70%), radial-gradient(720px 520px at 92% 94%, rgba(154,168,255,0.12), transparent 72%)',
          pointerEvents: 'none',
        }}
      />

      {/* Integrated Windows titlebar */}
      <div
        style={{
          height: 44,
          display: 'flex',
          alignItems: 'center',
          justifyContent: 'space-between',
          padding: '0 18px',
          borderBottom: '1px solid rgba(255,255,255,0.06)',
          background: 'rgba(6,13,24,0.72)',
          position: 'relative',
          zIndex: 5,
        }}
      >
        <div style={{display: 'flex', alignItems: 'center', gap: 10}}>
          <AgentVaultMark size={20} tile />
          <span style={{fontSize: 12.5, fontWeight: 600, letterSpacing: 0.1, color: 'rgba(180,196,216,0.86)'}}>AgentVault</span>
          <span style={{width: 1, height: 13, backgroundColor: 'rgba(255,255,255,0.10)'}} />
          <span style={{fontSize: 12, color: COLORS.faint}}>Personal</span>
        </div>
        <div style={{display: 'flex', alignItems: 'center', gap: 22}}>
          <div style={{width: 11, height: 1.5, backgroundColor: COLORS.muted, borderRadius: 1}} />
          <div style={{width: 10, height: 10, border: `1.5px solid ${COLORS.muted}`, borderRadius: 2}} />
          <svg width="11" height="11" viewBox="0 0 12 12">
            <path d="M1.5 1.5 10.5 10.5M10.5 1.5 1.5 10.5" stroke={COLORS.muted} strokeWidth="1.5" strokeLinecap="round" />
          </svg>
        </div>
      </div>

      <div style={{display: 'flex', height: APP_WINDOW_HEIGHT - 44, position: 'relative', zIndex: 2}}>
        {/* Sidebar */}
        <Piece
          s={sidebar}
          style={{
            width: 250,
            flexShrink: 0,
            background: 'linear-gradient(180deg, #08121F 0%, #060D17 100%)',
            borderRight: '1px solid rgba(255,255,255,0.065)',
            padding: '20px 14px 16px',
            display: 'flex',
            flexDirection: 'column',
            gap: 18,
          }}
        >
          <div style={{display: 'flex', alignItems: 'center', gap: 11, paddingLeft: 6}}>
            <AgentVaultMark size={32} tile />
            <div style={{fontSize: 19.5, fontWeight: 700, letterSpacing: -0.5, lineHeight: 1}}>
              <span style={{color: COLORS.text}}>Agent</span>
              <span style={{color: COLORS.mint}}>Vault</span>
            </div>
          </div>

          <div
            style={{
              display: 'flex',
              alignItems: 'center',
              justifyContent: 'space-between',
              padding: '10px 12px',
              borderRadius: 12,
              background: 'rgba(255,255,255,0.035)',
              border: '1px solid rgba(255,255,255,0.07)',
              fontSize: 13.5,
              color: COLORS.textSoft,
            }}
          >
            <div style={{display: 'flex', alignItems: 'center', gap: 9}}>
              <Icon name="shield" size={15} color={COLORS.mint} strokeWidth={1.8} />
              <span style={{fontWeight: 500}}>Personal</span>
            </div>
            <Icon name="chevron" size={13} color={COLORS.muted} style={{transform: 'rotate(90deg)'}} />
          </div>

          <div style={{display: 'flex', flexDirection: 'column', gap: 4}}>
            {NAV_ITEMS.map((item, i) => (
              <Piece
                key={item.label}
                s={s(7 + i * 2)}
                style={{
                  display: 'flex',
                  alignItems: 'center',
                  gap: 11,
                  padding: '10px 12px',
                  borderRadius: 11,
                  background: item.active
                    ? 'linear-gradient(90deg, rgba(125,243,228,0.13), rgba(154,168,255,0.08))'
                    : 'transparent',
                  border: item.active ? '1px solid rgba(125,243,228,0.20)' : '1px solid transparent',
                  color: item.active ? COLORS.text : COLORS.muted,
                  fontSize: 14,
                  fontWeight: item.active ? 600 : 500,
                }}
              >
                <Icon name={item.icon} size={17} color={item.active ? COLORS.mint : COLORS.muted} />
                <span style={{flex: 1}}>{item.label}</span>
                {item.count ? (
                  <span style={{fontSize: 12, color: item.active ? COLORS.mint : COLORS.faint, fontFamily: FONT_MONO}}>{item.count}</span>
                ) : null}
              </Piece>
            ))}
          </div>

          <div style={{height: 1, background: 'linear-gradient(90deg, transparent, rgba(255,255,255,0.10), transparent)'}} />

          <div style={{display: 'flex', flexDirection: 'column', gap: 4}}>
            <div style={{fontSize: 10.5, letterSpacing: 1.6, fontWeight: 600, color: COLORS.faint, padding: '2px 12px 7px'}}>CATEGORIES</div>
            {CATEGORIES.map((cat, i) => (
              <Piece
                key={cat.label}
                s={s(17 + i * 2)}
                style={{
                  display: 'flex',
                  alignItems: 'center',
                  gap: 11,
                  padding: '8px 12px',
                  borderRadius: 10,
                  color: COLORS.muted,
                  fontSize: 13.5,
                  fontWeight: 500,
                }}
              >
                <Icon name={cat.icon} size={16} color={cat.color} strokeWidth={1.65} />
                <span>{cat.label}</span>
              </Piece>
            ))}
          </div>

          <div style={{flex: 1}} />

          <Piece
            s={s(30)}
            style={{
              display: 'flex',
              alignItems: 'center',
              gap: 10,
              padding: '11px 12px',
              borderRadius: 13,
              background: 'rgba(125,243,228,0.055)',
              border: '1px solid rgba(125,243,228,0.13)',
            }}
          >
            <div
              style={{
                width: 30,
                height: 30,
                borderRadius: 9,
                display: 'flex',
                alignItems: 'center',
                justifyContent: 'center',
                backgroundColor: 'rgba(125,243,228,0.11)',
              }}
            >
              <Icon name="unlock" size={16} color={COLORS.mint} />
            </div>
            <div>
              <div style={{fontSize: 12.5, fontWeight: 600, color: COLORS.textSoft}}>Vault unlocked</div>
              <div style={{fontSize: 11, color: COLORS.faint, marginTop: 2}}>Auto-lock · 5 min</div>
            </div>
          </Piece>
        </Piece>

        {/* Main column */}
        <div style={{flex: 1, display: 'flex', flexDirection: 'column', minWidth: 0}}>
          {/* Top bar */}
          <Piece
            s={topbar}
            style={{
              height: 68,
              display: 'flex',
              alignItems: 'center',
              justifyContent: 'space-between',
              padding: '0 24px',
              borderBottom: '1px solid rgba(255,255,255,0.06)',
              background: 'rgba(7,15,26,0.55)',
            }}
          >
            <div
              style={{
                width: 420,
                height: 40,
                display: 'flex',
                alignItems: 'center',
                gap: 10,
                padding: '0 13px',
                borderRadius: 12,
                background: COLORS.input,
                border: '1px solid rgba(255,255,255,0.085)',
                color: COLORS.muted,
                fontSize: 13.5,
              }}
            >
              <Icon name="search" size={16} color={COLORS.muted} />
              <span style={{flex: 1}}>Search vault</span>
              <span
                style={{
                  fontFamily: FONT_MONO,
                  fontSize: 10.5,
                  color: COLORS.faint,
                  border: '1px solid rgba(255,255,255,0.09)',
                  borderRadius: 5,
                  padding: '2px 6px',
                }}
              >
                Ctrl K
              </span>
            </div>
            <div style={{display: 'flex', alignItems: 'center', gap: 11}}>
              <div
                style={{
                  display: 'flex',
                  alignItems: 'center',
                  gap: 7,
                  padding: '7px 12px',
                  borderRadius: 10,
                  background: 'rgba(125,243,228,0.07)',
                  border: '1px solid rgba(125,243,228,0.16)',
                  fontSize: 12.5,
                  color: COLORS.textSoft,
                  fontWeight: 500,
                }}
              >
                <span style={{width: 6, height: 6, borderRadius: '50%', backgroundColor: COLORS.success, boxShadow: `0 0 8px ${COLORS.success}`}} />
                Unlocked
              </div>
              <div
                style={{
                  width: 38,
                  height: 38,
                  borderRadius: 11,
                  display: 'flex',
                  alignItems: 'center',
                  justifyContent: 'center',
                  background: 'rgba(255,255,255,0.04)',
                  border: '1px solid rgba(255,255,255,0.08)',
                  color: COLORS.textSoft,
                }}
              >
                <Icon name="lock" size={16} />
              </div>
              <div
                style={{
                  display: 'flex',
                  alignItems: 'center',
                  gap: 7,
                  height: 38,
                  padding: '0 15px',
                  borderRadius: 11,
                  background: 'linear-gradient(135deg, #7DF3E4 0%, #7DD3FC 56%, #B8A2FF 120%)',
                  color: '#061019',
                  fontWeight: 650,
                  fontSize: 13.5,
                  boxShadow: '0 8px 24px rgba(125,243,228,0.18)',
                }}
              >
                <Icon name="plus" size={15} color="#061019" strokeWidth={2.2} />
                New item
              </div>
            </div>
          </Piece>

          <div style={{display: 'flex', flex: 1, minHeight: 0}}>
            {/* Item list */}
            <div
              style={{
                width: 420,
                flexShrink: 0,
                borderRight: '1px solid rgba(255,255,255,0.06)',
                padding: '22px 16px 16px',
                display: 'flex',
                flexDirection: 'column',
                background: 'rgba(6,13,23,0.36)',
              }}
            >
              <Piece
                s={listHead}
                style={{
                  display: 'flex',
                  alignItems: 'baseline',
                  justifyContent: 'space-between',
                  padding: '0 6px 14px',
                }}
              >
                <div style={{display: 'flex', alignItems: 'baseline', gap: 12}}>
                  <span style={{fontSize: 25, fontWeight: 650, letterSpacing: -0.6}}>All items</span>
                  <span style={{fontSize: 12.5, color: COLORS.faint}}>8 items</span>
                </div>
                <div style={{display: 'flex', alignItems: 'center', gap: 8}}>
                  <div
                    style={{
                      display: 'flex',
                      alignItems: 'center',
                      gap: 6,
                      fontSize: 11.5,
                      color: COLORS.muted,
                      padding: '4px 9px',
                      borderRadius: 8,
                      border: '1px solid rgba(255,255,255,0.075)',
                    }}
                  >
                    <Icon name="star" size={12} color={COLORS.muted} />
                    Favorites
                  </div>
                </div>
              </Piece>

              <div style={{display: 'flex', flexDirection: 'column', gap: 7, overflow: 'hidden'}}>
                {ITEMS.map((item, i) => {
                  const rowS = s(14 + i * 2.4);
                  const sel = item.selected;
                  return (
                    <Piece key={item.title} s={rowS}>
                      <div
                        style={{
                          display: 'flex',
                          alignItems: 'center',
                          gap: 13,
                          padding: '11px 12px',
                          borderRadius: 14,
                          background: sel
                            ? 'linear-gradient(95deg, rgba(125,243,228,0.135) 0%, rgba(154,168,255,0.10) 100%)'
                            : 'rgba(255,255,255,0.018)',
                          border: sel
                            ? `1px solid rgba(125,243,228,${0.27 + 0.2 * pulse})`
                            : '1px solid rgba(255,255,255,0.035)',
                          boxShadow: sel ? `0 0 ${26 + 22 * pulse}px rgba(125,243,228,${0.12 + 0.12 * pulse})` : 'none',
                        }}
                      >
                        <div
                          style={{
                            width: 40,
                            height: 40,
                            borderRadius: 11,
                            flexShrink: 0,
                            display: 'flex',
                            alignItems: 'center',
                            justifyContent: 'center',
                            background: `${item.color}1C`,
                            border: `1px solid ${item.color}33`,
                            color: item.color,
                          }}
                        >
                          <Icon name={item.icon} size={19} color={item.color} strokeWidth={1.75} />
                        </div>
                        <div style={{flex: 1, minWidth: 0}}>
                          <div style={{fontSize: 15, fontWeight: sel ? 650 : 550, color: sel ? COLORS.text : COLORS.textSoft, letterSpacing: -0.15}}>
                            {item.title}
                          </div>
                          <div style={{fontSize: 12, color: sel ? 'rgba(180,196,216,0.86)' : COLORS.muted, marginTop: 3, display: 'flex', alignItems: 'center', gap: 7}}>
                            <span>{item.kind}</span>
                            <span style={{width: 2.5, height: 2.5, borderRadius: '50%', backgroundColor: COLORS.faint}} />
                            <span style={{overflow: 'hidden', textOverflow: 'ellipsis', whiteSpace: 'nowrap'}}>{item.sub}</span>
                          </div>
                        </div>
                        {sel ? (
                          <div
                            style={{
                              width: 7,
                              height: 7,
                              borderRadius: '50%',
                              backgroundColor: COLORS.mint,
                              boxShadow: `0 0 10px ${COLORS.mint}`,
                            }}
                          />
                        ) : (
                          <Icon name="chevron" size={14} color={COLORS.faint} />
                        )}
                      </div>
                    </Piece>
                  );
                })}
              </div>
            </div>

            {/* Detail pane */}
            <Piece s={detail} style={{flex: 1, padding: '28px 34px', minWidth: 0, display: 'flex', flexDirection: 'column', gap: 22}}>
              <div style={{display: 'flex', alignItems: 'center', gap: 16}}>
                <div
                  style={{
                    width: 54,
                    height: 54,
                    borderRadius: 16,
                    display: 'flex',
                    alignItems: 'center',
                    justifyContent: 'center',
                    background: 'linear-gradient(145deg, rgba(154,168,255,0.22), rgba(125,243,228,0.11))',
                    border: '1px solid rgba(154,168,255,0.30)',
                    color: COLORS.iris,
                    boxShadow: '0 12px 30px rgba(154,168,255,0.14)',
                  }}
                >
                  <Icon name="key" size={26} color={COLORS.iris} strokeWidth={1.8} />
                </div>
                <div style={{flex: 1}}>
                  <div style={{fontSize: 30, fontWeight: 700, letterSpacing: -0.8, lineHeight: 1.05}}>OpenAI API</div>
                  <div style={{fontSize: 13.5, color: COLORS.muted, marginTop: 5}}>API key</div>
                </div>
                <div style={{display: 'flex', gap: 8}}>
                  <div
                    style={{
                      width: 38,
                      height: 38,
                      borderRadius: 11,
                      display: 'flex',
                      alignItems: 'center',
                      justifyContent: 'center',
                      background: 'rgba(255,255,255,0.04)',
                      border: '1px solid rgba(255,255,255,0.08)',
                      color: COLORS.mint,
                    }}
                  >
                    <Icon name="star" size={17} color={COLORS.mint} />
                  </div>
                  <div
                    style={{
                      width: 38,
                      height: 38,
                      borderRadius: 11,
                      display: 'flex',
                      alignItems: 'center',
                      justifyContent: 'center',
                      background: 'rgba(255,255,255,0.04)',
                      border: '1px solid rgba(255,255,255,0.08)',
                      color: COLORS.muted,
                    }}
                  >
                    <Icon name="more" size={18} color={COLORS.textSoft} />
                  </div>
                </div>
              </div>

              <div style={{height: 1, background: 'linear-gradient(90deg, rgba(255,255,255,0.11), rgba(255,255,255,0.03))'}} />

              <div style={{display: 'flex', flexDirection: 'column', gap: 8}}>
                <div style={{fontSize: 11, fontWeight: 600, letterSpacing: 1.45, color: COLORS.faint}}>API KEY</div>
                <div
                  style={{
                    height: 58,
                    borderRadius: 14,
                    display: 'flex',
                    alignItems: 'center',
                    padding: '0 16px',
                    background: 'linear-gradient(180deg, rgba(11,20,34,0.96), rgba(8,15,27,0.96))',
                    border: '1px solid rgba(125,243,228,0.17)',
                    boxShadow: 'inset 0 1px 0 rgba(255,255,255,0.035)',
                  }}
                >
                  <span style={{flex: 1, fontFamily: FONT_MONO, fontSize: 20, letterSpacing: 1.2, color: COLORS.textSoft}}>
                    ••••••••••••••••••••
                  </span>
                  <div style={{display: 'flex', gap: 8, color: COLORS.muted}}>
                    <Icon name="eye" size={18} />
                    <Icon name="copy" size={18} />
                  </div>
                </div>
              </div>

              <div style={{display: 'flex', gap: 14}}>
                <div style={{flex: 1, padding: '15px 16px', borderRadius: 14, background: 'rgba(255,255,255,0.025)', border: '1px solid rgba(255,255,255,0.065)'}}>
                  <div style={{fontSize: 11, fontWeight: 600, letterSpacing: 1.3, color: COLORS.faint, marginBottom: 7}}>PROVIDER</div>
                  <div style={{fontSize: 14.5, fontWeight: 550, color: COLORS.textSoft}}>OpenAI</div>
                </div>
                <div style={{flex: 1.4, padding: '15px 16px', borderRadius: 14, background: 'rgba(255,255,255,0.025)', border: '1px solid rgba(255,255,255,0.065)'}}>
                  <div style={{fontSize: 11, fontWeight: 600, letterSpacing: 1.3, color: COLORS.faint, marginBottom: 8}}>SCOPES</div>
                  <div style={{display: 'flex', gap: 8}}>
                    {['production', 'billing'].map((scope) => (
                      <span
                        key={scope}
                        style={{
                          fontSize: 12,
                          padding: '4px 10px',
                          borderRadius: 999,
                          background: 'rgba(154,168,255,0.10)',
                          border: '1px solid rgba(154,168,255,0.22)',
                          color: COLORS.textSoft,
                          fontWeight: 500,
                        }}
                      >
                        {scope}
                      </span>
                    ))}
                  </div>
                </div>
              </div>

              <Piece s={s(38)} style={{marginTop: 'auto'}}>
                <div
                  style={{
                    display: 'flex',
                    alignItems: 'center',
                    gap: 14,
                    padding: '16px 17px',
                    borderRadius: 16,
                    background: 'linear-gradient(100deg, rgba(125,243,228,0.08), rgba(154,168,255,0.075))',
                    border: '1px solid rgba(125,243,228,0.18)',
                    boxShadow: '0 16px 36px rgba(3,8,16,0.3)',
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
                      background: 'rgba(125,243,228,0.13)',
                      border: '1px solid rgba(125,243,228,0.24)',
                    }}
                  >
                    <Icon name="shield" size={21} color={COLORS.mint} strokeWidth={1.85} />
                  </div>
                  <div style={{flex: 1}}>
                    <div style={{fontSize: 14.5, fontWeight: 650, color: COLORS.text, letterSpacing: -0.15}}>Agent access</div>
                    <div style={{fontSize: 12.5, color: COLORS.muted, marginTop: 3}}>Approval required before every use</div>
                  </div>
                  <div
                    style={{
                      display: 'flex',
                      alignItems: 'center',
                      gap: 7,
                      padding: '6px 11px',
                      borderRadius: 999,
                      background: 'rgba(125,243,228,0.10)',
                      border: '1px solid rgba(125,243,228,0.22)',
                      fontSize: 11.5,
                      fontWeight: 600,
                      color: COLORS.mint,
                    }}
                  >
                    <span style={{width: 5, height: 5, borderRadius: '50%', backgroundColor: COLORS.mint}} />
                    Protected
                  </div>
                </div>
              </Piece>

              <Piece
                s={footer}
                style={{
                  display: 'flex',
                  alignItems: 'center',
                  justifyContent: 'space-between',
                  fontSize: 11.5,
                  color: COLORS.faint,
                  paddingTop: 2,
                }}
              >
                <span>Local vault · encrypted</span>
                <span style={{fontFamily: FONT_MONO}}>v2</span>
              </Piece>
            </Piece>
          </div>
        </div>
      </div>
    </div>
  );
};
