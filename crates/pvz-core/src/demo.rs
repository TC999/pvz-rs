//! Deterministic replay recording: the `.dmo` command stream and container.
//!
//! Clean-room translation of the demo half of `SexyAppFramework`:
//! - the bit-packed command stream (`Buffer::WriteNumBits` / `ReadNumBits`,
//!   Buffer.cpp:281-424), where bits are written **least-significant first**
//!   into a growing byte vector and `ReadNumBits` sign-extends when asked,
//! - `SexyAppBase::WriteDemoTimingBlock` (1998-2014) and
//!   `PrepareDemoCommand` (2021-2045): the 4-bit tick delta plus the
//!   short/long command header,
//! - the record sites in `platform/default/Input.cpp:335-500`,
//! - `ProcessDemo`'s decode switch (2047-2218),
//! - the container (`WriteDemoBuffer` 626-683 / `ReadDemoBuffer` 462-581).
//!
//! Container layout (all little endian):
//!
//! ```text
//! u32 fileId      0x42BEEF78
//! u32 version     6
//! u32 randSeed    the recording's MTRand seed
//! u64 startTime   wall clock at session start
//! i32 tzOffset    recorder's local time minus UTC, seconds
//! u16 + bytes     program version tag (may be empty)
//! u32 + bytes     marker block: u32 count, then (u16 len + bytes, u32 tick)
//! u32             mUpdateCount at save time (ignored by playback)
//! bytes           the command stream
//! ```
//!
//! The recorder never writes to a file; it produces the byte image so
//! `pvz-app` can persist it and the golden tests can diff it.

// =====================================================================
// Bit packing (Buffer.cpp:281-424)
// =====================================================================

/// The write side of `Buffer`: bits are appended least-significant first.
/// // ref: class Buffer (mData / mWriteBitPos / mDataBitSize)
#[derive(Debug, Clone, Default)]
pub struct BitWriter {
    data: Vec<u8>,
    bit_pos: usize,
    /// ref: mDataBitSize — the highest written bit, so trailing zero bits
    /// inside the last byte are not counted when the length is rounded up
    bit_size: usize,
}

impl BitWriter {
    pub fn new() -> Self {
        Self::default()
    }

    /// ref: WriteNumBits (281-293)
    pub fn write_num_bits(&mut self, value: i32, bits: i32) {
        for bit in 0..bits {
            if self.bit_pos.is_multiple_of(8) {
                self.data.push(0);
            }
            if (value & (1i32 << bit)) != 0 {
                self.data[self.bit_pos / 8] |= 1 << (self.bit_pos % 8);
            }
            self.bit_pos += 1;
        }
        self.bit_size = self.bit_size.max(self.bit_pos);
    }

    /// ref: WriteByte (266-279) — the byte lands at the current bit offset.
    pub fn write_byte(&mut self, value: u8) {
        if self.bit_pos.is_multiple_of(8) {
            self.data.push(value);
        } else {
            let offset = self.bit_pos % 8;
            self.data[self.bit_pos / 8] |= value << offset;
            self.data.push(value >> (8 - offset));
        }
        self.bit_pos += 8;
        self.bit_size = self.bit_size.max(self.bit_pos);
    }

    /// ref: WriteBoolean (310-313)
    pub fn write_boolean(&mut self, value: bool) {
        self.write_byte(u8::from(value));
    }

    /// ref: WriteUInt32 (321-327)
    pub fn write_u32(&mut self, value: u32) {
        for shift in [0, 8, 16, 24] {
            self.write_byte((value >> shift) as u8);
        }
    }

    /// ref: WriteString (334-339) — u16 length + raw bytes
    pub fn write_string(&mut self, value: &str) {
        self.write_byte(value.len() as u8);
        self.write_byte((value.len() >> 8) as u8);
        for byte in value.as_bytes() {
            self.write_byte(*byte);
        }
    }

    pub fn write_bytes(&mut self, bytes: &[u8]) {
        for byte in bytes {
            self.write_byte(*byte);
        }
    }

    /// ref: GetDataLen (504-507) — rounded up to whole bytes
    pub fn len(&self) -> usize {
        self.bit_size.div_ceil(8)
    }

    pub fn is_empty(&self) -> bool {
        self.bit_size == 0
    }

    /// ref: GetDataLenBits (509-512)
    pub fn len_bits(&self) -> usize {
        self.bit_size
    }

    /// The bytes the container writes out (ref: GetDataPtr + GetDataLen).
    pub fn as_bytes(&self) -> &[u8] {
        &self.data[..self.len()]
    }

    /// The raw buffer including any zero padding byte.
    pub fn raw(&self) -> &[u8] {
        &self.data
    }
}

/// The read side of `Buffer`.
/// // ref: mData / mReadBitPos
///
/// The bytes are owned so a player can outlive the buffer it was parsed from
/// (the app keeps one playback cursor across the whole frame loop).
#[derive(Debug, Clone)]
pub struct BitReader {
    data: Vec<u8>,
    bit_pos: usize,
}

impl BitReader {
    pub fn new(data: &[u8]) -> Self {
        Self {
            data: data.to_vec(),
            bit_pos: 0,
        }
    }

    pub fn from_vec(data: Vec<u8>) -> Self {
        Self { data, bit_pos: 0 }
    }

    /// ref: ReadNumBits (400-424) — little-endian bit order; `is_signed`
    /// sign-extends from the last bit read (note the C++ sign-extends only
    /// when the final bit is set, which is what `bset` holds).
    pub fn read_num_bits(&mut self, bits: i32, is_signed: bool) -> i32 {
        let byte_len = self.data.len();
        let mut value: i32 = 0;
        let mut last_set = false;
        for bit in 0..bits {
            let byte_pos = self.bit_pos / 8;
            if byte_pos >= byte_len {
                break;
            }
            last_set = (self.data[byte_pos] & (1 << (self.bit_pos % 8))) != 0;
            if last_set {
                value |= 1 << bit;
            }
            self.bit_pos += 1;
        }
        if is_signed && last_set {
            for bit in bits..32 {
                value |= 1 << bit;
            }
        }
        value
    }

    /// ref: ReadByte (372-398) — reads zero past the end instead of failing.
    pub fn read_byte(&mut self) -> u8 {
        if self.bit_pos.div_ceil(8) >= self.data.len() {
            return 0;
        }
        if self.bit_pos.is_multiple_of(8) {
            let byte = self.data[self.bit_pos / 8];
            self.bit_pos += 8;
            return byte;
        }
        let offset = self.bit_pos % 8;
        let mut byte = self.data[self.bit_pos / 8] >> offset;
        byte |= self.data[(self.bit_pos / 8) + 1] << (8 - offset);
        self.bit_pos += 8;
        byte
    }

    /// ref: ReadBoolean (426-429)
    pub fn read_boolean(&mut self) -> bool {
        self.read_byte() != 0
    }

    /// ref: ReadUInt32 (438-446)
    pub fn read_u32(&mut self) -> u32 {
        let mut value = 0u32;
        for shift in [0, 8, 16, 24] {
            value |= (self.read_byte() as u32) << shift;
        }
        value
    }

    /// ref: ReadString (453-462)
    pub fn read_string(&mut self) -> String {
        let len = self.read_byte() as usize | ((self.read_byte() as usize) << 8);
        let mut bytes = Vec::with_capacity(len);
        for _ in 0..len {
            bytes.push(self.read_byte());
        }
        String::from_utf8_lossy(&bytes).into_owned()
    }

    /// ref: AtEnd (521-525) — compared against mDataBitSize, i.e. whole bytes.
    pub fn at_end(&self) -> bool {
        self.bit_pos >= self.data.len() * 8
    }

    pub fn bit_pos(&self) -> usize {
        self.bit_pos
    }

    pub fn set_bit_pos(&mut self, pos: usize) {
        self.bit_pos = pos;
    }
}
// =====================================================================
// Command ids (SexyAppBase.h:104-133)
// =====================================================================

/// ref: the DEMO_* command ids. The short form (1-bit selector) only has
/// two values, so ids 0 and 1 collide with the short mouse commands — the
/// decoder reads the short flag first and never confuses them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum DemoCommand {
    MousePosition = 0,
    MouseButton = 1,
    ActivateApp = 2,
    Size = 3,
    KeyDown = 4,
    KeyUp = 5,
    KeyChar = 6,
    Close = 7,
    MouseEnter = 8,
    MouseExit = 9,
    LoadingComplete = 10,
    RegistryRead = 11,
    RegistryWrite = 12,
    RegistryErase = 13,
    FileExists = 14,
    FileRead = 15,
    FileWrite = 16,
    HttpResult = 17,
    Sync = 18,
    AssertStringEqual = 19,
    AssertIntEqual = 20,
    MouseWheel = 21,
    HandleComplete = 22,
    VideoData = 23,
    KeyText = 24,
    /// ref: DEMO_IDLE = 31
    Idle = 31,
}

/// ref: DEMO_FILE_ID (SexyAppBase.cpp:85)
pub const DEMO_FILE_ID: u32 = 0x42BE_EF78;
/// ref: DEMO_VERSION (86) — v6 records text input as UTF-8
pub const DEMO_VERSION: u32 = 6;

// =====================================================================
// The recorder (WriteDemoTimingBlock + the Input.cpp call sites)
// =====================================================================

/// ref: the demo-marker pair (SexyAppBase.h:326-327)
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DemoMarker {
    pub name: String,
    pub tick: u32,
}

/// The recording state. // ref: the mDemo* fields of SexyAppBase
#[derive(Debug, Clone)]
pub struct DemoRecorder {
    /// ref: mDemoBuffer
    buffer: BitWriter,
    /// ref: mUpdateCount
    pub update_count: u32,
    /// ref: mLastDemoUpdateCnt
    last_demo_update_count: u32,
    /// ref: mLastDemoMouseX / mLastDemoMouseY
    last_mouse_x: i32,
    last_mouse_y: i32,
    /// ref: mMouseIn
    mouse_in: bool,
    /// ref: mDemoMarkerList
    markers: Vec<DemoMarker>,
    /// ref: mRandSeed
    pub rand_seed: u32,
    /// ref: mDemoStartTime
    pub start_time: u64,
    /// ref: mDemoTimeZoneOffset
    pub time_zone_offset: i32,
    /// ref: mProductVersion
    pub product_version: String,
}

impl DemoRecorder {
    pub fn new(rand_seed: u32, start_time: u64, time_zone_offset: i32) -> Self {
        Self {
            buffer: BitWriter::new(),
            update_count: 0,
            last_demo_update_count: 0,
            last_mouse_x: 0,
            last_mouse_y: 0,
            mouse_in: false,
            markers: Vec::new(),
            rand_seed,
            start_time,
            time_zone_offset,
            product_version: String::new(),
        }
    }

    /// ref: WriteDemoTimingBlock (1998-2014) — the idle filler plus the
    /// 4-bit delta.
    pub fn write_timing_block(&mut self) {
        while self.update_count - self.last_demo_update_count > 15 {
            self.buffer.write_num_bits(15, 4);
            self.last_demo_update_count += 15;
            self.buffer.write_num_bits(0, 1);
            self.buffer.write_num_bits(DemoCommand::Idle as i32, 5);
        }
        let delta = (self.update_count - self.last_demo_update_count) as i32;
        self.buffer.write_num_bits(delta, 4);
        self.last_demo_update_count = self.update_count;
    }

    /// ref: the long-form command header (0 + 5-bit id)
    fn write_command(&mut self, command: DemoCommand) {
        self.write_timing_block();
        self.buffer.write_num_bits(0, 1);
        self.buffer.write_num_bits(command as i32, 5);
    }

    /// ref: RecordDemoMousePosition (335-369) — a small delta goes out as the
    /// 1-bit short command with two signed 6-bit deltas, a large jump as the
    /// absolute 12-bit form.
    pub fn record_mouse_position(&mut self, x: i32, y: i32) {
        // ref: 341-342 -- the stream stores unsigned 12-bit coords
        let x = x & 4095;
        let y = y & 4095;
        let diff_x = x - self.last_mouse_x;
        let diff_y = y - self.last_mouse_y;

        if diff_x.abs() < 32 && diff_y.abs() < 32 {
            if diff_x != 0 || diff_y != 0 {
                self.write_timing_block();
                self.buffer.write_num_bits(1, 1);
                self.buffer.write_num_bits(0, 1);
                self.buffer.write_num_bits(diff_x, 6);
                self.buffer.write_num_bits(diff_y, 6);
            }
        } else {
            self.write_command(DemoCommand::MousePosition);
            self.buffer.write_num_bits(x, 12);
            self.buffer.write_num_bits(y, 12);
        }

        self.last_mouse_x = x;
        self.last_mouse_y = y;
    }

    /// ref: the mouse button record (438-443) — the short form with the
    /// 1-bit down flag and the signed 3-bit button number.
    pub fn record_mouse_button(&mut self, down: bool, button: i32) {
        self.write_timing_block();
        self.buffer.write_num_bits(1, 1);
        self.buffer.write_num_bits(1, 1);
        self.buffer.write_num_bits(i32::from(down), 1);
        self.buffer.write_num_bits(button, 3);
    }

    /// ref: 445-450 -- a synthetic mouse-enter before a click outside
    pub fn record_mouse_enter(&mut self) {
        self.write_command(DemoCommand::MouseEnter);
        self.mouse_in = true;
    }

    /// ref: SDL_MOUSEWHEEL (454-459)
    pub fn record_mouse_wheel(&mut self, scroll: i32) {
        self.write_command(DemoCommand::MouseWheel);
        self.buffer.write_num_bits(scroll.clamp(-128, 127), 8);
    }

    /// ref: SDL_KEYDOWN (469-472)
    pub fn record_key_down(&mut self, key_code: i32) {
        self.write_command(DemoCommand::KeyDown);
        self.buffer.write_num_bits(key_code, 8);
    }

    /// ref: SDL_KEYUP (486-490)
    pub fn record_key_up(&mut self, key_code: i32) {
        self.write_command(DemoCommand::KeyUp);
        self.buffer.write_num_bits(key_code, 8);
    }

    /// ref: the synthesized ASCII char after a key down (477-482)
    pub fn record_key_char(&mut self, ch: u8) {
        self.write_command(DemoCommand::KeyChar);
        self.buffer.write_num_bits(0, 1);
        self.buffer.write_num_bits(ch as i32, 8);
    }

    /// ref: SDL_TEXTINPUT (496-499) — the whole UTF-8 string
    pub fn record_key_text(&mut self, text: &str) {
        self.write_command(DemoCommand::KeyText);
        self.buffer.write_string(text);
    }

    /// ref: the focus records (395-401)
    pub fn record_activate_app(&mut self, active: bool) {
        self.write_command(DemoCommand::ActivateApp);
        self.buffer.write_num_bits(i32::from(active), 1);
    }

    /// ref: the minimize records (384-393)
    pub fn record_size(&mut self, minimized: bool) {
        self.write_command(DemoCommand::Size);
        self.buffer.write_boolean(minimized);
    }

    /// ref: the window enter/leave records (403-414)
    pub fn record_mouse_enter_or_exit(&mut self, enter: bool) {
        if self.mouse_in == enter {
            return;
        }
        self.write_command(if enter {
            DemoCommand::MouseEnter
        } else {
            DemoCommand::MouseExit
        });
        self.mouse_in = enter;
    }

    /// ref: DemoAddMarker (763-774) — recorded at the current tick.
    pub fn add_marker(&mut self, name: &str) {
        self.markers.push(DemoMarker {
            name: name.to_string(),
            tick: self.update_count,
        });
    }

    /// ref: the DEMO_CLOSE record written on shutdown (1578-1579)
    pub fn record_close(&mut self) {
        self.write_command(DemoCommand::Close);
    }

    /// ref: 1701-1702
    pub fn record_loading_complete(&mut self) {
        self.write_command(DemoCommand::LoadingComplete);
    }

    /// ref: 4141-4142
    pub fn record_video_data(&mut self, windowed: bool, refresh_rate: u8) {
        self.write_command(DemoCommand::VideoData);
        self.buffer.write_boolean(windowed);
        self.buffer.write_byte(refresh_rate);
    }

    /// ref: 1389-1406 -- the file-write record with its success bit
    pub fn record_file_write(&mut self, success: bool) {
        self.write_command(DemoCommand::FileWrite);
        self.buffer.write_num_bits(i32::from(success), 1);
    }

    /// ref: 1452-1477 -- the file-read record with its success bit
    pub fn record_file_read(&mut self, success: bool) {
        self.write_command(DemoCommand::FileRead);
        self.buffer.write_num_bits(i32::from(success), 1);
    }

    /// ref: 1518-1520
    pub fn record_file_exists(&mut self, exists: bool) {
        self.write_command(DemoCommand::FileExists);
        self.buffer.write_num_bits(i32::from(exists), 1);
    }

    /// ref: 1233-1256 -- the registry read record, type + length + payload
    pub fn record_registry_read(&mut self, found: bool, ty: u32, payload: &[u8]) {
        self.write_command(DemoCommand::RegistryRead);
        self.buffer.write_num_bits(i32::from(found), 1);
        if found {
            self.buffer.write_u32(ty);
            self.buffer.write_u32(payload.len() as u32);
            if ty == 4 && payload.len() == 4 {
                self.buffer.write_u32(u32::from_le_bytes([
                    payload[0], payload[1], payload[2], payload[3],
                ]));
            } else {
                self.buffer.write_bytes(payload);
            }
        }
    }

    /// ref: 1042-1055 -- the registry write record
    pub fn record_registry_write(&mut self, success: bool) {
        self.write_command(DemoCommand::RegistryWrite);
        self.buffer.write_num_bits(i32::from(success), 1);
    }

    /// ref: 1122-1135 -- the registry erase record
    pub fn record_registry_erase(&mut self, success: bool) {
        self.write_command(DemoCommand::RegistryErase);
        self.buffer.write_num_bits(i32::from(success), 1);
    }

    /// ref: DemoSyncBuffer (685-712) — a length-prefixed byte blob
    pub fn record_sync(&mut self, payload: &[u8]) {
        self.write_command(DemoCommand::Sync);
        self.buffer.write_u32(payload.len() as u32);
        self.buffer.write_bytes(payload);
    }

    /// ref: DemoAssertStringEqual (738-761)
    pub fn record_assert_string_equal(&mut self, value: &str) {
        self.write_command(DemoCommand::AssertStringEqual);
        self.buffer.write_string(value);
    }

    /// ref: DemoAssertIntEqual (775-793)
    pub fn record_assert_int_equal(&mut self, value: i32) {
        self.write_command(DemoCommand::AssertIntEqual);
        self.buffer.write_u32(value as u32);
    }

    pub fn buffer(&self) -> &BitWriter {
        &self.buffer
    }

    pub fn markers(&self) -> &[DemoMarker] {
        &self.markers
    }
}
// =====================================================================
// Playback (ProcessDemo 2047-2218)
// =====================================================================

/// One decoded demo command.
#[derive(Debug, Clone, PartialEq)]
pub enum DemoEvent {
    MouseMove {
        x: i32,
        y: i32,
    },
    MouseButton {
        down: bool,
        button: i32,
    },
    MouseWheel(i32),
    KeyDown(i32),
    KeyUp(i32),
    KeyChar(u8),
    KeyText(String),
    ActivateApp(bool),
    Size(bool),
    MouseEnter,
    MouseExit,
    LoadingComplete,
    VideoData {
        windowed: bool,
        refresh_rate: u8,
    },
    Close,
    Idle,
    /// A game-logic command the caller must consume: the decoder rewinds to
    /// the command header so the next `next_event` call returns the same
    /// command after the game has processed it.
    /// // ref: 2199-2209
    Queued(GameLogicCommand),
}

/// The commands whose payload belongs to the game, not the widget layer.
/// // ref: the DEMO_REGISTRY_* / DEMO_FILE_* / DEMO_SYNC / DEMO_ASSERT_* group
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GameLogicCommand {
    RegistryGetSubKeys,
    RegistryRead,
    RegistryWrite,
    RegistryErase,
    FileExists,
    FileRead,
    FileWrite,
    Sync,
    AssertStringEqual,
    AssertIntEqual,
    HandleComplete,
}

/// ref: PrepareDemoCommand (2021-2045) — the tick delta and the header.
///
/// Returns `(tick_delta, is_short, command_num, header_bit_pos)`.
fn read_command_header(reader: &mut BitReader) -> (u32, bool, i32, usize) {
    let header_bit_pos = reader.bit_pos();
    let delta = reader.read_num_bits(4, false) as u32;
    let is_short = reader.read_num_bits(1, false) == 1;
    let command_num = if is_short {
        reader.read_num_bits(1, false)
    } else {
        reader.read_num_bits(5, false)
    };
    (delta, is_short, command_num, header_bit_pos)
}

/// The playback cursor. // ref: the mDemo* read fields of SexyAppBase
#[derive(Debug, Clone)]
pub struct DemoPlayer {
    reader: BitReader,
    /// ref: mLastDemoUpdateCnt
    pub last_demo_update_count: u32,
    /// ref: mUpdateCount
    pub update_count: u32,
    /// ref: mLastDemoMouseX / mLastDemoMouseY
    pub last_mouse_x: i32,
    pub last_mouse_y: i32,
    /// ref: mDemoQueuedSince / mDemoCommandQueued
    queued_since: u32,
    command_queued: bool,
    /// ref: mDemoNeedsCommand
    needs_command: bool,
    /// The header of the command that is currently pending.
    pending_header: Option<usize>,
}

impl DemoPlayer {
    pub fn new(data: &[u8]) -> Self {
        Self {
            reader: BitReader::new(data),
            last_demo_update_count: 0,
            update_count: 0,
            last_mouse_x: 0,
            last_mouse_y: 0,
            queued_since: 0,
            command_queued: false,
            needs_command: true,
            pending_header: None,
        }
    }

    /// Playback from an owned stream (the app's parsed `.dmo`).
    pub fn from_bytes(data: Vec<u8>) -> Self {
        Self {
            reader: BitReader::from_vec(data),
            last_demo_update_count: 0,
            update_count: 0,
            last_mouse_x: 0,
            last_mouse_y: 0,
            queued_since: 0,
            command_queued: false,
            needs_command: true,
            pending_header: None,
        }
    }

    /// ref: mDemoBuffer.AtEnd()
    pub fn at_end(&self) -> bool {
        self.reader.at_end()
    }

    /// ref: 2047-2218 — the next command the stream wants to deliver, or
    /// None when the stream is exhausted or the next command is scheduled
    /// for a later tick.
    pub fn next_event(&mut self) -> Option<DemoEvent> {
        if self.needs_command {
            if self.reader.at_end() {
                return None;
            }
            let (delta, is_short, command_num, header) = read_command_header(&mut self.reader);
            self.pending_header = Some(header);
            self.last_demo_update_count += delta;
            self.needs_command = false;
            return self.dispatch(is_short, command_num);
        }
        None
    }

    /// ref: the tick gate — the C++ only delivers once `mUpdateCount >=
    /// `mLastDemoUpdateCnt`.
    pub fn ready(&self) -> bool {
        self.update_count >= self.last_demo_update_count
    }

    fn dispatch(&mut self, is_short: bool, command_num: i32) -> Option<DemoEvent> {
        self.needs_command = true;
        if is_short {
            return Some(match command_num {
                0 => {
                    let delta_x = self.reader.read_num_bits(6, true);
                    let delta_y = self.reader.read_num_bits(6, true);
                    self.last_mouse_x += delta_x;
                    self.last_mouse_y += delta_y;
                    DemoEvent::MouseMove {
                        x: self.last_mouse_x,
                        y: self.last_mouse_y,
                    }
                }
                1 => {
                    let down = self.reader.read_num_bits(1, false) != 0;
                    let button = self.reader.read_num_bits(3, true);
                    DemoEvent::MouseButton { down, button }
                }
                _ => DemoEvent::Idle,
            });
        }

        let command = match command_num {
            0 => DemoCommand::MousePosition,
            2 => DemoCommand::ActivateApp,
            3 => DemoCommand::Size,
            4 => DemoCommand::KeyDown,
            5 => DemoCommand::KeyUp,
            6 => DemoCommand::KeyChar,
            7 => DemoCommand::Close,
            8 => DemoCommand::MouseEnter,
            9 => DemoCommand::MouseExit,
            10 => DemoCommand::LoadingComplete,
            11 => DemoCommand::RegistryRead,
            12 => DemoCommand::RegistryWrite,
            13 => DemoCommand::RegistryErase,
            14 => DemoCommand::FileExists,
            15 => DemoCommand::FileRead,
            16 => DemoCommand::FileWrite,
            18 => DemoCommand::Sync,
            19 => DemoCommand::AssertStringEqual,
            20 => DemoCommand::AssertIntEqual,
            21 => DemoCommand::MouseWheel,
            23 => DemoCommand::VideoData,
            24 => DemoCommand::KeyText,
            31 => DemoCommand::Idle,
            _ => DemoCommand::Idle,
        };

        // ref: 2189-2209 -- the game-logic commands are rewound so the game
        // can consume them; a second tick without a claim means divergence.
        let game_logic = matches!(
            command,
            DemoCommand::RegistryRead
                | DemoCommand::RegistryWrite
                | DemoCommand::RegistryErase
                | DemoCommand::FileExists
                | DemoCommand::FileRead
                | DemoCommand::FileWrite
                | DemoCommand::Sync
                | DemoCommand::AssertStringEqual
                | DemoCommand::AssertIntEqual
        );
        if game_logic {
            if let Some(header) = self.pending_header {
                self.reader.set_bit_pos(header);
            }
            self.command_queued = true;
            self.queued_since = self.update_count;
            let queued = match command {
                DemoCommand::RegistryRead => GameLogicCommand::RegistryRead,
                DemoCommand::RegistryWrite => GameLogicCommand::RegistryWrite,
                DemoCommand::RegistryErase => GameLogicCommand::RegistryErase,
                DemoCommand::FileExists => GameLogicCommand::FileExists,
                DemoCommand::FileRead => GameLogicCommand::FileRead,
                DemoCommand::FileWrite => GameLogicCommand::FileWrite,
                DemoCommand::Sync => GameLogicCommand::Sync,
                DemoCommand::AssertStringEqual => GameLogicCommand::AssertStringEqual,
                DemoCommand::AssertIntEqual => GameLogicCommand::AssertIntEqual,
                _ => GameLogicCommand::HandleComplete,
            };
            return Some(DemoEvent::Queued(queued));
        }

        Some(match command {
            DemoCommand::MousePosition => {
                self.last_mouse_x = self.reader.read_num_bits(12, false);
                self.last_mouse_y = self.reader.read_num_bits(12, false);
                DemoEvent::MouseMove {
                    x: self.last_mouse_x,
                    y: self.last_mouse_y,
                }
            }
            DemoCommand::ActivateApp => {
                DemoEvent::ActivateApp(self.reader.read_num_bits(1, false) != 0)
            }
            DemoCommand::Size => DemoEvent::Size(self.reader.read_boolean()),
            DemoCommand::KeyDown => DemoEvent::KeyDown(self.reader.read_num_bits(8, false)),
            DemoCommand::KeyUp => DemoEvent::KeyUp(self.reader.read_num_bits(8, false)),
            DemoCommand::KeyChar => {
                // ref: 2156-2158 -- 1 or 2 bytes, sign-extended into a char
                let size_mult = self.reader.read_num_bits(1, false) + 1;
                let value = self.reader.read_num_bits(8 * size_mult, false);
                DemoEvent::KeyChar(value as u8)
            }
            DemoCommand::KeyText => DemoEvent::KeyText(self.reader.read_string()),
            DemoCommand::Close => DemoEvent::Close,
            DemoCommand::MouseEnter => DemoEvent::MouseEnter,
            DemoCommand::MouseExit => DemoEvent::MouseExit,
            DemoCommand::LoadingComplete => DemoEvent::LoadingComplete,
            DemoCommand::VideoData => DemoEvent::VideoData {
                windowed: self.reader.read_boolean(),
                refresh_rate: self.reader.read_byte(),
            },
            DemoCommand::MouseWheel => DemoEvent::MouseWheel(self.reader.read_num_bits(8, true)),
            DemoCommand::Idle => DemoEvent::Idle,
            _ => DemoEvent::Idle,
        })
    }

    /// ref: the divergence guard (2199-2203): a queued game-logic command
    /// that survives a full tick means the replay is out of sync.
    pub fn has_diverged(&self) -> bool {
        self.command_queued && self.update_count != self.queued_since
    }

    /// ref: the game-logic call site claiming the queued command
    /// (`PrepareDemoCommand(true)`).
    pub fn claim_queued(&mut self) -> bool {
        let claimed = self.command_queued;
        self.command_queued = false;
        self.needs_command = true;
        claimed
    }

    /// ref: the tick advance (`mUpdateCount++`).
    pub fn advance_tick(&mut self) {
        self.update_count += 1;
    }
}
// =====================================================================
// The .dmo container (WriteDemoBuffer 626-683 / ReadDemoBuffer 462-581)
// =====================================================================

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum DemoError {
    #[error("demo file is too short")]
    Truncated,
    #[error("demo file id is not 0x42BEEF78")]
    BadFileId,
    #[error("demo version {0} is not supported")]
    BadVersion(u32),
    #[error("demo marker block is malformed")]
    BadMarkers,
    #[error("demo command stream is empty")]
    EmptyStream,
}

/// A parsed `.dmo`. // ref: the fields ReadDemoBuffer fills
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DemoFile {
    pub rand_seed: u32,
    pub start_time: u64,
    pub time_zone_offset: i32,
    pub product_version: String,
    pub markers: Vec<DemoMarker>,
    /// ref: the ignored demo length word
    pub update_count: u32,
    pub stream: Vec<u8>,
}

impl DemoFile {
    /// ref: WriteDemoBuffer (626-683) — the exact byte image the C++ writes.
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(&DEMO_FILE_ID.to_le_bytes());
        out.extend_from_slice(&DEMO_VERSION.to_le_bytes());
        out.extend_from_slice(&self.rand_seed.to_le_bytes());
        out.extend_from_slice(&self.start_time.to_le_bytes());
        out.extend_from_slice(&(self.time_zone_offset as u32).to_le_bytes());

        // ref: 650-652 -- the version tag is u16 length + raw bytes
        out.extend_from_slice(&(self.product_version.len() as u16).to_le_bytes());
        out.extend_from_slice(self.product_version.as_bytes());

        // ref: 654-664 -- the marker block is length-prefixed
        let mut marker_buffer = BitWriter::new();
        marker_buffer.write_u32(self.markers.len() as u32);
        for marker in &self.markers {
            marker_buffer.write_string(&marker.name);
            marker_buffer.write_u32(marker.tick);
        }
        let marker_bytes = marker_buffer.as_bytes();
        out.extend_from_slice(&(marker_bytes.len() as u32).to_le_bytes());
        out.extend_from_slice(marker_bytes);

        // ref: 666-667 -- the update count, unused by playback
        out.extend_from_slice(&self.update_count.to_le_bytes());
        // ref: 669 -- the command stream, rounded up to whole bytes
        out.extend_from_slice(&self.stream);
        out
    }

    /// ref: ReadDemoBuffer (462-581)
    pub fn from_bytes(data: &[u8]) -> Result<Self, DemoError> {
        let mut reader = ByteCursor { data, pos: 0 };

        let file_id = reader.u32().ok_or(DemoError::Truncated)?;
        if file_id != DEMO_FILE_ID {
            return Err(DemoError::BadFileId);
        }
        let version = reader.u32().ok_or(DemoError::Truncated)?;
        if version != DEMO_VERSION {
            return Err(DemoError::BadVersion(version));
        }
        let rand_seed = reader.u32().ok_or(DemoError::Truncated)?;
        let start_time = reader.u64().ok_or(DemoError::Truncated)?;
        let time_zone_offset = reader.u32().ok_or(DemoError::Truncated)? as i32;

        let version_len = reader.u16().ok_or(DemoError::Truncated)? as usize;
        let version_bytes = reader.bytes(version_len).ok_or(DemoError::Truncated)?;
        let product_version = String::from_utf8_lossy(version_bytes).into_owned();

        // ref: 523-561 -- the marker block; a size past the remaining bytes is
        // "Invalid demo file" in the C++, which also guards `aSize >= aBytesLeft`
        let marker_size = reader.u32().ok_or(DemoError::Truncated)? as usize;
        let bytes_left = reader.data.len() - reader.pos;
        if marker_size >= bytes_left {
            return Err(DemoError::BadMarkers);
        }
        let marker_bytes = reader.bytes(marker_size).ok_or(DemoError::Truncated)?;
        let mut marker_reader = BitReader::new(marker_bytes);
        let marker_count = marker_reader.read_u32();
        let mut markers = Vec::new();
        for _ in 0..marker_count {
            if marker_reader.at_end() {
                break;
            }
            let name = marker_reader.read_string();
            let tick = marker_reader.read_u32();
            markers.push(DemoMarker { name, tick });
        }

        // ref: 563-572
        let update_count = reader.u32().ok_or(DemoError::Truncated)?;
        let remaining = reader.data.len() - reader.pos;
        if remaining == 0 {
            return Err(DemoError::EmptyStream);
        }
        let stream = reader
            .bytes(remaining)
            .ok_or(DemoError::Truncated)?
            .to_vec();

        Ok(Self {
            rand_seed,
            start_time,
            time_zone_offset,
            product_version,
            markers,
            update_count,
            stream,
        })
    }
}

/// ref: `WriteDemoBuffer` assembling the container from a live recorder.
pub fn finish_recording(recorder: &mut DemoRecorder) -> DemoFile {
    recorder.record_close();
    DemoFile {
        rand_seed: recorder.rand_seed,
        start_time: recorder.start_time,
        time_zone_offset: recorder.time_zone_offset,
        product_version: recorder.product_version.clone(),
        markers: recorder.markers().to_vec(),
        update_count: recorder.update_count,
        stream: recorder.buffer().as_bytes().to_vec(),
    }
}

struct ByteCursor<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> ByteCursor<'a> {
    fn bytes(&mut self, count: usize) -> Option<&'a [u8]> {
        let end = self.pos.checked_add(count)?;
        let slice = self.data.get(self.pos..end)?;
        self.pos = end;
        Some(slice)
    }

    fn u16(&mut self) -> Option<u16> {
        let b = self.bytes(2)?;
        Some(u16::from_le_bytes([b[0], b[1]]))
    }

    fn u32(&mut self) -> Option<u32> {
        let b = self.bytes(4)?;
        Some(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }

    fn u64(&mut self) -> Option<u64> {
        let b = self.bytes(8)?;
        Some(u64::from_le_bytes([
            b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7],
        ]))
    }
}

/// ref: IsStampedDemoFileName (583-599) — the automatic naming pattern
/// `prefix-YYYYMMDD-HHMMSS[-N].dmo` the retention sweep manages.
pub fn is_stamped_demo_file_name(prefix: &str, name: &str) -> bool {
    let stamp_len = prefix.len() + 16;
    if name.len() < stamp_len + 4 || !name.starts_with(prefix) || !name.ends_with(".dmo") {
        return false;
    }
    let bytes = name.as_bytes();
    let stamp = &name[prefix.len()..prefix.len() + 16];
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    if bytes[prefix.len()] != b'-' || bytes[prefix.len() + 9] != b'-' {
        return false;
    }
    if !digits(&stamp[1..9]) || !digits(&stamp[10..16]) {
        return false;
    }
    let suffix = &name[stamp_len..name.len() - 4];
    suffix.is_empty() || (suffix.starts_with('-') && digits(&suffix[1..]))
}

/// ref: the reserved automatic name (626-680) -- `<prefix>-YYYYMMDD-HHMMSS[-N].dmo`.
///
/// The clock is a parameter: `pvz-core` never reads the system time, exactly
/// like the save tail helpers.
pub fn automatic_demo_file_name(prefix: &str, date: DemoDate, ordinal: i32) -> String {
    let mut name = format!(
        "{prefix}-{:04}{:02}{:02}-{:02}{:02}{:02}",
        date.year, date.month, date.day, date.hour, date.minute, date.second
    );
    if ordinal > 0 {
        name.push_str(&format!("-{ordinal}"));
    }
    name.push_str(".dmo");
    name
}

/// The broken-down local clock the automatic name needs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DemoDate {
    /// full year (2026, not 126) -- the C++ formats tm_year + 1900
    pub year: i32,
    /// ref: tm_mon is 0-based; this is the 1-based month the name uses
    pub month: i32,
    /// ref: tm_mday is already 1-based
    pub day: i32,
    pub hour: i32,
    pub minute: i32,
    pub second: i32,
}

impl DemoDate {
    /// ref: 616-624 -- the sort key of the stamped name is its leading
    /// `YYYYMMDD-HHMMSS` text, so the components simply become a comparable
    /// tuple.
    pub fn stamp(&self) -> (i32, i32, i32, i32, i32, i32) {
        (
            self.year,
            self.month,
            self.day,
            self.hour,
            self.minute,
            self.second,
        )
    }

    /// Break a Unix timestamp into calendar fields.
    ///
    /// `utc_offset_seconds` is the local time's offset from UTC, so passing
    /// `+08:00` (28800) yields Hong Kong wall-clock fields. The conversion is
    /// the standard days-from-civil algorithm (Howard Hinnant's `civil_from_days`),
    /// which is exact for every date the game can produce and needs no crate.
    ///
    /// ref: the C++ calls `localtime` and formats `tm_year + 1900`, `tm_mon + 1`
    /// and `tm_mday` (3175-3179) -- this is the same result without the libc
    /// dependency, so the name is reproducible under test.
    pub fn from_unix_seconds(unix_seconds: i64, utc_offset_seconds: i32) -> Self {
        let local = unix_seconds + utc_offset_seconds as i64;
        // days since 1970-01-01, floor division so pre-epoch stamps stay correct
        let days = local.div_euclid(86_400);
        let seconds_of_day = local.rem_euclid(86_400);
        let (year, month, day) = civil_from_days(days);
        Self {
            year,
            month,
            day,
            hour: (seconds_of_day / 3600) as i32,
            minute: ((seconds_of_day % 3600) / 60) as i32,
            second: (seconds_of_day % 60) as i32,
        }
    }
}

/// Days-since-1970 to (year, month, day).
///
/// Hinnant's algorithm: shift the epoch to 0000-03-01 so leap days land at the
/// end of the cycle, then undo the shift. Valid for the whole i64 range the
/// intermediate arithmetic does not overflow.
fn civil_from_days(days: i64) -> (i32, i32, i32) {
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097; // [0, 146096]
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365; // [0, 399]
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100); // [0, 365]
    let mp = (5 * doy + 2) / 153; // [0, 11], March-based
    let d = doy - (153 * mp + 2) / 5 + 1; // [1, 31]
    let m = if mp < 10 { mp + 3 } else { mp - 9 }; // [1, 12]
    let year = if m <= 2 { y + 1 } else { y };
    (year as i32, m as i32, d as i32)
}

/// ref: `FindDemoFiles(prefix, stampedOnly)` (601-624)
///
/// Keeps the names that start with `<prefix>-` and end in `.dmo`,
/// then sorts oldest first. The C++ sort key is `(theLeadingStampText,
/// name.size(), name)` where the leading text is the first `prefix.size() + 16`
/// characters -- for a stamped name that is exactly the `YYYYMMDD-HHMMSS`
/// prefix, so the order is chronological and suffixed files (`-1`, `-2`, ...)
/// follow their base name.
pub fn find_demo_files(prefix: &str, names: &[String], stamped_only: bool) -> Vec<String> {
    let filter = format!("{prefix}-");
    let mut found: Vec<&String> = names
        .iter()
        .filter(|name| name.starts_with(&filter) && name.ends_with(".dmo"))
        .filter(|name| !stamped_only || is_stamped_demo_file_name(prefix, name))
        .collect();

    // ref: 617-622 -- the key is (leading YYYYMMDD-HHMMSS) as one string, then
    // the name length, then the name itself.
    found.sort_by(|a, b| {
        let key = |name: &String| {
            let stamp = name[..name.len().min(prefix.len() + 16)].to_string();
            (stamp, name.len(), (*name).clone())
        };
        key(a).cmp(&key(b))
    });
    found.into_iter().cloned().collect()
}

/// ref: the retention sweep (672-680) — `FindDemoFiles(prefix, true)` returns
/// the stamped names in **ascending** (oldest-first) order and the loop deletes
/// from index `limit` onward.
///
/// Quirk kept verbatim: with an ascending list the deleted tail is the *newest*
/// recordings, so the C++ keeps the `limit` oldest files and throws away the
/// fresh ones it just wrote. This function therefore returns the names to
/// delete, and those come out newest-first. Renaming it to say "keep newest"
/// would be a behaviour change, not a cleanup (AGENTS.md 9).
pub fn demo_files_to_prune(prefix: &str, files: &[String], limit: u32) -> Vec<String> {
    if limit == 0 {
        // ref: 672 -- a zero limit means never prune
        return Vec::new();
    }
    // ref: 674-678 -- FindDemoFiles(prefix, trueRev), then drop the first
    // `limit` entries, which are the ones to keep
    find_demo_files(prefix, files, true)
        .into_iter()
        .skip(limit as usize)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bits_are_written_least_significant_first() {
        let mut writer = BitWriter::new();
        writer.write_num_bits(1, 1);
        writer.write_num_bits(1, 1);
        writer.write_num_bits(1, 1);
        assert_eq!(writer.as_bytes(), &[0b0000_0111]);
        assert_eq!(writer.len(), 1);
        assert_eq!(writer.len_bits(), 3);
    }

    #[test]
    fn a_bit_writer_round_trips_through_the_reader() {
        let mut writer = BitWriter::new();
        writer.write_num_bits(5, 4);
        writer.write_num_bits(1, 1);
        writer.write_num_bits(17, 5);
        writer.write_num_bits(-3, 6);
        writer.write_u32(0xDEAD_BEEF);
        writer.write_string("hello");

        let mut reader = BitReader::new(writer.as_bytes());
        assert_eq!(reader.read_num_bits(4, false), 5);
        assert_eq!(reader.read_num_bits(1, false), 1);
        assert_eq!(reader.read_num_bits(5, false), 17);
        assert_eq!(reader.read_num_bits(6, true), -3);
        assert_eq!(reader.read_u32(), 0xDEAD_BEEF);
        assert_eq!(reader.read_string(), "hello");
    }

    #[test]
    fn write_byte_handles_a_misaligned_position() {
        let mut writer = BitWriter::new();
        writer.write_num_bits(1, 1);
        writer.write_byte(0xFF);
        // 1 bit of 1, then eight bits of 1 shifted by one
        assert_eq!(writer.len_bits(), 9);
        let mut reader = BitReader::new(writer.as_bytes());
        assert_eq!(reader.read_num_bits(1, false), 1);
        assert_eq!(reader.read_byte(), 0xFF);
    }

    #[test]
    fn reading_past_the_end_yields_zero() {
        let mut reader = BitReader::new(&[0x01]);
        assert_eq!(reader.read_num_bits(8, false), 1);
        assert!(reader.at_end());
        assert_eq!(reader.read_byte(), 0);
    }

    #[test]
    fn signed_reads_sign_extend_from_the_last_bit() {
        let mut writer = BitWriter::new();
        writer.write_num_bits(0b100000, 6);
        let mut reader = BitReader::new(writer.as_bytes());
        assert_eq!(reader.read_num_bits(6, true), -32);

        let mut writer = BitWriter::new();
        writer.write_num_bits(0b011111, 6);
        let mut reader = BitReader::new(writer.as_bytes());
        assert_eq!(reader.read_num_bits(6, true), 31);
    }

    #[test]
    fn the_timing_block_writes_the_tick_delta() {
        let mut recorder = DemoRecorder::new(1, 0, 0);
        recorder.update_count = 3;
        recorder.write_timing_block();
        let mut reader = BitReader::new(recorder.buffer().as_bytes());
        assert_eq!(reader.read_num_bits(4, false), 3);
        assert_eq!(recorder.last_demo_update_count, 3);
    }

    #[test]
    fn a_long_gap_is_filled_with_idle_commands() {
        let mut recorder = DemoRecorder::new(1, 0, 0);
        recorder.update_count = 40;
        recorder.write_timing_block();
        // 40 > 15, so two idle fillers (15 + 15) leave a delta of 10
        let mut reader = BitReader::new(recorder.buffer().as_bytes());
        for _ in 0..2 {
            assert_eq!(reader.read_num_bits(4, false), 15);
            assert_eq!(reader.read_num_bits(1, false), 0);
            assert_eq!(reader.read_num_bits(5, false), DemoCommand::Idle as i32);
        }
        assert_eq!(reader.read_num_bits(4, false), 10);
        assert_eq!(recorder.last_demo_update_count, 40);
    }

    #[test]
    fn a_small_mouse_move_uses_the_short_form() {
        let mut recorder = DemoRecorder::new(1, 0, 0);
        recorder.record_mouse_position(10, 20);
        let mut reader = BitReader::new(recorder.buffer().as_bytes());
        assert_eq!(reader.read_num_bits(4, false), 0, "tick delta");
        assert_eq!(reader.read_num_bits(1, false), 1, "short form");
        assert_eq!(reader.read_num_bits(1, false), 0, "mouse move");
        assert_eq!(reader.read_num_bits(6, true), 10);
        assert_eq!(reader.read_num_bits(6, true), 20);
    }

    #[test]
    fn a_large_jump_uses_the_absolute_form() {
        let mut recorder = DemoRecorder::new(1, 0, 0);
        recorder.record_mouse_position(500, 300);
        let mut reader = BitReader::new(recorder.buffer().as_bytes());
        assert_eq!(reader.read_num_bits(4, false), 0);
        assert_eq!(reader.read_num_bits(1, false), 0, "long form");
        assert_eq!(
            reader.read_num_bits(5, false),
            DemoCommand::MousePosition as i32
        );
        assert_eq!(reader.read_num_bits(12, false), 500);
        assert_eq!(reader.read_num_bits(12, false), 300);
    }

    #[test]
    fn a_zero_delta_mouse_move_writes_nothing() {
        let mut recorder = DemoRecorder::new(1, 0, 0);
        recorder.record_mouse_position(0, 0);
        assert!(recorder.buffer().is_empty());
    }

    #[test]
    fn mouse_coordinates_wrap_to_twelve_bits() {
        let mut recorder = DemoRecorder::new(1, 0, 0);
        recorder.record_mouse_position(4100, 0);
        assert_eq!(recorder.last_mouse_x, 4100 & 4095);
    }

    #[test]
    fn a_mouse_button_records_the_down_flag_and_button() {
        let mut recorder = DemoRecorder::new(1, 0, 0);
        recorder.record_mouse_button(true, 2);
        let mut reader = BitReader::new(recorder.buffer().as_bytes());
        assert_eq!(reader.read_num_bits(4, false), 0);
        assert_eq!(reader.read_num_bits(1, false), 1);
        assert_eq!(reader.read_num_bits(1, false), 1);
        assert_eq!(reader.read_num_bits(1, false), 1, "down");
        assert_eq!(reader.read_num_bits(3, true), 2);
    }

    #[test]
    fn keys_and_text_round_trip_through_the_player() {
        let mut recorder = DemoRecorder::new(7, 0, 0);
        recorder.record_key_down(42);
        recorder.record_key_up(42);
        recorder.record_key_char(b'a');
        recorder.record_key_text("hi");

        let stream = recorder.buffer().as_bytes().to_vec();
        let mut player = DemoPlayer::new(&stream);
        assert_eq!(player.next_event(), Some(DemoEvent::KeyDown(42)));
        assert_eq!(player.next_event(), Some(DemoEvent::KeyUp(42)));
        assert_eq!(player.next_event(), Some(DemoEvent::KeyChar(b'a')));
        assert_eq!(player.next_event(), Some(DemoEvent::KeyText("hi".into())));
        // ref: the C++ Buffer tracks mDataBitSize as whole bytes, so the
        // padding bits of the last byte decode as a zero-delta mouse move.
        // The port reproduces that instead of hiding it.
        assert_eq!(
            player.next_event(),
            Some(DemoEvent::MouseMove { x: 0, y: 0 })
        );
        assert_eq!(player.next_event(), None);
    }

    #[test]
    fn a_mouse_move_round_trips_through_the_player() {
        let mut recorder = DemoRecorder::new(1, 0, 0);
        recorder.record_mouse_position(100, 200);
        recorder.record_mouse_position(110, 205);
        let stream = recorder.buffer().as_bytes().to_vec();
        let mut player = DemoPlayer::new(&stream);
        assert_eq!(
            player.next_event(),
            Some(DemoEvent::MouseMove { x: 100, y: 200 })
        );
        assert_eq!(
            player.next_event(),
            Some(DemoEvent::MouseMove { x: 110, y: 205 })
        );
    }

    #[test]
    fn the_wheel_clamps_and_round_trips() {
        let mut recorder = DemoRecorder::new(1, 0, 0);
        recorder.record_mouse_wheel(200);
        let stream = recorder.buffer().as_bytes().to_vec();
        let mut player = DemoPlayer::new(&stream);
        assert_eq!(player.next_event(), Some(DemoEvent::MouseWheel(127)));
    }

    #[test]
    fn the_window_records_round_trip() {
        let mut recorder = DemoRecorder::new(1, 0, 0);
        recorder.record_activate_app(true);
        recorder.record_size(true);
        recorder.record_mouse_enter_or_exit(true);
        recorder.record_mouse_enter_or_exit(false);
        recorder.record_loading_complete();
        recorder.record_video_data(true, 60);
        recorder.record_close();

        let stream = recorder.buffer().as_bytes().to_vec();
        let mut player = DemoPlayer::new(&stream);
        assert_eq!(player.next_event(), Some(DemoEvent::ActivateApp(true)));
        assert_eq!(player.next_event(), Some(DemoEvent::Size(true)));
        assert_eq!(player.next_event(), Some(DemoEvent::MouseEnter));
        assert_eq!(player.next_event(), Some(DemoEvent::MouseExit));
        assert_eq!(player.next_event(), Some(DemoEvent::LoadingComplete));
        assert_eq!(
            player.next_event(),
            Some(DemoEvent::VideoData {
                windowed: true,
                refresh_rate: 60
            })
        );
        assert_eq!(player.next_event(), Some(DemoEvent::Close));
    }

    #[test]
    fn mouse_enter_is_deduplicated_against_the_tracked_state() {
        let mut recorder = DemoRecorder::new(1, 0, 0);
        recorder.record_mouse_enter_or_exit(true);
        recorder.record_mouse_enter_or_exit(true);
        let mut player = DemoPlayer::new(recorder.buffer().as_bytes());
        assert_eq!(player.next_event(), Some(DemoEvent::MouseEnter));
        // the trailing padding bits decode as a zero-delta mouse move
        assert_eq!(
            player.next_event(),
            Some(DemoEvent::MouseMove { x: 0, y: 0 })
        );
        assert_eq!(player.next_event(), None);
    }

    #[test]
    fn a_game_logic_command_is_queued_and_rewound() {
        let mut recorder = DemoRecorder::new(1, 0, 0);
        recorder.record_file_exists(true);
        let stream = recorder.buffer().as_bytes().to_vec();
        let mut player = DemoPlayer::new(&stream);
        assert_eq!(
            player.next_event(),
            Some(DemoEvent::Queued(GameLogicCommand::FileExists))
        );
        assert!(player.claim_queued());
        // the header was rewound, so the same command comes back
        assert_eq!(
            player.next_event(),
            Some(DemoEvent::Queued(GameLogicCommand::FileExists))
        );
    }

    #[test]
    fn a_queued_command_that_survives_a_tick_diverges() {
        let mut recorder = DemoRecorder::new(1, 0, 0);
        recorder.record_sync(&[1, 2, 3]);
        let stream = recorder.buffer().as_bytes().to_vec();
        let mut player = DemoPlayer::new(&stream);
        assert_eq!(
            player.next_event(),
            Some(DemoEvent::Queued(GameLogicCommand::Sync))
        );
        assert!(!player.has_diverged());
        player.advance_tick();
        assert!(player.has_diverged());
    }

    #[test]
    fn the_container_round_trips() {
        let mut recorder = DemoRecorder::new(0x1234_5678, 1_700_000_000, -28_800);
        recorder.product_version = "1.2.3".into();
        recorder.update_count = 5;
        recorder.add_marker("level-1");
        recorder.record_key_down(3);
        let file = finish_recording(&mut recorder);

        let bytes = file.to_bytes();
        let back = DemoFile::from_bytes(&bytes).expect("parse");
        assert_eq!(back.rand_seed, 0x1234_5678);
        assert_eq!(back.start_time, 1_700_000_000);
        assert_eq!(back.time_zone_offset, -28_800);
        assert_eq!(back.product_version, "1.2.3");
        assert_eq!(back.markers.len(), 1);
        assert_eq!(back.markers[0].name, "level-1");
        assert_eq!(back.markers[0].tick, 5);
        assert_eq!(back.update_count, 5);
        assert!(!back.stream.is_empty());
    }

    #[test]
    fn the_container_header_is_byte_exact() {
        let file = DemoFile {
            rand_seed: 0xAABB_CCDD,
            start_time: 0x0102_0304_0506_0708,
            time_zone_offset: 3600,
            product_version: String::new(),
            markers: Vec::new(),
            update_count: 0,
            stream: vec![0xFF],
        };
        let bytes = file.to_bytes();
        assert_eq!(&bytes[0..4], &0x42BE_EF78u32.to_le_bytes());
        assert_eq!(&bytes[4..8], &6u32.to_le_bytes());
        assert_eq!(&bytes[8..12], &0xAABB_CCDDu32.to_le_bytes());
        assert_eq!(&bytes[12..20], &0x0102_0304_0506_0708u64.to_le_bytes());
        assert_eq!(&bytes[20..24], &3600u32.to_le_bytes());
        assert_eq!(&bytes[24..26], &0u16.to_le_bytes(), "empty version tag");
        assert_eq!(
            &bytes[26..30],
            &4u32.to_le_bytes(),
            "marker block = count only"
        );
        assert_eq!(&bytes[30..34], &0u32.to_le_bytes());
        assert_eq!(&bytes[34..38], &0u32.to_le_bytes(), "update count");
        assert_eq!(&bytes[38..39], &[0xFF]);
    }

    #[test]
    fn a_bad_file_id_is_rejected() {
        let mut bytes = vec![0u8; 40];
        bytes[0..4].copy_from_slice(&0x1111_1111u32.to_le_bytes());
        assert_eq!(DemoFile::from_bytes(&bytes), Err(DemoError::BadFileId));
    }

    #[test]
    fn a_wrong_version_is_rejected() {
        let file = DemoFile {
            rand_seed: 1,
            start_time: 0,
            time_zone_offset: 0,
            product_version: String::new(),
            markers: Vec::new(),
            update_count: 0,
            stream: vec![0],
        };
        let mut bytes = file.to_bytes();
        bytes[4..8].copy_from_slice(&5u32.to_le_bytes());
        assert_eq!(DemoFile::from_bytes(&bytes), Err(DemoError::BadVersion(5)));
    }

    #[test]
    fn a_truncated_file_is_rejected() {
        assert_eq!(DemoFile::from_bytes(&[0x78]), Err(DemoError::Truncated));
    }

    #[test]
    fn stamped_names_follow_the_automatic_pattern() {
        assert!(is_stamped_demo_file_name(
            "sexyapp",
            "sexyapp-20260101-120000.dmo"
        ));
        assert!(is_stamped_demo_file_name(
            "sexyapp",
            "sexyapp-20260101-120000-1.dmo"
        ));
        assert!(!is_stamped_demo_file_name(
            "sexyapp",
            "sexyapp-2026010-1120000.dmo"
        ));
        assert!(!is_stamped_demo_file_name("sexyapp", "manual.dmo"));
        assert!(!is_stamped_demo_file_name(
            "sexyapp",
            "sexyapp-20260101-120000.txt"
        ));
    }

    #[test]
    fn unix_seconds_break_into_utc_fields() {
        // 2026-12-02T00:00:00Z
        let date = DemoDate::from_unix_seconds(1_796_169_600, 0);
        assert_eq!((date.year, date.month, date.day), (2026, 12, 2));
        assert_eq!((date.hour, date.minute, date.second), (0, 0, 0));

        // the Unix epoch itself
        let date = DemoDate::from_unix_seconds(0, 0);
        assert_eq!(
            (
                date.year,
                date.month,
                date.day,
                date.hour,
                date.minute,
                date.second
            ),
            (1970, 1, 1, 0, 0, 0)
        );
    }

    #[test]
    fn a_local_offset_shifts_the_clock() {
        // 2026-12-02T00:00:00Z is 08:00 in Hong Kong
        let utc = DemoDate::from_unix_seconds(1_796_169_600, 0);
        let hk = DemoDate::from_unix_seconds(1_796_169_600, 8 * 3600);
        assert_eq!(utc.hour, 0);
        assert_eq!(hk.hour, 8);
        assert_eq!((hk.year, hk.month, hk.day), (2026, 12, 2));

        // crossing midnight backwards lands on the previous day
        let west = DemoDate::from_unix_seconds(1_796_169_600, -8 * 3600);
        assert_eq!((west.year, west.month, west.day), (2026, 12, 1));
        assert_eq!(west.hour, 16);
    }

    #[test]
    fn leap_days_and_year_ends_round_trip() {
        // 2024-02-29T12:34:56Z
        let date = DemoDate::from_unix_seconds(1_709_210_096, 0);
        assert_eq!((date.year, date.month, date.day), (2024, 2, 29));
        assert_eq!((date.hour, date.minute, date.second), (12, 34, 56));

        // 1999-12-31T23:59:59Z
        let date = DemoDate::from_unix_seconds(946_684_799, 0);
        assert_eq!((date.year, date.month, date.day), (1999, 12, 31));
        assert_eq!((date.hour, date.minute, date.second), (23, 59, 59));

        // 2000-03-01T00:00:00Z, the first day past the leap day
        let date = DemoDate::from_unix_seconds(951_868_800, 0);
        assert_eq!((date.year, date.month, date.day), (2000, 3, 1));
    }

    #[test]
    fn pre_epoch_stamps_stay_correct() {
        // 1969-12-31T23:59:59Z is -1 second
        let date = DemoDate::from_unix_seconds(-1, 0);
        assert_eq!((date.year, date.month, date.day), (1969, 12, 31));
        assert_eq!((date.hour, date.minute, date.second), (23, 59, 59));
    }

    #[test]
    fn a_broken_down_date_formats_the_name_the_cpp_writes() {
        let date = DemoDate::from_unix_seconds(1_796_169_600, 8 * 3600);
        assert_eq!(
            automatic_demo_file_name("sexyapp", date, 0),
            "sexyapp-20261202-080000.dmo"
        );
    }
    #[test]
    fn the_automatic_name_is_the_cpp_stamp() {
        let date = DemoDate {
            year: 2026,
            month: 12,
            day: 2,
            hour: 8,
            minute: 27,
            second: 5,
        };
        assert_eq!(
            automatic_demo_file_name("sexyapp", date, 0),
            "sexyapp-20261202-082705.dmo"
        );
        assert_eq!(
            automatic_demo_file_name("sexyapp", date, 3),
            "sexyapp-20261202-082705-3.dmo"
        );

        assert!(is_stamped_demo_file_name(
            "sexyapp",
            &automatic_demo_file_name("sexyapp", date, 0)
        ));
        assert!(is_stamped_demo_file_name(
            "sexyapp",
            &automatic_demo_file_name("sexyapp", date, 12)
        ));
    }

    #[test]
    fn find_demo_files_sorts_oldest_first_and_skips_manuals() {
        let names = [
            "sexyapp-20260103-120000.dmo".to_string(),
            "manual.dmo".to_string(),
            "sexyapp-20260101-120000.dmo".to_string(),
            "sexyapp-20260102-120000.dmo".to_string(),
        ];
        let found = find_demo_files("sexyapp", &names, false);
        assert_eq!(
            found,
            vec![
                "sexyapp-20260101-120000.dmo".to_string(),
                "sexyapp-20260102-120000.dmo".to_string(),
                "sexyapp-20260103-120000.dmo".to_string(),
            ]
        );

        // stamped-only skips the manual name
        assert!(find_demo_files("sexyapp", &names, true).len() == 3);
    }

    #[test]
    fn the_retention_sweep_deletes_the_newest_and_keeps_the_oldest() {
        let files = vec![
            "sexyapp-20260101-120000.dmo".to_string(),
            "sexyapp-20260102-120000.dmo".to_string(),
            "sexyapp-20260103-120000.dmo".to_string(),
            "manual.dmo".to_string(),
        ];
        let pruned = demo_files_to_prune("sexyapp", &files, 2);
        // the C++ deletes the *tail* of the ascending list, i.e. the newest
        assert_eq!(pruned, vec!["sexyapp-20260103-120000.dmo".to_string()]);
        // a zero limit disables pruning
        assert!(demo_files_to_prune("sexyapp", &files, 0).is_empty());
    }

    #[test]
    fn a_recorded_session_plays_back_in_order() {
        let mut recorder = DemoRecorder::new(99, 0, 0);
        recorder.record_loading_complete();
        recorder.update_count = 2;
        recorder.record_mouse_position(300, 400);
        recorder.record_mouse_button(true, 1);
        recorder.update_count = 4;
        recorder.record_mouse_button(false, 1);
        let file = finish_recording(&mut recorder);

        let parsed = DemoFile::from_bytes(&file.to_bytes()).expect("parse");
        let mut player = DemoPlayer::new(&parsed.stream);
        assert_eq!(player.next_event(), Some(DemoEvent::LoadingComplete));
        assert_eq!(
            player.next_event(),
            Some(DemoEvent::MouseMove { x: 300, y: 400 })
        );
        assert_eq!(
            player.next_event(),
            Some(DemoEvent::MouseButton {
                down: true,
                button: 1
            })
        );
        assert_eq!(
            player.next_event(),
            Some(DemoEvent::MouseButton {
                down: false,
                button: 1
            })
        );
        assert_eq!(player.next_event(), Some(DemoEvent::Close));
    }
}
