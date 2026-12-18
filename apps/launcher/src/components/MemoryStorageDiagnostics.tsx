// GOLDKUSTE_MEMORY_STORAGE_PANEL_V1

import type {
    VRAMReport,
    DirectStorageReport,
} from "../services/runtimeTelemetry";

import {
    formatTelemetryValue,
} from "../services/runtimeTelemetry";

import "./FrameTimeCharts.css";

interface MetricProps {
    label: string;
    value: unknown;
    unit?: string;
}

function Metric({ label, value, unit }: MetricProps) {
    const formatted = formatTelemetryValue(value);

    return (
        <div className="lw-field">
            <label>{label}</label>
            <strong>
                {formatted}
                {formatted !== "Unavailable" && unit
                    ? ` ${unit}`
                    : ""}
            </strong>
        </div>
    );
}

function numeric(value: unknown): value is number {
    return typeof value === "number"
        && Number.isFinite(value)
        && value >= 0;
}

interface MemorySample {
    time: number;
    used: number;
    budget: number;
    target: number;
}

function MemoryChart({
    windows,
}: {
    windows: Record<string, unknown>[];
}) {
    const samples: MemorySample[] = [];

    for (const window of windows) {
        const timestamp = window.Timestamp;

        if (
            typeof timestamp !== "string"
            || !numeric(window.UsedMiB)
            || !numeric(window.BudgetMiB)
            || !numeric(window.TargetMiB)
        ) {
            continue;
        }

        const time = Date.parse(timestamp);

        if (!Number.isFinite(time)) {
            continue;
        }

        samples.push({
            time,
            used: window.UsedMiB,
            budget: window.BudgetMiB,
            target: window.TargetMiB,
        });
    }

    samples.sort((a, b) => a.time - b.time);

    if (samples.length === 0) {
        return (
            <small className="lw-note">
                No valid memory timing samples available.
            </small>
        );
    }

    const width = 720;
    const height = 220;
    const left = 58;
    const right = 18;
    const top = 18;
    const bottom = 32;

    const plotWidth = width - left - right;
    const plotHeight = height - top - bottom;

    const start = samples[0].time;
    const end = samples[samples.length - 1].time;
    const duration = Math.max(1, end - start);

    const maximum = Math.max(
        1024,
        ...samples.flatMap(sample => [
            sample.used,
            sample.budget,
            sample.target,
        ])
    );

    const ceiling =
        Math.ceil(maximum / 1024) * 1024;

    const x = (time: number) =>
        left + (time - start) / duration * plotWidth;

    const y = (value: number) =>
        top + plotHeight - value / ceiling * plotHeight;

    const series = [
        {
            key: "used" as const,
            label: "Observed usage",
            color: "#59c8ed",
        },
        {
            key: "budget" as const,
            label: "Available budget",
            color: "#b69af7",
        },
        {
            key: "target" as const,
            label: "Target budget",
            color: "#e9b86c",
        },
    ];

    const ticks = [0, 0.25, 0.5, 0.75, 1];

    return (
        <div className="gk-chart">
            <strong>VRAM Budget & Usage</strong>

            <div className="gk-chart-legend">
                {series.map(item => (
                    <span key={item.key}>
                        <i style={{
                            backgroundColor: item.color
                        }} />
                        {item.label}
                    </span>
                ))}
            </div>

            <svg
                viewBox={`0 0 ${width} ${height}`}
                role="img"
                aria-label="Observed VRAM usage, budget and target over time"
            >
                {ticks.map(tick => (
                    <g key={tick}>
                        <line
                            className="gk-chart-grid"
                            x1={left}
                            x2={width - right}
                            y1={y(ceiling * tick)}
                            y2={y(ceiling * tick)}
                        />

                        <text
                            x={left - 8}
                            y={y(ceiling * tick) + 4}
                            textAnchor="end"
                        >
                            {(ceiling * tick / 1024).toFixed(1)}
                        </text>

                        <text
                            x={left + tick * plotWidth}
                            y={height - 10}
                            textAnchor="middle"
                        >
                            {Math.round(
                                (end - start) * tick / 1000
                            )}s
                        </text>
                    </g>
                ))}

                {series.map(item => (
                    <g key={item.key}>
                        <polyline
                            fill="none"
                            stroke={item.color}
                            strokeWidth={2}
                            strokeLinejoin="round"
                            points={samples.map(sample =>
                                `${x(sample.time)},${y(sample[item.key])}`
                            ).join(" ")}
                        />

                        {samples.map((sample, index) => (
                            <circle
                                key={index}
                                cx={x(sample.time)}
                                cy={y(sample[item.key])}
                                r={2}
                                fill={item.color}
                            >
                                <title>
                                    {item.label}:{" "}
                                    {sample[item.key]} MiB
                                    {" | "}
                                    {new Date(sample.time).toISOString()}
                                </title>
                            </circle>
                        ))}
                    </g>
                ))}
            </svg>

            <small className="lw-note">
                GiB / elapsed time from first displayed sample.
                Recorded windows only.
                Valid samples: {samples.length} of {windows.length}.
                Connecting lines are visual guides.
            </small>
        </div>
    );
}

function RecordDetails({
    records,
}: {
    records: Record<string, unknown>[];
}) {
    return (
        <>
            {records.map((record, index) => (
                <details key={index} className="lw-field">
                    <summary>Guard event {index + 1}</summary>

                    {Object.entries(record).map(([key, value]) => (
                        <Metric
                            key={key}
                            label={key}
                            value={value}
                        />
                    ))}
                </details>
            ))}
        </>
    );
}

export function VRAMDiagnostics({
    report,
}: {
    report: VRAMReport;
}) {
    const {
        Summary: summary,
        Windows: windows,
        GuardEvents: events,
        SeriesInfo: info,
    } = report.Data;

    return (
        <section
            className="gk-chart-section"
            aria-label="VRAM pressure diagnostics"
        >
            <strong>GPU Memory Management</strong>

            <Metric label="Physical VRAM"
                value={summary.PhysicalVRAMMiB} unit="MiB" />

            <Metric label="Peak observed VRAM"
                value={summary.PeakObservedVRAMMiB} unit="MiB" />

            <Metric label="Peak observed budget usage"
                value={summary.PeakObservedUsagePct} unit="%" />

            <Metric label="Minimum headroom"
                value={summary.MinimumHeadroomMiB} unit="MiB" />

            <MemoryChart windows={windows} />

            <strong>Effective Memory Policies</strong>

            <Metric label="Adaptive VRAM guard"
                value={summary.AdaptiveGuard} />

            <Metric label="Aligned VRAM accounting"
                value={summary.AlignedAccounting} />

            <Metric label="Asynchronous residency"
                value={summary.AsyncResidency} />

            <Metric label="Residency priority"
                value={summary.ResidencyPriority} />

            <Metric label="Target budget"
                value={summary.TargetPct} unit="%" />

            <Metric label="Guard entry threshold"
                value={summary.GuardEnterPct} unit="%" />

            <Metric label="Guard exit threshold"
                value={summary.GuardLeavePct} unit="%" />

            <Metric label="Guard memory floor"
                value={summary.GuardFloorMiB} unit="MiB" />

            <strong>Memory Pressure</strong>

            <Metric label="Minimum observed budget"
                value={summary.MinimumBudgetMiB} unit="MiB" />

            <Metric label="Maximum observed budget"
                value={summary.MaximumBudgetMiB} unit="MiB" />

            <Metric label="Budget samples"
                value={summary.BudgetSamples} />

            <Metric label="Over-target samples"
                value={summary.OverTargetSamples} />

            <Metric label="At-budget samples"
                value={summary.AtBudgetSamples} />

            <Metric label="Refused requests"
                value={summary.RefusedRequests} />

            <Metric label="Maximum pressure level"
                value={summary.MaximumPressureLevel} />

            <Metric label="Logged guard entries"
                value={summary.LoggedGuardEntries} />

            <Metric label="Logged guard exits"
                value={summary.LoggedGuardExits} />

            <small className="lw-note">
                Guard enabled does not imply guard activation.
                Zero logged events do not prove that the guard
                has been exercised.
            </small>

            <RecordDetails records={events} />

            <strong>Session Coverage</strong>

            <Metric label="Memory windows"
                value={summary.MemoryWindows} />

            <Metric label="Invalid windows"
                value={summary.InvalidWindows} />

            <small className="lw-note">
                Showing {windows.length} of {info.TotalWindows}
                {" "}memory windows and {events.length} of
                {" "}{info.TotalGuardEvents} guard events.
            </small>

            {(info.WindowsTruncated ||
                info.GuardEventsTruncated) && (
                <small className="lw-note">
                    Series limited to the most recent records.
                    Summary covers the full analyzed session.
                </small>
            )}
        </section>
    );
}

export function DirectStorageDiagnostics({
    report,
}: {
    report: DirectStorageReport;
}) {
    const {
        Summary: summary,
        Records: records,
        SeriesInfo: info,
    } = report.Data;

    return (
        <section
            className="gk-chart-section"
            aria-label="DirectStorage diagnostics"
        >
            <strong>DirectStorage Engine</strong>

            <Metric label="Decompression workers"
                value={summary.Workers} />

            <Metric label="Requested workers"
                value={summary.RequestedWorkers} />

            <Metric label="Burst workers"
                value={summary.BurstWorkers} />

            <Metric label="Vendor policy"
                value={summary.VendorPolicy} />

            <Metric label="Worker priority"
                value={summary.Priority} />

            <Metric label="Configured yield cap"
                value={summary.YieldCapMs} unit="ms" />

            <small className="lw-note">
                Configured yield cap is not measured
                worker wait time.
            </small>

            <strong>Decoding & Cache</strong>

            <Metric label="Inflate cache"
                value={summary.InflateCacheMiB} unit="MiB" />

            <Metric label="Decoder"
                value={summary.Decoder} />

            <Metric label="Decoded store state"
                value={summary.StoreState} />

            <Metric label="Prefetch effective"
                value={summary.PrefetchEffective} />

            <strong>Measured Storage Performance</strong>

            <Metric label="Read throughput"
                value={summary.ThroughputMiBs} unit="MiB/s" />

            <Metric label="Cache hit rate"
                value={summary.CacheHitRate} unit="%" />

            <Metric label="Read latency"
                value={summary.ReadLatencyMs} unit="ms" />

            <Metric label="Actual worker yield time"
                value={summary.ActualYieldTimeMs} unit="ms" />

            <small className="lw-note">
                Unavailable metrics were not measured by
                the selected runtime log. No values are inferred
                from worker count or cache configuration.
            </small>

            {Array.isArray(summary.Conflicts) &&
                summary.Conflicts.length > 0 && (
                <details className="lw-field">
                    <summary>Reported configuration conflicts</summary>
                    <pre className="lw-path">
                        {JSON.stringify(summary.Conflicts, null, 2)}
                    </pre>
                </details>
            )}

            <strong>Runtime Evidence</strong>

            <small className="lw-note">
                Showing {records.length} of {info.TotalRecords}
                {" "}recorded entries.
                {info.RecordsTruncated
                    ? " Most recent records only."
                    : ""}
            </small>

            {records.length === 0 && (
                <small className="lw-note">
                    No DirectStorage evidence was recorded.
                </small>
            )}

            {records.map((record, index) => (
                <details key={index} className="lw-field">
                    <summary>Runtime record {index + 1}</summary>

                    <pre
                        className="lw-path"
                        style={{
                            whiteSpace: "pre-wrap",
                            overflowWrap: "anywhere",
                        }}
                    >
                        {record.Message}
                    </pre>
                </details>
            ))}
        </section>
    );
}