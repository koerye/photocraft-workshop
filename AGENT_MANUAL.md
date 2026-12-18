# PhotoCraft Workshop — AI Agent 使用手册 (`AGENT_MANUAL.md`)

> **受众**：任何接入本工作区的 AI Agent（Antigravity / Claude Code / Cursor / Codex / Gemini CLI 等）。  
> **目标**：提供**零歧义、可直接复制执行、经实机验证**的工具路由、39 个 MCP 工具契约、离线 CLI 命令、v5 游戏 UI 四原语 Schema、四大端到端作业剧本与避坑指南。  
> **配合阅读**：开工前先读 [PROJECT_STATE.md](PROJECT_STATE.md) 了解当前状态；执行具体领域任务时按需读取 `.agents/skills/{game-ui-design,material-graph,seamless-textures}/SKILL.md`。

---

## 0. 核心架构与 7 条不可违背铁律

**PhotoCraft Workshop** 是 Agent-Native 三工作区创作工作室，同一个桌面进程 `photocraft.exe` 内置三个全窗口工作区（`photo` 图像与无缝 | `material` 材质节点 | `ui` 游戏 UI），并通过 **双通路** 供 Agent 驱动：
- **在线实时通路**：`photocraft` **MCP Server（39 工具）** ⇄ 本地回环 `127.0.0.1:27878` ⇄ 桌面 `photocraft.exe`（实时渲染、热载案例、双向内存桥接、窗口截屏）。
- **离线高速通路**：`craft-studio.exe`（Rust 四大独立引擎批量编译/压测/导出）+ `photocraft-cli.exe`（无头 PS 引擎与真分层 `.psd` 装配）；另保留 `design_engine`（v3 Python 多方案原型引擎，现为归档/维护模式，生产 v4/v5 流程直调 `craft-studio.exe` + `photocraft-cli.exe`）。

### 铁律（Agent 必须始终遵守）
1. **零重编译原则（Zero-Recompile Policy）**：任何新增的游戏 UI 主题、界面、材质图或无缝贴图均为**纯数据 JSON/SVG/PNG**，直接通过 `cases/` 热扫或 MCP 实时注入；**严禁**为新创作内容向 Rust 源码硬编码预设或重编 `photocraft.exe`。
2. **严禁误杀 MCP 宿主进程**：重启桌面端时仅可结束 `photocraft.exe`，**绝对不要** `Stop-Process` 杀掉 `photocraft-cli.exe`（它是当前正在运行的 stdio MCP Server 宿主）。
3. **强制视觉验收闭环**：所有生成或修改的成图（UI 合成图、候选对比板、素材三底图 QA、PBR 3D 球预览、无缝平铺图、实机 MCP 截屏）都必须用图像读取工具亲自目检，绝不将“命令退出码 0”等同于画面合格。
4. **游戏 UI 商业审美防退化铁律（严禁“白框套花边”与调试文案泄露）**：流程、交付门禁与已裁定的政策**只在** `.agents/skills/game-ui-design/SKILL.md` 里定义一次（§2 门禁、§3 政策），本手册与它冲突时以 SKILL 为准。要点：
   - **禁止**复用通用白底表单框再四角贴 4 张花/贝壳应付了事——每个弹窗木/石框架、标题牌、页签、卡片、进度条、按钮与槽位必须共享**同一描边粗细、同一 2.5D 下厚边（`SurfaceEdgeSpec`）与同一主光方向**，通过参数化 CraftSVG 皮肤绘制；描边**颜色**随风格：治愈/绘本/休闲类用各控件自身的深色同色系描边，漫画/水墨/手绘羊皮纸类用统一深墨；
   - **禁止**在玩家界面出现 `DeepSeek 已连接 (701ms)`、`API`、`deepseek-chat`、版本号、FPS/延迟计数器等工程/模型调试文本（lint 自动检查 `DEBUG_TEXT_LEAK` / `VERSION_TEXT`；设置页里“高帧率 60FPS”这类选项文案不算）；
   - **强制**弹窗配暗幕遮罩，遮罩按 `luminance_key` 选择（高调明亮场景用浅色奶油薄纱 + 景深，严禁灰黑暗幕），前景饰件零 HUD 穿帮；对话/叙事类面板禁止出现 60% 惨白大留白（lint 自动检查 `RENDER_BARREN_EXPANSE`）；
   - **硬门禁**：见 SKILL §2——`overall_score >= 95`（旗舰屏 `100`）、名义**与实际渲染像素** WCAG 均通过（`RENDER_WCAG_FAIL` 为零）、`0` 重叠、空白浅色平涂 `<= 0.12`、至少 1 轮与参考图 1:1 并排目检精修，低于标准禁止交付。
5. **手绘素材三底图零白边铁律**：所有从白底生成的精灵/图标/饰件必须经过外边界漫水填充 + W3C 白底去污染 + EDT 最近实心色拉取，并在 **纯白 `#FFFFFF` / 深黑 `#12141E` / 实际界面底色** 三底图上目检零白边、零误穿孔后方可入库。
6. **案例库强制归档**：每完成一个独立游戏 UI / PBR 材质 / 无缝纹理作品，必须按递增编号归档至 `cases/NNN_<slug>/` 并登记至 `cases/index.json` 与 `cases/README.md`。
7. **Windows PowerShell 5.1 规范**：命令串联使用 `;`（勿用 `&&`）；多行 Python 逻辑写入独立 `.py` 脚本文件再执行（避免 `-c` 转义与引号错乱）；严禁提交 `.photocraft_mcp.token` 或密钥至任何仓库。

---

## 1. 30 秒工具决策路由表

| 任务目标 | 首选入口 | 关键工具 / 命令 | 典型产出 |
|---|---|---|---|
| **查看实时桌面状态 / 切换三工作区** | MCP (`photocraft`) | `studio_status` / `studio_switch` | `photo` / `material` / `ui` 实时状态与指标 |
| **热载/浏览 `cases/` 案例库并截屏验收** | MCP (`photocraft`) | `studio_cases_list` → `studio_case_open` → `ui_screenshot` | 零重编译上屏 + 实机窗口 PNG |
| **设计商业级多屏游戏 UI（含四原语/SVG皮肤）** | CLI + MCP | `craft-studio ui compile/lint/stress/nine-slice` + `craft-studio svg validate` + `ui_studio_load` | 1280×720 成图、7 层 RGBA、`ui_bounds.json`、`nine_slice.json`、`lint.json` |
| **从纯语义 Brief 生成 3 套不同构图候选** | CLI | `craft-studio ui brief` 或 `python -m design_engine run` | 3 候选并排对比板 + 确定性评分 |
| **把 7 张分层 PNG 装配为真分层 `.psd`** | CLI | `photocraft-cli run <layer0.png> --cmd file.placeEmbedded ... --out out.psd` | Photoshop / PhotoCraft 可编辑多层 `.psd` |
| **程序化 PBR 材质创作与实时调参** | CLI + MCP | `craft-studio material eval/preview` + `material_load_graph` / `material_set_params` / `material_export_pbr` | 6 通道 PBR + Unity MaskMap + UE/Godot ORM + 3D GGX 预览板 |
| **PS ↔ 材质 / UI 零落盘内存联动** | MCP (`photocraft`) | `material_bridge_photo` / `ui_studio_send_to_photo` / `ui_studio_import_ps_stamp` | 内存直传图层或饰件贴图 |
| **无缝纹理检测、自动去缝与平铺预览** | CLI / MCP | `craft-studio seamless analyze/fix/tile/offset-half` 或 `command_run` (`tile.*`) | 无缝评分报告、去缝贴图、2×2/3×3 对比板 |
| **批量 PS 图像编辑、智能对象替换、变量套版** | MCP / CLI | `doc_open` / `doc_place` / `doc_replace_smart_object` / `command_batch` / `doc_export_data_sets` | 批量导出 PNG/PSD/TIFF/WebP/DDS |

---

## 2. 路径、环境变量与服务启动

### 核心二进制与目录路径（相对工作区根 `<ROOT>`，本机为 `e:\YYeGame\Github\PhotoCraft`）
- **桌面主程序（统一运行入口，已同步最新版）**：`<ROOT>\photocraft.exe`（构建产物位于 `photocraft\target\{release-fast,release}\photocraft.exe`，经 `build_photocraft_fast.ps1 -Pack` 同步至根目录）
- **无头 CLI & MCP Server（统一运行入口）**：`<ROOT>\photocraft-cli.exe`（`1,020` 条引擎命令；构建产物位于 `photocraft\target\release\photocraft-cli.exe`）
- **独立高速计算引擎 CLI（统一运行入口）**：`<ROOT>\craft-studio.exe`（构建产物位于 `craft-studio\target\release\craft-studio.exe`）
- **永久案例库**：`<ROOT>\cases\`（通过 `PHOTOCRAFT_CASES_DIR` 指定）
- **简体中文词库（100% 1832/1832）**：`<ROOT>\craft-i18n\`（通过 `CRAFT_I18N_DIR` 指定）
- **本地控制令牌（机密，禁止入库）**：`<ROOT>\.photocraft_mcp.token`

### 启动桌面端供 MCP 连接
**方式 A（一键脚本）**：
```powershell
.\start_photocraft_mcp.ps1
```

**方式 B（在 Agent 后台守护任务中启动 Release GUI 版——务必加 `Start-Process -Wait`）**：
> ⚠️ **关键机制**：Release 版 `photocraft.exe` 是 Windows GUI 子系统程序，直接 `& photocraft.exe` 会立刻返回并导致 Job Object 退出时误杀子进程。Agent 使用后台守护执行时必须用 `Start-Process -Wait` 保持宿主存活：
```powershell
$env:PHOTOCRAFT_CASES_DIR = "e:\YYeGame\Github\PhotoCraft\cases"
$env:CRAFT_I18N_DIR = "e:\YYeGame\Github\PhotoCraft\craft-i18n"
Start-Process -Wait -FilePath "e:\YYeGame\Github\PhotoCraft\photocraft.exe" -ArgumentList @(
  "--new-instance", "--control", "27878",
  "--control-token-file", "e:\YYeGame\Github\PhotoCraft\.photocraft_mcp.token",
  "--automation-read-root", "e:\YYeGame\Github\PhotoCraft",
  "--automation-write-root", "e:\YYeGame\Github\PhotoCraft"
)
```

**连通性自检（调用任何 MCP 写操作前先跑一次）**：
- 调用 MCP 工具 `studio_status`（空参数 `{}`）。
- 若报 `os error 10061`（目标计算机积极拒绝），说明 `photocraft.exe` 未带 `--control 27878` 运行，按上面方式 B 拉起即可。

---

## 3. MCP Server 全部 39 个工具速查契约 (`serverName: "photocraft"`)

> 完整 JSON Schema 文件位于 `<appDataDir>\mcp\photocraft\<toolName>.json`。下表列出全部 39 个工具的**实测精确参数名**（必填参数以 `*` 标出）。

### A. 三工作区与案例库实时桥接（12 个）

| 工具名 | 参数（`*` 必填） | 功能说明 |
|---|---|---|
| `studio_status` | *(无)* | 查看当前激活工作区（`photo`/`material`/`ui`）、材质暴露参数与无缝分、UI Lint/WCAG/9-Slice 指标及发现的 `cases/` 目录 |
| `studio_switch` | `mode*` | 切换全窗口工作区：`"photo"` \| `"material"` \| `"ui"` |
| `studio_cases_list` | `dir` | 运行时动态扫描 `cases/` 列出所有游戏 UI 与 PBR 材质案例（零硬编码） |
| `studio_case_open` | `id`, `screen`, `path`, `dir` | 按案例 ID（如 `"005_tiki_sandstone_island_ui"`）+ 子屏（如 `"04_island_shop"`）或直接文件路径热载到对应工作区 |
| `material_load_graph` | `graph`, `path`, `preset`, `baseDir`, `resolution` | 注入内联 `MaterialGraph` JSON、磁盘路径或内置预设到材质节点工作室并即时出 3D/2D 预览 |
| `material_set_params` | `name`, `value`, `params`, `resolution` | 修改实时材质暴露参数（单参 `name`+`value` 或批量 `params` 对象），触发 `EvalCache` 增量重算 |
| `material_export_pbr` | `outDir*`, `pack`, `previewOut`, `resolution` | 导出 6 通道 PBR、Unity `MaskMap` / UE-Godot `ORM`、`graph.json` 与 3D GGX 预览表 |
| `material_bridge_photo` | `action*`, `channel` | 纯内存 PS ⇄ 材质桥接：`action` 取 `"send_to_photo"` \| `"import_from_photo"` \| `"import_as_pbr"` |
| `ui_studio_load` | `style`, `stylePath`, `spec`, `specPath`, `brief`, `briefPath`, `project`, `path`, `preset`, `archetype`, `screen`, `variant`, `baseDir` | 热注入任意 `StyleDNA`、`UISpec`、`UIBrief` 或 `.pcui.json` 到游戏 UI 工作室并即时烘焙 |
| `ui_studio_export` | `outDir*`, `stem` | 导出当前 UI 屏的 7 张分离 RGBA 图层、合成 PNG、9-Slice 元数据、`photocraft_recipe.json`、`style_dna.json`、`ui_spec.json` |
| `ui_studio_send_to_photo` | *(无)* | 将当前 UI 屏作为 7 个独立图层直接推送到 PS 图像编辑区图层栈 |
| `ui_studio_import_ps_stamp` | `target` | 将当前 PS 激活文档从内存直接拉入 UI 工作室的 `AssetKit`（`target`: `"hero_crown"` \| `"selected_slot"` \| `"clear"`） |

**常用 MCP 调用示例**：
```json
// 1. 热载 Case 005 海岛商店并截屏验收
{ "tool": "studio_case_open", "args": { "id": "005_tiki_sandstone_island_ui", "screen": "04_island_shop" } }
{ "tool": "ui_screenshot", "args": { "max_side": 1280 } }

// 2. 实时调整材质参数并推送至 PS 精修
{ "tool": "material_set_params", "args": { "params": { "moss_amount": 0.72, "crack_depth": 0.45 } } }
{ "tool": "material_bridge_photo", "args": { "action": "send_to_photo", "channel": "base_color" } }
```

### B. PS 文档、图层与智能对象操作（14 个）

| 工具名 | 参数（`*` 必填） | 功能说明 |
|---|---|---|
| `session_list` | *(无)* | 列出所有已打开文档的 `index`、`name`、`size`、`dirty` 及当前激活索引 |
| `doc_new` | `width`, `height`, `background`, `mode`, `depth`, `name` | 新建文档（默认 `1920x1080` RGB 8-bit 白色） |
| `doc_open` | `path*`, `approve_high_memory` | 打开图像/PSD/PSB/`.pcraft` 文档并激活 |
| `doc_select` | `index*` | 切换激活文档 |
| `doc_inspect` | `index` | 获取完整文档 JSON 状态（自顶向下图层树、历史、选区、激活层） |
| `doc_place` | `path*`, `index`, `scale`, `fit`, `center`, `approve_high_memory` | 置入嵌入智能对象图层（`Place Embedded`） |
| `doc_replace_smart_object` | `path*`, `layer`, `index` | 替换智能对象内容并保留原有变换与滤镜 |
| `doc_save` | `path`, `format`, `index`, `quality`, `maximizeCompatibility`, `tiffLayers`, `tiffCompression`, `tiffTransparency`, `tiffPyramid`, `ddsCompression`, `ddsMipmaps`, `tgaBits`, `dpxBits`, `pdfSpotPlates`, `pcraftFullComposite` | 保存/导出文档（`.pcraft` 增量无损；支持 `psd`/`png`/`jpg`/`tif`/`webp`/`dds`/`exr` 等） |
| `doc_export` | *(同 `doc_save`)* | 另存导出到指定路径与格式 |
| `doc_export_layers` | `dir*`, `format`, `index`, `prefix`, `quality`, `visible_only`, `maximizeCompatibility` | 将顶层图层逐一导出为独立文件（不覆盖已有文件） |
| `doc_render_preview` | `index`, `max_side` | 渲染展平预览 PNG |
| `doc_import_data_sets` | `path*`, `delimiter`, `index` | 导入 CSV 变量数据集 |
| `doc_export_data_sets` | `dir*`, `data_sets`, `format`, `naming`, `index` | 批量导出变量数据集成品 |
| `doc_close` | `index` | 关闭文档（不保存） |

### C. 引擎指令系统与异步任务（6 个）

| 工具名 | 参数（`*` 必填） | 功能说明 |
|---|---|---|
| `command_list` | `filter`, `enabled_only` | 查询全部 `1,020` 条引擎指令的 `id`、`params` 文档与可用状态（如 `filter: "tile"` 查无缝命令） |
| `command_run` | `id*`, `params`, `wait` | 执行单条引擎指令；长耗时滤镜设 `wait: false` 转后台任务返回 `{job: id}` |
| `command_batch` | `steps*`, `stop_on_error` | 一次往返顺序执行多条引擎指令（非原子事务，前置成功步骤不回滚） |
| `control_call` | `method*`, `params` | 底层直调控制协议（如 `method: "ui.menu.list"` 查完整菜单树） |
| `jobs_list` | *(无)* | 查看后台运行中与最近完成的异步任务进度及结果 |
| `jobs_cancel` | `job` | 取消指定或全部后台任务 |

### D. 桌面窗口自动化与目录查询（7 个）

| 工具名 | 参数（`*` 必填） | 功能说明 |
|---|---|---|
| `ui_screenshot` | `max_side` | 截取当前 `photocraft.exe` 实时窗口 PNG（验收必用，推荐 `max_side: 1280`） |
| `ui_inspect` | *(无)* | 检查当前工具、面板、视图、弹窗与窗口完整状态 |
| `ui_set` | `fields*` | 设置工具、面板显隐、缩放、画布居中、主题、画笔参数（未知字段会报错） |
| `ui_pointer` | `events*`, `button`, `modifiers` | 按文档坐标向当前工具发送指针事件（拾色器打开时用于取色） |
| `ui_menu_invoke` | `id*` | 按菜单项 ID 触发菜单动作 |
| `render_preview` | `index`, `max_side` | 获取限定最大边长的窗口/画布 PNG 预览 |
| `agent_folders` | *(无)* | 查询允许读写的 Agent 目录（`read_folder` / `write_folder`） |

---

## 4. 离线高速 CLI 速查（均经 `--help` 实测核对）

### 4.1 `craft-studio.exe`（四大独立 Rust 计算引擎）
路径：`e:\YYeGame\Github\PhotoCraft\craft-studio.exe`（最新 Release 构建产物为 `craft-studio\target\release\craft-studio.exe`）

#### 游戏 UI (`craft-studio ui`)
```powershell
# 列出内置 7 套商业风格预设 / 导出某预设为可编辑 JSON
craft-studio.exe ui presets
craft-studio.exe ui preset --style xianxia_chibi --out style.json

# 编译单屏 UISpec + StyleDNA -> 合成 PNG + 7 分离层 + ui_bounds.json + nine_slice.json + photocraft_recipe.json
craft-studio.exe ui compile --style style.json --spec spec.json --out-dir out_screen --stem my_hud

# 独立运行确定性美学 & WCAG & 四原语 DieCut 遥测审查器
craft-studio.exe ui lint --style style.json --spec spec.json

# 纯语义 UIBrief -> 自动生成 3 套结构迥异构图候选 + 3 合 1 对比板 + 评分
craft-studio.exe ui brief --brief inventory --style xianxia_chibi --out-dir out_candidates

# 4 态按钮 + 9-Slice 2.5x/2.2x 拉伸压测验证板 & 独立 9-Slice 面板烘焙
craft-studio.exe ui stress --style style.json --out stress_sheet.png
craft-studio.exe ui nine-slice --style style.json --width 180 --height 140 --out-dir out_ns --stem frame

# 5 屏统一风格基准套图（Guild / Inventory / Character / QuestLog / Settings）
craft-studio.exe ui benchmark5 --style style.json --out-dir out_bench5
```

#### 参数化 CraftSVG (`craft-studio svg` — `resvg 0.48` + `192 MiB` LRU 栅格缓存)
```powershell
# Safe Subset 安全校验（无 script/foreignObject/外部 URL，检查 viewBox 与顶层 <g id>）
craft-studio.exe svg validate --in skin.svg

# 通过唯一真源 resvg 0.48 + 系统 fontdb（192 MiB LRU 缓存）渲染直通 Alpha RGBA PNG
craft-studio.exe svg render --in scene.svg --out preview.png

# 按顶层 <g id="..."> 自动拆层 -> 合成图 + 各层 PNG + 裁切部件 SVG + ui_bounds.json + PSD 配方
craft-studio.exe svg split --in master.svg --out-dir out_split
```

#### 程序化 PBR 材质 (`craft-studio material` — `craft-matgraph` v2 共 37 个 `NodeOp` 变体：36 个目录算子 + `LiveImage`，含 4 大雕刻/风沙原语)
> v2 新增无损整数砖拓扑总线 `Value::Layout(Arc<TileLayoutBuf>)` 及 4 个风格化雕刻原语：`tile_contact_layout`（共享边紧缝 + 独立不对称退让）、`planar_chisel_bevel`（ZBrush `TrimDynamic` 级非对称切平面与三平面楔）、`edge_seeded_fracture`（边缘 V 口起裂 1–2 段折线 + 独立下沉倾角碎角）、`wind_drift_blend`（周期双缓冲顺风遮挡积沙传播）。
```powershell
craft-studio.exe material presets
craft-studio.exe material preset stylized_cobblestone --out graph.json

# 求值导出 6 通道 PBR + 引擎通道打包（none|unity|unreal|godot|all）+ 3D GGX 预览表
craft-studio.exe material eval graph.json --out-dir out_pbr --resolution 1024 --pack all `
  --preview-out out_pbr/pbr_preview_sheet.png --param sand_elevation=0.86 --param normal_strength=3.1

# 渲染双方向低掠斜光 3D GGX 预览表与独立 2x2/3x3 斜视平面
craft-studio.exe material preview graph.json --out preview.png --resolution 1024 `
  --light-azimuth 0 --light-elevation 24 --exposure 0.86 --tiling-plane 2.0 --plane-out plane_2x2.png

# 同机进程内 1K 冷求值与全部暴露参数 EvalCache 热刷新基准
craft-studio.exe material bench graph.json --resolution 1024
```

#### 无缝纹理 (`craft-studio seamless`)
```powershell
# 检测接缝误差、光照漂移与重复度，并输出热力图/2x2/3x3 诊断表
craft-studio.exe seamless analyze input.png --axis both --sheet-out diag_sheet.png

# 自动修补为无缝贴图（strategy: auto|pyramid|quilt|inpaint），输出前后指标与对比板
craft-studio.exe seamless fix input.png --out fixed.png --axis both --strategy auto `
  --compare-out before_after.png

# 生成 NxM 平铺预览图 / 50% 环绕偏移查缝图
craft-studio.exe seamless tile fixed.png --out tiled_3x3.png
craft-studio.exe seamless offset-half fixed.png --out offset_half.png
```

### 4.2 `photocraft-cli.exe`（无头 PS 引擎与真分层 `.psd` 装配黄金模板）
路径：`e:\YYeGame\Github\PhotoCraft\photocraft-cli.exe`（最新 Release 构建产物为 `photocraft\target\release\photocraft-cli.exe`）

```powershell
# 查询 1,020 条引擎命令（如无缝相关）
photocraft-cli.exe commands | Select-String "tile\."

# 黄金模板：将 7 张 1280x720 RGBA PNG 零多余空白层装配为真 7 层 .psd
# 关键技巧：直接打开 01_drop_shadow.png 作底图并改名，再依次 file.placeEmbedded 置入 02..07！
photocraft-cli.exe run layers/01_drop_shadow.png `
  --cmd layer.renameLayer --params '{"name":"01_drop_shadow"}' `
  --cmd file.placeEmbedded --params '{"path":"layers/02_base_surface.png"}' `
  --cmd layer.renameLayer --params '{"name":"02_base_surface"}' `
  --cmd file.placeEmbedded --params '{"path":"layers/03_micro_texture.png"}' `
  --cmd layer.renameLayer --params '{"name":"03_micro_texture"}' `
  --cmd file.placeEmbedded --params '{"path":"layers/04_bevel_lighting.png"}' `
  --cmd layer.renameLayer --params '{"name":"04_bevel_lighting"}' `
  --cmd file.placeEmbedded --params '{"path":"layers/05_ornaments.png"}' `
  --cmd layer.renameLayer --params '{"name":"05_ornaments"}' `
  --cmd file.placeEmbedded --params '{"path":"layers/06_components_overlay.png"}' `
  --cmd layer.renameLayer --params '{"name":"06_components_overlay"}' `
  --cmd file.placeEmbedded --params '{"path":"layers/07_typography.png"}' `
  --cmd layer.renameLayer --params '{"name":"07_typography"}' `
  --out output_7layers.psd
```

### 4.3 `design_engine`（v3 Python 研究/多方案原型引擎 · 归档维护模式）
> 生产 v4/v5 流程请直接调用 `craft-studio.exe` 与 `photocraft-cli.exe`；`design_engine/` 现处于维护模式（详见 `design_engine/README.md`）。
```powershell
python -m design_engine run --brief request.json --out-dir out_run `
  --craft-studio "e:\YYeGame\Github\PhotoCraft\craft-studio.exe"
```

---

## 5. 数据协议与高频 Schema 黄金规范

### 5.1 Game UI v5 四大通用原语 JSON 契约（原生 Rust `craft-ui-composer`）
所有新增字段均带 `#[serde(default)]`，100% 向后兼容旧版 JSON：

1. **`SandwichDockSkin`（挂在 `Row.skin.sandwich_dock` 或 `Panel.skin.sandwich_dock`）**
   - 实现真正 **`Back`（背饰 + 3-Slice 锁茎高拉杆）→ `Content`（子槽位）→ `Front`（前饰，如卷浪/祥云压边）** 三明治夹心，动态锚定到**首槽/末槽**，增删或换位槽位零错位。
   - **3-Slice 自然茎高比定律**：`natural_stem_ratio = 直段天然像素高 / 端帽完整像素高`（如海岛浪带 `131/249 = 0.526`，修仙朱红卷轴 `205/313 = 0.655`），消除端帽与中段接缝台阶。
2. **`ContourPolicy`（挂在 `IconSlot.contour` / `Button.contour` / `NodeSkin.contour`）**
   - 4 个变体（`snake_case`）：
     - `{"fixed_rounded": {"radius_px": 22.0}}`
     - `"fixed_circle"`
     - `{"custom_path": "M 0,10 ... Z"}`
     - `{"constrained_die_cut": { ...DieCutConstraints }}` — 显式开启纯 Rust 2D Felzenszwalb-Huttenlocher 精确 EDT 两段式随形底板（含 `upper_min_width_ratio: 0.74` 防宽卡窄图标梨形收腰 + 确定性回退 + `fnv1a_64` LRU 缓存）。
   - ⚠️ **重要陷阱**：若配置 `silhouette_override_path`，目标文件**必须是带真实透明通道的 RGBA PNG**；不要传无 Alpha 的 `L` 模式灰度图（解码为全 255 不透明会导致随形失效）。不填时引擎自动读取图标自身 RGBA Alpha。
3. **`SurfaceEdgeSpec`（挂在 `IconSlot.surface_edge` / `Button.surface_edge` / `NodeSkin.surface_edge`）**
   - 统一受光方向 `light_dir_deg`（`260.0` = 左上方来光，向右下方投射 2.5D 厚边与接触 AO），支持 `thick_edge_px`、`extrusion_color`、`inner_rim_color`、`contact_ao_px`、`contact_ao_opacity`、`paper_grain_opacity`、`fill_gradient`。
4. **`WidgetInteractionState`（挂在 `IconSlot.interaction_state` / `Button.widget_state`）**
   - 6 态且**绝不偏移热区与文字基线**：`"default"` | `"hover"` | `"pressed"` | `{"cooldown": {"remaining_sec": 3.2, "ratio": 0.42}}` | `"disabled"` | `"focus"`。

**经实测编译通过的完整片段（摘自 `benchmarks/rust_primitives_live_proof/proof_rust_island_diecut.json`）**：
```json
{
  "type": "row",
  "id": "cozy_island_sandwich_dock",
  "layout": { "width": "auto", "height": "auto", "gap": 10.0, "align": "end", "justify": "center" },
  "skin": {
    "sandwich_dock": {
      "back_rail": {
        "mid_tile": { "path": "sprites/wave_mid_stretch.png", "anchor": "center_fill", "offset": [0, 0], "scale": 1.0, "opacity": 1.0 },
        "natural_stem_ratio": 0.526, "height_px": 34.0, "horizontal_outset_px": [-8.0, -8.0],
        "shadow_color": "#4A270F", "shadow_opacity": 0.34
      },
      "start_back":  { "stamp": { "path": "sprites/palm_left.png",  "anchor": "center_fill", "offset": [0,0], "scale": 1.0, "opacity": 1.0 }, "height_px": 58.0, "anchor_x_frac": 0.68, "y_from_bot_px": -18.0, "rotate_deg": -14.0 },
      "start_front": { "stamp": { "path": "sprites/wave_left_curl.png", "anchor": "center_fill", "offset": [0,0], "scale": 1.0, "opacity": 1.0 }, "height_px": 64.6, "anchor_x_frac": 0.68, "y_from_bot_px": 16.0 }
    }
  },
  "children": [
    {
      "type": "icon_slot", "id": "slot_handbook", "label": "图鉴", "stamp_key": "island_handbook", "frame_style": "arch_tab",
      "contour": {
        "constrained_die_cut": {
          "pad_px": 9.8, "min_waist_ratio": 0.72, "max_perimeter_ratio": 1.26, "upper_min_width_ratio": 0.74,
          "close_radius_px": 8.4, "open_radius_px": 2.8, "smooth_iters": 2, "base_radius_px": 24.0, "fallback_to_rounded": true
        }
      },
      "surface_edge": {
        "thick_edge_px": 4.0, "light_dir_deg": 260.0, "extrusion_color": "#BA7D45",
        "inner_rim_color": "#FFFFFF", "inner_rim_px": 2.6, "contact_ao_px": 5.2, "contact_ao_opacity": 0.34,
        "stroke_color": "#5A3318", "stroke_px": 2.5, "fill_gradient": ["#FFFDF7", "#EBC897"]
      },
      "interaction_state": "default",
      "layout": { "width": { "fixed": 96.0 }, "height": { "fixed": 118.0 } }
    }
  ]
}
```

### 5.2 `CraftSVG Safe Subset` 参数化皮肤规范
- **允许占位符**：`{{w}}`、`{{h}}`、`{{r}}`（默认 `min(w,h)*0.5`）、`{{bg}}`、`{{ink}}`、`{{accent}}`、`{{highlight}}` 及简单二元运算 `{{w-N}}`、`{{h-N}}`、`{{w+N}}`、`{{w*0.xx}}`、`{{w/2}}`。
- **硬限制**：单文件 `<= 16 KiB`；禁止 `<script>`、`<foreignObject>`、`calc()` 与外部图片/字体 URL；所有模板须通过 `craft-studio svg validate` 0 警告。
- **常见大坑**：
  - 弹窗外框**不要**写 `rx="{{r}}"`（大弹窗 `min(w,h)*0.5` 会变成椭圆胶囊！请写死明确值如 `rx="28"`）。
  - 矮进度条（`h <= 24px`）须使用独立专用模板（如内槽 `height="{{h-10}}"`），切勿复用大滑块的 `{{h-22}}` 导致蓝色填充条高度坍缩为 `0`。
  - SVG 文字在圆形旋钮居中时务必同时加 `text-anchor="middle" dominant-baseline="central"`。

### 5.3 精确枚举值与 Z-Order 渲染规则（防反序列化报错）
- **`AssetAnchor` 合法枚举**：`center_fill` | `top_straddle` | `bottom_straddle` | `top_left_outset` | `top_right_outset` | `bottom_left_outset` | `bottom_right_outset`（❌ 没有 `center` 或 `top_center_outset`）。
- **1:1 像素无变形满框缩放公式**：`center_fill` 内部会将宿主矩形乘以 `0.86 * scale`，因此传 **`scale: 1.1628`**（`1 / 0.86`）即可获得与节点宽高完全 1:1 贴合、零 9-Slice 挤压的精确定位。
- **`BevelProfile` 合法枚举**：`round` | `chisel` | `stepped` | `pillow` | `recessed`（❌ 不是 `chiseled`）。
- **`baker.rs` 7 层合成顺序**：`01_drop_shadow` → `02_base_surface`（`svg_template_path` 落此层）→ `03_micro_texture` → `04_bevel_lighting` → `05_ornaments`（`skin.ornaments` 按节点树顺序严格从底到顶绘制）→ `06_components_overlay` → `07_typography`。
  - 💡 **Z-Order 黄金技巧**：若需实现「背景视口 → 后冠饰 → 羊皮纸卷轴 → 压边标题牌 → 图标 → 前置数量角标」的严密前后穿插，将对应同尺寸实例化 `.svg`/`.png` 按从后到前的节点顺序统一放入 `Panel(frameless).skin.ornaments`（`anchor: "center_fill", scale: 1.1628`），文字节点放 `07_typography`；同时将 `UISpec.backdrop_color` 设为承载文字面板的主色（如羊皮纸 `#FFD3A4`），保证 `linter.rs` 在 `AnchorOverlay` 根节点下正确计算 WCAG 对比度。
- **Windows 实测中文字体**：`C:/Windows/Fonts/STHUPO.TTF`（华文琥珀，适合厚重卡通标题；注意 ASCII 数字如 `1`/`14$` 偏细，数字价格请改用 `Arial Black`）、`C:/Windows/Fonts/msyhbd.ttc`（微软雅黑粗体，正文/标签最清晰）、`C:/Windows/Fonts/SIMYOU.TTF`（幼圆，温馨海岛圆体）。

---

## 6. 四大端到端标准作业剧本 (Playbooks)

### 剧本 A：从参考图到多屏商业级游戏 UI 套件（v5 定案流程）
1. **参考 StyleDNA 解构**：先锁定 5 个维度——描边语法（粗墨线 vs 无黑描边阶梯立体色块）、主光方向与 3D 厚边厚度、材质基底（木纹/破口羊皮纸/砂岩）、高饱和点缀色 triad、文字立体阴影与 WCAG 对比度。
2. **构建参数化 CraftSVG 皮肤库**：在 `cases/NNN_<slug>/svg_kit/skins/` 编写各控件模板（面板、标题牌、主次 CTA、滑块、开关、格位、标签页等），跑 `craft-studio svg validate` 确保 `100% PASS`。
3. **批量生成同源手绘素材 + W3C 去白边三底 QA**：按功能组（饰件/图标/场景底图）生成纯白 `#FFFFFF` 底精灵图；外边界漫水填充（保护内部纯白高光与牙齿/珍珠，同时穿透封闭镂空孔洞如奖杯把手）+ W3C 去白边 + EDT 拉实心色；生成 `qa_*_3backdrops.png`（白/深黑/界面底色）并目检零白边。
4. **编写 `StyleDNA` 与各屏 `UISpec` 并原生编译**：运行 `craft-studio ui compile`（同时写出 `{stem}_lint.json`）、`ui lint`（默认按 1× 烘焙并做像素级审计）、`ui nine-slice`、`ui stress`；硬门禁见 `game-ui-design/SKILL.md` §2。
5. **全分辨率目检 + 1 轮精修**：用 `read_file` 逐屏检查 1:1 渲染图（重点查冠饰裁切、进度条厚度、文字居中、角标遮挡、数字字重），一次性修完重编。
6. **装配真 7 层 `.psd` + 归档 `cases/` + 实时 MCP 上屏**：用 `photocraft-cli run` 装配 `.psd`，写入 `case_meta.json` 并追加登记到 `cases/index.json` 与 `cases/README.md`，最后调 `studio_case_open` + `ui_screenshot` 实机目检。

### 剧本 B：Substance 级无缝 PBR 材质创作与实时调参
1. 编写 `MaterialGraph` JSON（或用 `craft-studio material preset` 导出起点），暴露 4–6 个核心可调参数。
2. 跑 `craft-studio material eval graph.json --out-dir out --resolution 1024 --pack all --preview-out out/pbr_preview_sheet.png`。
3. 对导出的 `base_color.png` / `height.png` 跑 `craft-studio seamless analyze`，确认接缝误差 `0.0` (`seamless`)。
4. 目检 `pbr_preview_sheet.png`（3D 球 + 平面 + 2×2 平铺）。
5. 调 MCP `material_load_graph` 推入桌面材质工作室实时交互，必要时用 `material_set_params` 实时微调并用 `material_bridge_photo` 推入 PS。

### 剧本 C：现有纹理无缝体检与自动修复
1. `craft-studio seamless analyze src.png --sheet-out diag.png`（或 MCP `command_run` 调 `tile.analyze`）检查四边接缝分、光照梯度与推荐策略。
2. `craft-studio seamless fix src.png --out fixed.png --strategy auto --compare-out compare.png`（或 `tile.makeSeamless`）。
3. 再次 `analyze` 确认接缝分收敛，并目检 `compare.png` 与 `offset-half` 中心线无可见接缝或伪影。

### 剧本 D：无头批量 PS 合成与智能对象套版
1. 需交互预览时走 MCP：`doc_open` → `doc_place` / `doc_replace_smart_object` → `command_batch` → `doc_render_preview` 目检 → `doc_save` / `doc_export_layers`。
2. 纯离线流水线走 `photocraft-cli run <input> --cmd ... --params ... --out <output>`（支持 `psd`/`png`/`tif`/`webp`/`dds` 等完整参数）。

---

## 7. 强制验收门禁与 `cases/` 归档规范

| 领域 | 强制硬门禁（未全部通过不得宣称完成） |
|---|---|
| **游戏 UI** | `craft-studio ui lint` / MCP `ui_studio_load`：按 `game-ui-design/SKILL.md` §2 全部通过（`overall_score >= 95`、名义与渲染像素 WCAG、`sibling_overlaps == 0`、空白浅色平涂 `<= 0.12`、无调试/版本文案、`nine_slice max_corner_channel_diff == 0`）；零白框套花边、零调试文本泄露、弹窗暗幕防 HUD 穿帮；三底图 QA 零白边；与参考图 1:1 目检迭代 ≥1 轮 + 真 7 层 `.psd` + Godot/Unity 切图包 + 实机 MCP 截屏 |
| **PBR 材质** | `seam_score == 0.0` (`seamless`)；6 通道齐全 + Unity `mask_map.png` + UE/Godot `orm.png`；3D GGX 预览表目检通过；多层通道 `.psd` |
| **Rust / Python 工程变更** | `craft-studio`：`cargo clippy --workspace --all-targets -- -D warnings` 0 警告 + `cargo test --workspace` 全绿；`photocraft`：`cargo xtask layers` + `cargo xtask panel-commands` + `cargo xtask i18n-report`（100%）+ 对应 `--lib` 单测全绿；`design_engine`：`python -m unittest discover -s design_engine -v` 全绿；案例库：`python tools/validate_cases.py` 0 错误 |

**`cases/NNN_<slug>/` 标准归档结构**：
```text
cases/NNN_<slug>/
├── reference/          # 用户参考图副本
├── asset_kit/          # 经 W3C 去白边验证的透明 RGBA 精灵与背景
├── svg_kit/skins/      # 通过 craft-studio svg validate 的参数化 SVG 皮肤
├── screens/<screen_id>/{spec.json, *_composite.png, lint.json, *_ui_bounds.json, *_nine_slice.json, layers/}
├── nine_slice_panel/   # 独立 9-Slice 面板切片包
├── *_style.json        # StyleDNA JSON（或 PBR 的 *_graph.json）
├── *_stress_sheet.png  # 4 态 + 9-Slice 拉伸压测表
├── qa_*_3backdrops.png # 三底图去白边质检表
├── *_showcase.png      # 多屏总览对比板
├── *_7layers.psd       # 真多层可编辑 PSD
└── case_meta.json      # PhotoCraft 动态案例库扫描清单（同步登记至 cases/index.json & cases/README.md）
```

---

## 8. 实战踩坑与排错速查表

| 现象 / 报错 | 根因 | 经验证的正确解法 |
|---|---|---|
| Release `photocraft.exe` 通过命令启动后立刻退出，MCP 报 `os error 10061` | Release 版为 Windows GUI 子系统，命令行直接调用会即刻返回并关闭 Job Object 误杀子进程；或已有旧 `photocraft.exe` 占用单实例锁 | 先检查并仅结束旧 `photocraft.exe`（**勿杀 `photocraft-cli.exe`**），再用 `Start-Process -Wait` 在守护任务中启动 |
| 本机 i9-14900KF 执行 `cargo build --release` 偶发 `rustc_driver.dll` `0xc0000005` 或 ThinLTO `Invalid gep record` | 高频 P-core 瞬态硬件稳定性问题（`.rlib` 本身未损坏）；注意 PowerShell 中 `0xFFFF0000` 会符号扩展为负 `Int32` | 在调用 `cargo` 前先对当前进程绑定 16 颗 E-core：`[System.Diagnostics.Process]::GetCurrentProcess().ProcessorAffinity = [IntPtr]::new([int64]4294901760)`（实测零崩溃完成全量 ThinLTO 链接） |
| 多代理并行时 `craft-studio.exe` / `photocraft-cli.exe` 报 `Access is denied (os error 5)` | 一个代理正在 `cargo build` 覆写 `.exe`，另一代理同时调用该 `.exe` | 严格划分阶段与目录归属：构建 `target/release/` 时不要让另一代理执行同一目标下的 `.exe`（`debug` 与 `release` 目录相互隔离） |
| `photocraft-cli run` 调用 `layer.select` 报 `needs layer or name` | `layer.select` 参数键为 `layer` 或 `name`，不是 `index` | 装配多层 PSD 直接把 `01_drop_shadow.png` 作为 `<FILE>` 传入再 `layer.renameLayer`，无需创建并删除空白层 |
| `ConstrainedDieCut` 设置 `silhouette_override_path` 后全变成圆角矩形 | 传入了无 Alpha 通道的 `L` 模式灰度图，`to_rgba8()` 后 Alpha 全为 `255` | 传真实带透明通道的 RGBA PNG，或省略 `silhouette_override_path` 直接从图标自身 Alpha 提取 |
| `AnchorOverlay` 根节点下 `ui lint` 报 `WCAG_FAIL (1.23:1)`，但画面实际很清晰 | `backdrop_color` 设为深色暗晕背景，Linter 将深色羊皮纸正文直接与 `backdrop_color` 算对比度 | 将 `backdrop_color` 设为正文所在面板底色（如 `#FFD3A4`），深色暗晕仍由底层全画幅视口图渲染 |
| `Row` 设 `gap: 0.0` 时 `ui lint` 报 `0.01px` 浮点重叠警告 | 紧贴边界浮点误差触发 sibling overlap 检查 | 至少留 `gap: 1.0`–`2.0` |
| `StyleDNA` 加载报 `unknown variant` | 用了错误枚举名（如 `chiseled` / `center` / `top_center_outset`） | 严格使用第 5.3 节实测枚举值（`chisel` / `center_fill` / `top_straddle`） |
| `design_engine` 单测跨目录/跨机器失败或 `cases/` 元数据漂移 | 旧测试含硬编码绝对路径或旧皮肤数量断言，或 `cases/index.json` 与磁盘不同步 | 测试统一用 `REPO_ROOT = Path(__file__).resolve().parent.parent` 定位 `cases/` 与 `benchmarks/`，并用 `python tools/validate_cases.py` 做只读一致性校验 |
| PowerShell 报错 `gh: command not found` 或 `&&` 语法错 | 新终端未刷新 PATH / Windows PowerShell 5.1 不支持 `&&` | 刷新 `$env:Path = [Environment]::GetEnvironmentVariable("Path","Machine") + ";" + [Environment]::GetEnvironmentVariable("Path","User")`；用 `;` 分隔命令 |
