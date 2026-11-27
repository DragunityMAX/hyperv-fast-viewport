# hyperv-fast-viewport

A low-latency, high-refresh-rate custom viewport for Hyper-V Windows guests—designed to bypass `vmconnect.exe` and `Microsoft Hyper-V Video` while preserving native Windows Hello PIN and UAC support on the console session.

## Goals

- **High refresh rate & low latency:** 60–120+ FPS desktop rendering via a signed `IddCx` Virtual Display Driver (VDD) and optional Hyper-V GPU Partitioning (GPU-P).
- **Zero-network-config transport:** Direct host–guest communication over Hyper-V Sockets (`AF_HYPERV` / `HV_PROTOCOL_RAW`), with optional local Hyper-V vSwitch transport for higher peak bandwidth.
- **Native Windows Hello & UAC:** Capture and input injection on the active console session (`LocalSystem` service + `OpenInputDesktop` / `SetThreadDesktop`) rather than RDP Enhanced Session Mode.
- **Sharp text + smooth motion:** LZ4-compressed DXGI dirty rectangles for crisp, lossless desktop UI, with a planned hardware-encoded video path (Intel QuickSync / NVENC / AMF) for full-screen motion.

## Architecture Overview

1. **Guest Agent (`guest/`)**
   - Uses a signed `IddCx` Virtual Display Driver set as the primary display so DWM composes at the target refresh rate.
   - Captures frames and dirty rectangles via DXGI Desktop Duplication (`IDXGIOutputDuplication`), recovering cleanly from `DXGI_ERROR_ACCESS_LOST` on UAC and lock-screen transitions.
   - Runs as a `LocalSystem` service launching a console-session worker to handle the Windows Hello lock screen, UAC prompts, and input injection (`SendInput` / `SendSAS`).
2. **Transport (`proto/` / `transport/`)**
   - Stream framing over `AF_HYPERV` (`SOCK_STREAM`, `HV_PROTOCOL_RAW`) registered under `HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Virtualization\GuestCommunicationServices`.
   - Benchmarks both dial directions (`guest -> host` vs `host -> guest`) to avoid Windows' `AF_HYPERV` accept-side send throttling.
3. **Host Viewer (`host/`)**
   - Native Direct3D 11 viewer with a flip-model swapchain (`DXGI_SWAP_EFFECT_FLIP_DISCARD`).
   - Applies dirty-rect updates via `UpdateSubresource` (or decodes hardware video frames) and forwards keyboard/mouse/cursor events back to the guest.

## Roadmap

- [ ] **Phase 0:** Choose implementation stack (Rust `windows-rs` vs C++20) and finalize wire protocol.
- [ ] **Phase 1:** Minimal `AF_HYPERV` echo & throughput benchmark (host-dial vs guest-dial).
- [ ] **Phase 2:** Guest DXGI Desktop Duplication + LZ4 dirty-rect sender + host D3D11 viewer.
- [ ] **Phase 3:** Input forwarding, cursor rendering, and `LocalSystem` console-session service (Windows Hello + UAC).
- [ ] **Phase 4:** Dynamic resolution resize (`SetDisplayConfig`), WASAPI audio, clipboard sync, and optional GPU-P hardware video encode.

## Fallback Note

Because the guest agent runs inside Windows, keep `vmconnect.exe` available for UEFI/BIOS configuration, Safe Mode, and recovery screens.
