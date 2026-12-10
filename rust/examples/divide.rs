use hydrofloods::{flood_divide, Config, Duration, Record, Time};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let start: Time = "2024-07-01T00:00:00+08:00".parse()?;
    let data: Vec<_> = (0..240)
        .map(|hour| Record {
            time: start + Duration::hours(hour),
            q: match hour {
                24 => 3.0,
                25 => 20.0,
                26 => 5.0,
                180 => 4.0,
                181 => 30.0,
                _ => 1.0,
            },
            p: Some(if hour == 24 || hour == 180 { 8.0 } else { 0.0 }),
        })
        .collect();
    let result = flood_divide(&data, &Config::flood(2.0, 10.0))?;
    for e in result.info_flood.iter() {
        println!(
            "{}  {} → {}  Qmax={:.1}  {}",
            e.group, e.date_beg, e.date_end, e.q_max, e.label_days
        );
    }

    // 保留完整时间轴；非洪水场次的 Q_obs 设为 NA，供连续运行的模型率定。
    let mut q_train = vec![f64::NAN; data.len()];
    for r in result.data.iter() {
        q_train[r.index] = r.record.q;
    }
    println!(
        "{} / {} 个时段保留观测流量",
        result.data.len(),
        q_train.len()
    );
    Ok(())
}
