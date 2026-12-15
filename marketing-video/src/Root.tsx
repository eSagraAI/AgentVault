import React from 'react';
import {Composition} from 'remotion';
import './fonts';
import {LaunchFilm} from './LaunchFilm';
import {FPS, HEIGHT, TOTAL_FRAMES, WIDTH} from './theme';

export const RemotionRoot: React.FC = () => {
  return (
    <Composition
      id="AgentVaultLaunch"
      component={LaunchFilm}
      durationInFrames={TOTAL_FRAMES}
      fps={FPS}
      width={WIDTH}
      height={HEIGHT}
    />
  );
};
