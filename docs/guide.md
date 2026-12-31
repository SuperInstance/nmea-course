# nmea-course guide

## Why the checksum comes first

NMEA 0183 sentences are text. A flipped bit can turn a course into a different course and still look like a sentence. The checksum is an XOR, so it catches any single-bit change in the payload. `nmea-course` refuses the sentence before field parsing when the checksum fails. That refusal is the whole output: `Lifted::Rejected`, with no facts.

`nmea-lift` uses the same checksum rule for GGA, DPT, DBT, and RMC. This crate lifts VTG, HDT, and GLL. The two crates stay separate.

## Field layout

The address is five characters: two talker characters and a three-character sentence id.

`VTG` fields used here:

| Index | Field |
|---|---|
| 0 | course over ground, degrees true |
| 1 | `T` when field 0 is present |
| 4 | speed over ground, knots |
| 5 | `N` when field 4 is present |
| 8 | mode letter, optional |

An empty field 0 emits no `cog_e1deg` fact. An empty field 4 emits no `sog_milliknots` fact. An empty or missing field 8 emits no `vtg_mode` fact. Magnetic course and kilometre-per-hour speed are not lifted.

When field 0 is present, field 1 must be `T`. When field 4 is present, field 5 must be `N`. Mode, when present, must be one of `A`, `D`, `E`, `M`, `N`, `S`, or `P`. `A` is autonomous. `D` is differential. `E` is estimated. `M` is manual. `N` is data not valid. `S` is simulator. `P` is precise. Letter `Q` is malformed.

`HDT` fields used here:

| Index | Field |
|---|---|
| 0 | heading, degrees true |
| 1 | `T` |

The `T` field must be `T`. Heading `274.0` is stored as `2740` tenths of a degree. A second fractional digit is rejected.

`GLL` fields used here:

| Index | Field |
|---|---|
| 0 | latitude `ddmm.mmmm` |
| 1 | `N` or `S` |
| 2 | longitude `dddmm.mmmm` |
| 3 | `E` or `W` |
| 5 | status `A` or `V` |

Status `A` emits position. Status `V` emits `gll_status` and does not invent coordinates. Status other than `A` or `V` is malformed. Latitude rejects `E` or `W`. Longitude rejects `N` or `S`. Latitude past 90 degrees and longitude past 180 degrees are malformed. `9000.000` and `18000.000` stay valid. UTC and the optional GLL mode field are not lifted.

## Integer units

Tenths of a degree keep a one-decimal course or heading exact:

```text
054.7 degrees = 547 tenths
274.0 degrees = 2740 tenths
```

A missing fraction means zeros. A second fractional digit is rejected. Thousandths of a knot keep a three-decimal speed exact:

```text
005.5 knots = 5500 milliknots
```

A fourth decimal in the knot field is rejected. Ten-thousandths of a minute keep the common GLL minute exact:

```text
16.45 minutes = 164500 ten-thousandths
```

A fourth decimal in the minute field is accepted and stored. A fifth decimal is rejected. The stored integers are not converted through `f64`.

## Worked rejection

```text
$GPVTG,054.7,T,034.4,M,005.5,N,010.2,K,A*00
```

The payload `GPVTG,054.7,T,034.4,M,005.5,N,010.2,K,A` has checksum `25`. The lifter returns `BadChecksum { expected: 0x25, found: 0x00 }` and emits no `cog_e1deg` fact. A later query for that course must fail because the fact was never written.

## Composing with nmea-lift and closed-kb

1. Frame or split the log into lines.
2. Pass GGA, DPT, DBT, and RMC lines to `nmea-lift`.
3. Pass VTG, HDT, and GLL lines to `nmea-course`.
4. Concatenate `facts_as_lines` for every accepted sentence.
5. Query `closed-kb`. A missing course is a query gap, not a lift success.

A VTG line given to `nmea-lift` is `UnknownSentence`. A GGA line given to `nmea-course` is `UnknownSentence`. The caller chooses the crate from the sentence id.

The lifter and the query engine stay separate so a checksum failure cannot be mistaken for a failed rule.
