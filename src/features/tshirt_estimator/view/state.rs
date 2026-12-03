use crate::features::tshirt_estimator::service::EstimationResult;

#[derive(Debug, Clone)]
pub(super) enum EstimatorStage {
    Idle,
    Estimating,
    Completed(EstimationResult),
    Error(String),
}
