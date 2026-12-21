# Security Policy

## Supported Versions

| Version | Supported |
| --- | --- |
| 0.1.x | Yes |

## Cryptographic Primitives Notice

The `djongrs::crypto` module implements SHA-256, SHA-1 (for RFC 6238 TOTP compatibility only), HMAC, PBKDF2-HMAC-SHA256, TOTP, password hashing, and signed tokens using only the Rust standard library. While validated against published RFC test vectors in unit tests, these hand-written implementations have not undergone an independent third-party cryptographic audit.

For high-assurance or regulated deployments, terminate TLS at a hardened reverse proxy (such as Caddy or Nginx), rotate signing secrets regularly (`djongrs secret`), and evaluate whether an audited native cryptographic library is required by your compliance policy.

## Reporting a Vulnerability

Please do not open public GitHub issues for security vulnerabilities.

Instead, report vulnerabilities privately via GitHub Security Advisories on the `sahabatservice/DjongRS` repository, or contact the maintainers directly with:

- Affected module and version
- Steps to reproduce or proof-of-concept
- Potential impact assessment

We aim to acknowledge reports within 48 hours and provide a remediation timeline once reproduced.
