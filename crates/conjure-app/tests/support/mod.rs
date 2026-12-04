#[allow(dead_code)]
pub struct FrameTimer {
    first_frame_at: std::sync::Mutex<Option<std::time::Instant>>,
}

#[allow(dead_code)]
impl FrameTimer {
    pub const fn new() -> Self {
        Self {
            first_frame_at: std::sync::Mutex::new(None),
        }
    }

    pub fn reset(&self) {
        *self
            .first_frame_at
            .lock()
            .unwrap_or_else(|p| p.into_inner()) = None;
    }

    pub fn mark_frame_at(&self, now: std::time::Instant) {
        let mut guard = self
            .first_frame_at
            .lock()
            .unwrap_or_else(|p| p.into_inner());
        if guard.is_none() {
            *guard = Some(now);
        }
    }

    pub fn mark_frame(&self) {
        self.mark_frame_at(std::time::Instant::now());
    }

    pub fn elapsed_since_first_frame(
        &self,
        now: std::time::Instant,
    ) -> Option<std::time::Duration> {
        self.first_frame_at
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .map(|first| now.saturating_duration_since(first))
    }
}

#[allow(dead_code)]
pub fn check_frame_loop_bound(
    elapsed: Option<std::time::Duration>,
    bound: std::time::Duration,
) -> Result<(), String> {
    match elapsed {
        Some(d) if d < bound => Ok(()),
        Some(d) => Err(format!(
            "the headless frame loop took {d:?}, over the {} s bound",
            bound.as_secs()
        )),
        None => Err("no polled frame recorded".to_string()),
    }
}
