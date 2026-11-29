# AGENTS.md — PvZ-Portable Rust 重写 · AI 代理工作指南

> 本文件面向在本仓库工作的 AI 编码代理（Claude Code、Codex、DSH 等）与人类协作者。
> 目标：把 C++ 版 PvZ-Portable（`cpp/src/` 下约 11 万行自有代码）重写为 Rust，**平台仅支持 Windows 与 Linux**。

---

## 1. 项目背景速览

- 本仓库当前是 **C++20 的 PvZ GOTY 复刻**（CMake + vcpkg），Rust 重写代码**不与 C++ 混编**，另建独立 Cargo workspace（本仓库）。
- C++ 代码是唯一的行为规格来源：**没有设计文档，`cpp/src/Lawn/*.cpp` 就是规格**。翻译时逐函数对照，不确定语义必须读 C++ 源码，禁止凭 PvZ 常识臆造。
- 不含任何游戏资产；运行时从用户自备的 `main.pak` + `properties/` 加载。
- 许可：C++ 部分为 LGPL-3.0（部分文件含 PopCap 框架派生代码，标记 `LicenseRef-PopCap`）。Rust 重写是**干净室重写**：参考行为、不复制约 25 行以上的连续代码；新代码许可证由用户决定，默认建议 LGPL-3.0 保持一致。每个 .rs 文件保留 SPDX 头。

## 2. 技术栈（已定稿，不要擅自更换）

| 领域 | 选型 |
|---|---|
| 窗口 + 输入 | winit 0.30 |
| 渲染 | wgpu |
| 音频播放 | kira |
| 解码 | kira 内建（symphonia 系：ogg/wav/flac）+ mp3 crate；MO3 用 libopenmpt-sys（feature 可选，可后置） |
| 数学 | glam |
| 图像 | image |
| 字体 | fontdue（TTF）+ 自研位图字体（原版 ImageFont 是从贴图裁字形的图像字体，fontdue 不覆盖） |
| 二进制序列化 | byteorder 手写（存档必须字节级兼容） |
| YAML | serde_yaml（.v4 <-> YAML） |
| XML | quick-xml 或 roxmltree（properties 资源定义） |
| 实体管理 | 自研 `DataArray<T>`（slot-map，见 §5，**不用 slotmap crate**） |
| 跨平台路径 | dirs |
| 线程 | std::thread + crossbeam-channel |
| 错误处理 | thiserror（库 crate）+ anyhow（应用层） |
| 日志 | tracing |
| 测试 | insta 快照测试 + 自研确定性回放黄金测试 |

平台目标仅 `x86_64-pc-windows-msvc`（另测 gnu 亦可）、`x86_64-unknown-linux-gnu`。**禁止**为 macOS/Android/iOS/WASM/Switch 添加代码或 cfg 分支。

## 3. Cargo Workspace 结构

```text
pvz-rs/
├── crates/
│   ├── pvz-core/    # 纯游戏逻辑：Board/Zombie/Plant/Projectile/Coin/LawnMower/GridItem、
│   │                #   Challenge、ZenGarden、CutScene、存档读写、确定性RNG、DataArray
│   │                #   ⚠️ 禁止依赖 winit/wgpu/kira/image解码/任何平台API —— 必须可无头运行
│   ├── pvz-asset/   # paklib(.pak 虚拟FS)、properties XML、Definition 反射式加载、
│   │                #   reanim/particle/trail 定义 → 强类型结构体
│   ├── pvz-reanim/  # Reanimator + PvzpParticle + EffectSystem + Trail + Attachment
│   │                #   输出顶点/变换/颜色指令流，不直接调 GPU
│   ├── pvz-render/  # wgpu 渲染器：纹理图集、instanced quad 批次、混合模式、位图字体、FilterEffect
│   ├── pvz-audio/   # kira 封装：foley 映射、Music 状态机（对应 src/Lawn/System/Music.cpp）
│   ├── pvz-ui/      # Widget/Screen 重写（重写而非翻译，见 §6）
│   └── pvz-app/     # winit 事件循环、main、dirs 路径、main.cpp/LawnApp.cpp 装配逻辑
└── xtask/           # 回放黄金测试运行器、资源校验等构建辅助
```

依赖方向（单向，禁止反向）：`app → {ui, render, audio, reanim, asset, core}`；`reanim → {asset, core}`；`ui → {core, asset}`。

## 4. 源码 ↔ Rust 对照表（翻译时的查找索引）

| C++ | Rust 去处 | 备注 |
|---|---|---|
| `cpp/src/ConstEnums.h`（67 个 enum） | `pvz-core/src/enums.rs` | 全部转 `#[derive(Clone, Copy, ...)]` + 显式判别值 + `TryFrom`；存档里以 i32 序列化的枚举必须保留数值 |
| `cpp/src/GameConstants.h` | `pvz-core/src/constants.rs` | `constexpr int` → `pub const i32`，值逐个核对 |
| `cpp/src/Lawn/Board.*` | `pvz-core/src/board/` | 9500 行，按 Update/Draw/输入/波次拆多文件 |
| `cpp/src/Lawn/Zombie.cpp`（10700 行） | `pvz-core/src/zombie/` | 按行为簇拆：移动/攻击/特殊类型/状态机 |
| `cpp/src/Lawn/Plant.cpp`、`Projectile.cpp`、`Coin.cpp`、`LawnMower.cpp`、`GridItem.cpp`、`SeedPacket.cpp` | `pvz-core/src/` 对应模块 | |
| `cpp/src/Lawn/Challenge.cpp`（5300 行） | `pvz-core/src/challenge/` | |
| `cpp/src/Lawn/ZenGarden.cpp`、`CutScene.cpp` | `pvz-core/src/` | |
| `cpp/src/Lawn/System/SaveGame.cpp` | `pvz-core/src/save/` | 见 §5 兼容契约 |
| `cpp/src/PvzpLib/*` | `pvz-reanim/` | Reanimator 是数据驱动骨骼动画 |
| `cpp/src/SexyAppFramework/graphics/*` | `pvz-render/`（GPU 化） | SWTri 的 48 个软件光栅函数**不要翻译**，GPU blend state 等价替代 |
| `cpp/src/SexyAppFramework/widget/*` | `pvz-ui/`（重写） | 见 §6 |
| `cpp/src/SexyAppFramework/misc/*` | 分散：MTRand→core、XMLParser→asset、RegEmu→app 的设置存储 | |
| `cpp/src/SexyAppFramework/paklib/*` | `pvz-asset/src/pak.rs` | 仅 600 行，直接翻译 |
| `cpp/src/SexyAppFramework/sound/SDL-Mixer-X` | **不翻译**，kira + 解码 crate 替代 | |
| `cpp/scripts/pvzp-v4-converter.py` | 字段规格书 | 其枚举表/CHUNK_TYPES 直接作为 Rust 结构体定义依据 |
| `cpp/tools/` | 不翻译 | 构建期工具 |

## 5. 不可破坏的兼容契约（最高优先级）

1. **DataArray ID 编码**：高 16 位 generation-key + 低 16 位 slot-index；`mNextKey` 初始为 **1001**；`DATA_ARRAY_MAX_SIZE = 65536`。该编码被序列化进存档，**必须逐位复刻**（自研约 300 行，不要用 slotmap crate 的默认 generation）。
2. **.v4 中局存档**：magic `PVZP_SAVE4\0\0`、24 字节头、CHUNK_TYPES 1-20、zlib 压缩、跨端可读。验收：C++ 版写 → Rust 读；Rust 写 → C++ 读。
3. **user*.dat 全局存档**（profile/进度/金币/禅境花园）：字节级兼容，含 2038 问题的处理方式。
4. **确定性回放**：同输入 → 同实体序列。RNG 自研 MTRand 等价实现，跨语言向量测试；`pvz-core` 全部 f32 显式运算，禁止依赖未定义浮点行为。
5. **多语言/版本资源兼容**：`properties/pvz-portable.xml` override 机制要保留。

## 6. 翻译与编码规则

- **一次翻译一个函数簇**，翻译前先读 C++ 原文并写下行为要点注释；大文件（Zombie/Board/Challenge/Plant）禁止一次性整文件翻译。
- C++ 的 `float` → `f32`、`int` → `i32`（存档相关字段严禁 isize/usize——平台字长差异）；坐标/尺寸统一 i32（原版像素整数制），物理模拟量 f32。
- 原版隐式截断/负数取整语义（C++ 整除向零截断）在 Rust 用 `div_euclid`/`rem_euclid` 或显式 `as` 时必须逐一核对，注释标明。
- 裸指针图形上下文（`Graphics*`）→ `&mut Graphics` 或指令流；实体互引（`Zombie*`）→ `PvzKey` handle + 从 Board 上下文解析。
- 每个模块附 `// ref: src/Lawn/Zombie.cpp:NNNN` 溯源注释，便于人工复核。
- 不引入方案表之外的依赖；新增任何 crate 需在 PR/汇报中说明理由。
- `PVZ_DEBUG` / `DO_FIX_BUGS` / `LOW_MEMORY` → cargo feature：`pvz-debug`、`do-fix-bugs`（默认关，与 C++ 发布配置一致）。

## 7. 测试与验收

- **黄金回放测试**（`xtask`）：录制 C++ 版操作序列与每 N 帧实体快照，作为 fixture；Rust 版回放 diff。Zombie/Board 每翻译一批必须跑通。
- **存档往返测试**：见 §5.2。
- **渲染快照**：M1 起用 insta 对 reanim 帧做像素级快照（允许 ±1 容差）。
- CI（后续添加）：Windows + Linux 双平台 `cargo test --workspace`、`cargo clippy -- -D warnings`、`cargo fmt --check`。
- 提交前自查：`cargo build --workspace` 无警告；新增翻译有溯源注释；契约测试未被改动。

## 8. 里程碑（按序执行，勿跳步）

- **M0**：workspace + pak 虚拟FS + image 解码 + wgpu 画一张 pak 内贴图
- **M1**：Definition 反射加载 + Reanimator 解析 + 位图字体 + 渲染快照
- **M2**：kira 封装 + foley + Music 状态机
- **M3**：DataArray + Board + Plant/Zombie/Projectile/种子槽/阳光 + 确定性回放
- **M4**：存档（user*.dat 读、.v4 读写）互操作验收
- **M5**：TitleScreen/GameSelector/SeedChooser/Store/Almanac/ZenGarden，冒险模式可通关
- **M6**：Challenge/CutScene/Zombatar/回放录制/设置持久化

## 9. 代理行为约定

- 动手前先读对应的 C++ 源文件；本文件 §4 的对照表只是地图，不是替代品。
- 不修改 `cpp/src/`（C++）下的任何文件；如发现 C++ 行为疑点，记录到汇报里而不是顺手"修复"。
- 不提交二进制资产；fixture（回放/快照）放入 `tests/fixtures/` 并说明来源。
- 遇到规格不明（原版行为歧义）时：查 `pvzp-v4-converter.py` 字段表 → 查 C++ 注释与 `+0x..` 偏移注释 → 询问用户，三级顺序处理。
- 完成一个翻译批次后，汇报应包含：翻译的 C++ 行区间、对应新文件、测试结果、发现的语义疑点清单。
