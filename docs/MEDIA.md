# Sovereign Meet — WebRTC Media Infrastructure (LiveKit SFU + TURN)

Sovereign Meet uses self-hosted [LiveKit](https://docs.livekit.io/transport/self-hosting/) as its production WebRTC SFU. The legacy custom UDP relay (`src/sfu.rs`, `grafana-relay`) is NOT a production WebRTC SFU and must not be exposed on the production media path.

## Architecture

- **Single-home room placement**: Each meeting room is hosted on one healthy LiveKit media node, coordinated via Redis (`deploy/livekit.yaml`). Do not assume a single room is transparently split across independent self-hosted nodes.
- **Server-side token issuance**: `src/livekit.rs` issues short-lived (60–900s) HS256 JWTs scoped to `<org_id>:<meeting_id>` via `POST /api/meetings/{meeting_id}/media-token`. Only admitted, non-departed participants of an active meeting receive tokens. LiveKit API keys and secrets remain strictly server-side.
- **Adaptive media**: Clients publish simulcast video layers and use WebRTC congestion control and LiveKit dynamic stream selection.
- **TURN / TLS**: Embedded TURN (`5349/tcp` TLS, `3478/udp`) supports restricted enterprise and campus networks.

## Required Firewall Ports

| Port | Protocol | Purpose |
|---|---|---|
| 443 | TCP | Reverse proxy HTTPS + LiveKit WSS signalling |
| 7881 | TCP | WebRTC over TCP fallback |
| 50000–60000 | UDP | WebRTC ICE/DTLS-SRTP media |
| 5349 | TCP | TURN over TLS |
| 3478 | UDP | TURN/STUN UDP |
