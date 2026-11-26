# 游戏 UI 感知配色智能引擎（M1 + V3a/V3b + M2）落地与实测验收报告

> 对应拍板规范：[game_ui_color_ablation_m1_gpt_decision.md](file:///C:/Users/ronal/.gemini/antigravity/brain/31c66ea5-2c56-40cb-b431-b77d6f55aff2/game_ui_color_ablation_m1_gpt_decision.md)
> 执行状态：**全部交付物已落地编译、单测、Clippy、双倍率实图、旧档零回归、4 题材与留出字号/字体矩阵、以及 Case 009 正式升级与 PhotoCraft 实机上屏验收通过。**

---

## 1. Rust 引擎与 CLI 落地清单（零 Unsafe / 零 Unwrap / 0 Clippy 警告）

- **新增核心模块**：[color_intel.rs](file:///e:/YYeGame/Github/PhotoCraft/craft-studio/crates/craft-ui-composer/src/color_intel.rs)（`#![forbid(unsafe_code)]`、`unwrap/expect/panic = deny`）
- **版本化隔离与单一真源**：
  - [style_dna.rs](file:///e:/YYeGame/Github/PhotoCraft/craft-studio/crates/craft-ui-composer/src/style_dna.rs)：`VisualHierarchyRules` 新增 `color_policy_version: u8`（默认 `0` 严格保留旧归档行为；`2` 启用新管线）、`luminance_key: Option<LuminanceKey>`、`shadow_material: Option<MaterialShadowProfile>`。
  - [layout.rs](file:///e:/YYeGame/Github/PhotoCraft/craft-studio/crates/craft-ui-composer/src/layout.rs)、[baker.rs](file:///e:/YYeGame/Github/PhotoCraft/craft-studio/crates/craft-ui-composer/src/baker.rs)、[linter.rs](file:///e:/YYeGame/Github/PhotoCraft/craft-studio/crates/craft-ui-composer/src/linter.rs)：`v2` 路径全部共享同一个 `ResolvedControlStyle`（含 `fill_top/mid/bot`、`thick_lip`、`text_fg`、`text_stroke`、`fallback_dark_ink`、`policy_branch`），`ContrastCheck` 如实分开记录纯实色 `ratio` 与 `stroke_contrast_ratio`，并接入 3 条感知配色护栏（阅读面层级、可见 UI 彩度预算、主操作焦距）。
  - [color_cli.rs](file:///e:/YYeGame/Github/PhotoCraft/craft-studio/apps/craft-studio-cli/src/color_cli.rs)：新增 4 条确定性 CLI：`craft-studio color {shade, inspect-glyph, extract, synthesize}`。
- **工程门禁实证**：
  - `cargo test --workspace`：**57/57 PASS**（含 7 条 `color_intel` 专项单测，覆盖 OKLCH 往返、金黄不发橄榄、Hybrid V1/V2 路由、8 连通未覆盖描边缺口拒绝“仅看最暗峰值”、以及 `v0` vs `v2` 隔离）。
  - `cargo clippy --workspace --all-targets -- -D warnings`：**0 警告**；`cargo build --release -p craft-studio-cli`：**exit 0**。

---

## 2. M1 同底严格复测 + 3 态进度条 + 旧档零回归

> 实测脚本：[run_m1_v3_verification.py](file:///e:/YYeGame/Github/PhotoCraft/benchmarks/ui_color_ablation_v1/run_m1_v3_verification.py) | 完整遥测：[m1_v3_verification_telemetry.json](file:///C:/Users/ronal/.gemini/antigravity/brain/31c66ea5-2c56-40cb-b431-b77d6f55aff2/m1_v3_verification_telemetry.json)

### 2.1 同无字底图严格消融（`1×` 真实设备尺度，Rust `color inspect-glyph` 实测）

已修正此前 `checklist_green_13px` 与 `progress_cross_color` 的底图色差，并同步修正 `2×2` 全屏图说明（V1 标题实色中位 `5.22:1` / 最严 `4.85:1`，不再标注 `>= 6.2:1`：[ablation_v0_v1_v2_ref_2x2.png](file:///C:/Users/ronal/.gemini/antigravity/brain/31c66ea5-2c56-40cb-b431-b77d6f55aff2/ablation_v0_v1_v2_ref_2x2.png)）：

| 控件（`1×` 同无字底图） | V1 净深墨 `p10 / med` | V1 `Open%` | V1 `SolidPass` | V2 描边白 `solid p10` | V2 有效覆盖% / 最长缺口 | V2 描边 `p10` | V2 `Open%` |
|---|---:|---:|:---:|---:|---:|---:|---:|
| `checklist_green_13px` (`✓ 已完成`) | **7.79 / 8.19** | **41.9%** | PASS | 1.58 | 68.9% / 16 px | 2.51 | 17.2% |
| `checklist_blue_13px` (`进行中`) | **7.51 / 8.16** | **33.2%** | PASS | 1.78 | 66.2% / 7 px | 2.53 | **6.9%** |
| `Progress 0.12` (填色未触及文字) | **5.05** (`min 5.04`, `lowRun=0px`) | **48.6%** | PASS | 1.34 | 79.4% / 9 px | — | 20.4% |
| `Progress 0.50` (边界横跨 `1`) | **7.75** (`min 5.05`, `lowRun=0px`) | **49.5%** | PASS | 1.29 | 80.2% / 10 px | — | 19.9% |
| `Progress 0.92` (全在绿条内) | **7.75** (`min 7.48`, `lowRun=0px`) | **50.7%** | PASS | 1.27 | 78.4% / 8 px | — | 21.5% |
| `active_tab_19px` (`全部 4`, `1×` vs `2×`) | 6.86 / 7.88 | 45.7% | PASS | 2.00 | `1×`: 71.3% / 16px (`2×`: **97.8% / 1px**) | `1×`: 2.48 (`2×`: **5.90**) | 22.2% |
| `title_plaque_30px` (`1×` vs `2×`) | 4.85 / 5.22 | 46.5% | PASS | 2.81 | `1×`: **94.9% / 7px** (`2×`: **98.5% / 5px**) | `1×`: **5.25** (`2×`: **10.93**) | 16.8% |

> **关键发现**：`active_tab_19px` 在 `2×` 下覆盖 `97.8% / gap=1px / p10=5.90`，但在 `1×` 下因外露描边仅 `0.86px` 抗锯齿混色降至 `71.3% / p10=2.48`，用数据直接印证了 **「2× 栅格不可替代 1× 设备字形审查」**；同时 `13px` 胶囊与 3 态进度条在同底 `1×` 下 V1 净深墨全项 `0px` 低对比连续段且内空隙达 V2 的 `2.4×–4.8×`！

![M1 Same-BG 3-State Progress 1x](C:/Users/ronal/.gemini/antigravity/brain/31c66ea5-2c56-40cb-b431-b77d6f55aff2/m1_same_bg_3state_progress_1x.png)

### 2.2 旧档零回归实测（`cases/005_tiki_sandstone_island_ui/screens/02_island_backpack`，`color_policy_version: 0`）

- 同机同 Release `craft-studio.exe` 重编：`overall_score = 100/100`、`sibling_overlaps = 0`、`wcag_min_ratio = 7.652:1`（与归档完全一致）、`color_guardrails = null`。
- **7 图层逐层像素比对**：`01_drop_shadow`、`02_base_surface`、`03_micro_texture`、`04_bevel_lighting`、`06_components_overlay`、`07_typography` **6/7 图层 `MAE = 0.00000, Max = 0.0` 逐像素位等价**（`05_ornaments` `MAE = 1.737` 仅源于此前 `asset_kit.rs` 的 Lanczos3 清晰度升级，零配色回归）。

---

## 3. 分步 V3 验证：冻结 Hybrid → `V3a`（OKLCH 厚边）→ `V3b`（+ 自适应遮罩）

### 3.1 `V3a`（仅替换 Rust `shade_oklch` 厚边与渐变，遮罩不变）

| 控件材质 | 面色 Face | OKLCH 高光 Hi | OKLCH 下部 Lo | OKLCH 厚边 Lip | `ΔH`（色相偏移） | `C_req → C_mapped` (Clipped) | Hover / Pressed |
|---|---|---|---|---|---:|---|---|
| `wood_board` (`wood-cedar`) | `#E29B58` | `#FCB874` | `#C87A3B` | **`#AE5620`** | **`-14.66°`**（暖肉桂红） | `0.1319 → 0.1319` (`false`) | `#F3AD6A` / `#CD8141` |
| `wood_plaque` (`wood-cedar`) | `#E19A55` | `#FBB771` | `#C77938` | **`#AD541C`** | **`-14.64°`** | `0.1333 → 0.1333` (`false`) | `#F2AC67` / `#CC803E` |
| `cta_gold` (`candy-enamel`) | `#FCD54A` | `#FFF4D1` | `#E3B300` | **`#C59100`** | **`-10.03°`**（暖琥珀，零橄榄泥） | `0.1717 → 0.1415` (`true`) | `#FFEAA4` / `#E7BA1B` |
| `cta_teal` (`candy-enamel`) | `#16C1D6` | `#4BDDEE` | `#00A0B8` | **`#007E9A`** | **`+11.66°`**（宝蓝海青） | `0.1406 → 0.1003` (`true`) | `#3CD3E6` / `#00A7BE` |
| `badge_green` (`candy-enamel`) | `#7ED04C` | `#A1EB65` | `#53B32E` | **`#00961E`** | **`+8.52°`**（翠叶绿） | `0.1999 → 0.1885` (`true`) | `#93E25D` / `#5EB934` |

![V3a OKLCH Thick Lips Zoom Compare](C:/Users/ronal/.gemini/antigravity/brain/31c66ea5-2c56-40cb-b431-b77d6f55aff2/m1_v3a_oklch_lips_zoom_compare.png)

### 3.2 `V3b`（在 `V3a` 上仅替换 `HighKeySunlit` 自适应海岸薄纱遮罩）

- 弹窗外围可见背景环亮度分位数对比：
  - 旧暗色黑灰遮罩（Screen 02 原基线）：`p10 = 0.1632` / `p50 = 0.3341` / `p90 = 0.5638` / `mean = 0.3563`（阴沉灰暗）
  - **`V3b` 日光柔焦海岸薄纱**（`2.2px` 景深柔焦 + `16%` 暖奶油薄雾 `#FFF8E8`）：`p10 = 0.3381` / **`p50 = 0.5373`** / `p90 = 0.8167` / `mean = 0.5665`（亮度恢复 `+0.21` 且杂乱棕榈叶被柔焦收稳，双屏统一保持明媚日光氛围，全部 `100/100` Lint、`0` 重叠、`color_guardrails` 全通过）。

![Staged Hybrid V3a V3b Both Screens 1x](C:/Users/ronal/.gemini/antigravity/brain/31c66ea5-2c56-40cb-b431-b77d6f55aff2/m1_staged_hybrid_v3a_v3b_both_screens.png)

---

## 4. 第二里程碑：4 题材 A/B/C/D 验证 + `16–17px` 留出字体矩阵

> 实测脚本：[run_m2_4genres_verification.py](file:///e:/YYeGame/Github/PhotoCraft/benchmarks/ui_color_ablation_v2/run_m2_4genres_verification.py) | 完整遥测：[m2_verification_telemetry.json](file:///C:/Users/ronal/.gemini/antigravity/brain/31c66ea5-2c56-40cb-b431-b77d6f55aff2/m2_verification_telemetry.json)

### 4.1 角色解耦 OKLab 参考图取色（混合语义区域 vs 纯 Rust 回退）

| 题材参考图 | 目标架构 | 混合语义区域模式 | 纯 Rust 回退模式 | 回退角色错配诊断 |
|---|---|---|---|---|
| **A. 科幻机甲手游** | `SplitChiaroscuro` | **OK** (`0%` 低置信，锚点 `#455388` / 舞台 `#B1BADC` / 主按钮 `#FBBF3C`) | OK（`80%` 低置信） | 错把紫色稀有度卡当锚点 `#996CCE` 与主按钮 `#BB6CEB`，漏掉金色 CTA |
| **B. 丛林卡牌 SAP·NIKA** | `SplitChiaroscuro` | **OK** (`0%` 低置信，深丛林 `#111511` / 羊皮舞台 `#F0C170`) | OK（`80%` 低置信） | **Stage 与 Anchor 互换**（木框成 `#623E20` 舞台，羊皮成 `#C99A56` 锚点） |
| **C. 马戏团派对（3 窗）** | `SplitChiaroscuro` | **OK**（完整提取红顶锚点 `#C65043` 与紫/红/奶油 3 变奏） | OK（`80%` 低置信） | 锚点误取深绿暗角 `#1E2923` |
| **D. 晴日海岛手账** | `HighKeySunlit` | **OK**（精确分离杉木 `#BC753D` / 羊皮 `#FBF4E8` / 金 `#FCD44E` / 青 `#0EBACF` / 绿 `#6BB13F`） | OK（`80%` 低置信） | 锚点错取羊皮 `#EFE9DA`，主按钮错取杉木 `#D9894D` |

> **实证结论**：混合语义区域命中 **`4/4`、`0%` 低置信、`0` 角色错配**；纯 Rust 无语义回退存在 **`80%` 低置信与 `3/4` 题材关键角色错配**，证实「Agent 判语义区域 + Rust 做确定性 OKLab 聚类/合成」是不可省略的分工。

### 4.2 确定性 OKLCH 调色板合成 + 原生 Rust `v2` 引擎渲染（4 题材含马戏团 3 窗变奏）

- **A（科幻机甲）**：`100/100` Lint、`WCAG PASS (5.58:1)`、`0` 护栏告警 — 深蓝锚框 `#1C479B` + 浅薰衣草背包舞台 `#D1E1F6` + 亮金主按钮 `#F8C42E` + 4 级稀有度清晰分层。
- **B（丛林卡牌 SAP·NIKA）**：`100/100` Lint、`WCAG PASS (5.21:1)`、`0` 护栏告警 — 深暗丛林背景 `#171A14` 与明亮羊皮阅读面 `#EFE0BC` 和谐并存。
- **C（马戏团派对 3 窗变奏）**：同一份 `ColorIntentSpec` 一次生成并渲染 **Rules 丝绒紫 `#592D9D`（`WCAG 7.46:1 PASS`）**、**Gear 丝绒红 `#940018`（`WCAG 7.51:1 PASS`）** 与 **Settings 奶油 `#F5E6C9`（`100/100, WCAG 6.77:1 PASS`）**，三窗共享墨色、状态绿与交互糖果色。
- **D（晴日海岛手账）**：`100/100` Lint、`WCAG PASS (6.78:1)`、`0` 护栏告警 — 全屏日光高调还原，零压暗。

![M2 4-Genre ABCD Proof Board](C:/Users/ronal/.gemini/antigravity/brain/31c66ea5-2c56-40cb-b431-b77d6f55aff2/m2_4genres_abcd_proof_board.png)

### 4.3 留出实测矩阵：`13 / 15 / 16 / 17 / 19 / 22 px` 密集汉字（`锻造魔导装备`）× 3 字体（`1×`）

| 字号 (`1×`) | 微软雅黑粗 V1 `Open%` / V2 `Open%` | 幼圆 (YouYuan) V1 `Open%` / V2 `Open%` | 华文琥珀 (STHupo) V1 `Open%` / V2 `Open%` | 实测结论 |
|---:|---:|---:|---:|---|
| `13 px` | 19.4% / 1.5% | 38.8% / 5.1% | 12.8% / 1.3% | **全字体必用 V1 净深墨** |
| `15 px` | 18.0% / 0.9% | 45.1% / 7.0% | 15.0% / 1.7% | **全字体必用 V1 净深墨** |
| **`16 px`** | **17.8% / 1.4%** | **47.5% / 8.8%** | **16.5% / 2.5%** | **密集汉字三字体描边仍粘连 → 维持 V1 净深墨** |
| **`17 px`** | **19.2% / 0.9%** | **48.2% / 7.4%** | **16.8% / 2.3%** | **密集汉字三字体描边仍粘连 → 维持 V1 净深墨** |
| `19 px` | 23.3% / 1.2% (`cov 71%`) | 52.5% / 8.5% | 18.6% / 2.4% (`gap 54px`) | 短词（如 `全部 4`）可谨慎启用 V2，高密长词及粗体 `STHupo` 仍建议 V1 |
| `22 px` | 28.1% / 2.9% (`cov 88.2%`) | 54.4% / 11.1% (`cov 84.9%`) | 21.2% / 3.3% (`cov 70.4%`) | `YaHei`/`YouYuan` 描边开始通透；`STHupo` 宜 `>= 24px` 标题再用描边 |

> **关键结论**：实测数据完全证实了先前“**绝不把 `16 px` 冻结为全局描边分界**”的拍板——是否启用描边必须由 **字体字重 × 笔画密度 × 设备倍率** 共同决定，并以 `craft-studio color inspect-glyph` 在 `1×` 下的真实像素检查作为唯一准入依据！

![M2 Holdout 16-17px Alt Font 1x](C:/Users/ronal/.gemini/antigravity/brain/31c66ea5-2c56-40cb-b431-b77d6f55aff2/m2_holdout_16_17px_alt_font_1x.png)

---

## 5. Case 009 正式升级（`V3b`）与 PhotoCraft 实机热载验收

- [cases/009_peach_island_storybook_ui](file:///e:/YYeGame/Github/PhotoCraft/cases/009_peach_island_storybook_ui) 已全量升级为 **`color_policy_version: 2` + Hybrid `V1+V2` + `V3a` OKLCH 厚边 + `V3b` 日光柔焦海岸薄纱**：
  - 32/32 参数化 CraftSVG 皮肤 0 警告验证通过；
  - 双屏 2K `2560×1440` 重烘均为 **`100/100` Lint、0 重叠、WCAG `6.08:1` / `6.77:1` PASS**；
  - 通用压测板（原生 Rust `v2`）**`WCAG PASS: MIN 4.81:1`、`9-Slice 0px`**；
  - 重装 2 份 2K 真 7 层 `.psd`（`8.8 MiB` / `8.9 MiB`）与 29 套 `@2x` Godot 4 无字皮肤；
  - 已通过 MCP `studio_case_open` 实时热载至桌面 `photocraft.exe` 并完成双屏原生全分辨率截屏目检。

````carousel
![Case 009 V3b 双屏商业总览](C:/Users/ronal/.gemini/antigravity/brain/31c66ea5-2c56-40cb-b431-b77d6f55aff2/case009_v3b_2screens_showcase.png)
<!-- slide -->
![Case 009 V3b 实机 PhotoCraft Screen 01](C:/Users/ronal/.gemini/antigravity/brain/31c66ea5-2c56-40cb-b431-b77d6f55aff2/live_photocraft_case009_v3b_01_journal.png)
<!-- slide -->
![Case 009 V3b 实机 PhotoCraft Screen 02](C:/Users/ronal/.gemini/antigravity/brain/31c66ea5-2c56-40cb-b431-b77d6f55aff2/live_photocraft_case009_v3b_02_chat.png)
<!-- slide -->
![Case 009 V3b 原生 Rust v2 压测板](C:/Users/ronal/.gemini/antigravity/brain/31c66ea5-2c56-40cb-b431-b77d6f55aff2/case009_v3b_stress_sheet.png)
````

---

## 6. 真实 `1×` 屏 19–20px 最小描边外露宽度标定 & 短时人工盲测阅读卡（新增，待 GPT 复核）

> 实测脚本：[run_1x_19_20px_stroke_calibration.py](file:///e:/YYeGame/Github/PhotoCraft/benchmarks/ui_color_ablation_v2/run_1x_19_20px_stroke_calibration.py) | 完整遥测与盲测答案表：[m2_1x_19_20px_stroke_calibration.json](file:///C:/Users/ronal/.gemini/antigravity/brain/31c66ea5-2c56-40cb-b431-b77d6f55aff2/m2_1x_19_20px_stroke_calibration.json)

针对 `1×` 真实设备尺度（不靠 `2×` 缩放），在 `SVG paint-order="stroke fill"` 下严格扫描 **有效外露描边宽度 `outer_stroke_px ∈ {0.00 (V1 净深墨), 0.85, 1.15, 1.45, 1.80, 2.20} px`**（居中 `stroke-width = 2 × outer_stroke_px`），覆盖 3 种字重（细圆体 `YouYuan`、UI 粗体 `Microsoft YaHei Bold`、超粗卡通体 `STHupo`）与 2 类文本密度（短词 `取消追踪`/`全部 4`/`海岛委托` vs 高密词 `锻造魔导`）：

| 测试组（`1×` 真实像素） | `0.85 px`（旧细描边） | **`1.15 px`（相变拐点）** | `1.45 px` | `1.80–2.20 px` | 标定最小有效 `outer_stroke_px` 与建议 |
|---|---|---|---|---|---|
| `YaHei Bold · 19px 页签 (全部 4)` | cov 73% / p10 2.9 / gap 15 | **cov 93% / p10 5.7 / gap 7 / Open 21%** | cov 94% / p10 5.8 / Open 19% | cov 94% / Open 14–16% | **`1.15–1.35 px`**（`SVG stroke-width 2.3–2.7px`），严禁 `< 1.0 px` |
| `YaHei Bold · 20px 青色按钮 (取消追踪)` | cov 74% / p10 2.9 / gap 18 | **cov 92% / p10 5.8 / gap 8** | cov 93% / p10 5.8 / gap 8 | cov 93% / Open 0–1% | **`1.15–1.35 px`**（超过 `1.45 px` 无覆盖收益且压扁字内空隙） |
| `YaHei Bold · 20px 杉木牌 (海岛委托)` | cov 80% / p10 3.1 / gap 12 | **cov 93% / p10 6.5 / gap 8** | cov 94% / p10 6.5 / gap 8 | cov 94% / Open 0–1% | **`1.15–1.35 px`** |
| `YaHei Bold · 20px 高密词 (锻造魔导)` | cov 74% / p10 2.9 / gap 16 | **cov 91% / p10 4.4 / gap 10** | cov 91% / p10 5.8 / gap 10 | cov 93% / Open 0% | 可选 `1.15–1.45 px`，但字内空隙仅 `1%–4%`，高密词优先 V1 净深墨 |
| `YouYuan Thin · 20px 短词 (取消追踪)` | cov 58% / p10 2.9 | cov 82% / p10 2.9 | cov 84% / p10 2.9 | `2.20 px` 才达 cov 90% / p10 5.8（Open 仅 2%） | **细体 `19–20px` 不宜描边 → 默认 V1 净深墨**（`p10 = 6.17`, `Open = 56.7%`） |
| `STHupo Heavy · 20px 短词 (取消追踪)` | cov 52% / gap 30 | cov 65% / gap 24 | cov 67% / gap 24 | cov 67% / gap 24 / Open 0% | **超粗展示体 `19–20px` 不可描边 → V1 净深墨或 `≥ 24–30px` 大标题再描边** |

> **标定规律**：在 `1×` 设备尺度下，**`outer_stroke_px = 1.0–1.15 px` 是抗锯齿能否形成完整暗环的陡峭相变阈值**——`0.85 px` 因单像素亚像素混色全员失败（`p10 ≈ 2.9`），而 `Microsoft YaHei Bold` 升至 **`1.15 px`（SVG `2.30 px`）**即跃升至 `cov 92%–93%、p10 5.7–6.5`；相反，细体（`YouYuan`）与超粗体（`STHupo`）在 `19–20px (1×)` 下描边均不划算，应回退 V1 净深墨。

![1x 19-20px Outer-Stroke Calibration Matrix](C:/Users/ronal/.gemini/antigravity/brain/31c66ea5-2c56-40cb-b431-b77d6f55aff2/m2_1x_19_20px_outer_stroke_calibration.png)

### 真 `1×` 像素不缩放短时人工盲测阅读卡（A–F 随机盲码，可直接 100% 原始尺寸肉眼对比，答案见 JSON `blind_card_answer_key`）

![TRUE 1x Blind Human Short-Reading Card](C:/Users/ronal/.gemini/antigravity/brain/31c66ea5-2c56-40cb-b431-b77d6f55aff2/m2_1x_human_short_reading_blind_card.png)

---

## 7. PhotoCraft 风格 DNA 检查器接入（不触碰在用 `.exe`）

- 已在 [inspector.rs](file:///e:/YYeGame/Github/PhotoCraft/photocraft/crates/ui-egui/src/ui_studio/inspector.rs) 的「风格 DNA」页签顶部新增 **`感知配色智能 (Color Intelligence v2)`** 折叠面板，原生暴露三项核心控件并实时显示 `evaluate_color_guardrails` 状态：
  1. **配色策略版本**（`v0 旧版兼容` / `v2 感知抗压暗 Hybrid OKLCH`）
  2. **明度架构**（`自动推断` / `HighKeySunlit` / `SplitChiaroscuro` / `LowKeyLuminous`）
  3. **材质阴影曲线**（`自动推断` / `WoodCedar` / `CandyEnamel` / `ParchmentPaper` / `CyberMetal` / `GemGloss`）
- 严格遵循「其他 Agent 正在使用 `.exe`，暂不重打包」要求，仅执行无链接/无覆盖检查与单测（`cargo check -p photocraft-ui-egui -p photocraft`、`cargo test --lib ui_studio`、`xtask layers / panel-commands / i18n-report`），未覆盖或重启运行中的 `photocraft.exe`。

## 8. 供 GPT 复核的重点清单
1. 核对第 2.1 节同底 `1×` 复测与 `0.12 / 0.50 / 0.92` 3 态进度条遥测（`m1_v3_verification_telemetry.json`）。
2. 核对第 3 节分步 `V3a`（OKLCH 厚边色相偏转与色域压缩表）与 `V3b`（外圈背景 `p10/p50/p90` 提升）的独立归因。
3. 核对第 4.3 节 `13–22px × 3 字体` 留出矩阵与第 6 节 `19–20px` **`outer_stroke_px = 1.15–1.35 px`** 相变拐点，确认是否可据此将 `resolve_control_style_v2` 的 `1×` 描边下限收敛至 `outer_stroke_px >= 1.15 px`（中等粗体短词限定，细体/超粗体默认回退 V1 深墨）。

