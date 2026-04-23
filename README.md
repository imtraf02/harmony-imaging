# Harmony RAW

A GPU-first, native RAW photo editor for Linux (NixOS). No WebView, no Tauri, no JavaScript — pure Rust + wgpu.

## Architecture

```
harmony/
├── Cargo.toml          Workspace root
├── flake.nix           NixOS development shell + build
└── crates/
    ├── app/            Binary entry point — winit event loop, ties everything together
    ├── renderer/       wgpu pipeline, fullscreen quad, uniform buffer
    ├── ui/             egui develop panel (sliders, pan/zoom UI)
    ├── raw_engine/     RAW decode pipeline (LibRaw placeholder, currently uses `image`)
    ├── shaders/        WGSL fragment & vertex shaders (hot-reloaded in debug)
    └── core/           Shared types: AppState, ImageAdjustments, ViewTransform
```

## Quick start (NixOS / nix flakes)

```bash
nix develop          # enter dev shell
cargo run -p app     # run the editor
```

## Controls

| Input        | Action           |
| ------------ | ---------------- |
| Scroll wheel | Zoom in / out    |
| Left drag    | Pan image        |
| `0`          | Reset zoom / pan |
| `+` / `-`    | Zoom in / out    |

## Image adjustments

- **Exposure** (−4 to +4 EV) — multiplicative 2^EV
- **Highlights** — soft rolloff above 0.75
- **Shadows** — lift dark areas
- **Whites / Blacks** — range remap
- **Contrast** — S-curve in log2 space
- **Saturation** — luminance-preserving
- **Temperature** — blue/orange white-balance shift

## Shader hot-reload

In debug builds, press **🔄 Reload Shaders** in the UI panel or save `crates/shaders/image.wgsl` — the pipeline will recompile within one frame. Errors are logged without crashing.

## Roadmap

- [ ] LibRaw bindings in `raw_engine`
- [ ] 16-bit half-float textures (f16)
- [ ] Histogram compute shader
- [ ] Lens correction (GPU)
- [ ] File browser / filmstrip
- [ ] Export pipeline
