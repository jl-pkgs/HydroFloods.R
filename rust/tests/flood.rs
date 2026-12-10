use hydrofloods::{detect_flood_events, flood_divide, Config, Duration, Error, Record, Time};

fn records(days: &[i64], q: &[f64], p: Option<&[f64]>) -> Vec<Record> {
    let start: Time = "2024-07-01T00:00:00+08:00".parse().unwrap();
    days.iter()
        .enumerate()
        .map(|(i, d)| Record {
            time: start + Duration::days(*d),
            q: q[i],
            p: p.map(|values| values[i]),
        })
        .collect()
}

fn config() -> Config {
    Config {
        extend: [Duration::zero(); 2],
        ..Config::default()
    }
}

#[test]
fn empty_and_rejected_events_return_empty_tables() {
    for q in [vec![], vec![f64::NAN], vec![2.0], vec![10.0]] {
        let days: Vec<_> = (0..q.len() as i64).collect();
        let data = records(&days, &q, None);
        let result = flood_divide(&data, &config()).unwrap();
        assert!(result.data.is_empty());
        assert!(result.info_flood.is_empty());
    }
}

#[test]
fn rainfall_removal_uses_unique_ids_and_keeps_original_indices() {
    // 同月两场洪水，第一场无雨；保留第二场原编号，不能按月份连带删除。
    let data = records(&[0, 10], &[20.0, 30.0], Some(&[0.0, 2.0]));
    let result = flood_divide(&data, &config()).unwrap();
    assert_eq!(result.info_flood.len(), 1);
    assert_eq!(result.info_flood[0].group, 2);
    assert_eq!(result.info_flood[0].group_name, "2024.07");
    assert_eq!(result.data[0].group, 2);
    assert_eq!(result.data[0].index, 1);
    assert!(std::ptr::eq(result.data[0].record, &data[1]));
}

#[test]
fn rainfall_threshold_missing_column_and_all_missing_values() {
    for (p, expected) in [
        (None, 1),
        (Some(f64::NAN), 0),
        (Some(1.0), 0),
        (Some(1.001), 1),
    ] {
        let data = records(&[0], &[20.0], None)
            .into_iter()
            .map(|mut r| {
                r.p = p;
                r
            })
            .collect::<Vec<_>>();
        let result = flood_divide(&data, &config()).unwrap();
        assert_eq!(result.info_flood.len(), expected);
        assert_eq!(result.data.len(), expected);
    }
    let data = records(
        &[0, 1, 2],
        &[20.0, 0.0, 0.0],
        Some(&[f64::NAN, 100.0, 100.0]),
    );
    assert!(flood_divide(&data, &config()).unwrap().data.is_empty());
    let c = Config {
        check_p: false,
        ..config()
    };
    assert_eq!(flood_divide(&data, &c).unwrap().info_flood.len(), 1);
}

#[test]
fn missing_rainfall_inside_a_window_is_ignored_in_the_sum() {
    let data = records(
        &[0, 1, 2],
        &[20.0, f64::NAN, 1.0],
        Some(&[0.5, f64::NAN, 0.6]),
    );
    let c = Config {
        extend: [Duration::zero(), Duration::days(2)],
        ..config()
    };
    let result = flood_divide(&data, &c).unwrap();
    assert_eq!(result.info_flood.len(), 1);
    assert_eq!(result.data.len(), 3);
    assert_eq!(result.info_flood[0].q_mean, 10.5);
}

#[test]
fn complete_interval_rows_preserve_the_original_r_summary_semantics() {
    let data = records(
        &(0..9).collect::<Vec<_>>(),
        &[20.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 25.0],
        None,
    );
    let c = Config {
        extend: [Duration::days(2); 2],
        ..config()
    };
    let result = flood_divide(&data, &c).unwrap();
    assert_eq!(result.info_flood.len(), 1);
    assert_eq!(result.data.len(), 9);
    // 二轮统计用 0..2 与 6..8，merge 后返回全部 0..8；原 R 如此。
    assert!((result.info_flood[0].q_mean - 49.0 / 6.0).abs() < 1e-12);
    assert_eq!(
        result.data.iter().map(|r| r.index).collect::<Vec<_>>(),
        (0..9).collect::<Vec<_>>()
    );
}

#[test]
fn timezone_and_subsecond_duration_are_retained() {
    let mut data = records(&[0, 0], &[20.0, 30.0], None);
    data[1].time += Duration::milliseconds(500);
    let event = &detect_flood_events(&data, &config()).unwrap()[0];
    assert_eq!(event.group_name, "2024.07");
    assert_eq!(event.date_beg.offset().local_minus_utc(), 8 * 3600);
    assert!((event.days - 0.5 / 86400.0).abs() < 1e-15);
}

#[test]
fn invalid_input_returns_errors() {
    let data = records(&[1, 0], &[20.0, 30.0], None);
    assert_eq!(
        detect_flood_events(&data, &config()).unwrap_err(),
        Error::UnsortedTime
    );
    let data = records(&[0], &[20.0], None);
    let invalid = [
        Config {
            q_min: f64::NAN,
            ..config()
        },
        Config {
            q_peak: f64::INFINITY,
            ..config()
        },
        Config {
            gap_max: Duration::seconds(-1),
            ..config()
        },
        Config {
            extend: [Duration::seconds(-1), Duration::zero()],
            ..config()
        },
        Config {
            format: "%Q".into(),
            ..config()
        },
        Config {
            format: "%#z".into(),
            ..config()
        },
    ];
    for c in invalid {
        assert_eq!(
            detect_flood_events(&data, &c).unwrap_err(),
            Error::InvalidConfig
        );
    }
    let data = [Record {
        time: chrono::DateTime::<chrono::Utc>::MAX_UTC.fixed_offset(),
        q: 20.0,
        p: None,
    }];
    assert_eq!(
        detect_flood_events(&data, &Config::default()).unwrap_err(),
        Error::TimeOverflow
    );
}

#[test]
fn flood_entry_point_uses_hours_for_extension() {
    let c = Config::flood(15.0, 100.0);
    let start: Time = "2024-07-01T00:00:00+08:00".parse().unwrap();
    let data: Vec<_> = (0..25)
        .map(|h| Record {
            time: start + Duration::hours(h),
            q: if h == 12 { 101.0 } else { 1.0 },
            p: None,
        })
        .collect();
    let result = flood_divide(&data, &c).unwrap();
    assert_eq!(result.data.len(), 7);
    assert_eq!(result.info_flood[0].date_beg, data[9].time);
    assert_eq!(result.info_flood[0].date_end, data[15].time);
    assert_eq!(result.info_flood[0].days, 0.25);
    assert_eq!(result.info_flood[0].group_name, "2024.07.01");
}
