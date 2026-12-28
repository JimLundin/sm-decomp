use std::time::{Duration, Instant};

pub struct Measured<T> {
    pub result: T,
    pub duration: Duration,
}

pub fn measured<T>(run: impl FnOnce() -> T) -> Measured<T> {
    let started = Instant::now();
    let result = run();
    Measured {
        result,
        duration: started.elapsed(),
    }
}
