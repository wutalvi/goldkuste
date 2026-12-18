import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { RefreshCw, Save } from "lucide-react";
import EngineInstallation from "./EngineInstallation";
import "./LauncherWorkspace.css";
import RuntimeDiagnosticsPanel from "./RuntimeDiagnosticsPanel";
import { useHardware, formatGiB } from "../hooks/useHardware";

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

// GOLDKUSTE_VENDOR_CONTROLS_V1

interface VendorExperiments {
    amdWriterQueues: boolean | null;
    nvWriterQueues: boolean;
    nvUploadPrefill: boolean;
    nvWindowWait: boolean;
}

const defaultVendorExperiments: VendorExperiments = {
    amdWriterQueues: null,
    nvWriterQueues: false,
    nvUploadPrefill: false,
    nvWindowWait: false,
};

interface Preferences {
    vendorExperiments?: VendorExperiments;
    gameDirectory: string;
    engineDirectory: string;
    adaptiveWorkers: boolean;
    diagnostics: boolean;
    asyncCompute?: boolean | null;
    submitAhead?: boolean | null;
    optimizationProfile: "A" | "B";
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

// GOLDKUSTE_USER_EXPERIENCE_V1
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

    const [performanceTab, setPerformanceTab] =
        useState<"engine" | "frame" | "vendor">("engine");

    const [diagnosticsTab, setDiagnosticsTab] =
        useState<"analysis" | "logs">("analysis");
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

    // GOLDKUSTE_HARDWARE_AWARENESS_V1
    const {
        hardware,
        hardwareError,
        loading: hardwareLoading,
    } = useHardware();

    // GOLDKUSTE_PROFILE_SELECTOR_V1
    const [vendorSupported, setVendorSupported] = useState(false);

    const [optimizationSupported, setOptimizationSupported] =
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
        setOptimizationSupported(false);
        setVendorSupported(false);

        try {
            const config = await invoke<Preferences>(
                "load_launcher_config"
            );

            setPreferences(config);

            setRuntimeControls(
                await invoke<boolean>("supports_runtime_controls")
            );

            setOptimizationSupported(
                await invoke<boolean>(
                    "supports_optimization_profiles"
                )
            );

            setVendorSupported(
                await invoke<boolean>("supports_vendor_experiments")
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
                    optimizationProfile: null,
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

    async function saveOptimizationProfile(value: "A" | "B") {
        if (locked || !preferences) return;
        if (value === "A" && !optimizationSupported) return;

        setBusy(true);
        setMessage("");

        try {
            const updated = await invoke<Preferences>(
                "set_launch_preferences",
                {
                    adaptiveWorkers: null,
                    diagnostics: null,
                    asyncCompute: null,
                    submitAhead: null,
                    optimizationProfile: value,
                }
            );

            setPreferences(updated);
            setMessage(
                `Profile ${value} saved. Applies on the next launch.`
            );
        } catch (error) {
            setMessage(String(error));
        } finally {
            setBusy(false);
        }
    }

    const experiments =
        preferences?.vendorExperiments ?? defaultVendorExperiments;

    async function saveVendorExperiments(
        patch: Partial<VendorExperiments>
    ) {
        if (locked || !preferences) return;

        setBusy(true);
        setMessage("");

        try {
            const updated = await invoke<Preferences>(
                "set_vendor_experiments",
                {
                    experiments: {
                        ...experiments,
                        ...patch,
                    },
                }
            );

            setPreferences(updated);
            setMessage(
                "Vendor preferences saved. Applied on the next launch."
            );
        } catch (error) {
            setMessage(String(error));
        } finally {
            setBusy(false);
        }
    }

    const profileSelector = (
        <div className="lw-field lw-profile">
            <label htmlFor="lw-profile">Game profile</label>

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
                                            const chosen = available[
                                                event.currentTarget.selectedIndex
                                            ];

                                            if (
                                                typeof chosen !== "string" ||
                                                (chosen !== current && !values.includes(chosen))
                                            ) {
                                                setMessage(
                                                    `Invalid ${label}: ${JSON.stringify(chosen)}`
                                                );
                                                return;
                                            }

                                            setMessage("");

                                            setChanges(previous => {
                                                const next = { ...previous };

                                                if (chosen === current) {
                                                    delete next[key];
                                                } else {
                                                    next[key] = chosen;
                                                }

                                                return next;
                                            });
                                        }}
                                    >
                                        {available.map(option => (
                                            <option key={option} value={option}>
                                                {option}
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

            {page === "Hardware" && (
                <div className="gkx-stack">
                    <div className="lw-field">
                <h3>Adapter details</h3>

                        {hardwareLoading && (
                            <small className="lw-note">
                                Detecting hardware...
                            </small>
                        )}

                        {hardwareError && (
                            <small className="lw-note">
                                Hardware detection unavailable:
                                {" "}{hardwareError}
                            </small>
                        )}

                        {hardware && (
                            <>
                                <strong>{hardware.cpuName}</strong>

                                <small className="lw-note">
                                    {hardware.physicalCores ?? "Unknown"}
                                    {" physical cores / "}
                                    {hardware.logicalCores}
                                    {" logical processors"}
                                </small>

                                <small className="lw-note">
                                    System memory: {
                                        formatGiB(hardware.totalMemory)
                                    }
                                </small>

                                {hardware.gpus.map((gpu, index) => {
                                    const vendor =
                                        gpu.vendorId === 0x1002 ? "AMD" :
                                        gpu.vendorId === 0x10de ? "NVIDIA" :
                                        gpu.vendorId === 0x8086 ? "Intel" :
                                        "Other";

                                    return (
                                        <div
                                            className="lw-field"
                                            key={`${gpu.vendorId}-${gpu.deviceId}-${index}`}
                                        >
                                            <strong>{gpu.name}</strong>

                                            <small className="lw-note">
                                                {vendor}
                                                {" / Dedicated VRAM: "}
                                                {formatGiB(gpu.dedicatedMemory)}
                                            </small>

                                            <small className="lw-note">
                                                PCI vendor: 0x{
                                                    gpu.vendorId.toString(16)
                                                        .padStart(4, "0")
                                                }
                                                {" / Device: 0x"}
                                                {gpu.deviceId.toString(16)
                                                    .padStart(4, "0")}
                                            </small>
                                        </div>
                                    );
                                })}

                                {hardware.gpus.length === 0 && (
                                    <small className="lw-note">
                                        No graphics adapters detected.
                                    </small>
                                )}

                                {hardware.gpuError && (
                                    <small className="lw-note">
                                        GPU detection: {hardware.gpuError}
                                    </small>
                                )}

                                <small className="lw-note">
                                    Detected adapters are not necessarily
                                    the adapter selected by the engine.
                                    Effective GPU selection and optimization
                                    state require runtime evidence.
                                </small>
                            </>
                        )}
                    </div>

                </div>
            )}

            {page === "Performance" && (
                <>
                    <div className="gkx-tabbar">
                        {([
                            ["engine", "Engine"],
                            ["frame", "Frame pacing"],
                            ["vendor", "Experimental"],
                        ] as const).map(([key, title]) => (
                            <button
                                key={key}
                                type="button"
                                disabled={busy}
                                aria-pressed={performanceTab === key}
                                onClick={() => setPerformanceTab(key)}
                            >
                                {title}
                            </button>
                        ))}
                    </div>

                    <div
                        className="gkx-stack"
                        hidden={performanceTab !== "engine"}
                    >
                    <div className="lw-field lw-profile">
                        <label htmlFor="lw-optimization-profile">
                            Optimization profile
                        </label>

                        <select
                            id="lw-optimization-profile"
                            value={preferences?.optimizationProfile ?? "B"}
                            disabled={
                                locked ||
                                !preferences ||
                                (!optimizationSupported &&
                                    preferences.optimizationProfile !== "A")
                            }
                            onChange={event => {
                                const value = event.target.value;

                                if (value === "A" || value === "B") {
                                    void saveOptimizationProfile(value);
                                }
                            }}
                        >
                            <option value="B">
                                Optimized (Recommended)
                            </option>

                            <option
                                value="A"
                                disabled={!optimizationSupported}
                            >
                                Compatibility
                            </option>
                        </select>

                        {optimizationSupported ? (
                            <>
                                <small className="lw-note">
                                    Requested policy for the next launch.
                                    Effective runtime state is not verified here.
                                </small>

                                <details className="lw-profile-location">
                <summary>Optimization details</summary>
                <small className="lw-note">
                                    OPT005 Heap Fast Filter: ON
                                </small>

                                <small className="lw-note">
                                    OPT002 Card Constant Pool: {
                                        preferences?.optimizationProfile === "A"
                                            ? "OFF" : "ON"
                                    }
                                </small>

                                <small className="lw-note">
                                    OPT003 Independent Heap Locks: {
                                        preferences?.optimizationProfile === "A"
                                            ? "OFF" : "ON"
                                    }
                                </small>

                                <small className="lw-note">
                                    OPT006 Aligned VRAM Accounting: {
                                        preferences?.optimizationProfile === "A"
                                            ? "OFF" : "ON"
                                    }
                                </small>
            </details>
                            </>
                        ) : (
                            <small className="lw-note">
                                Optimization profiles are unavailable
                                for the selected engine.
                                {preferences?.optimizationProfile === "A"
                                    ? " Select Profile B before launching."
                                    : " Original engine behavior is preserved."}
                            </small>
                        )}
                    </div>

                    <label className="lw-toggle">
                        <span>
                            <strong>Adaptive CPU scheduling</strong>
                            <small>
                                Request adaptive CPU worker scheduling
                                on the next launch.
                                When disabled, the engine uses its
                                default hardware policy.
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

                    </div>

                    <div
                        className="gkx-stack"
                        hidden={performanceTab !== "vendor"}
                    >
                    {/* GOLDKUSTE_VENDOR_PRESENTATION_V1 */}
                    <div className="lw-field">
                        <label>GPU compatibility &amp; experimental features</label>

                        {!vendorSupported && (
                            <small className="lw-note">
                                The selected engine does not support
                                these controls. Saved overrides will not
                                be passed to legacy engines.
                            </small>
                        )}

                        {hardware?.gpus.some(
                            gpu => gpu.vendorId === 0x1002
                        ) && (
                            <div className="lw-field">
                                <strong>AMD Radeon</strong>

                                <small className="lw-note">
                                    Primary optimization target.
                                </small>

                                <label htmlFor="amd-writer-queues">
                                    Dedicated writer queues
                                </label>

                                <select
                                    id="amd-writer-queues"
                                    value={
                                        experiments.amdWriterQueues === null
                                            ? "default"
                                            : experiments.amdWriterQueues
                                                ? "enabled"
                                                : "disabled"
                                    }
                                    disabled={
                                        locked || !preferences ||
                                        !vendorSupported
                                    }
                                    onChange={event => {
                                        const value = event.target.value;

                                        void saveVendorExperiments({
                                            amdWriterQueues:
                                                value === "default"
                                                    ? null
                                                    : value === "enabled",
                                        });
                                    }}
                                >
                                    <option value="default">
                                        Engine default (Recommended)
                                    </option>
                                    <option value="enabled">
                                        Force enabled
                                    </option>
                                    <option value="disabled">
                                        Force disabled
                                    </option>
                                </select>
                            </div>
                        )}

                        {hardware?.gpus.some(
                            gpu => gpu.vendorId === 0x10de
                        ) && (
                            <div className="lw-field">
                                <strong>NVIDIA GeForce</strong>

                                <small className="lw-note">
                                    Experimental. Enable individually.
                                </small>

                                {([
                                    [
                                        "nvWriterQueues",
                                        "Dedicated writer queues",
                                        "Separates active writer queues."
                                    ],
                                    [
                                        "nvUploadPrefill",
                                        "Upload prefill",
                                        "Experimental upload allocation behavior."
                                    ],
                                    [
                                        "nvWindowWait",
                                        "Window wait",
                                        "Experimental rendering synchronization."
                                    ],
                                ] as const).map(([key, title, description]) => (
                                    <label className="lw-toggle" key={key}>
                                        <span>
                                            <strong>{title}</strong>
                                            <small>{description}</small>
                                        </span>

                                        <input
                                            type="checkbox"
                                            checked={experiments[key]}
                                            disabled={
                                                locked || !preferences ||
                                                !vendorSupported
                                            }
                                            onChange={event =>
                                                void saveVendorExperiments({
                                                    [key]: event.target.checked
                                                })
                                            }
                                        />
                                    </label>
                                ))}
                            </div>
                        )}

                        {hardware?.gpus.some(
                            gpu => gpu.vendorId === 0x8086
                        ) && (
                            <div className="lw-field">
                                <strong>Intel Graphics</strong>
                                <small className="lw-note">
                                    Conservative compatibility.
                                    No vendor experiments available.
                                </small>
                            </div>
                        )}

                        {!hardware || hardware.gpus.length === 0 ? (
                            <small className="lw-note">
                                Graphics adapter information unavailable.
                            </small>
                        ) : null}

                        <small className="lw-note">
                            Requested settings apply on the next launch.
                            The engine checks its actual GPU before
                            applying vendor-specific optimizations.
                        </small>

                        <button
                            type="button"
                            disabled={locked || !preferences}
                            onClick={() =>
                                void saveVendorExperiments(
                                    defaultVendorExperiments
                                )
                            }
                        >
                            Restore vendor defaults
                        </button>
                    </div>

                    </div>

                    <div
                        className="gkx-stack"
                        hidden={performanceTab !== "engine"}
                    >
                    {/* GOLDKUSTE_WORKER_POLICY_UI_V1 */}
                    <div className="lw-field">
                        <label>Requested worker policy</label>

                        <strong>
                            {!preferences
                                ? "Unavailable"
                                : preferences.adaptiveWorkers
                                    ? "Force adaptive"
                                    : "Engine default"}
                        </strong>

                        <small className="lw-note">
                            Worker counts are resolved by the selected
                            engine at launch. Actual scheduling may
                            depend on CPU topology and engine version.
                        </small>

                        <small className="lw-note">
                            This preference does not enable experimental
                            GPU optimizations.
                        </small>
                    </div>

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

                    </div>

                    <div
                        className="gkx-stack"
                        hidden={performanceTab !== "frame"}
                    >
                        {profileSelector}
                        {graphicsFields(performanceOptions)}
                    </div>
                </>
            )}

            {page === "Diagnostics" && (
                <>
                    {profileSelector}

                    <div className="gkx-tabbar">
                        {([
                            ["analysis", "Performance analysis"],
                            ["logs", "Runtime logs"],
                        ] as const).map(([key, title]) => (
                            <button
                                key={key}
                                type="button"
                                disabled={busy}
                                aria-pressed={diagnosticsTab === key}
                                onClick={() => setDiagnosticsTab(key)}
                            >
                                {title}
                            </button>
                        ))}
                    </div>

                    <div
                        className="gkx-stack"
                        hidden={diagnosticsTab !== "logs"}
                    >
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

                    </div>

                    <div
                        className="gkx-stack"
                        hidden={diagnosticsTab !== "analysis"}
                    >
                    {/* GOLDKUSTE_DIAGNOSTICS_INTEGRATION_V1 */}
                    <RuntimeDiagnosticsPanel
                        key={selected}
                        profileId={selected}
                        disabled={locked}
                        onBusyChange={setBusy}
                    />

                    <div className="lw-note">
                        F9 opens the performance overlay.
                        F10 opens the engine settings menu.
                    </div>

                    </div>

                    <div
                        className="gkx-stack"
                        hidden={diagnosticsTab !== "logs"}
                    >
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
                    </div>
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
