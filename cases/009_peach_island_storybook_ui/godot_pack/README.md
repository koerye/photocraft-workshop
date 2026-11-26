# Peach Island Storybook UI — Godot 4 `@2x` HiDPI Drop-In Pack

- `nine_slice_skins/`: 28 clean text-free **`@2x` (200% Retina)** RGBA PNG skins rendered natively via `resvg` (`StyleBoxTexture` ready for 1080p / 2K / 4K monitors with zero blur!).
- `sprites/`: 25 W3C-decontaminated RGBA sprites + **2K `2560×1440`** coastal lagoon daylight & scrimmed backdrops (`0` white halo on dark).
- `godot_stylebox_manifest.json`: exact `@2x` `patch_margin_{left,top,right,bottom}` values (`dpi_scale: 2.0`) for every Godot `StyleBoxTexture` / `NinePatchRect`.
- `metadata/`: exact `ui_bounds.json` (logical `1280×720` coordinates), `nine_slice.json`, and `lint.json`.

## Godot 4 防模糊必配 3 项设置
1. `Project Settings -> Display -> Window -> Stretch -> Mode`: 必须选 **`canvas_items`**（严禁选 `viewport`，否则 720p 拉伸到 2K 必糊！）
2. `Stretch -> Aspect`: 选 **`expand`**（或 `keep`）
3. 对 `nine_slice_skins/*.png` 与 `sprites/*.png` 在 Import 面板开启 **`Mipmaps: Generate = On`**，CanvasItem 使用 **`Linear Mipmap`** 过滤，缩小和放大都清晰锐利。
