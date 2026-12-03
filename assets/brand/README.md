# AEP brand assets

| File | Size | Use |
| --- | --- | --- |
| `cover-dark.png`, `cover-light.png` | 1280 × 400 | README banner, chosen by the reader's colour scheme |
| `social-preview.png` | 1280 × 640 | GitHub social preview (uploaded in the repository settings) |
| `logo-avatar.png` | 512 × 512 | Square logo and avatar |

The images are rendered from the HTML and CSS in [`src/`](src/) with headless Chromium: run `bash assets/brand/src/render.sh` after editing a source. The typeface is IBM Plex Mono, under the SIL Open Font License 1.1 ([`src/fonts/LICENSE.txt`](src/fonts/LICENSE.txt)); the font files in `src/fonts/` are unmodified copies from the IBM Plex repository (`packages/plex-mono`).
