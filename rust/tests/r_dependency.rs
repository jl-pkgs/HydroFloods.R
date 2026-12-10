#![cfg(feature = "r-compat")]

use hydrofloods::{data_table, dt, r::PolarsResult, R};

#[test]
fn reexported_macros_share_the_external_frame() -> PolarsResult<()> {
    let data = data_table!(site = ["b", "a", "b"], Q = [5.0, 3.0, 1.0])?;
    let prepared: hydrofloods::r::Frame = R! {
        data |> filter(Q > 1) |> mutate(scaled = Q * 2)
    };
    let result = R! {
        dt!(prepared, scaled > 5, [total = sum(scaled)], by = site)
        |> arrange(site)
        |> mutate(recovered = total / 2)
    }
    .collect()?;

    assert_eq!(
        result.column("site")?.str()?.iter().collect::<Vec<_>>(),
        [Some("a"), Some("b")]
    );
    assert_eq!(
        result
            .column("total")?
            .f64()?
            .into_no_null_iter()
            .collect::<Vec<_>>(),
        [6.0, 10.0]
    );
    assert_eq!(
        result
            .column("recovered")?
            .f64()?
            .into_no_null_iter()
            .collect::<Vec<_>>(),
        [3.0, 5.0]
    );
    Ok(())
}
