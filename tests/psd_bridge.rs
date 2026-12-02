use std::path::Path;

use attemplate::psd_bridge::sidecar_path_for_executable;

#[test]
fn resolves_the_bridge_only_beside_the_service_executable() {
    let executable = Path::new("/opt/attemplate/attemplate-service");

    assert_eq!(
        sidecar_path_for_executable(executable).unwrap(),
        Path::new("/opt/attemplate").join(format!("psd-bridge{}", std::env::consts::EXE_SUFFIX))
    );
}
