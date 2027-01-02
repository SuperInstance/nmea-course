use nmea_course::{facts_as_lines, lift_log, lift_sentence, xor_checksum, Arg, Lifted, Reject};

fn sentence(payload: &str) -> String {
    format!("${payload}*{:02X}", xor_checksum(payload))
}

fn int_pred(facts: &[nmea_course::Fact], pred: &str) -> i64 {
    match facts.iter().find(|f| f.pred == pred).map(|f| &f.args[1]) {
        Some(Arg::Int(value)) => *value,
        other => panic!("{pred}: {other:?}"),
    }
}

fn atom_pred<'a>(facts: &'a [nmea_course::Fact], pred: &str) -> &'a str {
    match facts.iter().find(|f| f.pred == pred).map(|f| &f.args[1]) {
        Some(Arg::Atom(value)) => value,
        other => panic!("{pred}: {other:?}"),
    }
}

fn assert_source(facts: &[nmea_course::Fact], source_id: &str, line: &str) {
    assert!(facts
        .iter()
        .all(|f| f.source_id == source_id && f.sentence == line));
}

fn assert_malformed_no_facts(line: &str) {
    match lift_sentence("nmea1", line) {
        Lifted::Rejected(Reject::Malformed(_)) => {}
        other => panic!("expected Malformed for {line}, got {other:?}"),
    }
}

#[test]
fn good_vtg_stores_course_tenths_and_speed_milliknots() {
    let line = sentence("GPVTG,054.7,T,034.4,M,005.5,N,010.2,K,A");
    assert_eq!(line, "$GPVTG,054.7,T,034.4,M,005.5,N,010.2,K,A*25");
    match lift_sentence("nmea1", &line) {
        Lifted::Facts(facts) => {
            assert_eq!(atom_pred(&facts, "sentence"), "vtg");
            assert_eq!(int_pred(&facts, "cog_e1deg"), 547);
            assert_eq!(int_pred(&facts, "sog_milliknots"), 5500);
            assert_eq!(atom_pred(&facts, "vtg_mode"), "A");
            assert_source(&facts, "nmea1", &line);
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn good_hdt_stores_heading_tenths() {
    let line = sentence("HEHDT,274.0,T");
    assert_eq!(line, "$HEHDT,274.0,T*2E");
    match lift_sentence("nmea1", &line) {
        Lifted::Facts(facts) => {
            assert_eq!(atom_pred(&facts, "sentence"), "hdt");
            assert_eq!(int_pred(&facts, "heading_e1deg"), 2740);
            assert_source(&facts, "nmea1", &line);
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn good_gll_status_a_stores_signed_coordinates() {
    let line = sentence("GPGLL,4916.45,N,12311.12,W,225444,A");
    assert_eq!(line, "$GPGLL,4916.45,N,12311.12,W,225444,A*31");
    match lift_sentence("nmea1", &line) {
        Lifted::Facts(facts) => {
            assert_eq!(atom_pred(&facts, "gll_status"), "A");
            // 49 deg + 16.45 min = 49*60*10000 + 164500
            assert_eq!(int_pred(&facts, "lat_e4min"), 49 * 60 * 10_000 + 164_500);
            // west: -(123 deg + 11.12 min)
            assert_eq!(
                int_pred(&facts, "lon_e4min"),
                -(123 * 60 * 10_000 + 111_200)
            );
            assert_source(&facts, "nmea1", &line);
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn gll_status_v_emits_status_and_no_coordinates() {
    let line = sentence("GPGLL,,,,,,V");
    match lift_sentence("nmea1", &line) {
        Lifted::Facts(facts) => {
            assert_eq!(atom_pred(&facts, "gll_status"), "V");
            assert!(facts.iter().all(|f| f.pred != "lat_e4min"));
            assert!(facts.iter().all(|f| f.pred != "lon_e4min"));
            assert_source(&facts, "nmea1", &line);
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn bad_checksum_emits_no_facts() {
    match lift_sentence("nmea1", "$GPVTG,054.7,T,034.4,M,005.5,N,010.2,K,A*00") {
        Lifted::Rejected(Reject::BadChecksum { expected, found }) => {
            assert_eq!(expected, 0x25);
            assert_eq!(found, 0x00);
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn missing_checksum_emits_no_facts() {
    match lift_sentence("nmea1", "$HEHDT,274.0,T") {
        Lifted::Rejected(Reject::MissingChecksum) => {}
        other => panic!("{other:?}"),
    }
}

#[test]
fn latitude_past_ninety_emits_no_facts() {
    assert_malformed_no_facts(&sentence("GPGLL,9000.001,N,12311.12,W,225444,A"));
    assert_malformed_no_facts(&sentence("GPGLL,9907.038,N,12311.12,W,225444,A"));
}

#[test]
fn unknown_sentence_is_rejected() {
    match lift_sentence(
        "nmea1",
        "$GPGGA,123519,4807.038,N,01131.000,E,1,08,0.9,545.4,M,46.9,M,,*47",
    ) {
        Lifted::Rejected(Reject::UnknownSentence(id)) => assert_eq!(id, "GGA"),
        other => panic!("{other:?}"),
    }
    match lift_sentence("nmea1", &sentence("SDDPT,1.50,0.0")) {
        Lifted::Rejected(Reject::UnknownSentence(id)) => assert_eq!(id, "DPT"),
        other => panic!("{other:?}"),
    }
}

#[test]
fn empty_vtg_fields_emit_no_fact_for_that_field() {
    let line = sentence("GPVTG,,T,,M,,N,,K,");
    match lift_sentence("nmea1", &line) {
        Lifted::Facts(facts) => {
            assert!(facts.iter().all(|f| f.pred != "cog_e1deg"));
            assert!(facts.iter().all(|f| f.pred != "sog_milliknots"));
            assert!(facts.iter().all(|f| f.pred != "vtg_mode"));
            assert!(facts.iter().any(|f| f.pred == "sentence"));
            assert_source(&facts, "nmea1", &line);
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn vtg_mode_outside_the_documented_set_is_rejected() {
    assert_malformed_no_facts(&sentence("GPVTG,054.7,T,034.4,M,005.5,N,010.2,K,Q"));
    for letter in ["A", "D", "E", "M", "N", "S", "P"] {
        let payload = format!("GPVTG,054.7,T,034.4,M,005.5,N,010.2,K,{letter}");
        match lift_sentence("nmea1", &sentence(&payload)) {
            Lifted::Facts(facts) => assert_eq!(atom_pred(&facts, "vtg_mode"), letter),
            other => panic!("{letter}: {other:?}"),
        }
    }
}

#[test]
fn hdt_requires_t_and_a_heading() {
    assert_malformed_no_facts(&sentence("HEHDT,274.0,M"));
    assert_malformed_no_facts(&sentence("HEHDT,,T"));
}

#[test]
fn gll_reuses_hemisphere_and_degree_limits() {
    let pole = sentence("GPGLL,9000.000,N,18000.000,E,225444,A");
    match lift_sentence("nmea1", &pole) {
        Lifted::Facts(facts) => {
            assert_eq!(int_pred(&facts, "lat_e4min"), 90 * 60 * 10_000);
            assert_eq!(int_pred(&facts, "lon_e4min"), 180 * 60 * 10_000);
        }
        other => panic!("{other:?}"),
    }
    assert_malformed_no_facts(&sentence("GPGLL,4916.45,E,12311.12,W,225444,A"));
    assert_malformed_no_facts(&sentence("GPGLL,4916.45,N,18000.001,E,225444,A"));
    assert_malformed_no_facts(&sentence("GPGLL,4916.45,N,12311.12,W,225444,Q"));
}

#[test]
fn talker_may_vary() {
    let line = sentence("GNVTG,054.7,T,034.4,M,005.5,N,010.2,K,A");
    match lift_sentence("nmea1", &line) {
        Lifted::Facts(facts) => {
            let sentence_fact = facts.iter().find(|f| f.pred == "sentence").unwrap();
            assert_eq!(sentence_fact.args[2], Arg::Atom("GN".into()));
            assert_eq!(int_pred(&facts, "cog_e1deg"), 547);
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn facts_as_lines_quotes_atoms() {
    let line = sentence("HEHDT,274.0,T");
    match lift_sentence("nmea1", &line) {
        Lifted::Facts(facts) => {
            let text = facts_as_lines(&facts);
            assert!(text.contains("sentence('nmea1', 'hdt', 'HE')."));
            assert!(text.contains("heading_e1deg('nmea1', 2740)."));
            assert!(text.contains(&format!("lifted_from('nmea1', '{line}').")));
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn rejected_lines_do_not_consume_ids() {
    let log = format!(
        "{}\n{}\n{}\n",
        sentence("HEHDT,274.0,T"),
        "$HEHDT,274.0,T*00",
        sentence("GPGLL,,,,,,V")
    );
    let lifted = lift_log(&log);
    let ids: Vec<_> = lifted
        .iter()
        .filter_map(|(_, item)| match item {
            Lifted::Facts(facts) => Some(facts[0].source_id.clone()),
            Lifted::Rejected(_) => None,
        })
        .collect();
    assert_eq!(ids, vec!["nmea1", "nmea2"]);
}

#[test]
fn lowercase_checksum_is_accepted() {
    let payload = "HEHDT,274.0,T";
    let line = format!("${payload}*{:02x}", xor_checksum(payload));
    assert!(matches!(lift_sentence("nmea1", &line), Lifted::Facts(_)));
}

#[test]
fn every_single_bit_checksum_flip_is_rejected() {
    let good = sentence("HEHDT,274.0,T");
    let Lifted::Facts(_) = lift_sentence("nmea1", &good) else {
        panic!("fixture");
    };
    let (payload, _) = good[1..].split_once('*').unwrap();
    for bit in 0..8 {
        let bad = format!("${payload}*{:02X}", xor_checksum(payload) ^ (1 << bit));
        match lift_sentence("nmea1", &bad) {
            Lifted::Rejected(Reject::BadChecksum { .. }) => {}
            other => panic!("bit {bit}: {other:?}"),
        }
    }
}

fn lifted(body: &str) -> Vec<nmea_course::Fact> {
    match lift_sentence("nmea1", &sentence(body)) {
        Lifted::Facts(facts) => facts,
        other => panic!("{body}: {other:?}"),
    }
}

#[test]
fn extra_digits_round_to_the_stored_unit() {
    for (sent, tenths) in [
        ("274.07", 2741),
        ("274.049", 2740),
        ("274.05", 2741),
        ("359.96", 3600),
    ] {
        let facts = lifted(&format!("HEHDT,{sent},T"));
        assert_eq!(int_pred(&facts, "heading_e1deg"), tenths, "{sent}");
    }
    assert_malformed_no_facts(&sentence("HEHDT,360.05,T"));
    // Both forms are in Signal K's public sample logs.
    let facts = lifted("IIVTG,224.44,T,224.44,M,5.81,N,,,D");
    assert_eq!(int_pred(&facts, "cog_e1deg"), 2244);
    assert_eq!(int_pred(&facts, "sog_milliknots"), 5810);
    let facts = lifted("GPGLL,5310.81257,N,00525.70577,E,200255.00,A,D");
    assert_eq!(
        int_pred(&facts, "lat_e4min"),
        (53 * 60 + 10) * 10_000 + 8126
    );
    assert_eq!(int_pred(&facts, "lon_e4min"), (5 * 60 + 25) * 10_000 + 7058);
}

#[test]
fn minutes_are_judged_as_sent() {
    let facts = lifted("GPGLL,5359.99999,N,00525.0,E,200255.00,A");
    assert_eq!(int_pred(&facts, "lat_e4min"), 54 * 60 * 10_000);
    assert_malformed_no_facts(&sentence("GPGLL,5360.0,N,00525.0,E,200255.00,A"));
    assert_malformed_no_facts(&sentence("GPGLL,5360.00001,N,00525.0,E,200255.00,A"));
}
