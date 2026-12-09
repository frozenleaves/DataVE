use crate::core::{JsonlDocument, ParquetDocument};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

#[derive(Default)]
pub struct AppState {
    pub text_sessions: Mutex<HashMap<String, Arc<Mutex<JsonlDocument>>>>,
    pub parquet_sessions: Mutex<HashMap<String, Arc<Mutex<ParquetDocument>>>>,
}
