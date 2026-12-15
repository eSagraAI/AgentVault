# AgentVault launch film

Remotion project for the AgentVault launch video. Everything on screen is React, SVG and CSS — no screen recordings.

- **Output:** `../assets/video/agentvault-launch.mp4`
- **Poster:** `../assets/video/agentvault-launch-poster.jpg`
- **Format:** 1920×1080, 30 fps, 40 s, H.264 + AAC stereo (CRF 23, x264 slow, 7.86 MB)
- **Language:** English only, no voice-over
- **README playback:** GitHub's blob page does not preview MP4 videos at this size, so the root readmes link the poster and CTA to `https://cdn.jsdelivr.net/gh/eSagraAI/AgentVault@main/assets/video/agentvault-launch.mp4`, which serves the same committed asset with `video/mp4` and Range support for direct browser playback. The MP4 remains committed at `assets/video/agentvault-launch.mp4`.

## Storyboard and beat grid

Music is 120 BPM (one beat = 15 frames at 30 fps). All scene cuts and primary text entries land on the beat grid.

| Time | Scene | Beat |
| --- | --- | --- |
| 0.0–4.0 s | Hook: self-typing terminal → “Your agent needs your secrets.” | 0–8 |
| 4.0–9.0 s | Problem montage: leaks in chat, logs and prompts → “It should never see them.” | 8–18 |
| 9.0–16.0 s | Vault: shield line-draw → “Meet AgentVault.” → interface assembles piece by piece | 18–32 |
| 16.0–26.0 s | Magic: agent request → approval modal → Approve click at 20.0 s (drop) → secret inserted as `••••••••` → “Agents ask. You approve. Secrets stay blind.” | 32–52 |
| 26.0–32.0 s | Proof: three hits at 26.0, 27.0, 28.0 s — “Local-first.”, “Zero-knowledge.”, “Open source.” | 52–64 |
| 32.0–40.0 s | Closing: logo with aurora wave, “AgentVault”, “Your vault. For you and your agents.”, `github.com/eSagraAI/AgentVault`, clean hold 38.0–40.0 s | 64–80 |

## Soundtrack

The soundtrack is an **original instrumental** synthesized for this project in `scripts/generate_soundtrack.py` (no third-party samples, no royalties, distributed under the repository's MIT license):

- Tension in the first half, full drop on the approval click at 20.0 s.
- Clean UI click layered on the drop, soft transition whooshes, three proof hits at 26/27/28 s, deep logo boom at 32.0 s, resolved final chord at 38.0 s.
- Output: `public/audio/soundtrack.mp3` (256 kbps stereo, 48 kHz, 40.0 s).

Regenerate audio (requires Python 3 + NumPy):

```sh
npm run audio
```

## Render

Requires Node.js 20+ and the project dependencies:

```sh
npm install
npm run render   # -> ../assets/video/agentvault-launch.mp4
npm run poster   # -> ../assets/video/agentvault-launch-poster.jpg
```

`npm run studio` opens Remotion Studio. Fonts are the project's local Geist / Geist Mono files in `public/fonts/`. Brand shapes follow `assets/branding/agentvault-mark.svg`.

## Structure

```text
marketing-video/
├── package.json
├── remotion.config.ts
├── scripts/generate_soundtrack.py
├── public/
│   ├── audio/soundtrack.mp3
│   ├── fonts/*.ttf
│   └── noise.png
└── src/
    ├── Root.tsx, index.ts, LaunchFilm.tsx, theme.ts, anim.ts, fonts.ts
    ├── components/  (AgentVaultMark, AppWindow, ApprovalModal, TerminalPanel, AuroraBackground, Text, Icon)
    └── scenes/      (HookScene, ProblemScene, VaultScene, MagicScene, ProofScene, ClosingScene)
```

`out/` and `node_modules/` are ignored; the rendered MP4 and poster live in `assets/video/` and are embedded in the root READMEs.
