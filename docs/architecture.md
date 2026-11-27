# Architecture & Feasibility Notes

## 1. Why Bypass `vmconnect.exe`

`vmconnect.exe` connects via RDP to the Hyper-V host's VMMS listener on TCP port `2179`. In Basic Mode, output is bottlenecked by the CPU-rendered `Microsoft Hyper-V Video` virtual framebuffer. In Enhanced Session Mode (RDP over VMBus), Windows runs a remote RDP session rather than the local console session, which breaks standard Windows Hello PIN lock-screen flows and limits high-refresh desktop responsiveness.

## 2. Display & Capture Pipeline (Guest)

- **Virtual Monitor:** Use an existing signed `IddCx` Virtual Display Driver (e.g., MikeTheTech's VDD or Parsec VDD) rather than writing a custom `IddCx` driver (which requires Test Signing or Microsoft WHQL/EV signing).
- **Primary Display Requirement:** Set the virtual display as the Windows **primary** monitor (`SetDisplayConfig` / "Show only on 2") so DWM composes at the virtual monitor's target refresh rate (60/120/144 Hz) and renders on the GPU-P adapter rather than `Microsoft Hyper-V Video`.
- **Capture API:** Use DXGI Desktop Duplication (`IDXGIOutputDuplication`) to capture GPU frames and dirty/move rectangles (`GetFrameDirtyRects` / `GetFrameMoveRects`).
- **Secure Desktop (Windows Hello & UAC):**
  - Run the guest agent as a `LocalSystem` Windows Service and launch the capture/input worker in the active console session (`WTSGetActiveConsoleSessionId`).
  - Bind the capture thread with `OpenInputDesktop` + `SetThreadDesktop` before calling `DuplicateOutput`.
  - Handle `DXGI_ERROR_ACCESS_LOST` cleanly with backoff and full `IDXGIOutputDuplication` recreation on every desktop transition (normal desktop <-> UAC <-> Winlogon lock screen).
  - Use `SendSAS(FALSE)` (with `SoftwareSASGeneration` enabled) or a VHF Virtual HID driver for `Ctrl+Alt+Del`, since `SendInput` cannot inject SAS.
  - Enable **vTPM** on Gen 2 VMs when using TPM-backed Windows Hello PINs.

## 3. Transport (`AF_HYPERV` vs. Local vSwitch)

- **Hyper-V Sockets (`AF_HYPERV`, `SOCK_STREAM`, `HV_PROTOCOL_RAW`):**
  - Requires registering a custom service GUID on the host under:
    `HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Virtualization\GuestCommunicationServices`
  - Works with zero virtual NIC / IP / firewall configuration.
  - **Bandwidth reality:** Real-world throughput typically peaks around ~700 MB/s (lower than local WinSock TCP over a Hyper-V vSwitch). Uncompressed 1440p60 BGRA (~885 MB/s) or 1440p120 BGRA (~1.77 GB/s) will saturate it on full-screen motion.
  - **Dial-direction quirk:** Windows can exhibit significantly lower send throughput on an `AF_HYPERV` socket it `accept()`ed versus one it `connect()`ed (dialed). Benchmark both directions (`guest -> host` vs. `host -> guest`) in Phase 1 before finalizing the connection topology.
  - **Stream-only:** `AF_HYPERV` only supports `SOCK_STREAM` (no native `SOCK_DGRAM`), so all video/input/control messages must be length-prefixed and multiplexed over one or more streams.
- **Pixel Encoding Strategy:**
  - **Desktop / IDE / Text:** Copy dirty rectangles to a staging texture, compress with LZ4, and transmit losslessly over `AF_HYPERV`.
  - **Full-screen Video / High Motion (with GPU-P):** Optional hardware encode path (Intel QuickSync / NVENC / AMF) sending H.264/HEVC NAL units over `AF_HYPERV` to avoid GPU-to-CPU readback and bandwidth saturation.

## 4. Host Viewer

- Native Windows Direct3D 11 window using a flip-model swapchain (`DXGI_SWAP_EFFECT_FLIP_DISCARD`).
- Applies incoming dirty-rect updates via `ID3D11DeviceContext::UpdateSubresource` (or decodes hardware video frames) and forwards keyboard, mouse, and cursor events back to the guest.

## 5. Hyper-V GPU-P Notes (Intel iGPU Hosts)

- Disable **Checkpoints** and **Dynamic Memory** (or set Startup RAM == Minimum RAM), and configure MMIO space (`-GuestControlledCacheTypes $true`, `-LowMemoryMappedIoSpace 1GB`, `-HighMemoryMappedIoSpace 32GB`).
- Keep the host's `iigd_dch.inf_amd64_*` driver folder synced into the guest's `C:\Windows\System32\HostDriverStore\FileRepository`.
- On Core Ultra hosts with an Intel AI Boost NPU, filter `Get-VMHostPartitionableGpu` by the Intel display adapter's specific `DEV_xxxx` ID rather than matching `VEN_8086` alone.
