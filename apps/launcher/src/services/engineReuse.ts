import { invoke } from "@tauri-apps/api/core";

export interface EngineReuseReport {
    state: "configured" | "reused" | "missing";
    directory: string | null;
    version: string | null;
    edition: string | null;
}

let startup: Promise<EngineReuseReport> | null = null;

export function resolveExistingEngine(): Promise<EngineReuseReport> {
    if (!startup) {
        startup = invoke<EngineReuseReport>(
            "resolve_existing_engine"
        ).catch((error) => {
            startup = null;
            throw error;
        });
    }

    return startup;
}
