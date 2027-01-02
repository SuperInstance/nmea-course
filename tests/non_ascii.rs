//! A character of more than one byte in a position field used to panic.

use nmea_course::{lift_sentence, xor_checksum, Lifted, Reject};

#[test]
fn a_non_ascii_position_is_rejected_and_does_not_panic() {
    for payload in [
        "GPGLL,4é16.45,N,12311.12,W,225444,A",
        "GPGLL,😀,N,12311.12,W,225444,A",
        "GPGLL,4916.45,N,12é11.12,W,225444,A",
    ] {
        let line = format!("${payload}*{:02X}", xor_checksum(payload));
        assert!(
            matches!(
                lift_sentence("nmea1", &line),
                Lifted::Rejected(Reject::Malformed(_))
            ),
            "{line}"
        );
    }
}
