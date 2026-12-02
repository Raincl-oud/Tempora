use tauri::AppHandle;
use tokio::sync::mpsc::UnboundedReceiver;

use crate::models::AppError;
use crate::state::DesktopSignal;

pub fn init_desktop(
    _app: &AppHandle,
    _rx: UnboundedReceiver<DesktopSignal>,
) -> Result<(), AppError> {
    Ok(())
}

pub fn handle_single_instance_args(_app: &AppHandle, _argv: &[String]) {}
