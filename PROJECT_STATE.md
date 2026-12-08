# PROJECT_STATE — PhotoCraft Agent-Native 三独立工作区 + 全栈实时 MCP + 零重编译案例库

## 目标与范围
- **总体目标**：打造本地优先、Agent-Native 的游戏美术与创意生产工作台，在同一 `photocraft.exe` 内集成三大全窗口工作区（`图像与无缝` | `材质节点` | `游戏UI`），通过 39 个实时 MCP 工具 + 动态 `cases/` 案例库实现**零重编译**创作：
  1. **全栈实时 MCP 控制协议**：27 个 PS 图像工具 + 12 个 Studio / Material / UI / Case 工具（`photocraft-cli mcp` ⇄ `127.0.0.1:27878`），全部文件读写已接入 `AuthorizedWorkspace` 沙箱。
  2. **游戏 UI 引擎 (`craft-ui-composer` v5)**：唯一 `resvg 0.48` CraftSVG 渲染真源（192 MiB LRU、AST 安全校验）、四原语内核（`SandwichDockSkin`/`SurfaceEdgeSpec`/`WidgetInteractionState`/`ConstrainedDieCut` 2D FH-EDT）、`color_intel` v2（OKLab/OKLCH/APCA/字形像素质检）、2× Retina 烘焙与双轨 `1×/2×` `nine_slice.json`/`ui_bounds.json`、真 7 层 PSD 与 Godot/Unity/UE 切图导出。
  3. **程序化 PBR 材质与无缝引擎 (`craft-matgraph` v3 / `craft-pbr-preview` / `craft-seamless`)**：43 `NodeOp`（42 目录算子 + `LiveImage`，含无损 `TileLayoutBuf`、4 大砖沙原语与 **6 大 Pure-A 雕刻岩层原语** `PlanarVoronoiStrata` / `Curve` / `SmoothMinMax` / `NormalToSlope` / `RidgeChiselBevel` / `StressFractureTrace`）、512 MiB LRU `EvalCache` + 接缝缓存复用、`NormalFormat` 追踪（OpenGL/DirectX 伴生法线）与 16-bit `height.png`、无双重 Fresnel 误差的 3D GGX 预览、`rayon` 并行四方无缝分析与修复。
  4. **零重编译案例库 (`cases/`)**：运行时热扫 + 缩略图画廊与安全删库（`case_manager.rs`）+ `tools/validate_cases.py` 自动化完整性门禁；`design_engine/` 进入 v3 维护归档模式。

## 当前可运行状态
- **最新构建与便携打包产物**（Windows x64 | i9-14900KF | 64 GB RAM | RTX 4090 D | Rust `1.100.0`）：
  - **根目录便携版（已同步最新 功能语义 v5.1 + 矢量工坊 + 实机体验 Release 版）**：`photocraft.exe`（`274.36 MiB`，`2026-12-04 19:20`，SHA-256 `71FA9293…`）、`photocraft-cli.exe`（`85.34 MiB`）、`craft-studio.exe`（`2026-12-04`，SHA-256 `91A804DD…`），与 `target\release\` SHA-256 逐字节一致。
  - **Windows 便携压缩包**：`dist\release\photocraft-0.23.1-workshop-windows-x64-portable.zip`（`143.81 MiB`，`2026-12-04 19:21`，SHA-256 `F558DE16…`，已同步最新 `photocraft.exe` / `craft-studio.exe` / `photocraft-cli.exe`）及 `dist\release\SHA256SUMS.txt`。
  - `craft-studio\target\release\craft-studio.exe`：最新 Release 编成（`2026-12-04`，已同步至根目录 `craft-studio.exe`，新增 `color outline`、`color role-budget`、`svg validate --role --luminance-key` 与 `svg_trace.rs` 4 条命令）。
  - `photocraft\target\release\photocraft-cli.exe`：`85.34 MiB`（`2026-11-27 14:25`，`1,020` 条命令，已含全部安全/MCP 修复）。
  - `photocraft\target\release\photocraft.exe`：`274.36 MiB`（`2026-12-04 19:20`，E-core Release 编成 `26m49s`，已集成 StyleDNA Inspector v5.1「功能语义边界 & 同色系描边推算」卡片 + 矢量工坊 + 实机体验模式）。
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
4. `photocraft/crates/ui-egui/src/ui_studio/{worker.rs,mod.rs,inspector.rs,ops.rs,playtest.rs,svg_workshop.rs}`：异步 2× Retina 烘焙、50 步 Undo/Redo、**实机体验与实用性体检模式 (`▶ 实机体验` / `F5`)** 与 **✦ 矢量工坊 · 图像→CraftSVG**。
5. `photocraft/crates/ui-egui/src/{studio_project.rs,case_manager.rs,studio_bridge.rs}`：安全删库（防符号链接误删+原子写）、LRU 缩略图 Worker、16-bit 内存直传桥接。
6. `photocraft/crates/ui-egui/src/menus/workshop.rs`：全进程内调用 7 套 UI / 5 套材质预设（已清除硬编码子进程）。
7. `craft-studio/crates/craft-ui-composer/src/{baker.rs,craft_primitives.rs,svg_skin.rs,color_intel.rs,layout.rs,linter.rs}`：v5 UI 引擎核心。
8. `craft-studio/crates/{craft-matgraph,craft-pbr-preview,craft-seamless}/src/`：LRU `EvalCache`、16-bit 高度与 GL/DX 法线、GGX 预览、`rayon` 无缝引擎。
9. `cases/{index.json,README.md}` & `tools/validate_cases.py`：20 个永久案例（`001`..`019`，含历史双 `007`；`next_case_number: 20`）与自动校验脚本。
10. `craft-i18n/locales/zh-hans/photocraft.tsv`：简体中文 `1831/1831 (100.00%)`。

## 已验证功能与证据（最后验证：2026-12-04 18:02 +08:00）
- **参考图描图成为必经流程（2026-12-08）**：
  - **来源门禁**：`StyleDNA.reference_images` 一旦声明，lint 要求每个装饰（AssetKit 冠饰/角饰/关闭按钮/图标）与 SVG 皮肤带 `TraceProvenance`（来源图、裁框、轮廓吻合度、色差、截断边、补全步骤）；手绘替身报 `UNTRACED_ORNAMENT`（每处 -4，至多 -16），截断未补全报 `TRACE_INCOMPLETE`（每处 -6，至多 -18）。Case 021 v1 手绘版在门禁下降为 84。
  - **截断检测与补全**：描图比对报告新增 `cut_edges`；`strip_svg_groups` / `mirror_complete_svg`；CLI `svg propose`（从参考图提出候选元素）、`svg complete`（去组 / 镜像并复检截断）。
  - **MCP**：`studio.ui.svg_workshop` 新增 `action: propose | trace`、`stripGroups`、`mirror`，状态返回 `cutEdges`，`savePath` 同时写 `*.provenance.json`（记录描图时的保真度与补全步骤）。
  - **引擎修复**：描图得到的固定画稿（自带 viewBox 单位、无 `{{w}}`/`{{h}}`）作为皮肤时按控件尺寸适配，不再被当成出血坐标放大溢出。
  - **Case 021 重做**：冠饰（彩虹云条：截断 → 放宽裁框 → 去 3 组 + 左侧镜像补全）、星星贴纸、X 星关闭钮、卡片框皮肤（描出后去掉道具图标组扩展为 `icon_slot` 皮肤）全部来自参考图；首页流星描图保真度 0.36 被门禁拒用。
- **像素级渲染审计 + 规则单一真源 + MCP 链路修复 + Case `021`（2026-12-08）**：
  - **`craft-ui-composer` 渲染审计（`render_audit.rs`）**：lint 现在读烘焙像素——`RENDER_WCAG_FAIL`（每个字底下实际像素的最差 10% 对比度，渲染器记录文字位置后按位置归属像素）、`RENDER_BARREN_EXPANSE`（主面板成片空白浅色平涂 > 0.12）、`TEXT_COLLISION`（不同文字行压叠或贴死）、`DEBUG_TEXT_LEAK` / `VERSION_TEXT`；接入 `ui lint`（默认烘焙）、`ui compile`（写 `{stem}_lint.json`）、UI Studio 与 MCP `ui_studio_load` / `studio_status`（新增 `lintIssues`、`renderAudit`）。62 个历史界面重跑：旧版低于 95 分约 4 个，新版 25 个，`TEXT_COLLISION` 0 误报。
  - **引擎修复**：`button` / `icon_slot` 支持 `skin`（CraftSVG 皮肤，保留 CTA / 对比度 / 状态语义）；`HeroStage` 文字行高按真实字号计算、空间不足时整体缩放，不再标题压副标题。
  - **MCP 修复**：`ui_studio_send_to_photo` 在内存中直接建 7 层文档（原先 `loadFilesIntoStack` 被自动化禁用后静默降级为 1 层，现回复 `layers: 7`）；新增控制方法 `app.place`，桥接模式 `doc_place` 经读根能力读取文件（原 `file.placeEmbedded` 被拒）。
  - **规则**：`game-ui-design/SKILL.md` 压缩为 8.5K 核心（门禁表 + 已裁定政策 + 已知限制），细节拆到 `reference/`；`AGENT_MANUAL.md` 描边/遮罩/门禁条目与 SKILL 对齐；路径改为 `<ROOT>`。
  - **验证**：`craft-studio` 全仓单测通过（`craft-ui-composer` 67/67）+ `clippy --all-targets -D warnings` 0 警告；`photocraft-ui-egui` 相关 26 测试（含新 `automation_place_reads_through_the_read_root`）+ `photocraft-automation` 147/147 + 两包 clippy 0 警告；Release `photocraft.exe` / `photocraft-cli.exe` / `craft-studio.exe` 已重编并同步至根目录。
  - **Case `021_star_voyage_journal_mcp_ui`**：主界面 / 背包 / 设置三屏全程只用 PhotoCraft MCP 生产（内联 StyleDNA + UISpec + 5 段 CraftSVG），三屏 100/100（含像素审计）、3 个 7 层 PSD 经 `ui_studio_send_to_photo` + `doc_save` 产出。`tools/validate_cases.py` 本机无 Python 未运行。
- **功能优先视觉语义算法 & 同色系厚壳描边引擎落地 Rust + CLI + Desktop Inspector + 文档（v5.1）**：
  - **Rust 算法内核 (`craft-ui-composer`)**：
    - `color_intel::derive_chromatic_outline(fill, material, is_high_key)`：基于 OKLCH `shade_oklch` + CSS Color 4 色域映射自动推导同色系厚壳描边（`outline_hex` 保证 `WCAG >= 3.2:1` 与高色度 `C >= 0.06`、杜绝统一深黑描边拉平层级），同步输出 4 边厚壳 `bezel_top / bezel_mid / bezel_lip` 与同色淡内窗色 `inner_window_hex`；
    - `color_intel::FunctionalRole`（8 种功能角色）+ `resolve_functional_energy`：代码化固化「视觉能量服从交互功能」边界（`UrgentRewardClaim` / `GrandPrizeAnchor` / `ActiveMilestone` 允许放射光与聚光；`GridSelectionCursor` 强制 `selection_rim_only=true` 且禁用放射光/外晕；`DetailInspectShowcase` / `SettingsFormSection` 强制 `calm_interior_required=true`）；
    - `svg_skin::audit_svg_functional_semantics`：AST 级自动门禁，拦截 `SEMANTIC_SUNBURST_MISUSE`（Error，防止奖励放射光误用进选中框/预览框/设置卡）、提示 `UNIFORM_DARK_OUTLINE_COZY`（附精确同色描边建议色）与 `SINGLE_EDGE_TOP_BAR_ONLY`。
  - **CLI 与桌面端接入**：`craft-studio.exe`（Release 已同步至根目录）新增 `color outline`、`color role-budget` 与 `svg validate --role <ROLE> --luminance-key <KEY>`；PhotoCraft 桌面端 `ui_studio/inspector.rs` 风格 DNA 面板新增「功能语义边界 & 同色系描边推算 (v5.1)」实时色板与功能规则卡片；架构设计文档落盘 `photocraft/docs/game-ui-functional-semantics.md`。
  - **验证结果**：`craft-studio` 全仓单测 **110/110 PASS**（`craft-ui-composer` **62/62**）+ `clippy --all-targets -D warnings` **0 警告** + Release `craft-studio.exe` 实测通过 Case `018/019` 真实皮肤校验；`photocraft` `xtask layers`（28 crates OK）、`xtask panel-commands`（0 违规）、`photocraft-ui-egui` **25/25 PASS**、`clippy -p photocraft-ui-egui --lib -- -D warnings` **0 警告**。
- **双风格全套 8 屏游戏 UI 商业套件 v2 架构重制 + 零重编译实机 MCP 热载验收（Case `018` 森系手账 9:16 竖屏 4 屏 & Case `019` 中世纪暗金羊皮纸战棋 16:9 横屏 4 屏，并沉淀 4 大架构律至 `game-ui-design/SKILL.md` v5.1）**：
  - **Case `018_cozy_woodland_cafe_ui` v2（`640×1136`，`HighKeySunlit` / `CandyEnamel`）**：全面废除统一深黑褐硬描边，升级 27 套 CraftSVG（0 错误/0 警告）为**同色系深描边 + 四周厚彩壳包边 + 微梯形手账板/探出珊瑚侧耳/波浪拱形标题带/纸内柔珊瑚关闭钮**；做实 **4 级重要性阶梯**（T0 樱桃粉双层厚壳第7天 SSR + 紧凑三连饱和糖果格子 + 句内发光 `SSR` 徽章；T1 全卡金色放射光芒「可领取」；T1.5 日光射线+弧形粉丝带「SR 浣熊加里」；T3 明显灰退+超大破框3D荧光绿对勾第1天）+ 86% 高占格饱和柠檬糖果格纹 + 更深沉的聚光灯式背景遮罩；4 份真 7 层 PSD（2.3–5.6 MiB）。全 4 屏 **`Lint=100/100`**、**`WCAG >= 5.76:1`**（压测表 `>= 5.28:1`，9-Slice `0px`）、0 重叠；`photocraft.exe` MCP 零重编译热载 60 控件并经 `ui_screenshot` 与 `原图×v1×v2` 三方对比板目检通过。
  - **Case `019_mini_warriors_parchment_ui` v2（`1280×720`，`SplitChiaroscuro` / `ParchmentPaper`）**：升级 26 套 CraftSVG（0 错误/0 警告）为**木纹雕琢重框+高光铁铆钉 + 烤边焦褐做旧破口羊皮纸 + 清晰高亮金边选中框 `slot_vault_selected` & 独立静谧暗木详情展示框 `slot_vault_inspect` + 雕塑台阶石座 vs 圆形熔金光晕+绯红「当前段位」缎带 + 强视觉压迫感绯红「出战！」/流金「搜索对手」主钮**；4 份真 7 层 PSD（2.4–7.1 MiB）。全 4 屏 **`Lint=100/100`**、**`WCAG >= 6.54:1`**（压测表 `>= 5.20:1`，9-Slice `0px`）、0 重叠；`photocraft.exe` MCP 零重编译热载 37 控件并经 `ui_screenshot` 与 `v1×v2` 架构对比板目检通过。
  - **门禁**：`python tools/validate_cases.py` **PASS（0 错误，20 案例 / 309+451+172 路径全过）**；已将「功能优先视觉语义边界矩阵、同色系深描边、四周厚壳包边、82–88% 高占格道具槽与聚光灯遮罩」永久写入 `.agents/skills/game-ui-design/SKILL.md` 规则 1。
- **PhotoCraft 桌面端内置「✦ 矢量工坊 · 图像→CraftSVG」（融合 Unlimited-SVG + Rust 净化 + 4 格像素保真门禁 + OKLCH 主题主色自动对齐 + W3C 去白边 PNG 回退 + Undo 一键注入）**：
  - **共享算法内核 (`craft-ui-composer::svg_trace`)**：扩展 `WorkshopRgbaFrame`、原子交互裁剪 `crop_rgba_frame`、OKLCH 色度加权主色相检测与自动主题色相角求解 `compute_theme_hue_shift`（深墨描边保护阈值收紧为 `l < 0.26 || (l < 0.35 && c < 0.09)`，完整锁死 `#3c2218`/`#4b2a1b` 暖棕卡通描边与纯白高光）、纯 Rust 外缘白底漫水 + W3C 去白边透明化回退 `extract_w3c_transparent_rgba`、`evaluate_workshop_svg_preview_styled`（主动 OKLCH 换肤时保真门禁仍基于未换色净化矢量客观评估，2/3 格实时展示调色矢量）及快速回环探测 `probe_unlimited_svg_health`。
  - **桌面端非阻塞工坊与安全 RPC (`ui_studio/svg_workshop.rs`, `ui_studio/mod.rs`, `control/studio.rs`)**：游戏 UI 顶栏新增 **`✦ 矢量工坊`**，内置后台 `SvgWorkshopWorker`（零阻塞 60fps UI 线程），支持本地图片 / **PS 实时画布内存抓取** / 离线 `.svg` 导入、画布拖拽原子裁剪 + `<160px` 重生图预警、一键拉起本地 `Unlimited-SVG` 服务、4 格实时预览（`原图裁切 | 深底 CraftSVG | 当前主题底 CraftSVG | OKLab ΔE 热力图`）、OKLCH 一键对齐主题主/辅色与三滑条微调，以及 50 步可撤销一键注入（同时兼容 Mode 1 `IconSlot`/`HeroStage`/`ListItem`、Mode 2 商业 `Panel.skin.ornaments` 如 `bag_ic0`、`HeroCrown`、`Panel.skin.svg_template`、AssetKit 图标库与 W3C 去边 PNG 回退）；新增 `studio.ui.svg_workshop` RPC 全路径接入 `AuthorizedWorkspace`。
  - **验证结果**：`craft-studio` 全仓单测 **106/106 PASS**（`craft-ui-composer` **58/58**，含 `svg_trace::tests` 6/6）+ `clippy --all-targets -D warnings` **0 警告**；`photocraft-ui-egui` `svg_workshop::tests` **1/1**、`control::studio::tests` **2/2**（含越权读写拒访 + 端到端 RPC）、`ui_studio::tests` **8/8**、`clippy -p photocraft-ui-egui --lib -- -D warnings` **0 警告**、`xtask layers` / `xtask panel-commands`（0 违规）/ `xtask i18n-report` 全绿；Release `photocraft.exe`（`274.34 MiB`，SHA-256 同步至根目录）已通过隔离 DX12 实机 3 屏验收与 `read_file` 目检（寒霜榴弹 `IoU=0.950 / Recall=99.5% / bg_leak=0% / PASS` → OKLCH `-110°` 一键对齐海岛暖金主色 → 实时无损注入 Case 011 背包 `bag_ic0` 槽位，2× Retina 烘焙 `64 ms`）。
- **本地 `Unlimited-SVG` 4 阶段原子矢量化 + CLI + 本地常驻服务 (`craft-studio svg {trace,purify,recolor,compare}` + `SKILL.md`)**：
  - **Rust 内核与 CLI (`svg_trace.rs` / `craft-studio-cli`)**：新增 `purify_traced_svg`（去 `<g id="background">`/白灰底框、`widget-skin` 自动剥离 `<g id="label|text|visible-numbers">` 与 `letter-*` 伪字、`resvg` 实测透明 Alpha 紧致裁切 `viewBox`）、`recolor_svg_oklch`（OKLCH 恒定明度色相旋转，保深墨描边与纯白高光）、`compare_svg_against_source`（紧致前景对齐 Silhouette IoU、Recall、背景残留率、OKLab ΔE 与 4 联可视化 QA 对比板，输出 `pass | retry_clean_regen | fallback_png` 自动门禁）与零依赖纯 `TcpStream` 回环客户端 `trace_image_via_http`。
  - **本地常驻推理服务 (`E:\YYeGame\Github\Unlimited-SVG\serve_unlimited_svg.py` & `start_unlimited_svg_server.ps1`)**：Windows 原生 CUDA BF16（RTX 4090 D，稳态显存 `6.31 GB`，prefill 后自动 `empty_cache()` 消除 WDDM 溢出，解码稳态 `48–52 tok/s`，含 `</svg>` 早停与死循环拦截）；同步固化「**辨识拆分 → 高清去字重生 → 本地矢量化净化 → 定量像素比对与 1:1 目检门禁**」至 `.agents/skills/game-ui-design/SKILL.md`。
  - **验证结果**：`craft-studio` 全仓单测 **103/103 PASS**（`craft-ui-composer` **55/55** 含 `svg_trace::tests` 3/3），`cargo clippy --workspace --all-targets -- -D warnings` **0 警告**，Release `craft-studio.exe` 已编成并同步至根目录；端到端实测通过：Case 011 扶桑花（`13.1 KB`, `IoU=0.974`, `ΔE=10.35`, `PASS`）、参考图模糊金按钮剥离乱码字成 **`2.0 KB`** 纯净无字按钮皮（`IoU=0.948`, `PASS`）、参考图模糊复合卡经「辨识拆分 + 高清去字重生寒霜榴弹 + `craft-studio svg trace`」输出 **`13.9 KB` / 13 语义图层 / `IoU=0.979` / `bg_leak=0%` / `resvg 5.56ms` / `PASS`**，1ms OKLCH 换肤与 4 联 QA 板均已 `read_file` 实拍目检通过。
- **Game UI 实机体验与实用性体检模式（参考 `guanmo-ai/ui-moments`，非破坏 60fps 交互沙盒 + 商业 CraftSVG 蒙皮驱动 + 移动端/掌机人机工效体检）**：
  - **交互与手感 (`playtest.rs`)**：一键进入 `▶ 实机体验`（`F5`）或 `纯享全屏`，进入自动快照 `UISpec`、退出（`Esc`）零污染还原（支持 `重置沙盒 (R)` 与 `应用当前状态到设计` 入 Undo）；支持语义原语控件 + **Mode 2 CraftSVG 商业蒙皮控件**（标签切换消红点、开关实机翻转 `sw_on.svg`/`sw_off.svg`、60fps 拖拽滑条联动旋钮与液条、背包/快捷栏槽位选中切换 `slot_sel.svg` + 拖拽互换 + 右键/双击/`1-9` 3.2s 环形技能冷却、高危按钮 0.65s 长按确认防误触、列表单选/领取、关闭按钮闭环、雷达扫描与 Ping、音轨 M/S、`Tab`/`Enter`/`Space` 键盘导航，以及阻尼弹簧光晕/涟漪/粒子反馈）。
  - **实用性体检 (`实用性体检` 控制台 + `studio.ui.playtest` RPC)**：4 种设备视口（`原画桌面`/`游戏实景`/`手机横屏` 灵动岛与底部手势条安全区/`掌机视口`）、0–100 实用性评分、`≥44px/36px` 热区透视、`<6px` 防误触间距告警、双拇指可达性弧线、点击热力轨迹、多屏案例联动切换、`×1.45` 本地化长文案压测与血条增减/动态充能，诊断清单支持 `高亮` 与 `去修改` 一键跳回编辑并选中隐患控件。
  - **验证结果**：`ui_studio::playtest::tests` **3/3 PASS**（含真实 Case `011` 三屏识别/交换/翻转测试）、`ui_studio::tests` **8/8**、`studio_project::tests` **8/8**、`control::studio::tests` **1/1**、`xtask layers`（28 crates OK）、`xtask panel-commands`（0 违规）；Release `photocraft.exe`（`273.87 MiB`，E-core 编译 `27m09s`，exit `0`）已实机启动并通过 4 组 DX12 GPU 实机截图验收（Case 011 手账 17 项/100 分 & 手机横屏 96 分检出 2 处 42px 偏紧项、设置 13 项/88 分含双开关实机翻转与 `×1.45` 长文案无溢出、背包 37 项/100 分含槽位选中框实机切换）。
- **Case `017_rustic_terracotta_floor_tiles` 地中海复古手工陶土方砖无缝 PBR 材质（零重编译纯 JSON DAG，4 轮视觉迭代 + 1024×1024 全打包 + 实机 MCP 热载）**：
  - **104 节点 `craft-matgraph` v3 DAG**（`TileContactLayout` 2×2 手工毛边砖体 + 亮米白细沙灰缝 + 分砖色偏/淡石灰泛碱云斑/暖灰风化 + 稀疏白钙结晶点与微气孔，无原图水印），暴露 6 个实时参数（`normal_strength`、`roughness_base`、`efflorescence`、`lime_flecks`、`grout_width`、`clay_saturation`）。
  - **量化指标与交付验收**：1K 冷算 `707.12 ms`，BaseColor/Height 无缝误差 **`0.0 / 0.0` (`seamless`)**；色度与占比精确对齐参考图（灰缝占比 `10.25%` vs `10.03%`，灰缝 RGB `[0.914, 0.895, 0.877]` vs `[0.917, 0.896, 0.877]`，砖面均色 `[0.795, 0.650, 0.523]` vs `[0.804, 0.655, 0.525]`）；16-bit `height.png`（`I;16`）+ OpenGL/DirectX 双法线（`G_sum=255..256`）+ Unity `mask_map.png` + UE/Godot `orm.png` + `14.30 MiB` 真 6 层 PSD；512px `material bench` 法线热调 **`0.87 ms`（`102/103` 命中）**、粗糙度 **`1.55 ms`**、石灰点 **`10.21 ms`**；实机 Release `photocraft.exe` MCP `studio_case_open` 零报错热载，`normal_strength` 实机热调 **`1.33 ms`（`103/104` 命中）/ 复原 `0.28 ms`（`104/104`）** 并经 `ui_screenshot` 目检通过；`python tools/validate_cases.py` **PASS（0 错误，18 案例）**。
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
