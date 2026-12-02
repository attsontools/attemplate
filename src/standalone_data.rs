use std::path::PathBuf;

use crate::ServiceError;

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct DataDirectoryEnvironment {
    pub home: Option<PathBuf>,
    pub app_data: Option<PathBuf>,
    pub xdg_data: Option<PathBuf>,
}

pub fn resolve_shared_data_directory(
    platform: &str,
    environment: &DataDirectoryEnvironment,
) -> Result<PathBuf, ServiceError> {
    let root = match platform {
        "macos" => environment
            .home
            .as_ref()
            .map(|home| home.join("Library").join("Application Support")),
        "windows" => environment.app_data.clone(),
        "linux" => environment.xdg_data.clone().or_else(|| {
            environment
                .home
                .as_ref()
                .map(|home| home.join(".local").join("share"))
        }),
        _ => None,
    }
    .ok_or_else(data_directory_unavailable)?;
    Ok(root
        .join("com.attson.attool")
        .join("native-services")
        .join("com.attson.template"))
}

fn data_directory_unavailable() -> ServiceError {
    ServiceError::new(
        "TEMPLATE_DATA_DIRECTORY_UNAVAILABLE",
        "cannot resolve the shared Template application data directory",
    )
}
