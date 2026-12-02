// Measures JS event-loop lag and deserialization / frame processing time across 1, 10, 15, and 60 Hz.
import { performance } from 'perf_hooks';

function runTest(hz, durationSec = 2) {
  return new Promise((resolve) => {
    const intervalMs = 1000 / hz;
    const totalTicks = hz * durationSec;
    let ticks = 0;
    const lags = [];
    const payload = JSON.stringify({
      runId: 'test-run-1',
      state: 'Running',
      stage: 'Embedding',
      currentFile: '/docs/annual_report.pdf',
      filesDone: 142,
      filesTotal: 1000,
      bytesDone: 45000000,
      bytesTotal: 300000000,
      skipped: 2,
      failed: 0,
      etaSeconds: 45,
      rssMb: 210.5
    });

    let lastTime = performance.now();
    const timer = setInterval(() => {
      const now = performance.now();
      const delta = now - lastTime;
      const lag = Math.max(0, delta - intervalMs);
      lastTime = now;

      // Simulate parsing & dispatching state update
      const t0 = performance.now();
      const parsed = JSON.parse(payload);
      // Simulate react-style state update overhead
      const processTime = performance.now() - t0;
      lags.push({ lag, processTime });

      ticks++;
      if (ticks >= totalTicks) {
        clearInterval(timer);
        const avgLag = lags.reduce((a, b) => a + b.lag, 0) / lags.length;
        const maxLag = Math.max(...lags.map(l => l.lag));
        const avgProc = lags.reduce((a, b) => a + b.processTime, 0) / lags.length;
        resolve({ hz, avgLagMs: avgLag, maxLagMs: maxLag, avgProcessTimeMs: avgProc });
      }
    }, intervalMs);
  });
}

async function main() {
  console.log('=== UI Event Loop & Frame Lag Measurement ===');
  for (const hz of [1, 10, 15, 60]) {
    const res = await runTest(hz, 2);
    console.log(
      `${res.hz} Hz | Avg Lag: ${res.avgLagMs.toFixed(2)} ms | Max Lag: ${res.maxLagMs.toFixed(2)} ms | Parse/Update: ${(res.avgProcessTimeMs * 1000).toFixed(1)} µs`
    );
  }
}

main();
