#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Profile {
    G2G,
    G2C,
    G2X,
    C2G,
    C2C,
    C2X,
    H2G,
    H2C,
    H2X,
}

impl Profile {
    pub const ALL: [Self; 9] = [
        Self::G2G,
        Self::G2C,
        Self::G2X,
        Self::C2G,
        Self::C2C,
        Self::C2X,
        Self::H2G,
        Self::H2C,
        Self::H2X,
    ];
    pub fn id(self) -> &'static str {
        match self {
            Self::G2G => "G2G",
            Self::G2C => "G2C",
            Self::G2X => "G2X",
            Self::C2G => "C2G",
            Self::C2C => "C2C",
            Self::C2X => "C2X",
            Self::H2G => "H2G",
            Self::H2C => "H2C",
            Self::H2X => "H2X",
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Estimate {
    pub local_ms: f64,
    pub remote_queue_ms: f64,
    pub input_ms: f64,
    pub prepare_ms: f64,
    pub remote_exec_ms: f64,
    pub output_ms: f64,
    pub validate_ms: f64,
    pub deadline_ms: f64,
    pub probability: f64,
    pub uncertainty_ms: f64,
}

#[derive(Debug, Clone, Copy)]
pub struct Decision {
    pub remote_finish_ms: f64,
    pub utility_ms: f64,
    pub precompute: bool,
}

pub fn decide(e: Estimate) -> Decision {
    let remote = e.remote_queue_ms
        + e.input_ms
        + e.prepare_ms
        + e.remote_exec_ms
        + e.output_ms
        + e.validate_ms;
    // Conservative: uncertainty is charged to speculation and deadlines are hard.
    let benefit = (e.local_ms - remote).max(0.0).min(e.deadline_ms - remote);
    let waste = remote * (1.0 - e.probability.clamp(0.0, 1.0));
    let utility = benefit * e.probability - waste - e.uncertainty_ms;
    Decision {
        remote_finish_ms: remote,
        utility_ms: utility,
        precompute: remote < e.local_ms && remote <= e.deadline_ms && utility > 0.0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn slow_remote_stays_local() {
        assert!(
            !decide(Estimate {
                local_ms: 2.,
                remote_queue_ms: 1.,
                input_ms: 2.,
                prepare_ms: 0.,
                remote_exec_ms: 2.,
                output_ms: 2.,
                validate_ms: 0.,
                deadline_ms: 10.,
                probability: 1.,
                uncertainty_ms: 0.
            })
            .precompute
        );
    }
}
