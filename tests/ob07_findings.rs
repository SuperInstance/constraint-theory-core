//! Named repro tests for ob-07 findings F1-F10 (constraint-theory-core 0.3.1 -> 0.3.2).
//!
//! Each test is deterministic. F7 (rustdoc hygiene) and F8 (metadata/README) are pinned by
//! source/metadata assertions below; all others exercise the fixed behaviour directly.

use constraint_theory_core::ac3::enforce_ac3;
use constraint_theory_core::backtracking::{
    solve_bt_fc, solve_bt_mac, solve_bt_mrv, solve_with_stats,
};
use constraint_theory_core::csp::{
    queen_diag_fn, Constraint, ConstraintProblem, SolverConfig, Variable,
};
use constraint_theory_core::puzzle::{
    graph_coloring_problem, graph_coloring_problem_n, nqueens_diag_check, nqueens_problem,
    solve_graph_coloring, solve_graph_coloring_n,
};
use constraint_theory_core::sudoku::{
    solve_sudoku, try_solve_sudoku, try_sudoku9x9_problem, SudokuError,
};
use std::collections::HashMap;

fn solved(problem: &ConstraintProblem, found: Option<HashMap<usize, i64>>) -> HashMap<usize, i64> {
    let sol = found.expect("expected a solution");
    assert!(
        problem.is_satisfied(&sol),
        "returned assignment breaks a constraint"
    );
    sol
}

/// F1: queen_diag builds real diagonal constraints and rejects attacking queens.
#[test]
fn f01_queen_diag_rejects_attacking_queens() {
    let diags = ConstraintProblem::queen_diag(4);
    assert_eq!(diags.len(), 6);
    assert!(diags.iter().all(|c| matches!(c, Constraint::Binary { .. })));

    // Pair (0, 1) must enforce |q0 - q1| != 1.
    let pair_check = diags
        .iter()
        .find_map(|c| match c {
            Constraint::Binary { a, b, check, .. } if (*a, *b) == (0, 1) => Some(*check),
            _ => None,
        })
        .expect("binary (0, 1) diagonal constraint");
    assert!(!pair_check(1, 2));
    assert!(!pair_check(2, 1));
    assert!(pair_check(1, 3));

    // The documented model all_diff + queen_diag must reject [1,2,3,4].
    let vars: Vec<Variable> = (0..4)
        .map(|i| Variable::range(&format!("Q{i}"), 1, 4))
        .collect();
    let mut cs = ConstraintProblem::all_diff(&[0, 1, 2, 3]);
    cs.extend(ConstraintProblem::queen_diag(4));
    let problem = ConstraintProblem::new(vars, cs);

    let attacking: HashMap<usize, i64> = [(0, 1), (1, 2), (2, 3), (3, 4)].into_iter().collect();
    assert!(!problem.is_satisfied(&attacking));
    assert!(!queen_diag_fn(&[1, 2, 3, 4]));
    assert!(queen_diag_fn(&[2, 4, 1, 3]));
    assert!(nqueens_diag_check(&[2, 4, 1, 3]));

    // Every solver returns a valid 4-queens placement, never [1,2,3,4].
    for found in [
        solve_bt_fc(&problem),
        solve_bt_mrv(&problem),
        solve_bt_mac(&problem),
    ] {
        let sol = solved(&problem, found);
        assert_ne!(sol, attacking);
        for i in 0..4usize {
            for j in (i + 1)..4 {
                let distance = (sol[&i] - sol[&j]).abs();
                assert_ne!(distance, (j - i) as i64);
            }
        }
    }
}

/// F2: diagonals are pairwise binary (so AC-3/FC prune them) with a node budget at n=10/12.
#[test]
fn f02_nqueens_diagonals_are_binary_and_pruned() {
    let p8 = nqueens_problem(8);
    let binary = p8
        .constraints
        .iter()
        .filter(|c| matches!(c, Constraint::Binary { .. }))
        .count();
    let nary = p8
        .constraints
        .iter()
        .filter(|c| matches!(c, Constraint::Nary { .. }))
        .count();
    assert_eq!(binary, 56, "28 row + 28 diagonal binary constraints");
    assert_eq!(nary, 0);

    // Pairs further apart than 64 rows fall back to one leaf-only all-pairs Nary.
    let pairs = |n: usize| n * (n - 1) / 2;
    let p65 = nqueens_problem(65);
    assert_eq!(
        p65.constraints
            .iter()
            .filter(|c| matches!(c, Constraint::Nary { .. }))
            .count(),
        0
    );
    assert_eq!(
        p65.constraints
            .iter()
            .filter(|c| matches!(c, Constraint::Binary { .. }))
            .count(),
        2 * pairs(65), // row all-diff + diagonals
    );
    let p66 = nqueens_problem(66);
    assert_eq!(
        p66.constraints
            .iter()
            .filter(|c| matches!(c, Constraint::Nary { .. }))
            .count(),
        1
    );
    assert_eq!(
        p66.constraints
            .iter()
            .filter(|c| matches!(c, Constraint::Binary { .. }))
            .count(),
        2 * pairs(66) - 1 // one diagonal pair (d = 65) is in the Nary fallback
    );

    // Pre-fix leaf-only Nary: 101,360 nodes at n=10 and 7,810,798 at n=12 [measured].
    // Post-fix pairwise binary: 77 and 404 nodes with the default config [measured].
    for n in [10usize, 12] {
        let p = nqueens_problem(n);
        let (sol, stats) = solve_with_stats(&p, &SolverConfig::default());
        let sol = sol.expect("n-queens has a solution");
        assert!(p.is_satisfied(&sol));
        assert!(
            stats.nodes_visited < 1_000,
            "n={n}: {} nodes (budget 1,000)",
            stats.nodes_visited
        );
        assert!(stats.backtracks > 0);
    }
}

/// F3: use_lcv is read, and use_forward_checking is honoured when use_mrv = false.
#[test]
fn f03_solver_config_flags_are_honoured() {
    let p = nqueens_problem(8);

    // use_lcv: default (false) tries values in domain order; true orders them by LCV.
    let (no_lcv_sol, no_lcv) = solve_with_stats(&p, &SolverConfig::default());
    let lcv_cfg = SolverConfig {
        use_lcv: true,
        ..SolverConfig::default()
    };
    let (lcv_sol, lcv) = solve_with_stats(&p, &lcv_cfg);
    let no_lcv_sol = solved(&p, no_lcv_sol);
    let lcv_sol = solved(&p, lcv_sol);
    assert!(
        lcv.nodes_visited < no_lcv.nodes_visited,
        "LCV should change search: lcv={} default={}",
        lcv.nodes_visited,
        no_lcv.nodes_visited
    );
    assert_ne!(
        lcv_sol, no_lcv_sol,
        "LCV value ordering should change the first solution"
    );

    // use_forward_checking must prune even when use_mrv = false.
    let p6 = nqueens_problem(6);
    let fc_cfg = SolverConfig {
        use_mrv: false,
        use_forward_checking: true,
        ..SolverConfig::default()
    };
    let no_fc_cfg = SolverConfig {
        use_mrv: false,
        use_forward_checking: false,
        ..SolverConfig::default()
    };
    let (fc_sol, fc) = solve_with_stats(&p6, &fc_cfg);
    let (no_fc_sol, no_fc) = solve_with_stats(&p6, &no_fc_cfg);
    let _ = solved(&p6, fc_sol);
    let _ = solved(&p6, no_fc_sol);
    assert!(
        fc.nodes_visited > 0 && fc.nodes_visited * 10 < no_fc.nodes_visited,
        "FC should prune when use_mrv=false: fc={} no_fc={}",
        fc.nodes_visited,
        no_fc.nodes_visited
    );
}

/// F4: graph colouring no longer invents V0 for an empty graph; `_n` keeps isolates.
#[test]
fn f04_graph_coloring_isolates_and_empty_graph() {
    // Empty edge list is an empty graph: zero variables, empty solution map.
    assert_eq!(graph_coloring_problem(&[], 2).var_count(), 0);
    assert_eq!(solve_graph_coloring(&[], 2), Some(HashMap::new()));

    // Old API still derives its vertices from the edge list only.
    let p = graph_coloring_problem(&[(0, 1)], 2);
    assert_eq!(p.var_count(), 2);
    let sol = solve_graph_coloring(&[(0, 1)], 2).expect("2 vertices, 2 colours");
    assert_eq!(sol.len(), 2);
    assert_ne!(sol[&0], sol[&1]);

    // Additive `_n` API takes an explicit vertex set and keeps isolated vertices.
    let pn = graph_coloring_problem_n(3, &[(0, 1)], 2);
    assert_eq!(pn.var_count(), 3);
    let soln = solve_graph_coloring_n(3, &[(0, 1)], 2).expect("path + isolate, 2 colours");
    assert_eq!(soln.len(), 3);
    assert_ne!(soln[&0], soln[&1]);
    assert!((0..2).contains(&soln[&2]));

    // Explicit empty graph.
    assert_eq!(graph_coloring_problem_n(0, &[], 2).var_count(), 0);
    assert_eq!(solve_graph_coloring_n(0, &[], 2), Some(HashMap::new()));

    // K3 needs 3 colours; 2-colouring is unsat with the explicit vertex set too.
    let k3 = [(0, 1), (1, 2), (0, 2)];
    assert_eq!(solve_graph_coloring_n(3, &k3, 2), None);
    assert!(solve_graph_coloring_n(3, &k3, 3).is_some());
}

/// F5: additive try_ Sudoku APIs return errors; '0' is documented and accepted as empty.
#[test]
fn f05_sudoku_try_api_returns_errors_and_documents_zero() {
    assert_eq!(
        try_sudoku9x9_problem("12345").err().unwrap(),
        SudokuError::WrongLength { len: 5 }
    );

    let mut bad: Vec<char> = ".".repeat(81).chars().collect();
    bad[10] = 'X';
    let bad: String = bad.into_iter().collect();
    assert_eq!(
        try_sudoku9x9_problem(&bad).err().unwrap(),
        SudokuError::InvalidChar { pos: 10, ch: 'X' }
    );
    assert_eq!(
        try_solve_sudoku(&bad).unwrap_err(),
        SudokuError::InvalidChar { pos: 10, ch: 'X' }
    );

    // '0' is accepted as an alias for '.' and gives the same solved board.
    let dots = "534..891267.1..34.1983425.....7.14..4.685.79..13924856.615372842.7419.35..52.61..";
    let zeros = dots.replace('.', "0");
    let expected = solve_sudoku(dots).expect("known-solvable board");
    let via_zeros = try_solve_sudoku(&zeros)
        .expect("'0' is valid input")
        .expect("solvable");
    assert_eq!(via_zeros, expected);
    assert_eq!(via_zeros.len(), 81);
    assert!(!via_zeros.contains('.'));
    // Old panicking API still accepts valid input, including the '0' alias.
    assert_eq!(solve_sudoku(&zeros), Some(expected));

    // The error message is actionable.
    let msg = try_sudoku9x9_problem("12345").err().unwrap().to_string();
    assert!(msg.contains("81"), "{msg}");
}

/// F6: AC-3 prunes Unary constraints at the seed; Nary stays documented as ignored.
#[test]
fn f06_ac3_handles_unary_at_seed_and_ignores_nary() {
    let vars = vec![Variable::range("x", 1, 3), Variable::range("y", 1, 3)];
    let cs = vec![
        Constraint::Unary {
            var: 0,
            check: |v| v != 2,
            desc: "x != 2",
        },
        Constraint::Binary {
            a: 0,
            b: 1,
            check: |x, y| x != y,
            desc: "x != y",
        },
    ];
    let problem = ConstraintProblem::new(vars.clone(), cs);
    let mut domains: Vec<Vec<i64>> = vars.iter().map(|v| v.domain.clone()).collect();
    assert!(enforce_ac3(&problem, &mut domains));
    assert_eq!(domains[0], vec![1, 3], "unary x != 2 removes 2");
    assert_eq!(domains[1], vec![1, 2, 3]);

    // A unary filter that empties a domain reports inconsistency.
    let vars2 = vec![Variable::range("x", 1, 3)];
    let cs2 = vec![Constraint::Unary {
        var: 0,
        check: |v| v > 5,
        desc: "x > 5",
    }];
    let p2 = ConstraintProblem::new(vars2.clone(), cs2);
    let mut d2: Vec<Vec<i64>> = vars2.iter().map(|v| v.domain.clone()).collect();
    assert!(!enforce_ac3(&p2, &mut d2));

    // Unary pruning feeds into binary arcs: x > 1, x < y, both {1,2,3}.
    let vars3 = vec![Variable::range("x", 1, 3), Variable::range("y", 1, 3)];
    let cs3 = vec![
        Constraint::Unary {
            var: 0,
            check: |v| v > 1,
            desc: "x > 1",
        },
        Constraint::Binary {
            a: 0,
            b: 1,
            check: |x, y| x < y,
            desc: "x < y",
        },
    ];
    let p3 = ConstraintProblem::new(vars3.clone(), cs3);
    let mut d3: Vec<Vec<i64>> = vars3.iter().map(|v| v.domain.clone()).collect();
    assert!(enforce_ac3(&p3, &mut d3));
    assert_eq!(d3[0], vec![2]);
    assert_eq!(d3[1], vec![3]);

    // Nary is documented as ignored by AC-3 (leaf-only).
    let vars4 = vec![Variable::range("x", 1, 2), Variable::range("y", 1, 2)];
    let cs4 = vec![Constraint::Nary {
        vars: vec![0, 1],
        check: |v| v[0] == v[1],
        desc: "x == y",
    }];
    let p4 = ConstraintProblem::new(vars4.clone(), cs4);
    let mut d4: Vec<Vec<i64>> = vars4.iter().map(|v| v.domain.clone()).collect();
    assert!(enforce_ac3(&p4, &mut d4));
    assert_eq!(d4[0], vec![1, 2]);
    assert_eq!(d4[1], vec![1, 2]);
}

/// F7: CSP modules are covered by deny(missing_docs) and carry no scratch notes.
#[test]
fn f07_csp_modules_enforce_docs_and_have_no_scratch_notes() {
    for (name, src) in [
        ("csp.rs", include_str!("../src/csp.rs")),
        ("ac3.rs", include_str!("../src/ac3.rs")),
        ("backtracking.rs", include_str!("../src/backtracking.rs")),
        ("puzzle.rs", include_str!("../src/puzzle.rs")),
        ("sudoku.rs", include_str!("../src/sudoku.rs")),
        ("cdcl.rs", include_str!("../src/cdcl.rs")),
    ] {
        assert!(
            !src.contains("allow(missing_docs)"),
            "{name} still opts out of missing_docs"
        );
        assert!(
            !src.contains("this doesn't work"),
            "{name} leaks scratch notes"
        );
        assert!(
            !src.contains("placeholder"),
            "{name} has a placeholder predicate"
        );
    }
    assert!(include_str!("../src/csp.rs").contains("/// A unary constraint check function pointer"));
}

/// F8: description and README present the CSP solver as a first-class feature.
#[test]
fn f08_metadata_and_readme_present_csp() {
    let description = env!("CARGO_PKG_DESCRIPTION");
    let lowered = description.to_lowercase();
    assert!(
        lowered.contains("csp") || lowered.contains("constraint satisfaction"),
        "description should mention the CSP solver: {description}"
    );
    let readme = include_str!("../README.md");
    assert!(
        readme.contains("Constraint satisfaction"),
        "README should have a CSP section"
    );
    assert!(readme.contains("nqueens_problem"));
    assert!(readme.contains("try_solve_sudoku"));
    assert!(readme.contains("Latest release: **0.3.2**"));
}

/// F9: SolverStats::backtracks counts leaf rejections, not only FC wipeouts.
#[test]
fn f09_backtracks_counts_leaf_failures() {
    // x, y in {1,2}, one Nary x != y: (1,1) is rejected at the leaf, then (1,2) succeeds.
    let vars = vec![
        Variable::new("x", vec![1, 2]),
        Variable::new("y", vec![1, 2]),
    ];
    let cs = vec![Constraint::Nary {
        vars: vec![0, 1],
        check: |v| v[0] != v[1],
        desc: "x != y",
    }];
    let p = ConstraintProblem::new(vars, cs);
    let (sol, stats) = solve_with_stats(&p, &SolverConfig::default());
    let sol = solved(&p, sol);
    assert_ne!(sol[&0], sol[&1]);
    assert_eq!(stats.nodes_visited, 3);
    assert_eq!(
        stats.backtracks, 1,
        "leaf rejection must count as a backtrack"
    );

    // 4-queens backtracks too; previously reported 0.
    let p4 = nqueens_problem(4);
    let (sol4, stats4) = solve_with_stats(&p4, &SolverConfig::default());
    let sol4 = solved(&p4, sol4);
    assert_eq!(sol4.len(), 4);
    assert!(stats4.backtracks > 0);
    assert!(stats4.summary().contains("backtracks="));
}

/// F10: is_satisfied returns false on partial maps; is_consistent documents its Nary skip.
#[test]
fn f10_partial_assignments_do_not_panic_or_lie() {
    let vars = vec![Variable::range("x", 1, 3)];
    let cs = vec![Constraint::Unary {
        var: 0,
        check: |v| v > 0,
        desc: "positive",
    }];
    let p = ConstraintProblem::new(vars, cs);
    let empty: HashMap<usize, i64> = HashMap::new();
    assert!(
        !p.is_satisfied(&empty),
        "partial map returns false, no panic"
    );
    let complete: HashMap<usize, i64> = [(0, 1)].into_iter().collect();
    assert!(p.is_satisfied(&complete));

    // A map missing one variable of a binary problem is not satisfied.
    let vars = vec![Variable::range("x", 1, 2), Variable::range("y", 1, 2)];
    let p = ConstraintProblem::new(
        vars,
        vec![Constraint::Binary {
            a: 0,
            b: 1,
            check: |a, b| a != b,
            desc: "!=",
        }],
    );
    let partial: HashMap<usize, i64> = [(0, 1)].into_iter().collect();
    assert!(!p.is_satisfied(&partial));

    // is_consistent skips a Nary until all of its variables are assigned (documented).
    let vars = vec![Variable::range("x", 1, 2), Variable::range("y", 1, 2)];
    let cs = vec![Constraint::Nary {
        vars: vec![0, 1],
        check: |v| v[0] == v[1],
        desc: "x == y",
    }];
    let p = ConstraintProblem::new(vars, cs);
    assert!(
        p.is_consistent(&[(0, 1)]),
        "Nary is uncheckable on a partial assignment"
    );
    assert!(
        !p.is_consistent(&[(0, 1), (1, 2)]),
        "Nary is checked once all variables are assigned"
    );
}

/// README CSP example (kept in sync with the README code block).
#[test]
fn readme_csp_example_runs() {
    let nqueens = nqueens_problem(8);
    let (solution, stats) = solve_with_stats(&nqueens, &SolverConfig::default());
    assert!(solution.is_some());
    let _ = (stats.nodes_visited, stats.backtracks);

    let colours = solve_graph_coloring(&[(0, 1), (1, 2)], 2);
    assert_eq!(colours.unwrap().len(), 3);

    let diagonal = ConstraintProblem::queen_diag(4);
    assert_eq!(diagonal.len(), 6);

    assert!(try_solve_sudoku("too short").is_err());
    let board = "534..891267.1..34.1983425.....7.14..4.685.79..13924856.615372842.7419.35..52.61..";
    let solved = try_solve_sudoku(board).unwrap().unwrap();
    assert_eq!(solved.len(), 81);
    assert!(!solved.contains('.'));
}
