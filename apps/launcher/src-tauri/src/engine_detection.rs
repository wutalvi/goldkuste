use sysinfo::{System, ProcessesToUpdate};
use std::sync::Mutex;
use std::time::{Duration, Instant};

struct ProcessCache {
    system: System,
    refreshed: Option<Instant>,
    pid: Option<u32>,
}

static CACHE: Mutex<Option<ProcessCache>> = Mutex::new(None);

pub fn detect_engine(force: bool) -> Option<u32> {
    let mut guard = CACHE.lock().ok()?;

    let cache = guard.get_or_insert_with(|| ProcessCache {
        system: System::new(),
        refreshed: None,
        pid: None,
    });

    if !force {
        if let Some(last) = cache.refreshed {
            if last.elapsed() < Duration::from_secs(2) {
                return cache.pid;
            }
        }
    }

    cache.system.refresh_processes(
        ProcessesToUpdate::All,
        true,
    );

    cache.pid = cache.system.processes()
        .iter()
        .filter(|(_, process)| {
            process.name()
                .to_string_lossy()
                .eq_ignore_ascii_case("victory-amd.exe")
        })
        .map(|(pid, _)| pid.as_u32())
        .min();

    cache.refreshed = Some(Instant::now());

    cache.pid
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn process_detection_is_available() {
        let _ = detect_engine(true);
    }
}
