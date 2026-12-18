import semver from "semver";
import { useEffect, useRef, useState } from "react";
import { Package, Download, RefreshCw, CheckCircle, XCircle } from "lucide-react";

import {
    getLatestEngineRelease,
    getWithdrawnVersions,
    getEngineRegistry,
    scanAndRegisterEngines,
    cancelEngineScan,
    selectRegisteredEngine,
    getInstalledEngine,
    installLatestEngine,
    cancelEngineDownload,
    onDownloadProgress,
    onInstallationProgress,
} from "../services/engineInstaller";

import type {
    ReleasePackage,
    RegisteredEngine,
    InstalledEngine,
    DownloadProgress,
    InstallationResult,
} from "../services/engineInstaller";

import "./EngineInstallation.css";

interface Props {
    disabled: boolean;
    onBusy: (busy: boolean) => void;
    onInstalled: (result: InstallationResult) => void;
}

const mib = (bytes: number) => (bytes / 1048576).toFixed(2);

export default function EngineInstallation({
    disabled,
    onBusy,
    onInstalled,
}: Props) {
    const [release, setRelease] = useState<ReleasePackage | null>(null);
    const [installed, setInstalled] =
        useState<InstalledEngine | null>(null);

    const [checking, setChecking] = useState(true);
    const [installing, setInstalling] = useState(false);
    const [download, setDownload] = useState<DownloadProgress | null>(null);
    const [stage, setStage] = useState("");
    const [message, setMessage] = useState("");
    const [error, setError] = useState("");
    const [result, setResult] = useState<InstallationResult | null>(null);
    const lock = useRef(false);

    const [withdrawnVersions, setWithdrawnVersions] =
        useState<string[]>([]);

    const [policyLoaded, setPolicyLoaded] =
        useState(false);

    const [scanning, setScanning] = useState(false);
    const [cancellingScan, setCancellingScan] = useState(false);

    const [scanFeedback, setScanFeedback] = useState("");

    const [registered, setRegistered] =
        useState<RegisteredEngine[]>([]);

    const [selectedDirectory, setSelectedDirectory] =
        useState("");

    const [switching, setSwitching] =
        useState(false);

    async function refresh() {
        setChecking(true);
        setError("");

        try {
            const [local, remote, registry, policy] = await Promise.allSettled([
                getInstalledEngine(),
                getLatestEngineRelease(),
                getEngineRegistry(),
                getWithdrawnVersions(),
            ]);

            setInstalled(
                local.status === "fulfilled" ? local.value : null
            );

            setRelease(
                remote.status === "fulfilled" ? remote.value : null
            );

            const errors: string[] = [];

            setPolicyLoaded(policy.status === "fulfilled");

            if (policy.status === "fulfilled") {
                setWithdrawnVersions(policy.value);
            } else {
                errors.push("Release policy unavailable.");
            }

            if (registry.status === "fulfilled") {
                setRegistered(registry.value.installations);
            } else {
                errors.push(String(registry.reason));
            }

            if (local.status === "rejected") {
                errors.push(String(local.reason));
            }

            if (remote.status === "rejected") {
                errors.push(String(remote.reason));
            }

            setError(errors.join(" "));
        } catch (e) {
            setRelease(null);
            setError(String(e));
        } finally {
            setChecking(false);
        }
    }

    useEffect(() => {
        void refresh();
    }, []);

    const localVersion = installed?.version;
    const remoteVersion = release?.version;

    const comparable = Boolean(
        localVersion && remoteVersion &&
        semver.valid(localVersion) &&
        semver.valid(remoteVersion)
    );

    const upToDate = Boolean(
        installed?.state === "installed" &&
        comparable &&
        semver.eq(localVersion!, remoteVersion!)
    );

    const newerLocal = Boolean(
        installed?.state === "installed" &&
        comparable &&
        semver.gt(localVersion!, remoteVersion!)
    );

    const updateAvailable = Boolean(
        installed?.state === "installed" &&
        comparable &&
        semver.lt(localVersion!, remoteVersion!)
    );

    const withdrawn = Boolean(
        installed?.version &&
        withdrawnVersions.includes(installed.version)
    );

    const replacementAvailable = Boolean(
        withdrawn && release
    );

    const canInstall = Boolean(
        policyLoaded &&
        release && installed &&
        (
            installed.state === "missing" ||
            updateAvailable || replacementAvailable
        )
    );

    const actionLabel = checking
        ? "Checking engine..."
        : withdrawn
            ? replacementAvailable
                ? "Install recommended stable"
                : "Version withdrawn"
        : upToDate
            ? "Up to date"
            : newerLocal
                ? "Newer version installed"
                : updateAvailable
                    ? "Update engine"
                    : installed?.state === "missing"
                        ? "Install engine"
                        : installed?.state === "damaged"
                            ? "Verification required"
                            : installed?.state === "incompatible"
                                ? "Incompatible build"
                                : "Engine status unavailable";

    async function discoverEngines(deep = false) {
        if (lock.current || disabled || checking) return;

        lock.current = true;
        setScanning(true);
        setError("");
        setScanFeedback(
            deep
                ? "Searching all accessible drives..."
                : "Searching for existing engines..."
        );
        onBusy(true);

        try {
            const report = await scanAndRegisterEngines(deep);

            const registry = await getEngineRegistry();

            setRegistered(registry.installations);

            setScanFeedback(
                `${report.discovered} discovered · ` +
                `${report.verified} verified · ` +
                `${report.added} newly registered · ` +
                `${report.rejected} rejected · ` +
                `${report.verificationErrors} verification errors · ` +
                `${(report.elapsedMs / 1000).toFixed(1)}s` +
                (report.scanIncomplete
                    ? " · Scan incomplete"
                    : "")
            );

        } catch (e) {
            if (String(e).toLowerCase().includes("cancelled")) {
                setScanFeedback("Scan cancelled.");
            } else {
                setScanFeedback("Engine discovery failed.");
                setError(String(e));
            }
        } finally {
            lock.current = false;
            setScanning(false);
            setCancellingScan(false);
            onBusy(false);
        }
    }

    async function cancelDiscovery() {
        if (!scanning || cancellingScan) return;

        setCancellingScan(true);

        try {
            const accepted = await cancelEngineScan();

            if (!accepted) setCancellingScan(false);
        } catch (error) {
            setCancellingScan(false);
            setError(String(error));
        }
    }

    async function activateSelectedEngine() {
        if (lock.current || disabled || !selectedDirectory) return;

        lock.current = true;
        setSwitching(true);
        onBusy(true);
        setError("");
        setResult(null);

        try {
            const engine = await selectRegisteredEngine(
                selectedDirectory
            );

            setInstalled(engine);

            onInstalled({
                version: engine.version ?? "Unknown",
                edition: engine.edition ?? "Unknown",
                engineDirectory: engine.directory,
                verifiedFiles: engine.verifiedFiles,
            });

            setSelectedDirectory("");
            setMessage("Engine selection updated.");

        } catch (e) {
            setError(String(e));
        } finally {
            lock.current = false;
            setSwitching(false);
            onBusy(false);
        }
    }

    async function install() {
        if (lock.current || !canInstall) return;

        lock.current = true;
        setInstalling(true);
        onBusy(true);
        setError("");
        setResult(null);
        setDownload(null);
        setStage("downloading");
        setMessage("Preparing engine installation...");

        const cleanup: (() => void)[] = [];

        try {
            cleanup.push(await onDownloadProgress(setDownload));

            cleanup.push(await onInstallationProgress(event => {
                setStage(event.stage);
                setMessage(event.message);
            }));

            const installed = await installLatestEngine(release?.version);

            setResult(installed);
            onInstalled(installed);
            await refresh();
            setStage("completed");
            setMessage("Engine installed successfully.");
        } catch (e) {
            setStage("failed");
            setError(String(e));
        } finally {
            cleanup.forEach(unlisten => unlisten());
            lock.current = false;
            setInstalling(false);
            onBusy(false);
        }
    }

    async function cancel() {
        try {
            await cancelEngineDownload();
            setMessage("Cancellation requested...");
        } catch (e) {
            setError(String(e));
        }
    }

    const percent = result
        ? 100
        : Math.max(0, Math.min(100, download?.percent ?? 0));

    return (
        <section className="gf-panel engine-installation">
            <div className="integrity-heading">
                <Package size={23} />
                <div>
                    <h2>Engine library</h2>
                    <small>Official release management</small>
                </div>
            </div>

            {checking && <p>Checking GTAHub for available releases...</p>}

            {release && (
                <div className="ei-details">
                    <div>
                        <small>RECOMMENDED STABLE RELEASE</small>
                        <strong>{release.version}</strong>
                    </div>
                    <div>
                        <small>RECOMMENDED BUILD</small>
                        <strong className="ei-accent">
                            {release.edition === "Zen5"
                                ? "Zen5 Optimized"
                                : "Universal"}
                        </strong>
                    </div>
                    <div>
                        <small>DOWNLOAD SIZE</small>
                        <strong>{mib(release.size)} MiB</strong>
                    </div>
                    <div>
                        <small>COMPILER TARGET</small>
                        <strong>{release.cpuTarget}</strong>
                    </div>
                </div>
            )}

            {(installing || result) && (
                <div className="ei-progress" aria-live="polite">
                    <div className="ei-progress-heading">
                        <span>{message}</span>
                        <strong>{percent.toFixed(1)}%</strong>
                    </div>

                    <progress
                        max={100}
                        value={percent}
                        aria-label="Package download progress"
                    />

                    {download && (
                        <div className="ei-transfer">
                            <span>
                                {mib(download.downloaded)} /
                                {" "}{mib(download.total)} MiB
                            </span>
                            <span>
                                {mib(download.bytesPerSecond)} MiB/s
                            </span>
                        </div>
                    )}
                </div>
            )}

            {result && (
                <div className="ei-success">
                    <CheckCircle size={18} />
                    <div>
                        <strong>Engine installed and registered</strong>
                        <small>
                            {result.verifiedFiles} manifest files verified
                        </small>
                        <small>{result.engineDirectory}</small>
                    </div>
                </div>
            )}

            {error && (
                <div className="ei-error" role="alert">
                    <XCircle size={17} />
                    <span>{error}</span>
                </div>
            )}

            <div className="gf-actions">
                <button
                    disabled={disabled || checking || installing || switching || scanning}
                    onClick={() => void refresh()}
                >
                    <RefreshCw size={15} />
                    Check for updates
                </button>

                {installing && stage === "downloading" ? (
                    <button onClick={() => void cancel()}>
                        Cancel download
                    </button>
                ) : (
                    <button
                        className="gf-primary"
                        disabled={
                            disabled || checking ||
                            installing || switching || scanning || !canInstall
                        }
                        onClick={() => void install()}
                    >
                        <Download size={16} />
                        {installing
                            ? "Installing..."
                            : actionLabel}
                    </button>
                )}
            </div>

            {installed && installed.state !== "missing" && (
                <div className="ei-local-status">
                    <div className="ei-local-heading">
                        <CheckCircle
                            size={19}
                            className={
                                installed.state === "installed"
                                    ? "gf-ok"
                                    : "gf-fail"
                            }
                        />
                        <strong>
                            {installed.state === "installed"
                                ? "Existing engine detected"
                                : installed.message}
                        </strong>
                    </div>

                    <div className="ei-details">
                        <div>
                            <small>INSTALLED VERSION</small>
                            <strong>
                                {installed.version ?? "Unknown"}
                            </strong>
                        </div>
                        <div>
                            <small>INSTALLED BUILD</small>
                            <strong className="ei-accent">
                                {installed.edition ?? "Unknown"}
                            </strong>
                        </div>
                        <div>
                            <small>VERIFIED FILES</small>
                            <strong>{installed.verifiedFiles}</strong>
                        </div>
                        <div>
                            <small>BUILD COMMIT</small>
                            <strong>
                                {installed.commit ?? "Unknown"}
                            </strong>
                        </div>
                    </div>

                    <p className="ei-local-path">
                        {installed.directory}
                    </p>

                    {withdrawn && (
                        <div className="ei-error" role="alert">
                            <XCircle size={17} />
                            <span>
                                Withdrawn release. Rendering and VRAM issues
                                have been reported. A supported stable version
                                is recommended when available.
                            </span>
                        </div>
                    )}

                    {upToDate && !withdrawn && (
                        <div className="ei-current">
                            <CheckCircle size={16} />
                            You are running the latest version.
                        </div>
                    )}

                    {newerLocal && !withdrawn && (
                        <div className="ei-current">
                            <CheckCircle size={16} />
                            No downgrade required.
                        </div>
                    )}
                </div>
            )}

            <details className="ei-local-status ei-advanced">
                <summary className="ei-local-heading">
                    <RefreshCw size={17} />
                    <strong>Advanced discovery</strong>
                </summary>

                <p className="ei-local-path">
                    Optional tools for finding installations when their
                    directory is unknown.
                </p>


                <div className="gf-actions">
                    <button
                        disabled={
                            disabled || checking ||
                            installing || switching || scanning
                        }
                        onClick={() => void discoverEngines()}
                    >
                        <RefreshCw size={16} />
                        {scanning ? "Scanning..." : "Quick Scan"}
                    </button>

                    <button
                        disabled={
                            disabled || checking ||
                            installing || switching || scanning
                        }
                        onClick={() => void discoverEngines(true)}
                    >
                        <RefreshCw size={16} />
                        Deep Scan
                    </button>

                    {scanning && (
                        <button
                            disabled={cancellingScan}
                            onClick={() => void cancelDiscovery()}
                        >
                            <XCircle size={16} />
                            {cancellingScan ? "Cancelling..." : "Cancel Scan"}
                        </button>
                    )}
                </div>

                {scanFeedback && (
                    <p className="ei-local-path" role="status">
                        {scanFeedback}
                    </p>
                )}

            </details>

{registered.length > 0 && (
                <div className="ei-local-status">
                    <div className="ei-local-heading">
                        <Package size={19} />
                        <strong>Registered installations</strong>
                    </div>

                    <div className="ei-details">
                        <div>
                            <small>AVAILABLE ENGINES</small>
                            <strong>{registered.length}</strong>
                        </div>
                    </div>

                    <label>
                        Select installation

                        <select
                            value={selectedDirectory}
                            disabled={
                                disabled || checking ||
                                installing || switching
                            }
                            onChange={event =>
                                setSelectedDirectory(event.target.value)
                            }
                        >
                            <option value="">
                                Choose an existing engine
                            </option>

                            {registered.map(engine => (
                                <option
                                    key={engine.directory}
                                    value={engine.directory}
                                >
                                    {engine.version} — {engine.edition}
                                    {withdrawnVersions.includes(engine.version)
                                        ? " (Withdrawn)"
                                        : semver.valid(engine.version) &&
                                            semver.prerelease(engine.version)
                                            ? " (Experimental)"
                                            : ""}
                                    {engine.directory.toLowerCase() ===
                                        installed?.directory.toLowerCase()
                                        ? " (Active)"
                                        : ""}
                                </option>
                            ))}
                        </select>
                    </label>

                    {selectedDirectory && (
                        <p className="ei-local-path">
                            {selectedDirectory}
                        </p>
                    )}

                    <div className="gf-actions">
                        <button
                            disabled={
                                disabled || checking ||
                                installing || switching ||
                                !selectedDirectory ||
                                selectedDirectory.toLowerCase() ===
                                    installed?.directory.toLowerCase()
                            }
                            onClick={() =>
                                void activateSelectedEngine()
                            }
                        >
                            <CheckCircle size={16} />
                            {switching
                                ? "Verifying installation..."
                                : "Use selected engine"}
                        </button>
                    </div>
                </div>
            )}

        </section>
    );
}
