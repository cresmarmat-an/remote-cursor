use std::time::Duration;

/*
    How long a held key waits before repeating, and the gap between repeats. Windows
    keeps both as small indexes in its keyboard settings; these turn them into times the
    same way the keyboard control panel describes them.
*/
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RepeatTiming {
    pub delay: Duration,
    pub interval: Duration,
}

// Index 0 is a quarter second and each step adds another, up to one second at 3.
const DELAY_STEP_MS: u64 = 250;
const MAX_DELAY_INDEX: u32 = 3;
// Index 0 is about 2.5 repeats a second and 31 about 30.
const MAX_SPEED_INDEX: u32 = 31;
const SLOWEST_PER_SECOND: f64 = 2.5;
const FASTEST_PER_SECOND: f64 = 30.0;

impl RepeatTiming {
    // The Windows defaults: one step of delay and the fastest speed.
    pub const DEFAULT: RepeatTiming = RepeatTiming {
        delay: Duration::from_millis(500),
        interval: Duration::from_micros(33_334),
    };

    // Turns SPI_GETKEYBOARDDELAY and SPI_GETKEYBOARDSPEED values into times, clamping odd ones.
    pub fn from_indexes(delay_index: u32, speed_index: u32) -> RepeatTiming {
        let delay_steps = u64::from(delay_index.min(MAX_DELAY_INDEX)) + 1;
        let speed = f64::from(speed_index.min(MAX_SPEED_INDEX)) / f64::from(MAX_SPEED_INDEX);
        let per_second = SLOWEST_PER_SECOND + speed * (FASTEST_PER_SECOND - SLOWEST_PER_SECOND);
        RepeatTiming {
            delay: Duration::from_millis(delay_steps * DELAY_STEP_MS),
            interval: Duration::from_secs_f64(1.0 / per_second),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn indexes_map_to_the_control_panel_range() {
        let slowest = RepeatTiming::from_indexes(3, 0);
        assert_eq!(slowest.delay, Duration::from_millis(1000));
        assert_eq!(slowest.interval, Duration::from_millis(400));
        let fastest = RepeatTiming::from_indexes(0, 31);
        assert_eq!(fastest.delay, Duration::from_millis(250));
        assert_eq!(fastest.interval.as_micros(), 33_333);
    }

    #[test]
    fn out_of_range_indexes_are_clamped() {
        assert_eq!(
            RepeatTiming::from_indexes(9, 99),
            RepeatTiming::from_indexes(3, 31)
        );
    }
}
