// GOLDKUSTE_TELEMETRY_SERVICE_V1

import { invoke } from "@tauri-apps/api/core";

export const telemetryModes = [
    "RuntimeEvidence",
    "FrameTime",
    "VRAM",
    "DirectStorage",
] as const;

export type TelemetryMode =
    typeof telemetryModes[number];

export type TelemetryValue =
    string | number | boolean | null;

export interface RuntimeComponent {
    Component: string;
    State: string;
    LogRecords: number;
    Evidence?: string | null;
}

export interface TelemetryEnvelope {
    SchemaVersion: 1;
    Mode: TelemetryMode;
    Filename: string;
    SourceBytes: number;
    SourceModifiedUtc: string;
    AnalyzedAtUtc: string;
}

export interface RuntimeEvidenceReport
    extends TelemetryEnvelope {
    Mode: "RuntimeEvidence";
    Data: {
        Components: RuntimeComponent[];
    };
}

// GOLDKUSTE_FRAME_TIME_TYPES_V1

export interface FrameTimeWindow {
    Timestamp: string;
    ElapsedSeconds: number;
    Warm: boolean;
    PresentedFPS: number;
    EstimatedOriginalFPS: number;
    Generated: number;
    Original: number;
    Dropped: number;
    MedianMs: number;
    P95Ms: number;
    P99Ms: number;
    LongestMs: number;
}

export interface FrameTimeHitch {
    Timestamp: string;
    DurationMs: number;
    Warm: boolean;
}

export interface FrameTimeSeriesInfo {
    TotalWindows: number;
    TotalHitches: number;
    WindowsTruncated: boolean;
    HitchesTruncated: boolean;
    Selection: "MostRecent";
}

export interface FrameTimeReport
    extends TelemetryEnvelope {
    Mode: "FrameTime";
    Data: {
        Summary: Record<string, unknown>;
        Windows: FrameTimeWindow[];
        Hitches: FrameTimeHitch[];
        SeriesInfo: FrameTimeSeriesInfo;
    };
}

// GOLDKUSTE_MEMORY_STORAGE_TYPES_V1

export interface VRAMReport extends TelemetryEnvelope {
    Mode: "VRAM";
    Data: {
        Summary: Record<string, unknown>;
        Windows: Record<string, unknown>[];
        GuardEvents: Record<string, unknown>[];
        SeriesInfo: {
            TotalWindows: number;
            TotalGuardEvents: number;
            WindowsTruncated: boolean;
            GuardEventsTruncated: boolean;
            Selection: "MostRecent";
        };
    };
}

export interface DirectStorageRecord {
    Message: string;
}

export interface DirectStorageReport extends TelemetryEnvelope {
    Mode: "DirectStorage";
    Data: {
        Summary: Record<string, unknown>;
        Records: DirectStorageRecord[];
        SeriesInfo: {
            TotalRecords: number;
            RecordsTruncated: boolean;
            Selection: "MostRecent";
        };
    };
}

export type SummaryReport = VRAMReport | DirectStorageReport;

export type TelemetryReport =
    RuntimeEvidenceReport | FrameTimeReport | SummaryReport;

function isRecord(
    value: unknown
): value is Record<string, unknown> {
    return typeof value === "object"
        && value !== null
        && !Array.isArray(value);
}

function isRuntimeComponent(
    value: unknown
): value is RuntimeComponent {
    return isRecord(value)
        && typeof value.Component === "string"
        && typeof value.State === "string"
        && typeof value.LogRecords === "number"
        && Number.isSafeInteger(value.LogRecords)
        && value.LogRecords >= 0;
}

function isNonNegativeNumber(
    value: unknown
): value is number {
    return typeof value === "number"
        && Number.isFinite(value)
        && value >= 0;
}

function isCount(
    value: unknown
): value is number {
    return isNonNegativeNumber(value)
        && Number.isSafeInteger(value);
}

function isTimestamp(value: unknown): value is string {
    return typeof value === "string"
        && Number.isFinite(Date.parse(value));
}

function isFrameTimeWindow(
    value: unknown
): value is FrameTimeWindow {
    return isRecord(value)
        && isTimestamp(value.Timestamp)
        && typeof value.ElapsedSeconds === "number"
        && Number.isFinite(value.ElapsedSeconds)
        && typeof value.Warm === "boolean"
        && isNonNegativeNumber(value.PresentedFPS)
        && isNonNegativeNumber(value.EstimatedOriginalFPS)
        && isCount(value.Generated)
        && isCount(value.Original)
        && isCount(value.Dropped)
        && isNonNegativeNumber(value.MedianMs)
        && isNonNegativeNumber(value.P95Ms)
        && isNonNegativeNumber(value.P99Ms)
        && isNonNegativeNumber(value.LongestMs);
}

function isFrameTimeHitch(
    value: unknown
): value is FrameTimeHitch {
    return isRecord(value)
        && isTimestamp(value.Timestamp)
        && isNonNegativeNumber(value.DurationMs)
        && typeof value.Warm === "boolean";
}

function validateFrameTimeSeries(
    data: Record<string, unknown>
): void {
    const windows = data.Windows;
    const hitches = data.Hitches;
    const info = data.SeriesInfo;
    const summary = data.Summary;

    if (
        !isRecord(summary)
        || !Array.isArray(windows)
        || windows.length > 512
        || !windows.every(isFrameTimeWindow)
        || !Array.isArray(hitches)
        || hitches.length > 256
        || !hitches.every(isFrameTimeHitch)
        || !isRecord(info)
        || !isCount(info.TotalWindows)
        || !isCount(info.TotalHitches)
        || typeof info.WindowsTruncated !== "boolean"
        || typeof info.HitchesTruncated !== "boolean"
        || info.Selection !== "MostRecent"
    ) {
        throw new Error("Invalid frame-time series.");
    }

    if (
        windows.length !== Math.min(info.TotalWindows, 512)
        || hitches.length !== Math.min(info.TotalHitches, 256)
        || info.WindowsTruncated !== (info.TotalWindows > 512)
        || info.HitchesTruncated !== (info.TotalHitches > 256)
        || summary.TotalWindows !== info.TotalWindows
        || summary.TotalLoggedHitches !== info.TotalHitches
    ) {
        throw new Error("Inconsistent frame-time series.");
    }
}

function validateBoundedRecords(
    records: unknown,
    total: unknown,
    truncated: unknown,
    limit: number
): boolean {
    return Array.isArray(records)
        && records.every(isRecord)
        && isCount(total)
        && records.length === Math.min(total, limit)
        && truncated === (total > limit);
}

function validateMemoryStorageSeries(
    data: Record<string, unknown>,
    mode: "VRAM" | "DirectStorage"
): void {
    const info = data.SeriesInfo;
    const summary = data.Summary;

    if (
        !isRecord(summary)
        || !isRecord(info)
        || info.Selection !== "MostRecent"
    ) {
        throw new Error("Invalid diagnostic series.");
    }

    if (mode === "VRAM") {
        if (
            !validateBoundedRecords(
                data.Windows,
                info.TotalWindows,
                info.WindowsTruncated,
                512
            )
            || !validateBoundedRecords(
                data.GuardEvents,
                info.TotalGuardEvents,
                info.GuardEventsTruncated,
                256
            )
            || summary.MemoryWindows !== info.TotalWindows
        ) {
            throw new Error("Invalid VRAM series.");
        }
    } else {
        const records = data.Records;

        if (
            !Array.isArray(records)
            || !validateBoundedRecords(
                records,
                info.TotalRecords,
                info.RecordsTruncated,
                256
            )
            || !records.every(record =>
                isRecord(record)
                && typeof record.Message === "string"
                && record.Message.trim().length > 0
            )
            || summary.RuntimeRecords !== info.TotalRecords
        ) {
            throw new Error("Invalid DirectStorage series.");
        }
    }
}

export function validateTelemetry(
    value: unknown,
    mode: TelemetryMode
): TelemetryReport {
    if (
        !isRecord(value)
        || value.SchemaVersion !== 1
        || value.Mode !== mode
        || typeof value.Filename !== "string"
        || !value.Filename.endsWith("-runtime.log")
        || typeof value.SourceBytes !== "number"
        || !Number.isSafeInteger(value.SourceBytes)
        || value.SourceBytes <= 0
        || value.SourceBytes > 64 * 1024 * 1024
        || typeof value.SourceModifiedUtc !== "string"
        || typeof value.AnalyzedAtUtc !== "string"
        || !isRecord(value.Data)
    ) {
        throw new Error(
            "Unsupported telemetry response."
        );
    }

    if (mode === "RuntimeEvidence") {
        if (
            !Array.isArray(value.Data.Components)
            || !value.Data.Components.every(
                isRuntimeComponent
            )
        ) {
            throw new Error(
                "Invalid runtime evidence components."
            );
        }
    } else if (mode === "FrameTime") {
        validateFrameTimeSeries(value.Data);
    } else if (mode === "VRAM" || mode === "DirectStorage") {
        validateMemoryStorageSeries(value.Data, mode);
    } else if (!isRecord(value.Data.Summary)) {
        throw new Error(
            "Invalid telemetry summary."
        );
    }

    return value as unknown as TelemetryReport;
}

export async function analyzeRuntimeTelemetry(
    profileId: string,
    mode: TelemetryMode
): Promise<TelemetryReport> {
    if (!profileId.trim()) {
        throw new Error("Select a runtime profile.");
    }

    if (!telemetryModes.includes(mode)) {
        throw new Error("Unsupported telemetry mode.");
    }

    const result = await invoke<unknown>(
        "analyze_runtime_telemetry",
        {
            profileId,
            mode,
        }
    );

    return validateTelemetry(result, mode);
}

export function formatTelemetryValue(
    value: unknown,
    digits = 2
): string {
    if (value === null || value === undefined) {
        return "Unavailable";
    }

    if (typeof value === "number") {
        if (!Number.isFinite(value)) {
            return "Unavailable";
        }

        return value.toLocaleString("en-US", {
            maximumFractionDigits: digits,
        });
    }

    if (typeof value === "boolean") {
        return value ? "Yes" : "No";
    }

    if (typeof value === "string") {
        return value.trim() || "Unavailable";
    }

    return "Unavailable";
}