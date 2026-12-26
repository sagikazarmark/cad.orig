use super::{Basis, Row, N, ZERO};

// Incremental Gaussian elimination, in authored row order. For these incidence
// rows, eliminating one endpoint leaves another difference or a fixed scalar.
// Nonzero pivots are always ±1. Column ZERO holds the augmented RHS here.
pub fn solve(rows: &[Row], seed: [f64; N]) -> Basis {
    let mut result = Basis::new(seed);
    let mut pivots = [[0.0; N + 1]; N];
    let mut sources = [0_u32; N];
    for (i, &Row(a, b, delta)) in rows.iter().enumerate() {
        let mut row = [0.0; N + 1];
        row[a] -= 1.0;
        row[b] += 1.0;
        row[ZERO] = delta;
        let mut ids = 1 << i;
        for col in 0..N {
            let factor = row[col];
            if factor == 0.0 {
                continue;
            }
            if sources[col] == 0 {
                for entry in &mut row[col..] {
                    *entry /= factor;
                }
                pivots[col] = row;
                sources[col] = ids;
                result.rank += 1;
                ids = 0;
                break;
            }
            for j in col..=N {
                row[j] -= factor * pivots[col][j];
            }
            // Row provenance modulo two: repeated tree edges cancel.
            ids ^= sources[col];
        }
        result.cycles[i] = ids;
    }
    for col in (0..N).rev() {
        if sources[col] != 0 {
            let mut value = pivots[col][ZERO];
            for j in col + 1..N {
                value -= pivots[col][j] * result.values[j];
            }
            result.values[col] = value;
        }
    }
    result
}
