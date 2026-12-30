// topapps.rs: WHICH APPS USE THE PROCESSOR AND THE GRAPHICS CARD most right now. Read from Windows' performance counters (PDH), the same numbers Task Manager shows.

// A table: name -> number.
use std::collections::HashMap;
// The pause between the two readings.
use std::time::Duration;
// Wide text for Windows, and a pointer to it.
use windows::core::{w, PCWSTR};
// The performance counter pieces.
use windows::Win32::System::Performance::{PdhAddEnglishCounterW, PdhCloseQuery, PdhCollectQueryData, PdhGetFormattedCounterArrayW, PdhOpenQueryW, PDH_FMT, PDH_FMT_COUNTERVALUE_ITEM_W, PDH_FMT_DOUBLE, PDH_HCOUNTER, PDH_HQUERY};

// "The list did not fit, ask again with more room".
const PDH_MORE_DATA: u32 = 0x800007D2;
// "Do not cut at 100": a program using two processors reads 200.
const NO_CAP: u32 = 0x8000;

// One app and its share in percent.
#[derive(Debug, serde::Serialize)]
pub struct App {
    name: String,
    percent: f64,
}

// One app and the memory it holds, in bytes.
#[derive(Debug, serde::Serialize)]
pub struct Held {
    name: String, // the program
    bytes: f64,   // all its copies together
}

// The lists, biggest first.
#[derive(Debug, serde::Serialize)]
pub struct TopApps {
    cpu: Vec<App>,
    gpu: Vec<App>,
    memory: Vec<Held>, // who holds the most memory
}

// The name without the "#2" Windows adds to the second copy of a program.
fn base(name: &str) -> &str {
    name.split('#').next().unwrap_or(name)
}

// The biggest "count" entries, leaving out anything under half a percent.
fn top(totals: HashMap<String, f64>, count: usize) -> Vec<App> {
    let mut apps: Vec<App> = totals.into_iter().filter(|(_, p)| *p >= 0.5).map(|(name, p)| App { name, percent: p.min(100.0) }).collect();
    // Biggest first.
    apps.sort_by(|a, b| b.percent.total_cmp(&a.percent));
    apps.truncate(count);
    apps
}

// Processor share per app. The counter gives percent of ONE processor, so divide by how many there are. "_Total" and "Idle" are not apps.
fn cpu_totals(rows: &[(String, f64)], processors: f64) -> HashMap<String, f64> {
    let mut totals = HashMap::new();
    for (name, value) in rows.iter().filter(|(n, _)| n != "_Total" && n != "Idle") {
        *totals.entry(base(name).to_string()).or_insert(0.0) += value / processors;
    }
    totals
}

// Memory per app: add up the copies, leave out the rows that are not apps, keep the biggest "count".
fn memory_top(rows: &[(String, f64)], count: usize) -> Vec<Held> {
    let mut totals: HashMap<String, f64> = HashMap::new(); // name -> bytes
    for (name, value) in rows.iter().filter(|(n, _)| n != "_Total" && n != "Idle" && n != "Memory Compression") {
        *totals.entry(base(name).to_string()).or_insert(0.0) += value; // add this copy
    }
    let mut list: Vec<Held> = totals.into_iter().map(|(name, bytes)| Held { name, bytes }).collect(); // table -> list
    list.sort_by(|a, b| b.bytes.total_cmp(&a.bytes)); // biggest first
    list.truncate(count); // only as many as asked
    list
}

// Graphics share per app: add up each app's use of each engine, then take the app's busiest engine (like Task Manager).
fn gpu_totals(rows: &[(String, f64)], names: &HashMap<u32, String>) -> HashMap<String, f64> {
    // (app, engine) -> use.
    let mut engines: HashMap<(String, String), f64> = HashMap::new();
    for (instance, value) in rows {
        // The instance looks like "pid_1234_luid_..._engtype_3D".
        let Some((pid, engine)) = instance.strip_prefix("pid_").and_then(|rest| rest.split_once('_')) else { continue };
        let Some(name) = pid.parse().ok().and_then(|pid: u32| names.get(&pid)) else { continue };
        *engines.entry((name.clone(), engine.to_string())).or_insert(0.0) += value;
    }
    let mut totals: HashMap<String, f64> = HashMap::new();
    for ((name, _), value) in engines {
        let best = totals.entry(name).or_insert(0.0);
        *best = best.max(value);
    }
    totals
}

// All (instance name, number) rows of one counter. Empty when Windows gives nothing.
fn rows(counter: PDH_HCOUNTER, format: PDH_FMT) -> Vec<(String, f64)> {
    let mut list = Vec::new();
    unsafe {
        // First ask how much room the answer needs.
        let (mut size, mut count) = (0u32, 0u32);
        if PdhGetFormattedCounterArrayW(counter, format, &mut size, &mut count, None) != PDH_MORE_DATA {
            return list;
        }
        // u64 numbers, so the buffer starts at a position the data may need.
        let mut buffer = vec![0u64; (size as usize).div_ceil(8)];
        let items = buffer.as_mut_ptr() as *mut PDH_FMT_COUNTERVALUE_ITEM_W;
        if PdhGetFormattedCounterArrayW(counter, format, &mut size, &mut count, Some(items)) != 0 {
            return list;
        }
        for index in 0..count as usize {
            let item = std::ptr::read_unaligned(items.add(index));
            // 0 and 1 mean the number can be trusted.
            if item.FmtValue.CStatus <= 1 {
                list.push((item.szName.to_string().unwrap_or_default(), item.FmtValue.Anonymous.doubleValue));
            }
        }
    }
    list
}

// Open a query, read twice one second apart, work out both lists.
fn measure(count: usize) -> Result<TopApps, String> {
    let fail = || "Windows did not give the app counters.".to_string();
    let mut query = PDH_HQUERY::default();
    if unsafe { PdhOpenQueryW(PCWSTR::null(), 0, &mut query) } != 0 {
        return Err(fail());
    }
    // Processor time, program number, graphics use.
    let (mut time, mut id, mut graphics) = (PDH_HCOUNTER::default(), PDH_HCOUNTER::default(), PDH_HCOUNTER::default());
    let has_cpu = unsafe { PdhAddEnglishCounterW(query, w!("\\Process(*)\\% Processor Time"), 0, &mut time) == 0 && PdhAddEnglishCounterW(query, w!("\\Process(*)\\ID Process"), 0, &mut id) == 0 };
    // The memory only this program uses (Task Manager's "Memory" column).
    let mut held = PDH_HCOUNTER::default();
    let has_memory = unsafe { PdhAddEnglishCounterW(query, w!("\\Process(*)\\Working Set - Private"), 0, &mut held) } == 0;
    // A PC may have no graphics counter: then that list stays empty.
    let has_gpu = unsafe { PdhAddEnglishCounterW(query, w!("\\GPU Engine(*)\\Utilization Percentage"), 0, &mut graphics) } == 0;
    // Rates need two readings.
    unsafe { PdhCollectQueryData(query) };
    std::thread::sleep(Duration::from_secs(1));
    let collected = unsafe { PdhCollectQueryData(query) } == 0;
    let result = if has_cpu && collected {
        let processors = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1) as f64;
        // Program number -> app name.
        let names: HashMap<u32, String> = rows(id, PDH_FMT_DOUBLE).iter().map(|(n, pid)| (*pid as u32, base(n).to_string())).collect();
        let cpu = cpu_totals(&rows(time, PDH_FMT(PDH_FMT_DOUBLE.0 | NO_CAP)), processors);
        let gpu = if has_gpu { gpu_totals(&rows(graphics, PDH_FMT_DOUBLE), &names) } else { HashMap::new() };
        let memory = if has_memory { memory_top(&rows(held, PDH_FMT_DOUBLE), count) } else { Vec::new() }; // empty when Windows gives none
        Ok(TopApps { cpu: top(cpu, count), gpu: top(gpu, count), memory })
    } else {
        Err(fail())
    };
    // Close what we opened.
    unsafe { PdhCloseQuery(query) };
    result
}

// The page asks for the top "count" apps. It takes a second, so it runs beside the main thread.
#[tauri::command]
pub async fn top_apps(count: usize) -> Result<TopApps, String> {
    tauri::async_runtime::spawn_blocking(move || measure(count.clamp(1, 6))).await.map_err(|e| e.to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;

    // Copies of one program add up; "_Total" and "Idle" are left out; graphics takes the busiest engine.
    #[test]
    fn adds_up_per_app() {
        let cpu = cpu_totals(&[("a".into(), 40.0), ("a#1".into(), 40.0), ("Idle".into(), 300.0), ("_Total".into(), 400.0)], 4.0);
        assert_eq!(cpu.len(), 1);
        assert_eq!(cpu["a"], 20.0);
        let names = HashMap::from([(1, "g".to_string()), (2, "g".to_string())]);
        let gpu = gpu_totals(&[("pid_1_engtype_3D".into(), 10.0), ("pid_2_engtype_3D".into(), 15.0), ("pid_1_engtype_VideoDecode".into(), 5.0)], &names);
        assert_eq!(gpu["g"], 25.0);
    }

    // The real counters of this PC can be read.
    #[test]
    fn reads_this_pc() {
        let apps = measure(4).unwrap();
        println!("{apps:?}");
        assert!(!apps.cpu.is_empty());
        assert!(!apps.memory.is_empty()); // memory is read too
    }
}
