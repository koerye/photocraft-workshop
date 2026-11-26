# PROJECT_STATE — PhotoCraft Agent-Native 三独立工作区 + 全栈实时 MCP + 零重编译案例库

## 目标与范围
- **总体目标**：打造真正的 **Agent-Native 创作工作室**：在同一个 `photocraft.exe` 内集成三大独立全窗口工作区（`图像与无缝` | `材质节点` | `游戏UI`），**任何新增创作需求都作为纯数据工程文件落盘或通过实时 MCP 注入，永不再为新作品修改 Rust 代码或重编译打包**：
  1. **全栈实时 MCP 控制协议（`photocraft-cli mcp` + 桌面控制通道，本轮完成）**：
     - 在原有 27 个 PS 图像 MCP 工具基础上新增 **12 个 Studio / Case Library 实时 MCP 工具**（总计 **39 个 MCP 工具**）：`studio_status`、`studio_switch`、`studio_cases_list`、`studio_case_open`、`material_load_graph`（支持内联 JSON 直接注入）、`material_set_params`（增量 EvalCache 实时调参）、`material_export_pbr`、`material_bridge_photo`、`ui_studio_load`（支持内联 `StyleDNA v2`/`UISpec`/`UIBrief`/`.pcui.json`）、`ui_studio_export`、`ui_studio_send_to_photo`、`ui_studio_import_ps_stamp`。
     - 配备一键启动脚本 [start_photocraft_mcp.ps1](file:///e:/YYeGame/Github/PhotoCraft/start_photocraft_mcp.ps1) 与标准客户端配置 [mcp_config.json](file:///e:/YYeGame/Github/PhotoCraft/mcp_config.json)。
  2. **零重编译工程直载 + 动态 `cases/` 案例库（本轮完成）**：
     - `studio_project.rs` 运行时动态扫描 `cases/`（无硬编码清单），在 `材质节点` 与 `游戏UI` 顶栏均提供 **`案例库 (N)` 下拉 + `刷新案例库` + `打开 JSON` + `保存工程 (.pcui.json)`**。
     - 支持**三工作区全局拖入即看**：直接拖入 `*_graph.json`、`*_style.json`、`spec.json`、`brief*.json`、`.pcui.json` 或 `case_meta.json` 即自动识别类型、解析相对 `AssetKit` 路径、切换对应工作区并实时渲染。
  3. **AgentUI 自适应审美与双模态模块化 SVG 皮肤引擎 v4（本轮完成，原型验证 + Phase 1 + Phase 2 全链路实机上线）**：
     - **唯一 `resvg 0.48` 渲染真源（[svg_skin.rs](file:///e:/YYeGame/Github/PhotoCraft/craft-studio/crates/craft-ui-composer/src/svg_skin.rs)）**：内置 `CraftSVG Safe Subset` 安全校验器、零依赖 16 KiB 参数化 SVG 皮肤求值器（`{{w}}`/`{{h}}`/`{{w-N}}`/`{{r}}` + 色板 Token，彻底消除 9-Slice 描边与圆角畸变）、64 MiB 线程安全 LRU 纹理缓存与系统 `fontdb` 中文字体加载；新增 `craft-studio svg {validate, render, split}` CLI（实测渲染 63 KB 海岛 SVG vs Chrome **SSIM `0.9889`**，`feDropShadow`/CJK 原生支持，单模块 `35.97 ms`）。
     - **StyleDNA v4 + `craft-ui-composer` v4**：`SpriteStampSpec` / `NodeSkin.{svg_template, svg_template_path, ornaments}` 原生双支持 `.svg`/`.png`；新增 `IconSlot.{frame_style: RpgRarity|CleanCozy|Borderless|ArchTab, alert_dot}`、`ListItem.{stamp_key, pill_style}`、`BubbleTail::BottomCenter`；`design_engine/svg_pipeline.py` 打通 Mode 1 模块化直绘拆层 ↔ Mode 2 自动收割进 StyleDNA v4；PhotoCraft 桌面端 `ui_studio/{ops.rs,inspector.rs,mod.rs}` 全量适配并已重编 `photocraft.exe` 上线。
  4. **三大基础引擎能力（均已验收）**：
     - Route C 游戏 UI 设计总监 + `StyleDNA v2/v3` + `AssetKit` + 真 7/10 层 PSD + 9-Slice `0px` + `ui_bounds.json`。
     - Substance 级 32 节点 Torus PBR 材质图引擎 + 3D GGX 预览 + PS ↔ SD 内存双向热联动。
     - 四方/单向无缝纹理分析修复、无缝热图全画布平铺与 100% 简体中文（`1832/1832`）。

## 当前可运行状态
- **状态**：正式 Release 版 `photocraft.exe`（`271.91 MiB`）、`photocraft-cli.exe`（`85.75 MiB`，1,020 条命令）与 `craft-studio.exe`（`11.10 MiB`）全部构建、冒烟与实机 MCP 热载验证通过；`photocraft/`（`feat/agent-workshop` @ `40f90fb76`）与 `craft-i18n/`（`feat/agent-workshop-zh-hans` @ `52e7fa9c`）均已清洁提交本地分支；独立整理版私有仓库已创建并推送至 `https://github.com/koerye/photocraft-workshop`（`PRIVATE`，分支 `main` @ `79199c1`，本地发布副本 `E:\YYeGame\Gemini\photocraft-workshop`）。
- **本机环境**：Windows x64 | i9-14900KF | 64 GB RAM | RTX 4090 D (24 GB) | Rust `1.100.0` | VS 2022 MSVC。
- **本机 Release 构建稳定性提示**：该 i9-14900KF 主机默认亲和度进行 ThinLTO Release 编译偶发 `rustc_driver.dll` `0xc0000005`；将 `cargo build --release -j 4` 绑定至 16 颗 E-core（`ProcessorAffinity = 0xFFFF0000`）可稳定零崩溃完成全量链接。

## 启动 / 构建 / 测试命令
```powershell
# A. 直接双击/启动 PhotoCraft（默认自动挂载本地 MCP 桥接 127.0.0.1:27878 + 自动识别 cases/ 与 .photocraft_mcp.token，无需任何脚本或参数）
e:\YYeGame\Github\PhotoCraft\photocraft\target\debug\photocraft.exe

# B. Antigravity 全局 MCP 配置（已写入并实测通过，39 工具就绪）
Get-Content C:\Users\ronal\.gemini\config\mcp_config.json

# C. PhotoCraft 架构门禁、单测与构建
$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:PATH"
$env:CRAFT_I18N_DIR = "e:\YYeGame\Github\PhotoCraft\craft-i18n"
Set-Location "e:\YYeGame\Github\PhotoCraft\photocraft"
cargo xtask layers; cargo xtask panel-commands; cargo xtask i18n-report
cargo test -j 2 -p photocraft-ui-egui --lib studio_project
cargo test -j 2 -p photocraft-ui-egui --lib ui_studio
cargo test -j 2 -p photocraft-ui-egui --lib material_studio
cargo test -j 2 -p photocraft-automation --lib server::tests
cargo build -j 2 -p photocraft -p photocraft-cli

# D. 独立高速计算引擎 CLI（离线批量渲染/压测/导出）
e:\YYeGame\Github\PhotoCraft\craft-studio\target\release\craft-studio.exe --help
```

## 核心文件与入口（10 项）
1. `photocraft/crates/ui-egui/src/studio_project.rs`：零重编译工程直载器、运行时 `cases/` 动态扫描器、`.pcui.json` 便携包与相对 `AssetKit` 路径解析。
2. `photocraft/crates/ui-egui/src/control/studio.rs` & `control.rs`：12 个桌面控制协议方法（`studio.*`），零延迟驱动三工作区与案例库。
3. `photocraft/crates/automation/src/server.rs`：标准 `rmcp` MCP Server（共 39 工具，新增 12 个 Studio / Material / UI / Case 工具）。
4. `mcp_config.json` & `start_photocraft_mcp.ps1`：开箱即用的 MCP 客户端配置与一键桌面启动脚本。
5. `photocraft/crates/ui-egui/src/{material_studio,ui_studio}/mod.rs`：双工作区动态 `案例库 (N)` 菜单、`打开 JSON` 原生选择器与 `保存工程`。
6. `photocraft/crates/ui-egui/src/{file_open.rs,file_dialog.rs,app/frame.rs}`：三工作区全局拖入 `.json`/`.pcui`/`.pcmat` 自动路由打开。
7. `cases/{README.md,index.json}` & `cases/{001_tropical_island_ui,002_stylized_flagstone_path}/`：永久 AI 作品案例库（零代码注册，热扫即用）。
8. `.agents/skills/{game-ui-design,material-graph,seamless-textures}/SKILL.md`：全部内置「实时 MCP 注入 + 零重编译工程直载 + `cases/` 自动归档」规范。
9. `craft-studio/crates/{craft-ui-composer,craft-matgraph,craft-pbr-preview,craft-seamless}`：独立四大计算引擎（`clippy` 0 警告，30 单测全过）。
10. `craft-i18n/locales/zh-hans/{photocraft.tsv,common.tsv}`：简体中文 `1832/1832 (100.00%)`。

## 已验证功能与证据（最后验证：2026-11-26 18:48 +08:00）
- **Perceptual Game UI Color Intelligence 引擎（M1 Hybrid `V1+V2` + 分步 `V3a` OKLCH 厚边 / `V3b` 自适应遮罩 + M2 4 题材提取/合成/留出验证 + `1×` 19–20px 最小描边外露宽度标定 + StyleDNA v2 检查器 + Case 009 正式升级，全部实测通过）**：
  - **Rust 版本化内核（[color_intel.rs](file:///e:/YYeGame/Github/PhotoCraft/craft-studio/crates/craft-ui-composer/src/color_intel.rs) + `style_dna/layout/baker/linter` + `craft-studio color` CLI）**：新增 `color_policy_version: u8`（`0` 旧存档零改动，`2` 统一 `ResolvedControlStyle` 驱动 `layout/baker/linter` + 3 条 OKLCH 护栏）；落地分离色彩空间（`luma_srgb`/`relative_luminance_y`/OKLab/OKLCH/CSS Color 4 色域映射/`APCA-W3-0.0.98G-4g`）、连续圆环 `shade_oklch`、像素级 `inspect_glyph_legibility_pixels`（8 连通未覆盖描边缺口 + 固定包围盒内空隙/EDT + 诊断峰值隔离）、混合语义区域/纯 Rust 回退参考取色器（`color extract`）与加权二次代价确定性多窗变奏调色板合成器（`color synthesize`）。
  - **PhotoCraft 桌面端风格 DNA 检查器（不重打包在用 `.exe`）**：在 `photocraft/crates/ui-egui/src/ui_studio/inspector.rs` 暴露「配色策略版本 / 明度架构 / 材质阴影曲线」控件及实时 OKLCH 护栏状态；已通过 `cargo check -p photocraft-ui-egui -p photocraft`、`cargo test -p photocraft-ui-egui --lib ui_studio`（**10/10 PASS**）、`xtask layers` / `panel-commands` / `i18n-report` 全门禁（零 `.exe` 覆盖）。
  - **工程与零回归门禁**：`craft-studio` `cargo test --workspace` **57/57 PASS**、`cargo clippy --workspace --all-targets -- -D warnings` **0 警告**、Release `craft-studio.exe` 构建成功；旧归档 Case `005`（`02_island_backpack`，`color_policy_version=0`）重编 **`100/100`、WCAG `7.652:1` 恒等、`color_guardrails=null`**，除 `05_ornaments` 先前 Lanczos3 清晰度升级外其余 **6/7 图层 `MAE = 0.00000` 逐像素位等价**。
  - **M1 同底复测 + 3 态进度 + 分步 `V3a/V3b` 实证（`benchmarks/ui_color_ablation_v1/m1_v3_out/`）**：同底 `1×` 下 `checklist_green/blue_13px` V1 净深墨 `p10=7.51–7.79`、`Open=33.2%–41.9%` 完胜 V2（`6.9%–17.2%`）；进度条 `0.12 / 0.50 / 0.92` 三态 V1 全达 `p10=5.05–7.75`、`low_run=0px`；`V3a` OKLCH 厚边（黄金 `-10.03°` 暖琥珀、杉木 `-14.66°` 肉桂红、青色 `+11.66°` 宝蓝青）与 `V3b` 日光海岸柔焦薄纱（外框中位亮度从旧暗罩 `0.334` 恢复至 `0.537`）双屏 `1×/2×` 均 `100/100`、`cg_ok=True`。
  - **M2 四题材 A/B/C/D + 留出字号字体 + `1×` 19–20px 最小描边外露宽度标定（`benchmarks/ui_color_ablation_v2/`）**：混合语义区域取色明度架构命中 **`4/4`（0% 低置信、0 角色错配）** vs 纯 Rust 回退 `80%` 低置信且 `3/4` 角色互换；确定性合成 + 原生 Rust `v2` 渲染 4 题材全过（A 机甲 `100/100`、B 丛林 `100/100`、C 马戏团紫/红/奶油 3 变奏 `WCAG 6.77–7.51:1` 全过、D 晴日海岛 `100/100`）；留出 `13–22px` × 3 字体密集汉字实测证实 **`16–17px` 密集汉字三字体均应维持 V1 净深墨**；`1×` 19–20px 外露描边宽度扫描捕获 **`Microsoft YaHei Bold` 在 `1.15–1.35 px` 的相变拐点**（覆盖 `73% → 93%`、`p10 2.9 → 5.7–6.5`），细体 `YouYuan` 与超粗体 `STHupo` 在 `19–20px` 均应回退 V1 净深墨，并产出真 `1×` A–F 盲测短时阅读卡。
  - **Case `009_peach_island_storybook_ui` 正式升级 `V3b` 并实机上屏**：32/32 CraftSVG 皮肤 0 警告、双屏 2K 均 `100/100`（WCAG `6.08` / `6.77:1`）、压测表 `WCAG PASS 4.81:1 / 0px 9-Slice`、2 份 2K 7 层 `.psd`（`8.8/8.9 MiB`）与 29 套 `@2x` Godot 包重建完成，并经 MCP `studio_case_open` 实时热载至 `photocraft.exe` 双屏截图目检通过。
- **UI 清晰度引擎级根治（2× Retina HiDPI 烘焙 + 4096px SVG + 零二次重采样 + Lanczos3 缩图 + 2K 导出 & `@2x` Godot 包，实机 1:1 像素对比验收通过）**：
  - **4 处根因一次修复**：
    1. `craft-studio/crates/craft-ui-composer/src/asset_kit.rs`：`clamp_svg_raster_dims` 上限 `1024px → 4096px`（彻底消除大底板 SVG 被压缩再拉伸发糊）；`composite_stamp_into_layer` 新增 1:1 整数像素对齐直拷（消除 `resvg` 矢量的亚像素双线性二次模糊）+ 高清手绘 PNG 缩图自动走缓存 `FilterType::Lanczos3`（消除 4-tap 点采样糊边）；`svg_skin.rs` LRU 缓存扩至 `192 MiB`；`node_skin.rs` 新增 `composite_node_svg_skin_scaled` 让参数化模板在 2× 下等比保持描边与圆角。
    2. `craft-studio/crates/craft-ui-composer/src/baker.rs` + `craft-studio-cli/src/ui_cli.rs`：`compile_ui_fast` 支持至 `2.0×`，新增 `compile_ui_scaled(spec, style, scale)` 与 CLI `--scale`（支持 `2.0` 真 2K `2560×1440` 7 层导出，同时保持逻辑 `ui_bounds.json` / `nine_slice.json` 为精确 1× 坐标）。
    3. `photocraft/crates/ui-egui/src/ui_studio/{worker.rs,mod.rs}`：新增 `BakeQuality::FullRetina2x` 与 `desired_full_quality`，在 2K/4K/HiDPI 屏或缩放 `>1.05×` 时自动后台烘焙 `2.0×` 超清画布（拖拽时仍保持 `0.5×` 丝滑交互）。
    4. `cases/009_peach_island_storybook_ui`：双屏重烘为真 2K `2560×1440`（2 份 2K 真 7 层 `.psd` `10.1 MiB`/`9.9 MiB`）+ `godot_pack/` 全部 28 套无字 9-Slice 皮肤升级为 **`@2x` 200% 分辨率**（附 2× 边距表与 Godot 4 `canvas_items` 防糊指南）。
  - **验证证据**：`craft-studio` `cargo test --workspace` **50/50 PASS** + `clippy -- -D warnings` **0 警告** + Release `craft-studio.exe` 重编通过；`photocraft` `cargo test -p photocraft-ui-egui --lib ui_studio` **10/10 PASS**；E-core 增量构建 `photocraft.exe`（`craft-*` 全 `opt-level = 3`）并实机启动热载 Case 009 双屏，`2560×1392` 原生截屏 1:1 像素前后对比（`live_1to1_sharpness_before_vs_after.png`）清晰度质变。
- **Part A + Part B（防退化商业 UI 工艺铁律固化 + Case `009_peach_island_storybook_ui` 晴日手账双屏套件，零重编译热载验收通过）**：
  - 已在 `.agents/skills/game-ui-design/SKILL.md` 与 `AGENT_MANUAL.md` 固化「6 条防退化商业 UI 工艺铁律」（统一材质体量、严禁 DeepSeek/API/ms 工程调试文案泄露、弹窗强制全画布遮罩隔离、禁止 ≥40% 死白空地、Lint ≥95 + WCAG ALL PASS 硬门禁、≥2 轮视觉复查），确保后续任何对话不再产出退化的“白框套壳”UI。
  - 新建并归档 `cases/009_peach_island_storybook_ui`（**`01_sunny_island_journal` 晴日手账·海岛委托** + **`02_xiaotao_heart_chat` 与小桃谈心重制版**，`1280×720`）：31 套参数化 CraftSVG 皮肤（`31/31 PASS`）、22 枚 W3C 去白边三底 QA 手绘素材、双屏原生 Rust `craft-studio.exe ui compile` 均为 **`100/100`、`0` 重叠、WCAG `6.08–6.77:1` ALL PASS**、压测表 `WCAG 5.25:1 ALL PASS` 且 `9-Slice 0px` 角误差；产出 **2 份真 7 层 `.psd`**（`3203.7 KiB` / `3173.0 KiB`）、**Godot 4 直塞切图包 `godot_pack/`**（28 套无字 9-Slice PNG 皮肤 + 25 透明素材 + `godot_stylebox_manifest.json` + `ui_bounds.json`）与 `case009_before_vs_after_compare.png` 2×2 对照板。
  - 已通过 MCP `studio_case_open` 零重编译热载至实机 Release `photocraft.exe`（`01_sunny_island_journal` 74 节点 + `02_xiaotao_heart_chat` 67 节点）截屏目检确认，并登记至 `cases/index.json`（`next_case_number: 10`）与 `cases/README.md`。
- **`craft-matgraph` v2 四原语内核 + Case `007` 正式升级 + 新版 Release `photocraft.exe` 实机验收通过**：
  - 完整落地无损整数拓扑总线 `Value::Layout(Arc<TileLayoutBuf>)` 与 4 个纯 Rust 周期 Torus 雕刻/物理原语：`NodeOp::TileContactLayout`（共享边同曲线形变 + 不对称局部退让，0px 紧缝 36 砖 ID 零合并）、`NodeOp::PlanarChiselBevel`（非对称角切平面 + 三平面边楔零裁切台阶 + 亚像素 `smin_poly` 折棱）、`NodeOp::EdgeSeededFracture`（边界 V 口起裂 1–2 段折线 + 独立下沉倾角碎角）、`NodeOp::WindDriftBlend`（周期双缓冲顺风遮挡积沙传播，`H_final = H_stone + T` 无假 AO 黑环）；`craft-matgraph` 扩展至 **36 节点**（旧节点与预设 100% 兼容），`craft-pbr-preview` 支持双方向低掠斜光渲染，`craft-studio` 新增 `material bench` 基准命令。
  - 工程门禁：`craft-studio` `cargo test --workspace` **50/50 PASS**、`cargo clippy --workspace --all-targets -- -D warnings` **0 警告**、`cargo build --release` 退出码 `0`；`photocraft` Release（`ProcessorAffinity = [IntPtr]::new([int64]4294901760)` 16 E-core 零崩溃链接）完成并已实机启动监听 `127.0.0.1:27878`。
  - 1K 受控递进消融（`benchmarks/sd_material_ablation_v2/phase2_3/`）：`V0 (120n, 1097.8 ms)` → `V1b (34n, 537.4 ms)` → `V2 (46n, 528.9 ms)` → `V3 (75n, 888.1 ms，比 V0 快 19.1%)`；全量 `V3` 1K 跨周期平移复原（`+379,+625 px`）PSNR 达 **Height `103.57 dB` / Normal `104.81 dB` / BaseColor `101.14 dB`**，移相切砖 `analyze_seams` **`0.0 / 0.0`**。
  - Case `007_stylized_desert_sandstone_tiles` 已升级为 v2 75 节点成品（8 张 1K PBR/引擎包 + 真 6 层 `.psd` `6193.5 KiB` + 展板），经新版 Release `photocraft.exe` MCP `studio_case_open` 实时上屏验证通过（7 滑杆可交互，512 预览 `224.2 ms`）。
  - 经过 4 轮 512 视觉迭代后实烘 `1024×1024`（`eval_ms = 1,188.8 ms`）：6×6 紧缝手绘凿边砂岩方砖 + `SlopeBlur` 砖角缺口 + 稀疏连续斜向 V 槽裂纹与受光亮边 + 杏金风吹流沙软高度过渡/锐利笔触色遮罩 `HeightBlend`。
  - 量化验收：BaseColor 无缝得分 **`0.0` (`seamless`)**、Height **`0.0174` (`seamless`)**；导出 6 通道 PBR + Unity `mask_map.png` + UE/Godot `orm.png` + 真 6 层 `.psd`（`9228.2 KiB`）+ `pbr_preview_sheet.png` + `reference_vs_generated_compare.png` + `seamless_check_sheet.png`；已通过 MCP `studio_case_open` 实时推入 Release `photocraft.exe` 材质节点工作室（120 节点、5 实时暴露参数：`sand_drift_amount`/`crack_amount`/`edge_chip_strength`/`normal_strength`/`stone_roughness`）截屏目检通过，并登记至 `cases/index.json` 与 `cases/README.md`。
- **正式 Release 打包与 Git 分支收口（全部通过）**：
  - `photocraft\target\release\photocraft.exe`（`271.91 MiB`，已通过 MCP 实机启动并热载 Case `005` 全 6 屏验证）、`photocraft-cli.exe`（`85.75 MiB`，`--help`/`--version`/`commands` 1,020 条命令全 exit 0）、`craft-studio\target\release\craft-studio.exe`（`11.10 MiB`，exit 0）；`cargo xtask i18n-report` `en` & `zh-hans` 均 **`1832/1832 (100.00%)`**。
  - 本地清洁提交：`photocraft` `feat/agent-workshop` @ `40f90fb76`（65 文件）、`craft-i18n` `feat/agent-workshop-zh-hans` @ `52e7fa9c`（2 文件）；`xtask layers`（28 crates）、`xtask panel-commands`（0 违规）、`ui_studio`（10/10）、`studio_project`（2/2）、`server::tests`（14/14）全通过。
- **Rust `craft-ui-composer` v5 四原语内核固化 & 架构规范定案（零新增 Crate、100% 向后兼容）**：
  - 新增 `craft-studio/crates/craft-ui-composer/src/craft_primitives.rs`：落地 `SandwichDockSkin`（Back/Content/Front 三明治夹心 + 3-Slice 自然茎高比锁杆 + 首尾槽动态锚点）、`SurfaceEdgeSpec`（定向 2.5D 厚边 + 内缘高光 + 接触 AO + 纸纹）、`WidgetInteractionState`（6 态无热区/基线抖动）与 `ContourPolicy::{FixedRounded, FixedCircle, CustomPath, ConstrainedDieCut}`（纯 Rust 2D Felzenszwalb-Huttenlocher 精确 EDT + `upper_min_width_ratio = 0.74` 防梨形收腰 + 确定性回退 + `fnv1a_64` LRU 缓存 + `DieCutTelemetry`）。
  - `cargo clippy --workspace --all-targets -- -D warnings` **0 警告**、`cargo test --workspace` **46/46 PASS**；纯 Rust Release 2D FH-EDT 实测 `96×120` 卡 **`cold_avg = 6.999 ms/卡`**（较 Python 58.26 ms 快 **8.3×**）、**`lru_hit_avg = 0.0289 ms/卡`**（28.9 µs）；原生 Rust 双题材端到端实图验证通过（`benchmarks/rust_primitives_live_proof/rust_native_4primitives_proof.png`：海岛 6 卡随形 `6/6` 零回退 `225.5 ms`、修仙 6 态技能卷轴 `91.3 ms`）；`cases/001`/`004`/`005` 零回归全 `100/100`。
  - `.agents/skills/game-ui-design/SKILL.md` 已正式升级定稿为 v5 混合架构规范（160 行）。
- **Case `005_tiki_sandstone_island_ui` 热带砂岩海岛探险 UI 六界面商业完整套件（零重编译归档 + Release 实机 MCP 验收通过）**：
  - 完整交付 **01 主界面 HUD / 02 探险背包 / 03 卷轴系统设置 / 04 海岛商店 / 05 七日每日奖励 / 06 关卡星级结算** 共 **6 屏 `1280×720`**（46 个 CraftSVG 参数化皮肤 `46/46 PASS` + 20 件 W3C 去白边三底 QA 手绘素材 + 2 张珊瑚海湾日景/暗晕视口）。
  - 全 6 屏原生 Rust `craft-studio.exe ui compile` 均 **`100/100`、`0` 重叠、WCAG `7.65–8.94:1` ALL PASS**、9-Slice **`0px` 角误差**（通用压测板 WCAG `5.05:1` PASS）；经 `photocraft-cli` 装配 **6 份真 7 层 `.psd`**（`tiki_island_{hud,backpack,settings,shop,reward,victory}_7layers.psd`）与 `3×2` 商业总览板 `tiki_island_6screens_showcase.png`，已登记至 `cases/index.json` 与 `cases/README.md` 并经新版 Release `photocraft.exe` MCP `studio_case_open` 实时上屏目检确认。
- **跨题材 4 原语复用实证 `benchmarks/cross_genre_primitives_v1/`（晴日海岛 × 沙雕漫画修仙，零分支引擎验证通过）**：
  - 同一份零题材分支的 4 原语原型引擎（`universal_craft_primitives.py`）同时驱动 Genre 1（晴日海岛水彩木纹）与 Genre 2（`cases/003` 沙雕漫画修仙粗黑墨线暗黑底）：`C1`（`FixedCircle` 发光技能球 + 3-Slice 齐高朱红卷轴 + 灵剑/白祥云首尾锚点 + 动态键帽/消耗）全过 `6/8/10` 技能位、`Q↔F` 互换及 5 交互态（Hover/Pressed/Cooldown `3.2s`/Focus），`resvg 0.48.1` 1x 重烘实测 `79.3 ms`。
  - `C2` 极限压测：同一 `ConstrainedDieCut` 两段式 EDT 算法在不改参数下通过 6 种极端漫画异形图（18 角熊猫皇冠、细长斜飞剑、Z 形尖刺闪电、复合 `Q` 键帽技能球、锦囊、红心）× 2/4 字标签共 `12/12` 卡 **`0` 回退**（最小腰宽比 `0.871`、文字安全区 `100%`），并发现 4 字宽卡配窄图标需加 `upper_min_width_ratio` 保护；已输出 Rust 内核固化 RFC（`cross_genre_and_rust_kernel_rfc.md`）待用户拍板实施。
- **Case `004_cozy_island_life_ui` 全界面 V3.1 统一实装（全 5 大 HUD 模块 + 21 枚弹窗手绘图标联动升级，零重编译热载验收通过）**：
  - 批量生成并完成 20 枚新 HUD 手绘素材（9 快捷栏道具 + 6 HUD 微标 + 5 棕榈/扫浪/贝壳海星/射线饰件）W3C 白底边缘去污染与三底照妖镜 QA（零白边/零暗边/梯子孔洞透底）；全 5 大 HUD 模块统一接入 2.5D 焦糖下厚边、接触 AO、3-Slice 齐高双卷浪夹心层与粗圆体。
  - 全 5 屏重编维持 **`100/100`、`0` 重叠、WCAG PASS**，已同步重装 `cozy_island_hud_7layers.psd` / `cozy_island_backpack_7layers.psd` / `full_hud_before_vs_after_v3_1.png` / `cozy_island_theme_showcase.png`，并经 MCP 热载至桌面 `photocraft.exe` 目视确认（`live_photocraft_full_hud_v3_1.png`，37 个独立可编辑节点）。
- **单 UI 精致度受控消融与 V3.1 实机接入 `benchmarks/single_ui_craft_v1/` & `cases/004_cozy_island_life_ui`（零生产 Rust 代码改动）**：
  - 按联合定案完成 `V0 → V1 → V2 / V2-Retuned（公平重调手绘曲线）→ V3 / V3.1` 消融与 7 项动态编辑压力测试（`36/36` 卡 `0` 回退、最小腰宽比 `0.913`、标签安全区 `100%`）；AI 预筛 1:1 盲评排序 `V3 (8.30, 2/2 AI YES) > V2 (7.50, 2/2 BORDERLINE) > V1 (6.10) > V0 (3.55, 2/2 NO)`（真人 5 人盲评与游戏内点击/焦点/换位实机交互待检）。
  - 完成 **V3.1 四项精修**（缩小 `!` 徽章消切线、按 `131/249` 自然茎高收齐 3-Slice 浪带消右端平直青边、标签基线上提 `+2.2px`、齿轮圆顶 + 余弦肩桥消 4 字腰侧折点），已将 V3.1 3 层夹心 6 宫导航栏零重编译接入 `01_cozy_island_hud`（全 5 屏 `100/100`、`0` 重叠、WCAG `10.93:1`）并经 MCP 实机热载上屏截图验收（`live_photocraft_v3_1_dock_hud.png`），同步产出新版真人 5 人盲评 1:1 面板 `human_blind_eval_board_v3_1_1x.png`。
- **Case `004_cozy_island_life_ui` 晴日海岛木纹底图升级（零重编译热更新，实机 MCP 验收通过）**：
  - 新增/升级 7 个参数化海岛木纹 SVG 皮肤（全部通过 `craft-studio svg validate` 0 警告且 `< 16 KiB`）：海岛栈道木纹底图 `island_wood_backdrop.svg`（非重复有机木结 + 交错拼缝木钉 + 海岸日光洗光）、弹窗杉木外框+浅枫木板底纹 `cream_modal_frame.svg`、暖蜂蜜木凹槽卡 `wood_recessed_card.svg`、浅桦木内容卡 `wood_section_card.svg` 及 3 个 HUD 木纹胶囊/快捷栏/气泡皮肤。
  - 全 5 屏（`01_cozy_island_hud`..`05_island_settings`）重编均 **`100/100`**、0 重叠、WCAG 全达标（HUD `10.36:1`、弹窗 `5.02:1`），同步更新 `cozy_island_hud_7layers.psd`、`cozy_island_backpack_7layers.psd`、`cozy_island_theme_showcase.png`，并已通过 MCP 实时热载至桌面 `photocraft.exe`（归档 `live_photocraft_woodgrain_hud.png` 与 `live_photocraft_woodgrain_backpack.png`）。
- **双模态模块化 SVG 皮肤引擎 v4（原型验证 + Phase 1 + Phase 2 全部通过）**：
  - **原型验证 #1（`resvg 0.48` vs Chrome `render_v3.png`）**：Global SSIM **`0.98842`**、Patch-16 SSIM **`0.98890`**、MAE `1.841/255`，`<feDropShadow>` 与中文字体原生完美支持，全图 `116.7 ms` / 单模块 `35.97 ms`（零 Chrome 依赖）。
  - **Rust 内核 & CLI**：`cargo test --workspace`（**41/41 PASS**，含 `craft-ui-composer` 25/25）、`cargo clippy --workspace --all-targets -- -D warnings`（**0 警告**）、`cargo build --release -p craft-studio-cli`（退出码 `0`）；旧案例 `cases/001` 与 `cases/003` 共 5 屏 0 回归。
  - **PhotoCraft 桌面端 v4 编译与实机上线**：`cargo check -j 2 -p photocraft -p photocraft-cli`（0 警告）、`ui_studio`（**10/10**）、`studio_project`（**2/2**）、`xtask layers`（28 crates OK）、`xtask panel-commands`（0 违规）、`cargo build -j 2 -p photocraft`（退出码 `0`）。
  - **Python SVG 管线单测**：`python -m unittest discover -s design_engine -v`（**16/16 PASS**，含模块化 5 部件合装、SSIM 计算、Mode 1→Mode 2 自动收割）。
  - **Case `004_cozy_island_life_ui` v4 实机验收**：Mode 1 拆层生成 5 层智能对象 PSD（`island_hud_svg_5layers.psd`）；Mode 2 全 5 屏（`01_cozy_island_hud`..`05_island_settings`）均 **`100/100`**、0 重叠、WCAG 全通过（HUD `10.36:1`、弹窗 `5.02:1`），`01_cozy_island_hud` 视觉还原度从旧 SDF ~45% 跃升至 **90% 级**并已通过原生 MCP 实机推送上屏截图确认。
  - **T1~T6 全矩阵实渲染（18 组 = 6 类型 × 默认/第二宽高比/压力态，54 张 Rust 实图）**：18/18 内容守恒 **100.0%**（0 缺项、0 禁改违规）、**0 硬几何错误**、**0 返修触发**、T1~T5 Rust Lint **100/100**、T6 极简无框表单 **92/100**、全部 `structurally_distinct=True`。
  - **全新零记忆独立换序盲评（旧系统 vs v3.1 新引擎，12 张匿名板，6/6 换序 100% 一致）**：新引擎总胜率 **`83.3% (10/12)`**（越过 `>= 70%` 验收门，均分 **`8.03` vs `5.57`**）——在 **T2（清爽 Q 版背包 `8.6 vs 6.8`）、T3（温暖手账 `7.6 vs 6.8`）、T4（竞技 HUD `8.2 vs 4.0`）、T5（AI 编曲工作台 `8.8 vs 4.2`）、T6（极简扁平表单 `8.8 vs 4.6`）** 5 大场景 100% 胜出；在 **T1（沙雕漫画技能配置 `6.2 vs 7.0`）** 较 V1 的 `5.4` 大幅缩小与手工精调 Case 003 的差距（详情见 `benchmarks/agent_ui_v1/results/blind_eval_v3_1_report.json`）。
  - **v3.1 桌面端实机 MCP 实时推送与截图验收（`127.0.0.1:27878`）**：已将 **T4 竞技 HUD**（`MiniRadar` + `HeroStat` + 10 段进度条，100/100）、**T5 AI 编曲 DAW**（`TimelineTrack` 标尺/播放头/MIDI + `EqCurve`，100/100）、**T6 极简扁平设置**（无框左对齐导航 + 扁平控件，92/100）与 **T1 沙雕漫画技能配置**（17 张实时 AssetKit PNG 贴图，100/100）依次通过 `ui_studio_load` 实时注入新版 `photocraft.exe` 并经 `ui_screenshot` 目视确认（归档于 `benchmarks/agent_ui_v1/results/live_mcp_showcase/`）。
- **原生 Antigravity MCP 直连实测通过（`127.0.0.1:27878`）**：通过内置 `photocraft` MCP 服务直接调用 `studio_status`、`studio_switch`、`ui_studio_load`、`studio_cases_list`、`studio_case_open`、`doc_open` 与 `ui_screenshot` 均已验证通过。
- **独立 Python E2E 联调（`verify_live_mcp_e2e.py` / `verify_zero_arg_mcp.py`，退出码 `0`）**：39 个 MCP 工具全量 `tools/list` 就绪，`material_set_params` 实时改 `moss_amount=0.72`（`EvalCache` 命中 `170/198`，耗时 `216.5ms`）。
- **永久案例库实测验收（零重编译热扫即用）**：`cases/001_tropical_island_ui`、`cases/002_stylized_flagstone_path`、`cases/003_comic_xianxia_hud`、`cases/004_cozy_island_life_ui`（晴日海岛物语 UI 主题全套：23 枚透明 RGBA 饰件/物品切片 + 5 屏可编辑 UI 全部 `100/100` WCAG PASS + 3 构图候选全 `100/100` + `0px` 9-Slice 误差 + 7 层实机 HUD PSD & 7 层背包 PSD，已零重编译热扫并通过原生 MCP 实机上屏截图验收）。

## 已知问题与未验证项
- **T1 沙雕漫画技能配置仍有冲刺空间（盲评 `6.2 vs 7.0`）**：独立评委指出 T1 弹窗在 1280×720 画布中暗色外留白略大、顶部胶囊与操作提示字号可更大，且修为 `0/100` 进度条存在最小可见填充条。
- **少量精细微件待按需增强**：T4 竞技 HUD 弹药卡左侧可补弹匣格/屏幕中心准星、T5 轨头 M/S 按钮对比度与轨道电平表可继续拔高。
- **PhotoCraft 全 LTO Release 包与 Git 提交**：暂未执行 Release 打包与分支提交。

## 下一步
1. 当前桌面已运行 **正式 Release 版 `photocraft.exe`** 并实时展示 **Case `009_peach_island_storybook_ui`（`02_xiaotao_heart_chat` 与小桃谈心重制版）**，可在顶栏「案例库」一键切换 `01_sunny_island_journal` / `02_xiaotao_heart_chat` 二次编辑，或直接将 `cases/009_peach_island_storybook_ui/godot_pack/` 拖入 Godot 4 工程使用。
2. 如需将本轮新增的 `SKILL.md` / `AGENT_MANUAL.md` / Case `009` 与 `craft-matgraph` v2 同步推送至私有远端仓库 `https://github.com/koerye/photocraft-workshop`，告知即可一键增量同步。
3. 游戏内实机交互冒烟（如在 Godot 4 中挂载 `godot_stylebox_manifest.json` 的 `StyleBoxTexture` 实测点击/滚动/打字输入与动画缓动）可在客户端项目打开后直接接入。
