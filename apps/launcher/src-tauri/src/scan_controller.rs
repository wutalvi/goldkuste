use serde::Serialize;
use std::sync::{
    Arc,
    Mutex,
    atomic::{AtomicBool, Ordering},
};

struct ActiveScan {
    mode: String,
    committing: bool,
    cancel: Arc<AtomicBool>,
}

static ACTIVE: Mutex<Option<ActiveScan>> =
    Mutex::new(None);

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScanStatus {
    pub running: bool,
    pub mode: Option<String>,
    pub cancellation_requested: bool,
}

pub(crate) struct ScanGuard {
    token: Arc<AtomicBool>,
}

impl ScanGuard {
    pub(crate) fn begin_commit(&self) -> Result<(), String> {
        let mut active = ACTIVE.lock()
            .map_err(|e| e.to_string())?;

        let scan = active.as_mut()
            .filter(|s| Arc::ptr_eq(&s.cancel, &self.token))
            .ok_or("Operation is no longer active")?;

        if scan.cancel.load(Ordering::Acquire) {
            return Err("Engine discovery cancelled".into());
        }

        scan.committing = true;
        Ok(())
    }

    pub(crate) fn token(&self) -> &AtomicBool {
        &self.token
    }
}

impl Drop for ScanGuard {
    fn drop(&mut self) {
        let mut active = ACTIVE.lock()
            .unwrap_or_else(|e| e.into_inner());

        if let Some(scan) = active.as_ref() {
            if Arc::ptr_eq(&scan.cancel, &self.token) {
                *active = None;
            }
        }
    }
}

pub(crate) fn begin(mode: &str)
    -> Result<ScanGuard, String>
{
    let mut active = ACTIVE.lock()
        .map_err(|e| e.to_string())?;

    if active.is_some() {
        return Err("An engine scan is already running".into());
    }

    let token = Arc::new(AtomicBool::new(false));

    *active = Some(ActiveScan {
        mode: mode.into(),
        cancel: Arc::clone(&token),
        committing: false,
    });

    Ok(ScanGuard { token })
}

#[tauri::command]
pub fn cancel_engine_scan() -> Result<bool, String> {
    let active = ACTIVE.lock()
        .map_err(|e| e.to_string())?;

    match active.as_ref() {
        Some(scan) if scan.committing => Ok(false),
        Some(scan) if scan.mode == "launch" || scan.mode == "selection" => Ok(false),
        Some(scan) => {
            scan.cancel.store(true, Ordering::Release);
            Ok(true)
        }
        None => Ok(false),
    }
}

#[tauri::command]
pub fn get_engine_scan_status()
    -> Result<ScanStatus, String>
{
    let active = ACTIVE.lock()
        .map_err(|e| e.to_string())?;

    Ok(match active.as_ref() {
        Some(scan) => ScanStatus {
            running: true,
            mode: Some(scan.mode.clone()),
            cancellation_requested:
                scan.cancel.load(Ordering::Acquire),
        },
        None => ScanStatus {
            running: false,
            mode: None,
            cancellation_requested: false,
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scan_controller_lifecycle() {
        assert!(!get_engine_scan_status().unwrap().running);
        assert!(!cancel_engine_scan().unwrap());

        let guard = begin("quick").unwrap();

        let status = get_engine_scan_status().unwrap();

        assert!(status.running);
        assert_eq!(status.mode.as_deref(), Some("quick"));
        assert!(!status.cancellation_requested);

        assert!(begin("deep").is_err());

        assert!(cancel_engine_scan().unwrap());
        assert!(guard.token().load(Ordering::Acquire));

        assert!(
            get_engine_scan_status()
                .unwrap()
                .cancellation_requested
        );

        drop(guard);

        assert!(!get_engine_scan_status().unwrap().running);

        let next = begin("deep").unwrap();

        assert!(!next.token().load(Ordering::Acquire));

        next.begin_commit().unwrap();

        assert!(!cancel_engine_scan().unwrap());
        assert!(!next.token().load(Ordering::Acquire));

        drop(next);

        assert!(!get_engine_scan_status().unwrap().running);
    }
}
