use std::{fs, path::PathBuf};

use attemplate::{
    data_owner::TemplateDataOwner,
    models::TemplateProject,
    standalone_data::{resolve_shared_data_directory, DataDirectoryEnvironment},
};
use serde_json::json;

#[test]
fn fresh_store_reopens_without_takeover_markers_or_backups() {
    let directory = tempfile::tempdir().unwrap();
    let project: TemplateProject = serde_json::from_value(json!({
        "id": "fresh-project", "name": "Fresh template",
        "canvasWidth": 64, "canvasHeight": 64, "layers": [], "assets": [],
        "sourcePsdPath": null, "previewPath": null,
        "createdAt": "2026-12-02T00:00:00Z", "updatedAt": "2026-12-02T00:00:00Z"
    }))
    .unwrap();
    let lease = TemplateDataOwner::claim(directory.path()).unwrap();
    assert!(lease.store().list_templates().unwrap().is_empty());
    lease.store().save_template(project).unwrap();
    drop(lease);
    let reopened = TemplateDataOwner::claim(directory.path()).unwrap();
    assert_eq!(
        reopened.store().list_templates().unwrap()[0].id,
        "fresh-project"
    );
    for path in [
        "template-takeover.json",
        "template-takeover-capability-v1",
        "takeover-backups",
    ] {
        assert!(!directory.path().join(path).exists(), "unexpected {path}");
    }
}

#[test]
fn exclusive_lease_is_released_when_owner_closes() {
    let directory = tempfile::tempdir().unwrap();
    let lease = TemplateDataOwner::claim(directory.path()).unwrap();
    assert_eq!(
        TemplateDataOwner::claim(directory.path()).unwrap_err().code,
        "TEMPLATE_DATA_BUSY"
    );
    drop(lease);
    assert!(TemplateDataOwner::claim(directory.path()).is_ok());
}

#[test]
fn fresh_application_store_never_opens_the_legacy_sibling() {
    let directory = tempfile::tempdir().unwrap();
    let legacy = directory.path().join("com.attson.attool/ecommerce");
    fs::create_dir_all(&legacy).unwrap();
    let original = b"legacy fixture must not be opened as sqlite";
    fs::write(legacy.join("ecommerce_templates.sqlite3"), original).unwrap();
    let root = resolve_shared_data_directory(
        "linux",
        &DataDirectoryEnvironment {
            xdg_data: Some(PathBuf::from(directory.path())),
            ..Default::default()
        },
    )
    .unwrap();
    let lease = TemplateDataOwner::claim(&root).unwrap();
    assert!(lease.store().list_templates().unwrap().is_empty());
    assert_eq!(
        fs::read(legacy.join("ecommerce_templates.sqlite3")).unwrap(),
        original
    );
    assert_eq!(fs::read_dir(legacy).unwrap().count(), 1);
}
