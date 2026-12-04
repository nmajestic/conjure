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
        todo!()
    }

    pub fn mark_frame_at(&self, _now: std::time::Instant) {
        todo!()
    }

    pub fn mark_frame(&self) {
        todo!()
    }

    pub fn elapsed_since_first_frame(
        &self,
        _now: std::time::Instant,
    ) -> Option<std::time::Duration> {
        todo!()
    }
}

#[allow(dead_code)]
pub fn check_frame_loop_bound(
    _elapsed: Option<std::time::Duration>,
    _bound: std::time::Duration,
) -> Result<(), String> {
    todo!()
}
