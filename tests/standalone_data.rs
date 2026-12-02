use std::path::{Path, PathBuf};

use attemplate::standalone_data::{resolve_shared_data_directory, DataDirectoryEnvironment};

#[test]
fn standalone_and_plugin_share_a_fresh_application_directory_on_every_platform() {
    let cases = [
        (
            "macos",
            DataDirectoryEnvironment {
                home: Some(PathBuf::from("/Users/alice")),
                app_data: None,
                xdg_data: None,
            },
            PathBuf::from("/Users/alice/Library/Application Support/com.attson.attool/native-services/com.attson.template"),
        ),
        (
            "windows",
            DataDirectoryEnvironment {
                home: Some(PathBuf::from(r"C:\Users\alice")),
                app_data: Some(PathBuf::from(r"C:\Users\alice\AppData\Roaming")),
                xdg_data: None,
            },
            PathBuf::from(r"C:\Users\alice\AppData\Roaming")
                .join("com.attson.attool")
                .join("native-services").join("com.attson.template"),
        ),
        (
            "linux",
            DataDirectoryEnvironment {
                home: Some(PathBuf::from("/home/alice")),
                app_data: None,
                xdg_data: Some(PathBuf::from("/var/lib/alice")),
            },
            PathBuf::from("/var/lib/alice/com.attson.attool/native-services/com.attson.template"),
        ),
        (
            "linux",
            DataDirectoryEnvironment {
                home: Some(PathBuf::from("/home/alice")),
                app_data: None,
                xdg_data: None,
            },
            PathBuf::from("/home/alice/.local/share/com.attson.attool/native-services/com.attson.template"),
        ),
    ];

    for (platform, environment, expected) in cases {
        let resolved = resolve_shared_data_directory(platform, &environment).unwrap();
        assert_eq!(resolved, expected);
        assert!(!resolved.starts_with(Path::new("com.attson.template")));
        assert!(!resolved.to_string_lossy().ends_with("ecommerce"));
    }
}

#[test]
fn standalone_rejects_missing_platform_roots_and_unknown_platforms() {
    let empty = DataDirectoryEnvironment::default();

    for platform in ["macos", "windows", "linux", "freebsd"] {
        let error = resolve_shared_data_directory(platform, &empty).unwrap_err();
        assert_eq!(error.code, "TEMPLATE_DATA_DIRECTORY_UNAVAILABLE");
    }
}
