# MO3 Loader 移植 · 第一阶段：依赖分析

> 目标文件：`openmpt/soundlib/Load_mo3.cpp`（2044 行）
> 目的：把 MO3 容器解析/解压/模块解析从 C++ 移植到安全 Rust（RIIR），最终经 Kira 输出音频。
> 本阶段**只做分析，不改任何源码**。目标测试文件：PvZ 原版 `mainmusic.mo3`、`mainmusic_hihats.mo3`（位于 `main.pak/sounds`）。

---

## 0. 结论速览

`Load_mo3.cpp` 可拆成三层：

| 层 | 内容 | 对 MO3 必需性 | 移植方式 |
|---|---|---|---|
| **MO3 容器与解压核心** | 容器头、`MO3FileReaderBuffer` LZ 解压、delta 解压、MP3 帧头解析、Ogg 页解析 | ✅ 必需 | 逐函数翻译，边界检查 |
| **OpenMPT 模块模型** | `CSoundFile`、`ModSample/ModInstrument/ModCommand/InstrumentEnvelope`、`SampleIO`、全部 flag/枚举、`FileReader`/`mpt::IO` 基础设施 | 🔶 必需，但语义要映射到 Rust 自研表示 | 不翻译类型本身，只翻译**数据布局与转换语义** |
| **可选音频后端** | libvorbis/vorbisfile、stb_vorbis、libmpg123、Media Foundation | ⭕ 后端可替换 | Rust 用 kira 系 crate（symphonia/ogg）+ `mp3` crate 替代，保持接口边界 |

**关键判断**：真正属于“MO3 格式逻辑”的代码约占 60%，其余是 OpenMPT 模块模型与可替换解码后端。Rust 侧**不需要**完整 CSoundFile 模型，只需把 MO3 还原成一个“模块+采样”的中间表示（可参考本文件 `ConvertToMPT*` 目标结构的最小化版本）。

---

## 1. 文件内部结构（行区间）

| 行区间 | 内容 | 分类 |
|---|---|---|
| 15–63 | include 与条件编译开关 | 依赖 |
| 67–109 | `MO3FileHeader`（422B）＋ flags 枚举 | 🟢 容器核心 |
| 112–154 | `MO3Envelope`（106B）＋ `ConvertToMPT` | 🟢 容器核心 |
| 157–263 | `MO3Instrument`（826B）＋ `ConvertToMPT` | 🟢 容器核心 |
| 266–351 | `MO3Sample`（41B）＋ `ConvertToMPT` | 🟢 容器核心 |
| 354–364 | `MO3SampleInfo`（Ogg 共享头两遍读取辅助） | 🟢 容器核心 |
| 367–405 | 解压宏 `READ_CTRL_BIT` / `DECODE_CTRL_BITS` | 🟢 容器核心 |
| 408–563 | `MO3FileReaderBuffer`（LZ 流式解压缓冲） | 🟢 容器核心（最关键） |
| 566–613 | `MO3Delta8BitParams` / `MO3Delta16BitParams` | 🟢 采样解码核心 |
| 617–659 | `UnpackMO3DeltaSample` | 🟢 采样解码核心 |
| 663–713 | `UnpackMO3DeltaPredictionSample` | 🟢 采样解码核心 |
| 720–789 | `VorbisfileFilereader{Read,Seek,Tell}`（回调用） | ⭕ 可选后端（vorbisfile） |
| 792–799 | `MO3ContainerHeader`（8B） | 🟢 容器核心 |
| 802–819 | `ValidateHeader` | 🟢 容器核心 |
| 822–835 | `CSoundFile::ProbeFileHeaderMO3` | 🟢 入口 |
| 838–2044 | `CSoundFile::ReadMO3` 主流程 | 🟢 主流程（内嵌大量转换） |

---

## 2. include 依赖清单（全部 4 组）

### 2.1 直接 include（第 15–60 行）

| 头文件 | 提供内容 | 分类 |
|---|---|---|
| `"stdafx.h"` | OpenMPT 统一预编译头，引入 mpt 基础 | 🔶 OpenMPT 基础设施 |
| `"Loaders.h"` | Loader 公共 helper（`ReadOrderFromFile` 等） | 🔶 基础设施 |
| `"../common/ComponentManager.h"` | 组件/动态加载管理 | ⭕ 可选后端管理 |
| `"mpt/io/base.hpp"`、`io.hpp`、`io_stdstream.hpp` | 文件 I/O 抽象 | 🔶 基础设施 |
| `"mpt/io_read/filedata_base_unseekable_buffer.hpp"` | `FileDataUnseekableBuffer`（LZ 缓冲基类） | 🟢 解压基础设施 |
| `"Tables.h"` | `AutoVibratoIT2XM[8]` 表（Tables.cpp:641） | 🔶 常量表 |
| `"../common/version.h"` | `Version` / `MPT_V` | 🔶 版本号 |
| `"mpt/audio/span.hpp"` | `audio_span_interleaved/planar` | ⭕ 采样拷贝辅助 |
| `"MPEGFrame.h"` | `MPEGFrame` 帧头解析 | 🟢 采样解码核心 |
| `"OggStream.h"` | `Ogg::PageInfo`、`ReadPageAndSkipJunk`、`UpdatePageCRC` | 🟢 采样解码核心（vorbis 路径） |
| `<vorbis/codec.h>`、`<vorbis/vorbisfile.h>` | libvorbis/vorbisfile（条件 `MPT_WITH_VORBIS`） | ⭕ 可选后端 |
| `<stb_vorbis/stb_vorbis.c>` | stb_vorbis（条件 `MPT_WITH_STBVORBIS`） | ⭕ 可选后端 |
| `"openmpt/soundbase/Copy.hpp"` | `CopyAudio` | ⭕ 采样拷贝辅助 |

### 2.2 条件编译开关（Rust 移植需关注）

| 宏 | 含义 | 影响 |
|---|---|---|
| `MPT_WITH_VORBIS` | 启用 libvorbis | 定义采样解码走哪条路径 |
| `MPT_WITH_VORBISFILE` | 启用 vorbisfile | 与上者共同启用 Ogg 两遍路径 |
| `MPT_WITH_STBVORBIS` | 启用 stb_vorbis | 无 vorbisfile 时的备选 Ogg 路径 |
| `MODPLUG_TRACKER` | 桌面版 tracker（非 libopenmpt） | 控制 MTM→S3M 转换分支 |
| `MPT_WITH_MPG123` | libmpg123 | `ReadMP3Sample` 内部 |

> Rust 移植：Ogg 路径用 stb_vorbis 语义等价（symphonia `ogg` demuxer 或 `lewton`），**不需要** vorbisfile 的回调层，可大幅简化。

---

## 3. 外部符号 → 定义位置 → 必需性分类

### 3.1 🟢 MO3 必需核心（直接翻译）

| 符号 | 定义位置 | 说明 |
|---|---|---|
| `MO3ContainerHeader` | 本文件 792 | magic/version/musicSize |
| `MO3FileHeader` | 本文件 67 | 422B 全模块头 |
| `MO3Envelope` / `MO3Instrument` / `MO3Sample` | 本文件 112/157/266 | 二进制结构体 + 转换 |
| `MO3FileReaderBuffer` | 本文件 408 | **LZ 变长位移解压**，逐位状态机 |
| `UnpackMO3DeltaSample` / `UnpackMO3DeltaPredictionSample` | 本文件 617/663 | delta / delta-prediction 解压 |
| `MO3Delta8BitParams` / `MO3Delta16BitParams` | 本文件 566/584 | delta 参数（shift/dhInit/Decode） |
| `MPEGFrame` | `MPEGFrame.cpp:89`（构造），`MPEGFrame.h:19` | MP3 帧头解析：frameSize/numSamples/isLAME，用于剔除 LAME info 帧 |
| `Ogg::ReadPageAndSkipJunk` / `UpdatePageCRC` / `PageInfo` | `OggStream.cpp:153/173`，`OggStream.h:64/67` | Ogg 页解析 + CRC 重算（shared-header Ogg 场景） |
| `SampleIO`（仅未压缩 PCM 分支） | `SampleIO.h:27`，`SampleIO.cpp:35` | 8/16bit LE 有符号 PCM 读取 |

### 3.2 🔶 OpenMPT 模块模型 / 基础设施（不翻译类型，翻译语义）

| 符号 | 定义位置 | 说明 |
|---|---|---|
| `CSoundFile` | `Sndfile.h` | 巨型宿主类，含全部成员 |
| `FileReader` / `FileCursor` / `MemoryFileReader` | `common/FileReader.h:148`，`src/mpt/io_read/filecursor.hpp:40` | 游标式只读文件访问 |
| `mpt::IO::FileDataUnseekableBuffer` | `src/mpt/io_read/filedata_base_unseekable_buffer.hpp:32` | 解压缓冲基类 |
| `FileCursorTraitsFileData` | `src/mpt/io_read/filecursor_traits_filedata.hpp:27` | 游标特征 |
| `ModSample` / `ModInstrument` / `InstrumentEnvelope` | `soundlib/ModSample.h`、`ModInstrument.h:45` | 模块采样/乐器/包络模型 |
| `ModCommand` | `soundlib/ModCommand.h` | 模式事件（note/instr/command） |
| `MIDIMacroConfigData` | `soundlib/MIDIMacros.h:84` | MIDI 宏配置 |
| `VibratoType` / `EffectCommand` / `NewNoteAction` / `DuplicateCheckType` / `DuplicateNoteAction` | `soundlib/Snd_defs.h` 等 | 各枚举 |
| `MODTYPE` | `Snd_defs.h:83` | XM/IT/S3M/MOD/MTM/MPT 类型枚举 |
| `MAX_BASECHANNELS/SAMPLES/INSTRUMENTS/MIXPLUGINS` | `Snd_defs.h:62/56/57/58` | **主仓库**：192/4000/256/250 |
| `CHN_* / SONG_* / ENV_* / CMD_* / VOLCMD_* / INS_*` flag | `Snd_defs.h`、`Sndfile.h` | 各类位标志 |
| `AutoVibratoIT2XM[8]` | `Tables.cpp:641` | 8 元素振动波形表 |
| `PropagateXMAutoVibrato` | `Sndfile.cpp:2137` | XM 乐器振动传播 |
| `ReadOrderFromFile<T>` | `Loaders.h:48` | order 列表读取 |
| `ReadMixPluginChunk` | `Load_it.cpp:2258` | 插件块读取 |
| `LoadExtendedInstrumentProperties` / `LoadExtendedSongProperties` / `LoadMPTMProperties` | `InstrumentExtensions.cpp:582`、`Load_it.cpp:2542/1412` | OpenMPT 扩展属性（OMPT chunk） |
| `OPLPatch` | `Snd_defs.h:771` | `std::array<uint8,12>`，OPL 音色 |
| `mpt::lshift_signed` | `src/mpt/base/arithmetic_shift.hpp:89` | 算术左移（溢出保留语义） |
| `mpt::saturate_cast` | `src/mpt/base/saturate_cast.hpp:33` | 饱和类型转换 |
| `mpt::byte_cast` | `src/mpt/base/byte_cast.hpp` | `std::byte` ↔ POD 转换 |
| `mpt::in_range` | `src/mpt/base/utility.hpp:92` | 范围判定 |
| `mpt::saturate_round` | `src/mpt/base/saturate_round.hpp` | 饱和取整 |
| `MPT_BINARY_STRUCT` | `src/openmpt/base/Endian.hpp:65` | POD 静态断言 |
| `MagicLE` | `src/openmpt/base/Endian.hpp` 附近 | 小端 4 字符常量 |
| `MPT_UFORMAT / MPT_AFORMAT / MPT_V` | `version.h:216` 等 | 格式化/版本宏 |
| `NOTE_MIN / NOTE_KEYOFF / NOTE_NOTECUT / NOTE_FADE` | `Snd_defs.h` | 音符常量 |
| `MidiFirstChannel / MidiNoChannel` | `soundlib` | MIDI 通道常量 |
| `ImpulseTrackerPortaVolCmd[10]` | `Tables` 或 `Snd_defs` | IT porta 音量查找表 |
| `GetNumChannels/Instruments/Samples`、`AllocateInstrument`、`AllocateSample`、`SetEffectCommand`、`SetVolumeCommand`、`AddToLog`、`SetAdlib`、`Convert` | `Sndfile.h` / `ModInstrument.h` / `ModSample.h` | CSoundFile/实体方法 |

### 3.3 ⭕ 可选音频后端（Rust 用解码 crate 替代）

| 符号 | 定义位置 | 说明 |
|---|---|---|
| `ov_open_callbacks / ov_read_float / ov_info / ov_streams / ov_clear` | libvorbisfile | Ogg 解码（vorbisfile 路径） |
| `stb_vorbis_open_pushdata / stb_vorbis_decode_frame_pushdata / stb_vorbis_get_error / stb_vorbis_close` | stb_vorbis | Ogg 解码（stb 路径） |
| `ReadMP3Sample` | `SampleFormatMP3.cpp:239` | MP3 解码（内部用 libmpg123） |
| `ReadMediaFoundationSample` | `SampleFormatMediaFoundation.cpp:289` | Windows Media Foundation MP3 |
| `CopyAudio` | `soundbase/Copy.hpp` | 平面↔交错采样拷贝 |
| `ComponentManager` | `common/ComponentManager.h` | 动态加载 vorbis 等 |

---

## 4. 主流程 `ReadMO3` 解码步骤（移植蓝本）

```
1. 读 MO3ContainerHeader，ValidateHeader
   - magic=="MO3"，musicSize ∈ (sizeof(MO3FileHeader), 0x2000'0000)，version<=5
2. version>=5：读 compressedSize（LZ 流字节数），校验 CanRead
3. 构造 MO3FileReaderBuffer 对 music chunk 做 LZ 解压 → FileReader
4. 读 songName / songMessage（两个 null 结尾字符串）
5. 读 MO3FileHeader，边界校验 numChannels/restartPos/numInstruments/numSamples
6. 由 flags 判定 MODTYPE（isIT→IT, isS3M→S3M, isMOD→MOD, isMTM→MTM, else XM）
7. 初始化全局参数（速度/节拍/全局音量/preAmp/线性滑音等 flag）
8. 通道音量/声相，sfx/Zxx MIDI 宏
9. 读 order（0xFF=分隔 0xFE=结束）
10. 读 track 分配表 + 每 track 长度 + track 数据（LZ 内已解压）
11. 逐 pattern 用 effTrans 命令表把 MO3 命令号 → CMD/VOLCMD 翻译
12. 读乐器（XM 乐器名/振动；IT 采样模式时仍跳读乐器头）
13. 读采样头（v>=5 含 filename + shared Ogg header 引用）
14. v>=5 后置块：插件、VERS/PRHI/MIDI/OMPT(PNAM/CNAM/扩展属性/MPTM)
15. 定位采样数据起点（v<5：靠 UnpackedSuccessfully+SourcePosition；v>=5：12+compressedSize）
16. 第一遍：未压缩 PCM 直接读；压缩采样记 chunk
17. 第二遍：逐采样解码
    - duplicate sample：compressedSize<0 拷贝另一采样
    - delta / deltaPrediction → UnpackMO3Delta*
    - Ogg / sharedOgg → vorbis/stb 解码
    - MPEG → MPEGFrame 剔除 LAME info 帧后解码，处理 encoderDelay
    - OPL → OPLPatch
```

---

## 5. MO3 版本与压缩方式

### 5.1 容器版本（version 0–5，均被接受）

| 版本 | 关键差异（代码注释体现） |
|---|---|
| <5 | 采样/乐器无 `filename`；频率用 finetune 公式 `8363*2^((freq+1408)/1536)`；无 shared Ogg；采样数据起点靠解压完成位置 |
| 5 | 新增 `compressedSize`；乐器/采样各多一个 null 字符串 `filename`；`sharedOgg` 采样类型（共享 vorbis 头）；频率按 Hz（`frequencyIsHertz`） |

### 5.2 采样压缩方式（`MO3Sample::flags`）

| 标志位 | 值 | 说明 |
|---|---|---|
| `smp16Bit` | `0x01` | 16bit 采样 |
| `smpLoop/PingPong/Sustain/SustainPingPong` | `0x10/0x20/0x100/0x200` | 循环类型 |
| `smpStereo` | `0x400` | 立体声（LLL..RRR 分离） |
| `smpCompressionMPEG` | `0x1000` | MP3 压缩 |
| `smpCompressionOgg` | `0x3000` | Ogg 压缩 |
| `smpSharedOgg` | `0x7000` | Ogg 共享 vorbis 头 |
| `smpDeltaCompression` | `0x2000` | delta + 压缩 |
| `smpDeltaPrediction` | `0x4000` | delta prediction + 压缩 |
| `smpOPLInstrument` | `0x8000` | OPL 音色数据 |
| `smpCompressionMask` | `0xF000` | 压缩位掩码 |

### 5.3 三种独立压缩算法

1. **LZ 变长位移解压**（`MO3FileReaderBuffer`）：控制位流，0=字面字节，1=压缩串；长度/位移用变长位编码，带 `-1` 相对指针复用。
2. **delta / delta-prediction**（`UnpackMO3Delta*`）：一阶 delta 或带预测的 delta，逐位解码，8/16bit 参数化。
3. **有损编解码**（Ogg Vorbis / MP3 / OPL 音色）：由外部解码器处理。

---

## 6. PvZ 目标文件初判（待第二阶段确认）

- `mainmusic.mo3` / `mainmusic_hihats.mo3` 由 Un4seen MO3 编码，通常是 **IT-based** 模块（`isIT` flag），version 多为 3 或 4。
- 采样多为 **Ogg（`smpCompressionOgg`）或 delta（`smpDeltaCompression`）**；`mainmusic_hihats.mo3` 是打击乐采样集。
- Rust 移植可优先支持：Ogg（symphonia/lewton）与 delta 两种主流路径；MP3/OPL/sharedOgg 作为次要路径。
- 具体版本需在第二阶段用真实文件核对。

---

## 7. 第一阶段结论 → 第二阶段建议

1. **可安全翻译**（不依赖 OpenMPT 模型）：容器头、`MO3FileReaderBuffer` LZ 解压、`UnpackMO3Delta*`、`MPEGFrame`、`OggStream` 页解析。这些是无状态/自包含算法。
2. **需定义 Rust 中间表示**：把 `ConvertToMPT*` 的语义映射到自研 Module/Instrument/Sample/Envelope 结构。
3. **需替换基础设施**：`FileReader` → 自研只读游标；`mpt::IO` 基类 → Rust trait（`ReadUint8/Uint16LE/Uint32LE/ReadStruct/ReadChunk/ReadNullString/GetPinnedView` 等）；解码后端 → kira 系 crate。
4. **边界检查重点**：LZ 解压窗口/长度、delta 位流、`compressedSize`/`musicSize`/chunk 长度校验、`16*chunk` 采样长度上限、`len>=musicSize` 保护。
5. 单元测试可对 `MO3ContainerHeader`+LZ 解压与 delta 解压做**独立向量测试**，再对两个 PvZ 真实文件做端到端。
