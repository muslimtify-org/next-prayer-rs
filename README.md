# next-prayer (Rust)

This repository is an example project. It is the finished code for the tutorial **[Prayer times in Rust, offline, from the terminal](https://www.muslimtify.org/blog/prayer-times-in-rust-offline-with-libmuslim)**, which builds it step by step with the [`libmuslim-rs`](https://crates.io/crates/libmuslim-rs) crate. Read the tutorial first if you want to know why the code is written the way it is.

The same tutorial is on [Medium](https://medium.com/@rizkirakasiwi09/prayer-times-in-rust-offline-from-the-terminal-76a95da65398) and [dev.to](https://dev.to/rizukirr/prayer-times-in-rust-offline-from-the-terminal-1kei).

`next-prayer` prints today's prayer times and counts down to the next prayer:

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

## Run it

You need Rust and a C compiler, because the crate compiles the libmuslim C sources at build time.

```sh
cargo run                            # Jakarta, KEMENAG
cargo run -- london --method mwl     # another city and method
cargo run -- dubai --watch           # live countdown, Ctrl+C to stop
cargo test
```

Cities: jakarta, kuala-lumpur, makkah, dubai, karachi, london. Methods: any key from the [method table](https://www.muslimtify.org/docs/libmuslim/rust/prayer-times-api/api-reference#calculationmethod), such as mwl, makkah, isna or kemenag.

All the code is in `src/main.rs`. The tests at the bottom check the times against the published quick start, the rollover to tomorrow's Fajr after Isha, and London's summer offset.
