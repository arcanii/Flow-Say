//! What `--hello` says (the design's `say --hello`): one of a few
//! greetings from Flow, chosen at random once a run, so the check after
//! it hears the same one each time, and one of them going by the part of
//! the day on the local clock ("Good afternoon, Mika. I am Flow."). The
//! user's word of 2026-11-23, hearing "Hello from Flow, <name>": it
//! "sounds odd"; "Hello <name>, I am Flow. Let's Terminal together", or
//! the period of day, and "a few greetings and randomize".

use std::hash::{BuildHasher, RandomState};

use crate::people::People;

/// How many greetings there are to choose from.
pub const GREETINGS: usize = 4;

/// The part of the day an hour of the local clock is in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Daytime {
    Morning,
    Afternoon,
    Evening,
    Night,
}

impl Daytime {
    /// The part of the day `hour` (0 to 23) is in: morning from 5,
    /// afternoon from noon, evening from 6, and night from 11 until 5.
    pub fn at(hour: u32) -> Self {
        match hour {
            5..=11 => Self::Morning,
            12..=17 => Self::Afternoon,
            18..=22 => Self::Evening,
            _ => Self::Night,
        }
    }
}

/// The greeting chosen for a run: which one, and the part of the day
/// where the clock could be read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Hello {
    which: usize,
    daytime: Option<Daytime>,
}

impl Hello {
    /// One chosen now, at random, by the local clock.
    pub fn now() -> Self {
        Self::picked(RandomState::new().hash_one("hello"), hour_now())
    }

    /// The one `pick` (any number) chooses, at `hour` of the local clock.
    fn picked(pick: u64, hour: Option<u32>) -> Self {
        Self { which: (pick % GREETINGS as u64) as usize, daytime: hour.map(Daytime::at) }
    }

    /// What's said to the person now, or to nobody where nobody's set:
    /// the clock's greeting ("Good morning, Mika. I am Flow.", "Hello,
    /// Mika. Up late? I am Flow." at night, plain "Hello" without a
    /// clock), or one of the others, each saying it's Flow.
    pub fn says(&self, people: &People) -> String {
        let name = people.now().map(|now| now.name.as_str());
        let to = |words: &str| match name {
            Some(name) => format!("{words}, {name}."),
            None => format!("{words}."),
        };
        match self.which {
            0 => match self.daytime {
                Some(Daytime::Morning) => format!("{} I am Flow.", to("Good morning")),
                Some(Daytime::Afternoon) => format!("{} I am Flow.", to("Good afternoon")),
                Some(Daytime::Evening) => format!("{} I am Flow.", to("Good evening")),
                Some(Daytime::Night) => format!("{} Up late? I am Flow.", to("Hello")),
                None => format!("{} I am Flow.", to("Hello")),
            },
            1 => format!("{} I am Flow. Let's terminal together.", to("Hello")),
            2 => format!("{} I am Flow. What shall we make today?", to("Hi")),
            _ => format!("{} I am Flow, and I'm glad you're here.", to("Welcome")),
        }
    }
}

/// The local clock's hour, 0 to 23, where it can be read.
#[cfg(unix)]
fn hour_now() -> Option<u32> {
    // SAFETY: time with a null pointer only returns the time, and
    // localtime_r only writes the tm it's handed, returning null where it
    // can't.
    let now = unsafe { libc::time(std::ptr::null_mut()) };
    let mut tm: libc::tm = unsafe { std::mem::zeroed() };
    let made = unsafe { libc::localtime_r(&now, &mut tm) };
    if made.is_null() {
        None
    } else {
        u32::try_from(tm.tm_hour).ok()
    }
}

/// The local clock's hour, 0 to 23, from kernel32's GetLocalTime.
#[cfg(windows)]
fn hour_now() -> Option<u32> {
    // SYSTEMTIME as Windows fills it; only the hour is read.
    #[repr(C)]
    #[derive(Default)]
    #[allow(dead_code)]
    struct SystemTime {
        year: u16,
        month: u16,
        day_of_week: u16,
        day: u16,
        hour: u16,
        minute: u16,
        second: u16,
        milliseconds: u16,
    }
    #[link(name = "kernel32")]
    extern "system" {
        fn GetLocalTime(time: *mut SystemTime);
    }
    let mut time = SystemTime::default();
    // SAFETY: GetLocalTime only writes the SYSTEMTIME it's handed.
    unsafe { GetLocalTime(&mut time) };
    Some(u32::from(time.hour))
}

/// Elsewhere there's no clock to read, and the clock's greeting is a
/// plain hello.
#[cfg(not(any(unix, windows)))]
fn hour_now() -> Option<u32> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_part_of_the_day_turns_at_five_noon_six_and_eleven() {
        let parts: Vec<Daytime> = (0..24).map(Daytime::at).collect();
        use Daytime::*;
        assert_eq!(parts[..5], [Night; 5]);
        assert_eq!(parts[5..12], [Morning; 7]);
        assert_eq!(parts[12..18], [Afternoon; 6]);
        assert_eq!(parts[18..23], [Evening; 5]);
        assert_eq!(parts[23], Night);
    }

    #[test]
    fn the_clocks_greeting_says_the_part_of_the_day_and_hello_without_a_clock() {
        let mut people = People::default();
        people.choose("Mika", None, None, None);
        let said = |hour| Hello::picked(0, hour).says(&people);
        assert_eq!(said(Some(9)), "Good morning, Mika. I am Flow.");
        assert_eq!(said(Some(14)), "Good afternoon, Mika. I am Flow.");
        assert_eq!(said(Some(20)), "Good evening, Mika. I am Flow.");
        assert_eq!(said(Some(2)), "Hello, Mika. Up late? I am Flow.");
        assert_eq!(said(None), "Hello, Mika. I am Flow.");
    }

    #[test]
    fn each_greeting_says_its_flow_and_the_name_once_or_no_name_with_nobody_set() {
        let mut people = People::default();
        let nobody: Vec<String> = (0..GREETINGS as u64).map(|pick| Hello::picked(pick, Some(14)).says(&people)).collect();
        assert_eq!(nobody, ["Good afternoon. I am Flow.", "Hello. I am Flow. Let's terminal together.", "Hi. I am Flow. What shall we make today?", "Welcome. I am Flow, and I'm glad you're here."]);
        people.choose("Mika", None, None, None);
        for pick in 0..GREETINGS as u64 {
            let said = Hello::picked(pick, Some(14)).says(&people);
            assert_eq!(said.matches("Mika").count(), 1, "{said}");
            assert!(said.contains("I am Flow"), "{said}");
            assert_eq!(said.replace(", Mika.", "."), nobody[pick as usize]);
        }
    }

    #[test]
    fn a_pick_of_any_size_chooses_one_of_the_greetings_and_keeps_it() {
        let people = People::default();
        assert_eq!(Hello::picked(u64::MAX, None), Hello::picked(u64::MAX % GREETINGS as u64, None));
        assert_eq!(Hello::picked(GREETINGS as u64 + 1, Some(9)).says(&people), Hello::picked(1, Some(9)).says(&people));
        let chosen = Hello::now();
        assert!(chosen.which < GREETINGS);
        assert_eq!(chosen.says(&people), chosen.says(&people));
    }

    #[test]
    fn the_local_clock_reads_an_hour_of_the_day() {
        let hour = hour_now().expect("the clock");
        assert!(hour < 24, "{hour}");
    }
}
