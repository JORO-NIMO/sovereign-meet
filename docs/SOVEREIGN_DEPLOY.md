# Sovereign Meet — Self-Hosted & Disconnected Deployment Guide

Sovereign Meet is designed to operate entirely inside an organisation's own data centre, private cloud, or air-gapped local network with **zero mandatory external cloud services**.

## Components (`deploy/docker-compose.sovereign.yml`)

- **PostgreSQL 16**: Durable tenant-isolated storage (RLS enforced). Run migrations `0001_foundation` and `0002_enrollment_invitations` as the schema owner; run the API under a restricted non-superuser `meet_runtime` role.
- **Redis 7**: Distributed coordination for LiveKit single-home room placement.
- **LiveKit SFU**: Real-time WebRTC media forwarding and embedded TURN/TLS (`deploy/livekit.yaml`).
- **LiveKit Egress**: Server-side recording to local private storage (`deploy/egress.yaml`), strictly gated behind unanimous server-enforced consent.

## Air-Gapped / Disconnected Operation

1. Pre-pull and save container images on a staging host (`docker save ... | gzip > sovereign-meet-images.tar.gz`) along with SHA-256 checksums and detached GPG/minisign signatures.
2. Verify signatures and checksums on the target offline host before `docker load`.
3. Provide customer-managed TLS certificates and internal DNS/CA trust roots.
4. Keep `inference_enabled = false` and `recording_enabled = false` on any organisation that does not explicitly opt in.

## Recording vs. End-to-End Encryption (E2EE)

Server-side recording (LiveKit Egress) and local AI transcription require the media server or worker to decrypt the relevant media tracks. When true E2EE mode is enabled for a meeting, server-side recording and transcription MUST remain disabled.
