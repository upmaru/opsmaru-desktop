# Spec Delta

## Purpose

Let the owner give the Macus app access to workloads with one deliberate action, and take it away again.

## ADDED Requirements

### Requirement: App identity

The macOS app SHALL use its own P-256 key and self-signed certificate named `Macus.app` for workload access. It SHALL create them once, when the owner first asks to connect, as owner-only files in an owner-only directory, and reuse them for every state directory. It MUST NOT use another program's key, and MUST refuse an unsafe or damaged identity without changing it.

#### Scenario: Reuse

- **WHEN** the app is opened again after its identity was created
- **THEN** it uses the same certificate and creates nothing

#### Scenario: Unsafe identity

- **WHEN** the directory or a file is a link, belongs to another user, can be read by others or holds a key that does not match the certificate
- **THEN** the app explains the problem, presents no certificate and leaves the files as they are
- **AND** runtime status and access history keep working

### Requirement: Enrollment only on request

The app SHALL enroll its certificate only after the owner chooses **Connect to workloads**, and only with the selected installation. Opening the app, opening a page, reconnecting and losing trust MUST NOT create an identity, run the helper or send an enrollment request.

#### Scenario: Before the click

- **WHEN** the owner opens the app and the Instances page for the first time
- **THEN** the page offers **Connect to workloads**, and no identity, token or trust entry exists

#### Scenario: Already trusted

- **WHEN** the owner connects while the installation already trusts this certificate
- **THEN** the app becomes connected and trust still holds one entry for it

### Requirement: Bound single-use token

Each attempt SHALL use one short-lived token, issued by the app's own bundled helper with the `incus` scope and bound to the app's certificate. The app SHALL send it once, over a connection pinned to the published certificate, without the owner-local credential. It SHALL revoke a token it knows was not redeemed. It MUST NOT request another scope, repeat a request the server may have accepted, or show or log the token or key.

#### Scenario: Refused enrollment

- **WHEN** the server refuses the enrollment request
- **THEN** the token is revoked, the page explains the failure and nothing is tried again until the owner asks

#### Scenario: Certificate trusted for Docker

- **WHEN** the server answers 409 because it trusts this certificate for Docker only
- **THEN** the page says so and explains how to remove it, and the app does not retry

#### Scenario: Lost reply

- **WHEN** the connection fails after the request was sent
- **THEN** the app does not send it again and learns from its next live connection whether it is trusted

#### Scenario: Wrong server

- **WHEN** the server presents a certificate other than the published one
- **THEN** the token is not sent and is revoked

#### Scenario: Helper unavailable

- **WHEN** the app runs outside its bundle or its helper does not support the request
- **THEN** the page says what is needed, and runtime status and access history keep working

### Requirement: Removed access

The app SHALL let the server decide whether it is trusted. When its certificate is removed it SHALL clear instance data, say that it is no longer trusted and wait for the owner. Observation that the owner-local credential allows SHALL continue.

#### Scenario: Removed while open

- **WHEN** the owner removes the app's certificate while the Instances page is open
- **THEN** the list disappears, the page offers **Connect to workloads** and the app does not enroll by itself
- **AND** Overview returns to current status

#### Scenario: Both credentials removed

- **WHEN** the reconnect after a removal is refused
- **THEN** the app reports that access was denied and stops until its input changes
