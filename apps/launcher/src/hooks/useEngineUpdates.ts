import { useEffect, useRef, useState } from "react";
import semver from "semver";

import {
    getLatestEngineRelease,
    installLatestEngine,
    cancelEngineDownload,
    onDownloadProgress,
    onInstallationProgress,
} from "../services/engineInstaller";

import type {
    ReleasePackage,
    DownloadProgress,
    InstallationResult,
} from "../services/engineInstaller";

interface UpdateStatus {
    release: ReleasePackage | null;
    checking: boolean;
    error: string | null;
    lastChecked: number | null;
}

const CHECK_INTERVAL = 10 * 60 * 1000;

export function useEngineUpdates(
    installedVersion: string | null,
    engineState: string,
) {
    const [status, setStatus] = useState<UpdateStatus>({
        release: null,
        checking: true,
        error: null,
        lastChecked: null,
    });

    const [installing, setInstalling] = useState(false);
    const [installStage, setInstallStage] = useState("");
    const [installMessage, setInstallMessage] = useState("");
    const [installError, setInstallError] = useState("");
    const [installResult, setInstallResult] =
        useState<InstallationResult | null>(null);
    const [download, setDownload] =
        useState<DownloadProgress | null>(null);

    const installationLock = useRef(false);

    useEffect(() => {
        let active = true;
        let timer: ReturnType<typeof setTimeout>;

        async function check() {
            if (!active) return;

            if (installationLock.current) {
                timer = setTimeout(check, CHECK_INTERVAL);
                return;
            }

            setStatus(previous => ({
                ...previous,
                checking: true,
                error: null,
            }));

            try {
                const release = await getLatestEngineRelease();

                if (!active) return;

                if (!semver.valid(release.version)) {
                    throw new Error("Invalid release version");
                }

                setStatus({
                    release,
                    checking: false,
                    error: null,
                    lastChecked: Date.now(),
                });
            } catch (reason) {
                if (!active) return;

                setStatus(previous => ({
                    ...previous,
                    release: null,
                    checking: false,
                    error: String(reason),
                    lastChecked: Date.now(),
                }));
            } finally {
                if (active) {
                    timer = setTimeout(check, CHECK_INTERVAL);
                }
            }
        }

        void check();

        return () => {
            active = false;
            clearTimeout(timer);
        };
    }, []);

    const remoteVersion = status.release?.version ?? null;

    const comparable = Boolean(
        installedVersion &&
        remoteVersion &&
        semver.valid(installedVersion) &&
        semver.valid(remoteVersion)
    );

    const updateAvailable = Boolean(
        engineState === "present" &&
        comparable &&
        semver.gt(remoteVersion!, installedVersion!)
    );

    const replacementAvailable = Boolean(
        engineState === "withdrawn" &&
        status.release
    );

    const installationAvailable = Boolean(
        ["unconfigured", "missing"].includes(engineState) &&
        status.release
    );

    async function startInstall() {
        if (
            installationLock.current ||
            status.checking ||
            !status.release ||
            !(updateAvailable ||
              replacementAvailable ||
              installationAvailable)
        ) {
            return;
        }

        const confirmedVersion = status.release.version;

        installationLock.current = true;

        setInstalling(true);
        setInstallError("");
        setInstallResult(null);
        setDownload(null);
        setInstallStage("preparing");
        setInstallMessage(`Preparing Goldküste ${confirmedVersion}`);

        const cleanup: (() => void)[] = [];

        try {
            cleanup.push(await onDownloadProgress(progress => {
                setDownload(progress);
            }));

            cleanup.push(await onInstallationProgress(progress => {
                setInstallStage(progress.stage);
                setInstallMessage(progress.message);
            }));

            const result = await installLatestEngine(
                confirmedVersion
            );

            setInstallResult(result);
            setInstallStage("completed");
            setInstallMessage(
                `Goldküste ${result.version} installed and selected`
            );
        } catch (reason) {
            setInstallStage("failed");
            setInstallError(String(reason));
            setInstallMessage("Engine installation failed");
        } finally {
            cleanup.forEach(unlisten => unlisten());

            installationLock.current = false;
            setInstalling(false);
        }
    }

    async function cancelInstall() {
        if (!installing || download?.stage !== "downloading") {
            return;
        }

        try {
            await cancelEngineDownload();

            setInstallMessage("Cancellation requested...");
        } catch (reason) {
            setInstallError(String(reason));
        }
    }

    const percent = installResult
        ? 100
        : Math.max(0, Math.min(100, download?.percent ?? 0));

    return {
        ...status,
        remoteVersion,
        updateAvailable,
        replacementAvailable,
        installationAvailable,
        installing,
        installStage,
        installMessage,
        installError,
        installResult,
        download,
        percent,
        startInstall,
        cancelInstall,
    };
}
