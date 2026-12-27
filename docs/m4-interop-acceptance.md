# M4 · 存档互操作验收（2026-12-28）

依据 AGENTS.md §5 与 §8 M4 的验收口径：**C++ 版写 → Rust 读**，**Rust 写 → C++ 读**，
`user*.dat` 与 `.v4` 均需成立。

## 结论

| 方向 | 结果 |
|---|---|
| C++ 写 → Rust 读（.v4） | 通过：新增 3 个 2026-12 由当前 C++ 版写出的中局存档，连同 13 个旧 fixture 全部解析并逐字节往返 |
| C++ 写 → Rust 读（user*.dat / users.dat） | 通过：新增 user1/2/3-latest.dat 与三档案 users-latest.dat，全部解析，重写后二次写出稳定 |
| Rust 写 → C++ 读（.v4） | 通过：在当前 C++ 版可执行文件上实际加载 Rust 改写过的存档（见下） |
| Rust 写 → C++ 读（user3.dat） | 通过：C++ 主菜单显示 Rust 改写的 LEVEL 1-5，关卡内金币 $123,450（Rust 写入 level=5, coins=12345） |

验收证据（不提交，含游戏画面）：`target/m4_interop_evidence.png`。

## 修复的兼容缺口

`ZombieTail::sync` 的写端原来用 `if sync.remaining() >= 4` 判断是否写
`mZombatarHeadReanimID`（SaveGame.cpp:851），但 `DataSync::remaining()` 在写模式下恒为 0，
导致 Rust 写出的僵尸尾部永远只有 288 字节，缺少当前 C++ 写出的最后 4 字节字段。

修复（`crates/pvz-core/src/save/tails.rs`）：

- `ZombieTail` 增加 `has_zombatar_head_reanim_id: bool`：这不是磁盘字段，而是记录读入的尾部宽度。
- 读：剩余 ≥ 4 字节时读取该字段并标记 true；否则标记 false。
- 写：新构造的 tail 默认 true（按当前 C++ 的 292 字节布局写出）；读入的旧 288 字节 tail
  在字段仍为 0 时保持 288 字节，保证旧 fixture 逐字节往返；字段非 0 时强制写出 292 字节，绝不丢值。
- `tests/entity_tails.rs` 的僵尸尾宽度断言放宽为 288 或 292。

## 新增真机 fixture（共 7 个）

均逐字节复制自 C++ 版 2026-12-14 ~ 2026-12-27 写出的
`%APPDATA%/io.github.wszqkzqk/PvZPortable/userdata/`：

| fixture | 来源文件 | 说明 |
|---|---|---|
| `game1_30.v4` | game1_30.v4 | 模式 30（Whack-a-Zombie），档案 1 |
| `game2_30.v4` | game2_30.v4 | 模式 30，档案 2 |
| `game3_0.v4` | game3_0.v4 | 模式 0（Adventure），档案 3 |
| `user1-latest.dat` | user1.dat | 当前格式档案 1（3702 B） |
| `user2-latest.dat` | user2.dat | 当前格式档案 2（1502 B） |
| `user3-latest.dat` | user3.dat | 档案 3（886 B） |
| `users-latest.dat` | users.dat | 三档案列表（45 B） |

测试见 `crates/pvz-core/tests/latest_cpp_saves.rs`。

## Rust 写 → C++ 读实测方法

- C++ 版：`G:\Games\Plants Vs Zombies\pvz-portable-windows-msvc-x64-static.exe`（2026-12-17）。
- 用 `-savedir` 指向 `target/cpp_interop` 隔离，不触碰用户真实 AppData。

1. **.v4 字段修改**：用 Rust `BoardSave::from_bytes` 读入 `game3_0.v4`，把 `base.sun_money` 改为 777，
   写出 `game3_0.v4` 后由 C++ 版经主菜单 Adventure 进入。C++ 显示 `CONTINUE GAME?`，
   界面阳光为 **777**，加载成功。
2. **292 字节僵尸尾**：把 `game1_31.v4`（8 只活僵尸）的所有僵尸 tail 升级为
   `has_zombatar_head_reanim_id = true`（每只 +4 字节，共 169738 B），改名为 `game3_0.v4`。
   C++ 版同样显示 `CONTINUE GAME?`，并成功恢复存档里的整场阵型（含僵尸），证明 292 字节
   tail 可被当前 C++ 读取。
3. **user*.dat**：用 Rust `PlayerInfo` 读 `user3-latest.dat`，改 `level = 5`、`coins = 12345`，
   写出 `user3.dat`。C++ 版主菜单显示 `LEVEL 1-5`，关卡内金币显示 `$123,450`。

## 一个非缺陷的字节差异

最新 `user1-latest.dat` 的 Zombatar 尾部中 20 字节 mini-game flags 全为 0，
但当前 C++ 读取时丢弃该字段、写出时按 `mChallengeRecords[0x0F + i] > 0` 重算
（PlayerInfo.cpp:167, 202-207）。Rust 行为与之一致，因此这类旧数据的读→写会让 flags
字节发生变化；测试按 C++ 语义断言（推导一致、二次写出稳定），而不是要求与旧文件逐字节相等。

## 回归

- `cargo test --workspace`：106 组测试全部通过。
- 改动文件（tails.rs / entity_tails.rs / latest_cpp_saves.rs）`cargo fmt --check` 无差异；
  clippy 对改动文件无新增告警（pvz-core 其余既有 clippy 项不在本次范围）。
