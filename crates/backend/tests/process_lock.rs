use flowster_backend::Backend;
use std::process::Command;

#[test]
fn competing_process() {
    let Some(path) = std::env::var_os("FLOWSTER_LOCK_TEST") else {
        return;
    };
    match Backend::open(path) {
        Err(error) => assert_eq!(error.kind(), std::io::ErrorKind::AlreadyExists),
        Ok(_) => panic!("Second process acquired active timer"),
    }
}

#[test]
fn lock_is_shared_between_processes() {
    let directory = tempfile::tempdir().unwrap();
    let _backend = Backend::open(directory.path()).unwrap();
    let status = Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "competing_process"])
        .env("FLOWSTER_LOCK_TEST", directory.path())
        .status()
        .unwrap();
    assert!(status.success());
}
