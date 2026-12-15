import React from 'react';
import {AbsoluteFill, Audio, Sequence, staticFile} from 'remotion';
import {HookScene} from './scenes/HookScene';
import {ProblemScene} from './scenes/ProblemScene';
import {VaultScene} from './scenes/VaultScene';
import {MagicScene} from './scenes/MagicScene';
import {ProofScene} from './scenes/ProofScene';
import {ClosingScene} from './scenes/ClosingScene';
import {COLORS} from './theme';

export const LaunchFilm: React.FC = () => {
  return (
    <AbsoluteFill style={{backgroundColor: COLORS.bg}}>
      <Audio src={staticFile('audio/soundtrack.mp3')} />

      {/* 0.0–4.0s — Hook */}
      <Sequence from={0} durationInFrames={120} premountFor={30}>
        <HookScene />
      </Sequence>

      {/* 4.0–9.0s — Problem */}
      <Sequence from={120} durationInFrames={150} premountFor={30}>
        <ProblemScene />
      </Sequence>

      {/* 9.0–16.0s — Vault */}
      <Sequence from={270} durationInFrames={210} premountFor={30}>
        <VaultScene />
      </Sequence>

      {/* 16.0–26.0s — Magic / approval + drop at 20.0s */}
      <Sequence from={480} durationInFrames={300} premountFor={30}>
        <MagicScene />
      </Sequence>

      {/* 26.0–32.0s — Proof statements */}
      <Sequence from={780} durationInFrames={180} premountFor={30}>
        <ProofScene />
      </Sequence>

      {/* 32.0–40.0s — Closing + 2s clean hold */}
      <Sequence from={960} durationInFrames={240} premountFor={30}>
        <ClosingScene />
      </Sequence>
    </AbsoluteFill>
  );
};
