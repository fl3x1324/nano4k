# nano4k
<img width="2160" height="1350" alt="image" src="https://github.com/user-attachments/assets/0bcab789-c437-423e-b230-7328d9abf77c" />

A local desktop app for generating **4K and 8K images** with Google's Nano Banana models
via the Gemini Interactions API (default: Nano Banana Pro, `gemini-3-pro-image`; 8K via
Nano Banana 3), using your own Gemini API key.
Built with Tauri 2 (Rust) + Svelte 5. Runs on Linux, Windows and macOS.

## Features (v0.1)
- Prompt → 1K / 2K / 4K / 8K output (8K: Nano Banana 3), PNG or JPEG, up to 14 aspect
  ratios, up to 14 reference images (drag & drop)
- Floating action ribbon on the image: Save as… (png/jpg/webp, Ctrl+S), copy full-res
  image to clipboard (Ctrl+C), copy prompt, open, show in folder
- Live model list from the API (falls back to a built-in list offline)
- Lossless save (exactly the bytes the API returned) with the prompt embedded in PNG metadata
- History with thumbnails, search, re-use settings, "edit" (use output as reference)
- Zoom/pan viewer (wheel, drag, double-click for 100%)
- API key stored in the OS keychain (or `GEMINI_API_KEY` env var)
- Per-image and per-session cost estimates

## Develop

Arch: `sudo pacman -S --needed rustup webkit2gtk-4.1 libappindicator-gtk3 base-devel && rustup default stable`

```sh
pnpm install
pnpm tauri dev          # real API: set the key in Settings, or export GEMINI_API_KEY
```

### Try it free against the mock API
```sh
pnpm mock               # terminal 1: fake Gemini on :8787 (prompts with "block"/"fail"/"slow" simulate a safety block, a 503, and a polled long render)
pnpm dev:mock           # terminal 2: app pointed at the mock
```

If the window is blank on Linux/Wayland, try `WEBKIT_DISABLE_DMABUF_RENDERER=1 pnpm tauri dev`.

## Tests
```sh
pnpm test                         # Vitest: store logic, IPC contract (mockIPC), components
pnpm check                        # svelte-check / TypeScript
cd src-tauri && cargo test        # Rust unit tests + wiremock integration tests
GEMINI_API_KEY=... cargo test -- --ignored live_   # one real 1K call (costs ~$0.13)
```

## Release
Push a tag `vX.Y.Z` → GitHub Actions builds AppImage/deb/rpm, MSI/NSIS and a universal
macOS dmg into a draft release. Builds are unsigned for now.
