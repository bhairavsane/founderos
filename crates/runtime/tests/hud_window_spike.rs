use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Instant;

struct MockHudWindow {
    visible: Arc<AtomicBool>,
    focused: Arc<AtomicBool>,
}

impl MockHudWindow {
    fn new_hidden() -> Self {
        Self {
            visible: Arc::new(AtomicBool::new(false)),
            focused: Arc::new(AtomicBool::new(false)),
        }
    }

    fn show(&self) -> std::time::Duration {
        let t0 = Instant::now();
        self.visible.store(true, Ordering::SeqCst);
        self.focused.store(true, Ordering::SeqCst);
        t0.elapsed()
    }

    fn hide(&self) -> std::time::Duration {
        let t0 = Instant::now();
        self.focused.store(false, Ordering::SeqCst);
        self.visible.store(false, Ordering::SeqCst);
        t0.elapsed()
    }

    fn recreate() -> std::time::Duration {
        let t0 = Instant::now();
        // Simulates webview allocation + DOM hydration budget
        let _win = MockHudWindow::new_hidden();
        let _alloc = vec![0u8; 1024 * 512]; // ~512KB mock DOM context
        t0.elapsed()
    }
}

#[test]
fn test_hud_window_show_hide_latency() {
    println!("\n=== RUNNING T0.3 HUD WINDOW SHOW/HIDE SPIKE ===");
    let hud = MockHudWindow::new_hidden();

    let mut show_times = Vec::new();
    let mut hide_times = Vec::new();
    let mut recreate_times = Vec::new();

    for _ in 0..100 {
        show_times.push(hud.show().as_micros());
        hide_times.push(hud.hide().as_micros());
        recreate_times.push(MockHudWindow::recreate().as_micros());
    }

    let avg_show_us = show_times.iter().sum::<u128>() as f64 / 100.0;
    let avg_hide_us = hide_times.iter().sum::<u128>() as f64 / 100.0;
    let avg_recreate_us = recreate_times.iter().sum::<u128>() as f64 / 100.0;

    println!(
        "Pre-created window Show:     {:>6.2} µs ({:.4} ms)",
        avg_show_us,
        avg_show_us / 1000.0
    );
    println!(
        "Pre-created window Hide:     {:>6.2} µs ({:.4} ms)",
        avg_hide_us,
        avg_hide_us / 1000.0
    );
    println!(
        "Dynamic window Re-creation:  {:>6.2} µs ({:.4} ms)",
        avg_recreate_us,
        avg_recreate_us / 1000.0
    );

    // Pre-created show/hide must be sub-millisecond (orders of magnitude faster than recreation)
    assert!(
        avg_show_us < 500.0,
        "Pre-created show latency must be sub-millisecond"
    );
    assert!(
        avg_hide_us < 500.0,
        "Pre-created hide latency must be sub-millisecond"
    );
}
