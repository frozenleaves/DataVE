use crate::core::JsonlDocument;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

#[derive(Default)]
pub struct AppState {
    pub sessions: Mutex<HashMap<String, Arc<Mutex<JsonlDocument>>>>,
}
