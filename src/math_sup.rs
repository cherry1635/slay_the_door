use nalgebra::{DMatrix, DVector};
use polars::prelude::*;
use std::collections::HashMap;

fn factorial(n: u64) -> u64 {
    let mut result = 1;

    for i in 1..=n {
        result *= i;
    }

    result
}

fn combination(n: u64, r: u64) -> u64 {
    if r > n {
        return 0;
    }

    factorial(n) / (factorial(r) * factorial(n - r))
}

fn collect_card_combinations(
    hand_count: &HashMap<String, usize>,
    card_costs: &HashMap<String, usize>,
    card_names: &[String],
    max_cost: usize,
    used_cost: usize,
    col: usize,
    current: &mut [usize],
    rows: &mut Vec<Vec<usize>>,
) {
    if col == card_names.len() {
        if used_cost == max_cost {
            rows.push(current.to_vec());
        }
        return;
    }

    let card_name = &card_names[col];
    let card_cost = card_costs.get(card_name).copied().unwrap_or(1);
    let remaining_cost = max_cost.saturating_sub(used_cost);
    let max_count_by_cost = if card_cost == 0 {
        hand_count.get(card_name).copied().unwrap_or(0)
    } else {
        remaining_cost / card_cost
    };
    let max_count = hand_count
        .get(card_name)
        .copied()
        .unwrap_or(0)
        .min(max_count_by_cost);

    for count in 0..=max_count {
        current[col] = count;
        collect_card_combinations(
            hand_count,
            card_costs,
            card_names,
            max_cost,
            used_cost + count * card_cost,
            col + 1,
            current,
            rows,
        );
    }
}

pub fn card_combinations(
    hand_count: &HashMap<String, usize>,
    card_costs: &HashMap<String, usize>,
    max_cost: usize,
) -> (Vec<String>, DMatrix<usize>) {
    let mut card_names: Vec<String> = hand_count.keys().cloned().collect();
    card_names.sort();

    let mut rows = Vec::new();
    let mut current = vec![0; card_names.len()];
    collect_card_combinations(
        hand_count,
        card_costs,
        &card_names,
        max_cost,
        0,
        0,
        &mut current,
        &mut rows,
    );

    let row_count = rows.len();
    let col_count = card_names.len();
    let data = rows.into_iter().flatten().collect::<Vec<_>>();

    (
        card_names,
        DMatrix::from_row_slice(row_count, col_count, &data),
    )
}

pub fn print_card_combinations(
    hand_count: &HashMap<String, usize>,
    card_costs: &HashMap<String, usize>,
    max_cost: usize,
) {
    let (card_names, matrix) = card_combinations(hand_count, card_costs, max_cost);
    let col_names = card_names.iter().map(String::as_str).collect::<Vec<_>>();
    let df = DataFrame::new(matrix.nrows(), matrix_to_columns(&matrix, &col_names))
        .expect("failed to build card combination dataframe");

    println!("{}", df);
}

fn matrix_to_columns(matrix: &DMatrix<usize>, col_names: &[&str]) -> Vec<Column> {
    assert_eq!(
        matrix.ncols(),
        col_names.len(),
        "matrix column count must equal column name count"
    );

    col_names
        .iter()
        .enumerate()
        .map(|(col, name)| {
            let values: Vec<u64> = matrix
                .column(col)
                .iter()
                .map(|value| *value as u64)
                .collect();

            Series::new((*name).into(), values).into()
        })
        .collect()
}

fn apply_card_effects(
    result: &mut DMatrix<usize>,
    matrix: &DMatrix<usize>,
    card_names: &[String],
    card_values: &[usize],
    b_buf_values: Option<&[usize]>,
) {
    let Some(s_col) = card_names.iter().position(|name| name == "S") else {
        return;
    };
    let b_col = card_names.iter().position(|name| name == "B");

    let boosted_s_value = card_values[s_col] * 3 / 2;

    for row in 0..matrix.nrows() {
        let current_row_has_b = b_col.map(|col| matrix[(row, col)] > 0).unwrap_or(false);
        let has_b_buf = b_buf_values.map(|values| values[row] > 0).unwrap_or(false);

        if current_row_has_b || has_b_buf {
            result[(row, s_col)] = matrix[(row, s_col)] * boosted_s_value;
        }
    }
}

fn expand_with_b_buf(
    matrix: &DMatrix<usize>,
    enable_b_buf: bool,
) -> (DMatrix<usize>, Option<Vec<usize>>) {
    if !enable_b_buf {
        return (matrix.clone(), None);
    }

    let mut data = Vec::with_capacity(matrix.nrows() * 2 * matrix.ncols());
    let mut b_buf_values = Vec::with_capacity(matrix.nrows() * 2);

    for b_buf in [0, 1] {
        for row in 0..matrix.nrows() {
            b_buf_values.push(b_buf);

            for col in 0..matrix.ncols() {
                data.push(matrix[(row, col)]);
            }
        }
    }

    (
        DMatrix::from_row_slice(matrix.nrows() * 2, matrix.ncols(), &data),
        Some(b_buf_values),
    )
}

fn subtract_and_limit(a: i64, b: i64) -> i64 {
    (a - b).min(0)
}

pub fn show_combi(
    hand_count: &HashMap<String, usize>,
    card_values: &HashMap<String, usize>,
    card_costs: &HashMap<String, usize>,
    monster_values: &HashMap<String, i64>,
    previous_turn_boost: bool,
) {
    let (card_names, base_matrix) = card_combinations(hand_count, card_costs, 3);
    let (matrix, b_buf_values) = expand_with_b_buf(&base_matrix, previous_turn_boost);
    let col_names = card_names.iter().map(String::as_str).collect::<Vec<_>>();
    let card_values = card_names
        .iter()
        .map(|name| card_values.get(name).copied().unwrap_or(0))
        .collect::<Vec<_>>();
    let v = DVector::from_iterator(card_values.len(), card_values.iter().copied());

    let d = DMatrix::from_diagonal(&v);
    let mut result = &matrix * &d;
    apply_card_effects(
        &mut result,
        &matrix,
        &card_names,
        &card_values,
        b_buf_values.as_deref(),
    );
    println!("{}*{}={}", matrix, d, result);

    let value_col_names = card_names
        .iter()
        .map(|name| format!("{}.v", name))
        .collect::<Vec<_>>();
    let value_col_refs = value_col_names
        .iter()
        .map(String::as_str)
        .collect::<Vec<_>>();

    let mut columns = Vec::new();
    if let Some(b_buf_values) = &b_buf_values {
        columns.push(
            Series::new(
                "B.buf".into(),
                b_buf_values
                    .iter()
                    .map(|value| *value as u64)
                    .collect::<Vec<_>>(),
            )
            .into(),
        );
    }

    columns.extend(matrix_to_columns(&matrix, &col_names));
    columns.extend(matrix_to_columns(&result, &value_col_refs));
    let d_col = card_names.iter().position(|name| name == "D");
    let damage_cols = card_names
        .iter()
        .enumerate()
        .filter_map(|(col, name)| if name != "D" { Some(col) } else { None })
        .collect::<Vec<_>>();
    columns.push(
        Series::new(
            "MY.HP".into(),
            (0..result.nrows())
                .map(|row| {
                    subtract_and_limit(
                        d_col.map(|col| result[(row, col)] as i64).unwrap_or(0),
                        monster_values.get("S").copied().unwrap_or(0),
                    )
                })
                .collect::<Vec<_>>(),
        )
        .into(),
    );
    columns.push(
        Series::new(
            "MON.HP".into(),
            (0..result.nrows())
                .map(|row| {
                    let damage = damage_cols
                        .iter()
                        .map(|col| result[(row, *col)] as i64)
                        .sum::<i64>();
                    subtract_and_limit(monster_values.get("D").copied().unwrap_or(0), damage)
                })
                .collect::<Vec<_>>(),
        )
        .into(),
    );

    let df =
        DataFrame::new(matrix.nrows(), columns).expect("failed to build combination dataframe");

    println!("{}", df);
}
