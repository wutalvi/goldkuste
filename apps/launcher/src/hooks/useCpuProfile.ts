import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";

interface CpuCapabilities {
    vendor: string;
    family: number;
    model: number;
    avx2: boolean;
    avx512f: boolean;
    x8664V3: boolean;
}

export function useCpuProfile() {
    const [cpu, setCpu] = useState<CpuCapabilities | null>(null);
    const [profileError, setProfileError] = useState("");

    useEffect(() => {
        let active = true;

        invoke<CpuCapabilities>("get_cpu_capabilities")
            .then(data => {
                if (active) setCpu(data);
            })
            .catch(error => {
                if (active) setProfileError(String(error));
            });

        return () => { active = false; };
    }, []);

    const zen5Candidate =
        cpu?.vendor === "AuthenticAMD" &&
        cpu.family === 0x1a &&
        cpu.model === 0x44 &&
        cpu.avx512f &&
        cpu.x8664V3;

    const target = !cpu
        ? "Detecting..."
        : !cpu.x8664V3
            ? "Incompatible"
            : zen5Candidate
                ? "Zen5 Optimized"
                : "Universal";

    const detail = profileError
        ? "CPU detection failed"
        : !cpu
            ? "Checking CPU capabilities"
            : !cpu.x8664V3
                ? "x86-64-v3 required"
                : zen5Candidate
                    ? "Zen 5 candidate / validation pending"
                    : "x86-64-v3 supported";

    return { cpu, target, detail, profileError };
}
