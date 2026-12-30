//! AC-3 arc consistency algorithm.
use crate::csp::{Constraint, ConstraintProblem};
use std::collections::VecDeque;

type Domain = Vec<i64>;

/// Enforce arc consistency on unary and binary constraints.
///
/// Unary constraints are applied first: values that fail the predicate are removed from
/// their variable's domain. Binary constraints are then revised pairwise until no arc
/// changes or a domain becomes empty.
///
/// [`Constraint::Nary`] constraints are **ignored** here: an n-ary predicate cannot be
/// evaluated on a partial assignment. The built-in solvers still check them at complete
/// assignments (leaf-only). Returns `false` if any domain becomes empty (unsatisfiable).
///
/// # Example
///
/// ```
/// use constraint_theory_core::ac3::enforce_ac3;
/// use constraint_theory_core::csp::{Constraint, ConstraintProblem, Variable};
///
/// let vars = vec![Variable::range("x", 1, 3), Variable::range("y", 1, 3)];
/// let constraints = vec![
///     Constraint::Unary { var: 0, check: |v| v != 2, desc: "x != 2" },
///     Constraint::Binary { a: 0, b: 1, check: |x, y| x != y, desc: "x != y" },
/// ];
/// let problem = ConstraintProblem::new(vars.clone(), constraints);
/// let mut domains: Vec<Vec<i64>> = vars.iter().map(|v| v.domain.clone()).collect();
/// assert!(enforce_ac3(&problem, &mut domains));
/// assert_eq!(domains[0], vec![1, 3]); // x = 2 removed by the unary constraint
/// ```
pub fn enforce_ac3(problem: &ConstraintProblem, domains: &mut [Domain]) -> bool {
    // Unary constraints: cheap domain filtering at the seed.
    for c in &problem.constraints {
        if let Constraint::Unary { var, check, .. } = c {
            domains[*var].retain(|&v| check(v));
            if domains[*var].is_empty() {
                return false;
            }
        }
    }

    let mut queue: VecDeque<(usize, usize)> = VecDeque::new();

    // Seed queue with all binary constraint arcs.
    for c in &problem.constraints {
        if let Constraint::Binary { a, b, .. } = c {
            queue.push_back((*a, *b));
            queue.push_back((*b, *a));
        }
    }

    while let Some((xi, xj)) = queue.pop_front() {
        if revise(problem, domains, xi, xj) {
            if domains[xi].is_empty() {
                return false; // inconsistency
            }
            // All neighbors of xi (except xj) need rechecking.
            for c in &problem.constraints {
                if let Constraint::Binary { a, b, .. } = c {
                    if *a == xi && *b != xj {
                        queue.push_back((*b, *a));
                    } else if *b == xi && *a != xj {
                        queue.push_back((*a, *b));
                    }
                }
            }
        }
    }
    true
}

/// Remove values from domain[xi] that have no support in domain[xj].
/// Returns true if domain[xi] was pruned.
fn revise(problem: &ConstraintProblem, domains: &mut [Domain], xi: usize, xj: usize) -> bool {
    let before = domains[xi].len();
    let xj_domain = domains[xj].clone();
    domains[xi].retain(|&vx| {
        xj_domain
            .iter()
            .any(|&vy| problem.pair_consistent(xi, vx, xj, vy))
    });
    domains[xi].len() != before
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::csp::{lt_fn, neq_fn, Constraint, ConstraintProblem, Variable};

    #[test]
    fn test_ac3_basic() {
        // Two vars: x != y
        let vars = vec![Variable::range("x", 1, 3), Variable::range("y", 1, 3)];
        let cs = vec![Constraint::Binary {
            a: 0,
            b: 1,
            check: neq_fn,
            desc: "!=",
        }];
        let problem = ConstraintProblem::new(vars.clone(), cs);
        let mut domains: Vec<Domain> = vars.iter().map(|v| v.domain.clone()).collect();
        assert!(enforce_ac3(&problem, &mut domains));
        // x and y still have all values (each value has support)
        assert_eq!(domains[0].len(), 3);
        assert_eq!(domains[1].len(), 3);
    }

    #[test]
    fn test_ac3_unsat() {
        // Two vars with domains {1}, {1}, and x != y
        let vars = vec![Variable::new("x", vec![1]), Variable::new("y", vec![1])];
        let cs = vec![Constraint::Binary {
            a: 0,
            b: 1,
            check: neq_fn,
            desc: "!=",
        }];
        let problem = ConstraintProblem::new(vars.clone(), cs);
        let mut domains: Vec<Domain> = vars.iter().map(|v| v.domain.clone()).collect();
        assert!(!enforce_ac3(&problem, &mut domains));
        assert!(domains[0].is_empty());
    }

    #[test]
    fn test_ac3_prunes() {
        // x in {1,2,3}, y in {2,3,4}, constraint x < y
        // x=3 HAS support (y=4), so no pruning
        let vars = vec![
            Variable::new("x", vec![1, 2, 3]),
            Variable::new("y", vec![2, 3, 4]),
        ];
        let cs = vec![Constraint::Binary {
            a: 0,
            b: 1,
            check: lt_fn,
            desc: "<",
        }];
        let problem = ConstraintProblem::new(vars.clone(), cs);
        let mut domains: Vec<Domain> = vars.iter().map(|v| v.domain.clone()).collect();
        assert!(enforce_ac3(&problem, &mut domains));
        assert_eq!(domains[0], vec![1, 2, 3]);
        assert_eq!(domains[1], vec![2, 3, 4]);
    }

    #[test]
    fn test_ac3_unary_filters() {
        let vars = vec![Variable::range("x", 1, 3)];
        let cs = vec![Constraint::Unary {
            var: 0,
            check: |v| v != 2,
            desc: "x != 2",
        }];
        let problem = ConstraintProblem::new(vars.clone(), cs);
        let mut domains: Vec<Domain> = vars.iter().map(|v| v.domain.clone()).collect();
        assert!(enforce_ac3(&problem, &mut domains));
        assert_eq!(domains[0], vec![1, 3]);
    }
}
