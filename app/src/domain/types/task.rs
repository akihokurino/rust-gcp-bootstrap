use serde::{Deserialize, Serialize};

// Async task types
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AsyncTaskPayload {
    pub name: String,
}

// Sync task types
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct SyncTaskPayload {
    pub name: String,
}

#[derive(Serialize, Deserialize, Debug)]
pub struct SyncTaskResponse {
    pub name: String,
}
