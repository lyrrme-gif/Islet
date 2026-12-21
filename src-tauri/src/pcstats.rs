// pcstats.rs: PC STATS AND INTERNET SPEED (task 145). The speed test uses Cloudflare's public test addresses.

// Read bytes from a download.
use std::io::Read;
// The "stop" flag.
use std::sync::atomic::{AtomicBool, Ordering};
// Measuring time.
use std::time::{Duration, Instant};
// Free space of a disk.
use windows::core::w;
use windows::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
// Memory size and time since start.
use windows::Win32::System::SystemInformation::{GetTickCount64, GlobalMemoryStatusEx, MEMORYSTATUSEX};

// Set by Cancel.
static STOP: AtomicBool = AtomicBool::new(false);
// The test server.
const SERVER: &str = "https://speed.cloudflare.com";

// Bytes as gigabytes.
fn gb(bytes: u64) -> f64 {
    bytes as f64 / 1_073_741_824.0
}

// Megabits per second from bytes and seconds.
fn mbps(bytes: usize, seconds: f64) -> f64 {
    bytes as f64 * 8.0 / seconds.max(0.001) / 1_000_000.0
}

// Processor, memory, disk C and uptime, one per line.
#[tauri::command]
pub async fn pc_stats() -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(|| {
        let mut lines = Vec::new();
        // The processor: two looks half a second apart.
        if let Some(first) = crate::gamestats::read_times() {
            std::thread::sleep(Duration::from_millis(500));
            if let Some(second) = crate::gamestats::read_times() {
                lines.push(format!("Processor: {}% busy", crate::gamestats::cpu_percent(first, second)));
            }
        }
        // Memory.
        let mut memory = MEMORYSTATUSEX { dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
        if unsafe { GlobalMemoryStatusEx(&mut memory) }.is_ok() {
            lines.push(format!("Memory: {:.1} of {:.1} GB used", gb(memory.ullTotalPhys - memory.ullAvailPhys), gb(memory.ullTotalPhys)));
        }
        // Disk C.
        let (mut free, mut total) = (0u64, 0u64);
        if unsafe { GetDiskFreeSpaceExW(w!("C:\\"), Some(&mut free), Some(&mut total), None) }.is_ok() {
            lines.push(format!("Disk C: {:.0} GB free of {:.0} GB", gb(free), gb(total)));
        }
        // Time since Windows started.
        let minutes = unsafe { GetTickCount64() } / 60_000;
        lines.push(format!("On for: {} h {} min", minutes / 60, minutes % 60));
        lines.join("\n")
    })
    .await
    .map_err(|e| e.to_string())
}

// One part of the speed test. "ping" gives milliseconds; "down" and "up" give Mbps. "size" = bytes to upload.
#[tauri::command]
pub async fn speed_part(part: String, size: usize) -> Result<f64, String> {
    // Ping is the first part: a new test, nobody cancelled yet.
    if part == "ping" {
        STOP.store(false, Ordering::SeqCst);
    }
    tauri::async_runtime::spawn_blocking(move || {
        let fail = |_| "No connection to the test server.".to_string();
        let agent = ureq::AgentBuilder::new().timeout(Duration::from_secs(20)).build();
        match part.as_str() {
            "ping" => {
                // The quickest of three tiny requests.
                let mut best = f64::MAX;
                for _ in 0..3 {
                    let began = Instant::now();
                    agent.get(&format!("{SERVER}/__down?bytes=0")).call().map_err(fail)?;
                    best = best.min(began.elapsed().as_secs_f64() * 1000.0);
                }
                Ok(best)
            }
            "down" => {
                let mut reader = agent.get(&format!("{SERVER}/__down?bytes=25000000")).call().map_err(fail)?.into_reader();
                let mut piece = [0u8; 65536];
                let mut got = 0;
                let began = Instant::now();
                // At most 8 seconds.
                while began.elapsed() < Duration::from_secs(8) && !STOP.load(Ordering::SeqCst) {
                    match reader.read(&mut piece) {
                        Ok(0) => break,
                        Ok(n) => got += n,
                        Err(_) => return Err("The download broke off.".to_string()),
                    }
                }
                Ok(mbps(got, began.elapsed().as_secs_f64()))
            }
            _ => {
                if STOP.load(Ordering::SeqCst) {
                    return Err("Stopped.".to_string());
                }
                let data = vec![0u8; size.clamp(500_000, 8_000_000)];
                let began = Instant::now();
                agent.post(&format!("{SERVER}/__up")).send_bytes(&data).map_err(fail)?;
                Ok(mbps(data.len(), began.elapsed().as_secs_f64()))
            }
        }
    })
    .await
    .map_err(|e| e.to_string())?
}

// Cancel the running test.
#[tauri::command]
pub fn speed_stop() {
    STOP.store(true, Ordering::SeqCst);
}

#[cfg(test)]
mod tests {
    // Use everything above.
    use super::*;

    // One million bytes in one second is 8 Mbps.
    #[test]
    fn speed_math() {
        assert_eq!(mbps(1_000_000, 1.0), 8.0);
    }
}
