use hydrofloods::{data_table, dt, r::PolarsResult, R};

fn main() -> PolarsResult<()> {
    let data = data_table!(
        site = ["B", "A", "A", "B", "C"],
        Q = [Some(1.0), Some(5.0), None, Some(f64::NAN), Some(9.0)],
    )?;
    // 独立 dplyr 库：mutate 按书写顺序求值，Q3 可以引用刚新增的 Q2。
    let q_min = 2.0;
    let result = R! {
        data.clone()
        |> filter(Q > @q_min)
        |> mutate(Q2 = Q * 2, Q3 = Q2 + 1)
        |> group_by(site)
        |> summarise(n = n(), Q_max = max(Q, na_rm = true),
                     Q3_mean = mean(Q3, na_rm = true))
    }
    .collect()?;
    println!("dplyr pipeline:\n{result}");

    // data.table：对应 DT[Q > 2, .(Q_max = max(Q, na.rm=TRUE)), by=site]。
    let result = dt!(data, Q > @q_min,
        [Q_max = max(Q, na_rm = true)], by = site
    )
    .collect()?;
    println!("data.table i / j / by:\n{result}");
    Ok(())
}
