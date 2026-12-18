import { useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import {
    Cpu,
    ShieldCheck,
    ShieldAlert,
    LoaderCircle,
} from "lucide-react";

interface CompatibilityReport {
    cpuTarget: string;
    compatible: boolean;
    missingFeatures: string[];
    reason: string;
}

interface Props {
    engineDirectory: string;
    disabled: boolean;
}

export default function BuildCompatibility({
    engineDirectory,
    disabled,
}: Props) {
    const [report, setReport] =
        useState<CompatibilityReport | null>(null);

    const [busy, setBusy] = useState(false);
    const [error, setError] = useState("");

    async function verify() {
        setBusy(true);
        setError("");
        setReport(null);

        try {
            const result = await invoke<CompatibilityReport>(
                "check_build_compatibility",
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
                <Cpu size={24} />

                <div>
                    <h2>Build compatibility</h2>
                    <small>Native CPU instruction validation</small>
                </div>
            </div>

            {report && (
                <div className="integrity-result">
                    <div className="gf-check">
                        <span>Compiler target</span>
                        <strong>{report.cpuTarget}</strong>
                    </div>

                    <div className="gf-check">
                        <span>Build profile</span>
                        <strong>
                            {report.cpuTarget === "znver5"
                                ? "Zen5 Optimized"
                                : report.cpuTarget === "x86-64-v3"
                                    ? "Universal"
                                    : "Unknown"}
                        </strong>
                    </div>

                    <div className="gf-check">
                        <span>Missing instructions</span>
                        <strong className={
                            report.missingFeatures.length
                                ? "gf-fail"
                                : "gf-ok"
                        }>
                            {report.missingFeatures.length}
                        </strong>
                    </div>

                    <div className={
                        "integrity-status " +
                        (report.compatible ? "gf-ok" : "gf-fail")
                    }>
                        {report.compatible
                            ? <ShieldCheck size={18} />
                            : <ShieldAlert size={18} />}

                        {report.reason}
                    </div>

                    {report.missingFeatures.map(feature => (
                        <div
                            className="gf-check gf-fail"
                            key={feature}
                        >
                            {feature}
                        </div>
                    ))}
                </div>
            )}

            {error && (
                <p className="gf-fail" role="alert">
                    {error}
                </p>
            )}

            {!report && !error && (
                <p>
                    Check whether your processor supports
                    the installed engine build.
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
                        : <Cpu size={16} />}

                    {busy
                        ? "Checking compatibility..."
                        : "Verify build compatibility"}
                </button>
            </div>
        </section>
    );
}
