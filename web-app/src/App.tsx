import { useEffect, useState, type FormEvent } from "react";
import { api, type Profile } from "./api";
import { MeetingRoom } from "./MeetingRoom";

export function App() {
  const [profile, setProfile] = useState<Profile | null>(null);
  const [loading, setLoading] = useState(true);
  const [mode, setMode] = useState<"login" | "register">("login");
  const [email, setEmail] = useState("");
  const [password, setPassword] = useState("");
  const [inviteToken, setInviteToken] = useState("");
  const [meetingIdInput, setMeetingIdInput] = useState("");
  const [activeMeetingId, setActiveMeetingId] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    api
      .me()
      .then(setProfile)
      .catch(() => setProfile(null))
      .finally(() => setLoading(false));
  }, []);

  const handleAuth = async (e: FormEvent) => {
    e.preventDefault();
    setError(null);
    setNotice(null);
    try {
      if (mode === "login") {
        await api.login(email, password);
        setProfile(await api.me());
        setPassword("");
      } else {
        await api.register(inviteToken, email, password);
        setNotice(
          "Registration accepted. Check your private verification channel.",
        );
        setMode("login");
        setPassword("");
      }
    } catch (err) {
      setError(err instanceof Error ? err.message : "Authentication failed");
    }
  };

  const handleLogout = async () => {
    await api.logout();
    setProfile(null);
    setActiveMeetingId(null);
  };

  const handleCreateMeeting = async () => {
    setError(null);
    try {
      const { meeting_id } = await api.createMeeting();
      setActiveMeetingId(meeting_id);
    } catch (err) {
      setError(err instanceof Error ? err.message : "Could not create meeting");
    }
  };

  const handleJoinMeeting = async (e: FormEvent) => {
    e.preventDefault();
    setError(null);
    try {
      await api.joinMeeting(meetingIdInput.trim());
      setActiveMeetingId(meetingIdInput.trim());
    } catch (err) {
      setError(err instanceof Error ? err.message : "Could not join meeting");
    }
  };

  return (
    <main className="shell">
      <header className="row" style={{ justifyContent: "space-between" }}>
        <div>
          <h1>Sovereign Meet</h1>
          <p className="muted">
            Private Communications. Intelligent Collaboration. Infrastructure
            You Control.
          </p>
        </div>
        {profile && (
          <button className="secondary" onClick={handleLogout}>
            Sign Out
          </button>
        )}
      </header>

      {loading ? (
        <section className="card">Checking session...</section>
      ) : !profile ? (
        <section className="card">
          <div className="row" style={{ marginBottom: "1rem" }}>
            <button
              className={mode === "login" ? "" : "secondary"}
              onClick={() => setMode("login")}
            >
              Sign In
            </button>
            <button
              className={mode === "register" ? "" : "secondary"}
              onClick={() => setMode("register")}
            >
              Redeem Invitation
            </button>
          </div>
          <form onSubmit={handleAuth} className="row">
            {mode === "register" && (
              <input
                type="text"
                placeholder="Organization invite token"
                value={inviteToken}
                onChange={(e) => setInviteToken(e.target.value)}
                required
              />
            )}
            <input
              type="email"
              placeholder="Email address"
              value={email}
              onChange={(e) => setEmail(e.target.value)}
              required
            />
            <input
              type="password"
              placeholder="Passphrase"
              value={password}
              onChange={(e) => setPassword(e.target.value)}
              required
            />
            <button type="submit">
              {mode === "login" ? "Sign In" : "Register"}
            </button>
          </form>
          {notice && <p className="muted">{notice}</p>}
          {error && (
            <p className="error" role="alert">
              {error}
            </p>
          )}
        </section>
      ) : activeMeetingId ? (
        <MeetingRoom
          meetingId={activeMeetingId}
          onLeave={() => setActiveMeetingId(null)}
        />
      ) : (
        <section className="card">
          <h2>Lobby</h2>
          <p className="muted">
            Signed in as {profile.user_id}{" "}
            {profile.administrator ? "(Administrator)" : "(Member)"}
          </p>
          <div className="row" style={{ marginTop: "1rem" }}>
            <button onClick={handleCreateMeeting}>New Meeting</button>
            <form onSubmit={handleJoinMeeting} className="row">
              <input
                type="text"
                placeholder="Meeting UUID"
                value={meetingIdInput}
                onChange={(e) => setMeetingIdInput(e.target.value)}
                required
              />
              <button type="submit" className="secondary">
                Join Meeting
              </button>
            </form>
          </div>
          {error && (
            <p className="error" role="alert">
              {error}
            </p>
          )}
        </section>
      )}
    </main>
  );
}
