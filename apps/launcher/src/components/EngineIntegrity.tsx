import { useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import {
    ShieldCheck,
    ShieldAlert,
    LoaderCircle,
} from "lucide-react";

interface IntegrityReport {
    verified: number;
    failed: string[];
    modifiedConfiguration: string[];
    valid: boolean;
}

interface Props {
    engineDirectory: string;
    disabled: boolean;
}

export default function EngineIntegrity({
    engineDirectory,
    disabled,
}: Props) {
    const [report, setReport] =
        useState<IntegrityReport | null>(null);

    const [busy, setBusy] = useState(false);
    const [error, setError] = useState("");

    async function verify() {
        setBusy(true);
        setError("");
        setReport(null);

        try {
            const result = await invoke<IntegrityReport>(
                "verify_engine_integrity",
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
                <ShieldCheck size={24} />

                <div>
                    <h2>Engine integrity</h2>
                    <small>SHA-256 installed engine verification</small>
                </div>
            </div>

            {report && (
                <div className="integrity-result">
                    <div className="gf-check">
                        <span>Verified files</span>
                        <strong>{report.verified}</strong>
                    </div>

                    <div className="gf-check">
                        <span>Failed files</span>
                        <strong className={
                            report.failed.length
                                ? "gf-fail"
                                : "gf-ok"
                        }>
                            {report.failed.length}
                        </strong>
                    </div>

                    <div className={
                        "integrity-status " +
                        (report.valid ? "gf-ok" : "gf-fail")
                    }>
                        {report.valid
                            ? <ShieldCheck size={18} />
                            : <ShieldAlert size={18} />}

                        {report.valid
                            ? "Installed engine verification passed"
                            : "Integrity verification failed"}
                    </div>

                    <div className="gf-check">
                        <span>Customized configuration</span>
                        <strong>
                            {report.modifiedConfiguration.length}
                        </strong>
                    </div>

                    {report.modifiedConfiguration.map((file) => (
                        <div
                            className="gf-check"
                            key={`configuration-${file}`}
                        >
                            <span>{file}</span>
                            <strong>User configuration</strong>
                        </div>
                    ))}

                    {report.failed.map((file, index) => (
                        <div
                            className="gf-check gf-fail"
                            key={`${index}-${file}`}
                        >
                            {file}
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
                    Verify installed files against the
                    package manifest.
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
                        : <ShieldCheck size={16} />}

                    {busy
                        ? "Verifying engine..."
                        : "Verify engine integrity"}
                </button>
            </div>
        </section>
    );
}
