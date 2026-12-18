//! next-prayer: today's prayer times and a countdown to the next one.
//!
//!     next-prayer [CITY] [--method KEY] [--watch]

use std::error::Error;
use std::io::Write;
use std::str::FromStr;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use libmuslim::prayertimes::{
    CalculationMethod, Coordinates, Date, MethodParams, PrayerTimes, UtcOffset, calculate,
};
use libmuslim::timezone::offset_at;

struct City {
    key: &'static str,
    name: &'static str,
    latitude: f64,
    longitude: f64,
    zone: &'static str,
}

#[rustfmt::skip]
const CITIES: &[City] = &[
    City { key: "jakarta", name: "Jakarta", latitude: -6.2088, longitude: 106.8456, zone: "Asia/Jakarta" },
    City { key: "kuala-lumpur", name: "Kuala Lumpur", latitude: 3.1390, longitude: 101.6869, zone: "Asia/Kuala_Lumpur" },
    City { key: "makkah", name: "Makkah", latitude: 21.4225, longitude: 39.8262, zone: "Asia/Riyadh" },
    City { key: "dubai", name: "Dubai", latitude: 25.2048, longitude: 55.2708, zone: "Asia/Dubai" },
    City { key: "karachi", name: "Karachi", latitude: 24.8607, longitude: 67.0011, zone: "Asia/Karachi" },
    City { key: "london", name: "London", latitude: 51.5074, longitude: -0.1278, zone: "Europe/London" },
];

const NAMES: [&str; 5] = ["Fajr", "Dhuhr", "Asr", "Maghrib", "Isha"];

/// One civil day of prayer times, each as Unix seconds.
struct Day {
    date: Date,
    offset: UtcOffset,
    at: [i64; 5],
}

/// The prayer times of the civil day that contains `now` in `city`.
/// `days` moves to a later day: 1 is tomorrow.
fn day_of(city: &City, params: &MethodParams, now: i64, days: i64) -> Result<Day, Box<dyn Error>> {
    // The offset of the location at this instant, daylight saving applied.
    let offset = offset_at(city.zone, now)?;
    let local = now + (offset.hours() * 3600.0) as i64;
    let date = Date::from_days_since_unix_epoch(local.div_euclid(86_400) + days)?;
    // Tomorrow may have a different offset, if a clock change falls tonight.
    let offset = offset_at(city.zone, date.days_since_unix_epoch() * 86_400 + 43_200)?;

    let coordinates = Coordinates::new(city.latitude, city.longitude)?;
    let times = calculate(date, coordinates, offset, params)?;
    Ok(Day {
        date,
        offset,
        at: instants(&times, date, offset),
    })
}

/// Converts local decimal hours to Unix seconds. Each time is rounded up to
/// the minute, the same as `format_hm()`, so the countdown ends at the
/// minute the table shows.
fn instants(times: &PrayerTimes, date: Date, offset: UtcOffset) -> [i64; 5] {
    let midnight_utc = date.days_since_unix_epoch() * 86_400 - (offset.hours() * 3600.0) as i64;
    [
        times.fajr,
        times.dhuhr,
        times.asr,
        times.maghrib,
        times.isha,
    ]
    .map(|t| midnight_utc + (t.decimal_hours() * 60.0).ceil() as i64 * 60)
}

/// The index of the next prayer in `today` after `now`, or `None` once Isha
/// has passed and the next prayer is tomorrow's Fajr.
fn next_index(today: &Day, now: i64) -> Option<usize> {
    today.at.iter().position(|&t| t > now)
}

fn hhmm(instant: i64, offset: UtcOffset) -> String {
    let local = (instant + (offset.hours() * 3600.0) as i64).rem_euclid(86_400);
    format!("{:02}:{:02}", local / 3600, local / 60 % 60)
}

fn countdown(seconds: i64) -> String {
    format!(
        "{:02}:{:02}:{:02}",
        seconds / 3600,
        seconds / 60 % 60,
        seconds % 60
    )
}

fn unix_now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64)
}

fn main() {
    if let Err(e) = run() {
        eprintln!("next-prayer: {e}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), Box<dyn Error>> {
    let mut city = &CITIES[0];
    let mut method = CalculationMethod::Kemenag;
    let mut watch = false;

    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--method" => {
                let key = args
                    .next()
                    .ok_or("--method needs a key, such as mwl or kemenag")?;
                method = CalculationMethod::from_str(&key)?;
            }
            "--watch" => watch = true,
            key => {
                city = CITIES.iter().find(|c| c.key == key).ok_or_else(|| {
                    let keys: Vec<_> = CITIES.iter().map(|c| c.key).collect();
                    format!("unknown city {key:?}, try one of: {}", keys.join(", "))
                })?;
            }
        }
    }
    let params = MethodParams::for_method(method)?;

    let now = unix_now();
    let today = day_of(city, &params, now, 0)?;
    let d = today.date;
    println!(
        "{}, {}-{:02}-{:02}, {}",
        city.name,
        d.year(),
        d.month(),
        d.day(),
        method.as_str()
    );

    let next = next_index(&today, now);
    for (i, name) in NAMES.iter().enumerate() {
        let marker = if Some(i) == next { ">" } else { " " };
        println!("{marker} {name:<8} {}", hhmm(today.at[i], today.offset));
    }

    let (name, at) = match next {
        Some(i) => (NAMES[i], today.at[i]),
        None => ("Fajr tomorrow", day_of(city, &params, now, 1)?.at[0]),
    };
    loop {
        let left = (at - unix_now()).max(0);
        print!("\r{name} in {}", countdown(left));
        std::io::stdout().flush()?;
        if !watch || left == 0 {
            println!();
            return Ok(());
        }
        std::thread::sleep(Duration::from_secs(1));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn jakarta() -> &'static City {
        &CITIES[0]
    }

    fn kemenag() -> MethodParams {
        MethodParams::for_method(CalculationMethod::Kemenag).unwrap()
    }

    /// 2026-07-12 00:00 UTC, which is 07:00 in Jakarta.
    const JULY_12: i64 = 1_783_814_400;

    #[test]
    fn matches_the_published_quick_start() {
        let day = day_of(jakarta(), &kemenag(), JULY_12, 0).unwrap();
        let shown: Vec<_> = day.at.iter().map(|&t| hhmm(t, day.offset)).collect();
        assert_eq!(shown, ["04:44", "12:01", "15:23", "17:54", "19:09"]);
    }

    #[test]
    fn dhuhr_is_next_in_the_morning() {
        let day = day_of(jakarta(), &kemenag(), JULY_12, 0).unwrap();
        assert_eq!(next_index(&day, JULY_12), Some(1));
    }

    #[test]
    fn after_isha_the_next_prayer_is_tomorrows_fajr() {
        // 16:00 UTC is 23:00 in Jakarta, after Isha.
        let late = JULY_12 + 16 * 3600;
        let today = day_of(jakarta(), &kemenag(), late, 0).unwrap();
        assert_eq!(next_index(&today, late), None);

        let tomorrow = day_of(jakarta(), &kemenag(), late, 1).unwrap();
        assert_eq!((tomorrow.date.month(), tomorrow.date.day()), (7, 13));
        let wait = tomorrow.at[0] - late;
        assert!((5 * 3600..6 * 3600).contains(&wait), "{}", countdown(wait));
    }

    #[test]
    fn london_uses_the_summer_offset() {
        let day = day_of(&CITIES[5], &kemenag(), JULY_12, 0).unwrap();
        assert_eq!(day.offset.hours(), 1.0);
    }
}
