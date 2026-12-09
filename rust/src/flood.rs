use crate::{table::Table, DateTime, Duration, FixedOffset};
use std::{collections::HashSet, fmt};

pub type Time = DateTime<FixedOffset>;

#[derive(Clone, Debug)]
pub struct Record {
    pub time: Time,
    /// NaN 表示缺测，对应 R 的 NA。
    pub q: f64,
    /// 全部 None 表示没有 P 列；有列但全部缺测用 Some(NaN)。
    pub p: Option<f64>,
}

#[derive(Clone, Debug)]
pub struct Config {
    pub q_min: f64,
    pub q_peak: f64,
    pub gap_max: Duration,
    pub extend: [Duration; 2],
    pub format: String,
    pub check_p: bool,
}

impl Default for Config {
    /// 对应 R 的 detect_flood_events 默认值。
    fn default() -> Self {
        Self {
            q_min: 2.0,
            q_peak: 10.0,
            gap_max: Duration::days(5),
            extend: [Duration::days(5); 2],
            format: "%Y.%m".into(),
            check_p: true,
        }
    }
}

impl Config {
    /// 对应 R 的 flood_divide：站点阈值、2 天间隔、前后各 3 小时。
    pub fn flood(q_min: f64, q_peak: f64) -> Self {
        Self {
            q_min,
            q_peak,
            gap_max: Duration::days(2),
            extend: [Duration::hours(3); 2],
            format: "%Y.%m.%d".into(),
            check_p: true,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Event {
    pub group: usize,
    pub group_name: String,
    pub date_beg: Time,
    pub date_end: Time,
    pub days: f64,
    pub label_days: String,
    pub q_min: f64,
    pub q_max: f64,
    pub q_mean: f64,
}

#[derive(Clone, Debug)]
pub struct FloodRow<'a> {
    pub group: usize,
    /// 原始行号，便于取回其他列或建立与原序列对齐的训练掩码。
    pub index: usize,
    pub record: &'a Record,
}

#[derive(Debug)]
pub struct Floods<'a> {
    pub data: Table<FloodRow<'a>>,
    pub info_flood: Table<Event>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Error {
    InvalidConfig,
    UnsortedTime,
    TimeOverflow,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::InvalidConfig => {
                "thresholds must be finite, durations nonnegative and format valid"
            }
            Self::UnsortedTime => "records must be ordered by time (duplicates are allowed)",
            Self::TimeOverflow => "event extension exceeds the supported date range",
        })
    }
}
impl std::error::Error for Error {}

/// 两次分组；第二次使用扩展窗口内的原始样本，不再筛选洪峰。
pub fn detect_flood_events(data: &[Record], c: &Config) -> Result<Table<Event>, Error> {
    validate(data, c)?;
    let windows = data
        .iter()
        .collect::<Table<_>>()
        .filter(|r| r.q > c.q_min)
        .pipe(|d| detect_groups(d, c))
        .filter(|e| e.q_max > c.q_peak)
        .mutate(|e| {
            e.date_beg -= c.extend[0];
            e.date_end += c.extend[1];
        });

    Ok(select_windows(data, &windows)
        .select(|r| r.record)
        .pipe(|d| detect_groups(d, c)))
}

/// 划分场次、截取完整事件区间，并删除累计雨量 <= 1 的场次。
pub fn flood_divide<'a>(data: &'a [Record], c: &Config) -> Result<Floods<'a>, Error> {
    let info_flood = detect_flood_events(data, c)?;
    let rows = select_windows(data, &info_flood);
    let bad: HashSet<usize> = if c.check_p && data.iter().any(|r| r.p.is_some()) {
        rows.iter()
            .collect::<Table<_>>()
            .group_by(|r| r.group)
            .summarise(|id, g| {
                (
                    id,
                    g.iter()
                        .filter_map(|r| r.record.p)
                        .filter(|p| !p.is_nan())
                        .sum::<f64>(),
                )
            })
            .filter(|(_, p)| *p <= 1.0)
            .select(|(id, _)| id)
            .into_iter()
            .collect()
    } else {
        HashSet::new()
    };
    Ok(Floods {
        data: rows.filter(|r| !bad.contains(&r.group)),
        info_flood: info_flood.filter(|e| !bad.contains(&e.group)),
    })
}

fn detect_groups(rows: Table<&Record>, c: &Config) -> Table<Event> {
    rows.group_by_adjacent(|a, b| b.time - a.time > c.gap_max)
        .summarise(|id, g| {
            let date_beg = g[0].time;
            let date_end = g[g.len() - 1].time;
            let dt = date_end - date_beg;
            let days = (dt.num_seconds() as f64 + dt.subsec_nanos() as f64 / 1e9) / 86400.0;
            let (mut q_min, mut q_max, mut sum, mut n) =
                (f64::INFINITY, f64::NEG_INFINITY, 0.0, 0usize);
            for q in g.iter().map(|r| r.q).filter(|q| !q.is_nan()) {
                q_min = q_min.min(q);
                q_max = q_max.max(q);
                sum += q;
                n += 1;
            }
            Event {
                group: id + 1,
                group_name: date_beg.format(&c.format).to_string(),
                date_beg,
                date_end,
                days,
                label_days: format!("{days:.1} days"),
                q_min,
                q_max,
                q_mean: sum / n as f64,
            }
        })
}

// 窗口起点、终点均递增，一次扫描取并集；重叠窗口不重复取行。
fn select_windows<'a>(data: &'a [Record], windows: &[Event]) -> Table<FloodRow<'a>> {
    let mut j = 0;
    data.iter()
        .enumerate()
        .filter_map(|(index, record)| {
            while j < windows.len() && windows[j].date_end < record.time {
                j += 1;
            }
            (j < windows.len() && windows[j].date_beg <= record.time).then(|| FloodRow {
                group: windows[j].group,
                index,
                record,
            })
        })
        .collect()
}

fn validate(data: &[Record], c: &Config) -> Result<(), Error> {
    if !c.q_min.is_finite()
        || !c.q_peak.is_finite()
        || c.gap_max < Duration::zero()
        || c.extend.iter().any(|d| *d < Duration::zero())
        || chrono::DateTime::UNIX_EPOCH
            .fixed_offset()
            .format(&c.format)
            .write_to(&mut String::new())
            .is_err()
    {
        return Err(Error::InvalidConfig);
    }
    if data.windows(2).any(|w| w[0].time > w[1].time) {
        return Err(Error::UnsortedTime);
    }
    if let (Some(first), Some(last)) = (data.first(), data.last()) {
        if first.time.checked_sub_signed(c.extend[0]).is_none()
            || last.time.checked_add_signed(c.extend[1]).is_none()
        {
            return Err(Error::TimeOverflow);
        }
    }
    Ok(())
}
