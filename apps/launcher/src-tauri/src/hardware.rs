use serde::Serialize;
use sysinfo::System;
use windows::Win32::Graphics::Dxgi::{
    CreateDXGIFactory1,
    IDXGIFactory1,
    DXGI_ADAPTER_FLAG_SOFTWARE,
    DXGI_ERROR_NOT_FOUND,
};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GpuInfo {
    name: String,
    vendor_id: u32,
    device_id: u32,
    dedicated_memory: u64,
    shared_memory: u64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HardwareInfo {
    cpu_name: String,
    cpu_vendor: String,
    physical_cores: Option<usize>,
    logical_cores: usize,
    total_memory: u64,
    available_memory: u64,
    gpus: Vec<GpuInfo>,
    gpu_error: Option<String>,
    architecture: String,
}

fn enumerate_gpus() -> Result<Vec<GpuInfo>, String> {
    let factory: IDXGIFactory1 = unsafe {
        CreateDXGIFactory1()
    }.map_err(|e| e.to_string())?;

    let mut gpus = Vec::new();
    let mut index = 0;

    loop {
        let adapter = match unsafe {
            factory.EnumAdapters1(index)
        } {
            Ok(adapter) => adapter,
            Err(e) if e.code() == DXGI_ERROR_NOT_FOUND => break,
            Err(e) => return Err(e.to_string()),
        };

        index += 1;

        let desc = unsafe {
            adapter.GetDesc1()
        }.map_err(|e| e.to_string())?;

        if desc.Flags & DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32 != 0 {
            continue;
        }

        let name = String::from_utf16_lossy(&desc.Description)
            .trim_end_matches('\0')
            .trim()
            .to_owned();

        gpus.push(GpuInfo {
            name,
            vendor_id: desc.VendorId,
            device_id: desc.DeviceId,
            dedicated_memory: desc.DedicatedVideoMemory as u64,
            shared_memory: desc.SharedSystemMemory as u64,
        });
    }

    gpus.sort_by_key(|gpu| {
        std::cmp::Reverse(gpu.dedicated_memory)
    });

    Ok(gpus)
}

fn detect_hardware() -> HardwareInfo {
    let mut system = System::new_all();

    system.refresh_memory();

    let cpu = system.cpus().first();

    let (gpus, gpu_error) = match enumerate_gpus() {
        Ok(gpus) => (gpus, None),
        Err(error) => (Vec::new(), Some(error)),
    };

    HardwareInfo {
        cpu_name: cpu
            .map(|cpu| cpu.brand().trim().to_owned())
            .unwrap_or_else(|| "Unknown processor".into()),

        cpu_vendor: cpu
            .map(|cpu| cpu.vendor_id().to_owned())
            .unwrap_or_else(|| "Unknown".into()),

        physical_cores: system.physical_core_count(),
        logical_cores: system.cpus().len(),
        total_memory: system.total_memory(),
        available_memory: system.available_memory(),
        gpus,
        gpu_error,
        architecture: std::env::consts::ARCH.to_owned(),
    }
}

#[tauri::command]
pub async fn get_hardware_info() -> Result<HardwareInfo, String> {
    tauri::async_runtime::spawn_blocking(detect_hardware)
        .await
        .map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hardware_snapshot_contains_cpu_and_memory() {
        let hardware = detect_hardware();

        assert!(!hardware.cpu_name.is_empty());
        assert!(hardware.logical_cores > 0);
        assert!(hardware.total_memory > 0);
        assert!(hardware.available_memory <= hardware.total_memory);
    }
}
