# PROJECT_STATE — PhotoCraft Agent-Native 三独立工作区 + 全栈实时 MCP + 零重编译案例库

## 目标与范围
- **总体目标**：打造本地优先、Agent-Native 的游戏美术与创意生产工作台，在同一 `photocraft.exe` 内集成三大全窗口工作区（`图像与无缝` | `材质节点` | `游戏UI`），通过 39 个实时 MCP 工具 + 动态 `cases/` 案例库实现**零重编译**创作：
  1. **全栈实时 MCP 控制协议**：27 个 PS 图像工具 + 12 个 Studio / Material / UI / Case 工具（`photocraft-cli mcp` ⇄ `127.0.0.1:27878`），全部文件读写已接入 `AuthorizedWorkspace` 沙箱。
  2. **游戏 UI 引擎 (`craft-ui-composer` v5)**：唯一 `resvg 0.48` CraftSVG 渲染真源（192 MiB LRU、AST 安全校验）、四原语内核（`SandwichDockSkin`/`SurfaceEdgeSpec`/`WidgetInteractionState`/`ConstrainedDieCut` 2D FH-EDT）、`color_intel` v2（OKLab/OKLCH/APCA/字形像素质检）、2× Retina 烘焙与双轨 `1×/2×` `nine_slice.json`/`ui_bounds.json`、真 7 层 PSD 与 Godot/Unity/UE 切图导出。
  3. **程序化 PBR 材质与无缝引擎 (`craft-matgraph` v3 / `craft-pbr-preview` / `craft-seamless`)**：43 `NodeOp`（42 目录算子 + `LiveImage`，含无损 `TileLayoutBuf`、4 大砖沙原语与 **6 大 Pure-A 雕刻岩层原语** `PlanarVoronoiStrata` / `Curve` / `SmoothMinMax` / `NormalToSlope` / `RidgeChiselBevel` / `StressFractureTrace`）、512 MiB LRU `EvalCache` + 接缝缓存复用、`NormalFormat` 追踪（OpenGL/DirectX 伴生法线）与 16-bit `height.png`、无双重 Fresnel 误差的 3D GGX 预览、`rayon` 并行四方无缝分析与修复。
  4. **零重编译案例库 (`cases/`)**：运行时热扫 + 缩略图画廊与安全删库（`case_manager.rs`）+ `tools/validate_cases.py` 自动化完整性门禁；`design_engine/` 进入 v3 维护归档模式。

## 当前可运行状态
- **最新构建与便携打包产物**（Windows x64 | i9-14900KF | 64 GB RAM | RTX 4090 D | Rust `1.100.0`）：
  - **根目录便携版（已同步替换 2026-11-12 旧版）**：`photocraft.exe`（`273.60 MiB`）、`photocraft-cli.exe`（`85.34 MiB`）、`craft-studio.exe`（`13.07 MiB`），与 `target\release\` SHA-256 逐字节一致。
  - **Windows 便携压缩包**：`dist\release\photocraft-0.23.1-workshop-windows-x64-portable.zip`（`143.45 MiB`，含三枚 Release `.exe`、`portable.txt`、`start_photocraft_mcp.ps1`、`craft-i18n/locales/` 与许可证）及 `dist\release\SHA256SUMS.txt`（已同步发布至私有仓库 `koerye/photocraft-workshop` GitHub Release `v0.23.1-workshop-20261130`）。
  - `craft-studio\target\release\craft-studio.exe`：`13.07 MiB`（`2026-11-30 10:24`，已含 `UnifiedSingleContourBevel` UI 原语升级 + **6 大 Pure-A 雕刻岩层算子**与 `C^0` 连续崖唇修复）。
  - `photocraft\target\release\photocraft-cli.exe`：`85.34 MiB`（`2026-11-27 14:25`，`1,020` 条命令，已含全部安全/MCP 修复）。
  - `photocraft\target\release\photocraft.exe`：`273.60 MiB`（`2026-11-30 10:57`，E-core Release 编成，已同步 42 目录 / 43 节点材质工作区元数据、检查器与 `UnifiedSingleContourBevel` UI 内核，已实机热载 Case `016` v2 并通过 MCP + 截图验收）。
- **构建稳定提示**：i9-14900KF 执行 ThinLTO Release 链接偶发 `rustc_driver.dll` `0xc0000005`；PowerShell 绑定 16 颗 E-core 请使用 `[IntPtr]::new([int64]4294901760)`（勿直接用负号截断的 `0xFFFF0000`）。

## 启动 / 构建 / 测试命令
```powershell
# A. 一键启动桌面端并接入实时 MCP (127.0.0.1:27878)
.\start_photocraft_mcp.ps1

# B. craft-studio 独立引擎全量测试、Clippy 与 Release 构建
$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:PATH"; $env:CARGO_INCREMENTAL = "0"
Set-Location "e:\YYeGame\Github\PhotoCraft\craft-studio"
cargo test --workspace -j 4; cargo clippy --workspace --all-targets -j 4 -- -D warnings
cargo build --release -p craft-studio-cli -j 4

# C. PhotoCraft 门禁、Clippy 与工作室/安全回归测试
$env:CRAFT_I18N_DIR = "e:\YYeGame\Github\PhotoCraft\craft-i18n"
Set-Location "e:\YYeGame\Github\PhotoCraft\photocraft"
cargo xtask layers; cargo xtask panel-commands; cargo xtask i18n-report
cargo test -j 4 -p photocraft-ui-egui --lib -- studio_project case_manager ui_studio material_studio studio_bridge control::studio seam_overlay menus::workshop
cargo test -j 4 -p photocraft-automation --lib; cargo test -j 4 -p photocraft-engine-core --lib seamless_cmds
cargo test -j 4 -p photocraft --bin photocraft -- discover_workspace_root auto_mcp_workspace
cargo clippy -j 4 -p photocraft-ui-egui -p photocraft-automation -p photocraft-engine-core -p photocraft -p photocraft-cli --lib --bins

# D. 案例库完整性门禁与 design_engine 回归
Set-Location "e:\YYeGame\Github\PhotoCraft"
python tools/validate_cases.py; python -m unittest discover -s design_engine -v
```

## 核心文件与入口（10 项）
1. `photocraft/crates/ui-egui/src/control/studio.rs` & `crates/automation/src/{workspace.rs,server.rs,server/conventions.rs}`：39 个 MCP 工具与 `AuthorizedWorkspace` 全路径读写沙箱。
2. `photocraft/apps/photocraft/src/main.rs` & `services.rs`：受控自动 MCP 桥接（强制 `.photocraft_mcp.token` + 最小权限 `cases/outputs/benchmarks` 授权）。
3. `photocraft/crates/ui-egui/src/material_studio/{worker.rs,mod.rs,node_meta.rs,preview.rs}`：非阻塞后台求值/3D GGX Worker、50 步 Undo/Redo、43 节点全覆盖端口元数据与检查器。
4. `photocraft/crates/ui-egui/src/ui_studio/{worker.rs,mod.rs,inspector.rs,ops.rs}`：异步 2× Retina 烘焙与 50 步 Undo/Redo。
5. `photocraft/crates/ui-egui/src/{studio_project.rs,case_manager.rs,studio_bridge.rs}`：安全删库（防符号链接误删+原子写）、LRU 缩略图 Worker、16-bit 内存直传桥接。
6. `photocraft/crates/ui-egui/src/menus/workshop.rs`：全进程内调用 7 套 UI / 5 套材质预设（已清除硬编码子进程）。
7. `craft-studio/crates/craft-ui-composer/src/{baker.rs,craft_primitives.rs,svg_skin.rs,color_intel.rs,layout.rs,linter.rs}`：v5 UI 引擎核心。
8. `craft-studio/crates/{craft-matgraph,craft-pbr-preview,craft-seamless}/src/`：LRU `EvalCache`、16-bit 高度与 GL/DX 法线、GGX 预览、`rayon` 无缝引擎。
9. `cases/{index.json,README.md}` & `tools/validate_cases.py`：17 个永久案例（`001`..`016`，含历史双 `007`；`next_case_number: 17`）与自动校验脚本。
10. `craft-i18n/locales/zh-hans/photocraft.tsv`：简体中文 `1831/1831 (100.00%)`。

## 已验证功能与证据（最后验证：2026-11-30 10:59 +08:00）
- **Pure-A 雕刻崖壁岩石算法落地 Rust 引擎 + Case `016` v2 重制（多 AI 协商定案 Phase 1–3 全闭环）**：
  - **Rust `craft-matgraph` v3 引擎扩展**：新增 6 个通用 Pure-A 算子（`PlanarVoronoiStrata` 三阶段周期各向异性 Laguerre 仿射平面与 `C^0` 连续单侧陡壁、`Curve` Fritsch-Carlson 单调样条、`SmoothMinMax` 零漂移 $C^1$ 合层与精确二值 `dominant_mask`、`NormalToSlope` GL/DX 定向坡面、`RidgeChiselBevel` 严格 3 输入楔面平切、`StressFractureTrace` 严格 5 输入崖唇分叉积沙裂纹）+ `BlendMode::SmoothMin/SmoothMax`；同步接入 `photocraft-ui-egui` `material_studio/{node_meta.rs, inspector.rs}`（42 目录 / 43 总节点）。
  - **测试与门禁**：`craft-studio` 全仓单测 **100/100 PASS**（`craft-matgraph` 28/28 含周期无缝、仿射平面内部拉普拉斯 `< 1e-5`、零强度比特级恒等、无漂移局部支持与缓存复用）、`clippy --all-targets -- -D warnings` **0 警告**；`photocraft-ui-egui` `material_studio` + `studio_project` **16/16 PASS**，`clippy` **0 错误**；Release `craft-studio.exe`（`13.07 MiB`）与 Release `photocraft.exe`（`273.60 MiB`）均编成。
  - **Case `016_stylized_sculpted_cliff_rock` v2（101 节点 Pure-A JSON DAG，7 轮视觉迭代 + 1024×1024 全打包）**：1K 冷算 `1,456.02 ms`，BaseColor/Height 无缝 **`0.0047 / 0.0084` (`seamless`)**，16-bit `height.png`（`I;16`）+ OpenGL/DirectX 双法线（`G_sum=255..256`）+ Unity `mask_map.png` + UE/Godot `orm.png` + `10.89 MiB` 真 6 层 PSD；512px `material bench` 法线热调 **`0.89 ms`（`100/101` 命中）**、粗糙度 **`1.57 ms`**、暖沙 **`11.97 ms`**；独立开关消融验证 `chisel_strength=0`（`76.0%` 像素无漂移）与 `crack_strength=0`（`93.6%` 像素无漂移）；`python tools/validate_cases.py` **PASS（0 错误，17 案例）**；新版 Release `photocraft.exe` 实机 MCP `studio_case_open` 零报错热载，实机 `normal_strength` 热调 **`1.53 ms` / 复原 `0.23 ms`**，且经 `ui_screenshot` 目检确认。
- **独立技术审查 P0/P1 全套安全、算法、性能与稳定性修复落盘（4 路并行代理 + 跨仓联合回归 + Release 桌面实机全绿）**：
  - **安全闭环**：`control/studio.rs` 全部 13 个 `studio.*` 读写/导出入口接入 `AuthorizedWorkspace`（新增 14 项越权拒访测试）；`main.rs` 自动 MCP 要求令牌文件存在且最小授权至 `cases/outputs/benchmarks`；`delete_case_entry` 防符号链接/Junction 误删 + 原子更新索引；`CraftSVG` 禁用 DTD + AST 拦截 `<ns:script>`/`on*`/`file://`/`javascript:` + XML 注入转义 + `svg validate` 非法时返回 exit `1`；新增根 `.gitignore` 保护 `.photocraft_mcp.token`。
  - **算法与渲染正确性**：修复 `craft-seamless` `inpaint`（洋葱剥皮分层线性混合，消除 `>=128px` 退化与 `>=450px` 死带）、`lighting`（Clamp 非周期边界平滑）、`quilt`（`x_seam` 限幅 + 尺度无关 `lambda` + `rayon` 并行）、`analyze`（按需条带 Lab + 互质步长 + 梯度跳变）；修复 `craft-pbr-preview` IBL 双重 Fresnel、DirectX 法线与旋转地面阴影；修复 `craft-matgraph` Voronoi Pass-2 / SlopeBlur / WindDrift / f64 Rayon EDT / 16-bit 高度图 / GL+DX 伴生法线；修复 `craft-ui-composer` Hover/Focus 纯黑按钮覆盖、4 处 2× Retina 失真（`grain_scale`、v2 字色翻转、`nine_slice`/`ui_bounds` 双轨缩放、`preview_scale` 传递）、`color_intel` 空字形与 1px 笔画、`layout` 记忆化与 `linter` 空画布漏洞。
  - **性能、并发与交互**：Material Studio 接入独立异步 `MaterialWorker` + 恢复导出前分辨率 + 修复 `Arc::as_ptr` ABA 纹理键；UI & 材质双工作室补齐 50 步 `Ctrl+Z/Y` Undo/Redo；`EvalCache`（512 MiB LRU + 接缝缓存）、`case_manager`（96 项 LRU + 关闭清 Lightbox + `catch_unwind`）、`studio_bridge`（16-bit 直写 RAM 零 8-bit PNG 损耗 + 关闭文档清理）、`asset_kit`（mtime+LRU）、`GLOBAL_DIECUT_CACHE`（锁外执行 EDT）、`crowns_widgets`（紧致 Pixmap）全部加固。
  - **量化实测对比**：
    - `craft-studio` 全仓单测：**92/92 PASS**（原 57/57，+35 回归测试），`clippy --all-targets -- -D warnings` **0 警告**；
    - `material bench`（Case 007 @ 512px）：`normal_strength` 热刷 **`43.10 ms → 1.72 ms`（25.1× 提速）**，`roughness_base` **`47.66 ms → 3.92 ms`（12.2×）**；`ui lint`（Case 009）：**`1,021 ms → 101 ms`（10.1×）**；Case 005 v0 回归 `wcag_min_ratio = 7.652375` 恒等；`height.png` 实测 `I;16` 16-bit、`normal_dx.png` `G_sum = 255`；
    - `photocraft` 全门禁：`xtask layers`（28 crates OK）、`panel-commands`（0 违规）、`i18n-report`（`zh-hans 1831/1831 100.00%`）、5 包 `clippy` **0 警告**（原 12 警告）；单测 `ui-egui` **41/41**（原 `material_studio` 失败已修复）、`automation` **147/147**、`engine-core/seamless_cmds` **3/3**、`photocraft` bin **2/2** 全绿；Release `photocraft-cli.exe`（`85.34 MiB`，`1,020` 命令）与桌面 `photocraft.exe`（`273.05 MiB`，E-core 编译 `27m32s`，exit `0`）均已构建通过；
    - **新版 Release `photocraft.exe` 实机 MCP + 视觉验收**：`studio_status` 正常连通 `127.0.0.1:27878`；热载 Case `009_peach_island_storybook_ui`（`01_sunny_island_journal`）返回 `lintScore=100`、`wcagMinRatio=6.08`、`siblingOverlaps=0`，`ui_screenshot` 实机目检 2× Retina 绘本 UI 与新 `撤销/重做` 按钮清晰无异常；热载 Case `007_stylized_desert_sandstone_tiles` 后调参 `normal_strength=3.4` 实测 **`evalMs=1.46 ms`（`cacheHits 74/75`）**，`ui_screenshot` 实机目检 3D GGX 材质球、2D 无缝视图与节点图正常；`studio_case_open(path="C:\\Windows\\win.ini")` 已被 `AuthorizedWorkspace` 实机拦截拒访；
    - 生态：`design_engine` 单测 **17/17 PASS**（原 `15/16` 失败，已实测对接新版 Release `craft-studio.exe`），`python tools/validate_cases.py` **PASS（0 错误，14 案例 / 221+333+109 路径全过）**。

## 已知问题与未验证项
- **尚未实施的中长期架构项（路线 B/C）**：根目录及 `craft-studio/` 尚未纳入统一 Git 仓库；`photocraft/crates/ui-egui` 仍有 ~20k LOC 工作室业务逻辑待抽离至 L5 `photocraft-workshop`（以实现无头 CLI/MCP 对等）；工作室面板仍有 319 处硬编码暗色 `Color32` 与中文直出；`wgpu` 实时 3D PBR 视口与 `taffy`+多行 CJK 布局待按独立原型推进。
- **未验证项**：未在 Unity/Unreal/Godot 引擎中实机导入验证 16-bit 高度图与 DirectX 伴生法线；未运行 `photocraft` 全仓 4000+ 历史单测与 `wasm32` 体积门禁。

## 下一步建议
1. 若需为下游游戏工程测试导入，可在 Unity/Unreal/Godot 中抽检导入 Case `007` 与 Case `016` v2 的 16-bit `height.png` 与 `normal_dx.png` 完成端到端引擎验证。
2. 启动路线 B（抽离 L5 `photocraft-workshop` 补齐无头 MCP 对等）或路线 C 独立原型（优先 **C1 `wgpu` 实时 3D PBR 视口**）。
3. 如需 Windows MSI 安装包，可安装 WiX v5 后执行 `photocraft/packaging/windows/package.ps1 -Arch x64 -SkipBuild`。
