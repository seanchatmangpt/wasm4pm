#![allow(missing_docs)]
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::fmt;

#[derive(Debug, Clone)]
pub struct CspVar {
    pub name: String,
    pub domain: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct CspConstraint {
    pub var1: String,
    pub var2: String,
    pub op: String,
}

#[derive(Debug, Clone)]
pub enum TraceEvent {
    Init { vars: usize, constraints: usize },
    Revise { x: String, y: String, pruned: usize },
    Propagate { var: String, domain: Vec<String> },
    Assign { var: String, val: String },
    Backtrack { var: String },
    Verdict { satisfiable: bool },
}

/// Typed error for constraint stores: a constraint may reference a variable
/// that was never declared via [`CspStore::add_var`] (no domain). Surfaced as
/// a typed `Err` instead of a panic so breeds refuse malformed input.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CspError {
    /// A constraint (or revise arc) names a variable with no declared domain.
    UndeclaredVariable { var: String },
}

impl fmt::Display for CspError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CspError::UndeclaredVariable { var } => {
                write!(f, "constraint references undeclared variable: {}", var)
            }
        }
    }
}

impl std::error::Error for CspError {}

pub struct CspStore {
    pub vars: BTreeMap<String, CspVar>,
    pub constraints: Vec<CspConstraint>,
    pub domains: BTreeMap<String, Vec<String>>,
    pub trace: Vec<TraceEvent>,
}

impl CspStore {
    pub fn new() -> Self {
        CspStore {
            vars: BTreeMap::new(),
            constraints: Vec::new(),
            domains: BTreeMap::new(),
            trace: Vec::new(),
        }
    }

    pub fn add_var(&mut self, name: &str, domain: Vec<String>) {
        self.vars.insert(
            name.to_string(),
            CspVar {
                name: name.to_string(),
                domain: domain.clone(),
            },
        );
        self.domains.insert(name.to_string(), domain.clone());
        self.trace.push(TraceEvent::Propagate {
            var: name.to_string(),
            domain,
        });
    }

    pub fn add_constraint(&mut self, var1: &str, var2: &str, op: &str) -> Result<(), CspError> {
        self.constraints.push(CspConstraint {
            var1: var1.to_string(),
            var2: var2.to_string(),
            op: op.to_string(),
        });
        self.propagate().map(|_| ())
    }

    fn neighbors(&self, x: &str) -> Vec<String> {
        let mut n = Vec::new();
        for c in &self.constraints {
            if c.var1 == x {
                n.push(c.var2.clone());
            } else if c.var2 == x {
                n.push(c.var1.clone());
            }
        }
        n
    }

    fn evaluate(&self, val1: &str, val2: &str, op: &str) -> bool {
        // Arithmetic offset constraints: val1 == val2 + c  ("=+c") or val1 == val2 - c ("=-c").
        if let (Ok(i1), Ok(i2)) = (val1.parse::<i64>(), val2.parse::<i64>()) {
            if let Some(rest) = op.strip_prefix("=+") {
                if let Ok(c) = rest.parse::<i64>() {
                    return i1 == i2 + c;
                }
            } else if let Some(rest) = op.strip_prefix("=-") {
                if let Ok(c) = rest.parse::<i64>() {
                    return i1 == i2 - c;
                }
            }
        }
        match op {
            "!=" => val1 != val2,
            "==" => val1 == val2,
            "<" => val1.parse::<i32>().unwrap_or(0) < val2.parse::<i32>().unwrap_or(0),
            "<=" => val1.parse::<i32>().unwrap_or(0) <= val2.parse::<i32>().unwrap_or(0),
            ">" => val1.parse::<i32>().unwrap_or(0) > val2.parse::<i32>().unwrap_or(0),
            ">=" => val1.parse::<i32>().unwrap_or(0) >= val2.parse::<i32>().unwrap_or(0),
            _ => false,
        }
    }

    fn revise(&mut self, x: &str, y: &str) -> Result<bool, CspError> {
        let mut revised = false;
        let mut pruned_count = 0;

        let op = self
            .constraints
            .iter()
            .find(|c| (c.var1 == x && c.var2 == y) || (c.var1 == y && c.var2 == x))
            .map(|c| {
                if c.var1 == x {
                    c.op.clone()
                } else {
                    match c.op.as_str() {
                        "<" => ">".to_string(),
                        "<=" => ">=".to_string(),
                        ">" => "<".to_string(),
                        ">=" => "<=".to_string(),
                        other => {
                            // Reverse arithmetic offset: x = y + c  <=>  y = x - c.
                            if let Some(rest) = other.strip_prefix("=+") {
                                format!("=-{}", rest)
                            } else if let Some(rest) = other.strip_prefix("=-") {
                                format!("=+{}", rest)
                            } else {
                                c.op.clone()
                            }
                        }
                    }
                }
            })
            .unwrap_or_else(|| "!=".to_string());

        let dx = self.domains.get(x).cloned().ok_or_else(|| {
            CspError::UndeclaredVariable {
                var: x.to_string(),
            }
        })?;
        let dy = self.domains.get(y).cloned().ok_or_else(|| {
            CspError::UndeclaredVariable {
                var: y.to_string(),
            }
        })?;

        let mut new_dx = Vec::new();
        for vx in &dx {
            let mut satisfied = false;
            for vy in &dy {
                if self.evaluate(vx, vy, &op) {
                    satisfied = true;
                    break;
                }
            }
            if satisfied {
                new_dx.push(vx.clone());
            } else {
                pruned_count += 1;
                revised = true;
            }
        }

        if revised {
            self.domains.insert(x.to_string(), new_dx.clone());
            self.trace.push(TraceEvent::Revise {
                x: x.to_string(),
                y: y.to_string(),
                pruned: pruned_count,
            });
            self.trace.push(TraceEvent::Propagate {
                var: x.to_string(),
                domain: new_dx,
            });
        }

        Ok(revised)
    }

    pub fn propagate(&mut self) -> Result<bool, CspError> {
        let mut queue: VecDeque<(String, String)> = VecDeque::new();
        for c in &self.constraints {
            queue.push_back((c.var1.clone(), c.var2.clone()));
            queue.push_back((c.var2.clone(), c.var1.clone()));
        }

        while let Some((x, y)) = queue.pop_front() {
            if self.revise(&x, &y)? {
                if self.domains.get(&x).map_or(false, Vec::is_empty) {
                    return Ok(false);
                }
                for z in self.neighbors(&x) {
                    if z != y {
                        queue.push_back((z, x.clone()));
                    }
                }
            }
        }
        Ok(true)
    }

    pub fn solve(
        &mut self,
    ) -> Result<Option<BTreeMap<String, String>>, CspError> {
        if !self.propagate()? {
            return Ok(None);
        }

        let mut assignments = BTreeMap::new();
        let mut unassigned: BTreeSet<String> = self.vars.keys().cloned().collect();

        // If all domains are singletons, we are done
        let mut all_singletons = true;
        for (v, d) in &self.domains {
            if d.len() == 1 {
                assignments.insert(v.clone(), d[0].clone());
                unassigned.remove(v);
            } else {
                all_singletons = false;
            }
        }

        if all_singletons {
            return Ok(Some(assignments));
        }

        if self.backtrack(&mut assignments, &mut unassigned, &self.domains.clone())? {
            Ok(Some(assignments))
        } else {
            Ok(None)
        }
    }

    fn select_unassigned_var(
        &self,
        unassigned: &BTreeSet<String>,
        domains: &BTreeMap<String, Vec<String>>,
    ) -> String {
        let mut best_var: Option<&String> = None;
        let mut min_size = usize::MAX;

        for v in unassigned {
            let size = domains.get(v).unwrap().len();
            if size < min_size {
                min_size = size;
                best_var = Some(v);
            } else if size == min_size {
                if let Some(b) = best_var {
                    if v < b {
                        best_var = Some(v);
                    }
                }
            }
        }
        best_var.unwrap().clone()
    }

    fn backtrack(
        &mut self,
        assignments: &mut BTreeMap<String, String>,
        unassigned: &mut BTreeSet<String>,
        domains: &BTreeMap<String, Vec<String>>,
    ) -> Result<bool, CspError> {
        if unassigned.is_empty() {
            return Ok(true);
        }

        let var = self.select_unassigned_var(unassigned, domains);
        unassigned.remove(&var);

        let mut values = domains.get(&var).unwrap().clone();
        values.sort();

        for val in values {
            let mut consistent = true;
            for c in &self.constraints {
                if c.var1 == var && assignments.contains_key(&c.var2) {
                    if !self.evaluate(&val, assignments.get(&c.var2).unwrap(), &c.op) {
                        consistent = false;
                        break;
                    }
                } else if c.var2 == var && assignments.contains_key(&c.var1) {
                    if !self.evaluate(assignments.get(&c.var1).unwrap(), &val, &c.op) {
                        consistent = false;
                        break;
                    }
                }
            }

            if consistent {
                assignments.insert(var.clone(), val.clone());
                self.trace.push(TraceEvent::Assign {
                    var: var.clone(),
                    val: val.clone(),
                });

                let mut new_domains = domains.clone();
                new_domains.insert(var.clone(), vec![val.clone()]);

                // Temp solver for MAC
                let mut temp_solver = CspSolver::new();
                temp_solver.vars = self.vars.clone();
                temp_solver.constraints = self.constraints.clone();

                if temp_solver.ac3(&mut new_domains)? {
                    if self.backtrack(assignments, unassigned, &new_domains)? {
                        return Ok(true);
                    }
                }

                assignments.remove(&var);
                self.trace.push(TraceEvent::Backtrack { var: var.clone() });
            }
        }

        unassigned.insert(var.clone());
        Ok(false)
    }
}

pub struct CspSolver {
    pub vars: BTreeMap<String, CspVar>,
    pub constraints: Vec<CspConstraint>,
    pub trace: Vec<TraceEvent>,
}

impl CspSolver {
    pub fn new() -> Self {
        CspSolver {
            vars: BTreeMap::new(),
            constraints: Vec::new(),
            trace: Vec::new(),
        }
    }

    pub fn add_var(&mut self, name: &str, domain: Vec<String>) {
        self.vars.insert(
            name.to_string(),
            CspVar {
                name: name.to_string(),
                domain,
            },
        );
    }

    pub fn add_constraint(&mut self, var1: &str, var2: &str, op: &str) {
        self.constraints.push(CspConstraint {
            var1: var1.to_string(),
            var2: var2.to_string(),
            op: op.to_string(),
        });
    }

    fn neighbors(&self, x: &str) -> Vec<String> {
        let mut n = Vec::new();
        for c in &self.constraints {
            if c.var1 == x {
                n.push(c.var2.clone());
            } else if c.var2 == x {
                n.push(c.var1.clone());
            }
        }
        n
    }

    fn evaluate(&self, val1: &str, val2: &str, op: &str) -> bool {
        // Try parsing as integers for arithmetic ops
        if let (Ok(i1), Ok(i2)) = (val1.parse::<i64>(), val2.parse::<i64>()) {
            match op {
                "<" => return i1 < i2,
                "<=" => return i1 <= i2,
                ">" => return i1 > i2,
                ">=" => return i1 >= i2,
                "==" => return i1 == i2,
                "!=" => return i1 != i2,
                _ => {
                    // Check for x = y + c (e.g., =+5 or =-3)
                    if op.starts_with("=+") {
                        if let Ok(c) = op[2..].parse::<i64>() {
                            return i1 == i2 + c;
                        }
                    } else if op.starts_with("=-") {
                        if let Ok(c) = op[2..].parse::<i64>() {
                            return i1 == i2 - c;
                        }
                    }
                }
            }
        }
        // Fallback to string matching
        match op {
            "!=" => val1 != val2,
            "==" => val1 == val2,
            "<" => val1.parse::<i32>().unwrap_or(0) < val2.parse::<i32>().unwrap_or(0),
            "<=" => val1.parse::<i32>().unwrap_or(0) <= val2.parse::<i32>().unwrap_or(0),
            ">" => val1.parse::<i32>().unwrap_or(0) > val2.parse::<i32>().unwrap_or(0),
            ">=" => val1.parse::<i32>().unwrap_or(0) >= val2.parse::<i32>().unwrap_or(0),
            _ => false, // Fallback
        }
    }

    fn revise(
        &mut self,
        domains: &mut BTreeMap<String, Vec<String>>,
        x: &str,
        y: &str,
    ) -> Result<bool, CspError> {
        let mut revised = false;
        let mut pruned_count = 0;

        let op = self
            .constraints
            .iter()
            .find(|c| (c.var1 == x && c.var2 == y) || (c.var1 == y && c.var2 == x))
            .map(|c| {
                if c.var1 == x {
                    c.op.clone()
                } else {
                    match c.op.as_str() {
                        "<" => ">".to_string(),
                        "<=" => ">=".to_string(),
                        ">" => "<".to_string(),
                        ">=" => "<=".to_string(),
                        _ => c.op.clone(),
                    }
                }
            })
            .unwrap_or_else(|| "!=".to_string());

        let dx = domains.get(x).cloned().ok_or_else(|| {
            CspError::UndeclaredVariable {
                var: x.to_string(),
            }
        })?;
        let dy = domains.get(y).cloned().ok_or_else(|| {
            CspError::UndeclaredVariable {
                var: y.to_string(),
            }
        })?;

        let mut new_dx = Vec::new();
        for vx in &dx {
            let mut satisfied = false;
            for vy in &dy {
                if self.evaluate(vx, vy, &op) {
                    satisfied = true;
                    break;
                }
            }
            if satisfied {
                new_dx.push(vx.clone());
            } else {
                pruned_count += 1;
                revised = true;
            }
        }

        if revised {
            domains.insert(x.to_string(), new_dx);
            self.trace.push(TraceEvent::Revise {
                x: x.to_string(),
                y: y.to_string(),
                pruned: pruned_count,
            });
        }

        Ok(revised)
    }

    pub fn ac3(
        &mut self,
        domains: &mut BTreeMap<String, Vec<String>>,
    ) -> Result<bool, CspError> {
        let mut queue: VecDeque<(String, String)> = VecDeque::new();
        for c in &self.constraints {
            queue.push_back((c.var1.clone(), c.var2.clone()));
            queue.push_back((c.var2.clone(), c.var1.clone()));
        }

        while let Some((x, y)) = queue.pop_front() {
            if self.revise(domains, &x, &y)? {
                if domains.get(&x).map_or(false, Vec::is_empty) {
                    return Ok(false); // Domain wipeout
                }
                for z in self.neighbors(&x) {
                    if z != y {
                        queue.push_back((z, x.clone()));
                    }
                }
            }
        }
        Ok(true)
    }

    fn select_unassigned_var(
        &self,
        unassigned: &BTreeSet<String>,
        domains: &BTreeMap<String, Vec<String>>,
    ) -> String {
        let mut best_var: Option<&String> = None;
        let mut min_size = usize::MAX;

        for v in unassigned {
            let size = domains.get(v).unwrap().len();
            if size < min_size {
                min_size = size;
                best_var = Some(v);
            } else if size == min_size {
                if let Some(b) = best_var {
                    if v < b {
                        best_var = Some(v);
                    }
                } else {
                    best_var = Some(v);
                }
            }
        }
        best_var.unwrap().clone()
    }

    pub fn backtrack(
        &mut self,
        assignments: &mut BTreeMap<String, String>,
        unassigned: &mut BTreeSet<String>,
        domains: &BTreeMap<String, Vec<String>>,
    ) -> Result<bool, CspError> {
        if unassigned.is_empty() {
            return Ok(true);
        }

        let var = self.select_unassigned_var(unassigned, domains);
        unassigned.remove(&var);

        let mut values = domains.get(&var).unwrap().clone();
        // Since CLP values can be strings representing numbers, sort them numerically if possible
        values.sort_by(|a, b| {
            if let (Ok(ia), Ok(ib)) = (a.parse::<i64>(), b.parse::<i64>()) {
                ia.cmp(&ib)
            } else {
                a.cmp(b)
            }
        });

        for val in values {
            let mut consistent = true;
            for c in &self.constraints {
                if c.var1 == var && assignments.contains_key(&c.var2) {
                    if !self.evaluate(&val, assignments.get(&c.var2).unwrap(), &c.op) {
                        consistent = false;
                        break;
                    }
                } else if c.var2 == var && assignments.contains_key(&c.var1) {
                    if !self.evaluate(assignments.get(&c.var1).unwrap(), &val, &c.op) {
                        consistent = false;
                        break;
                    }
                }
            }

            if consistent {
                assignments.insert(var.clone(), val.clone());
                self.trace.push(TraceEvent::Assign {
                    var: var.clone(),
                    val: val.clone(),
                });

                let mut new_domains = domains.clone();
                new_domains.insert(var.clone(), vec![val.clone()]);

                if self.ac3(&mut new_domains)? {
                    if self.backtrack(assignments, unassigned, &new_domains)? {
                        return Ok(true);
                    }
                }

                assignments.remove(&var);
                self.trace.push(TraceEvent::Backtrack { var: var.clone() });
            }
        }

        unassigned.insert(var.clone());
        Ok(false)
    }

    pub fn solve(&mut self) -> Result<Option<BTreeMap<String, String>>, CspError> {
        self.trace.push(TraceEvent::Init {
            vars: self.vars.len(),
            constraints: self.constraints.len(),
        });

        let mut domains: BTreeMap<String, Vec<String>> = self
            .vars
            .iter()
            .map(|(k, v)| (k.clone(), v.domain.clone()))
            .collect();

        if !self.ac3(&mut domains)? {
            self.trace.push(TraceEvent::Verdict { satisfiable: false });
            return Ok(None);
        }

        let mut assignments = BTreeMap::new();
        let mut unassigned: BTreeSet<String> = self.vars.keys().cloned().collect();

        if self.backtrack(&mut assignments, &mut unassigned, &domains)? {
            self.trace.push(TraceEvent::Verdict { satisfiable: true });
            Ok(Some(assignments))
        } else {
            self.trace.push(TraceEvent::Verdict { satisfiable: false });
            Ok(None)
        }
    }
}
