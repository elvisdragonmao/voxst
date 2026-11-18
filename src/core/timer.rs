use std::time::Instant;

pub struct Timer {
    start: Instant,
    last: Instant,
    delta: f64,
}

impl Timer {
    pub fn new() -> Self {
        let start = Instant::now();
        Self {
            start,
            last: start,
            delta: 0.0,
        }
    }

    pub fn update(&mut self) {
        let curr = Instant::now();
        self.delta = (curr - self.last).as_secs_f64();
        self.last = curr;
    }

    pub fn time(&self) -> f64 {
        self.start.elapsed().as_secs_f64()
    }

    pub fn delta(&self) -> f64 {
        self.delta
    }
}

impl Default for Timer {
    fn default() -> Self {
        Self::new()
    }
}
