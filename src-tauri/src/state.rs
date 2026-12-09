use crate::core::{JsonlDocument, ParquetDocument, TextDocument};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

#[derive(Default)]
pub struct AppState {
    pub text_sessions: Mutex<HashMap<String, Arc<Mutex<JsonlDocument>>>>,
    pub plain_sessions: Mutex<HashMap<String, Arc<Mutex<TextDocument>>>>,
    pub parquet_sessions: Mutex<HashMap<String, Arc<Mutex<ParquetDocument>>>>,
}
