import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { RefreshCw, Save } from "lucide-react";
import EngineInstallation from "./EngineInstallation";
import "./LauncherWorkspace.css";

interface Props {
    page: string;
    description: string;
    runtimeBusy: boolean;
    onBusyChange: (busy: boolean) => void;
}

interface Profile {
    id: string;
    name: string;
    settingsPath: string;
}

interface GraphicsSettings {
    revision: string;
    values: Record<string, string>;
}

interface Preferences {
    gameDirectory: string;
    engineDirectory: string;
    adaptiveWorkers: boolean;
    diagnostics: boolean;
    asyncCompute?: boolean | null;
    submitAhead?: boolean | null;
}

interface LauncherStartupLog {
    path: string;
    content: string;
}

interface Diagnostics {
    filename: string | null;
    directory: string;
    content: string;
}

const graphicsOptions: [string, string, string[]][] = [
    ["picture_mode", "Console profile", [
        "default", "series-s", "series-x"
    ]],
    ["resolution", "Output resolution", [
        "default", "5120x1440", "3840x2400",
        "3840x2160", "3840x1600", "3440x1440",
        "2560x1600", "2560x1440", "2560x1080",
        "1920x1200", "1920x1080", "1680x1050",
        "1664x936", "1280x800", "1280x720"
    ]],
    ["display_mode", "Display mode", [
        "default", "windowed", "borderless", "fullscreen"
    ]],
    ["upscaler", "Upscaler", ["default", "off", "fsr"]],
    ["fsr_version", "AMD FSR version", ["default", "3.1", "4"]],
    ["upscaler_mode", "Rendering quality", [
        "default", "native", "ultra quality", "quality",
        "balanced", "performance", "ultra performance"
    ]],
    ["frame_generation", "Frame generation", [
        "default", "off", "2x"
    ]],
    ["texture_detail", "Texture detail", [
        "default", "full", "1 level down", "2 levels down"
    ]],
    ["anisotropy", "Texture filtering", [
        "default", "16x", "title"
    ]],
    ["motion_blur", "Motion blur", ["default", "off", "on"]],
];

const performanceOptions: [string, string, string[]][] = [
    ["frame_rate", "Frame-rate target", [
        "default", "20", "30", "40", "60",
        "100", "110", "120", "unlimited"
    ]],
    ["vsync", "Vertical synchronization", [
        "default", "off", "on"
    ]],
];

export default function LauncherWorkspace({
    page,
    description,
    runtimeBusy,
    onBusyChange,
}: Props) {
    const [busy, setBusy] = useState(false);
    const [message, setMessage] = useState("");
    const [profiles, setProfiles] = useState<Profile[]>([]);
    const [selected, setSelected] = useState("");
    const [graphics, setGraphics] =
        useState<GraphicsSettings | null>(null);
    const [changes, setChanges] =
        useState<Record<string, string>>({});
    const [preferences, setPreferences] =
        useState<Preferences | null>(null);

    const [runtimeControls, setRuntimeControls] =
        useState(false);
    const [diagnostics, setDiagnostics] =
        useState<Diagnostics | null>(null);

    const [startupLog, setStartupLog] =
        useState<LauncherStartupLog | null>(null);

    const locked = busy || runtimeBusy;

    async function refreshStartupLog() {
        setBusy(true);
        setMessage("");

        try {
            const result = await invoke<LauncherStartupLog>(
                "read_launcher_startup_log"
            );

            setStartupLog(result);
        } catch (reason) {
            setMessage(String(reason));
        } finally {
            setBusy(false);
        }
    }

    useEffect(() => {
        onBusyChange(busy);
        return () => onBusyChange(false);
    }, [busy, onBusyChange]);

    async function refresh() {
        setBusy(true);
        setMessage("");

        try {
            const config = await invoke<Preferences>(
                "load_launcher_config"
            );

            setPreferences(config);

            setRuntimeControls(
                await invoke<boolean>("supports_runtime_controls")
            );

            const available = await invoke<Profile[]>(
                "list_user_profiles"
            );

            setProfiles(available);
            setGraphics(null);
            setChanges({});
            setDiagnostics(null);
            setSelected("");

            if (page === "Diagnostics") {
                setStartupLog(
                    await invoke<LauncherStartupLog>(
                        "read_launcher_startup_log"
                    )
                );
            }
        } catch (error) {
            setMessage(String(error));
        } finally {
            setBusy(false);
        }
    }

    useEffect(() => {
        if (page !== "Updates") {
            void refresh();
        }
    }, [page]);

    async function selectProfile(id: string) {
        setSelected(id);
        setGraphics(null);
        setChanges({});
        setDiagnostics(null);
        setMessage("");

        if (!id) return;

        setBusy(true);

        try {
            if (page === "Diagnostics") {
                setDiagnostics(await invoke<Diagnostics>(
                    "read_runtime_diagnostics",
                    { profileId: id }
                ));
            } else {
                setGraphics(await invoke<GraphicsSettings>(
                    "read_graphics_settings",
                    { profileId: id }
                ));
            }
        } catch (error) {
            setMessage(String(error));
        } finally {
            setBusy(false);
        }
    }

    async function saveGraphics() {
        if (!graphics || !selected || locked) return;

        setBusy(true);
        setMessage("");

        try {
            const updated = await invoke<GraphicsSettings>(
                "save_graphics_settings",
                {
                    profileId: selected,
                    revision: graphics.revision,
                    changes,
                }
            );

            setGraphics(updated);
            setChanges({});
            setMessage("Settings saved. Changes apply on the next launch.");
        } catch (error) {
            setMessage(String(error));
        } finally {
            setBusy(false);
        }
    }

    async function savePreference(
        key: "adaptiveWorkers" | "diagnostics" | "asyncCompute" | "submitAhead",
        value: boolean
    ) {
        if (locked) return;

        setBusy(true);
        setMessage("");

        try {
            const updated = await invoke<Preferences>(
                "set_launch_preferences",
                {
                    adaptiveWorkers:
                        key === "adaptiveWorkers" ? value : null,
                    diagnostics:
                        key === "diagnostics" ? value : null,
                    asyncCompute:
                        key === "asyncCompute" ? value : null,
                    submitAhead:
                        key === "submitAhead" ? value : null,
                }
            );

            setPreferences(updated);
            setMessage("Launcher preferences saved.");
        } catch (error) {
            setMessage(String(error));
        } finally {
            setBusy(false);
        }
    }

    const profileSelector = (
        <div className="lw-field lw-profile">
            <label htmlFor="lw-profile">Engine user profile</label>

            <select
                id="lw-profile"
                value={selected}
                disabled={busy}
                onChange={event => {
                    void selectProfile(event.target.value);
                }}
            >
                <option value="">Select a saved profile</option>

                {profiles.map(profile => (
                    <option key={profile.id} value={profile.id}>
                        {profiles.filter(p =>
                        p.name.split(" / ")[0] ===
                        profile.name.split(" / ")[0]
                    ).length > 1
                        ? profile.name
                        : `Goldküste ${profile.name.split(" / ")[0]}`}
                    </option>
                ))}
            </select>

            {profiles.length === 0 && (
                <small>
                    Launch the engine once to initialize its user profile.
                </small>
            )}

            {selected && (
                <details className="lw-profile-location">
                    <summary>Profile location</summary>
                    <small className="lw-path">
                        {profiles.find(p => p.id === selected)?.settingsPath}
                    </small>
                </details>
            )}
        </div>
    );

    function graphicsFields(
        options: [string, string, string[]][]
    ) {
        if (!graphics) return null;

        return (
            <>
                <div className="lw-grid">
                    {options
                        .filter(([key]) => key in graphics.values)
                        .map(([key, label, values]) => {
                            const current = graphics.values[key];

                            const available = values.includes(current)
                                ? values
                                : [current, ...values];

                            return (
                                <div className="lw-field" key={key}>
                                    <label htmlFor={`lw-${key}`}>
                                        {label}
                                    </label>

                                    <select
                                        id={`lw-${key}`}
                                        disabled={locked}
                                        value={changes[key] ?? current}
                                        onChange={event => {
                                            setChanges(previous => {
                                                const next = {
                                                    ...previous,
                                                };

                                                if (
                                                    event.target.value
                                                    === current
                                                ) {
                                                    delete next[key];
                                                } else {
                                                    next[key] =
                                                        event.target.value;
                                                }

                                                return next;
                                            });
                                        }}
                                    >
                                        {available.map(value => (
                                            <option key={({
    "default": "Engine default",
    "native": "Native",
    "fsr": "AMD FSR",
    "on": "Enabled",
    "off": "Disabled",
    "series-s": "Series S",
    "series-x": "Series X",
    "fullscreen": "Fullscreen",
    "borderless": "Borderless",
    "windowed": "Windowed",
    "quality": "Quality",
    "balanced": "Balanced",
    "performance": "Performance",
    "ultra quality": "Ultra Quality",
    "ultra performance": "Ultra Performance",
    "full": "Full quality",
    "title": "Game default",
    "unlimited": "Unlimited",
} as Record<string, string>)[value]
    ?? value.replace(/^(\d+)x(\d+)$/, "$1 × $2")} value={({
    "default": "Engine default",
    "native": "Native",
    "fsr": "AMD FSR",
    "on": "Enabled",
    "off": "Disabled",
    "series-s": "Series S",
    "series-x": "Series X",
    "fullscreen": "Fullscreen",
    "borderless": "Borderless",
    "windowed": "Windowed",
    "quality": "Quality",
    "balanced": "Balanced",
    "performance": "Performance",
    "ultra quality": "Ultra Quality",
    "ultra performance": "Ultra Performance",
    "full": "Full quality",
    "title": "Game default",
    "unlimited": "Unlimited",
} as Record<string, string>)[value]
    ?? value.replace(/^(\d+)x(\d+)$/, "$1 × $2")}>
                                                {({
    "default": "Engine default",
    "native": "Native",
    "fsr": "AMD FSR",
    "on": "Enabled",
    "off": "Disabled",
    "series-s": "Series S",
    "series-x": "Series X",
    "fullscreen": "Fullscreen",
    "borderless": "Borderless",
    "windowed": "Windowed",
    "quality": "Quality",
    "balanced": "Balanced",
    "performance": "Performance",
    "ultra quality": "Ultra Quality",
    "ultra performance": "Ultra Performance",
    "full": "Full quality",
    "title": "Game default",
    "unlimited": "Unlimited",
} as Record<string, string>)[value]
    ?? value.replace(/^(\d+)x(\d+)$/, "$1 × $2")}
                                            </option>
                                        ))}
                                    </select>
                                </div>
                            );
                        })}
                </div>

                <div className="lw-actions">
                    <button
                        className="lw-button lw-primary"
                        disabled={
                            locked || Object.keys(changes).length === 0
                        }
                        onClick={() => void saveGraphics()}
                    >
                        <Save size={16} />
                        Apply settings
                    </button>
                </div>
            </>
        );
    }

    if (page === "Updates") {
        return (
            <div className="game-files">
                <EngineInstallation
                    disabled={runtimeBusy}
                    onBusy={setBusy}
                    onInstalled={() => {
                        setMessage("Engine selection updated.");
                    }}
                />

                {message && (
                    <div className="lw-message" role="status">
                        {message}
                    </div>
                )}
            </div>
        );
    }

    return (
        <section className="module-panel lw-panel">
            <header className="lw-header">
                <div>

                    <p>{page === "Settings"
                        ? "Persistent launcher preferences."
                        : description}</p>
                </div>

                <button
                    className="lw-button"
                    disabled={busy}
                    onClick={() => void refresh()}
                >
                    <RefreshCw size={16} />
                    Refresh
                </button>
            </header>

            {runtimeBusy && (
                <div className="lw-message">
                    Close the engine or finish the active operation
                    to modify settings.
                </div>
            )}

            {page === "Graphics" && (
                <>
                    {profileSelector}

                    {graphicsFields(graphicsOptions)}

                    <small className="lw-note">
                        Available FSR versions and native rendering depend
                        on the GPU and engine profile.
                    </small>
                </>
            )}

            {page === "Performance" && (
                <>
                    <label className="lw-toggle">
                        <span>
                            <strong>Adaptive Workers</strong>
                            <small>
                                Enable adaptive CPU worker scheduling
                                on the next launch.
                            </small>
                        </span>

                        <input
                            type="checkbox"
                            checked={preferences?.adaptiveWorkers ?? false}
                            disabled={locked || !preferences}
                            onChange={event => void savePreference(
                                "adaptiveWorkers",
                                event.target.checked
                            )}
                        />
                    </label>

                    {profileSelector}
                    {([
                        [
                            "asyncCompute",
                            "Async Compute",
                            "Allows graphics and compute workloads to overlap."
                        ],
                        [
                            "submitAhead",
                            "Submit Ahead",
                            "Processes GPU submissions on a dedicated worker."
                        ],
                    ] as const).map(([key, title, description]) => (
                        <label className="lw-toggle" key={key}>
                            <span>
                                <strong>{title}</strong>
                                <small>{description}</small>
                            </span>

                            <input
                                type="checkbox"
                                checked={preferences?.[key] ?? true}
                                disabled={
                                    locked ||
                                    !preferences ||
                                    (!runtimeControls &&
                                        (preferences?.[key] ?? true))
                                }
                                onChange={event => void savePreference(
                                    key,
                                    event.target.checked
                                )}
                            />
                        </label>
                    ))}

                    {!runtimeControls && (
                        <small className="lw-note">
                            The selected engine does not support
                            changing these runtime options.
                            Default settings remain available.
                        </small>
                    )}

                    {graphicsFields(performanceOptions)}
                </>
            )}

            {page === "Diagnostics" && (
                <>
                    <div className="lw-log">
                        <strong>Launcher startup log</strong>

                        <button
                            className="lw-button"
                            disabled={busy}
                            onClick={() => void refreshStartupLog()}
                        >
                            <RefreshCw size={16} />
                            Refresh startup log
                        </button>

                        {startupLog && (
                            <>
                                <small className="lw-path">
                                    {startupLog.path}
                                </small>

                                <pre>
                                    {startupLog.content ||
                                     "No startup output recorded."}
                                </pre>
                            </>
                        )}
                    </div>

                    {profileSelector}

                    <div className="lw-note">
                        F9 opens the performance overlay.
                        F10 opens the engine settings menu.
                    </div>

                    {selected && (
                        <button
                            className="lw-button"
                            disabled={busy}
                            onClick={() => void selectProfile(selected)}
                        >
                            <RefreshCw size={16} /> Refresh runtime log
                        </button>
                    )}

                    {diagnostics && (
                        <div className="lw-log">
                            <strong>
                                {diagnostics.filename ?? "No runtime logs"}
                            </strong>

                            <small className="lw-path">
                                {diagnostics.directory}
                            </small>

                            {diagnostics.content && (
                                <pre>{diagnostics.content}</pre>
                            )}
                        </div>
                    )}
                </>
            )}

            {page === "Settings" && (
                <>
                    <label className="lw-toggle">
                        <span>
                            <strong>Runtime diagnostics</strong>
                            <small>
                                Enable diagnostics when launching the engine.
                            </small>
                        </span>

                        <input
                            type="checkbox"
                            checked={preferences?.diagnostics ?? false}
                            disabled={locked || !preferences}
                            onChange={event => void savePreference(
                                "diagnostics",
                                event.target.checked
                            )}
                        />
                    </label>

                    <div className="lw-field">
                        <label>Selected engine</label>
                        <small className="lw-path">
                            {preferences?.engineDirectory || "Not configured"}
                        </small>
                    </div>

                    <div className="lw-field">
                        <label>Game directory</label>
                        <small className="lw-path">
                            {preferences?.gameDirectory || "Not configured"}
                        </small>
                    </div>
                </>
            )}

            {busy && (
                <small role="status">Processing...</small>
            )}

            {message && (
                <div className="lw-message" role="status">
                    {message}
                </div>
            )}
        </section>
    );
}
