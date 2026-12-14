#[derive(Debug, Default)]
pub struct SolverWorkspace {
    capacity_n: usize,
    pub a: Vec<f64>,
    pub z: Vec<f64>,
    pub x: Vec<f64>,
}

impl SolverWorkspace {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn prepare(&mut self, n: usize) {
        if n > self.capacity_n {
            self.capacity_n = n;
            self.a.resize(n * n, 0.0);
            self.z.resize(n, 0.0);
            self.x.resize(n, 0.0);
        }
        self.a[..n * n].fill(0.0);
        self.z[..n].fill(0.0);
        self.x[..n].fill(0.0);
    }

    #[inline]
    pub fn add_a(&mut self, n: usize, row: usize, col: usize, delta: f64) {
        self.a[row * n + col] += delta;
    }

    #[inline]
    pub fn add_z(&mut self, row: usize, delta: f64) {
        self.z[row] += delta;
    }
}
