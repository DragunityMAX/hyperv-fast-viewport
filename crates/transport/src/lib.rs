//! Safe `windows-rs` wrapper around Hyper-V Sockets (`AF_HYPERV`, `SOCK_STREAM`, `HV_PROTOCOL_RAW`).

use std::fmt;
use std::mem::size_of;
use std::sync::OnceLock;

use hfv_proto::{FrameHeader, ProtoError};
use windows::core::GUID;
use windows::Win32::Networking::WinSock::{
    accept, bind, closesocket, connect, listen, recv, send, socket, WSAGetLastError, WSAStartup,
    AF_HYPERV, SEND_RECV_FLAGS, SOCKADDR, SOCKET, SOCKET_ERROR, SOCK_STREAM, WSADATA,
};
pub use windows::Win32::System::Hypervisor::{
    HV_GUID_CHILDREN, HV_GUID_LOOPBACK, HV_GUID_PARENT, HV_GUID_ZERO, HV_PROTOCOL_RAW, SOCKADDR_HV,
};

static WSA_INIT: OnceLock<Result<(), i32>> = OnceLock::new();

fn ensure_wsa() -> Result<(), TransportError> {
    let res = WSA_INIT.get_or_init(|| unsafe {
        let mut data = WSADATA::default();
        let rc = WSAStartup(0x0202, &mut data);
        if rc == 0 {
            Ok(())
        } else {
            Err(rc)
        }
    });
    res.map_err(TransportError::Wsa)
}

fn make_addr(vm_id: GUID, service_id: GUID) -> SOCKADDR_HV {
    SOCKADDR_HV {
        Family: AF_HYPERV,
        Reserved: 0,
        VmId: vm_id,
        ServiceId: service_id,
    }
}

fn last_wsa_error() -> TransportError {
    let code = unsafe { WSAGetLastError().0 };
    TransportError::Wsa(code)
}

/// Listening Hyper-V socket (`AF_HYPERV`).
pub struct HvListener {
    sock: SOCKET,
}

impl HvListener {
    /// Bind and listen on `(vm_id, service_id)`.
    ///
    /// - On the **host**, pass `HV_GUID_CHILDREN` (or a specific VM GUID).
    /// - Inside a **guest**, pass `HV_GUID_ZERO` (or `HV_GUID_PARENT`).
    pub fn bind(vm_id: GUID, service_id: GUID) -> Result<Self, TransportError> {
        ensure_wsa()?;
        let sock = unsafe { socket(AF_HYPERV.0 as i32, SOCK_STREAM, HV_PROTOCOL_RAW as i32) }
            .map_err(|_| last_wsa_error())?;

        let addr = make_addr(vm_id, service_id);
        let rc = unsafe {
            bind(
                sock,
                (&addr as *const SOCKADDR_HV).cast::<SOCKADDR>(),
                size_of::<SOCKADDR_HV>() as i32,
            )
        };
        if rc == SOCKET_ERROR {
            let err = last_wsa_error();
            unsafe {
                let _ = closesocket(sock);
            }
            return Err(err);
        }

        let rc = unsafe { listen(sock, 4) };
        if rc == SOCKET_ERROR {
            let err = last_wsa_error();
            unsafe {
                let _ = closesocket(sock);
            }
            return Err(err);
        }

        Ok(Self { sock })
    }

    pub fn accept(&self) -> Result<HvStream, TransportError> {
        let client = unsafe { accept(self.sock, None, None) }.map_err(|_| last_wsa_error())?;
        Ok(HvStream { sock: client })
    }
}

impl Drop for HvListener {
    fn drop(&mut self) {
        unsafe {
            let _ = closesocket(self.sock);
        }
    }
}

/// Connected Hyper-V stream socket (`AF_HYPERV`).
pub struct HvStream {
    sock: SOCKET,
}

impl HvStream {
    /// Dial `(vm_id, service_id)`.
    ///
    /// - From the **host**, pass the target VM's GUID (`(Get-VM -Name <name>).Id`).
    /// - From the **guest**, pass `HV_GUID_PARENT`.
    pub fn connect(vm_id: GUID, service_id: GUID) -> Result<Self, TransportError> {
        ensure_wsa()?;
        let sock = unsafe { socket(AF_HYPERV.0 as i32, SOCK_STREAM, HV_PROTOCOL_RAW as i32) }
            .map_err(|_| last_wsa_error())?;

        let addr = make_addr(vm_id, service_id);
        let rc = unsafe {
            connect(
                sock,
                (&addr as *const SOCKADDR_HV).cast::<SOCKADDR>(),
                size_of::<SOCKADDR_HV>() as i32,
            )
        };
        if rc == SOCKET_ERROR {
            let err = last_wsa_error();
            unsafe {
                let _ = closesocket(sock);
            }
            return Err(err);
        }

        Ok(Self { sock })
    }

    pub fn write_all(&mut self, mut buf: &[u8]) -> Result<(), TransportError> {
        while !buf.is_empty() {
            let n = unsafe { send(self.sock, buf, SEND_RECV_FLAGS(0)) };
            if n == SOCKET_ERROR {
                return Err(last_wsa_error());
            }
            if n == 0 {
                return Err(TransportError::UnexpectedEof);
            }
            buf = &buf[n as usize..];
        }
        Ok(())
    }

    pub fn read_exact(&mut self, mut buf: &mut [u8]) -> Result<(), TransportError> {
        while !buf.is_empty() {
            let n = unsafe { recv(self.sock, buf, SEND_RECV_FLAGS(0)) };
            if n == SOCKET_ERROR {
                return Err(last_wsa_error());
            }
            if n == 0 {
                return Err(TransportError::UnexpectedEof);
            }
            buf = &mut buf[n as usize..];
        }
        Ok(())
    }

    pub fn send_frame(&mut self, header: FrameHeader, payload: &[u8]) -> Result<(), TransportError> {
        debug_assert_eq!(header.payload_len as usize, payload.len());
        self.write_all(&header.to_bytes())?;
        if !payload.is_empty() {
            self.write_all(payload)?;
        }
        Ok(())
    }

    pub fn recv_frame(&mut self, payload_buf: &mut Vec<u8>) -> Result<FrameHeader, TransportError> {
        let mut raw_hdr = [0u8; FrameHeader::SIZE];
        self.read_exact(&mut raw_hdr)?;
        let header = FrameHeader::from_bytes(&raw_hdr)?;
        payload_buf.resize(header.payload_len as usize, 0);
        if header.payload_len > 0 {
            self.read_exact(payload_buf)?;
        }
        Ok(header)
    }
}

impl Drop for HvStream {
    fn drop(&mut self) {
        unsafe {
            let _ = closesocket(self.sock);
        }
    }
}

#[derive(Debug)]
pub enum TransportError {
    Wsa(i32),
    UnexpectedEof,
    Proto(ProtoError),
}

impl From<ProtoError> for TransportError {
    fn from(value: ProtoError) -> Self {
        Self::Proto(value)
    }
}

impl fmt::Display for TransportError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Wsa(code) => write!(f, "WinSock error code {code}"),
            Self::UnexpectedEof => write!(f, "AF_HYPERV peer closed connection"),
            Self::Proto(e) => write!(f, "protocol error: {e}"),
        }
    }
}

impl std::error::Error for TransportError {}
