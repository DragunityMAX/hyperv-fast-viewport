//! Shared wire protocol definitions and Hyper-V service GUID for hyperv-fast-viewport.

use std::fmt;
use windows::core::GUID;

/// Custom Hyper-V Guest Communication Service GUID for hyperv-fast-viewport.
///
/// Register this GUID on the Hyper-V host under:
/// `HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Virtualization\GuestCommunicationServices`
/// using `scripts/register-hv-service.ps1`.
pub const SERVICE_GUID_STR: &str = "b4d8e2a1-7c3f-4e92-9a1d-6f0c8e5b2d41";

pub const SERVICE_GUID: GUID = GUID::from_values(
    0xb4d8_e2a1,
    0x7c3f,
    0x4e92,
    [0x9a, 0x1d, 0x6f, 0x0c, 0x8e, 0x5b, 0x2d, 0x41],
);

/// Wire magic bytes (`HFVP`).
pub const MAGIC: [u8; 4] = *b"HFVP";
pub const PROTOCOL_VERSION: u16 = 1;

#[repr(u16)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MsgKind {
    Hello = 1,
    BenchChunk = 2,
    BenchDone = 3,
    DirtyRects = 10,
    InputEvent = 20,
}

impl TryFrom<u16> for MsgKind {
    type Error = ProtoError;

    fn try_from(value: u16) -> Result<Self, Self::Error> {
        match value {
            1 => Ok(Self::Hello),
            2 => Ok(Self::BenchChunk),
            3 => Ok(Self::BenchDone),
            10 => Ok(Self::DirtyRects),
            20 => Ok(Self::InputEvent),
            other => Err(ProtoError::UnknownMsgKind(other)),
        }
    }
}

/// Fixed 16-byte little-endian frame header prefixed to every message on the `AF_HYPERV` stream.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FrameHeader {
    pub kind: MsgKind,
    pub flags: u32,
    pub payload_len: u32,
}

impl FrameHeader {
    pub const SIZE: usize = 16;

    pub fn new(kind: MsgKind, flags: u32, payload_len: u32) -> Self {
        Self {
            kind,
            flags,
            payload_len,
        }
    }

    pub fn to_bytes(self) -> [u8; Self::SIZE] {
        let mut buf = [0u8; Self::SIZE];
        buf[0..4].copy_from_slice(&MAGIC);
        buf[4..6].copy_from_slice(&PROTOCOL_VERSION.to_le_bytes());
        buf[6..8].copy_from_slice(&(self.kind as u16).to_le_bytes());
        buf[8..12].copy_from_slice(&self.flags.to_le_bytes());
        buf[12..16].copy_from_slice(&self.payload_len.to_le_bytes());
        buf
    }

    pub fn from_bytes(buf: &[u8; Self::SIZE]) -> Result<Self, ProtoError> {
        if buf[0..4] != MAGIC {
            return Err(ProtoError::BadMagic);
        }
        let version = u16::from_le_bytes([buf[4], buf[5]]);
        if version != PROTOCOL_VERSION {
            return Err(ProtoError::UnsupportedVersion(version));
        }
        let kind = MsgKind::try_from(u16::from_le_bytes([buf[6], buf[7]]))?;
        let flags = u32::from_le_bytes([buf[8], buf[9], buf[10], buf[11]]);
        let payload_len = u32::from_le_bytes([buf[12], buf[13], buf[14], buf[15]]);
        Ok(Self {
            kind,
            flags,
            payload_len,
        })
    }
}

/// Parse a canonical hyphenated GUID string (`xxxxxxxx-xxxx-xxxx-xxxx-xxxxxxxxxxxx`),
/// with optional surrounding `{...}` braces.
pub fn parse_guid(input: &str) -> Result<GUID, ProtoError> {
    let trimmed = input.trim().trim_start_matches('{').trim_end_matches('}');
    let parts: Vec<&str> = trimmed.split('-').collect();
    if parts.len() != 5
        || parts[0].len() != 8
        || parts[1].len() != 4
        || parts[2].len() != 4
        || parts[3].len() != 4
        || parts[4].len() != 12
    {
        return Err(ProtoError::InvalidGuid(input.to_string()));
    }

    let d1 = u32::from_str_radix(parts[0], 16)
        .map_err(|_| ProtoError::InvalidGuid(input.to_string()))?;
    let d2 = u16::from_str_radix(parts[1], 16)
        .map_err(|_| ProtoError::InvalidGuid(input.to_string()))?;
    let d3 = u16::from_str_radix(parts[2], 16)
        .map_err(|_| ProtoError::InvalidGuid(input.to_string()))?;

    let mut d4 = [0u8; 8];
    let tail = format!("{}{}", parts[3], parts[4]);
    for (i, slot) in d4.iter_mut().enumerate() {
        *slot = u8::from_str_radix(&tail[i * 2..i * 2 + 2], 16)
            .map_err(|_| ProtoError::InvalidGuid(input.to_string()))?;
    }

    Ok(GUID::from_values(d1, d2, d3, d4))
}

#[derive(Debug)]
pub enum ProtoError {
    BadMagic,
    UnsupportedVersion(u16),
    UnknownMsgKind(u16),
    InvalidGuid(String),
}

impl fmt::Display for ProtoError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::BadMagic => write!(f, "invalid frame magic"),
            Self::UnsupportedVersion(v) => write!(f, "unsupported protocol version: {v}"),
            Self::UnknownMsgKind(k) => write!(f, "unknown message kind: {k}"),
            Self::InvalidGuid(s) => write!(f, "invalid GUID: {s}"),
        }
    }
}

impl std::error::Error for ProtoError {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_header() {
        let hdr = FrameHeader::new(MsgKind::BenchChunk, 0x1234, 65536);
        let raw = hdr.to_bytes();
        let parsed = FrameHeader::from_bytes(&raw).unwrap();
        assert_eq!(hdr, parsed);
    }

    #[test]
    fn parse_service_guid() {
        assert_eq!(parse_guid(SERVICE_GUID_STR).unwrap(), SERVICE_GUID);
        assert_eq!(
            parse_guid(&format!("{{{SERVICE_GUID_STR}}}")).unwrap(),
            SERVICE_GUID
        );
    }
}
