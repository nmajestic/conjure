mod support;

use std::time::{Duration, Instant};
use support::{FrameTimer, check_frame_loop_bound};

#[test]
fn frame_timer_excludes_gpu_init_and_rejects_stalled_loop() {
    let bound = Duration::from_secs(10);

    // AC-1: 12 s GPU init before first frame + 3 s frame loop passes the 10 s bound.
    let timer = FrameTimer::new();
    let t0 = Instant::now();
    let first_frame = t0 + Duration::from_secs(12);
    timer.mark_frame_at(first_frame);
    let end_ok = first_frame + Duration::from_secs(3);
    let elapsed_ok = timer.elapsed_since_first_frame(end_ok);
    assert_eq!(elapsed_ok, Some(Duration::from_secs(3)));
    assert_eq!(check_frame_loop_bound(elapsed_ok, bound), Ok(()));

    // AC-2: 11 s frame loop after first frame fails with an actionable message containing duration and "10 s".
    let end_stalled = first_frame + Duration::from_secs(11);
    let elapsed_stalled = timer.elapsed_since_first_frame(end_stalled);
    assert_eq!(elapsed_stalled, Some(Duration::from_secs(11)));
    let err = check_frame_loop_bound(elapsed_stalled, bound).unwrap_err();
    assert!(
        err.contains("11") && err.contains("10 s"),
        "expected error to mention elapsed duration (11s) and bound (10 s), got: {err}"
    );
}

#[test]
fn frame_timer_resets_between_consecutive_runs() {
    let bound = Duration::from_secs(10);
    let timer = FrameTimer::new();
    let t0 = Instant::now();

    // First run records a frame at t0.
    timer.mark_frame_at(t0);
    assert!(timer.elapsed_since_first_frame(t0).is_some());

    // Reset clears the recorded timestamp before the next run.
    timer.reset();
    assert_eq!(
        timer.elapsed_since_first_frame(t0 + Duration::from_secs(20)),
        None
    );

    // Second run records a new first frame at t0 + 20s; 2s later elapsed is 2s and passes.
    let second_first_frame = t0 + Duration::from_secs(20);
    timer.mark_frame_at(second_first_frame);
    let elapsed = timer.elapsed_since_first_frame(t0 + Duration::from_secs(22));
    assert_eq!(elapsed, Some(Duration::from_secs(2)));
    assert_eq!(check_frame_loop_bound(elapsed, bound), Ok(()));
}
