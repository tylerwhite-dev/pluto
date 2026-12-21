use super::*;

#[test]
fn time_entry_checks_seconds_and_limits() {
    assert_eq!(parse_time("5"), Some(5));
    assert_eq!(parse_time("2530"), Some(1530));
    assert_eq!(parse_time("18000"), Some(10800));
    for bad in ["", "0000", "1260", "18001"] {
        assert_eq!(parse_time(bad), None);
    }
}
