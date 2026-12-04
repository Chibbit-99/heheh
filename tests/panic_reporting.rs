use scterra::{
    profile::{Data, Profile},
    reports::{
        diagnostics::{CrashKind, ReportEnvironment},
        panic_log,
    },
};

fn environment() -> ReportEnvironment {
    ReportEnvironment {
        version: "test".into(),
        electron: String::new(),
        platform: "linux".into(),
        arch: "x64".into(),
    }
}

#[test]
fn panic_journal_child() {
    let Some(path) = std::env::var_os("SCTERRA_PANIC_JOURNAL_TEST") else {
        return;
    };
    panic_log::install(path.into());
    let mutex = std::sync::Mutex::new(());
    let _borrowed = mutex.lock().unwrap();
    panic!("secret page text https://user:password@example.test/private");
}

#[test]
fn real_process_panic_is_durable_sanitized_and_recovered_once_with_current_consent() {
    let directory = tempfile::tempdir().unwrap();
    let journal = directory.path().join(panic_log::FILE_NAME);
    let child = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "panic_journal_child", "--nocapture"])
        .env("SCTERRA_PANIC_JOURNAL_TEST", &journal)
        .output()
        .unwrap();
    assert!(!child.status.success());
    let raw = std::fs::read_to_string(&journal).unwrap();
    assert!(!raw.contains("secret"));
    assert!(!raw.contains("password"));
    assert!(!raw.contains("/private"));
    let mut profile = Profile::open(directory.path().into()).unwrap();
    assert!(
        panic_log::recover(&mut profile, &journal, &environment())
            .unwrap()
            .is_empty(),
        "default-off consent"
    );
    assert_eq!(profile.data.reporter.list().len(), 1);
    assert_eq!(profile.data.reporter.list()[0].kind, CrashKind::Exception);
    assert!(
        profile.data.reporter.list()[0]
            .stack
            .as_ref()
            .unwrap()
            .starts_with("at panic_reporting.rs:")
    );
    assert!(!journal.exists());
    assert!(
        panic_log::recover(&mut profile, &journal, &environment())
            .unwrap()
            .is_empty()
    );
    drop(profile);
    assert_eq!(
        Profile::open(directory.path().into())
            .unwrap()
            .data
            .reporter
            .list()
            .len(),
        1
    );
}

#[test]
fn panic_recovery_is_private_safe_bounded_and_retry_idempotent() {
    let directory = tempfile::tempdir().unwrap();
    let journal = directory.path().join(panic_log::FILE_NAME);
    let bytes = r#"{"at":12,"stack":"at /home/somebody/private/source.rs:1:2"}"#;
    std::fs::write(&journal, bytes).unwrap();
    let mut private = Profile::private(&Data::default());
    assert!(
        panic_log::recover(&mut private, &journal, &environment())
            .unwrap()
            .is_empty()
    );
    assert!(journal.exists());
    assert!(private.data.reporter.list().is_empty());
    let mut profile = Profile::open(directory.path().into()).unwrap();
    profile.data.settings.crash_reports = true;
    assert_eq!(
        panic_log::recover(&mut profile, &journal, &environment())
            .unwrap()
            .len(),
        1
    );
    assert_eq!(
        profile.data.reporter.list()[0].stack.as_deref(),
        Some("at source.rs:1:2")
    );
    std::fs::write(&journal, bytes).unwrap();
    assert!(
        panic_log::recover(&mut profile, &journal, &environment())
            .unwrap()
            .is_empty()
    );
    assert_eq!(profile.data.reporter.list().len(), 1);
    std::fs::write(&journal, vec![b'x'; 20_000]).unwrap();
    assert!(panic_log::recover(&mut profile, &journal, &environment()).is_err());
    assert!(journal.exists());
}
