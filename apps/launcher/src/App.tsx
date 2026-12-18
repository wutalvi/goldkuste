import { useEngineUpdates } from "./hooks/useEngineUpdates";
import "./LauncherPolish.css";
import LauncherWorkspace from "./components/LauncherWorkspace";
import { useEngine } from "./hooks/useEngine";
import GameFiles from "./components/GameFiles";
import { useCpuProfile } from "./hooks/useCpuProfile";
import { useHardware, formatGiB } from "./hooks/useHardware";

import goldkusteVI from "./assets/branding/goldkuste-vi.png";
import goldkusteWordmark from "./assets/branding/goldkuste-wordmark.png";
import { Fragment, useState } from "react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { motion, AnimatePresence } from "motion/react";
import {
  LayoutDashboard, Monitor, Gauge, FolderOpen,
  Activity, Download, Settings, Minus, Square,
  X, Play, Cpu, CircuitBoard, Layers, ArrowUpRight, MemoryStick
} from "lucide-react";
import "./App.css";
import "./Branding.css";
import "./neon.css";
import "./NeonLayout.css";
import "./HeroArtwork.css";
import "./Hardware.css";
import "./CinematicNUI.css";

const navigation = [
  { name: "Overview", icon: LayoutDashboard, group: "PLAY" },
  { name: "Game files", icon: FolderOpen, group: "" },
  { name: "Graphics", icon: Monitor, group: "OPTIMIZE" },
  { name: "Performance", icon: Gauge, group: "" },
  { name: "Hardware", icon: Cpu, group: "" },
  { name: "Diagnostics", icon: Activity, group: "MANAGE" },
  { name: "Updates", icon: Download, group: "" },
  { name: "Settings", icon: Settings, group: "" },
];

const descriptions: Record<string, string> = {
  Graphics: "Resolution, upscaling and frame generation.",
  Hardware: "Detected system components and graphics adapters.",
  Performance: "Hardware profiles and runtime optimization.",
  "Game files": "Installation directories and file verification.",
  Diagnostics: "Performance measurements and runtime logs.",
  Updates: "Engine versions and package integrity.",
  Settings: "Launcher preferences and save data management.",
};

function App() {
  const engine = useEngine();

  const engineUpdates = useEngineUpdates(
      engine.engineVersion,
      engine.engineState
  );
  const cpuProfile = useCpuProfile();
  const { hardware, hardwareError, loading } = useHardware();
  const gpu = hardware?.gpus[0];
  const pending = loading ? "Detecting..." : "Unavailable";

  const hardwareCards = [
    {
      label: "PROCESSOR",
      icon: Cpu,
      value: hardware?.cpuName || pending,
      detail: hardware
        ? `${hardware.physicalCores ?? "Unknown"} cores / ${hardware.logicalCores} threads`
        : "Native CPU detection",
    },
    {
      label: "GRAPHICS",
      icon: CircuitBoard,
      value: gpu?.name || pending,
      detail: gpu
        ? `${formatGiB(gpu.dedicatedMemory)} dedicated VRAM`
        : hardware?.gpuError || "DXGI hardware detection",
    },
    {
      label: "SYSTEM MEMORY",
      icon: MemoryStick,
      value: hardware ? formatGiB(hardware.totalMemory) : pending,
      detail: hardware
        ? `${formatGiB(hardware.availableMemory)} available at startup`
        : "Physical memory detection",
    },
    {
      label: "BUILD TARGET",
      icon: Layers,
      value: cpuProfile.target,
      detail: cpuProfile.detail,
    },
  ];
  const [page, setPage] = useState("Overview");
  const [fileBusy, setFileBusy] = useState(false);
  const [error, setError] = useState("");

  async function windowAction(action: "minimize" | "maximize" | "close") {
    try {
      const window = getCurrentWindow();
      if (action === "minimize") await window.minimize();
      if (action === "maximize") await window.toggleMaximize();
      if (action === "close") await window.close();
    } catch (e) {
      setError(String(e));
    }
  }

  return (
    <div className="launcher">
      <header className="titlebar">
        <div className="title-drag" data-tauri-drag-region>
          <img className="brand-logo" src={goldkusteVI} alt="Goldküste VI" draggable={false} />
          <span className="wordmark">GOLDKÜSTE</span>
          <span className="title-divider" />
          <span className="title-label">Launcher</span>
        </div>

        <div className="window-actions">
          <button aria-label="Minimize" onClick={() => windowAction("minimize")}>
            <Minus size={16} />
          </button>
          <button aria-label="Maximize or restore" onClick={() => windowAction("maximize")}>
            <Square size={13} />
          </button>
          <button className="close" aria-label="Close" onClick={() => windowAction("close")}>
            <X size={17} />
          </button>
        </div>
      </header>

      <div className="workspace">
        <aside className="sidebar">

          <nav aria-label="Launcher navigation">
            {navigation.map(({ name, icon: Icon, group }) => (
              <Fragment key={name}>
                {group && (
                  <div className="gkx-nav-section">{group}</div>
                )}
              <button
                key={name}
                className={`nav-item ${page === name ? "active" : ""}`}
                aria-current={page === name ? "page" : undefined}
                disabled={(fileBusy || engineUpdates.installing) && page !== name}
                onClick={() => setPage(name)}
              >
                <Icon size={18} strokeWidth={1.7} />
                <span>{name}</span>
              </button>
              </Fragment>
            ))}
          </nav>

          <div className="sidebar-footer">
            <div className="channel">
              <span className="channel-dot" />
              RELEASE CHANNEL
            </div>
            <strong>Launcher 1.0.0</strong>
            <small>Developed by WUTAL</small>
          </div>
        </aside>

        <main className="content">
          <div className="page-heading">
            <div>

              <h1>{page}</h1>
            </div>

          </div>

          {error && <div role="alert" className="error">{error}</div>}

          <AnimatePresence mode="wait">
            <motion.div
              key={page}
              initial={{ opacity: 0, y: 7 }}
              animate={{ opacity: 1, y: 0 }}
              exit={{ opacity: 0, y: -4 }}
              transition={{ duration: 0.18 }}
            >
              {page === "Overview" ? (
                <>
                  <section className="hero">
                    <div className="hero-sun" />
                    <div className="skyline">
                      {Array.from({ length: 19 }, (_, i) => (
                        <span key={i} style={{ height: 35 + (i * 43) % 115 }} />
                      ))}
                    </div>
                    <div className="hero-content">

                      <img className="hero-wordmark" src={goldkusteWordmark} alt="Goldküste" draggable={false} />

                      <div className="hero-actions">
                        <button
                          className="play-button"
                          disabled={engine.busy || engineUpdates.installing}
                          onClick={() => {
                            if (!engine.configured) {
                                setPage(
                                    engine.engineState === "withdrawn"
                                        ? "Updates"
                                        : "Game files"
                                );
                                return;
                            }

                            void engine.launch(() => setPage("Game files"));
                          }}
                        >
                          <Play size={17} fill="currentColor" />
                          {engine.label}
                        </button>
                        <span className="engine-version">
                          {engine.engineVersion && `${engine.engineVersion} · `}
                          {engine.title}
                        </span>
                      </div>
                    </div>
                  </section>

                  {(engineUpdates.updateAvailable ||
                    engineUpdates.replacementAvailable ||
                    engineUpdates.installationAvailable) && (
                    <section className="gk-update-banner">
                      <div className="gk-update-icon">
                        <Download size={21} />
                      </div>

                      <div className="gk-update-description">
                        <strong>
                          {engineUpdates.replacementAvailable
                            ? "Supported engine available"
                            : engineUpdates.installationAvailable
                              ? "Goldküste Engine available"
                              : "Engine update available"}
                        </strong>

                        <small>
                          Goldküste {engineUpdates.remoteVersion}
                          {" · "}
                          {engineUpdates.release?.edition === "Zen5"
                            ? "Zen5 Optimized"
                            : "Universal"}
                          {" · GTAHub"}
                        </small>
                      </div>

                      <button
                        className="gk-update-action"
                        disabled={
                            fileBusy ||
                            engine.busy ||
                            engineUpdates.installing ||
                            engineUpdates.checking
                        }
                        onClick={() => void engineUpdates.startInstall()}
                      >
                        {engineUpdates.installationAvailable
                          ? "Install engine"
                          : "Update now"}
                      </button>
                    </section>
                  )}

                  {(engineUpdates.installing ||
                    engineUpdates.installResult ||
                    engineUpdates.installError) && (
                    <section
                        className="gk-update-progress"
                        aria-live="polite"
                    >
                        <div className="gk-update-progress-heading">
                            <strong>{engineUpdates.installMessage}</strong>

                            <span>
                                {engineUpdates.percent.toFixed(1)}%
                            </span>
                        </div>

                        <progress
                            value={engineUpdates.percent}
                            max={100}
                            aria-label="Engine installation progress"
                        />

                        {engineUpdates.download && (
                            <small>
                                {(engineUpdates.download.downloaded /
                                    1048576).toFixed(1)}
                                {" / "}
                                {(engineUpdates.download.total /
                                    1048576).toFixed(1)}
                                {" MiB"}
                                {" · "}
                                {(engineUpdates.download.bytesPerSecond /
                                    1048576).toFixed(2)}
                                {" MiB/s"}
                            </small>
                        )}

                        {engineUpdates.installError && (
                            <p role="alert" className="gk-update-error">
                                {engineUpdates.installError}
                            </p>
                        )}

                        {engineUpdates.installing &&
                         engineUpdates.download?.stage === "downloading" && (
                            <button
                                className="gk-update-action"
                                onClick={() => void engineUpdates.cancelInstall()}
                            >
                                Cancel download
                            </button>
                        )}

                        {engineUpdates.installResult && (
                            <small>
                                {engineUpdates.installResult.verifiedFiles}
                                {" files verified"}
                            </small>
                        )}
                    </section>
                  )}

                  <section className="status-panel">
                    <div className="status-icon"><Activity size={21} /></div>
                    <div>
                      <strong>{engine.title}</strong>
                      <p>
                        {engine.error || engine.setupMessage}
                      </p>
                      {engine.status.pid !== null && (
                        <small>
                          Engine PID: {engine.status.pid}
                        </small>
                      )}
                      {engine.status.exitCode !== null && (
                        <small>
                          Exit code: {engine.status.exitCode}
                        </small>
                      )}
                    </div>
                    <button
                      className="icon-button"
                      aria-label="Open game files"
                      onClick={() => setPage("Game files")}
                    >
                      <ArrowUpRight size={20} />
                    </button>
                  </section>

                    <div className="gkx-quick-grid">
                      <button
                        disabled={fileBusy || engineUpdates.installing}
                        onClick={() => setPage("Graphics")}
                      >
                        <Monitor size={22} />
                        Graphics
                      </button>
                      <button
                        disabled={fileBusy || engineUpdates.installing}
                        onClick={() => setPage("Performance")}
                      >
                        <Gauge size={22} />
                        Performance
                      </button>
                      <button
                        disabled={fileBusy || engineUpdates.installing}
                        onClick={() => setPage("Diagnostics")}
                      >
                        <Activity size={22} />
                        Diagnostics
                      </button>
                    </div>
                </>
              ) : page === "Hardware" ? (
                <div className="gkx-stack">
                  <div className="section-heading">
                    <h3>System overview</h3>
                    <span>{loading ? "Detecting hardware..." : hardwareError || hardware?.gpuError ? "Detection incomplete" : "Native hardware information"}</span>
                  </div>

                  <div className="hardware-grid">
                    {hardwareCards.map(({ label, icon: Icon, value, detail }) => (
                      <article className="hardware-card" key={label}>
                        <div className="hardware-label">
                          <Icon size={18} />
                          {label}
                        </div>
                        <strong title={value}>{value}</strong>
                        <small title={detail}>{detail}</small>
                      </article>
                    ))}
                  </div>

                  <LauncherWorkspace
                    key={page}
                    page={page}
                    description={descriptions[page]}
                    runtimeBusy={engine.busy}
                    onBusyChange={setFileBusy}
                  />
                </div>
              ) : page === "Game files" ? (
                <GameFiles
                    runtimeBusy={engine.busy}
                    onBusyChange={setFileBusy}
                />
              ) : (
                <LauncherWorkspace
                    key={page}
                    page={page}
                    description={descriptions[page]}
                    runtimeBusy={engine.busy}
                    onBusyChange={setFileBusy}
                />
              )}
            </motion.div>
          </AnimatePresence>
        </main>
      </div>
    </div>
  );
}

export default App;
