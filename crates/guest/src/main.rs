//! Hyper-V guest agent & Phase 1 `AF_HYPERV` throughput benchmark.

use std::env;
use std::time::Instant;

use hfv_proto::{FrameHeader, MsgKind, SERVICE_GUID};
use hfv_transport::{HvListener, HvStream, HV_GUID_PARENT, HV_GUID_ZERO};

const DEFAULT_CHUNK_KB: usize = 256;
const DEFAULT_TOTAL_MB: usize = 512;

fn usage() {
    eprintln!(
        "Usage: hfv-guest <command> [args]\n\
         \n\
         Commands:\n\
           bench-send-connect [chunk_kb] [total_mb]  Connect to host (HV_GUID_PARENT) and stream payload\n\
           bench-send-listen  [chunk_kb] [total_mb]  Listen in guest (HV_GUID_ZERO) and stream payload once host dials\n\
           bench-recv-listen                         Listen in guest (HV_GUID_ZERO) and measure host->guest throughput\n\
           agent                                     (Phase 2) Run DXGI Desktop Duplication guest agent"
    );
}

fn run_sender(mut stream: HvStream, chunk_kb: usize, total_mb: usize) -> Result<(), Box<dyn std::error::Error>> {
    let chunk_bytes = chunk_kb * 1024;
    let total_bytes = total_mb * 1024 * 1024;
    let payload = vec![0x5Au8; chunk_bytes];

    let start = Instant::now();
    let mut sent = 0usize;
    while sent < total_bytes {
        let remaining = total_bytes - sent;
        let len = remaining.min(chunk_bytes);
        let hdr = FrameHeader::new(MsgKind::BenchChunk, 0, len as u32);
        stream.send_frame(hdr, &payload[..len])?;
        sent += len;
    }
    stream.send_frame(FrameHeader::new(MsgKind::BenchDone, 0, 0), &[])?;

    let elapsed = start.elapsed().as_secs_f64();
    let mb_per_s = (sent as f64 / (1024.0 * 1024.0)) / elapsed;
    println!("Sent {total_mb} MiB in {elapsed:.3}s ({mb_per_s:.1} MiB/s, chunk={chunk_kb} KiB)");
    Ok(())
}

fn run_receiver(mut stream: HvStream) -> Result<(), Box<dyn std::error::Error>> {
    let mut buf = Vec::new();
    let mut total = 0usize;
    let mut start: Option<Instant> = None;

    loop {
        let hdr = stream.recv_frame(&mut buf)?;
        if start.is_none() {
            start = Some(Instant::now());
        }
        match hdr.kind {
            MsgKind::BenchChunk => total += buf.len(),
            MsgKind::BenchDone => break,
            other => eprintln!("Ignoring unexpected message: {other:?}"),
        }
    }

    let elapsed = start.map(|s| s.elapsed().as_secs_f64()).unwrap_or(0.0);
    let mib = total as f64 / (1024.0 * 1024.0);
    let mb_per_s = if elapsed > 0.0 { mib / elapsed } else { 0.0 };
    println!("Received {mib:.1} MiB in {elapsed:.3}s ({mb_per_s:.1} MiB/s)");
    Ok(())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = env::args().skip(1).collect();
    let Some(cmd) = args.first().map(String::as_str) else {
        usage();
        return Ok(());
    };

    match cmd {
        "bench-send-connect" => {
            let chunk_kb = args.get(1).and_then(|s| s.parse().ok()).unwrap_or(DEFAULT_CHUNK_KB);
            let total_mb = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(DEFAULT_TOTAL_MB);
            println!("Connecting to host over AF_HYPERV...");
            let stream = HvStream::connect(HV_GUID_PARENT, SERVICE_GUID)?;
            run_sender(stream, chunk_kb, total_mb)?;
        }
        "bench-send-listen" => {
            let chunk_kb = args.get(1).and_then(|s| s.parse().ok()).unwrap_or(DEFAULT_CHUNK_KB);
            let total_mb = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(DEFAULT_TOTAL_MB);
            println!("Listening in guest on AF_HYPERV (waiting for host to dial)...");
            let listener = HvListener::bind(HV_GUID_ZERO, SERVICE_GUID)?;
            let stream = listener.accept()?;
            run_sender(stream, chunk_kb, total_mb)?;
        }
        "bench-recv-listen" => {
            println!("Listening in guest on AF_HYPERV...");
            let listener = HvListener::bind(HV_GUID_ZERO, SERVICE_GUID)?;
            let stream = listener.accept()?;
            run_receiver(stream)?;
        }
        "agent" => {
            println!("Phase 2 DXGI Desktop Duplication guest agent not yet implemented.");
        }
        _ => usage(),
    }

    Ok(())
}
