import React from 'react';
import {AbsoluteFill, useCurrentFrame, useVideoConfig} from 'remotion';
import {AuroraBackground} from '../components/AuroraBackground';
import {AppWindow, APP_WINDOW_HEIGHT, APP_WINDOW_WIDTH} from '../components/AppWindow';
import {ApprovalModal, APPROVE_BUTTON, CursorIcon, MODAL_RECT} from '../components/ApprovalModal';
import {TerminalPanel} from '../components/TerminalPanel';
import {SpringText} from '../components/Text';
import {COLORS, FONT_UI} from '../theme';
import {SPRING, clamp01, eased, lerp, springAt} from '../anim';

export const MagicScene: React.FC = () => {
  const frame = useCurrentFrame();
  const {fps} = useVideoConfig();

  const drop = clamp01(springAt(frame, fps, 120, SPRING.snap));
  const terminalIn = springAt(frame, fps, 0, SPRING.modal);
  const scrimIn = springAt(frame, fps, 15, SPRING.smooth);
  const scrimOut = springAt(frame, fps, 122, SPRING.out);
  const scrim = clamp01(scrimIn) * (1 - clamp01(scrimOut));
  const modalIn = springAt(frame, fps, 15, SPRING.modal);
  const modalOut = springAt(frame, fps, 121, SPRING.out);
  const modalFade = frame >= 120 ? clamp01((frame - 120) / 6) : 0;
  const modalDismissed = frame >= 120 && modalFade >= 1;
  const modalVisible = frame >= 15 && !modalDismissed;
  const modalOpacity = clamp01(modalIn * 1.6) * (1 - modalFade);
  const modalScale = (0.86 + 0.14 * modalIn) * (1 - 0.13 * clamp01(modalOut));
  const modalY = (1 - modalIn) * 36 - 30 * clamp01(modalOut);

  const cursorIn = springAt(frame, fps, 68, SPRING.smooth);
  const cursorMove = clamp01(springAt(frame, fps, 75, {damping: 22, stiffness: 68, mass: 1.0}));
  const cursorOut = springAt(frame, fps, 122, SPRING.out);
  const cursorOpacity = clamp01(cursorIn * 1.5) * (1 - clamp01(cursorOut));
  const startX = 1770;
  const startY = 960;
  const targetX = APPROVE_BUTTON.x - 18;
  const targetY = APPROVE_BUTTON.y - 7;
  const cursorX = lerp(startX, targetX, cursorMove);
  const cursorY = lerp(startY, targetY, cursorMove) - Math.sin(cursorMove * Math.PI) * 26;
  const clicked = frame >= 120;
  const pressed = frame >= 120 ? clamp01(1 - (frame - 120) / 9) : 0;
  const hover = springAt(frame, fps, 112, SPRING.smooth);
  const ripple = clamp01((frame - 120) / 20);
  const flash = frame >= 120 ? clamp01(1 - (frame - 120) / 14) : 0;
  const terminalActive = clamp01(springAt(frame, fps, 120, SPRING.snap));
  const taglineStart = 180;
  const tagDim = clamp01(springAt(frame, fps, 176, SPRING.smooth));
  const cameraZoom = 1 + eased(frame, 0, 300, 0, 0.034);
  const terminalFocus = springAt(frame, fps, 122, SPRING.modal);
  const terminalLeft = 1250 - 40 * clamp01(terminalFocus);
  const terminalTop = 250 - 12 * clamp01(terminalFocus);

  const taglineLines = ['Agents ask.', 'You approve.', 'Secrets stay blind.'];

  return (
    <AbsoluteFill style={{backgroundColor: COLORS.bg, overflow: 'hidden'}}>
      <AbsoluteFill style={{transform: `scale(${cameraZoom})`}}>
        <AuroraBackground
          frame={frame}
          fps={fps}
          accent={drop > 0.35 ? 'cool' : 'violet'}
          intensity={0.66 + 0.38 * drop}
          showGrid={false}
          particles
        />

        {/* App window as blurred background stage */}
        <AbsoluteFill style={{alignItems: 'center', justifyContent: 'center'}}>
          <div
            style={{
              width: APP_WINDOW_WIDTH,
              height: APP_WINDOW_HEIGHT,
              transform: 'scale(0.84)',
              transformOrigin: '50% 50%',
              opacity: 0.64 - 0.28 * tagDim,
              filter: `brightness(${0.62 - 0.16 * tagDim}) saturate(0.88) blur(1.3px)`,
            }}
          >
            <AppWindow />
          </div>
        </AbsoluteFill>

        {/* Terminal panel */}
        <div
          style={{
            position: 'absolute',
            left: terminalLeft,
            top: terminalTop,
            opacity: clamp01(terminalIn * 1.45),
            transform: `translateX(${(1 - terminalIn) * 90}px) scale(${0.93 + 0.07 * terminalIn + 0.025 * clamp01(terminalFocus)})`,
            transformOrigin: '100% 50%',
            zIndex: 10,
          }}
        >
          <TerminalPanel frame={frame} fps={fps} active={terminalActive} />
        </div>

        {/* Modal scrim sits above terminal so the dialog owns focus */}
        <AbsoluteFill
          style={{
            backgroundColor: `rgba(2,5,10,${0.68 * scrim})`,
            backdropFilter: `blur(${scrim * 1.8}px)`,
            pointerEvents: 'none',
            zIndex: 15,
          }}
        />

        {/* Tagline after approval */}
        {frame >= taglineStart ? (
          <div
            style={{
              position: 'absolute',
              left: 132,
              top: 344,
              width: 1060,
              display: 'flex',
              flexDirection: 'column',
              gap: 2,
              fontFamily: FONT_UI,
              fontWeight: 700,
              fontSize: 94,
              lineHeight: 1.05,
              letterSpacing: -4.2,
              zIndex: 30,
            }}
          >
            {taglineLines.map((line, i) => {
              const isLast = i === taglineLines.length - 1;
              const lineSpring = springAt(frame, fps, taglineStart + i * 7.5, SPRING.modal);
              if (isLast) {
                return (
                  <div
                    key={line}
                    style={{
                      whiteSpace: 'nowrap',
                      backgroundImage: 'linear-gradient(92deg, #7DF3E4 0%, #7DD3FC 48%, #B8A2FF 100%)',
                      WebkitBackgroundClip: 'text',
                      backgroundClip: 'text',
                      color: 'transparent',
                      opacity: clamp01(lineSpring * 1.7),
                      transform: `translateY(${(1 - lineSpring) * 30}px) scale(${1.04 - 0.04 * lineSpring})`,
                      transformOrigin: '0% 70%',
                      filter: 'drop-shadow(0 0 26px rgba(125,243,228,0.16))',
                    }}
                  >
                    {line}
                  </div>
                );
              }
              return (
                <div key={line} style={{whiteSpace: 'nowrap', color: COLORS.text, textShadow: '0 18px 50px rgba(0,0,0,0.42)'}}>
                  <SpringText text={line} frame={frame} fps={fps} start={taglineStart + i * 7.5} config={SPRING.modal} from="up" staggerWords={2.2} />
                </div>
              );
            })}
            <div
              style={{
                marginTop: 26,
                width: 650 * clamp01(springAt(frame, fps, 202, SPRING.smooth)),
                height: 2,
                background: 'linear-gradient(90deg, rgba(125,243,228,0.85), rgba(154,168,255,0.75), transparent)',
                boxShadow: '0 0 24px rgba(125,243,228,0.32)',
              }}
            />
          </div>
        ) : null}

        {/* Cursor click ripple */}
        {frame >= 120 && frame < 145 ? (
          <div
            style={{
              position: 'absolute',
              left: APPROVE_BUTTON.x - 20 - 100 * ripple,
              top: APPROVE_BUTTON.y - 20 - 100 * ripple,
              width: 40 + 200 * ripple,
              height: 40 + 200 * ripple,
              borderRadius: '50%',
              border: `2px solid rgba(125,243,228,${0.78 * (1 - ripple)})`,
              boxShadow: `0 0 30px rgba(125,243,228,${0.35 * (1 - ripple)})`,
              pointerEvents: 'none',
              zIndex: 48,
            }}
          />
        ) : null}

        {/* Drop flash */}
        {flash > 0 ? (
          <AbsoluteFill
            style={{
              background:
                'radial-gradient(circle at 63% 72%, rgba(125,243,228,0.34) 0%, rgba(154,168,255,0.16) 24%, transparent 56%)',
              opacity: flash,
              pointerEvents: 'none',
              zIndex: 44,
            }}
          />
        ) : null}

        {/* Approval modal */}
        {modalVisible ? (
          <div
            style={{
              position: 'absolute',
              inset: 0,
              opacity: modalOpacity,
              transform: `translateY(${modalY}px) scale(${modalScale})`,
              transformOrigin: `${MODAL_RECT.left + MODAL_RECT.width / 2}px ${MODAL_RECT.top + MODAL_RECT.height / 2}px`,
              zIndex: 40,
            }}
          >
            <ApprovalModal hover={clamp01(hover)} pressed={pressed} clicked={clicked} />
          </div>
        ) : null}

        {/* Cursor */}
        <div
          style={{
            position: 'absolute',
            left: cursorX,
            top: cursorY,
            opacity: cursorOpacity,
            zIndex: 50,
            pointerEvents: 'none',
          }}
        >
          <CursorIcon clicked={clicked} pressed={pressed} />
        </div>

        {/* subtle top light beam */}
        <div
          style={{
            position: 'absolute',
            left: '50%',
            top: 0,
            width: 1,
            height: 96,
            background: 'linear-gradient(180deg, rgba(125,243,228,0.5), transparent)',
            opacity: 0.35 + 0.35 * drop,
            transform: 'translateX(-50%)',
            zIndex: 2,
          }}
        />
      </AbsoluteFill>
    </AbsoluteFill>
  );
};
