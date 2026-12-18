//! Optional, local 60s measurement. No input capture, disk writes, or
//! per-present timers outside an explicitly requested F11 run.
//! The default manual AMD path calls DXGI itself for both pictures.
//! A successful Present is not evidence that the panel scanned it out.
use std::fmt::Write as _;
use std::io::Write as _;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering::*};
use std::sync::{Mutex, OnceLock};
use std::time::Instant;

const SECONDS: usize = 60;
const US: u64 = 1_000_000;
const LIMIT: u64 = SECONDS as u64 * US;
const IDLE: u32 = 0;
const START: u32 = 1;
const RECORD: u32 = 2;
const SAVING: u32 = 3;
const DONE: u32 = 4;
const ERROR: u32 = 5;
static STATE: AtomicU32 = AtomicU32::new(IDLE);
static LEFT: AtomicU32 = AtomicU32::new(0);
static CORRECTIONS: AtomicU64 = AtomicU64::new(0);
static RUN: Mutex<Option<Run>> = Mutex::new(None);
static NEXT: AtomicU32 = AtomicU32::new(1);

fn output() -> Option<&'static PathBuf> {
    static DIR: OnceLock<Option<PathBuf>> = OnceLock::new();
    DIR.get_or_init(|| {
        std::env::var_os("VICTORY_200_DIR")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute() && p.is_dir())
    })
    .as_ref()
}
pub fn enabled() -> bool {
    output().is_some()
}
pub(crate) fn correction() {
    CORRECTIONS.fetch_add(1, Relaxed);
}
pub fn begin() {
    if !enabled() {
        return;
    }
    let _ = STATE.fetch_update(AcqRel, Acquire, |s| {
        matches!(s, IDLE | DONE | ERROR).then_some(START)
    });
}
pub(crate) fn requested() -> bool {
    matches!(STATE.load(Acquire), START | RECORD)
}
pub(crate) fn badge() -> String {
    if !enabled() {
        return "BY WUTAL".into();
    }
    match STATE.load(Acquire) {
        RECORD => format!("REC {}s", LEFT.load(Relaxed)),
        START => "INICIO".into(),
        SAVING => "GUARDANDO".into(),
        DONE => "GUARDADO".into(),
        ERROR => "ERROR".into(),
        _ => "F11 MEDIR".into(),
    }
}

#[derive(Default, Clone, Copy)]
struct Second {
    base: u32,
    real: u32,
    generated: u32,
    failed: u32,
    work: [u64; 7],
}
struct Run {
    since: Instant,
    secs: [Second; SECONDS],
    prev: [Option<u64>; 2],
    dt: [Vec<u64>; 2],
    sizes: Option<[u32; 4]>,
    changed: bool,
    unfocused: bool,
}

impl Run {
    fn new(sizes: Option<[u32; 4]>) -> Self {
        let dt = [Vec::with_capacity(15000), Vec::with_capacity(30000)];
        Self {
            since: Instant::now(),
            secs: [Second::default(); SECONDS],
            prev: [None, None],
            dt,
            sizes,
            changed: false,
            unfocused: false,
        }
    }
    fn interval(&mut self, stream: usize, time: u64) {
        if let Some(last) = self.prev[stream].replace(time) {
            self.dt[stream].push(time.saturating_sub(last));
        }
    }
    fn submitted(&mut self, us: u64, ok: bool, generated: bool) {
        if us >= LIMIT {
            return;
        }
        let s = &mut self.secs[(us / US) as usize];
        if !ok {
            s.failed += 1;
            return;
        }
        if generated {
            s.generated += 1;
        } else {
            s.real += 1;
        }
        self.interval(1, us);
    }
    fn sample(&mut self, us: u64, foreground: bool, sizes: Option<[u32; 4]>, work: [u64; 7]) {
        if us >= LIMIT {
            return;
        }
        self.unfocused |= !foreground;
        self.changed |= self.sizes != sizes;
        let s = &mut self.secs[(us / US) as usize];
        s.base += 1;
        for (total, val) in s.work.iter_mut().zip(work) {
            *total += val;
        }
        self.interval(0, us);
    }
    fn report(&mut self) -> (String, String) {
        let mut csv = String::from(
            "segundo;base;originales_dxgi;generados_dxgi;salida_dxgi;fallos_present;espera_reloj_ms;preparacion_ms;espera_gpu_ms;espera_listas_ms;fg_ms;draws;pipelines_en_curso\n",
        );
        let (mut frames, mut real, mut generated, mut failed, mut passed, mut min) =
            (0u64, 0u64, 0u64, 0u64, 0u32, u32::MAX);
        let mut totals = [0u64; 7];
        let (mut at120, mut at150, mut max) = (0u32, 0u32, 0u32);
        for (i, s) in self.secs.iter().enumerate() {
            let out = s.real + s.generated;
            min = min.min(out);
            max = max.max(out);
            if out >= 120 {
                at120 += 1;
            }
            if out >= 150 {
                at150 += 1;
            }
            if out >= 200 {
                passed += 1;
            }
            frames += u64::from(s.base);
            real += u64::from(s.real);
            generated += u64::from(s.generated);
            failed += u64::from(s.failed);
            let _ = write!(
                csv,
                "{};{};{};{};{};{}",
                i + 1,
                s.base,
                s.real,
                s.generated,
                out,
                s.failed
            );
            for (j, &val) in s.work.iter().enumerate() {
                totals[j] += val;
                let scale = if j < 5 { 1000.0 } else { 1.0 };
                let _ = write!(
                    csv,
                    ";{:.3}",
                    val as f64 / (scale * f64::from(s.base.max(1)))
                );
            }
            csv.push('\n');
        }
        let profile = std::env::var("VICTORY_200_PROFILE").unwrap_or_default();
        let profile = match profile.as_str() {
            "A" | "B" | "C" | "D" | "E" => profile.as_str(),
            _ => "manual",
        };
        let [rw, rh, ow, oh] = self.sizes.unwrap_or_default();
        let out = (real + generated) as f64 / SECONDS as f64;
        let base = frames as f64 / SECONDS as f64;
        let known = ow == 1920
            && oh == 1080
            && !self.changed
            && !self.unfocused
            && failed == 0
            && generated > 0
            && real > 0
            && frames > 0;
        let status = if !known {
            "Revisar la captura"
        } else if passed == SECONDS as u32 {
            "200 o más en todos los intervalos de un segundo"
        } else if out >= 200.0 {
            "Media de 200 o más, con caídas"
        } else {
            "Por debajo de 200 de media"
        };
        let mut txt = format!(
            "Goldküste 2.7.0 Beta 2+3 | Windows x64 | Perfil {profile} | {SECONDS} s\n{status}\n\nRender {rw}x{rh} | Salida {ow}x{oh}\nMotor {base:.2} FPS | Salida DXGI {out:.2} FPS\nOriginales aceptados {real} | Generados aceptados {generated}\nSegundos con al menos 200 FPS {passed}/{SECONDS} | Mínimo en 1 s {min}\nPresent sin S_OK {failed} | Cambió la resolución {} | Pérdida de foco {}\n",
            yn(self.changed),
            yn(self.unfocused)
        );
        let _ = writeln!(
            txt,
            "Salida DXGI: segundos con al menos 120 FPS {at120}/{SECONDS} | 150 FPS {at150}/{SECONDS} | Máximo en 1 s {max}"
        );
        if real != 0 {
            let multiplier = (real + generated) as f64 / real as f64;
            let _ = writeln!(txt, "Relación Present aceptados / originales {multiplier:.3}x");
        }
        let _ = writeln!(
            txt,
            "Ajustes de solicitudes a 60 Hz desde el inicio {}",
            CORRECTIONS.load(Relaxed)
        );
        for (stream, desc) in self.dt.iter_mut().zip(["Motor", "Salida"]) {
            stream.sort_unstable();
            if stream.is_empty() {
                continue;
            }
            let n = stream.len().div_ceil(100);
            let sum = stream.iter().rev().take(n).sum::<u64>();
            let low = if sum == 0 {
                0.0
            } else {
                US as f64 * n as f64 / sum as f64
            };
            let p99 = stream[(stream.len() * 99).div_ceil(100) - 1] as f64 / 1000.0;
            let hitches = stream.iter().filter(|&&v| v > 50000).count();
            let severe = stream.iter().filter(|&&v| v > 100000).count();
            let _ = writeln!(
                txt,
                "{desc} | 1% low {low:.2} FPS | p99 {p99:.2} ms | Intervalos >50 ms {hitches} | >100 ms {severe}"
            );
            // Goldkuste B2-11B: extended frame-time diagnostics.
            if stream.len() >= 1000 {
                let n = stream.len().div_ceil(1000);
                let sum = stream.iter().rev().take(n).sum::<u64>();
                let low = if sum == 0 {
                    0.0
                } else {
                    US as f64 * n as f64 / sum as f64
                };
                let p999 = stream[
                    (stream.len() * 999).div_ceil(1000) - 1
                ] as f64 / 1000.0;

                let _ = writeln!(
                    txt,
                    "{desc} | 0.1% low {low:.2} FPS | p99.9 {p999:.2} ms"
                );
            } else {
                let _ = writeln!(
                    txt,
                    "{desc} | 0.1% low N/D (menos de 1000 intervalos)"
                );
            }
        }
        let ms = |j: usize| totals[j] as f64 / frames.max(1) as f64 / 1000.0;
        let _ = writeln!(
            txt,
            "\nPromedios por fotograma del motor en ms, con posibles solapamientos\nEspera del reloj {:.3} | Preparación {:.3} | Espera GPU {:.3} | Espera de listas {:.3} | Ruta FG {:.3}",
            ms(0),
            ms(1),
            ms(2),
            ms(3),
            ms(4)
        );
        let _ = writeln!(
            txt,
            "Dibujos por fotograma {:.0} | Pipelines en curso de media {:.2}",
            1000.0 * ms(5),
            1000.0 * ms(6)
        );
        txt.push_str(
            "\nDXGI cuenta llamadas Present correctas. La pantalla puede mostrar menos.\n",
        );
        if generated == 0 {
            txt.push_str("No se registraron fotogramas generados en la ruta manual de FSR.\n");
        }
        if totals[6] > 0 {
            txt.push_str("Había pipelines en preparación. Repite la ruta en caliente.\n");
        }
        // Report only a small allow-list of tuning requests, not paths or
        // arbitrary environment variables. This is report-thread work.
        txt.push_str("\nMedición P12.2 | Variables solicitadas (no prueban el ajuste efectivo):\n");
        for name in [
            "BOGDY_THIN_THREADS",
            "BOGDY_DSTORAGE_WORKERS",
            "BOGDY_DEFER_LISTS",
            "BOGDY_ASYNC_COMPUTE",
            "BOGDY_SUBMIT_AHEAD",
            "BOGDY_DSTORAGE_YIELD_MS",
            "BOGDY_DSTORAGE_PREFETCH_MB",
            "BOGDY_INFLATE_CACHE_MB",
            "BOGDY_FSR_FG_PROXY",
        ] {
            let value = std::env::var(name).ok();
            let shown = match value.as_deref() {
                Some(v) if !v.is_empty() && v.len() <= 24
                    && v.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-')) => v,
                Some(_) => "(valor omitido)",
                None => "(sin definir)",
            };
            let _ = writeln!(txt, "{name}={shown}");
        }
        (txt, csv)
    }
}
fn yn(v: bool) -> &'static str {
    if v { "sí" } else { "no" }
}
pub(crate) fn present(ok: bool, generated: bool) {
    if STATE.load(Acquire) != RECORD {
        return;
    }
    let mut slot = RUN.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(r) = slot.as_mut() {
        r.submitted(r.since.elapsed().as_micros() as u64, ok, generated);
    }
}
pub(crate) fn frame(focus: bool, sizes: Option<[u32; 4]>, work: [u64; 7]) {
    let mut slot = RUN.lock().unwrap_or_else(|e| e.into_inner());
    if STATE.load(Acquire) == START {
        *slot = Some(Run::new(sizes));
        LEFT.store(SECONDS as u32, Relaxed);
        STATE.store(RECORD, Release);
        return;
    }
    let Some(r) = slot.as_mut() else {
        return;
    };
    let us = r.since.elapsed().as_micros() as u64;
    if us < LIMIT {
        LEFT.store((SECONDS - (us / US) as usize) as u32, Relaxed);
        r.sample(us, focus, sizes, work);
        return;
    }
    STATE.store(SAVING, Release);
    let Some(mut completed) = slot.take() else {
        return;
    };
    drop(slot);
    // Never do file I/O or percentile work on either presentation thread.
    let id = NEXT.fetch_add(1, Relaxed);
    let spawn = std::thread::Builder::new()
        .name("victory-results".into())
        .spawn(move || {
            let result = save(id, &mut completed);
            if let Err(ref err) = result {
                eprintln!("V200: {err}");
            }
            STATE.store(if result.is_ok() { DONE } else { ERROR }, Release);
        });
    if spawn.is_err() {
        STATE.store(ERROR, Release);
    }
}
fn save(id: u32, r: &mut Run) -> std::io::Result<()> {
    let root = output().ok_or_else(|| std::io::Error::other("missing results path"))?;
    let (txt, csv) = r.report();
    for (ext, s) in [("csv", csv), ("txt", txt)] {
        let path = root.join(format!("prueba-{id:02}.{ext}"));
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(path)?;
        file.write_all(s.as_bytes())?;
        file.flush()?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    const SZ: Option<[u32; 4]> = Some([1280, 720, 1920, 1080]);
    fn trial(n: u32) -> Run {
        let mut r = Run::new(SZ);
        for i in 0..n * 60 {
            let t = u64::from(i) * US / u64::from(n);
            r.sample(t, true, SZ, [0; 7]);
            r.submitted(t, true, false);
            r.submitted(t + US / (2 * u64::from(n)), true, true);
        }
        r
    }
    #[test]
    fn extended_lows_measure_the_slowest_intervals() {
        let mut r = Run::new(None);

        r.dt[0] = vec![10_000; 1000];
        r.dt[0][999] = 100_000;
        r.dt[1] = vec![10_000; 10];

        let (report, _) = r.report();

        assert!(report.contains("Motor | 1% low 52.63 FPS"));
        assert!(report.contains("Motor | 0.1% low 10.00 FPS | p99.9 10.00 ms"));
        assert!(report.contains("Salida | 0.1% low N/D"));
    }

    #[test]
    fn exact() {
        let mut r = trial(100);
        r.submitted(LIMIT, true, true);
        r.sample(LIMIT, false, None, [0; 7]);
        let (s, c) = r.report();
        assert!(
            s.contains("en todos los intervalos")
                && s.contains("Motor 100.00 FPS | Salida DXGI 200.00 FPS")
        );
        assert!(s.contains("Salida | 1% low 200.00 FPS | p99 5.00 ms"));
        assert_eq!(c.lines().count(), 61);
    }
    #[test]
    fn thresholds_and_severe_hitches_are_reported_without_assuming_fg() {
        let mut r = Run::new(SZ);
        r.secs[0].real = 119;
        r.secs[1].real = 120;
        r.secs[2].real = 149;
        r.secs[3].real = 150;
        r.secs[4].real = 200;
        r.dt[0] = vec![50_000, 50_001, 100_000, 100_001];
        let (s, csv) = r.report();
        assert!(s.contains("120 FPS 4/60 | 150 FPS 2/60 | Máximo en 1 s 200"));
        assert!(s.contains("Intervalos >50 ms 3 | >100 ms 1"));
        assert!(s.contains("Relación Present aceptados / originales 1.000x"));
        assert!(s.contains("BOGDY_THIN_THREADS="));
        assert_eq!(csv.lines().count(), 61);
        assert!(trial(100).report().0.contains("2.000x"));
    }

    #[test]
    fn no_multiplier_assumed() {
        let mut r = Run::new(SZ);
        for k in 0..6000 {
            r.sample(k * 10000, true, SZ, [0; 7]);
            r.submitted(k * 10000, true, false);
        }
        let s = r.report().0;
        assert!(
            s.contains("Revisar")
                && s.contains("Salida DXGI 100.00")
                && s.contains("Generados aceptados 0")
        );
    }
    #[test]
    fn issues() {
        let mut r = trial(110);
        r.submitted(5000, false, true);
        r.sample(5200, false, None, [0; 7]);
        let s = r.report().0;
        assert!(
            s.contains("Revisar") && s.contains("sin S_OK 1") && s.contains("Salida DXGI 220.00")
        );
    }
    #[test]
    fn mean_and_sustained_differ() {
        let mut r = trial(110);
        r.secs[1].generated = 0;
        let s = r.report().0;
        assert!(s.contains("con caídas") && s.contains("59/60"));
        assert!(trial(60).report().0.contains("Por debajo"));
    }
}
