# nmea-course agent contract

## Call

- `lift_sentence(source_id, line) -> Lifted`
- `lift_log(text) -> Vec<(line_number, Lifted)>`
- `facts_as_lines(facts) -> String`
- `xor_checksum(payload) -> u8` where `payload` excludes `$` and `*hh`
- `VTG_MODE_LETTERS` is `ADEMNSP`

## Success

`Lifted::Facts` is a non-empty vector. Every fact has the same `source_id` and the same original `sentence`. Predicates are only `sentence`, `lifted_from`, `cog_e1deg`, `sog_milliknots`, `vtg_mode`, `heading_e1deg`, `gll_status`, `lat_e4min`, and `lon_e4min`.

## Failure

`Lifted::Rejected` means emit nothing for that line. Record the line number and the `Reject` value. Do not retry by stripping the checksum.

## Invariants

- A rejected line does not consume a `nmeaN` id.
- Integers are the stored values. Do not round-trip them through `f64` before a later equality check.
- `facts_as_lines` quotes every atom.
- Latitude hemisphere is `N` or `S`. Longitude hemisphere is `E` or `W`. Any other letter is `Malformed`.
- Latitude absolute value stops at 90 degrees. Longitude absolute value stops at 180 degrees.
- Course, heading, and VTG speed extra fractional digits are `Malformed`.
- An empty VTG course, knot, or mode field emits no fact for that field.
- A present VTG true-course field requires unit `T`. A present VTG knot field requires unit `N`.
- VTG mode, when present, is one of `A`, `D`, `E`, `M`, `N`, `S`, or `P`.
- HDT unit must be `T`. Heading is tenths of a degree.
- GLL status `V` emits `gll_status` and no coordinates.
- GLL status must be `A` or `V`.
- Unknown sentence ids, including `GGA`, `DPT`, `DBT`, and `RMC`, are `UnknownSentence`.

## Does not prove

A good checksum does not prove that the sensor is correct or that the talker is the intended device. A lifted VTG course is not a heading. GLL status `V` does not by itself become VOID.

## Out of scope

Serial I/O, framing, GGA, DPT, DBT, RMC, AIS, Quilt storage, query answering, surface-depth arithmetic, and endpoint generation. Those jobs belong to the caller or to `nmea-lift` and `nmea-lines`.
