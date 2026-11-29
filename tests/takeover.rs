use std::fs;

use attemplate::{models::TemplateProject, storage::EcommerceStore, takeover::TemplateDataOwner};
use rusqlite::Connection;
use serde_json::{json, Value};

const DATABASE: &str = "ecommerce_templates.sqlite3";
const CAPABILITY: &str = "template-takeover-capability-v1";
const MARKER: &str = "template-takeover.json";
const BACKUP: &str = "takeover-backups/v1/ecommerce_templates.sqlite3";

fn sample_project(id: &str) -> TemplateProject {
    serde_json::from_value(json!({
        "id": id,
        "name": "Legacy template",
        "canvasWidth": 64,
        "canvasHeight": 64,
        "layers": [],
        "assets": [],
        "sourcePsdPath": null,
        "previewPath": null,
        "createdAt": "2026-11-30T00:00:00Z",
        "updatedAt": "2026-11-30T00:00:00Z"
    }))
    .unwrap()
}

fn create_legacy_database(root: &std::path::Path) -> Vec<u8> {
    let store = EcommerceStore::new(root.to_path_buf()).unwrap();
    store.save_template(sample_project("tpl-legacy")).unwrap();
    fs::read(root.join(DATABASE)).unwrap()
}

fn write_capability(root: &std::path::Path) {
    fs::write(root.join(CAPABILITY), b"1\n").unwrap();
}

fn read_marker(root: &std::path::Path) -> Value {
    serde_json::from_slice(&fs::read(root.join(MARKER)).unwrap()).unwrap()
}

#[test]
fn backs_up_and_claims_a_valid_legacy_database() {
    let directory = tempfile::tempdir().unwrap();
    create_legacy_database(directory.path());
    Connection::open(directory.path().join(DATABASE))
        .unwrap()
        .execute("DROP TABLE template_settings", [])
        .unwrap();
    let original = fs::read(directory.path().join(DATABASE)).unwrap();
    write_capability(directory.path());

    let lease = TemplateDataOwner::claim(directory.path()).unwrap();

    assert_eq!(fs::read(directory.path().join(BACKUP)).unwrap(), original);
    assert_eq!(
        read_marker(directory.path()),
        json!({
            "protocolVersion": 1,
            "appId": "com.attson.template",
            "state": "owned"
        })
    );
    assert_eq!(lease.store().list_templates().unwrap().len(), 1);
}

#[test]
fn rejects_a_corrupt_legacy_database_without_changing_it_or_claiming() {
    let directory = tempfile::tempdir().unwrap();
    let database = directory.path().join(DATABASE);
    let original = b"not a sqlite database";
    fs::write(&database, original).unwrap();
    write_capability(directory.path());

    let error = TemplateDataOwner::claim(directory.path()).unwrap_err();

    assert_eq!(error.code, "TEMPLATE_DATA_INVALID");
    assert_eq!(fs::read(database).unwrap(), original);
    assert!(!directory.path().join(MARKER).exists());
}

#[test]
fn rejects_invalid_project_json_without_changing_the_database_or_claiming() {
    let directory = tempfile::tempdir().unwrap();
    create_legacy_database(directory.path());
    let database = directory.path().join(DATABASE);
    Connection::open(&database)
        .unwrap()
        .execute(
            "UPDATE ecommerce_templates SET project_json = ?1 WHERE id = ?2",
            ("not-json", "tpl-legacy"),
        )
        .unwrap();
    let original = fs::read(&database).unwrap();
    write_capability(directory.path());

    let error = TemplateDataOwner::claim(directory.path()).unwrap_err();

    assert_eq!(error.code, "TEMPLATE_DATA_INVALID");
    assert_eq!(fs::read(database).unwrap(), original);
    assert!(!directory.path().join(MARKER).exists());
}

#[test]
fn reuses_an_owned_marker_without_replacing_the_backup() {
    let directory = tempfile::tempdir().unwrap();
    create_legacy_database(directory.path());
    write_capability(directory.path());
    drop(TemplateDataOwner::claim(directory.path()).unwrap());
    fs::remove_file(directory.path().join(CAPABILITY)).unwrap();
    fs::write(directory.path().join(BACKUP), b"existing backup").unwrap();

    let lease = TemplateDataOwner::claim(directory.path()).unwrap();

    assert_eq!(
        fs::read(directory.path().join(BACKUP)).unwrap(),
        b"existing backup"
    );
    assert_eq!(lease.store().list_templates().unwrap().len(), 1);
}

#[test]
fn resumes_after_schema_migration_completed_before_the_owned_marker() {
    let directory = tempfile::tempdir().unwrap();
    create_legacy_database(directory.path());
    let backup = directory.path().join(BACKUP);
    fs::create_dir_all(backup.parent().unwrap()).unwrap();
    fs::copy(directory.path().join(DATABASE), &backup).unwrap();
    Connection::open(&backup)
        .unwrap()
        .execute("DROP TABLE template_settings", [])
        .unwrap();
    let original_backup = fs::read(&backup).unwrap();
    write_capability(directory.path());

    let lease = TemplateDataOwner::claim(directory.path()).unwrap();

    assert_eq!(fs::read(backup).unwrap(), original_backup);
    assert_eq!(read_marker(directory.path())["state"], "owned");
    assert_eq!(lease.store().list_templates().unwrap().len(), 1);
}

#[test]
fn rejects_an_unrelated_existing_backup() {
    let directory = tempfile::tempdir().unwrap();
    create_legacy_database(directory.path());
    let unrelated = tempfile::tempdir().unwrap();
    let store = EcommerceStore::new(unrelated.path().to_path_buf()).unwrap();
    store
        .save_template(sample_project("tpl-unrelated"))
        .unwrap();
    let backup = directory.path().join(BACKUP);
    fs::create_dir_all(backup.parent().unwrap()).unwrap();
    fs::copy(unrelated.path().join(DATABASE), backup).unwrap();
    write_capability(directory.path());

    let error = TemplateDataOwner::claim(directory.path()).unwrap_err();

    assert_eq!(error.code, "TEMPLATE_BACKUP_CONFLICT");
    assert!(!directory.path().join(MARKER).exists());
}

#[test]
fn rejects_invalid_and_foreign_markers() {
    for marker in [
        b"not-json".as_slice(),
        br#"{"protocolVersion":1,"appId":"com.other.app","state":"owned"}"#,
        br#"{"protocolVersion":1,"appId":"com.attson.template","state":"migrating"}"#,
    ] {
        let directory = tempfile::tempdir().unwrap();
        fs::write(directory.path().join(MARKER), marker).unwrap();

        let error = TemplateDataOwner::claim(directory.path()).unwrap_err();

        assert_eq!(error.code, "TEMPLATE_TAKEOVER_MARKER_INVALID");
        assert!(!directory.path().join(DATABASE).exists());
    }
}

#[test]
fn rejects_a_second_owner_while_the_first_lease_is_alive() {
    let directory = tempfile::tempdir().unwrap();
    let lease = TemplateDataOwner::claim(directory.path()).unwrap();

    let error = TemplateDataOwner::claim(directory.path()).unwrap_err();

    assert_eq!(error.code, "TEMPLATE_DATA_BUSY");
    drop(lease);
}

#[test]
fn initializes_and_claims_a_fresh_data_directory_without_a_backup() {
    let directory = tempfile::tempdir().unwrap();

    let lease = TemplateDataOwner::claim(directory.path()).unwrap();

    assert!(directory.path().join(DATABASE).is_file());
    assert!(!directory.path().join(BACKUP).exists());
    assert_eq!(read_marker(directory.path())["state"], "owned");
    assert!(lease.store().list_templates().unwrap().is_empty());
}

#[test]
fn refuses_to_claim_legacy_data_without_host_capability() {
    let directory = tempfile::tempdir().unwrap();
    let original = create_legacy_database(directory.path());

    let error = TemplateDataOwner::claim(directory.path()).unwrap_err();

    assert_eq!(error.code, "TEMPLATE_TAKEOVER_NOT_AUTHORIZED");
    assert_eq!(fs::read(directory.path().join(DATABASE)).unwrap(), original);
    assert!(!directory.path().join(MARKER).exists());
}
