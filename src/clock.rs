//! The clock on the wall, in the time of the place where the computer is.

pub const DAY: u32 = 24 * 60 * 60;

/// Seconds since midnight.
#[cfg(windows)]
pub fn now() -> u32 {
    let t = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
    t.wHour as u32 * 3600 + t.wMinute as u32 * 60 + t.wSecond as u32
}

/// Seconds since midnight.
#[cfg(unix)]
pub fn now() -> u32 {
    let seconds = crate::engine::seconds_now() as libc::time_t;
    let mut t: libc::tm = unsafe { std::mem::zeroed() };
    if unsafe { libc::localtime_r(&seconds, &mut t) }.is_null() {
        return 0;
    }
    (t.tm_hour * 3600 + t.tm_min * 60 + t.tm_sec) as u32
}

/// "20:30" as seconds since midnight.
pub fn read(text: &str) -> Option<u32> {
    let (h, m) = text.split_once(':')?;
    Some(h.parse::<u32>().ok()? * 3600 + m.parse::<u32>().ok()? * 60).filter(|s| *s < DAY)
}

/// Whether it is between these two now. Over midnight too, and the same time twice is the whole day.
pub fn is_between(from: u32, until: u32, now: u32) -> bool {
    if from < until { (from..until).contains(&now) } else { now >= from || now < until }
}

/// How many seconds until the clock says this again, never 0.
pub fn until(then: u32, now: u32) -> u32 {
    (then + DAY - now - 1) % DAY + 1
}

/// A time in seconds since 1970 as the clock here says it: "4:38 PM". For times that are at most a day away.
pub fn written(time: u64) -> String {
    let ahead = time as i64 - crate::engine::seconds_now() as i64;
    let minutes = (now() as i64 + ahead).rem_euclid(DAY as i64) / 60;
    let (h, m) = (minutes / 60, minutes % 60);
    format!("{}:{m:02} {}", (h + 11) % 12 + 1, if h < 12 { "AM" } else { "PM" })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn times_go_over_midnight() {
        let t = |s| read(s).unwrap();
        assert!(is_between(t("20:00"), t("7:00"), t("23:30")) && is_between(t("20:00"), t("7:00"), t("6:59")));
        assert!(!is_between(t("20:00"), t("7:00"), t("7:00")) && is_between(t("20:00"), t("7:00"), t("20:00")));
        assert!(is_between(t("9:00"), t("17:00"), t("12:00")) && !is_between(t("9:00"), t("17:00"), t("8:59")));
        assert_eq!(until(t("7:00"), t("23:00")), 8 * 3600);
        assert_eq!(until(t("7:00"), t("7:00")), DAY);
        assert!(now() < DAY && read("24:00").is_none());
    }
}
