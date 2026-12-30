//! Core constraint satisfaction types.
//!
//! Constraints use plain `fn` pointers (no captures), so they stay `Clone` and `Send`.
//!
//! **Propagation:** [`Constraint::Unary`] and [`Constraint::Binary`] constraints are
//! propagated by AC-3 ([`crate::ac3::enforce_ac3`]) and forward checking, and are checked
//! as soon as the variables they mention are assigned. [`Constraint::Nary`] constraints
//! cannot be evaluated on a partial assignment: they are **leaf-only** and are checked
//! only once every variable they reference is assigned (see
//! [`ConstraintProblem::is_consistent`]).
use std::collections::HashMap;
use std::fmt;

/// A named variable with a finite integer domain.
#[derive(Clone, Debug)]
pub struct Variable {
    /// Variable name (unique within a [`ConstraintProblem`]).
    pub name: String,
    /// The finite list of values the variable may take.
    pub domain: Vec<i64>,
}

impl Variable {
    /// Create a variable with the given name and domain.
    pub fn new(name: &str, domain: Vec<i64>) -> Self {
        Variable {
            name: name.to_string(),
            domain,
        }
    }

    /// Create a variable named `name` with every integer in `lo..=hi`.
    ///
    /// An empty range (`lo > hi`) produces an empty domain.
    pub fn range(name: &str, lo: i64, hi: i64) -> Self {
        Variable {
            name: name.to_string(),
            domain: (lo..=hi).collect(),
        }
    }
}

/// A unary constraint check function pointer (no captures allowed).
pub type UnaryCheck = fn(i64) -> bool;
/// A binary constraint check function pointer (no captures allowed).
pub type BinaryCheck = fn(i64, i64) -> bool;
/// An n-ary constraint check function pointer (no captures allowed).
pub type NaryCheck = fn(&[i64]) -> bool;

/// A constraint predicate.
///
/// Variants use `fn` pointers (not closures) so the type remains `Clone` and `Send`.
/// For constraints that need captured values, use `Nary` with a static fn that
/// accesses the data through the assignment slice directly, or encode the needed
/// value in the constraint structure itself.
///
/// `Unary` and `Binary` constraints are propagated incrementally. `Nary` constraints
/// are **leaf-only**: they are checked only when all of their variables are assigned.
#[derive(Clone)]
pub enum Constraint {
    /// A constraint on a single variable.
    Unary {
        /// Index of the constrained variable.
        var: usize,
        /// Predicate over the variable's value.
        check: UnaryCheck,
        /// Short description used by `Debug`.
        desc: &'static str,
    },
    /// A constraint on two variables.
    Binary {
        /// Index of the first variable.
        a: usize,
        /// Index of the second variable.
        b: usize,
        /// Predicate over `(value of a, value of b)`.
        check: BinaryCheck,
        /// Short description used by `Debug`.
        desc: &'static str,
    },
    /// A constraint on any number of variables. Checked only at complete assignments.
    Nary {
        /// Indices of the variables involved, in the order the check expects their values.
        vars: Vec<usize>,
        /// Predicate over the values of `vars` in order.
        check: NaryCheck,
        /// Short description used by `Debug`.
        desc: &'static str,
    },
}

impl fmt::Debug for Constraint {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Constraint::Unary { var, desc, .. } => write!(f, "Unary({}, {})", var, desc),
            Constraint::Binary { a, b, desc, .. } => write!(f, "Binary({}, {}, {})", a, b, desc),
            Constraint::Nary { vars, desc, .. } => write!(f, "Nary({:?}, {})", vars, desc),
        }
    }
}

impl Constraint {
    /// Return all variable indices referenced.
    pub fn vars(&self) -> Vec<usize> {
        match self {
            Constraint::Unary { var, .. } => vec![*var],
            Constraint::Binary { a, b, .. } => vec![*a, *b],
            Constraint::Nary { vars, .. } => vars.clone(),
        }
    }

    /// Whether the constraint involves the given variable.
    pub fn involves(&self, idx: usize) -> bool {
        self.vars().contains(&idx)
    }
}

/// A constraint satisfaction problem.
#[derive(Clone)]
pub struct ConstraintProblem {
    /// The variables, indexed by their position in this vector.
    pub variables: Vec<Variable>,
    /// The constraints over those variables.
    pub constraints: Vec<Constraint>,
    domain_index: HashMap<String, usize>,
}

impl ConstraintProblem {
    /// Create a problem from its variables and constraints.
    ///
    /// Variable names are indexed for [`var_index`](Self::var_index); if two variables
    /// share a name, the later one wins.
    pub fn new(variables: Vec<Variable>, constraints: Vec<Constraint>) -> Self {
        let mut domain_index = HashMap::new();
        for (i, v) in variables.iter().enumerate() {
            domain_index.insert(v.name.clone(), i);
        }
        ConstraintProblem {
            variables,
            constraints,
            domain_index,
        }
    }

    /// Look up a variable index by name.
    pub fn var_index(&self, name: &str) -> Option<usize> {
        self.domain_index.get(name).copied()
    }

    /// Check if a partial assignment satisfies all constraints it can evaluate.
    ///
    /// Unary constraints are checked when their variable is assigned, and binary
    /// constraints when both variables are assigned. A [`Constraint::Nary`] constraint is
    /// evaluated only once **every** variable it references is assigned; until then it is
    /// skipped (treated as consistent), because an n-ary predicate cannot be evaluated on
    /// a partial slice. Use [`is_satisfied`](Self::is_satisfied) for a full check.
    pub fn is_consistent(&self, assignment: &[(usize, i64)]) -> bool {
        let map: HashMap<usize, i64> = assignment.iter().copied().collect();
        for c in &self.constraints {
            match c {
                Constraint::Unary { var, check, .. } => {
                    if let Some(&v) = map.get(var) {
                        if !check(v) {
                            return false;
                        }
                    }
                }
                Constraint::Binary { a, b, check, .. } => {
                    if let (Some(&va), Some(&vb)) = (map.get(a), map.get(b)) {
                        if !check(va, vb) {
                            return false;
                        }
                    }
                }
                Constraint::Nary { vars, check, .. } => {
                    let vals: Vec<i64> = vars.iter().filter_map(|v| map.get(v).copied()).collect();
                    if vals.len() == vars.len() && !check(&vals) {
                        return false;
                    }
                }
            }
        }
        true
    }

    /// Do `a = va` and `b = vb` satisfy every binary constraint between the two?
    ///
    /// Each check gets its arguments in the order its constraint declared them, whichever
    /// way round the variables are given here, and all constraints on the pair are consulted.
    pub fn pair_consistent(&self, a: usize, va: i64, b: usize, vb: i64) -> bool {
        self.constraints.iter().all(|c| match c {
            Constraint::Binary {
                a: x, b: y, check, ..
            } => {
                if (*x, *y) == (a, b) {
                    check(va, vb)
                } else if (*x, *y) == (b, a) {
                    check(vb, va)
                } else {
                    true
                }
            }
            _ => true,
        })
    }

    /// Full check of a complete assignment.
    ///
    /// Returns `false` when any variable declared by the problem (or referenced by a
    /// constraint) is missing from `assignment`; a partial map never panics. Use
    /// [`is_consistent`](Self::is_consistent) to check a partial assignment.
    pub fn is_satisfied(&self, assignment: &HashMap<usize, i64>) -> bool {
        if (0..self.variables.len()).any(|i| !assignment.contains_key(&i)) {
            return false;
        }
        for c in &self.constraints {
            match c {
                Constraint::Unary { var, check, .. } => match assignment.get(var) {
                    Some(&v) => {
                        if !check(v) {
                            return false;
                        }
                    }
                    None => return false,
                },
                Constraint::Binary { a, b, check, .. } => {
                    match (assignment.get(a), assignment.get(b)) {
                        (Some(&va), Some(&vb)) => {
                            if !check(va, vb) {
                                return false;
                            }
                        }
                        _ => return false,
                    }
                }
                Constraint::Nary { vars, check, .. } => {
                    let mut vals = Vec::with_capacity(vars.len());
                    for v in vars {
                        match assignment.get(v) {
                            Some(&value) => vals.push(value),
                            None => return false,
                        }
                    }
                    if !check(&vals) {
                        return false;
                    }
                }
            }
        }
        true
    }

    /// Number of variables.
    pub fn var_count(&self) -> usize {
        self.variables.len()
    }

    /// Number of values in the domain of `var`.
    pub fn domain_size(&self, var: usize) -> usize {
        self.variables[var].domain.len()
    }

    /// The domain values of `var`, in order.
    pub fn domain_values(&self, var: usize) -> &[i64] {
        &self.variables[var].domain
    }

    /// All constraints that involve `var`.
    pub fn constraints_involving(&self, var: usize) -> Vec<&Constraint> {
        self.constraints
            .iter()
            .filter(|c| c.involves(var))
            .collect()
    }

    /// Build an all-different (pairwise !=) binary constraint set.
    pub fn all_diff(vars: &[usize]) -> Vec<Constraint> {
        let mut cs = Vec::new();
        for i in 0..vars.len() {
            for j in (i + 1)..vars.len() {
                let ai = vars[i];
                let aj = vars[j];
                cs.push(Constraint::Binary {
                    a: ai,
                    b: aj,
                    check: neq_fn,
                    desc: "alldiff",
                });
            }
        }
        cs
    }

    /// Build diagonal constraints for N-Queens: `|q_i - q_j| != |i - j|` for every pair
    /// `0 <= i < j < n`, where variable `k` is the column of the queen in row `k`.
    ///
    /// Each pair is encoded as a **binary** constraint whose predicate is selected from a
    /// table by `d = j - i`, so AC-3 and forward checking prune diagonal attacks at every
    /// node for `d <= 64`. Pairs with `d > 64` cannot be expressed as a non-capturing
    /// binary predicate, so when `n > 65` the returned list also contains one all-pairs
    /// [`Constraint::Nary`] over `0..n` using [`queen_diag_fn`]; that fallback is
    /// checked only at complete assignments. For `n <= 65` every returned constraint is
    /// `Binary`.
    pub fn queen_diag(n: usize) -> Vec<Constraint> {
        let mut cs = Vec::new();
        for i in 0..n {
            for j in (i + 1)..n {
                let d = j - i;
                // d >= 1, so d - 1 is in range for the 64-entry table.
                if let Some(&check) = QDIAG_CHECKS.get(d - 1) {
                    cs.push(Constraint::Binary {
                        a: i,
                        b: j,
                        check,
                        desc: "qdiag",
                    });
                }
            }
        }
        if n > QDIAG_CHECKS.len() + 1 {
            // Pairs further apart than 64 rows: fall back to one all-pairs Nary check,
            // which covers every pair and is evaluated only at complete assignments.
            cs.push(Constraint::Nary {
                vars: (0..n).collect(),
                check: queen_diag_fn,
                desc: "qdiag",
            });
        }
        cs
    }
}

/// Non-capturing fn pointers for binary constraints.
pub fn neq_fn(x: i64, y: i64) -> bool {
    x != y
}
/// Binary check `==`. Returns true when the two values are equal.
pub fn eq_fn(x: i64, y: i64) -> bool {
    x == y
}
/// Binary check `<`. Returns true when the first value is less than the second.
pub fn lt_fn(x: i64, y: i64) -> bool {
    x < y
}

macro_rules! qdiag_checks {
    ($($name:ident => $d:expr),* $(,)?) => {
        $(
            fn $name(x: i64, y: i64) -> bool {
                x.abs_diff(y) != $d
            }
        )*
        /// Diagonal predicates indexed by `d - 1` for `d = 1..=64`.
        static QDIAG_CHECKS: [BinaryCheck; 64] = [$($name),*];
    };
}

qdiag_checks! {
    qdiag_d1 => 1, qdiag_d2 => 2, qdiag_d3 => 3, qdiag_d4 => 4,
    qdiag_d5 => 5, qdiag_d6 => 6, qdiag_d7 => 7, qdiag_d8 => 8,
    qdiag_d9 => 9, qdiag_d10 => 10, qdiag_d11 => 11, qdiag_d12 => 12,
    qdiag_d13 => 13, qdiag_d14 => 14, qdiag_d15 => 15, qdiag_d16 => 16,
    qdiag_d17 => 17, qdiag_d18 => 18, qdiag_d19 => 19, qdiag_d20 => 20,
    qdiag_d21 => 21, qdiag_d22 => 22, qdiag_d23 => 23, qdiag_d24 => 24,
    qdiag_d25 => 25, qdiag_d26 => 26, qdiag_d27 => 27, qdiag_d28 => 28,
    qdiag_d29 => 29, qdiag_d30 => 30, qdiag_d31 => 31, qdiag_d32 => 32,
    qdiag_d33 => 33, qdiag_d34 => 34, qdiag_d35 => 35, qdiag_d36 => 36,
    qdiag_d37 => 37, qdiag_d38 => 38, qdiag_d39 => 39, qdiag_d40 => 40,
    qdiag_d41 => 41, qdiag_d42 => 42, qdiag_d43 => 43, qdiag_d44 => 44,
    qdiag_d45 => 45, qdiag_d46 => 46, qdiag_d47 => 47, qdiag_d48 => 48,
    qdiag_d49 => 49, qdiag_d50 => 50, qdiag_d51 => 51, qdiag_d52 => 52,
    qdiag_d53 => 53, qdiag_d54 => 54, qdiag_d55 => 55, qdiag_d56 => 56,
    qdiag_d57 => 57, qdiag_d58 => 58, qdiag_d59 => 59, qdiag_d60 => 60,
    qdiag_d61 => 61, qdiag_d62 => 62, qdiag_d63 => 63, qdiag_d64 => 64,
}

/// All-pairs N-Queens diagonal check over values in index order:
/// `|vals[i] - vals[j]| != |i - j|` for every `i < j`.
///
/// Returns `true` when there are fewer than two values (no pair can be violated).
/// This is the leaf-only fallback used by [`ConstraintProblem::queen_diag`] for
/// `n > 65`; for `n <= 65` `queen_diag` uses pairwise binary predicates instead, so
/// AC-3 and forward checking can prune diagonal attacks incrementally.
pub fn queen_diag_fn(vals: &[i64]) -> bool {
    for i in 0..vals.len() {
        for j in (i + 1)..vals.len() {
            if vals[i].abs_diff(vals[j]) == (j - i) as u64 {
                return false;
            }
        }
    }
    true
}

/// Solver configuration: heuristic flags.
///
/// [`crate::backtracking::solve_with_stats`] honours all four flags:
///
/// - `use_mrv`: choose the unassigned variable with the smallest domain. When `false`,
///   variables are assigned in declaration order.
/// - `use_lcv`: order candidate values by least constraining (fewest values removed from
///   neighbours). When `false`, values are tried in domain order.
/// - `use_forward_checking`: after assigning a variable, prune incompatible values from
///   unassigned neighbours. Honoured with or without `use_mrv`.
/// - `use_ac3`: run AC-3 once at the root before search. (It does not switch on
///   maintaining arc consistency at every node; call
///   [`crate::backtracking::solve_bt_mac`] for MAC.)
#[derive(Clone, Debug)]
pub struct SolverConfig {
    /// Use the minimum-remaining-values variable ordering.
    pub use_mrv: bool,
    /// Use least-constraining-value ordering.
    pub use_lcv: bool,
    /// Forward-check neighbour domains after each assignment.
    pub use_forward_checking: bool,
    /// Run AC-3 root preprocessing before search.
    pub use_ac3: bool,
}

impl Default for SolverConfig {
    fn default() -> Self {
        SolverConfig {
            use_mrv: true,
            use_lcv: false,
            use_forward_checking: true,
            use_ac3: true,
        }
    }
}

/// Statistics collected during search.
#[derive(Clone, Debug, Default)]
pub struct SolverStats {
    /// Number of value assignments tried.
    pub nodes_visited: u64,
    /// Number of value trials abandoned (immediate inconsistency, forward-check
    /// wipeout, or a child search returning no solution, including leaf rejections).
    pub backtracks: u64,
    /// Number of propagation steps performed.
    pub propagations: u64,
    /// Wall-clock time spent in the search.
    pub elapsed: std::time::Duration,
}

impl SolverStats {
    /// Create zeroed statistics.
    pub fn new() -> Self {
        SolverStats::default()
    }

    /// A one-line summary of the counters.
    pub fn summary(&self) -> String {
        format!(
            "nodes={} backtracks={} propagations={} time={:?}",
            self.nodes_visited, self.backtracks, self.propagations, self.elapsed
        )
    }
}

/// Helper: binary constraint for 'not equal'.
pub fn neq(a: usize, b: usize) -> Constraint {
    Constraint::Binary {
        a,
        b,
        check: neq_fn,
        desc: "!=",
    }
}

/// Helper: binary constraint for 'equal'.
pub fn eq(a: usize, b: usize) -> Constraint {
    Constraint::Binary {
        a,
        b,
        check: eq_fn,
        desc: "==",
    }
}

/// Helper: binary constraint for 'less than'.
pub fn lt(a: usize, b: usize) -> Constraint {
    Constraint::Binary {
        a,
        b,
        check: lt_fn,
        desc: "<",
    }
}
