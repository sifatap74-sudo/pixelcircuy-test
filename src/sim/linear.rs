use std::fmt;

use crate::sim::workspace::SolverWorkspace;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SimError {
    MissingGround,
    EmptyCircuit,
    SingularMatrix,
    UnsupportedModelForStage(&'static str),
}

impl fmt::Display for SimError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MissingGround => write!(
                f,
                "Missing Ground (GND): add a Ground component to establish a 0V reference."
            ),
            Self::EmptyCircuit => write!(f, "Circuit has no active components to simulate."),
            Self::SingularMatrix => write!(
                f,
                "Singular circuit matrix: check for floating nodes, open loops, or shorted voltage sources."
            ),
            Self::UnsupportedModelForStage(stage) => {
                write!(f, "Component model is unsupported for {stage} analysis.")
            }
        }
    }
}

impl std::error::Error for SimError {}

pub fn solve_linear_system(n: usize, ws: &mut SolverWorkspace) -> Result<(), SimError> {
    if n == 0 {
        return Ok(());
    }

    // In-place Gaussian elimination with partial pivoting over pre-allocated buffers.
    for k in 0..n {
        let mut pivot_row = k;
        let mut max_val = ws.a[k * n + k].abs();
        for r in (k + 1)..n {
            let v = ws.a[r * n + k].abs();
            if v > max_val {
                max_val = v;
                pivot_row = r;
            }
        }

        if max_val < 1e-15 || !max_val.is_finite() {
            return Err(SimError::SingularMatrix);
        }

        if pivot_row != k {
            for c in k..n {
                ws.a.swap(k * n + c, pivot_row * n + c);
            }
            ws.z.swap(k, pivot_row);
        }

        let pivot = ws.a[k * n + k];
        for r in (k + 1)..n {
            let factor = ws.a[r * n + k] / pivot;
            if factor == 0.0 {
                continue;
            }
            ws.a[r * n + k] = 0.0;
            for c in (k + 1)..n {
                let top = ws.a[k * n + c];
                ws.a[r * n + c] -= factor * top;
            }
            ws.z[r] -= factor * ws.z[k];
        }
    }

    for r in (0..n).rev() {
        let mut sum = ws.z[r];
        for c in (r + 1)..n {
            sum -= ws.a[r * n + c] * ws.x[c];
        }
        let diag = ws.a[r * n + r];
        if diag.abs() < 1e-15 {
            return Err(SimError::SingularMatrix);
        }
        ws.x[r] = sum / diag;
    }

    Ok(())
}
