use std::{
    path::{Path, PathBuf},
    process::{Command, Output},
};

use base64::{engine::general_purpose::STANDARD as BASE64_STANDARD, Engine as _};
use serde_json::Value;

use crate::models::TemplateProject;

pub fn import_psd(psd_path: &Path, output_dir: &Path) -> Result<TemplateProject, String> {
    validate_psd_path(psd_path)?;
    std::fs::create_dir_all(output_dir)
        .map_err(|error| format!("创建模板输出目录失败：{error}"))?;
    let executable = std::env::current_exe()
        .map_err(|error| format!("无法定位 Template Service 可执行文件：{error}"))?;
    let sidecar = sidecar_path_for_executable(&executable)?;
    if !sidecar.is_file() {
        return Err(format!(
            "PSD 解析器缺失，请重新安装 Template：{}",
            sidecar.display()
        ));
    }

    let output = Command::new(sidecar)
        .arg("--psd")
        .arg(psd_path)
        .arg("--output-dir")
        .arg(output_dir)
        .output()
        .map_err(|error| format!("启动 PSD 解析器失败：{error}"))?;
    parse_bridge_output(output)
}

pub fn sidecar_path_for_executable(executable: &Path) -> Result<PathBuf, String> {
    let directory = executable
        .parent()
        .ok_or_else(|| "无法解析 Template Service 安装目录".to_string())?;
    Ok(directory.join(format!("psd-bridge{}", std::env::consts::EXE_SUFFIX)))
}

fn validate_psd_path(psd_path: &Path) -> Result<(), String> {
    if !psd_path.is_file() {
        return Err("PSD 文件不存在".to_string());
    }
    if psd_path
        .extension()
        .and_then(|value| value.to_str())
        .map(str::to_ascii_lowercase)
        .as_deref()
        != Some("psd")
    {
        return Err("请选择 PSD 文件".to_string());
    }
    Ok(())
}

fn parse_bridge_output(output: Output) -> Result<TemplateProject, String> {
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!("PSD 解析失败：{}", stderr.trim()));
    }
    let mut value: Value = serde_json::from_slice(&output.stdout)
        .map_err(|error| format!("读取 PSD 解析结果失败：{error}"))?;
    normalize_bridge_paths(&mut value)?;
    serde_json::from_value(value).map_err(|error| format!("读取 PSD 解析结果失败：{error}"))
}

fn normalize_bridge_paths(value: &mut Value) -> Result<(), String> {
    let project = value
        .as_object_mut()
        .ok_or_else(|| "PSD 解析结果不是项目对象".to_string())?;
    let assets = project
        .get_mut("assets")
        .and_then(Value::as_array_mut)
        .ok_or_else(|| "PSD 解析结果缺少素材".to_string())?;
    for asset in assets {
        let asset = asset
            .as_object_mut()
            .ok_or_else(|| "PSD 解析素材无效".to_string())?;
        let path = asset
            .remove("path")
            .and_then(|path| path.as_str().map(PathBuf::from))
            .ok_or_else(|| "PSD 解析素材缺少输出文件".to_string())?;
        let bytes = std::fs::read(&path)
            .map_err(|error| format!("读取 PSD 解析素材失败 {}：{error}", path.display()))?;
        let mime_type = asset
            .get("mimeType")
            .and_then(Value::as_str)
            .unwrap_or("image/png");
        asset.insert(
            "dataUrl".to_string(),
            Value::String(format!(
                "data:{mime_type};base64,{}",
                BASE64_STANDARD.encode(bytes)
            )),
        );
    }
    project.insert("sourcePsdPath".to_string(), Value::Null);
    project.insert("previewPath".to_string(), Value::Null);
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::process::ExitStatus;

    #[cfg(unix)]
    use std::os::unix::process::ExitStatusExt;
    #[cfg(windows)]
    use std::os::windows::process::ExitStatusExt;

    use serde_json::json;

    use super::{parse_bridge_output, Output};

    #[test]
    fn converts_sidecar_asset_paths_to_data_urls() {
        let directory = tempfile::tempdir().unwrap();
        let asset = directory.path().join("asset.png");
        std::fs::write(&asset, b"png bytes").unwrap();
        let stdout = serde_json::to_vec(&json!({
            "id": "tpl-1",
            "name": "Template",
            "canvasWidth": 10,
            "canvasHeight": 10,
            "layers": [],
            "assets": [{
                "id": "asset-1",
                "name": "Image",
                "path": asset,
                "sourceLayerId": null,
                "mimeType": "image/png",
                "width": 1,
                "height": 1
            }],
            "sourcePsdPath": "/private/source.psd",
            "previewPath": "/private/preview.png",
            "createdAt": "2026-11-30T00:00:00Z",
            "updatedAt": "2026-11-30T00:00:00Z"
        }))
        .unwrap();

        let project = parse_bridge_output(Output {
            status: success_status(),
            stdout,
            stderr: Vec::new(),
        })
        .unwrap();

        assert!(project.assets[0]
            .data_url
            .starts_with("data:image/png;base64,"));
        assert_eq!(project.source_psd_path, None);
        assert_eq!(project.preview_path, None);
    }

    #[cfg(unix)]
    fn success_status() -> ExitStatus {
        ExitStatus::from_raw(0)
    }

    #[cfg(windows)]
    fn success_status() -> ExitStatus {
        ExitStatus::from_raw(0)
    }
}
