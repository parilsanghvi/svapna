# svapna — Brand & Icon Assets

Final flat-vector brand pack for **svapna** (Windows-first Rust + Tauri desktop coding harness).

## Palette

| Role | Hex | Usage |
| --- | --- | --- |
| Night Navy | `#141B33` | Tile background, icon cutouts, light-mode wordmark, dark banners |
| Amber | `#D39A4A` | Full-moon disc (`F2` app icon, circular avatar, `(>)` wordmark badge) |
| Cream | `#F5EFE4` | Dark-mode wordmark (`svapna`) |
| Muted Slate | `#9AA7C4` | Banner tagline (`a coding harness that dreams at night`) |

## Asset Inventory

| File | Format / Size | Purpose |
| --- | --- | --- |
| `svapna-icon.svg` | Vector (`64×64` viewBox, `1024×1024`) | Master rounded-square app icon (`rx="14.5"`, flat amber disc, matched flat-cut `>s`) |
| `svapna-icon-1024.png` | PNG (`1024×1024`, transparent) | Source PNG for `pnpm tauri icon` / Store / macOS `.icns` generation |
| `icon.ico` | Multi-res ICO (`16, 24, 32, 48, 64, 128, 256`) | Used as `app/src-tauri/icons/icon.ico` for Windows taskbar & titlebar |
| `svapna-avatar.svg` / `svapna-avatar-512.png` | Vector / PNG (`512×512`) | Circular social avatar (81% amber moon crop for X / GitHub) |
| `svapna-wordmark-dark.svg` | Vector (`240×56`, transparent bg) | `(>) svapna` lockup in `#F5EFE4` for dark surfaces (app header, dark README, landing page) |
| `svapna-wordmark-light.svg` | Vector (`240×56`, transparent bg) | `(>) svapna` lockup in `#141B33` for light surfaces |
| `svapna-x-header.svg` / `svapna-x-header-1500x500.png` | Vector / PNG (`1500×500`) | X / Twitter header with tagline aligned flush `s` to `a` |
| `svapna-linkedin-banner.svg` / `svapna-linkedin-banner-1584x396.png` | Vector / PNG (`1584×396`) | LinkedIn banner with tagline aligned flush `s` to `a` |

## Wiring into Tauri

Generate the complete `app/src-tauri/icons/` set from the `1024×1024` master PNG (run from `app/`):

```powershell
pnpm tauri icon ../brand/svapna-icon-1024.png
```

Or copy `brand/icon.ico` directly to `app/src-tauri/icons/icon.ico`. That is what the repo does today, since `tauri.conf.json` lists only that file. Each size `16`–`256` was rasterized directly from the vector SVG rather than downsampled from a single bitmap.

The installer's pictures, `app/src-tauri/icons/installer-header.bmp` and `installer-side.bmp`, are drawn from the two wordmarks by `node brand/installer-pictures.mjs`.

## Rules

- Flat colours only—no gradients, glow, drop shadows, or moon craters.
- Use `(>s)` for standalone app icons/avatars and `(>) svapna` for horizontal wordmarks (never `(>s) svapna`).
- All vector icons and wordmarks use outlined/path geometry with zero external font dependencies.
