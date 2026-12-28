#[test]
fn spaced_meridiems_keep_the_alarm_in_the_right_half() {
    for text in ["7:30 p. m.", "7:30 P.\u{a0}M.", "7:30 p.\u{202f}m."] {
        assert_eq!(parse_time(text), Some((19, 30)), "{text}");
    }
    assert_eq!(parse_time("12:05 a. m."), Some((0, 5)));
    assert_eq!(parse_time("12:05 p. m."), Some((12, 5)));
}
