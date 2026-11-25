# PhotoCraft Agent-Native Workshop（私有研发仓库）

> **访问级别**：Private（仅仓库所有者 `koerye` 可访问与修改）  
> **架构定位**：集成 **图像与无缝 (`Photo`)**、**材质节点 (`Material`)**、**游戏 UI (`Game UI`)** 三大独立桌面工作区的 Agent-Native 创作工作室，内置 **39 个实时 MCP 工具**、零重编译 `cases/` 案例库与纯 Rust `craft-ui-composer` v5 四原语渲染内核。

## 效果总览

| 热带砂岩海岛探险 6 屏 UI 套件 (`Case 005`) | 晴日木纹海岛物语全套主题 (`Case 004`) |
| :---: | :---: |
| ![Tiki Sandstone Island 6 Screens](docs/images/01_tiki_island_6screens.jpg) | ![Cozy Island Theme](docs/images/02_cozy_island_theme.jpg) |

| 沙雕修仙漫画风战斗 HUD (`Case 003`) | 手绘石板路 1024 无缝 PBR (`Case 002`) |
| :---: | :---: |
| ![Comic Xianxia HUD](docs/images/03_comic_xianxia_hud.jpg) | ![Stylized Flagstone PBR](docs/images/04_stylized_flagstone_pbr.jpg) |

### 纯 Rust `craft-ui-composer` v5 四原语直出实证（零 Python 渲染）

![Rust Native 4-Primitives Proof](docs/images/05_rust_4primitives_proof.jpg)

---

## 核心模块与目录结构

```text
photocraft-workshop/
├── photocraft/          # 桌面端三工作区主程序 & photocraft-cli (含 39 MCP 工具 + 零重编译案例库)
├── craft-studio/        # 纯 Rust 四大独立引擎工作区:
│   ├── crates/craft-ui-composer/  # v5 四原语 UI 合成器 (resvg 0.48 + 纯 Rust 2D FH-EDT + 审美 Linter)
│   ├── crates/craft-matgraph/     # Substance 级 32 节点 Torus 无缝 PBR 材质图引擎
│   ├── crates/craft-pbr-preview/  # 3D GGX PBR 球/平面/平铺预览引擎
│   ├── crates/craft-seamless/     # 四方/单向无缝分析与修复引擎
│   └── apps/craft-studio-cli/     # 离线高速渲染与压测 CLI (`craft-studio.exe`)
├── craft-i18n/          # 100% 简体中文本地化词库 (`1832/1832`)
├── design_engine/       # Python 自适应设计引擎与模块化 SVG 管线
├── cases/               # 零重编译永久案例库 (`001`–`005`，含 StyleDNA / UISpec / SVG 皮肤 / 7 层 PSD)
├── .agents/skills/      # 工作区 AI Agent Skill 规范 (`game-ui-design` v5 / `material-graph` / `seamless-textures`)
├── docs/images/         # README 展示预览图
├── mcp_config.example.json
├── start_photocraft_mcp.ps1
└── PROJECT_STATE.md
```

---

## 环境要求与构建 / 测试命令

- **环境**：Windows x64 / Rust Toolchain (`cargo`, `rustc`) + MSVC Build Tools + Python 3.10+
- **说明**：在多核 Intel 14 代主机上执行 ThinLTO Release 构建时，如遇 `rustc_driver` 偶发访问冲突，可将构建进程绑定至 E-core（`ProcessorAffinity = 0xFFFF0000`）。

### 1. 独立引擎测试与构建 (`craft-studio/`)
```powershell
Set-Location craft-studio
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo build --release -p craft-studio-cli
```

### 2. PhotoCraft 桌面端与 CLI 测试与构建 (`photocraft/`)
```powershell
$env:CRAFT_I18N_DIR = (Resolve-Path craft-i18n).Path
Set-Location photocraft
cargo xtask layers
cargo xtask panel-commands
cargo xtask i18n-report
cargo test -j 2 -p photocraft-ui-egui --lib ui_studio
cargo test -j 2 -p photocraft-ui-egui --lib studio_project
cargo test -j 2 -p photocraft-automation --lib server::tests
cargo build --release -j 4 -p photocraft -p photocraft-cli
```

### 3. Python 设计引擎单测 (`design_engine/`)
```powershell
python -m unittest discover -s design_engine -v
```

### 4. 一键启动实时 MCP 桌面工作室
```powershell
# 复制 mcp_config.example.json 并替换 <REPO_ROOT> 后启动：
.\start_photocraft_mcp.ps1
```

---

## 许可说明

详见 [LICENSE](LICENSE)。本仓库为私有工程仓库，所有新增源码、引擎、Skill 与案例资产均保留所有权利；上游开源基础组件遵循附带的 `LICENSE-MIT`、`LICENSE-APACHE`、`NOTICE` 及 `OFL-*.txt` 声明。
