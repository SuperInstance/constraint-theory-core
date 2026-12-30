//! Built-in puzzle definitions and solvers.
use crate::backtracking;
#[cfg(test)]
use crate::csp::SolverConfig;
use crate::csp::{Constraint, ConstraintProblem, Variable};
use std::collections::HashMap;

/// N-Queens diagonal check: `|v[i] - v[j]| != |i - j|` for all `i != j`.
///
/// Values are interpreted in index order (value at index `i` is the column of row `i`).
/// Returns `true` for fewer than two values (no pair to violate).
pub fn nqueens_diag_check(vals: &[i64]) -> bool {
    for i in 0..vals.len() {
        for j in (i + 1)..vals.len() {
            if vals[i].abs_diff(vals[j]) == (j - i) as u64 {
                return false;
            }
        }
    }
    true
}

/// Build an N-Queens problem.
///
/// Variables `Q0..Qn-1` take columns `1..=n`. Rows are all-different (pairwise `!=`)
/// and diagonals are pairwise binary `|q_i - q_j| != |i - j|` constraints from
/// [`ConstraintProblem::queen_diag`], so AC-3 and forward checking prune diagonal
/// attacks incrementally. For `n > 65` the pairs more than 64 rows apart are additionally
/// covered by a leaf-only all-pairs [`Constraint::Nary`].
pub fn nqueens_problem(n: usize) -> ConstraintProblem {
    let mut vars = Vec::new();
    for i in 0..n {
        vars.push(Variable::range(&format!("Q{}", i), 1, n as i64));
    }
    let idxs: Vec<usize> = (0..n).collect();
    let mut cs = ConstraintProblem::all_diff(&idxs);
    cs.extend(ConstraintProblem::queen_diag(n));
    ConstraintProblem::new(vars, cs)
}

/// Solve N-Queens. Returns the column positions as a HashMap.
pub fn solve_nqueens(n: usize) -> Option<HashMap<usize, i64>> {
    let p = nqueens_problem(n);
    backtracking::solve_bt_fc(&p)
}

/// Count number of solutions for N-Queens (small n).
/// Self-contained backtracker that checks diagonal constraints directly
/// without relying on Nary constraint closures.
pub fn count_nqueens(n: usize) -> u64 {
    let mut count = 0;
    let mut board = vec![0i64; n];
    count_nqueens_bt(n, &mut board, 0, &mut count);
    count
}

fn count_nqueens_bt(n: usize, board: &mut [i64], row: usize, count: &mut u64) {
    if row == n {
        *count += 1;
        return;
    }
    for col in 1..=n as i64 {
        if is_safe(board, row, col) {
            board[row] = col;
            count_nqueens_bt(n, board, row + 1, count);
        }
    }
}

fn is_safe(board: &[i64], row: usize, col: i64) -> bool {
    for (r, &b) in board.iter().enumerate().take(row) {
        if b == col {
            return false;
        }
        if (b - col).abs() == (r as i64 - row as i64).abs() {
            return false;
        }
    }
    true
}

/// Build a 4x4 Sudoku problem.
pub fn sudoku4x4_problem() -> ConstraintProblem {
    let mut vars = Vec::new();
    for r in 0..4 {
        for c in 0..4 {
            vars.push(Variable::range(&format!("{}{}", r, c), 1, 4));
        }
    }
    let mut cs = Vec::new();
    let idx = |r: usize, c: usize| r * 4 + c;

    // Row alldiff
    for r in 0..4 {
        let cells: Vec<usize> = (0..4).map(|c| idx(r, c)).collect();
        cs.extend(ConstraintProblem::all_diff(&cells));
    }
    // Col alldiff
    for c in 0..4 {
        let cells: Vec<usize> = (0..4).map(|r| idx(r, c)).collect();
        cs.extend(ConstraintProblem::all_diff(&cells));
    }
    // Box alldiff (2x2 boxes)
    for br in 0..2 {
        for bc in 0..2 {
            let cells: Vec<usize> = (0..2)
                .flat_map(|dr| (0..2).map(move |dc| idx(br * 2 + dr, bc * 2 + dc)))
                .collect();
            cs.extend(ConstraintProblem::all_diff(&cells));
        }
    }
    ConstraintProblem::new(vars, cs)
}

/// Solve 4x4 Sudoku, return ordered values.
pub fn solve_sudoku4x4() -> Option<Vec<i64>> {
    let p = sudoku4x4_problem();
    let result = backtracking::solve_bt_fc(&p)?;
    let mut vals: Vec<(usize, i64)> = result.into_iter().collect();
    vals.sort_by_key(|&(i, _)| i);
    Some(vals.into_iter().map(|(_, v)| v).collect())
}

fn neq_fn(x: i64, y: i64) -> bool {
    x != y
}

/// Build a graph k-coloring problem from an edge list.
///
/// Vertices are `0..=max_index`, where `max_index` is the largest vertex appearing in
/// `adjacency`; an empty edge list yields a problem with **zero** variables (an empty
/// graph). Isolated vertices cannot be inferred from an edge list and are therefore not
/// included: use [`graph_coloring_problem_n`] when the vertex count is known.
pub fn graph_coloring_problem(
    adjacency: &[(usize, usize)],
    num_colors: usize,
) -> ConstraintProblem {
    let max_node = adjacency
        .iter()
        .flat_map(|&(a, b)| [a, b])
        .max()
        .map(|m| m + 1)
        .unwrap_or(0);
    graph_coloring_problem_n(max_node, adjacency, num_colors)
}

/// Build a graph k-coloring problem over an explicit vertex set `0..num_nodes`.
///
/// Unlike [`graph_coloring_problem`], this keeps isolated vertices (every vertex gets a
/// variable and a colour, even if it appears in no edge) and distinguishes an empty graph
/// (`num_nodes == 0`) from a one-vertex graph.
///
/// # Panics
///
/// Panics if an endpoint in `adjacency` is `>= num_nodes`.
pub fn graph_coloring_problem_n(
    num_nodes: usize,
    adjacency: &[(usize, usize)],
    num_colors: usize,
) -> ConstraintProblem {
    for &(a, b) in adjacency {
        assert!(
            a < num_nodes && b < num_nodes,
            "edge ({a}, {b}) references a vertex outside 0..{num_nodes}"
        );
    }
    let mut vars = Vec::new();
    for i in 0..num_nodes {
        vars.push(Variable::range(
            &format!("V{}", i),
            0,
            num_colors as i64 - 1,
        ));
    }
    let mut cs = Vec::new();
    for &(a, b) in adjacency {
        cs.push(Constraint::Binary {
            a,
            b,
            check: neq_fn,
            desc: "!=",
        });
    }
    ConstraintProblem::new(vars, cs)
}

/// Solve graph coloring over the vertices appearing in `adjacency`.
///
/// Returns `None` when no colouring exists. An empty edge list is an empty graph and
/// returns `Some(empty map)`. Use [`solve_graph_coloring_n`] to include isolated
/// vertices.
pub fn solve_graph_coloring(
    adjacency: &[(usize, usize)],
    num_colors: usize,
) -> Option<HashMap<usize, i64>> {
    let p = graph_coloring_problem(adjacency, num_colors);
    backtracking::solve_bt_fc(&p)
}

/// Solve graph coloring over the explicit vertex set `0..num_nodes`, including isolated
/// vertices. Returns `None` when no colouring exists.
///
/// # Panics
///
/// Panics if an endpoint in `adjacency` is `>= num_nodes`.
pub fn solve_graph_coloring_n(
    num_nodes: usize,
    adjacency: &[(usize, usize)],
    num_colors: usize,
) -> Option<HashMap<usize, i64>> {
    let p = graph_coloring_problem_n(num_nodes, adjacency, num_colors);
    backtracking::solve_bt_fc(&p)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_nqueens_4() {
        let result = solve_nqueens(4);
        assert!(result.is_some());
        let r = result.unwrap();
        assert_eq!(r.len(), 4);
        let cols: Vec<i64> = (0..4).map(|i| r[&i]).collect();
        let mut sorted = cols.clone();
        sorted.sort();
        assert_eq!(sorted, vec![1, 2, 3, 4]);
        for i in 0..4 {
            for j in (i + 1)..4 {
                assert!((cols[i] - cols[j]).abs() != (i as i64 - j as i64).abs());
            }
        }
    }

    #[test]
    fn test_count_nqueens() {
        assert_eq!(count_nqueens(4), 2);
        assert_eq!(count_nqueens(5), 10);
    }

    #[test]
    fn test_sudoku4x4() {
        let result = solve_sudoku4x4();
        assert!(result.is_some());
        let r = result.unwrap();
        assert_eq!(r.len(), 16);
        for &v in &r {
            assert!((1..=4).contains(&v));
        }
    }

    #[test]
    fn test_graph_3color_k4() {
        let adj: Vec<(usize, usize)> = (0..4)
            .flat_map(|i| ((i + 1)..4).map(move |j| (i, j)))
            .collect();
        let result = solve_graph_coloring(&adj, 4);
        assert!(result.is_some());
        let result3 = solve_graph_coloring(&adj, 3);
        assert!(result3.is_none());
    }

    #[test]
    fn test_nqueens_stats() {
        let p = nqueens_problem(8);
        let config = SolverConfig::default();
        let (_result, stats) = backtracking::solve_with_stats(&p, &config);
        // 8-Queens with AC-3 + MRV + FC and pairwise binary diagonals.
        assert!(stats.nodes_visited < 50000);
        assert!(stats.elapsed.as_secs_f64() < 5.0);
    }
}
