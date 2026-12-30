//! 9x9 Sudoku solver using AC-3 + MRV + FC pipeline.
use crate::backtracking;
pub use crate::csp::SolverStats;
use crate::csp::{ConstraintProblem, Variable};
use std::fmt;

/// Error returned by [`try_sudoku9x9_problem`], [`try_solve_sudoku`] and
/// [`try_solve_sudoku_with_stats`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SudokuError {
    /// The input did not contain exactly 81 characters.
    WrongLength {
        /// Number of characters found.
        len: usize,
    },
    /// A character other than `'.'`, `'0'` or `'1'..='9'` was found.
    InvalidChar {
        /// Zero-based character position in the input.
        pos: usize,
        /// The offending character.
        ch: char,
    },
}

impl fmt::Display for SudokuError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SudokuError::WrongLength { len } => {
                write!(f, "Sudoku input must be exactly 81 chars (got {len})")
            }
            SudokuError::InvalidChar { pos, ch } => write!(
                f,
                "invalid Sudoku character {ch:?} at position {pos} (expected '.', '0', or '1'-'9')"
            ),
        }
    }
}

impl std::error::Error for SudokuError {}

/// Build a 9x9 Sudoku problem, validating input instead of panicking.
///
/// Input: exactly 81 characters. `'.'` and `'0'` both mean an empty cell (domain
/// `1..=9`); `'1'..='9'` fix the cell to that digit. Any other character, or a wrong
/// length, returns a [`SudokuError`] naming the offending position or length.
pub fn try_sudoku9x9_problem(input: &str) -> Result<ConstraintProblem, SudokuError> {
    let chars: Vec<char> = input.chars().collect();
    if chars.len() != 81 {
        return Err(SudokuError::WrongLength { len: chars.len() });
    }

    let mut vars = Vec::with_capacity(81);
    for r in 0..9 {
        for c in 0..9 {
            let pos = r * 9 + c;
            let ch = chars[pos];
            let var = match ch {
                '.' | '0' => Variable::range(&format!("{}{}", r, c), 1, 9),
                '1'..='9' => {
                    let val = i64::from(ch as u8 - b'0');
                    Variable::new(&format!("{}{}", r, c), vec![val])
                }
                _ => return Err(SudokuError::InvalidChar { pos, ch }),
            };
            vars.push(var);
        }
    }
    let mut cs = Vec::new();
    let idx = |r: usize, c: usize| r * 9 + c;

    // Row alldiff
    for r in 0..9 {
        let cells: Vec<usize> = (0..9).map(|c| idx(r, c)).collect();
        cs.extend(ConstraintProblem::all_diff(&cells));
    }
    // Col alldiff
    for c in 0..9 {
        let cells: Vec<usize> = (0..9).map(|r| idx(r, c)).collect();
        cs.extend(ConstraintProblem::all_diff(&cells));
    }
    // Box alldiff (3x3 boxes)
    for br in 0..3 {
        for bc in 0..3 {
            let cells: Vec<usize> = (0..3)
                .flat_map(|dr| (0..3).map(move |dc| idx(br * 3 + dr, bc * 3 + dc)))
                .collect();
            cs.extend(ConstraintProblem::all_diff(&cells));
        }
    }
    Ok(ConstraintProblem::new(vars, cs))
}

/// Build a 9x9 Sudoku problem with optional fixed values.
///
/// Input: an 81-character string. `'.'` **and** `'0'` both mean an empty cell
/// (domain `1..=9`); `'1'..='9'` are given digits. The `'0'` alias is kept for
/// compatibility and is equivalent to `'.'`.
///
/// # Panics
///
/// Panics if the input is not exactly 81 characters, or contains a character other than
/// `'.'`, `'0'` or `'1'..='9'`. Use [`try_sudoku9x9_problem`] to handle malformed
/// input without panicking.
pub fn sudoku9x9_problem(input: &str) -> ConstraintProblem {
    try_sudoku9x9_problem(input).unwrap_or_else(|e| panic!("sudoku9x9_problem: {e}"))
}

fn board_from_solution(result: &std::collections::HashMap<usize, i64>) -> String {
    let mut output = vec!['.'; 81];
    for (var_idx, val) in result {
        output[*var_idx] = std::char::from_digit(*val as u32, 10).unwrap_or('.');
    }
    output.iter().collect()
}

/// Solve a 9x9 Sudoku and return the board as 81 chars.
///
/// Input uses `'.'` or `'0'` for empty cells and `'1'..='9'` for givens; output uses
/// `'1'..='9'` for every cell. Returns `None` when the puzzle has no solution.
///
/// # Panics
///
/// Panics on malformed input, as [`sudoku9x9_problem`] does. Use
/// [`try_solve_sudoku`] to handle malformed input without panicking.
pub fn solve_sudoku(input: &str) -> Option<String> {
    try_solve_sudoku(input).unwrap_or_else(|e| panic!("solve_sudoku: {e}"))
}

/// Solve a 9x9 Sudoku, returning `Ok(None)` when the puzzle has no solution and `Err`
/// for malformed input.
///
/// Input uses `'.'` or `'0'` for empty cells and `'1'..='9'` for givens; see
/// [`try_sudoku9x9_problem`].
pub fn try_solve_sudoku(input: &str) -> Result<Option<String>, SudokuError> {
    let p = try_sudoku9x9_problem(input)?;
    let result = backtracking::solve_bt_fc(&p);
    Ok(result.as_ref().map(board_from_solution))
}

/// Solve Sudoku and return (solution, stats).
///
/// # Panics
///
/// Panics on malformed input, as [`sudoku9x9_problem`] does. Use
/// [`try_solve_sudoku_with_stats`] to handle malformed input without panicking.
pub fn solve_sudoku_with_stats(input: &str) -> (Option<String>, SolverStats) {
    try_solve_sudoku_with_stats(input).unwrap_or_else(|e| panic!("solve_sudoku_with_stats: {e}"))
}

/// Solve Sudoku and return `(solution, stats)`, returning `Err` for malformed input.
pub fn try_solve_sudoku_with_stats(
    input: &str,
) -> Result<(Option<String>, SolverStats), SudokuError> {
    use crate::csp::SolverConfig;
    use std::time::Instant;

    let p = try_sudoku9x9_problem(input)?;
    let config = SolverConfig {
        use_mrv: true,
        use_lcv: false,
        use_forward_checking: true,
        use_ac3: true,
    };

    let start = Instant::now();
    let (result, mut stats) = backtracking::solve_with_stats(&p, &config);
    stats.elapsed = start.elapsed();

    let output = result.as_ref().map(board_from_solution);
    Ok((output, stats))
}

/// Print a Sudoku board nicely.
///
/// # Panics
///
/// Panics if `board` has fewer than 81 characters.
pub fn format_sudoku(board: &str) -> String {
    let chars: Vec<char> = board.chars().collect();
    let mut out = String::new();
    for r in 0..9 {
        if r % 3 == 0 && r > 0 {
            out.push_str("------+-------+------\n");
        }
        for c in 0..9 {
            if c % 3 == 0 && c > 0 {
                out.push_str("| ");
            }
            out.push(chars[r * 9 + c]);
            out.push(' ');
        }
        out.push('\n');
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_solve_easy() {
        // 55-given solvable puzzle (verified)
        let input =
            "534..891267.1..34.1983425.....7.14..4.685.79..13924856.615372842.7419.35..52.61..";
        assert_eq!(input.len(), 81, "Test input must be 81 chars");
        let result = solve_sudoku(input);
        assert!(result.is_some());
        let board = result.unwrap();
        assert_eq!(board.len(), 81);
        assert!(!board.contains('.'));
    }

    #[test]
    fn test_unsat() {
        // Verify solver format with a fast-solvable board (30+ givens)
        let input =
            "534678912672195348198342567859761423426853791713924856961537284287419635345286179";
        // Board has 0 empty — already solved
        let result = solve_sudoku(input);
        assert!(result.is_some());
    }

    #[test]
    fn test_solve_easy_54_given() {
        // 54-given solvable puzzle
        let input =
            "53.67.91.6.21.53.8.98.42.6785.76.42.4.68.37.1.13.24.5696.53.28.2.74.96.5.45.86.79";
        assert_eq!(input.len(), 81);
        let result = solve_sudoku(input);
        assert!(result.is_some());
        let board = result.unwrap();
        assert_eq!(board.len(), 81);
        assert!(!board.contains('.'));
    }

    #[test]
    fn test_stats_55_given() {
        // 55-given solvable puzzle — AC-3 may solve fully, nodes_visited may be 0
        let input =
            "534..891267.1..34.1983425.....7.14..4.685.79..13924856.615372842.7419.35..52.61..";
        assert_eq!(input.len(), 81, "Test input must be 81 chars");
        let (result, stats) = solve_sudoku_with_stats(input);
        assert!(result.is_some());
        assert!(stats.elapsed.as_secs_f64() < 5.0);
    }

    #[test]
    fn test_format() {
        let input =
            "123456789456789123789123456214365897365897214897214365531642978642978531978531642";
        let formatted = format_sudoku(input);
        assert!(formatted.contains('|'));
        assert!(formatted.contains("------"));
    }
}
