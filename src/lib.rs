//! Lift NMEA 0183 VTG, HDT, and GLL sentences into ground facts.
//!
//! The checksum is required. A rejected sentence yields no facts.
//! Course and heading are integer tenths of a degree. Speed is integer
//! thousandths of a knot. Latitude and longitude are signed ten-thousandths
//! of a minute.
//!
//! ```
//! use nmea_course::{lift_sentence, Arg, Lifted};
//!
//! let line = "$GPVTG,054.7,T,034.4,M,005.5,N,010.2,K,A*25";
//! match lift_sentence("nmea1", line) {
//!     Lifted::Facts(facts) => {
//!         let course = facts.iter().find(|fact| fact.pred == "cog_e1deg").unwrap();
//!         assert_eq!(course.args[1], Arg::Int(547));
//!     }
//!     Lifted::Rejected(reason) => panic!("{reason:?}"),
//! }
//! ```

#![forbid(unsafe_code)]

/// One ground fact, written so another crate can parse the text form.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fact {
    pub pred: String,
    pub args: Vec<Arg>,
    pub source_id: String,
    pub sentence: String,
}

/// Fact argument. Integers stay integers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Arg {
    Atom(String),
    Int(i64),
}

/// Why a sentence produced no facts.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Reject {
    MissingDollar,
    MissingChecksum,
    BadChecksum { expected: u8, found: u8 },
    UnknownSentence(String),
    Malformed(String),
}

/// Result of lifting one line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Lifted {
    Facts(Vec<Fact>),
    Rejected(Reject),
}

/// VTG mode letters accepted by this crate.
///
/// NMEA 0183 v2.3 names `A`, `D`, `E`, `M`, `S`, and `N`. Version 4.10 adds
/// `P`. Any other letter is malformed. An empty mode field emits no fact.
pub const VTG_MODE_LETTERS: &str = "ADEMNSP";

/// Lift every non-empty line. Ids are `nmea1`, `nmea2`, ... in acceptance order.
/// Rejected lines keep their line number and do not consume an id.
pub fn lift_log(text: &str) -> Vec<(usize, Lifted)> {
    let mut next = 1usize;
    let mut out = Vec::new();
    for (index, line) in text.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let id = format!("nmea{next}");
        let lifted = lift_sentence(&id, line);
        if matches!(lifted, Lifted::Facts(_)) {
            next += 1;
        }
        out.push((index + 1, lifted));
    }
    out
}

/// Lift one sentence. `source_id` is copied onto every fact.
pub fn lift_sentence(source_id: &str, line: &str) -> Lifted {
    let line = line.trim();
    let Some(body) = line.strip_prefix('$') else {
        return Lifted::Rejected(Reject::MissingDollar);
    };
    let Some((payload, checksum_text)) = body.split_once('*') else {
        return Lifted::Rejected(Reject::MissingChecksum);
    };
    if checksum_text.len() != 2 || payload.contains('*') {
        return Lifted::Rejected(Reject::Malformed("checksum field".into()));
    }
    let Ok(found) = u8::from_str_radix(checksum_text, 16) else {
        return Lifted::Rejected(Reject::Malformed("checksum digits".into()));
    };
    let expected = xor_checksum(payload);
    if expected != found {
        return Lifted::Rejected(Reject::BadChecksum { expected, found });
    }
    let mut fields = payload.split(',');
    let Some(address) = fields.next() else {
        return Lifted::Rejected(Reject::Malformed("empty address".into()));
    };
    if address.len() != 5 || !address.bytes().all(|b| b.is_ascii_alphanumeric()) {
        return Lifted::Rejected(Reject::Malformed("address".into()));
    }
    let talker = &address[..2];
    let sentence = &address[2..];
    let fields: Vec<&str> = fields.collect();
    let parsed = match sentence {
        "VTG" => parse_vtg(source_id, line, talker, &fields),
        "HDT" => parse_hdt(source_id, line, talker, &fields),
        "GLL" => parse_gll(source_id, line, talker, &fields),
        other => return Lifted::Rejected(Reject::UnknownSentence(other.to_string())),
    };
    match parsed {
        Ok(facts) => Lifted::Facts(facts),
        Err(reason) => Lifted::Rejected(Reject::Malformed(reason)),
    }
}

/// XOR of the payload bytes. The payload excludes `$` and `*hh`.
pub fn xor_checksum(payload: &str) -> u8 {
    payload.bytes().fold(0u8, |acc, byte| acc ^ byte)
}

/// Render facts as lines ending in `.` so a fact file can be loaded elsewhere.
pub fn facts_as_lines(facts: &[Fact]) -> String {
    let mut out = String::new();
    for fact in facts {
        out.push_str(&fact.pred);
        out.push('(');
        for (i, arg) in fact.args.iter().enumerate() {
            if i > 0 {
                out.push_str(", ");
            }
            match arg {
                Arg::Atom(text) => {
                    out.push('\'');
                    out.push_str(&text.replace('\'', "''"));
                    out.push('\'');
                }
                Arg::Int(value) => out.push_str(&value.to_string()),
            }
        }
        out.push_str(").\n");
    }
    out
}

fn fact(pred: &str, args: Vec<Arg>, source_id: &str, sentence: &str) -> Fact {
    Fact {
        pred: pred.to_string(),
        args,
        source_id: source_id.to_string(),
        sentence: sentence.to_string(),
    }
}

fn atom(text: &str) -> Arg {
    Arg::Atom(text.to_string())
}

fn field<'a>(fields: &'a [&str], index: usize) -> &'a str {
    fields.get(index).copied().unwrap_or("")
}

fn parse_vtg(
    source_id: &str,
    line: &str,
    talker: &str,
    fields: &[&str],
) -> Result<Vec<Fact>, String> {
    let mut facts = vec![
        fact(
            "sentence",
            vec![atom(source_id), atom("vtg"), atom(talker)],
            source_id,
            line,
        ),
        fact(
            "lifted_from",
            vec![atom(source_id), atom(line)],
            source_id,
            line,
        ),
    ];
    let course = field(fields, 0);
    if !course.is_empty() {
        if field(fields, 1) != "T" {
            return Err("VTG true course unit".into());
        }
        let tenths = parse_course_e1deg(course, "VTG course")?;
        facts.push(fact(
            "cog_e1deg",
            vec![atom(source_id), Arg::Int(tenths)],
            source_id,
            line,
        ));
    }
    let knots = field(fields, 4);
    if !knots.is_empty() {
        if field(fields, 5) != "N" {
            return Err("VTG knot unit".into());
        }
        let milliknots = parse_decimal_scaled(knots, 3).map_err(|_| "VTG speed".to_string())?;
        facts.push(fact(
            "sog_milliknots",
            vec![atom(source_id), Arg::Int(milliknots)],
            source_id,
            line,
        ));
    }
    let mode = field(fields, 8);
    if !mode.is_empty() {
        if mode.len() != 1 || !VTG_MODE_LETTERS.contains(mode) {
            return Err("VTG mode".into());
        }
        facts.push(fact(
            "vtg_mode",
            vec![atom(source_id), atom(mode)],
            source_id,
            line,
        ));
    }
    Ok(facts)
}

fn parse_hdt(
    source_id: &str,
    line: &str,
    talker: &str,
    fields: &[&str],
) -> Result<Vec<Fact>, String> {
    if fields.len() < 2 || fields[0].is_empty() {
        return Err("HDT heading missing".into());
    }
    if fields[1] != "T" {
        return Err("HDT unit".into());
    }
    let tenths = parse_course_e1deg(fields[0], "HDT heading")?;
    Ok(vec![
        fact(
            "sentence",
            vec![atom(source_id), atom("hdt"), atom(talker)],
            source_id,
            line,
        ),
        fact(
            "heading_e1deg",
            vec![atom(source_id), Arg::Int(tenths)],
            source_id,
            line,
        ),
        fact(
            "lifted_from",
            vec![atom(source_id), atom(line)],
            source_id,
            line,
        ),
    ])
}

fn parse_gll(
    source_id: &str,
    line: &str,
    talker: &str,
    fields: &[&str],
) -> Result<Vec<Fact>, String> {
    if fields.len() < 6 || fields[5].is_empty() {
        return Err("GLL status missing".into());
    }
    let status = fields[5];
    if status != "A" && status != "V" {
        return Err("GLL status".into());
    }
    let mut facts = vec![
        fact(
            "sentence",
            vec![atom(source_id), atom("gll"), atom(talker)],
            source_id,
            line,
        ),
        fact(
            "gll_status",
            vec![atom(source_id), atom(status)],
            source_id,
            line,
        ),
        fact(
            "lifted_from",
            vec![atom(source_id), atom(line)],
            source_id,
            line,
        ),
    ];
    if status == "V" {
        return Ok(facts);
    }
    let lat = parse_coord(fields[0], fields[1], 2, "latitude", "N", "S")?;
    let lon = parse_coord(fields[2], fields[3], 3, "longitude", "E", "W")?;
    facts.push(fact(
        "lat_e4min",
        vec![atom(source_id), Arg::Int(lat)],
        source_id,
        line,
    ));
    facts.push(fact(
        "lon_e4min",
        vec![atom(source_id), Arg::Int(lon)],
        source_id,
        line,
    ));
    Ok(facts)
}

/// Parse `ddmm.mmmm` or `dddmm.mmmm` into signed ten-thousandths of a minute.
/// Latitude accepts `N`/`S`. Longitude accepts `E`/`W`.
/// Latitude stops at 90 degrees. Longitude stops at 180 degrees.
fn parse_coord(
    value: &str,
    hemi: &str,
    degree_digits: usize,
    name: &str,
    positive: &str,
    negative: &str,
) -> Result<i64, String> {
    if value.len() < degree_digits + 2 {
        return Err(format!("{name} too short"));
    }
    // `get`, not `split_at`: a multi-byte character here must be a refusal, not a panic.
    let (Some(deg_text), Some(min_text)) = (value.get(..degree_digits), value.get(degree_digits..))
    else {
        return Err(format!("{name} degrees"));
    };
    if !deg_text.bytes().all(|b| b.is_ascii_digit()) {
        return Err(format!("{name} degrees"));
    }
    let degrees: i64 = deg_text.parse().map_err(|_| format!("{name} degrees"))?;
    let minutes_e4 = parse_decimal_scaled(min_text, 4).map_err(|_| format!("{name} minutes"))?;
    // Judge the digits as sent: 59.99999 is in range and rounds to 60.0000, 60.0 is not.
    let whole_minutes = min_text.split('.').next().unwrap_or("");
    if minutes_e4 > 60 * 10_000 || whole_minutes.parse::<i64>().map_or(true, |m| m >= 60) {
        return Err(format!("{name} minutes out of range"));
    }
    let abs_e4min = degrees * 60 * 10_000 + minutes_e4;
    let max_e4min = if name == "latitude" {
        90 * 60 * 10_000
    } else {
        180 * 60 * 10_000
    };
    if abs_e4min > max_e4min {
        return Err(format!("{name} degrees out of range"));
    }
    let sign = if hemi == positive {
        1
    } else if hemi == negative {
        -1
    } else {
        return Err(format!("{name} hemisphere"));
    };
    Ok(sign * abs_e4min)
}

fn parse_course_e1deg(text: &str, name: &str) -> Result<i64, String> {
    let tenths = parse_decimal_scaled(text, 1).map_err(|_| name.to_string())?;
    if tenths > 3600 {
        return Err(format!("{name} out of range"));
    }
    Ok(tenths)
}

/// Parse a non-negative decimal into an integer scaled by 10^scale.
/// Digits past the scale round to the nearest unit, half up. Missing fraction means zeros.
fn parse_decimal_scaled(text: &str, scale: u32) -> Result<i64, ()> {
    if text.is_empty() || text.starts_with('-') {
        return Err(());
    }
    let (whole, frac) = match text.split_once('.') {
        Some((whole, frac)) => (whole, frac),
        None => (text, ""),
    };
    if whole.is_empty() || !whole.bytes().all(|b| b.is_ascii_digit()) {
        return Err(());
    }
    if !frac.bytes().all(|b| b.is_ascii_digit()) {
        return Err(());
    }
    let (frac, rest) = frac.split_at(frac.len().min(scale as usize));
    let round_up = i64::from(rest.bytes().next().is_some_and(|b| b >= b'5'));
    let mut value: i64 = whole.parse().map_err(|_| ())?;
    let mut frac_value: i64 = if frac.is_empty() {
        0
    } else {
        frac.parse().map_err(|_| ())?
    };
    for _ in frac.len() as u32..scale {
        frac_value *= 10;
    }
    for _ in 0..scale {
        value = value.checked_mul(10).ok_or(())?;
    }
    value
        .checked_add(frac_value)
        .and_then(|v| v.checked_add(round_up))
        .ok_or(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn published_vtg_checksum_matches() {
        let line = "$GPVTG,054.7,T,034.4,M,005.5,N,010.2,K,A*25";
        match lift_sentence("nmea1", line) {
            Lifted::Facts(facts) => {
                let course = facts.iter().find(|f| f.pred == "cog_e1deg").unwrap();
                assert_eq!(course.args[1], Arg::Int(547));
                let speed = facts.iter().find(|f| f.pred == "sog_milliknots").unwrap();
                assert_eq!(speed.args[1], Arg::Int(5500));
                assert!(facts
                    .iter()
                    .all(|f| f.source_id == "nmea1" && f.sentence == line));
            }
            other => panic!("expected facts, got {other:?}"),
        }
    }

    #[test]
    fn bad_checksum_emits_no_facts() {
        let line = "$GPVTG,054.7,T,034.4,M,005.5,N,010.2,K,A*00";
        match lift_sentence("nmea1", line) {
            Lifted::Rejected(Reject::BadChecksum { expected, found }) => {
                assert_eq!(found, 0);
                assert_ne!(expected, 0);
            }
            other => panic!("expected checksum rejection, got {other:?}"),
        }
    }

    #[test]
    fn hdt_heading_is_tenths_of_a_degree() {
        let line = "$HEHDT,274.0,T*2E";
        match lift_sentence("nmea2", line) {
            Lifted::Facts(facts) => {
                let heading = facts.iter().find(|f| f.pred == "heading_e1deg").unwrap();
                assert_eq!(heading.args[1], Arg::Int(2740));
            }
            other => panic!("expected facts, got {other:?}"),
        }
    }
}
