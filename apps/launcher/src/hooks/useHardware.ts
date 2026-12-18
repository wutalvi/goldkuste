import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";

export interface GpuInfo {
    name: string;
    vendorId: number;
    deviceId: number;
    dedicatedMemory: number;
    sharedMemory: number;
}

export interface HardwareInfo {
    cpuName: string;
    cpuVendor: string;
    physicalCores: number | null;
    logicalCores: number;
    totalMemory: number;
    availableMemory: number;
    gpus: GpuInfo[];
    gpuError: string | null;
    architecture: string;
}

let request: Promise<HardwareInfo> | undefined;

export function useHardware() {
    const [hardware, setHardware] = useState<HardwareInfo | null>(null);
    const [hardwareError, setHardwareError] = useState("");
    const [loading, setLoading] = useState(true);

    useEffect(() => {
        let active = true;

        request ??= invoke<HardwareInfo>("get_hardware_info");

        request
            .then(data => {
                if (active) setHardware(data);
            })
            .catch(error => {
                request = undefined;
                if (active) setHardwareError(String(error));
            })
            .finally(() => {
                if (active) setLoading(false);
            });

        return () => {
            active = false;
        };
    }, []);

    return { hardware, hardwareError, loading };
}

export function formatGiB(bytes: number): string {
    return `${(bytes / 1073741824).toFixed(1)} GiB`;
}
