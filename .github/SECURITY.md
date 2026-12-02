# Security Policy

FounderOS is designed from the ground up as a **100% offline, air-gapped AI copilot** for sensitive company records. We take security and privacy vulnerabilities with utmost priority.

---

## Supported Versions

Only the latest release and the current active `main` branch receive security patches.

| Version | Supported |
|---|---|
| `0.1.x` (`main`) | :white_check_mark: |
| `< 0.1.0` | :x: |

---

## Reporting a Vulnerability

**Please do not report security vulnerabilities via public GitHub issues.**

To report a vulnerability privately, use one of the following methods:

1. **GitHub Advisory (Preferred)**:
   Submit a confidential report via [GitHub Private Vulnerability Reporting](https://github.com/bhairavsane/founderos/security/advisories/new).
2. **Direct Contact**:
   If private reporting is unavailable, reach out directly to the maintainers with encrypted details.

### What to Include in Your Report
To help us triage and resolve the issue quickly, please include:
- A clear description of the vulnerability and potential attack vector.
- Step-by-step reproduction instructions or a minimal Proof of Concept (PoC).
- The affected component (`crates/pipeline`, `crates/runtime`, `crates/storage`, `apps/desktop`, etc.).
- Proposed mitigations or fixes, if known.

### Response Timelines
- **Initial Acknowledgment**: Within 48 hours of report submission.
- **Triage & Assessment**: Within 5 business days.
- **Remediation & Patch**: Target release within 14–30 business days depending on complexity and severity.

We adhere to coordinated disclosure and ask that you refrain from sharing details publicly until an official patch has been published.

---

## Security Principles & Threat Model

FounderOS enforces strict architectural guarantees:

1. **100% Local & Air-Gapped**:
   - Zero outbound cloud network calls or background telemetry.
   - Any unexpected outbound network egress from backend processes is treated as a critical security defect.
2. **Local IPC & Subprocess Security**:
   - In-app inference sidecars bind strictly to loopback (`127.0.0.1`) using ephemeral random ports.
   - Inter-process communication is protected by per-session cryptographic authentication tokens and stdin-EOF watchdog timers to prevent orphan execution.
3. **Untrusted Data Sanitization**:
   - Ingested files, OCR text, and audio/video transcripts are strictly treated as untrusted input.
   - Prompt-injection defenses sanitize contextual snippets before injecting them into local language model prompts.
4. **Cryptographic Model Verification**:
   - In-app model downloads enforce SHA-256 hash verification before weights can be loaded or executed.
