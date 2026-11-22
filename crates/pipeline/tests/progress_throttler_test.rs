use founderos_pipeline::{IndexingProgress, IndexingStage, ProgressPublisher, RunState};
use std::time::Duration;

#[tokio::test]
async fn test_progress_burst_throttling_and_terminal_guarantee() {
    let run_id = "test-run-burst".to_string();
    let initial = IndexingProgress::new_initial(run_id.clone());
    // 50ms throttle interval
    let (mut publisher, mut rx) = ProgressPublisher::new(initial, 50);

    let handle = tokio::spawn(async move {
        let mut received_count = 0;
        let mut final_state = None;

        while rx.changed().await.is_ok() {
            let p = rx.borrow().clone();
            received_count += 1;
            if matches!(
                p.state,
                RunState::Completed | RunState::Cancelled | RunState::Failed
            ) {
                final_state = Some(p.state);
                break;
            }
        }
        (received_count, final_state)
    });

    // Burst 100,000 updates in tight loop
    for i in 0..100_000 {
        let mut p = IndexingProgress::new_initial(run_id.clone());
        p.state = RunState::Running;
        p.stage = IndexingStage::Embedding;
        p.files_done = i;
        publisher.publish(p);
    }

    // Immediately send final terminal state
    let mut terminal = IndexingProgress::new_initial(run_id);
    terminal.state = RunState::Completed;
    terminal.stage = IndexingStage::Storing;
    terminal.files_done = 100_000;
    publisher.publish(terminal);

    let (count, final_state) = tokio::time::timeout(Duration::from_secs(2), handle)
        .await
        .expect("Timeout waiting for receiver")
        .expect("Task join error");

    println!(
        "Burst 100,000 updates: received {} throttled snapshots",
        count
    );
    println!("Final state observed: {:?}", final_state);

    // Throttling must dramatically reduce snapshot flood (from 100,000 to < 100)
    assert!(
        count < 100,
        "100k burst must produce <= 100 throttled snapshots, got {}",
        count
    );
    // Terminal state MUST NEVER be dropped
    assert_eq!(
        final_state,
        Some(RunState::Completed),
        "Final terminal state must be received"
    );
}
