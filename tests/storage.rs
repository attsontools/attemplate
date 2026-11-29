use std::fs;

use attemplate::{models::*, storage::EcommerceStore};
use base64::{engine::general_purpose::STANDARD as BASE64_STANDARD, Engine as _};

fn sample_project() -> TemplateProject {
    TemplateProject {
        id: "tpl-test".to_string(),
        name: "双人椅主图".to_string(),
        canvas_width: 1000,
        canvas_height: 1000,
        layers: vec![TemplateLayer {
            id: "layer-title".to_string(),
            name: "{{title}} 大标题".to_string(),
            r#type: TemplateLayerType::Text,
            x: 10.0,
            y: 900.0,
            width: 980.0,
            height: 80.0,
            visible: true,
            opacity: 1.0,
            rotation: 0.0,
            binding_key: Some("title".to_string()),
            locked: Some(false),
            children: None,
            text: Some(TextLayerData {
                text: "便携小沙发".to_string(),
                font_family: "STHupo".to_string(),
                font_size: 48.0,
                font_weight: serde_json::json!(700),
                color: "#ffffff".to_string(),
                stroke_color: None,
                stroke_width: None,
                letter_spacing: None,
                line_height: None,
                align: Some(TextAlign::Center),
                font_style: Some(TextFontStyle::Italic),
                text_decoration: Some(TextDecoration::Underline),
                orientation: None,
                background_color: Some("#fff1b8".to_string()),
                background_radius: Some(12.0),
                shadow_color: Some("#000000".to_string()),
                shadow_blur: Some(4.0),
                shadow_offset_x: Some(2.0),
                shadow_offset_y: Some(3.0),
            }),
            image: None,
            shape: None,
        }],
        assets: vec![],
        source_psd_path: Some("/tmp/source.psd".to_string()),
        preview_path: None,
        created_at: "2026-05-07 00:00:00".to_string(),
        updated_at: "2026-05-07 00:00:00".to_string(),
    }
}

#[test]
fn saves_lists_and_loads_templates() {
    let root = std::env::temp_dir().join(format!("attool-store-{}", uuid::Uuid::new_v4()));
    fs::create_dir_all(&root).unwrap();
    let store = EcommerceStore::new(root.clone()).unwrap();

    let saved = store.save_template(sample_project()).unwrap();
    assert_eq!(saved.name, "双人椅主图");

    let summaries = store.list_templates().unwrap();
    assert_eq!(summaries.len(), 1);
    assert_eq!(summaries[0].id, "tpl-test");

    let loaded = store.load_template("tpl-test").unwrap();
    assert_eq!(loaded.layers[0].binding_key.as_deref(), Some("title"));
    let loaded_text = loaded.layers[0].text.as_ref().unwrap();
    assert_eq!(loaded_text.font_style, Some(TextFontStyle::Italic));
    assert_eq!(loaded_text.text_decoration, Some(TextDecoration::Underline));
    assert_eq!(loaded_text.background_color.as_deref(), Some("#fff1b8"));
    assert_eq!(loaded_text.background_radius, Some(12.0));
    assert_eq!(loaded_text.shadow_color.as_deref(), Some("#000000"));
    assert_eq!(loaded_text.shadow_blur, Some(4.0));
    assert_eq!(loaded_text.shadow_offset_x, Some(2.0));
    assert_eq!(loaded_text.shadow_offset_y, Some(3.0));

    fs::remove_dir_all(root).unwrap();
}

#[test]
fn persists_embedded_project_assets_for_rendering() {
    let root = tempfile::tempdir().unwrap();
    let store = EcommerceStore::new(root.path().to_path_buf()).unwrap();
    let bytes = b"embedded image bytes";
    let mut project = sample_project();
    project.assets.push(TemplateAsset {
        id: "asset-embedded".to_string(),
        name: "Embedded.png".to_string(),
        data_url: format!("data:image/png;base64,{}", BASE64_STANDARD.encode(bytes)),
        source_layer_id: Some("layer-image".to_string()),
        mime_type: "image/png".to_string(),
        width: 10,
        height: 20,
        created_at: "2026-11-30T00:00:00Z".to_string(),
    });

    store.save_template(project).unwrap();

    assert_eq!(store.load_asset_bytes("asset-embedded").unwrap(), bytes);
}
