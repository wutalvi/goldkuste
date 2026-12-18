import FrameTimeCharts from "./FrameTimeCharts";
// GOLDKUSTE_FRAME_TIME_PANEL_V1

import {
    formatTelemetryValue,
} from "../services/runtimeTelemetry";

import type {
    FrameTimeReport,
} from "../services/runtimeTelemetry";

interface Props {
    report: FrameTimeReport;
}

interface MetricProps {
    label: string;
    value: unknown;
    unit?: string;
    description?: string;
}

function Metric({
    label,
    value,
    unit,
    description,
}: MetricProps) {
    const available =
        typeof value === "number"
        && Number.isFinite(value)
        && value >= 0;

    return (
        <div className="lw-field">
            <label>{label}</label>

            <strong>
                {available
                    ? formatTelemetryValue(value)
                    : "Unavailable"}
                {available && unit ? ` ${unit}` : ""}
            </strong>

            {description && (
                <small className="lw-note">
                    {description}
                </small>
            )}
        </div>
    );
}

export default function FrameTimeDiagnostics({
    report,
}: Props) {
    const {
        Summary: summary,
        Windows: windows,
        Hitches: hitches,
        SeriesInfo: info,
    } = report.Data;

    const warmWindows = windows.filter(
        window => window.Warm
    );

    const warmHitches = hitches.filter(
        hitch => hitch.Warm
    );

    return (
        <section
            className="lw-field"
            aria-label="Frame-time performance"
        >
            <strong>Frame-Time Performance</strong>

            <small className="lw-note">
                Offline session analysis.
                Summary metrics exclude the configured
                warmup period where applicable.
            </small>

            <Metric
                label="Mean presented FPS"
                value={summary.MeanPresentedFPS}
                description="Includes generated frames."
            />

            <Metric
                label="Estimated original FPS"
                value={summary.MeanEstimatedOriginalFPS}
                description="Estimated from the original-frame share."
            />

            <strong>Frame-Time Stability</strong>

            <Metric
                label="Mean window median"
                value={summary.MeanWindowMedianMs}
                unit="ms"
            />

            <Metric
                label="Mean window P95"
                value={summary.MeanWindowP95Ms}
                unit="ms"
            />

            <Metric
                label="Mean window P99"
                value={summary.MeanWindowP99Ms}
                unit="ms"
            />

            <Metric
                label="Worst post-warmup window"
                value={summary.WorstWindowMs}
                unit="ms"
            />

            <small className="lw-note">
                Window percentile averages are not
                global session percentiles.
            </small>

            <strong>Frame Generation</strong>

            <Metric
                label="Generated frames"
                value={summary.GeneratedFrames}
            />

            <Metric
                label="Original frames"
                value={summary.OriginalFrames}
            />

            <Metric
                label="Dropped generated frames"
                value={summary.DroppedFrames}
            />

            <strong>Logged Hitch Events</strong>

            <Metric
                label="Post-warmup logged hitches"
                value={summary.WarmLoggedHitches}
            />

            <Metric
                label="Logged hitches above 50 ms"
                value={summary.LoggedHitchesOver50ms}
            />

            <Metric
                label="Logged hitches above 100 ms"
                value={summary.LoggedHitchesOver100ms}
            />

            <Metric
                label="Logged hitches above 200 ms"
                value={summary.LoggedHitchesOver200ms}
            />

            <small className="lw-note">
                Hitch counters describe recorded events
                after warmup, not every displayed frame.
            </small>

            <strong>Session Coverage</strong>

            <Metric
                label="Configured warmup"
                value={summary.WarmupSeconds}
                unit="s"
            />

            <Metric
                label="Total recorded windows"
                value={info.TotalWindows}
            />

            <Metric
                label="Post-warmup windows"
                value={summary.WarmWindows}
            />

            <small className="lw-note">
                Available series: {windows.length} of{" "}
                {info.TotalWindows} windows.
                Post-warmup samples available:{" "}
                {warmWindows.length}.
            </small>

            <small className="lw-note">
                Available hitch records: {hitches.length}{" "}
                of {info.TotalHitches}.
                Post-warmup records available:{" "}
                {warmHitches.length}.
            </small>

            {(info.WindowsTruncated ||
                info.HitchesTruncated) && (
                <small className="lw-note" role="status">
                    Series limited to the most recent
                    records. Summary retains the full
                    analyzed session coverage.
                </small>
            )}

            {windows.length === 0 && (
                <small className="lw-note">
                    No frame-generation timing windows
                    were recorded in this session.
                    Missing FPS metrics do not mean zero FPS.
                </small>
            )}

            {/* GOLDKUSTE_FRAME_TIME_CHART_INTEGRATION_V1 */}
            <FrameTimeCharts
                windows={windows}
                hitches={hitches}
            />
        </section>
    );
}