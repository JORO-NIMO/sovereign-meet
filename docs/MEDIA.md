# Sovereign Meet - WebRTC Media Architecture (Online & Offline Office Setup)

Sovereign Meet supports three media modes depending on your deployment environment:

1. **Offline / Onsite Office Setup (LiveKit SFU + Redis + TURN)**:
   - Recommended for ministries, banks, hospitals, universities, and private organisations hosting Sovereign Meet inside their own LAN or data centre.
   - Runs 100% offline with zero external cloud dependency using `deploy/docker-compose.sovereign.yml` and `deploy/livekit.yaml`.
   - Single-home room placement coordinated via Redis; short-lived (60-900s) HS256 JWTs issued server-side by `src/livekit.rs` via `POST /api/meetings/{meeting_id}/media-token`.
2. **Online Group Calls (Cloudflare Realtime / Calls SFU)**:
   - Stays 100% inside Cloudflare (**Port 4**) without hosting a separate Linux media server.
   - Configure `CF_CALLS_APP_ID` and `CF_CALLS_APP_SECRET` on the `sovereign-meet` Worker to enable `POST /api/meetings/{meeting_id}/cf-calls/new`.
3. **Online 1-on-1 / Small Calls (Built-in WebRTC P2P Fallback)**:
   - Works out-of-the-box on `meet.ugadocs.dev` with zero external media server, using authenticated D1 signalling (`/api/meetings/{meeting_id}/signals`, sender identity derived strictly from the `__Host-meet` session cookie).

## Offline Office Firewall Ports (LiveKit SFU + TURN)

| Port | Protocol | Purpose |
|---|---|---|
| 443 | TCP | Reverse proxy HTTPS + LiveKit WSS signalling (`deploy/Caddyfile`) |
| 7881 | TCP | WebRTC over TCP fallback |
| 50000-60000 | UDP | WebRTC ICE/DTLS-SRTP media |
| 5349 | TCP | Embedded TURN over TLS |
| 3478 | UDP | Embedded TURN/STUN UDP |
