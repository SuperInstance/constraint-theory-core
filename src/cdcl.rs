//! Conflict-Driven Clause Learning (CDCL).
///
/// Simplified CDCL with 1-UIP learning scheme and non-chronological backtracking.
/// Operates on SAT problems (boolean variables) and can be extended to CSPs.
use std::collections::{HashMap, HashSet};

/// A literal is a variable index with sign: positive = true, negative = false.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Lit(
    /// Signed variable: positive means true, negative means false.
    pub i64,
);

impl Lit {
    /// The variable index (absolute value of the signed literal).
    pub fn var(self) -> i64 {
        self.0.abs()
    }
    /// Whether the literal is positive (asserts the variable is true).
    pub fn sign(self) -> bool {
        self.0 > 0
    }
    /// The negated literal.
    #[allow(clippy::should_implement_trait)]
    pub fn not(self) -> Lit {
        Lit(-self.0)
    }
}

/// A clause is a disjunction of literals.
#[derive(Clone, Debug)]
pub struct Clause {
    /// The literals of this disjunction.
    pub lits: Vec<Lit>,
    /// Whether this is a learnt clause (rather than an input clause).
    pub learnt: bool,
}

impl Clause {
    /// Create an input clause.
    pub fn new(lits: Vec<Lit>) -> Self {
        Clause {
            lits,
            learnt: false,
        }
    }

    /// Create a learnt clause.
    pub fn learnt(lits: Vec<Lit>) -> Self {
        Clause { lits, learnt: true }
    }

    /// Whether any literal of the clause is true under `assignment`.
    pub fn is_satisfied(&self, assignment: &HashMap<i64, bool>) -> bool {
        self.lits
            .iter()
            .any(|l| assignment.get(&l.var()) == Some(&l.sign()))
    }

    /// The single unassigned literal when every other literal is false; `None`,
    /// otherwise (including when the clause is already satisfied).
    pub fn is_unit(&self, assignment: &HashMap<i64, bool>) -> Option<Lit> {
        let mut unassigned = None;
        for &l in &self.lits {
            match assignment.get(&l.var()) {
                Some(&v) if v == l.sign() => return None, // satisfied
                Some(_) => continue,                      // falsified
                None => {
                    if unassigned.is_some_and(|u| u != l) {
                        return None; // >1 unassigned
                    }
                    unassigned = Some(l);
                }
            }
        }
        unassigned
    }

    /// Whether every literal of the clause is false under `assignment`.
    pub fn is_conflict(&self, assignment: &HashMap<i64, bool>) -> bool {
        self.lits
            .iter()
            .all(|l| assignment.get(&l.var()) == Some(&(!l.sign())))
    }
}

/// A SAT problem: list of clauses.
#[derive(Clone)]
pub struct SATProblem {
    /// The clauses of the formula.
    pub clauses: Vec<Clause>,
    num_vars: i64,
}

impl SATProblem {
    /// Create a SAT problem from its clauses (highest variable index becomes `num_vars`).
    pub fn new(clauses: Vec<Clause>) -> Self {
        let num_vars = clauses
            .iter()
            .flat_map(|c| c.lits.iter().map(|l| l.var()))
            .max()
            .unwrap_or(0);
        SATProblem { clauses, num_vars }
    }

    /// Highest variable index used by the clauses (0 when there are none).
    pub fn num_vars(&self) -> i64 {
        self.num_vars
    }
}

/// Decision level tracking for a variable.
#[derive(Clone, Copy, Debug)]
#[allow(dead_code)]
struct Assignment {
    value: bool,
    level: usize,
    antecedent: Option<usize>, // clause index that implied this
}

/// CDCL Solver state.
#[derive(Debug)]
pub struct CDCL {
    /// Current variable assignment.
    pub assignment: HashMap<i64, bool>,
    /// Assigned variables in order (variable, value).
    pub trail: Vec<(i64, bool)>,
    /// Decision-level boundaries into `trail`.
    pub trail_lim: Vec<usize>,
    /// All clauses: the input clauses followed by learnt clauses.
    pub clauses: Vec<Clause>,
    antecedents: HashMap<i64, usize>, // var -> clause index that implied it
    learnts: Vec<usize>,
}

impl CDCL {
    /// Create a solver initialised with a copy of `problem`'s clauses.
    pub fn new(problem: &SATProblem) -> Self {
        CDCL {
            assignment: HashMap::new(),
            trail: Vec::new(),
            trail_lim: Vec::new(),
            clauses: problem.clauses.clone(),
            antecedents: HashMap::new(),
            learnts: Vec::new(),
        }
    }

    /// Current decision level.
    pub fn current_level(&self) -> usize {
        self.trail_lim.len()
    }

    /// Enqueue a literal with reason clause (or None for decision).
    pub fn enqueue(&mut self, lit: Lit, antecedent: Option<usize>) -> bool {
        let var = lit.var();
        if let Some(&existing) = self.assignment.get(&var) {
            if existing == lit.sign() {
                return true; // already satisfied
            } else {
                return false; // conflict
            }
        }
        self.assignment.insert(var, lit.sign());
        self.trail.push((var, lit.sign()));
        if let Some(ci) = antecedent {
            self.antecedents.insert(var, ci);
        }
        true
    }

    /// Decide: pick an unassigned literal and assign it.
    pub fn decide(&mut self) -> Option<Lit> {
        // Find an unassigned variable
        for i in 1..=self
            .clauses
            .iter()
            .flat_map(|c| c.lits.iter().map(|l| l.var()))
            .max()
            .unwrap_or(0)
        {
            if !self.assignment.contains_key(&i) {
                // Decide positive
                self.trail_lim.push(self.trail.len());
                self.enqueue(Lit(i), None);
                return Some(Lit(i));
            }
        }
        None
    }

    /// Unit propagation: find unit clauses and assign them.
    /// Returns Some(conflict clause index) or None.
    pub fn propagate(&mut self) -> Option<usize> {
        let mut changed = true;
        while changed {
            changed = false;
            let n = self.clauses.len();
            for ci in 0..n {
                let sat;
                let conf;
                let unit;
                // Check clause state outside borrow of self
                {
                    let clause = &self.clauses[ci];
                    sat = clause.is_satisfied(&self.assignment);
                    conf = clause.is_conflict(&self.assignment);
                    unit = clause.is_unit(&self.assignment);
                }
                if sat {
                    continue;
                }
                if conf {
                    return Some(ci);
                }
                if let Some(lit) = unit {
                    if !self.enqueue(lit, Some(ci)) {
                        return Some(ci);
                    }
                    changed = true;
                }
            }
        }
        None
    }

    /// Analyze conflict: 1-UIP learning scheme.
    /// Returns (learnt clause, backtrack level).
    ///
    /// Resolves the conflict clause with the reasons of its current-level literals, newest
    /// first, until one current-level literal is left (the first unique implication point).
    /// The learnt clause is implied by the problem, and is unit at the returned level.
    /// At decision level 0 there is nothing to learn: the clause is empty.
    pub fn analyze(&mut self, conflict_idx: usize) -> (Clause, usize) {
        let level = self.current_level();
        if level == 0 {
            return (Clause::learnt(Vec::new()), 0);
        }
        let mut learnt: Vec<Lit> = Vec::new();
        let mut seen: HashSet<i64> = HashSet::new();
        let mut at_level = 0; // seen variables of the current level not yet resolved away
        let mut backtrack_level = 0;
        let mut ci = conflict_idx;
        let mut trail_idx = self.trail.len();

        loop {
            for &l in &self.clauses[ci].lits {
                let dl = self.level_of_var(l.var());
                // What holds at level 0 always holds, so it adds nothing to the clause.
                if dl == 0 || !seen.insert(l.var()) {
                    continue;
                }
                if dl == level {
                    at_level += 1;
                } else {
                    learnt.push(l);
                    backtrack_level = backtrack_level.max(dl);
                }
            }

            // The newest variable involved. Everything past the decision has a reason, and
            // the decision itself is only reached as the last one standing.
            let (var, value) = loop {
                trail_idx -= 1;
                if seen.contains(&self.trail[trail_idx].0) {
                    break self.trail[trail_idx];
                }
            };
            at_level -= 1;
            if at_level == 0 {
                learnt.push(Lit(if value { -var } else { var }));
                return (Clause::learnt(learnt), backtrack_level);
            }
            ci = self.antecedents[&var];
        }
    }

    fn level_of_var(&self, var: i64) -> usize {
        if let Some(pos) = self.trail.iter().position(|&(v, _)| v == var) {
            self.level_of_trail_index(pos)
        } else {
            0
        }
    }

    fn level_of_trail_index(&self, pos: usize) -> usize {
        for (dl, &limit) in self.trail_lim.iter().enumerate().rev() {
            if pos >= limit {
                return dl + 1;
            }
        }
        0
    }

    /// Backtrack to given decision level.
    pub fn backtrack_to(&mut self, level: usize) {
        while self.current_level() > level {
            let lim = self.trail_lim.pop().unwrap_or(0);
            while self.trail.len() > lim {
                let (v, _) = self.trail.pop().unwrap();
                self.assignment.remove(&v);
                self.antecedents.remove(&v);
            }
        }
    }

    /// Main solve loop.
    pub fn solve(&mut self) -> Option<HashMap<i64, bool>> {
        // Unit propagation at level 0
        if self.propagate().is_some() {
            return None; // conflict at level 0
        }

        loop {
            if let Some(conflict) = self.propagate() {
                if self.current_level() == 0 {
                    return None; // unsat
                }
                let (learnt, bt) = self.analyze(conflict);
                self.backtrack_to(bt);
                self.clauses.push(learnt.clone());
                self.learnts.push(self.clauses.len() - 1);
                // BCP on the new learnt clause (it's unit at this point)
                let lit = learnt.is_unit(&self.assignment)?;
                self.enqueue(lit, Some(self.clauses.len() - 1));
            } else {
                // No conflict — decide
                match self.decide() {
                    Some(_) => continue,
                    None => {
                        // All assigned — check if model is complete
                        let max_var = self
                            .clauses
                            .iter()
                            .flat_map(|c| c.lits.iter().map(|l| l.var()))
                            .max()
                            .unwrap_or(0);
                        for i in 1..=max_var {
                            if !self.assignment.contains_key(&i) {
                                self.enqueue(Lit(i), None);
                            }
                        }
                        // Verify
                        for clause in &self.clauses {
                            if !clause.is_satisfied(&self.assignment) {
                                return None; // shouldn't happen
                            }
                        }
                        return Some(self.assignment.clone());
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_simple_sat() {
        // (x OR y) AND (x OR NOT y)
        let clauses = vec![
            Clause::new(vec![Lit(1), Lit(2)]),
            Clause::new(vec![Lit(1), Lit(-2)]),
        ];
        let p = SATProblem::new(clauses);
        let mut solver = CDCL::new(&p);
        let result = solver.solve();
        assert!(result.is_some());
        assert!(result.unwrap().get(&1) == Some(&true));
    }

    #[test]
    fn test_unsat() {
        // (x) AND (NOT x)
        let clauses = vec![Clause::new(vec![Lit(1)]), Clause::new(vec![Lit(-1)])];
        let p = SATProblem::new(clauses);
        let mut solver = CDCL::new(&p);
        let result = solver.solve();
        assert!(result.is_none());
    }

    #[test]
    fn test_three_var() {
        // (x OR y) AND (NOT x OR z) AND (NOT y OR NOT z)
        let clauses = vec![
            Clause::new(vec![Lit(1), Lit(2)]),
            Clause::new(vec![Lit(-1), Lit(3)]),
            Clause::new(vec![Lit(-2), Lit(-3)]),
        ];
        let p = SATProblem::new(clauses);
        let mut solver = CDCL::new(&p);
        let result = solver.solve();
        assert!(result.is_some());
        let r = result.unwrap();
        // Verify all clauses satisfied
        assert!(r[&1] || r[&2]);
        assert!(!r[&1] || r[&3]);
        assert!(!r[&2] || !r[&3]);
    }
}
