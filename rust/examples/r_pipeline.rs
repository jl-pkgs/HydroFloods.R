use hydrofloods::{data_table, r::*};

fn main() -> PolarsResult<()> {
    let data = data_table!(
        "site" => ["B", "A", "A", "B", "C"],
        "Q" => [Some(1.0), Some(5.0), None, Some(f64::NAN), Some(9.0)],
    )?;
    // dplyr：mutate 按书写顺序求值，Q3 可以引用刚新增的 Q2。
    let result = data
        .clone()
        .filter(col("Q").gt(2.0))
        .mutate([("Q2", col("Q") * 2.0), ("Q3", col("Q2") + 1.0)])
        .group_by(["site"])
        .summarise([
            ("n", n()),
            ("Q_max", max(col("Q"), true)),
            ("Q3_mean", mean(col("Q3"), true)),
        ])
        .collect()?;
    println!("dplyr pipeline:\n{result}");

    // data.table：对应 DT[Q > 2, .(Q_max = max(Q, na.rm=TRUE)), by=site]。
    let result = data
        .dt(col("Q").gt(2.0), [("Q_max", max(col("Q"), true))], ["site"])
        .collect()?;
    println!("data.table i / j / by:\n{result}");
    Ok(())
}
