import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

export interface ReleasePackage {
    version: string;
    tag: string;
    releaseName: string;
    edition: string;
    cpuTarget: string;
    filename: string;
    size: number;
    downloadUrl: string;
    checksumUrl: string;
}

export interface DownloadProgress {
    stage: string;
    downloaded: number;
    total: number;
    percent: number;
    bytesPerSecond: number;
}

export interface InstallationProgress {
    stage: string;
    message: string;
}

export interface InstallationResult {
    version: string;
    edition: string;
    engineDirectory: string;
    verifiedFiles: number;
}

export function getLatestEngineRelease() {
    return invoke<ReleasePackage>(
        "get_latest_engine_release"
    );
}

export function installLatestEngine(expectedVersion?: string) {
    return invoke<InstallationResult>(
        "install_latest_engine",
        { expectedVersion: expectedVersion ?? null }
    );
}

export function cancelEngineDownload() {
    return invoke<void>(
        "cancel_engine_download"
    );
}

export function isEngineInstalling() {
    return invoke<boolean>(
        "is_engine_installing"
    );
}

export function onDownloadProgress(
    callback: (progress: DownloadProgress) => void
) {
    return listen<DownloadProgress>(
        "engine-download-progress",
        event => callback(event.payload)
    );
}

export function onInstallationProgress(
    callback: (progress: InstallationProgress) => void
) {
    return listen<InstallationProgress>(
        "engine-installation-progress",
        event => callback(event.payload)
    );
}

export interface InstalledEngine {
    state: string;
    version: string | null;
    edition: string | null;
    cpuTarget: string | null;
    commit: string | null;
    directory: string;
    verifiedFiles: number;
    message: string;
}

export function getInstalledEngine() {
    return invoke<InstalledEngine>("get_installed_engine");
}

export interface RegisteredEngine {
    version: string;
    edition: string;
    cpuTarget: string;
    directory: string;
    commit: string | null;
    managed: boolean;
}

export interface EngineRegistry {
    installations: RegisteredEngine[];
}

export function getEngineRegistry() {
    return invoke<EngineRegistry>(
        "get_engine_registry"
    );
}

export async function selectRegisteredEngine(directory: string) {
    const installing = await isEngineInstalling();

    if (installing) {
        throw new Error("Wait until installation is complete.");
    }

    const status = await invoke<{ state: string }>(
        "get_engine_status"
    );

    if (["running", "launching", "validating"].includes(status.state)) {
        throw new Error("Close the game before switching engines.");
    }

    return invoke<InstalledEngine>(
        "select_registered_engine",
        { directory }
    );
}

export interface RegistrationReport {
    discovered: number;
    verified: number;
    added: number;
    updated: number;
    unchanged: number;
    rejected: number;
    verificationErrors: number;
    scanIncomplete: boolean;
    elapsedMs: number;
}

export function scanAndRegisterEngines(deep = false) {
    return invoke<RegistrationReport>(
        "auto_register_engines",
        { deep }
    );
}

export function getWithdrawnVersions() {
    return invoke<string[]>("get_withdrawn_versions");
}


export function cancelEngineScan() {
    return invoke<boolean>("cancel_engine_scan");
}

export interface EngineScanStatus {
    running: boolean;
    mode: string | null;
    cancellationRequested: boolean;
}

export function getEngineScanStatus() {
    return invoke<EngineScanStatus>("get_engine_scan_status");
}
