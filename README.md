# nmea-course

[Source](https://github.com/SuperInstance/nmea-course) · [API docs](https://docs.rs/nmea-course) · [crates.io](https://crates.io/crates/nmea-course)

`nmea-course` turns NMEA 0183 VTG, HDT, and GLL sentences into ground facts. A fact is a predicate, integer or atom arguments, a source id, and the original sentence. The crate checks the checksum before it emits anything. A rejected sentence produces no facts.

This is a lifter. It does not open a serial port, answer queries, or store facts in a database. `nmea-lift` stays the crate for GGA, DPT, DBT, and RMC.

## Install

```sh
cargo add nmea-course
```

Library name: `nmea_course`.

## Level 1 — lift one sentence

```rust
use nmea_course::{lift_sentence, Lifted};

let line = "$GPVTG,054.7,T,034.4,M,005.5,N,010.2,K,A*25";
match lift_sentence("nmea1", line) {
    Lifted::Facts(facts) => {
        for fact in facts {
            println!("{} {:?}", fact.pred, fact.args);
        }
    }
    Lifted::Rejected(reason) => println!("rejected: {reason:?}"),
}
```

The checksum is the XOR of every byte between `$` and `*`, written as two hex digits. `*25` is the checksum of that VTG example. Change one payload byte and the sentence is rejected.

## Level 2 — lift a log

`lift_log` reads lines. Empty lines are skipped. Accepted sentences receive ids `nmea1`, `nmea2`, and so on, in acceptance order. A rejected line keeps its 1-based line number and does not consume an id.

```rust
use nmea_course::{lift_log, Lifted};

let log = "$HEHDT,274.0,T*2E\n$HEHDT,274.0,T*00\n";
for (line_no, lifted) in lift_log(log) {
    match lifted {
        Lifted::Facts(facts) => println!("line {line_no}: {} facts", facts.len()),
        Lifted::Rejected(reason) => println!("line {line_no}: {reason:?}"),
    }
}
```

## Level 3 — hand facts to a query engine

`facts_as_lines` writes each fact as a clause that `closed-kb` can parse:

```text
sentence('nmea1', 'vtg', 'GP').
lifted_from('nmea1', '$GPVTG,...*25').
cog_e1deg('nmea1', 547).
sog_milliknots('nmea1', 5500).
vtg_mode('nmea1', 'A').
```

Atoms are single-quoted. A quote inside an atom is doubled. Integers stay integers. The query engine is a separate crate. This crate only produces the text.

## What each sentence becomes

| Sentence | Facts | Units |
|---|---|---|
| `VTG` | `sentence`, `lifted_from`, and `cog_e1deg`, `sog_milliknots`, and `vtg_mode` when those fields are present | tenths of a degree; milliknots; mode atom |
| `HDT` | `sentence`, `heading_e1deg`, `lifted_from` | tenths of a degree |
| `GLL` with status `A` | `sentence`, `gll_status`, `lifted_from`, `lat_e4min`, `lon_e4min` | status atom `A`; signed ten-thousandths of a minute |
| `GLL` with status `V` | `sentence`, `gll_status`, `lifted_from` | status atom `V` |

Course `054.7` degrees is `547` tenths of a degree. Speed `005.5` knots is `5500` milliknots. Heading `274.0` degrees is `2740` tenths of a degree. Latitude `4916.45` means 49 degrees and 16.45 minutes. The stored value is `49 * 60 * 10000 + 164500 = 29564500`. Longitude `12311.12,W` is `-(123 * 60 * 10000 + 111200) = -73911200`. Latitude hemisphere must be `N` or `S`. Longitude hemisphere must be `E` or `W`. South and west are negative. Latitude stops at 90 degrees. Longitude stops at 180 degrees.

An empty VTG course, knot, or mode field emits no fact for that field. A present true-course field requires unit `T`. A present knot field requires unit `N`. Magnetic course and kilometre-per-hour fields are not lifted.

VTG mode, when present, must be one of `A`, `D`, `E`, `M`, `N`, `S`, or `P`. Those letters are the NMEA 0183 v2.3 set plus the v4.10 precise letter `P`. Any other letter is malformed.

HDT requires unit `T`. Heading uses tenths of a degree, so further digits round to the nearest tenth: `274.07` is stored as `2741`. Heading stops at 360.0 degrees, the same cap `nmea-lift` uses for RMC course.

GLL status `V` emits `gll_status` and does not invent coordinates. Status other than `A` or `V` is malformed. GLL reuses the same hemisphere and degree checks as `nmea-lift`.

Any two-letter talker is accepted. The sentence id is the last three characters of the five-character address, so `GPVTG` and `GNVTG` both work.

## Rejections

| `Reject` | Meaning |
|---|---|
| `MissingDollar` | the line does not start with `$` |
| `MissingChecksum` | there is no `*hh` field |
| `BadChecksum { expected, found }` | the XOR does not match |
| `UnknownSentence` | the id is not `VTG`, `HDT`, or `GLL` |
| `Malformed` | a required field is missing, non-numeric, or out of range |

A malformed sentence with a good checksum is still rejected. Minutes of 60 or more are out of range. Latitude past 90 degrees and longitude past 180 degrees are out of range. `9000.000,N` and `18000.000,E` stay valid. A latitude hemisphere other than `N` or `S`, or a longitude hemisphere other than `E` or `W`, is malformed. Digits past the stored unit round to the nearest unit, half up: a tenth of a degree, a thousandth of a knot, a ten-thousandth of a minute of position. `lifted_from` keeps the digits as sent.

## Level 4 — what a successful lift does not prove

A good checksum shows that the bytes between `$` and `*` match the two hex digits. It does not show that the sensor is correct, that the talker is the device you meant, or that a later query interpreted the units correctly. `lifted_from` preserves the sentence so a later check can compare the facts with the source line. A lifted VTG course is not a heading. HDT is heading true. The two integers stay separate.

The battle tests lift one good VTG, one good HDT, one GLL status `A`, one GLL status `V`, reject a bad checksum, reject latitude past 90 degrees, reject an unknown sentence, keep ids stable across a rejected line, and check empty VTG fields, the mode set, HDT unit `T`, coordinate limits, and lowercase checksum digits.

## For agents

1. Call `lift_sentence` or `lift_log`. Do not invent facts for a `Rejected` result.
2. Keep `source_id` and `sentence` with every fact you forward.
3. Treat units as integers. Do not convert `cog_e1deg` or `lat_e4min` through floating point if a later check needs the same integer.
4. Pass `facts_as_lines` to a query engine only after you have dropped rejected lines.
5. Read [docs/guide.md](docs/guide.md) for the field layout and [docs/agents.md](docs/agents.md) for the call contract.

## Related crates

- [`nmea-lines`](https://crates.io/crates/nmea-lines): frames bytes into sentences first
- [`nmea-lift`](https://crates.io/crates/nmea-lift): lifts GGA, DPT, DBT and RMC
- [`nmea-mwv`](https://crates.io/crates/nmea-mwv): lifts MWV wind
- [`nmea-void`](https://crates.io/crates/nmea-void): names a GLL status `V` as VOID
- [`nmea-quantity`](https://crates.io/crates/nmea-quantity): gives a lifted integer its scale and unit
- [`closed-kb`](https://crates.io/crates/closed-kb): answers questions over the facts

## License

MIT OR Apache-2.0.
