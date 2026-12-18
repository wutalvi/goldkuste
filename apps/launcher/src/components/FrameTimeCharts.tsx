// GOLDKUSTE_TEMPORAL_CHARTS_V1

import { useState } from "react";

import type {
    FrameTimeWindow,
    FrameTimeHitch,
} from "../services/runtimeTelemetry";

import "./FrameTimeCharts.css";

interface Props {
    windows: FrameTimeWindow[];
    hitches: FrameTimeHitch[];
}

interface Point {
    time: number;
    value: number;
}

interface Series {
    label: string;
    color: string;
    points: Point[];
}

interface ChartProps {
    title: string;
    unit: string;
    series: Series[];
    events?: boolean;
}

const WIDTH = 720;
const HEIGHT = 210;

const LEFT = 58;
const RIGHT = 18;
const TOP = 16;
const BOTTOM = 34;

const PLOT_WIDTH = WIDTH - LEFT - RIGHT;
const PLOT_HEIGHT = HEIGHT - TOP - BOTTOM;

function TemporalChart({
    title,
    unit,
    series,
    events = false,
}: ChartProps) {
    const points = series.flatMap(item => item.points);

    if (points.length === 0) {
        return (
            <div className="gk-chart">
                <strong>{title}</strong>
                <small className="lw-note">
                    No recorded samples available.
                </small>
            </div>
        );
    }

    const start = Math.min(
        ...points.map(point => point.time)
    );

    const end = Math.max(
        ...points.map(point => point.time)
    );

    const duration = Math.max(1, end - start);

    const maximum = Math.max(
        1,
        ...points.map(point => point.value)
    );

    const step = Math.pow(
        10,
        Math.floor(Math.log10(maximum))
    );

    const ceiling =
        Math.ceil(maximum / step * 2) * step / 2;

    const x = (time: number) =>
        LEFT + ((time - start) / duration) * PLOT_WIDTH;

    const y = (value: number) =>
        TOP + PLOT_HEIGHT
        - (value / ceiling) * PLOT_HEIGHT;

    const ticks = [0, 0.25, 0.5, 0.75, 1];

    return (
        <div className="gk-chart">
            <strong>{title}</strong>

            <div className="gk-chart-legend">
                {series.map(item => (
                    <span key={item.label}>
                        <i style={{
                            backgroundColor: item.color
                        }} />
                        {item.label}
                    </span>
                ))}
            </div>

            <svg
                viewBox={`0 0 ${WIDTH} ${HEIGHT}`}
                role="img"
                aria-label={`${title}, recorded ${unit}`}
            >
                {ticks.map(tick => {
                    const value = ceiling * tick;
                    const position = y(value);

                    return (
                        <g key={tick}>
                            <line
                                className="gk-chart-grid"
                                x1={LEFT}
                                y1={position}
                                x2={WIDTH - RIGHT}
                                y2={position}
                            />

                            <text
                                x={LEFT - 8}
                                y={position + 4}
                                textAnchor="end"
                            >
                                {Number(value.toFixed(2))}
                            </text>
                        </g>
                    );
                })}

                {ticks.map(tick => (
                    <text
                        key={tick}
                        x={LEFT + tick * PLOT_WIDTH}
                        y={HEIGHT - 12}
                        textAnchor="middle"
                    >
                        {Math.round(
                            (end - start) * tick / 1000
                        )}s
                    </text>
                ))}

                {series.map(item => {
                    const sorted = [...item.points].sort(
                        (a, b) => a.time - b.time
                    );

                    return (
                        <g key={item.label}>
                            {!events && sorted.length > 1 && (
                                <polyline
                                    fill="none"
                                    stroke={item.color}
                                    strokeWidth={2}
                                    strokeLinejoin="round"
                                    strokeLinecap="round"
                                    points={sorted.map(point =>
                                        `${x(point.time)},${y(point.value)}`
                                    ).join(" ")}
                                />
                            )}

                            {sorted.map((point, index) => (
                                <g key={index}>
                                    {events && (
                                        <line
                                            x1={x(point.time)}
                                            x2={x(point.time)}
                                            y1={y(0)}
                                            y2={y(point.value)}
                                            stroke={item.color}
                                            strokeWidth={1.5}
                                            opacity={0.65}
                                        />
                                    )}

                                    <circle
                                        cx={x(point.time)}
                                        cy={y(point.value)}
                                        r={events ? 3 : 2}
                                        fill={item.color}
                                    >
                                        <title>
                                            {item.label}:{" "}
                                            {point.value.toFixed(2)}{" "}
                                            {unit} |{" "}
                                            {new Date(
                                                point.time
                                            ).toISOString()}
                                        </title>
                                    </circle>
                                </g>
                            ))}
                        </g>
                    );
                })}
            </svg>

            <small className="lw-note">
                {unit} / elapsed time from first
                displayed sample.
                Recorded samples only.
            </small>
        </div>
    );
}

export default function FrameTimeCharts({
    windows,
    hitches,
}: Props) {
    const [includeWarmup, setIncludeWarmup] =
        useState(false);

    const selectedWindows = windows.filter(
        window => includeWarmup || window.Warm
    );

    const selectedHitches = hitches.filter(
        hitch => includeWarmup || hitch.Warm
    );

    function windowSeries(
        label: string,
        color: string,
        metric: (
            window: FrameTimeWindow
        ) => number
    ): Series {
        return {
            label,
            color,
            points: selectedWindows.map(window => ({
                time: Date.parse(window.Timestamp),
                value: metric(window),
            })),
        };
    }

    return (
        <section
            className="gk-chart-section"
            aria-label="Temporal performance charts"
        >
            <strong>Temporal Performance</strong>

            <label className="gk-chart-toggle">
                <input
                    type="checkbox"
                    checked={includeWarmup}
                    onChange={event =>
                        setIncludeWarmup(
                            event.target.checked
                        )
                    }
                />
                Include warmup samples
            </label>

            <small className="lw-note">
                Showing {selectedWindows.length} timing
                windows and {selectedHitches.length}
                {" "}logged hitch events.
                Each chart uses its own recorded time range.
            </small>

            <TemporalChart
                title="Frame Rate"
                unit="FPS"
                series={[
                    windowSeries(
                        "Presented",
                        "#59c8ed",
                        window => window.PresentedFPS
                    ),
                    windowSeries(
                        "Estimated original",
                        "#b69af7",
                        window => window.EstimatedOriginalFPS
                    ),
                ]}
            />

            <TemporalChart
                title="Frame-Time Distribution"
                unit="ms"
                series={[
                    windowSeries(
                        "Median",
                        "#59c8ed",
                        window => window.MedianMs
                    ),
                    windowSeries(
                        "P95",
                        "#e9b86c",
                        window => window.P95Ms
                    ),
                    windowSeries(
                        "P99",
                        "#ed809c",
                        window => window.P99Ms
                    ),
                ]}
            />

            <TemporalChart
                title="Logged Hitch Events"
                unit="ms"
                events
                series={[{
                    label: "Recorded hitch",
                    color: "#ed809c",
                    points: selectedHitches.map(hitch => ({
                        time: Date.parse(hitch.Timestamp),
                        value: hitch.DurationMs,
                    })),
                }]}
            />

            <small className="lw-note">
                Timing windows are aggregated observations,
                not individual frame measurements.
                Connecting lines are visual guides.
                Missing events are not evidence of
                uninterrupted frame delivery.
            </small>
        </section>
    );
}