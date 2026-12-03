#[derive(Debug, Clone)]
pub struct Summary {
    pub mean_ms: f64,
    pub median_ms: f64,
    pub p95_ms: f64,
    pub throughput: f64,
}

pub fn summarize(mut values: Vec<f64>, elements: u64) -> Summary {
    values.sort_by(f64::total_cmp);
    let mean_ms = values.iter().sum::<f64>() / values.len().max(1) as f64;
    let median_ms = values[values.len() / 2];
    let p95_ms = values[((values.len().saturating_sub(1)) as f64 * 0.95).ceil() as usize];
    Summary {
        mean_ms,
        median_ms,
        p95_ms,
        throughput: elements as f64 / (mean_ms / 1000.0),
    }
}
