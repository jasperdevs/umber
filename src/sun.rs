//! When the sun rises and sets where the computer is. Umber works that out by itself and asks nobody on the internet.
use crate::clock::DAY;
use serde::{Deserialize, Serialize};

/// Roughly where the computer is, to a tenth of a degree. That is about 10 km, and a minute of the sun.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Place {
    pub north: f64,
    pub east: f64,
    /// The time zone it was in then. In another one it has moved.
    pub zone: String,
    /// The system was asked. Until then, and if it doesn't say, this is the main city of the time zone.
    pub asked: bool,
    pub exact: bool,
}

/// The time zone, as the system calls it.
#[cfg(windows)]
pub fn zone() -> String {
    use windows::Win32::System::Time::{DYNAMIC_TIME_ZONE_INFORMATION, GetDynamicTimeZoneInformation};
    let mut t = DYNAMIC_TIME_ZONE_INFORMATION::default();
    unsafe { GetDynamicTimeZoneInformation(&mut t) };
    let n = t.TimeZoneKeyName.iter().position(|c| *c == 0).unwrap_or(t.TimeZoneKeyName.len());
    String::from_utf16_lossy(&t.TimeZoneKeyName[..n])
}

/// The time zone, as the system calls it.
#[cfg(unix)]
pub fn zone() -> String {
    let link = std::fs::canonicalize("/etc/localtime").unwrap_or_default().to_string_lossy().into_owned();
    match link.split_once("zoneinfo/") {
        Some((_, name)) => name.trim_start_matches("posix/").to_string(),
        None => std::fs::read_to_string("/etc/timezone").unwrap_or_default().trim().to_string(),
    }
}

impl Place {
    pub fn of_zone(zone: &str) -> Option<Place> {
        let line = include_str!("../assets/zones.txt").lines().find(|l| l.split('\t').next() == Some(zone))?;
        let mut parts = line.split('\t').skip(1).map(|n| n.parse::<f64>().ok());
        Some(Place { north: parts.next()??, east: parts.next()??, zone: zone.into(), asked: false, exact: false })
    }

    /// Asks the system where it is. This can take some seconds, and the person can say no in the settings of Windows.
    pub fn ask(&mut self) {
        self.asked = true;
        #[cfg(windows)]
        {
            let (send, receive) = std::sync::mpsc::channel();
            std::thread::spawn(move || send.send(located()));
            if let Ok(Ok((north, east))) = receive.recv_timeout(std::time::Duration::from_secs(20)) {
                let round = |n: f64| (n * 10.0).round() / 10.0;
                (self.north, self.east, self.exact) = (round(north), round(east), true);
            }
        }
    }

    /// How high the sun is at this time, in degrees. Good to a minute or so for this century.
    fn height(&self, time: u64) -> f64 {
        let d = (time as f64 - 946_728_000.0) / 86400.0;
        let g = (357.529 + 0.985_600_28 * d).to_radians();
        let l = (280.459 + 0.985_647_36 * d + 1.915 * g.sin() + 0.02 * (2.0 * g).sin()).to_radians();
        let tilt = (23.439 - 0.000_000_36 * d).to_radians();
        let up = (tilt.sin() * l.sin()).asin();
        let right = (tilt.cos() * l.sin()).atan2(l.cos());
        let turn = (280.460_62 + 360.985_647_37 * d + self.east).to_radians() - right;
        let north = self.north.to_radians();
        (north.sin() * up.sin() + north.cos() * up.cos() * turn.cos()).asin().to_degrees()
    }

    /// Between sunset and sunrise. The air bends the light, so the sun is seen until it is a little under the horizon.
    pub fn is_dark(&self, time: u64) -> bool {
        self.height(time) < -0.833
    }

    /// The next time after this one when it gets dark or light, if that happens within a day. Near the poles it may not.
    fn change(&self, time: u64) -> Option<u64> {
        const STEP: u64 = 600;
        let now = self.is_dark(time);
        let after = (1..=DAY as u64 / STEP + 1).map(|i| time + i * STEP).find(|t| self.is_dark(*t) != now)?;
        let (mut from, mut to) = (after - STEP, after);
        while to - from > 1 {
            let middle = (from + to) / 2;
            if self.is_dark(middle) == now { from = middle } else { to = middle }
        }
        Some(to)
    }

    /// Seconds until it gets dark or light. Without that, a day until the next look.
    pub fn changes_in(&self, time: u64) -> u64 {
        self.change(time).map_or(DAY as u64, |t| t - time)
    }

    /// The next sunset and the next sunrise.
    pub fn next(&self, time: u64) -> Option<(u64, u64)> {
        let first = self.change(time)?;
        let second = self.change(first)?;
        Some(if self.is_dark(time) { (second, first) } else { (first, second) })
    }
}

#[cfg(windows)]
fn located() -> windows::core::Result<(f64, f64)> {
    use windows::{
        Devices::Geolocation::Geolocator,
        Foundation::TimeSpan,
        Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx},
    };
    let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
    let seconds = |n: i64| TimeSpan { Duration: n * 10_000_000 };
    let at = Geolocator::new()?.GetGeopositionAsyncWithAgeAndTimeout(seconds(DAY as i64), seconds(15))?.join()?;
    let p = at.Coordinate()?.Point()?.Position()?;
    Ok((p.Latitude, p.Longitude))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(north: f64, east: f64) -> Place {
        Place { north, east, zone: String::new(), asked: true, exact: true }
    }

    /// Two times are at most this many minutes apart.
    fn near(a: u64, b: u64, minutes: u64) -> bool {
        a.abs_diff(b) <= minutes * 60
    }

    #[test]
    fn known_sunsets_and_sunrises() {
        // Greenwich on the equinox of 2024, 20 March: up at 6:03 and down at 18:14 UTC.
        let midnight = 1_710_892_800;
        let (set, rise) = at(51.5, 0.0).next(midnight).unwrap();
        assert!(near(rise, midnight + 6 * 3600 + 3 * 60, 3) && near(set, midnight + 18 * 3600 + 14 * 60, 3));
        // New York on 21 June 2024: down at 20:31 and up at 5:25, four hours behind UTC.
        let noon = 1_718_985_600;
        let (set, rise) = at(40.7, -74.0).next(noon).unwrap();
        assert!(near(set, noon + 8 * 3600 + 31 * 60, 3) && near(rise, noon + 17 * 3600 + 25 * 60, 3));
    }

    #[test]
    fn dark_and_light_take_turns_everywhere() {
        let time = 1_718_985_600;
        for p in [at(40.7, -74.0), at(-33.9, 151.2), at(0.0, 179.9), at(35.7, 139.7)] {
            let next = time + p.changes_in(time);
            assert!(p.is_dark(next) != p.is_dark(time) && p.is_dark(next - 1) == p.is_dark(time));
        }
        // The north of Norway has no night in June.
        assert!(!at(69.6, 18.9).is_dark(time) && at(69.6, 18.9).next(time).is_none() && at(69.6, 18.9).changes_in(time) == DAY as u64);
    }

    #[test]
    fn time_zones_have_a_place() {
        for name in ["Eastern Standard Time", "America/New_York", "US/Eastern", "Europe/Amsterdam", "Asia/Kolkata", "Tokyo Standard Time"] {
            assert!(Place::of_zone(name).is_some(), "{name}");
        }
        assert!(Place::of_zone("Nowhere").is_none());
    }
}
