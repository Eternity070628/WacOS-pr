#[cfg(test)]
fn read_events_for_test(un: Vec<String>) -> Vec<Ev> {
    let mut events = Vec::new();
    let mut cur = Ev::default();
    let mut duration = None;
    let mut dentro = false;
    for l in &un {
        let (key, val) = ics_split(l);
        let k = key.split(';').next().unwrap_or("");
        if l == "BEGIN:VEVENT" {
            cur = Ev { cal: 1, ..Default::default() };
            duration = None;
            dentro = true;
        } else if l == "END:VEVENT" && dentro {
            dentro = false;
            if cur.start != 0 {
                if cur.end == 0 {
                    if let Some((days, minutes)) = duration {
                        if days <= 365_000 && minutes <= 525_600_000 {
                            let time = from_min(cur.start);
                            let day = from_min(add_days(cur.start, days as i32));
                            cur.end = to_min(&SYSTEMTIME { wHour: time.wHour, wMinute: time.wMinute, ..day }) + minutes;
                        }
                    }
                }
                if cur.end == 0 || cur.end <= cur.start {
                    cur.end = if cur.all_day { add_days(cur.start, 1) } else { cur.start + 60 };
                }
                events.push(cur.clone());
            }
        } else if dentro && k == "DTSTART" {
            let (t, ad) = ics_property_time(key, val);
            cur.start = t;
            cur.all_day = ad || key.contains("VALUE=DATE");
        } else if dentro && k == "DTEND" {
            cur.end = ics_property_time(key, val).0;
        } else if dentro && k == "DURATION" {
            duration = ics_duration(val);
        } else if dentro && k == "SUMMARY" {
            let mut t = String::new();
            let mut it = val.chars();
            while let Some(c) = it.next() {
                if c == '\\' {
                    if let Some(x) = it.next() {
                        t.push(if x == 'n' { ' ' } else { x });
                        continue;
                    }
                }
                t.push(c);
            }
            cur.title = t;
        }
    }
    events
}
#[test]
fn explicit_date_time_is_not_an_all_day_event() {
    let import = |start: &str| {
        let data = format!("BEGIN:VEVENT\n{start}\nEND:VEVENT");
        read_events_for_test(data.lines().map(str::to_string).collect()).remove(0)
    };
    let explicit = import("DTSTART;VALUE=DATE-TIME:20270115T093000Z");
    assert!(!explicit.all_day);
    assert_eq!(explicit.start, import("DTSTART:20270115T093000Z").start);
    assert!(import("DTSTART;VALUE=DATE:20270115").all_day);
}
#[test]
fn nested_alarm_summary_does_not_replace_event_title() {
    let data = "BEGIN:VEVENT\nDTSTART:20270115T093000Z\nSUMMARY:Meeting\nBEGIN:VALARM\nACTION:EMAIL\nSUMMARY:Reminder\nTRIGGER:-PT15M\nEND:VALARM\nEND:VEVENT";
    let events = read_events_for_test(data.lines().map(str::to_string).collect());
    assert_eq!(events[0].title, "Meeting");
}
