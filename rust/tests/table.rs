use hydrofloods::table::Table;

#[test]
fn pipeline_moves_rows_and_keeps_equal_keys_in_order() {
    // 不实现 Clone，确保管道只移动或修改行。
    struct Row(i32, &'static str);
    let rows = Table::new(vec![Row(3, "a"), Row(1, "b"), Row(3, "c"), Row(2, "d")]);
    let output = rows
        .filter(|row| row.0 > 1)
        .mutate(|row| row.0 *= 10)
        .arrange(|a, b| a.0.cmp(&b.0))
        .select(|row| (row.0, row.1))
        .pipe(|rows| rows.0);
    assert_eq!(output, vec![(20, "d"), (30, "a"), (30, "c")]);
}

#[test]
fn grouping_keeps_first_key_and_row_order() {
    let rows = Table::from(vec![("b", 1), ("a", 2), ("b", 3), ("c", 4), ("a", 5)]);
    let output = rows
        .group_by(|row| row.0)
        .summarise(|key, rows| (key, rows.iter().map(|row| row.1).collect::<Vec<_>>()));
    assert_eq!(
        output.0,
        vec![("b", vec![1, 3]), ("a", vec![2, 5]), ("c", vec![4])]
    );
}

#[test]
fn adjacent_groups_compare_neighbours_and_keep_boundary_equality() {
    let output = [0, 2, 5, 7, 7, 10]
        .into_iter()
        .collect::<Table<_>>()
        .group_by_adjacent(|previous, next| next - previous > 2)
        .summarise(|group, rows| (group, rows.to_vec()));
    assert_eq!(
        output.0,
        vec![(0, vec![0, 2]), (1, vec![5, 7, 7]), (2, vec![10])]
    );
}

#[test]
fn empty_tables_do_not_call_row_or_group_functions() {
    let rows = Table::<i32>::default()
        .filter(|_| panic!("empty filter"))
        .mutate(|_| panic!("empty mutate"))
        .arrange(|_, _| panic!("empty arrange"))
        .select(|_| -> i32 { panic!("empty select") });
    assert!(rows
        .group_by(|_| -> i32 { panic!("empty key") })
        .summarise(|_, _| panic!("empty summary"))
        .is_empty());
    assert!(Table::<i32>::default()
        .group_by_adjacent(|_, _| panic!("empty split"))
        .summarise(|_, _| panic!("empty summary"))
        .is_empty());
}
