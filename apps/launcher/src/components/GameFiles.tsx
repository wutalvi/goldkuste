
import RuntimeDependencies from "./RuntimeDependencies";
import BuildCompatibility from "./BuildCompatibility";
import EngineIntegrity from "./EngineIntegrity";
import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { FolderOpen, Layers, CheckCircle, XCircle, Save } from "lucide-react";
import { selectDirectory } from "../services/directories";
import "./GameFiles.css";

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
    files: { name: string; present: boolean }[];
    buildInfo: unknown;
}

interface GameFilesProps {
    runtimeBusy: boolean;
    onBusyChange: (busy: boolean) => void;
}

export default function GameFiles({
    runtimeBusy,
    onBusyChange,
}: GameFilesProps) {
    const [config, setConfig] = useState<LauncherConfig>({
        gameDirectory: "",
        engineDirectory: "",
        adaptiveWorkers: false,
        diagnostics: false,
        optimizationProfile: "B",
    });

    const [status, setStatus] = useState<InstallationStatus | null>(null);
    const [message, setMessage] = useState("");
    const [busy, setBusy] = useState(true);
    const [loaded, setLoaded] = useState(false);

    useEffect(() => {
        invoke<LauncherConfig>("load_launcher_config")
            .then(async data => {
                setConfig(data);
                setLoaded(true);

                const result = await invoke<InstallationStatus>(
                    "validate_installation",
                    {
                        gameDirectory: data.gameDirectory,
                        engineDirectory: data.engineDirectory,
                    }
                );

                setStatus(result);
            })
            .catch(error => setMessage(String(error)))
            .finally(() => setBusy(false));
    }, []);

    useEffect(() => {
        onBusyChange(busy);
        return () => onBusyChange(false);
    }, [busy, onBusyChange]);

    async function browse(key: "gameDirectory" | "engineDirectory") {
        setBusy(true);
        setMessage("");

        try {
            const selected = await selectDirectory(
                key === "gameDirectory"
                    ? "Select game directory"
                    : "Select Goldkuste installation",
                config[key]
            );

            if (selected) {
                setConfig(previous => ({
                    ...previous,
                    [key]: selected,
                }));

                setStatus(null);
            }
        } catch (error) {
            setMessage(String(error));
        } finally {
            setBusy(false);
        }
    }

    async function validate(save: boolean) {
        setBusy(true);
        setMessage("");
        setStatus(null);

        try {
            const result = await invoke<InstallationStatus>(
                "validate_installation",
                {
                    gameDirectory: config.gameDirectory,
                    engineDirectory: config.engineDirectory,
                }
            );

            setStatus(result);

            if (save) {
                if (
                    (config.gameDirectory && !result.gameValid) ||
                    (config.engineDirectory && !result.engineValid)
                ) {
                    setMessage(
                        !result.gameValid
                            ? "The selected game directory is invalid."
                            : result.engineMessage
                    );
                    return;
                }

                const updated = await invoke<LauncherConfig>(
                    "save_installation_paths",
                    {
                        gameDirectory: config.gameDirectory,
                        engineDirectory: config.engineDirectory,
                    }
                );

                setConfig(updated);
                setMessage("Configuration saved successfully.");
            } else {
                setMessage(
                    result.gameValid && result.engineValid
                        ? "File presence checks passed."
                        : "Installation is incomplete."
                );
            }
        } catch (error) {
            setMessage(String(error));
        } finally {
            setBusy(false);
        }
    }

    return (
        <div className="game-files">
            <section className="gf-panel">
                <h2>Directories</h2>

                {([
                    ["gameDirectory", "Game installation", FolderOpen],
                    ["engineDirectory", "Engine installation", Layers],
                ] as const).map(([key, label, Icon]) => (
                    <div className="gf-directory" key={key}>
                        <label>
                            <Icon size={17} />
                            {label}
                        </label>

                        <div className="gf-path-row">
                            <input
                                value={config[key]}
                                placeholder="Select directory..."
                                readOnly
                            />

                            <button
                                disabled={busy || !loaded || runtimeBusy}
                                onClick={() => browse(key)}
                            >
                                Browse
                            </button>
                        </div>
                    </div>
                ))}
            </section>

            <section className="gf-panel">
                <h2>Installation checks</h2>

                {status && (
                    <p className="gf-message">
                        {status.engineMessage}
                    </p>
                )}

                {status ? (
                    [
                        {
                            name: "Game directory",
                            present: status.gameValid,
                        },
                        ...status.files,
                        {
                            name: "Readable build metadata",
                            present: status.buildInfo !== null,
                        },
                    ].map(file => (
                        <div className="gf-check" key={file.name}>
                            <span>{file.name}</span>

                            {file.present
                                ? <CheckCircle size={16} className="gf-ok" />
                                : <XCircle size={16} className="gf-fail" />}
                        </div>
                    ))
                ) : (
                    <p>Installation not verified.</p>
                )}

                <div className="gf-actions">
                    <button
                        disabled={busy || !loaded || runtimeBusy}
                        onClick={() => validate(false)}
                    >
                        Verify files
                    </button>

                    <button
                        className="gf-primary"
                        disabled={busy || !loaded || runtimeBusy}
                        onClick={() => validate(true)}
                    >
                        <Save size={16} />
                        Save directories
                    </button>
                </div>

                {message && (
                    <p role="status" className="gf-message">
                        {message}
                    </p>
                )}
            </section>
            <details className="gf-panel gk-advanced-checks">
                <summary>Advanced verification</summary>
                <div className="gk-advanced-content">
                    <EngineIntegrity
                key={config.engineDirectory}
                engineDirectory={config.engineDirectory}
                disabled={busy || !loaded || runtimeBusy}
            />
            <BuildCompatibility
                key={`compatibility-${config.engineDirectory}`}
                engineDirectory={config.engineDirectory}
                disabled={busy || !loaded || runtimeBusy}
            />
            <RuntimeDependencies
                key={`runtime-${config.engineDirectory}`}
                engineDirectory={config.engineDirectory}
                disabled={busy || !loaded || runtimeBusy}
            />
                </div>
            </details>

        </div>
    );
}
