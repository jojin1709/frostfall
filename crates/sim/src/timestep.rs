//! Fixed-timestep accumulator: turns a measured `dt` into whole simulation steps.

/// Accumulates real time and yields whole fixed steps.
#[derive(Clone, Debug)]
pub struct FixedTimestep {
    pub step: f32,
    acc: f32,
    max_steps: u32,
}

impl FixedTimestep {
    pub fn new(hz: f32, max_steps: u32) -> Self {
        Self {
            step: 1.0 / hz,
            acc: 0.0,
            max_steps,
        }
    }

    /// How many fixed steps to run for this frame (capped at `max_steps` so a
    /// stall never causes a spiral of death).
    pub fn advance(&mut self, dt: f32) -> u32 {
        self.acc = (self.acc + dt.max(0.0)).min(self.step * self.max_steps as f32);
        let mut steps = 0;
        while self.acc >= self.step && steps < self.max_steps {
            self.acc -= self.step;
            steps += 1;
        }
        steps
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accumulates_fractional_frames() {
        let mut ts = FixedTimestep::new(30.0, 4);
        assert_eq!(ts.advance(1.0 / 30.0), 1);
        assert_eq!(ts.advance(0.5 / 30.0), 0);
        assert_eq!(ts.advance(0.5 / 30.0), 1);
    }

    #[test]
    fn caps_catch_up_and_ignores_negative_dt() {
        let mut ts = FixedTimestep::new(30.0, 4);
        assert_eq!(ts.advance(10.0), 4);
        assert_eq!(ts.advance(-1.0), 0);
    }
}
