import { useEffect, useRef, useState } from "react";
import { ConnectionQuality, Room, RoomEvent } from "livekit-client";
import { api, type ConsentStatus } from "./api";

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
      return "Measuring";
  }
}

export function MeetingRoom({ meetingId, onLeave }: Props) {
  const roomRef = useRef<Room | null>(null);
  const [connected, setConnected] = useState(false);
  const [micOn, setMicOn] = useState(false);
  const [camOn, setCamOn] = useState(false);
  const [screenOn, setScreenOn] = useState(false);
  const [quality, setQuality] = useState<ConnectionQuality>(
    ConnectionQuality.Unknown,
  );
  const [participants, setParticipants] = useState<string[]>([]);
  const [consent, setConsent] = useState<ConsentStatus | null>(null);
  const [error, setError] = useState<string | null>(null);

  const refreshConsent = async () => {
    try {
      setConsent(await api.consentStatus(meetingId));
    } catch {
      // Participant may still be pending lobby admission.
    }
  };

  useEffect(() => {
    let active = true;
    const room = new Room({
      adaptiveStream: true,
      dynacast: true,
      publishDefaults: { simulcast: true },
    });
    roomRef.current = room;

    const syncRoster = () => {
      if (!active) return;
      const ids = [
        room.localParticipant.identity,
        ...Array.from(room.remoteParticipants.values()).map((p) => p.identity),
      ].filter(Boolean);
      setParticipants(ids);
    };

    room
      .on(RoomEvent.ParticipantConnected, syncRoster)
      .on(RoomEvent.ParticipantDisconnected, syncRoster)
      .on(RoomEvent.ConnectionQualityChanged, (q, p) => {
        if (active && p.isLocal) setQuality(q);
      })
      .on(RoomEvent.Disconnected, () => {
        if (active) setConnected(false);
      });

    (async () => {
      try {
        await refreshConsent();
        const grant = await api.requestMediaToken(meetingId);
        if (!active) return;
        await room.connect(grant.url, grant.token);
        if (!active) return;
        setConnected(true);
        syncRoster();
      } catch (err) {
        if (active) {
          setError(
            err instanceof Error
              ? err.message
              : "Unable to connect to LiveKit SFU",
          );
        }
      }
    })();

    return () => {
      active = false;
      room.disconnect();
    };
  }, [meetingId]);

  const toggleMic = async () => {
    const next = !micOn;
    await roomRef.current?.localParticipant.setMicrophoneEnabled(next);
    setMicOn(next);
  };

  const toggleCam = async () => {
    const next = !camOn;
    await roomRef.current?.localParticipant.setCameraEnabled(next);
    setCamOn(next);
  };

  const toggleScreen = async () => {
    const next = !screenOn;
    await roomRef.current?.localParticipant.setScreenShareEnabled(next);
    setScreenOn(next);
  };

  const handleLeave = async () => {
    await roomRef.current?.disconnect();
    try {
      await api.leaveMeeting(meetingId);
    } finally {
      onLeave();
    }
  };

  return (
    <section className="card" aria-label="Active meeting">
      <div className="row" style={{ justifyContent: "space-between" }}>
        <div>
          <h2>Meeting {meetingId}</h2>
          <p className="muted">
            SFU: {connected ? "Connected (LiveKit)" : "Connecting..."} · Network:{" "}
            <span className="badge">{qualityLabel(quality)}</span>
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
        <button className="secondary" onClick={toggleMic} disabled={!connected}>
          {micOn ? "Mute Mic" : "Enable Mic"}
        </button>
        <button className="secondary" onClick={toggleCam} disabled={!connected}>
          {camOn ? "Stop Camera" : "Enable Camera"}
        </button>
        <button
          className="secondary"
          onClick={toggleScreen}
          disabled={!connected}
        >
          {screenOn ? "Stop Screen Share" : "Share Screen"}
        </button>
      </div>

      <div className="card" style={{ marginTop: "1rem" }}>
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
