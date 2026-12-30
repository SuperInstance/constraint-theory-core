//! Every solver against brute force, on small random problems.
//!
//! A solver may be slow. It may not call a solvable problem unsolvable, or return an
//! assignment that breaks a constraint.

use constraint_theory_core::ac3::enforce_ac3;
use constraint_theory_core::backtracking::*;
use constraint_theory_core::cdcl::{Clause, Lit, SATProblem, CDCL};
use constraint_theory_core::csp::{Constraint, ConstraintProblem, SolverConfig, Variable};
use std::collections::HashMap;

/// xorshift: deterministic, so a failure names a seed that reproduces it.
struct Rng(u64);
impl Rng {
    fn below(&mut self, n: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0 % n
    }
}

/// A binary predicate and its short name.
type BinaryCase = (fn(i64, i64) -> bool, &'static str);

/// Several of these are not symmetric, which is what tells `check(a, b)` from `check(b, a)`.
const BINARY: [BinaryCase; 6] = [
    (|a, b| a < b, "<"),
    (|a, b| a <= b, "<="),
    (|a, b| a != b, "!="),
    (|a, b| a == b, "=="),
    (|a, b| a == b + 1, "successor"),
    (|a, b| (a + 2 * b) % 3 != 0, "a+2b mod 3"),
];

fn random_csp(rng: &mut Rng) -> ConstraintProblem {
    let n = 2 + rng.below(3) as usize;
    let vars = (0..n)
        .map(|i| Variable::range(&format!("v{i}"), 0, rng.below(4) as i64))
        .collect();
    let constraints = (0..1 + rng.below(6))
        .map(|_| {
            let a = rng.below(n as u64) as usize;
            let b = (a + 1 + rng.below(n as u64 - 1) as usize) % n;
            match rng.below(8) {
                0 => Constraint::Unary {
                    var: a,
                    check: |v| v != 1,
                    desc: "!= 1",
                },
                1 => Constraint::Nary {
                    vars: (0..n).collect(),
                    check: |v| v.iter().sum::<i64>() % 2 == 0,
                    desc: "even sum",
                },
                _ => {
                    let (check, desc) = BINARY[rng.below(6) as usize];
                    Constraint::Binary { a, b, check, desc }
                }
            }
        })
        .collect();
    ConstraintProblem::new(vars, constraints)
}

fn solutions(p: &ConstraintProblem) -> Vec<HashMap<usize, i64>> {
    let total: usize = p.variables.iter().map(|v| v.domain.len()).product();
    (0..total)
        .map(|mut k| {
            p.variables
                .iter()
                .enumerate()
                .map(|(i, v)| {
                    let value = v.domain[k % v.domain.len()];
                    k /= v.domain.len();
                    (i, value)
                })
                .collect()
        })
        .filter(|a| p.is_satisfied(a))
        .collect()
}

#[test]
fn every_csp_solver_agrees_with_brute_force() {
    let mut wrong: HashMap<&str, u32> = HashMap::new();
    for seed in 1..=4000 {
        let p = random_csp(&mut Rng(seed * 0x9E37_79B9));
        let all = solutions(&p);
        let no_ac3 = SolverConfig {
            use_ac3: false,
            ..SolverConfig::default()
        };
        let no_fc = SolverConfig {
            use_forward_checking: false,
            ..SolverConfig::default()
        };
        for (name, found) in [
            ("bt", solve_bt(&p)),
            ("mrv", solve_bt_mrv(&p)),
            ("fc", solve_bt_fc(&p)),
            ("mac", solve_bt_mac(&p)),
            ("stats", solve_with_stats(&p, &SolverConfig::default()).0),
            ("stats, no ac3", solve_with_stats(&p, &no_ac3).0),
            ("stats, no fc", solve_with_stats(&p, &no_fc).0),
        ] {
            let ok = match &found {
                Some(a) => all.contains(a),
                None => all.is_empty(),
            };
            if !ok {
                *wrong.entry(name).or_default() += 1;
            }
        }
    }
    assert!(wrong.is_empty(), "wrong answers out of 4000: {wrong:?}");
}

#[test]
fn an_empty_domain_has_no_solution() {
    let p = ConstraintProblem::new(
        vec![Variable::new("x", vec![]), Variable::range("y", 0, 1)],
        vec![],
    );
    for found in [
        solve_bt(&p),
        solve_bt_mrv(&p),
        solve_bt_fc(&p),
        solve_bt_mac(&p),
    ] {
        assert!(found.is_none());
    }
}

/// The smallest case that used to fail: x < y and x != y, declared from opposite ends.
#[test]
fn two_constraints_on_one_pair_both_count() {
    let p = ConstraintProblem::new(
        vec![Variable::range("y", 0, 1), Variable::range("x", 0, 1)],
        vec![
            constraint_theory_core::csp::lt(1, 0),
            constraint_theory_core::csp::neq(0, 1),
        ],
    );
    let expected: HashMap<usize, i64> = [(0, 1), (1, 0)].into();
    assert_eq!(solve_bt_fc(&p), Some(expected.clone()));
    assert_eq!(solve_bt_mac(&p), Some(expected));
}

#[test]
fn ac3_never_prunes_a_value_some_solution_uses() {
    for seed in 1..=4000 {
        let p = random_csp(&mut Rng(seed * 0x9E37_79B9));
        let mut domains: Vec<Vec<i64>> = p.variables.iter().map(|v| v.domain.clone()).collect();
        let consistent = enforce_ac3(&p, &mut domains);
        for s in solutions(&p) {
            assert!(consistent, "seed {seed}: solvable, reported inconsistent");
            for (var, value) in &s {
                assert!(domains[*var].contains(value), "seed {seed}: lost {value}");
            }
        }
    }
}

#[test]
fn cdcl_agrees_with_brute_force() {
    let (mut wrong_unsat, mut bad_model, mut unsat) = (0, 0, 0);
    for seed in 1..=4000u64 {
        let mut rng = Rng(seed * 0x9E37_79B9);
        let vars = 3 + rng.below(4) as i64;
        let clauses: Vec<Vec<i64>> = (0..4 + rng.below(26))
            .map(|_| {
                (0..1 + rng.below(3))
                    .map(|_| (1 + rng.below(vars as u64) as i64) * [1, -1][rng.below(2) as usize])
                    .collect()
            })
            .collect();
        let holds = |value: &dyn Fn(i64) -> bool| {
            clauses
                .iter()
                .all(|c| c.iter().any(|&l| value(l.abs()) == (l > 0)))
        };
        let satisfiable = (0..1i64 << vars).any(|m| holds(&|v| m >> (v - 1) & 1 == 1));
        unsat += u32::from(!satisfiable);
        let problem = SATProblem::new(
            clauses
                .iter()
                .map(|c| Clause::new(c.iter().map(|&l| Lit(l)).collect()))
                .collect(),
        );
        match CDCL::new(&problem).solve() {
            Some(m) => bad_model += u32::from(!holds(&|v| m.get(&v).copied().unwrap_or(false))),
            None => wrong_unsat += u32::from(satisfiable),
        }
    }
    assert!(unsat > 500, "the sample should contain both kinds: {unsat}");
    assert_eq!(
        (wrong_unsat, bad_model),
        (0, 0),
        "(solvable called unsolvable, models that break a clause) out of 4000"
    );
}
