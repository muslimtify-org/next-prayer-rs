---
title: Prayer times in Rust, offline, from the terminal
published: false
description: "Build a next-prayer CLI in Rust with the libmuslim-rs crate: 21 calculation methods, daylight saving from the system zone database, and tests for the countdown after Isha."
tags: rust, cli, tutorial, opensource
cover_image: https://www.muslimtify.org/img/blog/rust-next-prayer.jpg
---

*Meet libmuslim-rs: a safe Rust wrapper around a C prayer-times library. We'll use it to build a next-prayer countdown for the terminal.*


Five times a day, a Muslim wants to know one thing: how long until the next prayer. On a phone there are a hundred apps for that. In a terminal, where a lot of us spend the working day, there's nothing that runs without a network call.

Prayer times don't need a network. They come from the sun's position for a date and a place, and that's a formula. The [prayer time calculation series](https://www.muslimtify.org/blog/prayer-times-part-1-what-the-quran-and-sunnah-say) on this blog walks through it, from the Quran and Sunnah to the final program.

`libmuslim` is that formula as a C library, and it's what calculates the times in Muslimtify. It ships 21 published calculation methods, from Muslim World League and Umm al-Qura to KEMENAG, JAKIM, Diyanet and ISNA, and its times agree with each authority's published timetables to within 1 or 2 minutes. The [`libmuslim-rs`](https://www.muslimtify.org/docs/libmuslim/rust/prayer-times-api/overview) crate wraps it in a safe Rust API.

In this tutorial we'll build `next-prayer`, a small CLI that prints today's five times and counts down to the next one:

```text
$ next-prayer makkah
Makkah, 2026-12-18, kemenag
  Fajr     05:26
  Dhuhr    12:20
  Asr      15:24
  Maghrib  17:45
> Isha     19:04
Isha in 01:05:39
```

It has one dependency, under 170 lines of code and 4 tests.

## What you need

- Rust 1.85 or newer
- A C compiler (gcc or clang on Linux and macOS, MSVC on Windows)

The crate vendors the C sources and compiles them in its build script. There's no system library to install and nothing to link by hand.

## Step 1: create the project

```sh
cargo new next-prayer
cd next-prayer
cargo add libmuslim-rs
```

One naming detail: the package on crates.io is `libmuslim-rs`, but the library it produces is `libmuslim`. `Cargo.toml` names the first, and your `use` lines name the second.

## Step 2: your first prayer times

Here's Jakarta on 12 July 2026, with the Indonesian Ministry of Religious Affairs method:

```rust
use libmuslim::prayertimes::{CalculationMethod, Coordinates, Date, MethodParams, UtcOffset, calculate};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let date = Date::new(2026, 7, 12)?;
    let jakarta = Coordinates::new(-6.2088, 106.8456)?;
    let offset = UtcOffset::from_hours(7.0)?;
    let params = MethodParams::for_method(CalculationMethod::Kemenag)?;

    let times = calculate(date, jakarta, offset, &params)?;
    println!("Fajr {}  Isha {}", times.fajr.format_hm(), times.isha.format_hm());
    Ok(())
}
```

```text
Fajr 04:44  Isha 19:09
```

Every input is checked when you construct it. `Date::new(2026, 2, 30)` returns `Error::InvalidDate`, and a latitude of 91 returns `Error::InvalidCoordinates`. A bad value fails at the line that created it, before it can turn into a wrong prayer time three calls later. The whole API is safe Rust, so you never write `unsafe` yourself.

## Step 3: let the zone database find the offset

Hard-coding `7.0` works for Jakarta, which has no daylight saving. London moves between UTC+0 and UTC+1, and the offset you pass must be the one in force on the date you calculate.

The crate's `timezone` module asks the operating system's zone database for you. Give it an IANA zone name and an instant in Unix seconds:

```rust
use libmuslim::timezone::offset_at;

let offset = offset_at("Europe/London", now)?;   // 1.0 in July, 0.0 in December
```

Each city in the app carries its zone name instead of a number:

```rust
struct City {
    key: &'static str,
    name: &'static str,
    latitude: f64,
    longitude: f64,
    zone: &'static str,
}

const CITIES: &[City] = &[
    City { key: "jakarta", name: "Jakarta", latitude: -6.2088, longitude: 106.8456, zone: "Asia/Jakarta" },
    City { key: "makkah", name: "Makkah", latitude: 21.4225, longitude: 39.8262, zone: "Asia/Riyadh" },
    City { key: "london", name: "London", latitude: 51.5074, longitude: -0.1278, zone: "Europe/London" },
    // Kuala Lumpur, Dubai, Karachi ...
];
```

Now one function turns "this city, right now" into a day of prayer times:

```rust
/// One civil day of prayer times, each as Unix seconds.
struct Day {
    date: Date,
    offset: UtcOffset,
    at: [i64; 5],
}

fn day_of(city: &City, params: &MethodParams, now: i64, days: i64) -> Result<Day, Box<dyn Error>> {
    // The offset of the location at this instant, daylight saving applied.
    let offset = offset_at(city.zone, now)?;
    let local = now + (offset.hours() * 3600.0) as i64;
    let date = Date::from_days_since_unix_epoch(local.div_euclid(86_400) + days)?;
    // Tomorrow may have a different offset, if a clock change falls tonight.
    let offset = offset_at(city.zone, date.days_since_unix_epoch() * 86_400 + 43_200)?;

    let coordinates = Coordinates::new(city.latitude, city.longitude)?;
    let times = calculate(date, coordinates, offset, params)?;
    Ok(Day { date, offset, at: instants(&times, date, offset) })
}
```

Two steps matter here. The calendar date comes from the city's clock, not the machine's: at 23:00 in Jakarta it's already tomorrow in Jakarta, even if your laptop is in London. Then the offset is looked up again at noon on that date, so if a daylight saving change falls overnight, tomorrow gets tomorrow's offset.

## Step 4: from clock times to instants

`calculate` returns each time as decimal hours on the local clock, like `19.134` for the Isha above, which prints as 19:09. To count down, we need instants. Midnight on the local clock, in UTC, plus the time:

```rust
fn instants(times: &PrayerTimes, date: Date, offset: UtcOffset) -> [i64; 5] {
    let midnight_utc = date.days_since_unix_epoch() * 86_400 - (offset.hours() * 3600.0) as i64;
    [times.fajr, times.dhuhr, times.asr, times.maghrib, times.isha]
        .map(|t| midnight_utc + (t.decimal_hours() * 60.0).ceil() as i64 * 60)
}
```

The `ceil` is on purpose. libmuslim's `format_hm()` rounds every time **up** to the whole minute, so a printed time is never earlier than the calculated one. Rounding the instants the same way means the countdown reaches zero at exactly the minute the table shows. Round to the nearest minute instead and your countdown can hit zero a minute before the printed Maghrib.

## Step 5: find the next prayer, even after Isha

The Rust crate stays close to the C API, so there's no `next()` helper. With instants in an array, it's one line:

```rust
/// The index of the next prayer after `now`, or `None` once Isha has passed.
fn next_index(today: &Day, now: i64) -> Option<usize> {
    today.at.iter().position(|&t| t > now)
}
```

`None` means today is over. The next prayer is tomorrow's Fajr, so we calculate tomorrow, which `day_of` already supports:

```rust
let (name, at) = match next_index(&today, now) {
    Some(i) => (NAMES[i], today.at[i]),
    None => ("Fajr tomorrow", day_of(city, &params, now, 1)?.at[0]),
};
```

## Step 6: the command line

The CLI takes a city, an optional `--method` and an optional `--watch`. With three flags, `std::env::args` is enough:

```rust
let mut args = std::env::args().skip(1);
while let Some(arg) = args.next() {
    match arg.as_str() {
        "--method" => {
            let key = args.next().ok_or("--method needs a key, such as mwl or kemenag")?;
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
```

`CalculationMethod::from_str` accepts any of the 21 keys, ignoring case. A typo is an error:

```text
$ next-prayer --method kemnag
next-prayer: unknown calculation method: kemnag
```

That's stricter than the C library, where an unknown name quietly falls back to custom parameters. In a prayer app, a typo that silently changes Fajr is the worst kind of bug, so the binding makes it loud.

The countdown is a loop that rewrites one line with `\r`. Without `--watch` it prints once and exits, which is the right behaviour for a shell prompt or a status bar:

```rust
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
```

## Step 7: test the hard cases

Every function takes `now` as an argument instead of reading the clock. That makes the day after Isha testable at any hour:

```rust
/// 2026-07-12 00:00 UTC, which is 07:00 in Jakarta.
const JULY_12: i64 = 1_783_814_400;

#[test]
fn matches_the_published_quick_start() {
    let day = day_of(jakarta(), &kemenag(), JULY_12, 0).unwrap();
    let shown: Vec<_> = day.at.iter().map(|&t| hhmm(t, day.offset)).collect();
    assert_eq!(shown, ["04:44", "12:01", "15:23", "17:54", "19:09"]);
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
```

```text
$ cargo test
running 4 tests
test tests::dhuhr_is_next_in_the_morning ... ok
test tests::matches_the_published_quick_start ... ok
test tests::london_uses_the_summer_offset ... ok
test tests::after_isha_the_next_prayer_is_tomorrows_fajr ... ok

test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

The first test checks our whole pipeline (zone lookup, date, instants, formatting) against the times in the [crate's quick start](https://www.muslimtify.org/docs/libmuslim/rust/prayer-times-api/quick-start). The real C code runs inside `cargo test`, so there's nothing to mock.

## Going further

**Asr school and precaution minutes.** `MethodParams` has public fields, so you load a preset and change what your community follows:

```rust
let mut params = MethodParams::for_method(CalculationMethod::Karachi)?;
params.asr_school = AsrSchool::Hanafi;
params.ihtiyat_minutes = 2;
```

**Your own method.** `MethodParams::new("My mosque")` starts from defaults, and you set `fajr_angle`, `isha_angle` or `isha_interval_minutes` to match a local timetable.

**High latitudes.** Far north in summer, the sun may never sink far enough for Fajr or Isha. [Part 7 of the series](https://www.muslimtify.org/blog/prayer-times-part-7-the-far-north-the-clock-and-the-whole-program) explains why. The C library falls back to an angle-based rule, and if a time still has no solution, `calculate` returns `Error::NonFiniteResult` instead of a `NaN` in your output.

**A status bar.** Without `--watch`, `next-prayer` prints and exits in milliseconds, so it fits in a Waybar, Polybar or tmux status line. Take the last line, or change the output to JSON.

## Where it runs

I built and tested this on Linux x86_64. The crate compiles anywhere Rust and a C compiler do, and its `timezone` module uses the system zone database on Linux and macOS and the time zone APIs on Windows.

## Try it

```sh
cargo add libmuslim-rs
```

- Crate: [crates.io/crates/libmuslim-rs](https://crates.io/crates/libmuslim-rs)
- Docs: [quick start](https://www.muslimtify.org/docs/libmuslim/rust/prayer-times-api/quick-start) and [API reference](https://www.muslimtify.org/docs/libmuslim/rust/prayer-times-api/api-reference)
- Which method to pick: [calculation methods](https://www.muslimtify.org/docs/calculation-methods)
- Rust bindings: [github.com/muslimtify-org/libmuslim-rs](https://github.com/muslimtify-org/libmuslim-rs)
- The C library and the method research: [github.com/muslimtify-org/libmuslim](https://github.com/muslimtify-org/libmuslim)
- Full source of next-prayer: [github.com/muslimtify-org/next-prayer-rs](https://github.com/muslimtify-org/next-prayer-rs)

If your city's mosque publishes a timetable that disagrees with one of the 21 methods by more than two minutes, open an issue with the timetable. That's the most useful bug report this project can get.
