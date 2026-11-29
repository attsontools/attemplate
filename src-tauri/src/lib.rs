use std::{path::PathBuf, time::Duration};

use attemplate::{
    resolve_shared_data_directory, standalone_params::resolve_standalone_params,
    DataDirectoryEnvironment, ServiceSupervisor, ServiceSupervisorError, StandaloneService,
};
use serde_json::Value;
use tauri::{Manager, State};

const STARTUP_TIMEOUT: Duration = Duration::from_secs(10);

#[tauri::command]
async fn template_service_connect(
    service: State<'_, StandaloneService>,
) -> Result<(), ServiceSupervisorError> {
    service.connect().await
}

#[tauri::command]
async fn template_service_request(
    service: State<'_, StandaloneService>,
    method: String,
    params: Value,
) -> Result<Value, ServiceSupervisorError> {
    let params = resolve_standalone_params(&method, params)
        .map_err(|error| ServiceSupervisorError::new(error.code, error.message))?;
    service.request(method, params).await
}

#[tauri::command]
async fn template_service_disconnect(
    service: State<'_, StandaloneService>,
) -> Result<(), ServiceSupervisorError> {
    service.disconnect().await;
    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let data_directory = shared_data_directory()?;
            let endpoint_path = data_directory.join("service.endpoint.json");
            let executable = service_executable(app)?;
            let supervisor = ServiceSupervisor::new(
                endpoint_path,
                data_directory,
                executable,
                "attemplate-standalone",
                env!("CARGO_PKG_VERSION"),
                STARTUP_TIMEOUT,
            );
            app.manage(StandaloneService::new(supervisor));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            template_service_connect,
            template_service_request,
            template_service_disconnect
        ])
        .run(tauri::generate_context!())
        .expect("failed to run AT Template");
}

fn shared_data_directory() -> Result<PathBuf, Box<dyn std::error::Error>> {
    #[cfg(debug_assertions)]
    if let Some(path) = std::env::var_os("ATTEMPLATE_DATA_DIR") {
        return Ok(PathBuf::from(path));
    }
    let environment = DataDirectoryEnvironment {
        home: std::env::var_os("HOME").map(PathBuf::from),
        app_data: std::env::var_os("APPDATA").map(PathBuf::from),
        xdg_data: std::env::var_os("XDG_DATA_HOME").map(PathBuf::from),
    };
    resolve_shared_data_directory(std::env::consts::OS, &environment)
        .map_err(|error| error.into())
}

fn service_executable(app: &tauri::App) -> Result<PathBuf, Box<dyn std::error::Error>> {
    #[cfg(debug_assertions)]
    if let Some(path) = std::env::var_os("ATTEMPLATE_SERVICE_EXECUTABLE") {
        return Ok(PathBuf::from(path));
    }
    let executable_name = if cfg!(windows) {
        "attemplate-service.exe"
    } else {
        "attemplate-service"
    };
    Ok(app.path().resource_dir()?.join(executable_name))
}
