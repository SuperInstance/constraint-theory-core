//! Schedule a small show build with ordering constraints, then find out why a tighter one fails.
//!
//! Run with: `cargo run --example scheduling`

use constraint_theory_core::backtracking::solve_bt_fc;
use constraint_theory_core::csp::{lt, neq, ConstraintProblem, Variable};

const JOBS: [&str; 5] = [
    "rig truss",
    "hang lights",
    "hang lasers",
    "focus",
    "laser safety check",
];

/// Each job gets an hour from 0 to `hours - 1`.
fn build(hours: i64) -> ConstraintProblem {
    let vars = JOBS
        .iter()
        .map(|j| Variable::range(j, 0, hours - 1))
        .collect();
    ConstraintProblem::new(
        vars,
        vec![
            lt(0, 1),  // truss before lights
            lt(0, 2),  // truss before lasers
            neq(1, 2), // one lift: lights and lasers cannot go up together
            lt(1, 3),  // lights before focus
            lt(2, 4),  // lasers before their safety check
            neq(3, 4), // focus needs people under the rig, the safety check needs nobody there
        ],
    )
}

fn main() {
    for hours in [5, 4, 3] {
        match solve_bt_fc(&build(hours)) {
            Some(plan) => {
                println!("{hours} hours is enough:");
                let mut jobs: Vec<_> = plan.iter().collect();
                jobs.sort_by_key(|(job, hour)| (**hour, **job));
                for (job, hour) in jobs {
                    println!("  hour {hour}: {}", JOBS[*job]);
                }
            }
            None => println!("{hours} hours is not enough: no order satisfies every constraint"),
        }
    }
}
