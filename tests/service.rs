use std::fs;

use attemplate::{
    models::{TemplateLayer, TemplateLayerType, TemplateProject, TextLayerData},
    service::TemplateService,
};
use serde_json::{json, Value};

fn sample_project(id: &str) -> TemplateProject {
    TemplateProject {
        id: id.to_string(),
        name: "主图模板".to_string(),
        canvas_width: 64,
        canvas_height: 64,
        layers: vec![TemplateLayer {
            id: "title".to_string(),
            name: "标题".to_string(),
            r#type: TemplateLayerType::Text,
            x: 4.0,
            y: 4.0,
            width: 56.0,
            height: 28.0,
            visible: true,
            opacity: 1.0,
            rotation: 0.0,
            binding_key: None,
            locked: Some(false),
            children: None,
            text: Some(TextLayerData {
                text: "默认标题".to_string(),
                font_family: "Arial".to_string(),
                font_size: 14.0,
                font_weight: json!(400),
                color: "#111111".to_string(),
                stroke_color: None,
                stroke_width: None,
                letter_spacing: None,
                line_height: None,
                align: None,
                font_style: None,
                text_decoration: None,
                orientation: None,
                background_color: None,
                background_radius: None,
                shadow_color: None,
                shadow_blur: None,
                shadow_offset_x: None,
                shadow_offset_y: None,
            }),
            image: None,
            shape: None,
        }],
        assets: vec![],
        source_psd_path: None,
        preview_path: None,
        created_at: "2026-11-30T00:00:00Z".to_string(),
        updated_at: "2026-11-30T00:00:00Z".to_string(),
    }
}

#[tokio::test]
async fn routes_template_crud_assets_settings_and_batch_without_exposing_paths() {
    let root = tempfile::tempdir().unwrap();
    let data_dir = root.path().join("ecommerce");
    let service = TemplateService::new(data_dir).unwrap();

    let saved = service
        .request(
            "template.templates.save",
            json!({ "project": sample_project("tpl-1") }),
        )
        .await
        .unwrap();
    assert_eq!(saved["id"], "tpl-1");
    let listed = service
        .request("template.templates.list", json!({}))
        .await
        .unwrap();
    assert_eq!(listed.as_array().unwrap().len(), 1);
    let loaded = service
        .request("template.templates.load", json!({ "id": "tpl-1" }))
        .await
        .unwrap();
    assert_eq!(loaded["name"], "主图模板");
    let renamed = service
        .request(
            "template.templates.rename",
            json!({ "id": "tpl-1", "name": "新版主图" }),
        )
        .await
        .unwrap();
    assert_eq!(renamed["name"], "新版主图");

    let input_path = root.path().join("variant.png");
    image::RgbaImage::from_pixel(2, 2, image::Rgba([25, 50, 75, 255]))
        .save(&input_path)
        .unwrap();
    let imported = service
        .request(
            "template.assets.import",
            json!({ "sourcePath": input_path }),
        )
        .await
        .unwrap();
    assert_eq!(imported["name"], "variant.png");
    assert!(imported["dataUrl"]
        .as_str()
        .unwrap()
        .starts_with("data:image/png;base64,"));
    let assets = service
        .request("template.assets.list", json!({}))
        .await
        .unwrap();
    assert_eq!(assets.as_array().unwrap().len(), 1);

    let registered = service
        .request(
            "template.batch.sources.register",
            json!({ "sourcePaths": [input_path] }),
        )
        .await
        .unwrap();
    let source = &registered["sources"][0];
    assert!(source["id"].as_str().unwrap().starts_with("source-"));
    assert_eq!(source["name"], "variant.png");
    assert!(source["previewUrl"]
        .as_str()
        .unwrap()
        .starts_with("data:image/png;base64,"));
    assert_no_path(&registered, root.path().to_string_lossy().as_ref());

    let outputs = service
        .request(
            "template.batch.run",
            json!({
                "templateId": "tpl-1",
                "tasks": [{
                    "layerId": "title",
                    "variants": [{ "kind": "text", "value": "活动标题" }]
                }],
                "mode": "product"
            }),
        )
        .await
        .unwrap();
    let output = &outputs[0];
    assert!(output["id"].as_str().unwrap().starts_with("output-"));
    assert_eq!(output["fileName"], "活动标题.png");
    assert!(output["previewUrl"]
        .as_str()
        .unwrap()
        .starts_with("data:image/png;base64,"));
    assert_no_path(&outputs, root.path().to_string_lossy().as_ref());

    let export_dir = root.path().join("exports");
    let saved_count = service
        .request(
            "template.batch.save",
            json!({
                "outputIds": [output["id"].as_str().unwrap()],
                "targetDirectory": export_dir
            }),
        )
        .await
        .unwrap();
    assert_eq!(saved_count, json!(1));
    assert!(fs::read_dir(root.path().join("exports"))
        .unwrap()
        .next()
        .is_some());

    assert_eq!(
        service
            .request(
                "template.settings.update",
                json!({ "key": "propsCollapsed", "value": "0" }),
            )
            .await
            .unwrap(),
        json!({ "updated": true })
    );
    assert_eq!(
        service
            .request("template.settings.get", json!({ "key": "propsCollapsed" }))
            .await
            .unwrap(),
        json!({ "value": "0" })
    );

    service
        .request(
            "template.assets.delete",
            json!({ "assetId": imported["id"].as_str().unwrap() }),
        )
        .await
        .unwrap();
    service
        .request("template.templates.delete", json!({ "id": "tpl-1" }))
        .await
        .unwrap();
}

#[tokio::test]
async fn recognizes_only_the_declared_service_methods() {
    let root = tempfile::tempdir().unwrap();
    let service = TemplateService::new(root.path().join("ecommerce")).unwrap();
    let methods = [
        "template.templates.list",
        "template.templates.load",
        "template.templates.save",
        "template.templates.rename",
        "template.templates.delete",
        "template.psd.import",
        "template.assets.import",
        "template.assets.save",
        "template.assets.list",
        "template.assets.delete",
        "template.batch.sources.register",
        "template.batch.run",
        "template.batch.save",
        "template.settings.get",
        "template.settings.update",
    ];

    for method in methods {
        if let Err(error) = service.request(method, json!({})).await {
            assert_ne!(error.code, "TEMPLATE_METHOD_NOT_FOUND", "{method}");
        }
    }
    for method in [
        "template.process.spawn",
        "template.batch.unknown",
        "template.settings.reset",
    ] {
        let error = service.request(method, json!({})).await.unwrap_err();
        assert_eq!(error.code, "TEMPLATE_METHOD_NOT_FOUND");
    }
}

#[tokio::test]
async fn bounds_registered_sources_and_validates_preferences() {
    let root = tempfile::tempdir().unwrap();
    let service = TemplateService::new(root.path().join("ecommerce")).unwrap();
    let paths = vec!["/tmp/image.png"; 501];

    let error = service
        .request(
            "template.batch.sources.register",
            json!({ "sourcePaths": paths }),
        )
        .await
        .unwrap_err();
    assert_eq!(error.code, "TEMPLATE_SOURCE_LIMIT_EXCEEDED");

    for params in [
        json!({ "key": "unknown", "value": "0" }),
        json!({ "key": "propsCollapsed", "value": "yes" }),
    ] {
        let error = service
            .request("template.settings.update", params)
            .await
            .unwrap_err();
        assert_eq!(error.code, "TEMPLATE_SETTING_INVALID");
    }
}

fn assert_no_path(value: &Value, forbidden_root: &str) {
    let encoded = serde_json::to_string(value).unwrap();
    assert!(
        !encoded.contains(forbidden_root),
        "response exposed {forbidden_root}: {encoded}"
    );
    assert!(
        !encoded.contains("file://"),
        "response exposed a file URL: {encoded}"
    );
}

#[tokio::test]
async fn image_batch_accepts_the_frontend_source_id_and_renders_the_registered_pixels() {
    use base64::Engine;
    let root = tempfile::tempdir().unwrap();
    let service = TemplateService::new(root.path().join("fresh-template")).unwrap();
    let input = root.path().join("variant.png");
    image::RgbaImage::from_pixel(2, 2, image::Rgba([255, 0, 0, 255]))
        .save(&input)
        .unwrap();
    let asset = service
        .request("template.assets.import", json!({"sourcePath":input}))
        .await
        .unwrap();
    let mut project = serde_json::to_value(sample_project("image-batch")).unwrap();
    project["layers"][0]["type"] = json!("image");
    project["layers"][0]["text"] = Value::Null;
    project["layers"][0]["image"] =
        json!({"assetId":asset["id"],"fit":"stretch","replaceable":true});
    project["assets"] = json!([asset]);
    service
        .request("template.templates.save", json!({"project":project}))
        .await
        .unwrap();
    image::RgbaImage::from_pixel(2, 2, image::Rgba([0, 0, 255, 255]))
        .save(&input)
        .unwrap();
    let registered = service
        .request(
            "template.batch.sources.register",
            json!({"sourcePaths":[input]}),
        )
        .await
        .unwrap();
    let outputs = service.request("template.batch.run",json!({
        "templateId":"image-batch","mode":"parallel",
        "tasks":[{"layerId":"title","variants":[{"kind":"image","sourceId":registered["sources"][0]["id"]}]}]
    })).await.unwrap();
    assert_eq!(outputs.as_array().unwrap().len(), 1);
    assert_no_path(&outputs, root.path().to_str().unwrap());
    let encoded = outputs[0]["previewUrl"]
        .as_str()
        .unwrap()
        .split_once(',')
        .unwrap()
        .1;
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(encoded)
        .unwrap();
    let rendered = image::load_from_memory(&bytes).unwrap().to_rgba8();
    assert_eq!(rendered.dimensions(), (64, 64));
    assert_eq!(rendered.get_pixel(20, 15).0, [0, 0, 255, 255]);
}
