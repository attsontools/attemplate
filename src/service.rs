use std::{
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
    sync::Mutex,
};

use base64::{engine::general_purpose::STANDARD as BASE64_STANDARD, Engine as _};
use serde::Deserialize;
use serde_json::{json, Value};
use uuid::Uuid;

use crate::{
    data_owner::{TemplateDataLease, TemplateDataOwner},
    models::{BatchRunMode, BatchTaskInput, BatchVariantInput, TemplateProject},
    psd_bridge::import_psd,
    render::run_batch_tasks,
    storage::EcommerceStore,
};

const MAX_REGISTERED_SOURCES: usize = 500;
const MAX_REGISTERED_OUTPUTS: usize = 500;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServiceError {
    pub code: String,
    pub message: String,
    pub retryable: bool,
}

impl ServiceError {
    pub fn new(code: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            code: code.into(),
            message: message.into(),
            retryable: false,
        }
    }
}

impl std::fmt::Display for ServiceError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{}: {}", self.code, self.message)
    }
}

impl std::error::Error for ServiceError {}

#[derive(Default)]
struct Registries {
    sources: HashMap<String, PathBuf>,
    outputs: HashMap<String, PathBuf>,
}

pub struct TemplateService {
    store: EcommerceStore,
    _data_lease: TemplateDataLease,
    registries: Mutex<Registries>,
}

impl TemplateService {
    pub fn new(root: PathBuf) -> Result<Self, ServiceError> {
        let data_lease = TemplateDataOwner::claim(&root)?;
        Ok(Self {
            store: data_lease.store().clone(),
            _data_lease: data_lease,
            registries: Mutex::new(Registries::default()),
        })
    }

    pub async fn request(&self, method: &str, params: Value) -> Result<Value, ServiceError> {
        match method {
            "template.templates.list" => serialize(self.store.list_templates()?),
            "template.templates.load" => {
                let params: IdParams = decode(params)?;
                serialize(self.store.load_template(&params.id)?)
            }
            "template.templates.save" => {
                let params: SaveTemplateParams = decode(params)?;
                serialize(self.store.save_template(params.project)?)
            }
            "template.templates.rename" => {
                let params: RenameTemplateParams = decode(params)?;
                serialize(self.store.rename_template(&params.id, &params.name)?)
            }
            "template.templates.delete" => {
                let params: IdParams = decode(params)?;
                self.store.delete_template(&params.id)?;
                Ok(Value::Null)
            }
            "template.psd.import" => {
                let params: SourcePathParams = decode(params)?;
                let import_directory =
                    tempfile::tempdir_in(self.store.root_dir()).map_err(operation_failed)?;
                let project = import_psd(Path::new(&params.source_path), import_directory.path())
                    .map_err(operation_failed)?;
                serialize(self.store.save_template(project)?)
            }
            "template.assets.import" => {
                let params: SourcePathParams = decode(params)?;
                let path = PathBuf::from(params.source_path);
                let bytes = fs::read(&path).map_err(operation_failed)?;
                serialize(
                    self.store
                        .save_asset(file_name(&path), mime_type(&path), bytes)?,
                )
            }
            "template.assets.save" => {
                let params: SaveAssetParams = decode(params)?;
                serialize(
                    self.store
                        .save_asset(params.name, params.mime_type, params.bytes)?,
                )
            }
            "template.assets.list" => serialize(self.store.list_assets()?),
            "template.assets.delete" => {
                let params: AssetIdParams = decode(params)?;
                self.store.delete_asset(&params.asset_id)?;
                Ok(Value::Null)
            }
            "template.batch.sources.register" => self.register_sources(params),
            "template.batch.run" => self.run_batch(params),
            "template.batch.save" => self.save_outputs(params),
            "template.settings.get" => {
                let params: SettingKeyParams = decode(params)?;
                validate_setting_key(&params.key)?;
                Ok(json!({ "value": self.store.get_setting(&params.key)? }))
            }
            "template.settings.update" => {
                let params: SettingUpdateParams = decode(params)?;
                validate_setting(&params.key, &params.value)?;
                self.store.set_setting(&params.key, &params.value)?;
                Ok(json!({ "updated": true }))
            }
            _ => Err(ServiceError::new(
                "TEMPLATE_METHOD_NOT_FOUND",
                "template service method was not found",
            )),
        }
    }

    fn register_sources(&self, params: Value) -> Result<Value, ServiceError> {
        let params: RegisterSourcesParams = decode(params)?;
        if params.source_paths.is_empty() || params.source_paths.len() > MAX_REGISTERED_SOURCES {
            return Err(ServiceError::new(
                "TEMPLATE_SOURCE_LIMIT_EXCEEDED",
                "template source registration must contain 1 to 500 files",
            ));
        }
        let mut prepared = Vec::with_capacity(params.source_paths.len());
        for source_path in params.source_paths {
            let path = PathBuf::from(source_path);
            let bytes = fs::read(&path).map_err(operation_failed)?;
            image::load_from_memory(&bytes).map_err(operation_failed)?;
            prepared.push((
                format!("source-{}", Uuid::new_v4().simple()),
                path.clone(),
                file_name(&path),
                data_url(&path, &bytes),
            ));
        }
        let mut registries = self.registries.lock().map_err(registry_failed)?;
        if registries.sources.len().saturating_add(prepared.len()) > MAX_REGISTERED_SOURCES {
            return Err(ServiceError::new(
                "TEMPLATE_SOURCE_LIMIT_EXCEEDED",
                "template source registry is full",
            ));
        }
        let sources = prepared
            .into_iter()
            .map(|(id, path, name, preview_url)| {
                registries.sources.insert(id.clone(), path);
                json!({ "id": id, "name": name, "previewUrl": preview_url })
            })
            .collect::<Vec<_>>();
        Ok(json!({ "sources": sources }))
    }

    fn run_batch(&self, params: Value) -> Result<Value, ServiceError> {
        let params: RunBatchParams = decode(params)?;
        let sources = self.registries.lock().map_err(registry_failed)?;
        let tasks = params
            .tasks
            .into_iter()
            .map(|task| {
                let variants = task
                    .variants
                    .into_iter()
                    .map(|variant| match variant {
                        ServiceBatchVariant::Image { source_id } => sources
                            .sources
                            .get(&source_id)
                            .map(|path| BatchVariantInput::Image {
                                source_path: path.to_string_lossy().into_owned(),
                            })
                            .ok_or_else(|| {
                                ServiceError::new(
                                    "TEMPLATE_SOURCE_NOT_FOUND",
                                    "registered template source was not found",
                                )
                            }),
                        ServiceBatchVariant::Text { value } => {
                            Ok(BatchVariantInput::Text { value })
                        }
                    })
                    .collect::<Result<Vec<_>, _>>()?;
                Ok(BatchTaskInput {
                    layer_id: task.layer_id,
                    variants,
                })
            })
            .collect::<Result<Vec<_>, ServiceError>>()?;
        drop(sources);

        let rendered = run_batch_tasks(&self.store, &params.template_id, &tasks, params.mode)?;
        let mut registries = self.registries.lock().map_err(registry_failed)?;
        if registries.outputs.len().saturating_add(rendered.len()) > MAX_REGISTERED_OUTPUTS {
            return Err(ServiceError::new(
                "TEMPLATE_OUTPUT_LIMIT_EXCEEDED",
                "template output registry is full",
            ));
        }
        let mut outputs = Vec::with_capacity(rendered.len());
        for output in rendered {
            let path = PathBuf::from(output.file_path);
            let bytes = fs::read(&path).map_err(operation_failed)?;
            let id = format!("output-{}", Uuid::new_v4().simple());
            registries.outputs.insert(id.clone(), path);
            outputs.push(json!({
                "id": id,
                "fileName": output.file_name,
                "previewUrl": data_url(Path::new(&output.file_name), &bytes)
            }));
        }
        Ok(Value::Array(outputs))
    }

    fn save_outputs(&self, params: Value) -> Result<Value, ServiceError> {
        let params: SaveOutputsParams = decode(params)?;
        if params.output_ids.is_empty() {
            return Err(invalid_params("outputIds must not be empty"));
        }
        let registries = self.registries.lock().map_err(registry_failed)?;
        let paths = params
            .output_ids
            .iter()
            .map(|id| {
                registries.outputs.get(id).ok_or_else(|| {
                    ServiceError::new(
                        "TEMPLATE_OUTPUT_NOT_FOUND",
                        "registered template output was not found",
                    )
                })
            })
            .map(|result| result.map(|path| path.to_string_lossy().into_owned()))
            .collect::<Result<Vec<_>, _>>()?;
        drop(registries);
        serialize(
            self.store
                .save_batch_outputs(&paths, &params.target_directory)?,
        )
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct IdParams {
    id: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct AssetIdParams {
    asset_id: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SaveTemplateParams {
    project: TemplateProject,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RenameTemplateParams {
    id: String,
    name: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SourcePathParams {
    source_path: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SaveAssetParams {
    name: String,
    mime_type: String,
    bytes: Vec<u8>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RegisterSourcesParams {
    source_paths: Vec<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RunBatchParams {
    template_id: String,
    tasks: Vec<ServiceBatchTask>,
    #[serde(default)]
    mode: BatchRunMode,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ServiceBatchTask {
    layer_id: String,
    variants: Vec<ServiceBatchVariant>,
}

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
enum ServiceBatchVariant {
    #[serde(rename_all = "camelCase")]
    Image {
        source_id: String,
    },
    Text {
        value: String,
    },
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SaveOutputsParams {
    output_ids: Vec<String>,
    target_directory: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SettingKeyParams {
    key: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SettingUpdateParams {
    key: String,
    value: String,
}

fn validate_setting_key(key: &str) -> Result<(), ServiceError> {
    if key == "propsCollapsed" {
        Ok(())
    } else {
        Err(ServiceError::new(
            "TEMPLATE_SETTING_INVALID",
            "template setting is invalid",
        ))
    }
}

fn validate_setting(key: &str, value: &str) -> Result<(), ServiceError> {
    validate_setting_key(key)?;
    if value == "0" || value == "1" {
        Ok(())
    } else {
        Err(ServiceError::new(
            "TEMPLATE_SETTING_INVALID",
            "template setting is invalid",
        ))
    }
}

fn decode<T: for<'de> Deserialize<'de>>(params: Value) -> Result<T, ServiceError> {
    serde_json::from_value(params)
        .map_err(|_| invalid_params("template service params are invalid"))
}

fn serialize(value: impl serde::Serialize) -> Result<Value, ServiceError> {
    serde_json::to_value(value).map_err(operation_failed)
}

fn file_name(path: &Path) -> String {
    path.file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| "image".to_string())
}

fn mime_type(path: &Path) -> String {
    match path
        .extension()
        .and_then(|value| value.to_str())
        .map(str::to_ascii_lowercase)
        .as_deref()
    {
        Some("jpg" | "jpeg") => "image/jpeg",
        Some("webp") => "image/webp",
        Some("gif") => "image/gif",
        _ => "image/png",
    }
    .to_string()
}

fn data_url(path: &Path, bytes: &[u8]) -> String {
    format!(
        "data:{};base64,{}",
        mime_type(path),
        BASE64_STANDARD.encode(bytes)
    )
}

fn invalid_params(message: &str) -> ServiceError {
    ServiceError::new("TEMPLATE_REQUEST_INVALID", message)
}

fn operation_failed(error: impl std::fmt::Display) -> ServiceError {
    ServiceError::new("TEMPLATE_OPERATION_FAILED", error.to_string())
}

fn registry_failed<T>(_error: std::sync::PoisonError<T>) -> ServiceError {
    ServiceError::new(
        "TEMPLATE_REGISTRY_UNAVAILABLE",
        "template registry is unavailable",
    )
}

impl From<String> for ServiceError {
    fn from(message: String) -> Self {
        operation_failed(message)
    }
}
