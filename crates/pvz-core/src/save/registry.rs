//! `registry.regemu` — the Windows-registry emulation file that stores
//! user settings (volumes, window mode, window position, vsync, cursors).
//!
//! Clean-room translation of `src/SexyAppFramework/misc/RegEmu.{h,cpp}`
//! (238 lines) plus the registry-key naming half of
//! `SexyAppBase::RegistryWrite/RegistryReadKey/RegistryEraseKey`
//! (SexyAppBase.cpp:1004-1262).
//!
//! Wire format (RegEmu.cpp:54-104 SaveToFile / 106-151 SetRegFile):
//!
//! ```text
//! "REGEMU"                6 bytes, no NUL
//! u16 version             = 1, little endian
//! u32 keyCount
//!   repeated keyCount times:
//!     u32 keyNameLen      = name byte length + 1 (the NUL is included)
//!     keyNameLen bytes    name + '\0'
//!     u32 valueCount
//!       repeated valueCount times:
//!         u32 valueNameLen = name byte length + 1 (NUL included)
//!         valueNameLen bytes
//!         u32 type        (REGEMU_SZ / REGEMU_BINARY / REGEMU_DWORD ...)
//!         u32 length
//!         length bytes    raw payload (DWORD payload = 4 raw LE bytes)
//! ```
//!
//! Two properties of the C++ that are load-bearing for compatibility:
//!
//! 1. keys and values live in `std::map`s, so the file order is the byte
//!    order of the names — `BTreeMap<String, _>` gives the identical order
//!    because `std::string::operator<` and `String::cmp` both compare bytes.
//! 2. `SetRegFile` reads leniently: a short file keeps whatever parsed and
//!    silently drops the rest (`if (!f.read(...)) return;`). `from_bytes`
//!    mirrors that and reports the truncation instead of failing.
//!
//! Everything here is pure data handling: no filesystem access, so
//! `pvz-core` stays headless (AGENTS.md 3).

use std::collections::BTreeMap;

/// ref: REGEMU_VERSION (RegEmu.cpp:38)
pub const FILE_VERSION: u16 = 1;
/// ref: the "REGEMU" header written by SaveToFile (RegEmu.cpp:65)
pub const FILE_MAGIC: [u8; 6] = *b"REGEMU";

/// ref: the `regemu` type enum (RegEmu.h:38-48). The values are the Windows
/// `REG_*` ids, and DWORD aliases DWORD_LITTLE_ENDIAN at 4.
pub mod value_type {
    pub const NONE: u32 = 0;
    pub const SZ: u32 = 1;
    pub const EXPAND_SZ: u32 = 2;
    pub const BINARY: u32 = 3;
    pub const DWORD: u32 = 4;
    pub const DWORD_LITTLE_ENDIAN: u32 = 4;
    pub const DWORD_BIG_ENDIAN: u32 = 5;
    pub const MULTI_SZ: u32 = 7;
    pub const QWORD: u32 = 11;
    pub const QWORD_LITTLE_ENDIAN: u32 = 11;
}

/// One registry value. // ref: struct RegValue (RegEmu.cpp:43-48)
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegValue {
    /// ref: mType
    pub ty: u32,
    /// ref: mValue (mLength is implied by `bytes.len()`)
    pub bytes: Vec<u8>,
}

impl RegValue {
    pub fn new(ty: u32, bytes: Vec<u8>) -> Self {
        Self { ty, bytes }
    }

    /// ref: the REGEMU_SZ read path — the payload is not NUL terminated.
    pub fn as_string(&self) -> Option<String> {
        if self.ty != value_type::SZ && self.ty != value_type::EXPAND_SZ {
            return None;
        }
        String::from_utf8(self.bytes.clone()).ok()
    }

    /// ref: the REGEMU_DWORD read path (`memcpy` into an `int`).
    pub fn as_i32(&self) -> Option<i32> {
        if self.ty != value_type::DWORD || self.bytes.len() != 4 {
            return None;
        }
        Some(i32::from_le_bytes([
            self.bytes[0],
            self.bytes[1],
            self.bytes[2],
            self.bytes[3],
        ]))
    }
}

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum RegError {
    #[error("registry file header is not \"REGEMU\"")]
    BadHeader,
}

/// The emulated registry: `map<keyName, map<valueName, RegValue>>`.
/// // ref: typedef std::map<std::string, std::map<std::string, RegValue>> RegContents
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Registry {
    keys: BTreeMap<String, BTreeMap<String, RegValue>>,
}

/// Result of a lenient load: the parsed prefix plus whether the C++ would
/// have stopped early on a short read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoadOutcome {
    pub registry: Registry,
    pub truncated: bool,
}

impl Registry {
    pub fn new() -> Self {
        Self::default()
    }

    /// ref: RegEmu.cpp:153-170 `RegistryRead`
    pub fn read(&self, key: &str, value: &str) -> Option<&RegValue> {
        self.keys.get(key)?.get(value)
    }

    /// ref: RegEmu.cpp:172-188 `RegistryWrite` — creates the key on demand and
    /// replaces an existing value.
    pub fn write(&mut self, key: &str, value: &str, reg_value: RegValue) -> bool {
        self.keys
            .entry(key.to_string())
            .or_default()
            .insert(value.to_string(), reg_value);
        true
    }

    /// ref: RegEmu.cpp:190-201 `RegistryEraseKey`
    pub fn erase_key(&mut self, key: &str) -> bool {
        self.keys.remove(key).is_some()
    }

    /// ref: RegEmu.cpp:203-217 `RegistryEraseValue`
    pub fn erase_value(&mut self, key: &str, value: &str) -> bool {
        match self.keys.get_mut(key) {
            Some(values) => values.remove(value).is_some(),
            None => false,
        }
    }

    pub fn key_count(&self) -> usize {
        self.keys.len()
    }

    pub fn value_count(&self, key: &str) -> usize {
        self.keys.get(key).map(|v| v.len()).unwrap_or(0)
    }

    /// Iterate the keys in file (byte) order.
    pub fn iter(&self) -> impl Iterator<Item = (&String, &BTreeMap<String, RegValue>)> {
        self.keys.iter()
    }

    /// ref: RegEmu.cpp:54-104 `SaveToFile` — the exact byte layout.
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(&FILE_MAGIC);
        out.extend_from_slice(&FILE_VERSION.to_le_bytes());
        out.extend_from_slice(&(self.keys.len() as u32).to_le_bytes());

        for (key, values) in &self.keys {
            // ref: aKeyNameLen = keyPair.first.size() + 1, then c_str() — the
            // terminator is part of the field
            let key_bytes = key.as_bytes();
            out.extend_from_slice(&((key_bytes.len() + 1) as u32).to_le_bytes());
            out.extend_from_slice(key_bytes);
            out.push(0);

            out.extend_from_slice(&(values.len() as u32).to_le_bytes());
            for (name, value) in values {
                let name_bytes = name.as_bytes();
                out.extend_from_slice(&((name_bytes.len() + 1) as u32).to_le_bytes());
                out.extend_from_slice(name_bytes);
                out.push(0);
                out.extend_from_slice(&value.ty.to_le_bytes());
                out.extend_from_slice(&(value.bytes.len() as u32).to_le_bytes());
                out.extend_from_slice(&value.bytes);
            }
        }

        out
    }

    /// ref: RegEmu.cpp:106-151 `SetRegFile` — strict header check, then a
    /// lenient field walk that keeps the successfully parsed prefix.
    pub fn from_bytes(data: &[u8]) -> Result<LoadOutcome, RegError> {
        if data.len() < FILE_MAGIC.len() || data[..FILE_MAGIC.len()] != FILE_MAGIC {
            return Err(RegError::BadHeader);
        }

        let mut cur = Cursor {
            data,
            pos: FILE_MAGIC.len(),
        };

        // The version is read but never checked by the C++, so a future file
        // version still loads with the v1 layout.
        let _version = cur.u16();
        let key_count = cur.u32();

        let mut registry = Registry::new();
        let (Some(_version), Some(key_count)) = (_version, key_count) else {
            return Ok(LoadOutcome {
                registry,
                truncated: true,
            });
        };

        for _ in 0..key_count {
            let Some(name_len) = cur.u32() else {
                return Ok(LoadOutcome {
                    registry,
                    truncated: true,
                });
            };
            let Some(name_bytes) = cur.bytes(name_len as usize) else {
                return Ok(LoadOutcome {
                    registry,
                    truncated: true,
                });
            };
            // ref: std::string(aKeyName.data()) — stop at the first NUL
            let key = c_string(name_bytes);

            // ref: registry[aKeyName.data()] = {} — a repeated key resets it
            registry.keys.insert(key.clone(), BTreeMap::new());

            let Some(value_count) = cur.u32() else {
                return Ok(LoadOutcome {
                    registry,
                    truncated: true,
                });
            };

            for _ in 0..value_count {
                let Some(vname_len) = cur.u32() else {
                    return Ok(LoadOutcome {
                        registry,
                        truncated: true,
                    });
                };
                let Some(vname_bytes) = cur.bytes(vname_len as usize) else {
                    return Ok(LoadOutcome {
                        registry,
                        truncated: true,
                    });
                };
                let value_name = c_string(vname_bytes);

                let (Some(ty), Some(length)) = (cur.u32(), cur.u32()) else {
                    return Ok(LoadOutcome {
                        registry,
                        truncated: true,
                    });
                };
                let Some(payload) = cur.bytes(length as usize) else {
                    return Ok(LoadOutcome {
                        registry,
                        truncated: true,
                    });
                };

                if let Some(values) = registry.keys.get_mut(&key) {
                    values.insert(
                        value_name,
                        RegValue {
                            ty,
                            bytes: payload.to_vec(),
                        },
                    );
                }
            }
        }

        Ok(LoadOutcome {
            registry,
            truncated: false,
        })
    }
}

/// ref: the `std::string(char*)` construction used on every name field.
fn c_string(bytes: &[u8]) -> String {
    let end = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
    String::from_utf8_lossy(&bytes[..end]).into_owned()
}

struct Cursor<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> Cursor<'a> {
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
}

// =====================================================================
// Key naming — SexyAppBase's registry-value paths
// =====================================================================

/// ref: Sexy::RemoveTrailingSlash (Common.cpp:384-390) — the C++ runs the
/// path through `std::filesystem::path::lexically_normal()`, which drops
/// trailing separators, collapses repeated ones and resolves "." / "..".
/// Registry key names always use '\\' as the separator.
pub fn normalize_key(path: &str) -> String {
    let mut segments: Vec<&str> = Vec::new();
    for part in path.split(['\\', '/']) {
        match part {
            "" | "." => continue,
            ".." => {
                segments.pop();
            }
            other => segments.push(other),
        }
    }
    segments.join("\\")
}

/// The `SOFTWARE\<mRegKey>` root plus the optional sub-key carried inside a
/// value name. // ref: RegistryWrite/RegistryReadKey (SexyAppBase.cpp:1023-1035)
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValuePath {
    pub key: String,
    pub value: String,
}

impl ValuePath {
    /// Split `theValueName` at its last '\\' exactly like the C++ does
    /// (`rfind('\\')`), then normalize the resulting key name.
    pub fn resolve(reg_key: &str, value_name: &str) -> Self {
        let root = normalize_key(&format!("SOFTWARE\\{reg_key}"));
        match value_name.rfind('\\') {
            Some(pos) => Self {
                key: normalize_key(&format!("{root}\\{}", &value_name[..pos])),
                value: value_name[pos + 1..].to_string(),
            },
            None => Self {
                key: root,
                value: value_name.to_string(),
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_registry_is_header_version_and_zero_keys() {
        let bytes = Registry::new().to_bytes();
        assert_eq!(&bytes[..6], b"REGEMU");
        assert_eq!(&bytes[6..8], &1u16.to_le_bytes());
        assert_eq!(&bytes[8..12], &0u32.to_le_bytes());
        assert_eq!(bytes.len(), 12);
    }

    #[test]
    fn one_string_value_layout_is_byte_exact() {
        let mut reg = Registry::new();
        reg.write(
            "SOFTWARE\\PopCap\\PlantsVsZombies",
            "CurUser",
            RegValue::new(value_type::SZ, b"Player".to_vec()),
        );

        let bytes = reg.to_bytes();
        let mut expected = Vec::new();
        expected.extend_from_slice(b"REGEMU");
        expected.extend_from_slice(&1u16.to_le_bytes());
        expected.extend_from_slice(&1u32.to_le_bytes());
        let key = b"SOFTWARE\\PopCap\\PlantsVsZombies";
        expected.extend_from_slice(&((key.len() + 1) as u32).to_le_bytes());
        expected.extend_from_slice(key);
        expected.push(0);
        expected.extend_from_slice(&1u32.to_le_bytes());
        let name = b"CurUser";
        expected.extend_from_slice(&((name.len() + 1) as u32).to_le_bytes());
        expected.extend_from_slice(name);
        expected.push(0);
        expected.extend_from_slice(&value_type::SZ.to_le_bytes());
        // ref: f.write(value.mValue.data(), value.mLength) — the payload is
        // the 6 raw bytes of "Player"; unlike the name fields there is no
        // NUL counted in the length.
        expected.extend_from_slice(&6u32.to_le_bytes());
        expected.extend_from_slice(b"Player");

        assert_eq!(bytes, expected);
    }

    #[test]
    fn round_trip_preserves_every_value() {
        let mut reg = Registry::new();
        reg.write(
            "SOFTWARE\\PvZ",
            "MusicVolume",
            RegValue::new(value_type::DWORD, 85i32.to_le_bytes().to_vec()),
        );
        reg.write(
            "SOFTWARE\\PvZ",
            "ScreenMode",
            RegValue::new(value_type::DWORD, 0i32.to_le_bytes().to_vec()),
        );
        reg.write(
            "SOFTWARE\\PvZ\\Nested",
            "Blob",
            RegValue::new(value_type::BINARY, vec![0, 1, 2, 255]),
        );

        let loaded = Registry::from_bytes(&reg.to_bytes()).expect("header");
        assert!(!loaded.truncated);
        assert_eq!(loaded.registry, reg);
        assert_eq!(loaded.registry.key_count(), 2);
        assert_eq!(loaded.registry.value_count("SOFTWARE\\PvZ"), 2);
        assert_eq!(
            loaded
                .registry
                .read("SOFTWARE\\PvZ", "MusicVolume")
                .and_then(|v| v.as_i32()),
            Some(85)
        );
    }

    #[test]
    fn keys_serialize_in_byte_order_like_std_map() {
        let mut reg = Registry::new();
        reg.write("SOFTWARE\\Zeta", "a", RegValue::new(value_type::SZ, vec![]));
        reg.write(
            "SOFTWARE\\Alpha",
            "a",
            RegValue::new(value_type::SZ, vec![]),
        );

        let bytes = reg.to_bytes();
        let alpha = find(&bytes, b"SOFTWARE\\Alpha");
        let zeta = find(&bytes, b"SOFTWARE\\Zeta");
        assert!(alpha < zeta, "std::map orders by bytes: Alpha before Zeta");
    }

    fn find(haystack: &[u8], needle: &[u8]) -> usize {
        haystack
            .windows(needle.len())
            .position(|w| w == needle)
            .expect("needle present")
    }

    #[test]
    fn a_short_file_keeps_the_parsed_prefix() {
        let mut reg = Registry::new();
        reg.write(
            "SOFTWARE\\A",
            "x",
            RegValue::new(value_type::SZ, b"1".to_vec()),
        );
        reg.write(
            "SOFTWARE\\B",
            "y",
            RegValue::new(value_type::SZ, b"2".to_vec()),
        );

        let full = reg.to_bytes();
        // Cut inside the second key's value-name length. The C++ inserts
        // `registry[aKeyName.data()] = {}` right after reading the key name,
        // so the second key survives as an empty map even though none of its
        // values parsed.
        let cut = full.len() - 12;
        let loaded = Registry::from_bytes(&full[..cut]).expect("header still valid");
        assert!(loaded.truncated);
        assert_eq!(loaded.registry.key_count(), 2);
        assert_eq!(loaded.registry.value_count("SOFTWARE\\A"), 1);
        assert_eq!(loaded.registry.value_count("SOFTWARE\\B"), 0);
    }

    #[test]
    fn bad_magic_is_rejected() {
        assert_eq!(Registry::from_bytes(b"NOTREG"), Err(RegError::BadHeader));
    }

    #[test]
    fn names_are_nul_terminated_inside_the_length_field() {
        let mut reg = Registry::new();
        reg.write("K", "v", RegValue::new(value_type::SZ, vec![]));
        let bytes = reg.to_bytes();
        // key field: len = 2 ("K" + NUL), payload is the two bytes K and 0x00
        let key_len_pos = 12;
        let key_len = u32::from_le_bytes([
            bytes[key_len_pos],
            bytes[key_len_pos + 1],
            bytes[key_len_pos + 2],
            bytes[key_len_pos + 3],
        ]);
        assert_eq!(key_len, 2);
        assert_eq!(bytes[key_len_pos + 4], b'K');
        assert_eq!(bytes[key_len_pos + 5], 0);
    }

    #[test]
    fn erase_helpers_match_the_cpp_return_values() {
        let mut reg = Registry::new();
        reg.write("K", "v", RegValue::new(value_type::SZ, vec![]));
        assert!(reg.erase_value("K", "v"));
        assert!(!reg.erase_value("K", "v"));
        assert!(!reg.erase_value("missing", "v"));
        assert!(reg.erase_key("K"));
        assert!(!reg.erase_key("K"));
    }

    #[test]
    fn normalize_key_collapses_separators_and_dots() {
        assert_eq!(normalize_key("SOFTWARE\\PvZ"), "SOFTWARE\\PvZ");
        assert_eq!(normalize_key("SOFTWARE\\\\PvZ\\"), "SOFTWARE\\PvZ");
        assert_eq!(normalize_key("SOFTWARE\\.\\PvZ"), "SOFTWARE\\PvZ");
        assert_eq!(normalize_key("SOFTWARE\\A\\..\\B"), "SOFTWARE\\B");
        assert_eq!(normalize_key(""), "");
    }

    #[test]
    fn value_path_splits_on_the_last_backslash() {
        let path = ValuePath::resolve("PopCap\\PlantsVsZombies", "Sub\\Value");
        assert_eq!(path.key, "SOFTWARE\\PopCap\\PlantsVsZombies\\Sub");
        assert_eq!(path.value, "Value");

        let flat = ValuePath::resolve("PopCap\\PlantsVsZombies", "MusicVolume");
        assert_eq!(flat.key, "SOFTWARE\\PopCap\\PlantsVsZombies");
        assert_eq!(flat.value, "MusicVolume");

        // an empty reg key yields the bare SOFTWARE root, exactly like the C++
        let none = ValuePath::resolve("", "x");
        assert_eq!(none.key, "SOFTWARE");
    }
}
