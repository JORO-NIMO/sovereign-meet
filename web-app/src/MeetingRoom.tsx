import { useEffect, useRef, useState } from "react";
import { ConnectionQuality, Room, RoomEvent } from "livekit-client";
import { api, ApiError, type ConsentStatus } from "./api";

interface Props {
  meetingId: string;
  onLeave: () => void;
}

function qualityLabel(q: ConnectionQuality): string {
  switch (q) {
    case ConnectionQuality.Excellent:
      return "Excellent";
    case ConnectionQuality.Good:
      return "Good";
    case ConnectionQuality.Poor:
      return "Poor (Audio Priority)";
    case ConnectionQuality.Lost:
      return "Reconnecting";
    default:
      return "Ready";
  }
}

export function MeetingRoom({ meetingId, onLeave }: Props) {
  const roomRef = useRef<Room | null>(null);
  const localVideoRef = useRef<HTMLVideoElement | null>(null);
  const localStreamRef = useRef<MediaStream | null>(null);
  const pcsRef = useRef<Map<string, RTCPeerConnection>>(new Map());
  const [mode, setMode] = useState<"connecting" | "livekit" | "p2p">("connecting");
  const [micOn, setMicOn] = useState(false);
  const [camOn, setCamOn] = useState(false);
  const [screenOn, setScreenOn] = useState(false);
  const [quality, setQuality] = useState<ConnectionQuality>(
    ConnectionQuality.Unknown,
  );
  const [participants, setParticipants] = useState<string[]>([]);
  const [waitlist, setWaitlist] = useState<Array<{ user_id: string; label: string }>>([]);
  const [remoteStreams, setRemoteStreams] = useState<
    Array<{ peerId: string; stream: MediaStream }>
  >([]);
  const [consent, setConsent] = useState<ConsentStatus | null>(null);
  const [inviteEmail, setInviteEmail] = useState("");
  const [inviteStatus, setInviteStatus] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const shareUrl = `${window.location.origin}/m/${meetingId}`;

  const refreshConsent = async () => {
    try {
      setConsent(await api.consentStatus(meetingId));
    } catch {
      // Participant may still be pending lobby admission.
    }
  };

  useEffect(() => {
    let active = true;
    let pollTimer: number | undefined;
    const room = new Room({
      adaptiveStream: true,
      dynacast: true,
      publishDefaults: { simulcast: true },
    });
    roomRef.current = room;

    const syncLiveKitRoster = () => {
      if (!active) return;
      const ids = [
        room.localParticipant.identity,
        ...Array.from(room.remoteParticipants.values()).map((p) => p.identity),
      ].filter(Boolean);
      setParticipants(ids);
    };

    const getOrCreatePc = (peerId: string): RTCPeerConnection => {
      const existing = pcsRef.current.get(peerId);
      if (existing) return existing;
      const pc = new RTCPeerConnection({
        iceServers: [{ urls: "stun:stun.cloudflare.com:3478" }],
      });
      if (localStreamRef.current) {
        for (const track of localStreamRef.current.getTracks()) {
          pc.addTrack(track, localStreamRef.current);
        }
      }
      pc.onicecandidate = (ev) => {
        if (ev.candidate) {
          api.sendSignal(meetingId, peerId, { ice: ev.candidate }).catch(() => {});
        }
      };
      pc.ontrack = (ev) => {
        const stream = ev.streams[0];
        if (!stream) return;
        setRemoteStreams((prev) =>
          prev.some((r) => r.peerId === peerId)
            ? prev
            : [...prev, { peerId, stream }],
        );
      };
      pcsRef.current.set(peerId, pc);
      return pc;
    };

    const startP2pMode = async () => {
      if (!active) return;
      setMode("p2p");
      setError(null);
      const tick = async () => {
        if (!active) return;
        try {
          const { self_id, peers, waitlist: pending } = await api.meetingPeers(meetingId);
          setParticipants(peers.map((p) => p.label));
          setWaitlist(pending ?? []);
          for (const peer of peers) {
            if (peer.user_id !== self_id && self_id < peer.user_id && !pcsRef.current.has(peer.user_id)) {
              const pc = getOrCreatePc(peer.user_id);
              const offer = await pc.createOffer();
              await pc.setLocalDescription(offer);
              await api.sendSignal(meetingId, peer.user_id, { sdp: offer });
            }
          }
          const { signals } = await api.pollSignals(meetingId);
          for (const sig of signals) {
            const pc = getOrCreatePc(sig.from_user);
            const data = sig.payload as {
              sdp?: RTCSessionDescriptionInit;
              ice?: RTCIceCandidateInit;
            };
            if (data.sdp) {
              await pc.setRemoteDescription(new RTCSessionDescription(data.sdp));
              if (data.sdp.type === "offer") {
                const answer = await pc.createAnswer();
                await pc.setLocalDescription(answer);
                await api.sendSignal(meetingId, sig.from_user, { sdp: answer });
              }
            } else if (data.ice) {
              await pc.addIceCandidate(new RTCIceCandidate(data.ice)).catch(() => {});
            }
          }
        } catch {
          // Transient polling error
        }
      };
      await tick();
      pollTimer = window.setInterval(tick, 2000);
    };

    room
      .on(RoomEvent.ParticipantConnected, syncLiveKitRoster)
      .on(RoomEvent.ParticipantDisconnected, syncLiveKitRoster)
      .on(RoomEvent.ConnectionQualityChanged, (q, p) => {
        if (active && p.isLocal) setQuality(q);
      })
      .on(RoomEvent.Disconnected, () => {
        if (active) setMode("connecting");
      });

    (async () => {
      await refreshConsent();
      try {
        const grant = await api.requestMediaToken(meetingId);
        if (!active) return;
        await room.connect(grant.url, grant.token);
        if (!active) return;
        setMode("livekit");
        syncLiveKitRoster();
      } catch (err) {
        if (!active) return;
        if (err instanceof ApiError && err.status === 503) {
          await startP2pMode();
        } else {
          setError(
            err instanceof Error ? err.message : "Unable to connect to meeting",
          );
        }
      }
    })();

    return () => {
      active = false;
      if (pollTimer) window.clearInterval(pollTimer);
      room.disconnect();
      for (const pc of pcsRef.current.values()) pc.close();
      pcsRef.current.clear();
      localStreamRef.current?.getTracks().forEach((t) => t.stop());
    };
  }, [meetingId]);

  const ensureP2pStream = async (audio: boolean, video: boolean) => {
    const stream = await navigator.mediaDevices.getUserMedia({ audio, video });
    localStreamRef.current?.getTracks().forEach((t) => t.stop());
    localStreamRef.current = stream;
    if (localVideoRef.current) {
      localVideoRef.current.srcObject = stream;
    }
    for (const pc of pcsRef.current.values()) {
      for (const track of stream.getTracks()) {
        pc.addTrack(track, stream);
      }
    }
  };

  const toggleMic = async () => {
    const next = !micOn;
    if (mode === "livekit") {
      await roomRef.current?.localParticipant.setMicrophoneEnabled(next);
    } else if (next) {
      await ensureP2pStream(true, camOn);
    } else {
      localStreamRef.current?.getAudioTracks().forEach((t) => (t.enabled = false));
    }
    setMicOn(next);
  };

  const toggleCam = async () => {
    const next = !camOn;
    if (mode === "livekit") {
      await roomRef.current?.localParticipant.setCameraEnabled(next);
    } else if (next) {
      await ensureP2pStream(micOn, true);
    } else {
      localStreamRef.current?.getVideoTracks().forEach((t) => (t.enabled = false));
    }
    setCamOn(next);
  };

  const toggleScreen = async () => {
    const next = !screenOn;
    if (mode === "livekit") {
      await roomRef.current?.localParticipant.setScreenShareEnabled(next);
    } else if (next) {
      const stream = await navigator.mediaDevices.getDisplayMedia({ video: true });
      if (localVideoRef.current) localVideoRef.current.srcObject = stream;
    }
    setScreenOn(next);
  };

  const handleLeave = async () => {
    await roomRef.current?.disconnect();
    for (const pc of pcsRef.current.values()) pc.close();
    localStreamRef.current?.getTracks().forEach((t) => t.stop());
    try {
      await api.leaveMeeting(meetingId);
    } finally {
      onLeave();
    }
  };

  const ready = mode === "livekit" || mode === "p2p";

  return (
    <section className="card" aria-label="Active meeting">
      <div className="row" style={{ justifyContent: "space-between" }}>
        <div>
          <h2>Meeting {meetingId}</h2>
          <p className="muted">
            Transport:{" "}
            {mode === "livekit"
              ? "Onsite LiveKit SFU"
              : mode === "p2p"
                ? "Online WebRTC P2P"
                : "Connecting..."}{" "}
            · Network: <span className="badge">{qualityLabel(quality)}</span>
          </p>
        </div>
        <button className="danger" onClick={handleLeave}>
          Leave Meeting
        </button>
      </div>

      {error && (
        <p className="error" role="alert">
          {error}
        </p>
      )}

      <div className="row" style={{ marginTop: "1rem" }}>
        <button className="secondary" onClick={toggleMic} disabled={!ready}>
          {micOn ? "Mute Mic" : "Enable Mic"}
        </button>
        <button className="secondary" onClick={toggleCam} disabled={!ready}>
          {camOn ? "Stop Camera" : "Enable Camera"}
        </button>
        <button className="secondary" onClick={toggleScreen} disabled={!ready}>
          {screenOn ? "Stop Screen Share" : "Share Screen"}
        </button>
        <button
          className="secondary"
          onClick={async () => {
            await navigator.clipboard.writeText(shareUrl).catch(() => {});
            setInviteStatus(`Copied shareable link: ${shareUrl}`);
          }}
        >
          Copy Share Link
        </button>
      </div>

      <div className="card" style={{ marginTop: "1rem", background: "#ffffff" }}>
        <h3>Invite Participants</h3>
        <p className="muted" style={{ marginTop: 0 }}>
          Shareable link: <code>{shareUrl}</code>
        </p>
        <form
          onSubmit={async (e) => {
            e.preventDefault();
            setInviteStatus(null);
            try {
              const res = await api.inviteToMeetingEmail(
                meetingId,
                inviteEmail.trim(),
              );
              setInviteStatus(
                res.sent
                  ? `Email invitation sent to ${inviteEmail.trim()}.`
                  : `Could not dispatch email (check Cloudflare Email Sending for ugadocs.dev). Share this link directly: ${res.share_url}`,
              );
              setInviteEmail("");
            } catch (err) {
              setInviteStatus(
                err instanceof Error ? err.message : "Could not send invite",
              );
            }
          }}
          className="row"
        >
          <input
            type="email"
            placeholder="Recipient email address"
            value={inviteEmail}
            onChange={(e) => setInviteEmail(e.target.value)}
            required
          />
          <button type="submit">Send Email Invite</button>
        </form>
        {inviteStatus && <p className="muted">{inviteStatus}</p>}
      </div>

      {mode === "p2p" && (
        <div className="row" style={{ marginTop: "1rem" }}>
          <video
            ref={localVideoRef}
            autoPlay
            muted
            playsInline
            style={{
              width: "280px",
              borderRadius: "8px",
              border: "1px solid var(--border)",
              background: "#112a1c",
            }}
          />
          {remoteStreams.map((r) => (
            <video
              key={r.peerId}
              autoPlay
              playsInline
              ref={(el) => {
                if (el && el.srcObject !== r.stream) el.srcObject = r.stream;
              }}
              style={{
                width: "280px",
                borderRadius: "8px",
                border: "1px solid var(--border)",
                background: "#112a1c",
              }}
            />
          ))}
        </div>
      )}

      <div className="card" style={{ marginTop: "1rem", background: "#ffffff" }}>
        <h3>Recording Consent (Server-Enforced)</h3>
        {consent ? (
          <>
            <p className="muted">
              Policy: {consent.recording_enabled ? "Enabled" : "Disabled"} ·
              Roster rev {consent.roster_revision} · Votes:{" "}
              {consent.approved_voters}/{consent.eligible_voters}{" "}
              <span className={`badge ${consent.unanimous ? "ok" : "warn"}`}>
                {consent.unanimous ? "Unanimous Consent" : "Not Recording"}
              </span>
            </p>
            <div className="row">
              <button
                className="secondary"
                onClick={async () => {
                  await api.requestConsent(meetingId);
                  await refreshConsent();
                }}
              >
                Request Ballot (Host)
              </button>
              {consent.ballot_id && (
                <>
                  <button
                    onClick={async () => {
                      await api.voteConsent(meetingId, consent.ballot_id!, true);
                      await refreshConsent();
                    }}
                  >
                    Approve Recording
                  </button>
                  <button
                    className="danger"
                    onClick={async () => {
                      await api.revokeConsent(meetingId, consent.ballot_id!);
                      await refreshConsent();
                    }}
                  >
                    Revoke Consent
                  </button>
                </>
              )}
            </div>
          </>
        ) : (
          <p className="muted">Waiting for admission or consent state...</p>
        )}
      </div>

      {waitlist.length > 0 && (
        <div className="card" style={{ marginTop: "1rem", background: "#ffffff" }}>
          <h3>Waiting Room / Waitlist ({waitlist.length})</h3>
          <ul style={{ listStyle: "none", padding: 0, margin: 0 }}>
            {waitlist.map((w) => (
              <li
                key={w.user_id}
                className="row"
                style={{ justifyContent: "space-between", padding: "0.35rem 0" }}
              >
                <span>{w.label}</span>
                <button
                  onClick={async () => {
                    await api.admitPeer(meetingId, w.user_id);
                    setWaitlist((prev) => prev.filter((x) => x.user_id !== w.user_id));
                  }}
                >
                  Admit
                </button>
              </li>
            ))}
          </ul>
        </div>
      )}

      <div style={{ marginTop: "1rem" }}>
        <h3>Participants ({participants.length})</h3>
        <ul>
          {participants.map((id) => (
            <li key={id}>{id}</li>
          ))}
        </ul>
      </div>
    </section>
  );
}
