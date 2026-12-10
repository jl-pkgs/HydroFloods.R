use hydrofloods::{detect_flood_events, Config, DateTime, Duration, Record};

// These fixtures contain no quoted fields or embedded commas.
fn rows(csv: &str) -> Vec<Vec<&str>> {
    csv.lines()
        .skip(1)
        .map(|line| line.split(',').collect())
        .collect()
}

fn close(actual: f64, expected: &str, case: &str, field: &str) {
    let expected: f64 = expected.parse().unwrap();
    assert!(
        actual == expected
            || (actual.is_nan() && expected.is_nan())
            || (actual.is_finite()
                && expected.is_finite()
                && (actual - expected).abs() <= 1e-12 * actual.abs().max(expected.abs()).max(1.0)),
        "{case}, {field}: Rust={actual}, R={expected}"
    );
}

#[test]
fn matches_original_r_event_detection() {
    let expected = rows(include_str!("fixtures/oracle.csv"));
    for c in rows(include_str!("fixtures/cases.csv")) {
        let config = Config {
            q_min: c[1].parse().unwrap(),
            q_peak: c[2].parse().unwrap(),
            gap_max: Duration::seconds(c[3].parse().unwrap()),
            extend: [
                Duration::seconds(c[4].parse().unwrap()),
                Duration::seconds(c[5].parse().unwrap()),
            ],
            format: "%Y.%m.%d".into(),
            ..Config::default()
        };
        let data: Vec<_> = c[6]
            .split(';')
            .zip(c[7].split(';'))
            .map(|(t, q)| Record {
                time: DateTime::from_timestamp(t.parse().unwrap(), 0)
                    .unwrap()
                    .fixed_offset(),
                q: if q == "NA" {
                    f64::NAN
                } else {
                    q.parse().unwrap()
                },
                p: None,
            })
            .collect();
        let actual = detect_flood_events(&data, &config).unwrap();
        let expected: Vec<_> = expected.iter().filter(|row| row[0] == c[0]).collect();
        assert_eq!(actual.len(), expected.len(), "{} event count", c[0]);
        for (actual, expected) in actual.iter().zip(expected) {
            assert_eq!(actual.group.to_string(), expected[1], "{} group", c[0]);
            assert_eq!(actual.group_name, expected[2], "{} group name", c[0]);
            assert_eq!(
                actual.date_beg.timestamp().to_string(),
                expected[3],
                "{} begin",
                c[0]
            );
            assert_eq!(
                actual.date_end.timestamp().to_string(),
                expected[4],
                "{} end",
                c[0]
            );
            close(actual.days, expected[5], c[0], "days");
            assert_eq!(actual.label_days, expected[6], "{} duration label", c[0]);
            close(actual.q_min, expected[7], c[0], "q_min");
            close(actual.q_max, expected[8], c[0], "q_max");
            close(actual.q_mean, expected[9], c[0], "q_mean");
        }
    }
}
