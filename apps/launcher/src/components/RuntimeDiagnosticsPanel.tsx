import {
    VRAMDiagnostics,
    DirectStorageDiagnostics,
} from "./MemoryStorageDiagnostics";

// GOLDKUSTE_DIAGNOSTICS_PANEL_V1

import { useState } from "react";
import FrameTimeDiagnostics from "./FrameTimeDiagnostics";

import {
    analyzeRuntimeTelemetry,
    telemetryModes,
} from "../services/runtimeTelemetry";

import type {
    TelemetryMode,
    TelemetryReport,
} from "../services/runtimeTelemetry";

interface Props {
    profileId: string;
    disabled: boolean;
    onBusyChange: (busy: boolean) => void;
}

const modeLabels: Record<TelemetryMode, string> = {
    RuntimeEvidence: "Runtime Evidence",
    FrameTime: "Frame-Time",
    VRAM: "VRAM Pressure",
    DirectStorage: "DirectStorage",
};

const componentLabels: Record<string, string> = {
    OPT002: "Card Constant Pool",
    OPT003: "Independent Heap Locks",
    ScopedCardCopy: "Scoped Card Copy Barriers",
    FeedQueues: "Graphics Heap Feed Queues",
    NvidiaUploadPrefill: "NVIDIA Upload Prefill",
    DirectStoragePriority: "DirectStorage Priority",
    DirectStorageYield: "DirectStorage Yield",
    VRAMGuard: "VRAM Guard Events",
    FrameHitches: "Frame Hitches",
    FrameGeneration: "Frame Generation",
};


export default function RuntimeDiagnosticsPanel({
    profileId,
    disabled,
    onBusyChange,
}: Props) {
    const [mode, setMode] =
        useState<TelemetryMode>("RuntimeEvidence");

    const [report, setReport] =
        useState<TelemetryReport | null>(null);

    const [loading, setLoading] = useState(false);
    const [error, setError] = useState("");

    async function analyze() {
        if (!profileId || disabled || loading) {
            return;
        }

        setLoading(true);
        onBusyChange(true);
        setError("");
        setReport(null);

        try {
            const result = await analyzeRuntimeTelemetry(
                profileId,
                mode
            );

            setReport(result);
        } catch (reason) {
            setError(String(reason));
        } finally {
            setLoading(false);
            onBusyChange(false);
        }
    }

    return (
        <div className="lw-field">
            <strong>Structured Runtime Diagnostics</strong>

            <small className="lw-note">
                Analyze the latest completed runtime log.
                Results describe recorded evidence, not
                requested settings or live performance.
            </small>

            <label htmlFor="lw-telemetry-mode">
                Diagnostic mode
            </label>

            <select
                id="lw-telemetry-mode"
                value={mode}
                disabled={disabled || loading}
                onChange={event => {
                    setMode(
                        event.target.value as TelemetryMode
                    );
                    setReport(null);
                    setError("");
                }}
            >
                {telemetryModes.map(item => (
                    <option key={item} value={item}>
                        {modeLabels[item]}
                    </option>
                ))}
            </select>

            <button
                type="button"
                className="lw-button"
                disabled={
                    disabled || loading || !profileId
                }
                onClick={() => void analyze()}
            >
                {loading
                    ? "Analyzing runtime log..."
                    : "Analyze latest session"}
            </button>

            {!profileId && (
                <small className="lw-note">
                    Select an engine user profile first.
                </small>
            )}

            {error && (
                <div className="lw-message" role="alert">
                    {error}
                </div>
            )}

            {report && (
                <>
                    <small className="lw-path">
                        {report.Filename}
                    </small>

                    <small className="lw-note">
                        Source modified: {
                            report.SourceModifiedUtc
                        }
                    </small>

                    <small className="lw-note">
                        Analyzed: {report.AnalyzedAtUtc}
                    </small>

                    {report.Mode === "RuntimeEvidence" ? (
                        <>
                            {report.Data.Components.map(
                                (component, index) => (
                                    <div
                                        className="lw-field"
                                        key={`${component.Component}-${index}`}
                                    >
                                        <strong>
                                            {componentLabels[
                                                component.Component
                                            ] ?? component.Component}
                                        </strong>

                                        <span>
                                            {component.State}
                                        </span>

                                        <small className="lw-note">
                                            Matching log records: {
                                                component.LogRecords
                                            }
                                        </small>

                                        {typeof component.Evidence
                                            === "string" && (
                                            <details>
                                                <summary>
                                                    Runtime evidence
                                                </summary>

                                                <pre>
                                                    {component.Evidence}
                                                </pre>
                                            </details>
                                        )}
                                    </div>
                                )
                            )}

                            <small className="lw-note">
                                UNKNOWN means no conclusive
                                runtime evidence was found.
                                It does not mean disabled.
                            </small>
                        </>
                    ) : report.Mode === "FrameTime" ? (
                        /* GOLDKUSTE_FRAME_TIME_PANEL_INTEGRATION_V1 */
                        <FrameTimeDiagnostics report={report} />
                    ) : report.Mode === "VRAM" ? (
                        <VRAMDiagnostics report={report} />
                    ) : report.Mode === "DirectStorage" ? (
                        <DirectStorageDiagnostics report={report} />
                    ) : null}
                </>
            )}
        </div>
    );
}