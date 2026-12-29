//! A timer, a stopwatch and alarms. They only reckon: what time it is, they
//! are told, as the time since 1970. So they are right again after the
//! computer slept.

use std::time::Duration;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Run {
    #[default]
    Ready,
    Runs {
        until: Duration,
    },
    Rests {
        left: Duration,
    },
}

/// Counts down to nothing.
#[derive(Clone, Debug, Default)]
pub struct Timer {
    length: Duration,
    run: Run,
}

impl Timer {
    pub fn new(length: Duration) -> Self {
        Self {
            length,
            run: Run::Ready,
        }
    }

    /// What it was set to.
    pub fn length(&self) -> Duration {
        self.length
    }

    pub fn left(&self, now: Duration) -> Duration {
        match self.run {
            Run::Ready => self.length,
            Run::Runs { until } => until.saturating_sub(now),
            Run::Rests { left } => left,
        }
    }

    pub fn is_running(&self) -> bool {
        matches!(self.run, Run::Runs { .. })
    }

    /// Whether it can be set to another length.
    pub fn is_ready(&self) -> bool {
        self.run == Run::Ready
    }

    pub fn start(&mut self, now: Duration) {
        let left = self.left(now);
        if !self.is_running() && !left.is_zero() {
            self.run = Run::Runs { until: now + left };
        }
    }

    pub fn pause(&mut self, now: Duration) {
        if self.is_running() {
            let left = self.left(now);
            self.run = Run::Rests { left };
        }
    }

    pub fn reset(&mut self) {
        self.run = Run::Ready;
    }

    /// Whether it has come to its end. It says so once, and is ready again.
    pub fn is_over(&mut self, now: Duration) -> bool {
        let is_over = self.is_running() && self.left(now).is_zero();
        if is_over {
            self.reset();
        }
        is_over
    }
}

#[derive(Clone, Debug, Default)]
pub struct Stopwatch {
    /// Before it was last started.
    before: Duration,
    since: Option<Duration>,
    /// What it showed at the end of each lap.
    laps: Vec<Duration>,
}

impl Stopwatch {
    pub fn total(&self, now: Duration) -> Duration {
        self.before
            + self
                .since
                .map_or(Duration::ZERO, |at| now.saturating_sub(at))
    }

    pub fn is_running(&self) -> bool {
        self.since.is_some()
    }

    pub fn start(&mut self, now: Duration) {
        self.since.get_or_insert(now);
    }

    pub fn pause(&mut self, now: Duration) {
        self.before = self.total(now);
        self.since = None;
    }

    pub fn reset(&mut self) {
        *self = Self::default();
    }

    pub fn lap(&mut self, now: Duration) {
        self.laps.push(self.total(now));
    }

    /// How long each lap took, and what it showed at the end of it.
    pub fn laps(
        &self,
    ) -> impl DoubleEndedIterator<Item = (Duration, Duration)> + ExactSizeIterator {
        self.laps.iter().enumerate().map(|(at, end)| {
            let before = at.checked_sub(1).map_or(Duration::ZERO, |at| self.laps[at]);
            (*end - before, *end)
        })
    }
}

/// Rings once, the next time that it is this late.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Alarm {
    pub hour: u8,
    pub minute: u8,
    /// When it rings, as [`local_time`](crate::blk::local_time) writes it.
    /// `None` while it is off.
    pub due: Option<String>,
}

impl Alarm {
    /// It is on, for the next time it is that late.
    pub fn new(hour: u8, minute: u8, now: &str) -> Self {
        let mut alarm = Self {
            hour: hour.min(23),
            minute: minute.min(59),
            due: None,
        };
        alarm.switch(true, now);
        alarm
    }

    pub fn switch(&mut self, is_on: bool, now: &str) {
        self.due = is_on.then(|| {
            let day = now.get(..10).unwrap_or_default();
            let at = |day: &str| format!("{day}T{}:00", self.time());
            let today = at(day);
            if *today > *now {
                today
            } else {
                at(&day_after(day))
            }
        });
    }

    /// `07:05`
    pub fn time(&self) -> String {
        format!("{:02}:{:02}", self.hour, self.minute)
    }

    /// Whether its time has come. It says so once, and is off then.
    pub fn is_over(&mut self, now: &str) -> bool {
        // Times written like this are in order when their letters are.
        let is_over = self.due.as_deref().is_some_and(|due| due <= now);
        if is_over {
            self.due = None;
        }
        is_over
    }
}

/// The day after `2026-12-31` is `2027-01-01`.
fn day_after(day: &str) -> String {
    let mut parts = day.splitn(3, '-').map(|part| part.parse().unwrap_or(1));
    let mut next = || parts.next().unwrap_or(1);
    let (mut year, mut month, mut day): (u32, u32, u32) = (next(), next(), next());
    let is_leap = year.is_multiple_of(4) && (!year.is_multiple_of(100) || year.is_multiple_of(400));
    let days = match month {
        2 if is_leap => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    };
    day += 1;
    if day > days {
        (day, month) = (1, month + 1);
    }
    if month > 12 {
        (month, year) = (1, year + 1);
    }
    format!("{year:04}-{month:02}-{day:02}")
}

/// `05:09`, and `1:05:09` from an hour on.
pub fn written(time: Duration) -> String {
    let seconds = time.as_secs();
    let (hours, minutes, seconds) = (seconds / 3600, seconds / 60 % 60, seconds % 60);
    if hours > 0 {
        format!("{hours}:{minutes:02}:{seconds:02}")
    } else {
        format!("{minutes:02}:{seconds:02}")
    }
}

/// What is left, with a second that has begun as a whole one: it shows
/// nothing only when it is over.
pub fn left_written(left: Duration) -> String {
    written(Duration::from_millis(
        left.as_millis().div_ceil(1000) as u64 * 1000,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    const fn s(seconds: u64) -> Duration {
        Duration::from_secs(seconds)
    }

    #[test]
    fn a_timer_counts_down_rests_and_ends_once() {
        let mut timer = Timer::new(s(300));
        assert!(timer.is_ready());
        timer.start(s(1000));
        assert_eq!(timer.left(s(1100)), s(200));
        timer.start(s(1100));
        assert_eq!(timer.left(s(1100)), s(200));
        timer.pause(s(1100));
        assert_eq!(timer.left(s(9000)), s(200));
        assert!(!timer.is_over(s(9000)));
        timer.start(s(9000));
        assert!(!timer.is_over(s(9199)));
        // The computer slept, and woke long after.
        assert!(timer.is_over(s(20_000)));
        assert!(!timer.is_over(s(20_001)));
        assert!(timer.is_ready());
        assert_eq!(timer.left(s(20_001)), s(300));
        let mut nothing = Timer::default();
        nothing.start(s(5));
        assert!(nothing.is_ready());
    }

    #[test]
    fn a_stopwatch_counts_only_while_it_runs() {
        let mut watch = Stopwatch::default();
        watch.start(s(10));
        watch.lap(s(15));
        watch.pause(s(20));
        assert_eq!(watch.total(s(500)), s(10));
        watch.start(s(100));
        watch.lap(s(107));
        assert_eq!(watch.total(s(110)), s(20));
        let laps: Vec<_> = watch.laps().collect();
        assert_eq!(laps, [(s(5), s(5)), (s(12), s(17))]);
        watch.reset();
        assert!(!watch.is_running());
        assert_eq!(watch.total(s(200)), s(0));
        assert_eq!(watch.laps().len(), 0);
    }

    #[test]
    fn an_alarm_rings_the_next_time_it_is_that_late() {
        let now = "2026-12-31T15:30:20";
        let due = |hour, minute| Alarm::new(hour, minute, now).due.unwrap();
        assert_eq!(due(18, 5), "2026-12-31T18:05:00");
        assert_eq!(due(7, 0), "2027-01-01T07:00:00");
        // This minute has begun already.
        assert_eq!(due(15, 30), "2027-01-01T15:30:00");
        let mut alarm = Alarm::new(18, 5, now);
        assert!(!alarm.is_over("2026-12-31T18:04:59"));
        assert!(alarm.is_over("2026-12-31T18:05:00"));
        assert!(!alarm.is_over("2026-12-31T18:05:01"));
        assert_eq!(alarm.due, None);
        assert_eq!(alarm.time(), "18:05");
    }

    #[test]
    fn months_end_when_they_do() {
        assert_eq!(day_after("2026-12-29"), "2026-12-30");
        assert_eq!(day_after("2026-04-30"), "2026-05-01");
        assert_eq!(day_after("2027-02-28"), "2027-03-01");
        assert_eq!(day_after("2028-02-28"), "2028-02-29");
        assert_eq!(day_after("2028-02-29"), "2028-03-01");
    }

    #[test]
    fn times_are_written_as_on_a_clock() {
        assert_eq!(written(s(0)), "00:00");
        assert_eq!(written(s(309)), "05:09");
        assert_eq!(written(s(3909)), "1:05:09");
        assert_eq!(left_written(Duration::from_millis(1)), "00:01");
        assert_eq!(left_written(Duration::from_millis(59_100)), "01:00");
        assert_eq!(left_written(s(0)), "00:00");
    }
}
