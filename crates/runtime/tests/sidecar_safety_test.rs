use founderos_runtime::SidecarServer;
use std::path::PathBuf;

#[test]
fn test_a4_sidecar_local_binding_and_bearer_security() {
    let dummy_bin = PathBuf::from("mock_sidecar");
    let dummy_model = PathBuf::from("mock_model.gguf");

    let server = SidecarServer::new(dummy_bin, dummy_model, None).expect("Must construct server");

    // 1. Enforce strict loopback 127.0.0.1 isolation (never 0.0.0.0 or LAN)
    let url = server.base_url();
    assert!(
        url.starts_with("http://127.0.0.1:"),
        "Sidecar must strictly bind to 127.0.0.1 loopback only, got {url}"
    );

    // 2. Enforce ephemeral non-privileged port
    let port = server.port();
    assert!(
        port > 1024,
        "Sidecar port must be ephemeral unprivileged (>1024), got {port}"
    );

    // 3. Enforce Bearer token authorization header
    let auth = server.auth_header();
    assert!(
        auth.starts_with("Bearer "),
        "Must require Bearer authorization header"
    );
    let token = auth.trim_start_matches("Bearer ");
    assert_eq!(
        token.len(),
        36,
        "Bearer token must be a strong 36-char UUIDv4"
    );

    // 4. Verify initial state is not running
    assert!(!server.is_running());
}

#[test]
fn test_a4_sidecar_cleanup_on_drop() {
    let dummy_bin = PathBuf::from("mock_sidecar");
    let dummy_model = PathBuf::from("mock_model.gguf");

    let mut server =
        SidecarServer::new(dummy_bin, dummy_model, None).expect("Must construct server");
    // Verify stop method is safe even when process was not started
    server.stop();
    assert!(!server.is_running());
}
