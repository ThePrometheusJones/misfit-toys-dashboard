use std::sync::Arc;

use lc_core::config::LabConfig;
use lc_core::poller::NodeMap;

#[derive(Clone)]
pub struct AppState {
    pub nodes: NodeMap,
    pub config: Arc<LabConfig>,
}
