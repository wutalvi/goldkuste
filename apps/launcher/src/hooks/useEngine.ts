import { useState, useEffect, useRef } from "react";
import { invoke } from "@tauri-apps/api/core";

interface EngineStatus {
    state: string;
    message: string;
    pid: number | null;
    exitCode: number | null;
}

interface LauncherConfig {
    gameDirectory: string;
    engineDirectory: string;
    adaptiveWorkers: boolean;
    diagnostics: boolean;
    asyncCompute?: boolean | null;
    submitAhead?: boolean | null;
    optimizationProfile: "A" | "B";
}

interface InstallationStatus {
    gameValid: boolean;
    engineValid: boolean;
    engineState: string;
    engineMessage: string;
    engineVersion: string | null;
}

async function validate(config: LauncherConfig) {
    return invoke<InstallationStatus>(
        "validate_installation",
        {
            gameDirectory: config.gameDirectory,
            engineDirectory: config.engineDirectory,
        }
    );
}

export function useEngine() {
    const [status, setStatus] = useState<EngineStatus>({
        state: "idle",
        message: "Engine is not running",
        pid: null,
        exitCode: null,
    });

    const [presence, setPresence] =
        useState<InstallationStatus | null>(null);

    const [installing, setInstalling] = useState(false);
    const [starting, setStarting] = useState(false);
    const [initializing, setInitializing] = useState(true);
    const [statusAvailable, setStatusAvailable] = useState(false);
    const [operationActive, setOperationActive] = useState(false);
    const [error, setError] = useState("");
    const [pollError, setPollError] = useState("");

    const launchLock = useRef(false);

    useEffect(() => {
        let active = true;
        let timer: ReturnType<typeof setTimeout>;

        async function refresh() {
            try {
                const [runtime, installation] =
                    await Promise.allSettled([
                        Promise.all([
                            invoke<EngineStatus>("get_engine_status"),
                            invoke<boolean>("is_engine_installing"),
                            invoke<{ running: boolean }>(
                                "get_engine_scan_status"
                            ),
                        ]),
                        invoke<LauncherConfig>(
                            "load_launcher_config"
                        ).then(validate),
                    ]);

                if (!active || launchLock.current) return;

                const errors: string[] = [];

                if (runtime.status === "fulfilled") {
                    const [current, downloading, operation] =
                        runtime.value;

                    setStatus(current);
                    setInstalling(downloading);
                    setOperationActive(operation.running);
                    setStatusAvailable(true);
                } else {
                    setStatusAvailable(false);
                    errors.push(String(runtime.reason));
                }

                if (installation.status === "fulfilled") {
                    setPresence(installation.value);
                } else {
                    setPresence(null);
                    errors.push(String(installation.reason));
                }

                setPollError(errors.join(" "));
            } finally {
                if (active) {
                    setInitializing(false);
                    timer = setTimeout(refresh, 1500);
                }
            }
        }

        void refresh();

        return () => {
            active = false;
            clearTimeout(timer);
        };
    }, []);

    const engineState = presence?.engineState ?? "checking";
    const engineVersion = presence?.engineVersion ?? null;

    const gameConfigured = presence?.gameValid ?? false;

    const engineConfigured =
        presence?.engineValid === true &&
        engineState === "present";

    const configured = gameConfigured && engineConfigured;

    const running = status.state === "running";

    const busy =
        initializing ||
        !statusAvailable ||
        operationActive ||
        starting ||
        installing ||
        ["validating", "launching", "running"].includes(status.state);

    async function launch(openGameFiles?: () => void) {
        if (busy || launchLock.current) return;

        launchLock.current = true;
        setStarting(true);
        setError("");

        try {
            const config = await invoke<LauncherConfig>(
                "load_launcher_config"
            );

            const current = await validate(config);

            setPresence(current);

            if (
                !current.gameValid ||
                !current.engineValid ||
                current.engineState !== "present"
            ) {
                setError(current.engineMessage);
                openGameFiles?.();
                return;
            }

            const result = await invoke<EngineStatus>(
                "launch_engine"
            );

            setStatus(result);

            if (result.state === "failed") {
                setError(result.message);
            }
        } catch (reason) {
            setError(String(reason));
        } finally {
            launchLock.current = false;
            setStarting(false);
        }
    }

    const label =
        initializing
            ? "CHECKING..."
            : !statusAvailable
                ? "STATUS UNAVAILABLE"
                : running
                    ? "GAME RUNNING"
                    : installing
                        ? "INSTALLING ENGINE..."
                        : starting || status.state === "validating"
                            ? "VERIFYING ENGINE..."
                            : status.state === "launching"
                                ? "LAUNCHING..."
                                : operationActive
                                    ? "OPERATION IN PROGRESS"
                                    : engineState === "withdrawn"
                                        ? "VIEW UPDATES"
                                        : !engineConfigured
                                            ? "LOCATE ENGINE"
                                            : !gameConfigured
                                                ? "CONFIGURE GAME"
                                                : status.state === "failed" || error
                                                    ? "RETRY LAUNCH"
                                                    : "PLAY GAME";

    const title =
        initializing
            ? "Checking launcher configuration"
            : !statusAvailable
                ? "Unable to read launcher status"
                : running
                    ? "Engine session active"
                    : installing
                        ? "Installing Goldkuste"
                        : starting || status.state === "validating"
                            ? "Verifying installation"
                            : status.state === "launching"
                                ? "Starting Goldkuste"
                                : operationActive
                                    ? "Engine operation in progress"
                                    : engineState === "withdrawn"
                                        ? "Withdrawn engine version"
                                        : engineState === "missing"
                                            ? "Engine directory missing"
                                            : engineState === "incomplete"
                                                ? "Incomplete installation"
                                                : engineState === "unknown_version"
                                                    ? "Unknown engine version"
                                                    : !engineConfigured
                                                        ? "Engine setup required"
                                                        : !gameConfigured
                                                            ? "Game directory required"
                                                            : status.state === "failed" || error
                                                                ? "Engine launch failed"
                                                                : "Ready for pre-launch checks";

    const setupMessage =
        !presence
            ? "Waiting for installation validation"
            : !engineConfigured
                ? presence.engineMessage
                : !gameConfigured
                    ? "Select a valid game directory in Game files"
                    : status.message;

    return {
        status,
        configured,
        gameConfigured,
        engineConfigured,
        engineState,
        engineVersion,
        installing,
        busy,
        label,
        title,
        setupMessage,
        error: error || pollError,
        launch,
    };
}
