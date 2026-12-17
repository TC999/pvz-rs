# MO3 Loader 移植 · 第二阶段：设计与规划

> 前置：第一阶段依赖分析见 [phase1-dependency-analysis.md](phase1-dependency-analysis.md)。
> 本阶段目标：设计 Rust 数据结构、把容器解析/解压/模块解析分离、设计单元测试、明确各采样格式处理方式。

---

## 1. 已落地的 crate 结构

新建独立 crate **crates/pvz-mo3**（纯 std，headless，不依赖 kira；已登记到 workspace members）。

| 文件 | 对应 C++ | 状态 |
|---|---|---|
| src/cursor.rs | FileReader 读取面（最小化） | ✅ 已实现 |
| src/container.rs | MO3ContainerHeader + ValidateHeader | ✅ 已实现 |
| src/header.rs | MO3FileHeader + MO3HeaderFlags | ✅ 已实现 |
| src/envelope.rs | MO3Envelope + MO3EnvelopeFlags | ✅ 已实现 |
| src/instrument.rs | MO3Instrument + XMVibrato + flags | ✅ 已实现 |
| src/sample.rs | MO3Sample + MO3SampleFlags | ✅ 已实现 |
| src/lz.rs | MO3FileReaderBuffer（LZ 解压） | ✅ 已实现 |
| src/delta.rs | UnpackMO3DeltaSample/Prediction + Params | ✅ 已实现 |
| src/module.rs | ReadMO3 装配（Module 中间表示） | ⏳ 第三阶段 |
| src/ogg.rs / src/mp3.rs | Ogg / MP3 采样后端 | ⏳ 第三阶段 |
| src/pattern.rs | effTrans 命令映射 | ⏳ 第三阶段 |

**设计原则**：独立 Rust 数据类型（不复用 OpenMPT 结构，满足要求 4）；安全 Rust；解析逐字段做边界检查，失败返回 None/Err，绝不忽略错误；采样解码与播放分离（pvz-mo3 只产出 PCM，kiro/kira 播放留在上层）。

---

## 2. 数据结构设计（已实现）

所有二进制结构体与 C++ 逐字段对应，字段名 snake_case，并保留：

- 大小常量：`SIZE`（不等于 C++ MPT_BINARY_STRUCT 时会测试失败）
- 解析入口：`parse(&mut Cursor) -> Option<Self>`，按结构体声明顺序读取
- flag 常量：独立常量结构（如 Mo3HeaderFlags::IS_IT）
- 方向：只做"字节 -> 结构体"；把结构体转换为模块模型（对应 C++ ConvertToMPT*）放到第三阶段的中间表示层。

| Rust 类型 | 大小 | 对应 C++ | 关键字段 |
|---|---|---|---|
| Mo3ContainerHeader | 8 | MO3ContainerHeader | magic, version, music_size |
| Mo3FileHeader | 422 | MO3FileHeader | channels/orders/patterns/tracks/instruments/samples、flags、CHN 表、MIDI 宏 |
| Mo3Envelope | 106 | MO3Envelope | flags, num_nodes, 25 个节点 |
| Mo3Instrument | 826 | MO3Instrument | sample_map[120][2]、3 个包络、xm vibrato、MIDI、NNA/PPS/PPC/DCT/DCA、swing、cutoff/resonance |
| Mo3Sample | 41 | MO3Sample | freq_finetune、transpose、panning、length、loop、flags、compressed_size、encoder_delay |

flag 映射要点：
- Header：IS_IT/IS_S3M/IS_MOD/IS_MTM 决定 MODTYPE；INSTRUMENT_MODE；LINEAR_SLIDES；S3M_AMIGA_LIMITS；MOD_VBLANK 等。
- Header 判定 MODTYPE 的优先级（C++ 890-898）：IT > S3M > MOD > MTM > XM。
- Sample 压缩位：SMP_COMPRESSION_MASK = 0xF000；MPEG=0x1000、OGG=0x3000、SHARED_OGG=0x7000、DELTA=0x2000、DELTA_PREDICTION=0x4000、OPL=0x8000。

---

## 3. 三层分离

1. **容器解析**（container/header/envelope/instrument/sample）：只做字节布局解析与校验，无副作用。
2. **解压**（lz/delta）：纯算法，独立可测。LZ 对应 MO3FileReaderBuffer（增量状态机，保留跨调用状态）；delta 对应 UnpackMO3Delta*。
3. **模块解析**（第三阶段 module.rs）：复用 1、2，装配为自研 Module/Instrument/Sample/Pattern 中间表示。
4. **采样解码后端**（第三阶段）：把采样数据解码成 PCM（Vec<i16>）。
5. **播放**（不在本 crate）：上层 pvz-audio/pvz-app 用 kira 输出；满足"采样解码与 Tracker 播放逻辑分离"。

---

## 4. 单元测试规划

### 已实现（15 个，全通过，cargo test -p pvz-mo3）

| 模块 | 用例 | 覆盖 |
|---|---|---|
| container | parse_and_validate_ok | 正常 8 字节头、version=3 |
| container | validate_rejects_bad_magic | magic 校验 |
| container | validate_rejects_bad_size | music_size<=422 拒绝 |
| container | validate_rejects_version_over_5 | version>5 拒绝 |
| header | size_is_422 | 结构体大小 |
| header | parse_roundtrip_preserves_fields | 全字段解析正确、消费 422 字节 |
| header | parse_short_input_fails | 短输入失败（边界） |
| lz | empty_target_produces_empty | 0 长度 |
| lz | literal_only_stream | 纯字面流 |
| lz | back_reference_stream | 压缩引用（长度/位移控制位） |
| lz | eof_when_source_too_short | 源不足报错 |
| lz | invalid_back_reference_is_corrupt | 越界回引用识别 |
| lz | cross_fill_resume_state | 分两次 fill 的状态续传 |
| delta | truncated_stream_is_error | 空/截断位流报错（4 种变体） |
| delta | short_stream_is_error | 短位流不卡死 |

### 第三阶段待补

- envelope/instrument/sample 的 parse roundtrip 与大小测试（106/826/41）。
- 模块装配（Module）测试：人工构造最小 MO3（容器 + LZ + 头 + order + track + pattern）。
- 采样解码：delta / Ogg / MP3 的已知向量；未压缩 PCM。
- 端到端：真实 mainmusic.mo3 / mainmusic_hihats.mo3（来自 main.pak/sounds，不提交二进制；测试通过环境变量/路径定位；缺失时 skip 而非失败）。
- LZ/delta 边界与 fuzz：长度、偏移、整数溢出、解压大小上限。

---

## 5. 采样格式处理策略

| 格式 | flags | 处理方式 | 状态 |
|---|---|---|---|
| 未压缩 PCM | compression==0 && compressed_size==0 | 8/16bit、LE、signed、mono/stereoSplit，直接读 | 第三阶段（SampleIO 子集） |
| Delta | 0x2000 | unpack_mo3_delta_8/16 | ✅ 核心已实现 |
| Delta prediction | 0x4000 | unpack_mo3_delta_prediction_8/16 | ✅ 核心已实现 |
| Ogg Vorbis | 0x3000 | 第三阶段用 Vorbis 解码（symphonia 或 lewton），解码为 PCM | 待接 |
| Shared Ogg | 0x7000 | 借用另一采样的 Ogg 头（v>=5，sharedHeader 偏移）再解码 | 待接 |
| MPEG | 0x1000 | 先用 MPEGFrame 剔除 LAME info 帧，处理 encoderDelay，再解码 | 待接 |
| OPL 音色 | 0x8000 | PvZ 不用；可跳过或报不支持 | 可选 |
| 复制采样 | compressed_size<0 | 复制另一采样（this+offset） | 第三阶段 |
| 不支持 codec | 其他 | 记录告警（对应 AddToLog），不 panic | 第三阶段 |

**Ogg 后端选择建议**：stb_vorbis 路径更简单（无 vorbisfile 回调/不涉及 serial 重映射）；Rust 可用 symphonia（kira 已用 symphonia 系）或 lewton。shared Ogg 需要把共享头的页 + 数据页拼接，再做 Vorbis 解码。**在采样层一次解码为 PCM**，不把解码放到播放线程。

**MP3 后端选择建议**：先 MPEGFrame 解析（已翻译于 MPEGFrame.cpp）判断 LAME info 帧、encoderDelay；解码用 mp3 crate / symphonia；与 Kira 解耦。

**依赖最小化**：Ogg/MP3 解码 crate 只在第三阶段加入，且加在 pvz-mo3 的可选 feature 下；核心容器/解压/delta 保持零外部依赖。

---

## 6. 与 Kira 的边界

- pvz-mo3 暴露：解析后的 Module、Instrument、Sample；提供采样 PCM 解码（Vec<i16>）。
- 播放层（pvz-audio / pvz-app）通过 kira 读取这些 PCM（内存 PlaybackStream / StaticSoundData），与 OpenMPT 引擎完全无关。
- 当前 kira 已启用 ogg/vorbis/mp3/flac/wav/pcm，第三阶段可按需选其中一种 Vorbis/MP3 解码路径并在采样层复用或自接。

---

## 7. 第三阶段（逐模块 RIIR）待办

1. module.rs：实现 ReadMO3 主流程（容器 → LZ → 头 → order/track/pattern → 乐器/采样头 → 采样数据），构建 Module 中间表示（自研数据结构）。
2. pattern.rs：effTrans 命令映射表（C++ 1002-1084 完整规格）。
3. 采样后端：未压缩 PCM、Ogg（含 shared header）、MP3（含 LAME/encoderDelay）、duplicate sample。
4. 边界检查完善：所有长度/偏移/解压大小/整数溢出；不忽略错误。
5. 测试：补齐上述测试矩阵，跑真实 PvZ 两个 MO3 文件。


---

## 8. 第三阶段（逐模块 RIIR）完成情况

- module.rs：完整装配流程（容器 → LZ → 头部 → order → track/pattern → 乐器 → 采样头 → 版本块 → 采样数据），构建自研 Module 中间表示。
- pattern.rs：effTrans 命令映射表 + per-track 事件解析。
- 采样后端：未压缩 PCM、delta、delta-prediction、duplicate sample、Ogg Vorbis（lewton）、MP3（minimp3 + MPEGFrame LAME-info 帧剔除 + encoderDelay）。
- 真实文件端到端：
  - mainmusic.mo3（v1, XM, 30ch, 200 pattern, 82 乐器, 199 采样）— Ogg + delta-prediction 采样全部解码。
  - mainmusic_hihats.mo3（v0, XM, 30ch, 200 pattern, 56 乐器, 57 采样）— MP3 采样全部解码。
  - 集成测试 tests/real_pvz.rs 在 main.pak 存在时自动跑（PVZ_MAIN_PAK 可覆盖路径），缺失跳过；不提交二进制资产。
- 质量：cargo build 无警告、cargo clippy -D warnings 通过、19 个测试全绿（18 单元 + 1 真实文件）、cargo fmt 通过。
- 新增依赖（说明）：lewton（Ogg Vorbis，纯 Rust）、minimp3（MP3，纯 Rust）— 仅在采样解码层，headless，与播放解耦。
- 剩余（后续）：shared Ogg 共享头（v>=5）、OPL 音色（PvZ 不使用）、MP3/OGG 解码异常时的精确告警、pattern 命令的完整特殊映射。

---

## 9. kira 播放接入（第四阶段）

- pvz-audio 新增 headless Tracker 音序器（src/mo3.rs）：
  - `SampleBackend` trait：register_sample / play(sample, rate, vol, pan, loop) / stop。
  - `Mo3Player`：按 order/pattern 推进 tick，读取每行事件，把 note+instrument 映射到采样并触发 play（含音高 playback_rate、音量、pan、note-cut 停止）。
  - 3 个单元测试（触发、行/order 推进、keyoff 停止）用 mock backend，确定性。
- kira 后端示例（examples/kira_play.rs）：
  - `PcmDecoder` 实现 kira `Decoder` trait，把解码后的 i16 PCM 喂给 `StreamingSoundData`（kira 不支持从自定义 Decoder 构造 StaticSoundData，且 StreamingSoundData 不可 Clone，故缓存 PCM 用 Arc，每次 note-on 重建流）。
  - 完整管线：pvz_mo3::parse_module → Mo3Player（SampleBackend）→ kira AudioManager（play + set_playback_rate 变调 + volume/pan）。
  - 运行时需音频设备（cpal）；编译验证通过（`cargo build -p pvz-audio --example kira_play`），实际出声需在 app 侧接入 winit 主循环并驱动 tick。
- 采样解码与 Tracker 播放分离（需求 6）：pvz-mo3 只产出 Module + PCM；pvz-audio 负责音序（headless，可测）；kira 仅作为后端 trait 实现。

---

## 10. app 侧集成（winit 主循环 + 音乐触发）

- pvz-audio：Mo3Player 重构为**纯事件输出**（每 tick 返回 [Mo3Event]，不持后端），与 SampleBackend 解耦。
- pvz-app/audio.rs：
  - KiraBackend 增加 MO3 采样播放：PcmDecoder（实现 kira Decoder，把解码后 i16 PCM 喂 StreamingSoundData）+ mo3_register/mo3_play/mo3_stop，复用同一个 AudioManager。
  - Mo3Session：持有解码的 Module（Box::leak 提供 'static 引用给 Mo3Player）+ 每 channel handle；tick() 把 Mo3Player 事件转发给 KiraBackend。
  - AudioSystem 增加 mo3 会话；music("MAIN_MUSIC") 启动 tracker 播放；audio_tick() 每 10ms 驱动 Mo3Player；STOP_MUSIC 停止。
- pvz-app/assets.rs：sound_bank 注入主音乐 MO3（sounds/mainmusic.mo3 → MAIN_MUSIC、mainmusic_hihats.mo3 → MAINMUSIC_HIHATS），因 C++ 音乐层直接加载 MO3 不经 SOUND_ 资源表。
- 验证：tests/audio.rs 新增用例确认 sound_bank 含 MAIN_MUSIC 且是可解析的 MO3（采样大多解码）。
- 质量：pvz-audio / pvz-mo3 clippy（--no-deps -D warnings）干净；pvz-app 全部测试通过；改动 crate fmt 通过。运行时实际出声需音频设备。
- 说明：仓库 pvz-core / pvz-render 存在**既有** clippy 错误（WIP），非本移植引入。

---

## 11. 采样循环与效果命令

- 采样循环：kira `StreamingSoundSettings::loop_region` 应用到 `KiraBackend::mo3_play`；MO3 采样的 loop_start/loop_end（帧）转为 `Region`（PlaybackPosition::Samples）喂给 kira。
- 效果命令（pvz-audio Mo3Player，headless 可测）：
  - Speed（改变每行 tick 数）与 Tempo（BPM，供 app 定时）。
  - Volume（音量和音量列）→ per-channel 音量。
  - Tone portamento（滑音）：从当前音高向新音符平滑改变 playback_rate，通过新增的 `Mo3Event::Rate` 每 tick 下发。
- app 侧：`KiraBackend::mo3_set_rate` 对运行中的 voice 调用 `set_playback_rate`；`Mo3Session.tick` 处理 `Rate` 事件。
- 测试：mo3 模块 6 个用例（触发、行推进、keyoff、speed、volume、portamento）全绿；pvz-audio / pvz-mo3 clippy 干净；pvz-app audio 集成测试通过。
