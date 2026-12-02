use tauri::AppHandle;
use tokio::sync::mpsc::UnboundedReceiver;

use crate::state::SyncSignal;

pub fn spawn_sync_worker(_app: AppHandle, mut _rx: UnboundedReceiver<SyncSignal>) {}
