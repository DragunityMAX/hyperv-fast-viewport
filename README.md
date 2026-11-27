# hyperv-fast-viewport

A low-latency, high-refresh-rate custom viewport for Hyper-V Windows guests—written in Rust with [`windows-rs`](https://github.com/microsoft/windows-rs)—designed to bypass `vmconnect.exe` and `Microsoft Hyper-V Video` while preserving native Windows Hello PIN and UAC support on the console session.

## Workspace Layout

- `crates/proto` (`hfv-proto`): Wire framing (`FrameHeader`, `MsgKind`) and Hyper-V service GUID (`b4d8e2a1-7c3f-4e92-9a1d-6f0c8e5b2d41`).
- `crates/transport` (`hfv-transport`): Safe `windows-rs` wrapper around Hyper-V Sockets (`AF_HYPERV`, `SOCK_STREAM`, `HV_PROTOCOL_RAW`).
- `crates/guest` (`hfv-guest`): Guest agent and Phase 1 `AF_HYPERV` throughput benchmark.
- `crates/host` (`hfv-host`): Host D3D11 viewer and Phase 1 `AF_HYPERV` throughput benchmark.
- `scripts/register-hv-service.ps1`: Admin PowerShell script to register the Hyper-V socket service GUID on the host.
- `docs/architecture.md`: Technical architecture and feasibility notes.

## Phase 1 Quick Start (`AF_HYPERV` Benchmark)

1. **Build on Windows 11:**
   ```powershell
   cargo build --release
   ```
2. **Register the Hyper-V socket service GUID on the host (Admin `pwsh`):**
   ```powershell
   .\scripts\register-hv-service.ps1 -VmName "<YourVMName>"
   ```
3. **Compare both dial directions** (guest-dial vs. host-dial, to measure Windows' `AF_HYPERV` accept-side send behavior):
   - **Guest dials host:**
     - Host: `.\target\release\hfv-host.exe bench-recv-listen`
     - Guest: `.\hfv-guest.exe bench-send-connect 256 512`
   - **Host dials guest:**
     - Guest: `.\hfv-guest.exe bench-send-listen 256 512`
     - Host: `.\target\release\hfv-host.exe bench-recv-connect <VM_GUID>`

## Roadmap

- [x] **Phase 0:** Rust (`windows-rs`) Cargo workspace and wire framing.
- [x] **Phase 1:** `AF_HYPERV` transport wrapper and bidirectional dial throughput benchmark.
- [ ] **Phase 2:** Guest DXGI Desktop Duplication + LZ4 dirty-rect sender + host D3D11 flip-model viewer.
- [ ] **Phase 3:** Input forwarding, cursor rendering, and `LocalSystem` console-session service (Windows Hello + UAC).
- [ ] **Phase 4:** Dynamic resolution resize (`SetDisplayConfig`), WASAPI audio, clipboard sync, and optional GPU-P hardware video encode.

## Fallback Note

Because the guest agent runs inside Windows, keep `vmconnect.exe` available for UEFI/BIOS configuration, Safe Mode, and recovery screens.
