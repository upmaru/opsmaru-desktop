# Spec Delta

## Purpose

Allow each product to verify and adopt a compatible desktop build on its own release schedule without adding UI dependencies to a headless installation.

## ADDED Requirements

### Requirement: Verifiable desktop inputs

The project SHALL provide distinct candidate archives for Apple Silicon macOS, x86-64 Linux and ARM64 Linux with executable and required resources. Each SHALL have a separate manifest identifying version, source revision, target, minimum platform, runtime libraries, supported protocol range, required resources and the archive SHA-256.

#### Scenario: Product selects a candidate

- **WHEN** a consumer checks the expected revision, target, digest and compatible contract against the supplied candidate
- **THEN** it can verify the archive against an independently reviewed pin before extraction and confirm the required resources before assembly

#### Scenario: Incompatible or incomplete candidate

- **WHEN** a candidate has the wrong digest, target or version, lacks required resources or has no compatible protocol
- **THEN** verification rejects it with the failing condition and the previous compatible pair remains selectable

#### Scenario: Archive for the other Linux architecture

- **WHEN** a candidate for one Linux architecture contains an executable for the other
- **THEN** verification rejects it before extraction, even if the digests, manifest and pin agree

### Requirement: Product ownership of updates

Desktop archives SHALL exclude runtime services, design review content and host installers. The desktop MUST NOT independently replace itself or a product installation.

#### Scenario: New desktop version available

- **WHEN** a newer desktop archive becomes available while an installed product is running
- **THEN** the installed application and services stay unchanged until the product's own update process acts
