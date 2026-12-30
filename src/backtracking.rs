//! Backtracking search with heuristics (MRV, LCV, FC, AC-3/MAC).
//!
//! [`solve_with_stats`] dispatches on [`SolverConfig`]. All strategies return a complete
//! assignment; `Nary` constraints are checked only at leaves.
use crate::ac3;
use crate::csp::{Constraint::Binary, ConstraintProblem, SolverConfig, SolverStats};
use std::collections::HashMap;
use std::time::Instant;

type Domain = Vec<i64>;

/// Solve with basic chronological backtracking.
pub fn solve_bt(problem: &ConstraintProblem) -> Option<HashMap<usize, i64>> {
    let mut stats = SolverStats::new();
    let mut domains: Vec<Domain> = problem.variables.iter().map(|v| v.domain.clone()).collect();
    let order: Vec<usize> = (0..problem.var_count()).collect();
    backtrack(problem, &mut domains, &order, 0, &mut stats, false)
}

/// Solve with MRV heuristic.
pub fn solve_bt_mrv(problem: &ConstraintProblem) -> Option<HashMap<usize, i64>> {
    let mut stats = SolverStats::new();
    let mut domains: Vec<Domain> = problem.variables.iter().map(|v| v.domain.clone()).collect();
    backtrack_mrv(problem, &mut domains, &mut stats)
}

/// Solve with forward checking (root AC-3, MRV, forward checking and LCV value ordering).
pub fn solve_bt_fc(problem: &ConstraintProblem) -> Option<HashMap<usize, i64>> {
    let mut stats = SolverStats::new();
    let mut domains: Vec<Domain> = problem.variables.iter().map(|v| v.domain.clone()).collect();
    // AC-3 preprocessing
    if !ac3::enforce_ac3(problem, &mut domains) {
        return None;
    }
    backtrack_mrv_fc(problem, &mut domains, &mut stats, true)
}

/// Solve with Maintaining Arc Consistency (MAC): root AC-3 and AC-3 at every node.
pub fn solve_bt_mac(problem: &ConstraintProblem) -> Option<HashMap<usize, i64>> {
    let mut stats = SolverStats::new();
    let mut domains: Vec<Domain> = problem.variables.iter().map(|v| v.domain.clone()).collect();
    if !ac3::enforce_ac3(problem, &mut domains) {
        return None;
    }
    backtrack_mac(problem, &mut domains, &mut stats)
}

/// Collect solver stats for a run, honouring every flag of `config`.
///
/// - `use_ac3` runs AC-3 once at the root.
/// - `use_mrv` selects MRV variable ordering; when `false`, variables are assigned in
///   declaration order.
/// - `use_forward_checking` prunes unassigned neighbour domains after each assignment;
///   honoured with or without `use_mrv`.
/// - `use_lcv` orders values by least-constraining; when `false`, values are tried in
///   domain order.
pub fn solve_with_stats(
    problem: &ConstraintProblem,
    config: &SolverConfig,
) -> (Option<HashMap<usize, i64>>, SolverStats) {
    let start = Instant::now();
    let mut stats = SolverStats::new();
    let mut domains: Vec<Domain> = problem.variables.iter().map(|v| v.domain.clone()).collect();

    if config.use_ac3 {
        stats.propagations += 1;
        if !ac3::enforce_ac3(problem, &mut domains) {
            stats.elapsed = start.elapsed();
            return (None, stats);
        }
    }

    let result = if config.use_mrv && config.use_forward_checking {
        backtrack_mrv_fc(problem, &mut domains, &mut stats, config.use_lcv)
    } else if config.use_mrv {
        backtrack_mrv_no_fc(problem, &mut domains, &mut stats, config.use_lcv)
    } else {
        let order: Vec<usize> = (0..problem.var_count()).collect();
        backtrack(
            problem,
            &mut domains,
            &order,
            0,
            &mut stats,
            config.use_forward_checking,
        )
    };

    stats.elapsed = start.elapsed();
    (result, stats)
}

// ---- Internal backtrack drivers ----
//
// Backtrack counting convention: `backtracks` is incremented once for every value
// trial that is abandoned, including leaf rejections (a recursive call returning
// `None`). `complete` itself does not touch stats.

/// The assignment, once no domain has a choice left. `None` if a domain is empty or a
/// constraint is broken.
fn complete(problem: &ConstraintProblem, domains: &[Domain]) -> Option<HashMap<usize, i64>> {
    let result = domains
        .iter()
        .enumerate()
        .map(|(i, d)| d.first().map(|&v| (i, v)))
        .collect::<Option<HashMap<usize, i64>>>()?;
    problem.is_satisfied(&result).then_some(result)
}

/// Order the values of `var` by least-constraining (fewest conflicts) when `use_lcv`.
fn ordered_values(
    problem: &ConstraintProblem,
    domains: &[Domain],
    var: usize,
    use_lcv: bool,
    allow_lcv: bool,
) -> Vec<i64> {
    if use_lcv && allow_lcv {
        let mut scored: Vec<(i64, usize)> = domains[var]
            .iter()
            .map(|&v| {
                let conflicts = count_conflicts(problem, domains, var, v);
                (v, conflicts)
            })
            .collect();
        scored.sort_by_key(|&(_, c)| c);
        scored.into_iter().map(|(v, _)| v).collect()
    } else {
        domains[var].clone()
    }
}

/// Simple chronological backtracking, optionally with forward checking.
fn backtrack(
    problem: &ConstraintProblem,
    domains: &mut [Domain],
    order: &[usize],
    idx: usize,
    stats: &mut SolverStats,
    use_fc: bool,
) -> Option<HashMap<usize, i64>> {
    if idx == order.len() {
        // Full assignment — verify all constraints. The caller counts the failure.
        return complete(problem, domains);
    }

    let var = order[idx];
    for &val in &domains[var].clone() {
        stats.nodes_visited += 1;
        let pair = (var, val);
        if !problem.is_consistent(&[pair]) {
            stats.backtracks += 1;
            continue;
        }
        let saved_domains: Vec<Domain> = if use_fc { domains.to_vec() } else { Vec::new() };
        let saved = domains[var].clone();
        domains[var] = vec![val];

        let mut consistent = true;
        if use_fc {
            for neighbor in 0..domains.len() {
                if neighbor == var || domains[neighbor].len() <= 1 {
                    continue;
                }
                forward_check(problem, domains, var, neighbor);
                stats.propagations += 1;
                if domains[neighbor].is_empty() {
                    consistent = false;
                    break;
                }
            }
        }

        if consistent {
            if let Some(rest) = backtrack(problem, domains, order, idx + 1, stats, use_fc) {
                return Some(rest);
            }
        }
        stats.backtracks += 1;

        if use_fc {
            for (d, s) in domains.iter_mut().zip(saved_domains.iter()) {
                *d = s.clone();
            }
        } else {
            domains[var] = saved;
        }
    }
    None
}

/// MRV-based backtracking (no forward checking).
fn backtrack_mrv(
    problem: &ConstraintProblem,
    domains: &mut [Domain],
    stats: &mut SolverStats,
) -> Option<HashMap<usize, i64>> {
    // Find unassigned var with smallest domain
    let unassigned: Vec<usize> = (0..domains.len())
        .filter(|&i| domains[i].len() > 1)
        .collect();

    if unassigned.is_empty() {
        return complete(problem, domains);
    }

    let var = *unassigned.iter().min_by_key(|&&i| domains[i].len())?;

    for &val in &domains[var].clone() {
        stats.nodes_visited += 1;
        if !problem.is_consistent(&[(var, val)]) {
            stats.backtracks += 1;
            continue;
        }

        // Assign by reducing domain to single value
        let saved = domains[var].clone();
        domains[var] = vec![val];

        if let Some(mut result) = backtrack_mrv(problem, domains, stats) {
            result.insert(var, val);
            return Some(result);
        }
        stats.backtracks += 1;

        domains[var] = saved;
    }
    None
}

/// MRV with forward checking (FC).
fn backtrack_mrv_fc(
    problem: &ConstraintProblem,
    domains: &mut [Domain],
    stats: &mut SolverStats,
    use_lcv: bool,
) -> Option<HashMap<usize, i64>> {
    let unassigned: Vec<usize> = (0..domains.len())
        .filter(|&i| domains[i].len() > 1)
        .collect();

    if unassigned.is_empty() {
        return complete(problem, domains);
    }

    let var = *unassigned.iter().min_by_key(|&&i| domains[i].len())?;
    let values = ordered_values(problem, domains, var, use_lcv, unassigned.len() > 1);

    for &val in &values {
        stats.nodes_visited += 1;

        // Save state
        let saved_domains: Vec<Domain> = domains.to_vec();

        // Assign var = val
        domains[var] = vec![val];

        // Forward check: prune neighbors
        let mut consistent = true;
        for neighbor in &unassigned {
            if *neighbor == var {
                continue;
            }
            forward_check(problem, domains, var, *neighbor);
            stats.propagations += 1;
            if domains[*neighbor].is_empty() {
                consistent = false;
                break;
            }
        }

        if consistent {
            if let Some(mut result) = backtrack_mrv_fc(problem, domains, stats, use_lcv) {
                result.insert(var, val);
                return Some(result);
            }
        }
        stats.backtracks += 1;

        // Restore
        for (d, s) in domains.iter_mut().zip(saved_domains.iter()) {
            *d = s.clone();
        }
    }
    None
}

/// MRV backtracking without forward checking (keeps domains).
fn backtrack_mrv_no_fc(
    problem: &ConstraintProblem,
    domains: &mut [Domain],
    stats: &mut SolverStats,
    use_lcv: bool,
) -> Option<HashMap<usize, i64>> {
    let unassigned: Vec<usize> = (0..domains.len())
        .filter(|&i| domains[i].len() > 1)
        .collect();

    if unassigned.is_empty() {
        return complete(problem, domains);
    }

    let var = *unassigned.iter().min_by_key(|&&i| domains[i].len())?;
    let values = ordered_values(problem, domains, var, use_lcv, unassigned.len() > 1);

    for &val in &values {
        stats.nodes_visited += 1;
        if !problem.is_consistent(&[(var, val)]) {
            stats.backtracks += 1;
            continue;
        }

        let saved = domains[var].clone();
        domains[var] = vec![val];

        if let Some(mut result) = backtrack_mrv_no_fc(problem, domains, stats, use_lcv) {
            result.insert(var, val);
            return Some(result);
        }
        stats.backtracks += 1;

        domains[var] = saved;
    }
    None
}

/// MAC: MRV + AC-3 at each node.
fn backtrack_mac(
    problem: &ConstraintProblem,
    domains: &mut [Domain],
    stats: &mut SolverStats,
) -> Option<HashMap<usize, i64>> {
    let unassigned: Vec<usize> = (0..domains.len())
        .filter(|&i| domains[i].len() > 1)
        .collect();

    if unassigned.is_empty() {
        return complete(problem, domains);
    }

    let var = *unassigned.iter().min_by_key(|&&i| domains[i].len())?;

    for &val in &domains[var].clone() {
        stats.nodes_visited += 1;

        let saved_domains: Vec<Domain> = domains.to_vec();
        domains[var] = vec![val];

        stats.propagations += 1;
        if ac3::enforce_ac3(problem, domains) {
            if let Some(mut result) = backtrack_mac(problem, domains, stats) {
                result.insert(var, val);
                return Some(result);
            }
        }
        stats.backtracks += 1;

        for (d, s) in domains.iter_mut().zip(saved_domains.iter()) {
            *d = s.clone();
        }
    }
    None
}

/// Forward check: remove values from domains[b] incompatible with domains[a] (now fixed).
/// Returns true if domain was pruned.
fn forward_check(problem: &ConstraintProblem, domains: &mut [Domain], a: usize, b: usize) -> bool {
    let a_val = domains[a][0]; // a is assigned to single value
    let old_len = domains[b].len();
    domains[b].retain(|&vb| problem.pair_consistent(a, a_val, b, vb));
    domains[b].len() != old_len
}

/// Count how many values in neighbor domains would be eliminated if var = val.
fn count_conflicts(problem: &ConstraintProblem, domains: &[Domain], var: usize, val: i64) -> usize {
    let mut conflicts = 0;
    for c in &problem.constraints {
        if let Binary { a, b, check, .. } = c {
            conflicts += if *a == var {
                domains[*b].iter().filter(|&&ov| !check(val, ov)).count()
            } else if *b == var {
                domains[*a].iter().filter(|&&ov| !check(ov, val)).count()
            } else {
                0
            };
        }
    }
    conflicts
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::csp::{neq_fn, Constraint, ConstraintProblem, SolverConfig, Variable};

    fn simple_problem() -> ConstraintProblem {
        // x != y, x in {1,2}, y in {1,2}
        let vars = vec![
            Variable::new("x", vec![1, 2]),
            Variable::new("y", vec![1, 2]),
        ];
        let cs = vec![Constraint::Binary {
            a: 0,
            b: 1,
            check: neq_fn,
            desc: "!=",
        }];
        ConstraintProblem::new(vars, cs)
    }

    #[test]
    fn test_solve_bt_basic() {
        let p = simple_problem();
        let result = solve_bt(&p);
        assert!(result.is_some());
        let r = result.unwrap();
        assert_ne!(r[&0], r[&1]);
    }

    #[test]
    fn test_solve_mrv() {
        let p = simple_problem();
        let result = solve_bt_mrv(&p);
        assert!(result.is_some());
    }

    #[test]
    fn test_solve_fc() {
        let p = simple_problem();
        let result = solve_bt_fc(&p);
        assert!(result.is_some());
    }

    #[test]
    fn test_solve_mac() {
        let p = simple_problem();
        let result = solve_bt_mac(&p);
        assert!(result.is_some());
    }

    #[test]
    fn test_unsat() {
        // x != y, x == 1, y == 1
        let vars = vec![Variable::new("x", vec![1]), Variable::new("y", vec![1])];
        let cs = vec![Constraint::Binary {
            a: 0,
            b: 1,
            check: neq_fn,
            desc: "!=",
        }];
        let p = ConstraintProblem::new(vars, cs);
        assert!(solve_bt(&p).is_none());
        assert!(solve_bt_mrv(&p).is_none());
        assert!(solve_bt_fc(&p).is_none());
        assert!(solve_bt_mac(&p).is_none());
    }

    #[test]
    fn test_with_stats() {
        let p = simple_problem();
        let config = SolverConfig::default();
        let (result, stats) = solve_with_stats(&p, &config);
        assert!(result.is_some());
        assert!(stats.nodes_visited > 0);
    }
}
