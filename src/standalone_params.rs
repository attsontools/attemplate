use serde_json::{Map, Value};

use crate::ServiceError;

pub fn resolve_standalone_params(method: &str, params: Value) -> Result<Value, ServiceError> {
    if !matches!(
        method,
        "template.psd.import"
            | "template.assets.import"
            | "template.batch.sources.register"
            | "template.batch.save"
    ) {
        return Ok(params);
    }
    let mut params = params.as_object().cloned().ok_or_else(invalid_params)?;
    match method {
        "template.psd.import" | "template.assets.import" => {
            let path = take_string(&mut params, "fileToken")?;
            params.insert("sourcePath".to_string(), Value::String(path));
        }
        "template.batch.sources.register" => {
            let paths = params
                .remove("fileTokens")
                .and_then(|value| value.as_array().cloned())
                .filter(|values| !values.is_empty())
                .ok_or_else(invalid_params)?
                .into_iter()
                .map(|value| {
                    value
                        .as_str()
                        .filter(|path| !path.is_empty())
                        .map(|path| Value::String(path.to_string()))
                        .ok_or_else(invalid_params)
                })
                .collect::<Result<Vec<_>, _>>()?;
            params.insert("sourcePaths".to_string(), Value::Array(paths));
        }
        "template.batch.save" => {
            let path = take_string(&mut params, "directoryToken")?;
            params.insert("targetDirectory".to_string(), Value::String(path));
        }
        _ => unreachable!(),
    }
    Ok(Value::Object(params))
}

fn take_string(params: &mut Map<String, Value>, key: &str) -> Result<String, ServiceError> {
    params
        .remove(key)
        .and_then(|value| value.as_str().map(str::to_string))
        .filter(|value| !value.is_empty())
        .ok_or_else(invalid_params)
}

fn invalid_params() -> ServiceError {
    ServiceError::new(
        "TEMPLATE_REQUEST_INVALID",
        "standalone template picker parameters are invalid",
    )
}
