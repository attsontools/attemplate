use attemplate::standalone_params::resolve_standalone_params;
use serde_json::json;

#[test]
fn resolves_standalone_picker_paths_to_service_side_parameters() {
    assert_eq!(
        resolve_standalone_params(
            "template.psd.import",
            json!({ "fileToken": "/tmp/template.psd" }),
        )
        .unwrap(),
        json!({ "sourcePath": "/tmp/template.psd" })
    );
    assert_eq!(
        resolve_standalone_params(
            "template.assets.import",
            json!({ "fileToken": "/tmp/image.png" }),
        )
        .unwrap(),
        json!({ "sourcePath": "/tmp/image.png" })
    );
    assert_eq!(
        resolve_standalone_params(
            "template.batch.sources.register",
            json!({ "fileTokens": ["/tmp/a.png", "/tmp/b.png"] }),
        )
        .unwrap(),
        json!({ "sourcePaths": ["/tmp/a.png", "/tmp/b.png"] })
    );
    assert_eq!(
        resolve_standalone_params(
            "template.batch.save",
            json!({ "outputIds": ["output-1"], "directoryToken": "/tmp/exports" }),
        )
        .unwrap(),
        json!({ "outputIds": ["output-1"], "targetDirectory": "/tmp/exports" })
    );
}

#[test]
fn rejects_missing_or_malformed_standalone_picker_paths() {
    for (method, params) in [
        ("template.psd.import", json!({})),
        ("template.assets.import", json!({ "fileToken": "" })),
        (
            "template.batch.sources.register",
            json!({ "fileTokens": [] }),
        ),
        (
            "template.batch.sources.register",
            json!({ "fileTokens": [1] }),
        ),
        ("template.batch.save", json!({ "directoryToken": null })),
    ] {
        let error = resolve_standalone_params(method, params).unwrap_err();
        assert_eq!(error.code, "TEMPLATE_REQUEST_INVALID");
    }
}
