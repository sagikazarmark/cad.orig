use super::{Basis, Row, N, ZERO};

// Each component is a tree of accepted differences. Keep the highest index
// stationary on merge, so the datum never moves and free components keep one seed.
pub fn solve(rows: &[Row], seed: [f64; N]) -> Basis {
    let mut result = Basis::new(seed);
    let mut root: [usize; N + 1] = std::array::from_fn(|i| i);
    let mut path = [0_u32; N + 1];
    for (i, &Row(a, b, delta)) in rows.iter().enumerate() {
        let link = path[a] ^ path[b] ^ (1 << i);
        if root[a] == root[b] {
            // Cancel the shared path to the root to recover the cycle IDs.
            result.cycles[i] = link;
            continue;
        }
        let shift = result.values[a] + delta - result.values[b];
        let (moving, fixed, offset) = if root[a] < root[b] {
            (root[a], root[b], -shift)
        } else {
            (root[b], root[a], shift)
        };
        for j in 0..ZERO {
            if root[j] == moving {
                root[j] = fixed;
                result.values[j] += offset;
                path[j] ^= link;
            }
        }
        result.rank += 1;
    }
    result
}
