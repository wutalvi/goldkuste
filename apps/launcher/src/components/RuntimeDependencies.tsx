import { useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import {
    Layers,
    CheckCircle2,
    AlertTriangle,
    XCircle,
    ShieldCheck,
    LoaderCircle,
} from "lucide-react";

interface DependencyCheck {
    name: string;
    status: "pass" | "warning" | "error";
    detail: string;
}

interface RuntimeReport {
    ready: boolean;
    checks: DependencyCheck[];
    errors: number;
    warnings: number;
}

interface Props {
    engineDirectory: string;
    disabled: boolean;
}

export default function RuntimeDependencies({
    engineDirectory,
    disabled,
}: Props) {
    const [report, setReport] =
        useState<RuntimeReport | null>(null);

    const [busy, setBusy] = useState(false);
    const [error, setError] = useState("");

    async function verify() {
        setBusy(true);
        setError("");
        setReport(null);

        try {
            const result = await invoke<RuntimeReport>(
                "check_runtime_dependencies",
                { engineDirectory }
            );

            setReport(result);
        } catch (error) {
            setError(String(error));
        } finally {
            setBusy(false);
        }
    }

    return (
        <section className="gf-panel">
            <div className="integrity-heading">
                <Layers size={24} />

                <div>
                    <h2>Runtime dependencies</h2>
                    <small>Native runtime environment validation</small>
                </div>
            </div>

            {report && (
                <>
                    <div className="runtime-summary">
                        <div>
                            <small>VERIFIED</small>
                            <strong className="gf-ok">
                                {report.checks.filter(
                                    c => c.status === "pass"
                                ).length}
                            </strong>
                        </div>

                        <div>
                            <small>WARNINGS</small>
                            <strong className="runtime-warning">
                                {report.warnings}
                            </strong>
                        </div>

                        <div>
                            <small>ERRORS</small>
                            <strong className={
                                report.errors ? "gf-fail" : "gf-ok"
                            }>
                                {report.errors}
                            </strong>
                        </div>
                    </div>

                    <div className="runtime-checks">
                        {report.checks.map(check => (
                            <div
                                className="runtime-check"
                                key={check.name}
                            >
                                <span className={
                                    check.status === "pass"
                                        ? "gf-ok"
                                        : check.status === "warning"
                                            ? "runtime-warning"
                                            : "gf-fail"
                                }>
                                    {check.status === "pass"
                                        ? <CheckCircle2 size={17} />
                                        : check.status === "warning"
                                            ? <AlertTriangle size={17} />
                                            : <XCircle size={17} />}
                                </span>

                                <div className="runtime-check-detail">
                                    <strong>{check.name}</strong>
                                    <small>{check.detail}</small>
                                </div>
                            </div>
                        ))}
                    </div>

                    <div className={
                        "integrity-status " +
                        (!report.ready
                            ? "gf-fail"
                            : report.warnings
                                ? "runtime-warning"
                                : "gf-ok")
                    }>
                        {!report.ready
                            ? <XCircle size={18} />
                            : report.warnings
                                ? <AlertTriangle size={18} />
                                : <ShieldCheck size={18} />}

                        {!report.ready
                            ? "Required dependencies missing"
                            : report.warnings
                                ? "Dependency checks passed with warnings"
                                : "Runtime dependency checks passed"}
                    </div>
                </>
            )}

            {error && (
                <p className="gf-fail" role="alert">
                    {error}
                </p>
            )}

            {!report && !error && (
                <p>
                    Verify DirectX, FidelityFX, SDL3
                    and Visual C++ runtime files.
                </p>
            )}

            <div className="gf-actions">
                <button
                    disabled={
                        disabled ||
                        busy ||
                        !engineDirectory
                    }
                    onClick={verify}
                >
                    {busy
                        ? <LoaderCircle
                            size={16}
                            className="integrity-spinner"
                          />
                        : <Layers size={16} />}

                    {busy
                        ? "Checking dependencies..."
                        : "Verify runtime dependencies"}
                </button>
            </div>
        </section>
    );
}
