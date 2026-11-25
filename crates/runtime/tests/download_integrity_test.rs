use founderos_runtime::{ModelArtifact, ModelDownloader, PinnedModelManifest};
use sha2::{Digest, Sha256};
use std::io::Write;

#[test]
fn test_a8_sha256_verification_and_tamper_detection() {
    let dir = std::env::temp_dir().join(format!("founderos_bench_test_{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&dir).unwrap();
    let file_path = dir.join("test_model.bin");

    // 1. Write authentic payload
    let payload = b"AUTHENTIC_FOUNDEROS_GGUF_WEIGHTS_V1_DETERMINISTIC";
    {
        let mut f = std::fs::File::create(&file_path).unwrap();
        f.write_all(payload).unwrap();
    }

    let mut hasher = Sha256::new();
    hasher.update(payload);
    let authentic_hash = format!("{:x}", hasher.finalize());

    // 2. Verify authentic checksum passes
    let valid = ModelDownloader::verify_file_sha256(&file_path, &authentic_hash).unwrap();
    assert!(valid, "Authentic checksum must validate successfully");

    // 3. Corrupt single byte (tampered artifact)
    let corrupted_payload = b"AUTHENTIC_FOUNDEROS_GGUF_WEIGHTS_V1_DETERMINISTIX";
    {
        let mut f = std::fs::File::create(&file_path).unwrap();
        f.write_all(corrupted_payload).unwrap();
    }

    // 4. Verify tampered payload fails validation
    let tampered_valid = ModelDownloader::verify_file_sha256(&file_path, &authentic_hash).unwrap();
    assert!(!tampered_valid, "Tampered payload must fail validation");

    // 5. Verify import_offline_model fails closed on checksum mismatch
    let downloader = ModelDownloader::new(dir.join("installed_models"));
    let artifact = ModelArtifact {
        name: "test-model".into(),
        repo_commit: "commit_hash".into(),
        filename: "test_model.bin".into(),
        url: "https://huggingface.co/example/test_model.bin".into(),
        size_bytes: payload.len() as u64,
        expected_sha256: authentic_hash.clone(),
        engine_version: "llama.cpp-b3800".into(),
    };

    let import_result = downloader.import_offline_model(&file_path, &artifact);
    assert!(
        import_result.is_err(),
        "Importing tampered model must fail closed"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn test_a8_pinned_manifest_integrity_and_https_enforcement() {
    let manifest = PinnedModelManifest::default();
    let artifacts = [
        &manifest.embedding_text,
        &manifest.embedding_projector,
        &manifest.chat_standard,
        &manifest.chat_lite,
    ];

    for artifact in artifacts {
        // Enforce HTTPS
        assert!(
            artifact.url.starts_with("https://"),
            "Model URL must enforce HTTPS: {}",
            artifact.url
        );
        // Enforce 64-char valid hex SHA-256
        assert_eq!(
            artifact.expected_sha256.len(),
            64,
            "Artifact {} must have 64-char SHA256",
            artifact.name
        );
        assert!(
            artifact
                .expected_sha256
                .chars()
                .all(|c| c.is_ascii_hexdigit()),
            "Artifact {} SHA256 must be valid hex",
            artifact.name
        );
        // Enforce non-zero size
        assert!(
            artifact.size_bytes > 1_000_000,
            "Artifact {} size must be valid",
            artifact.name
        );
    }
}
