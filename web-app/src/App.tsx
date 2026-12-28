import { useEffect, useState, type FormEvent } from "react";
import { api, ApiError, type Profile } from "./api";
import { MeetingRoom } from "./MeetingRoom";

type Page = "app" | "docs" | "setup" | "not_found";
type AuthTab = "login" | "register" | "invite";

function resolvePage(pathname: string): Page {
  if (pathname === "/" || pathname === "/index.html") return "app";
  if (pathname === "/docs") return "docs";
  if (pathname === "/setup") return "setup";
  return "not_found";
}

export function App() {
  const [page, setPage] = useState<Page>(() =>
    resolvePage(window.location.pathname),
  );
  const [profile, setProfile] = useState<Profile | null>(null);
  const [loading, setLoading] = useState(true);
  const [backendOffline, setBackendOffline] = useState(false);
  const [authTab, setAuthTab] = useState<AuthTab>("login");
  const [email, setEmail] = useState("");
  const [password, setPassword] = useState("");
  const [inviteToken, setInviteToken] = useState("");
  const [meetingIdInput, setMeetingIdInput] = useState("");
  const [activeMeetingId, setActiveMeetingId] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);

  const navigate = (next: Page, path: string) => {
    window.history.pushState({}, "", path);
    setPage(next);
  };

  useEffect(() => {
    const onPop = () => setPage(resolvePage(window.location.pathname));
    window.addEventListener("popstate", onPop);
    return () => window.removeEventListener("popstate", onPop);
  }, []);

  useEffect(() => {
    api
      .me()
      .then((p) => {
        setProfile(p);
        setBackendOffline(false);
      })
      .catch((err) => {
        setProfile(null);
        if (err instanceof ApiError && err.status === 503) {
          setBackendOffline(true);
        }
      })
      .finally(() => setLoading(false));
  }, []);

  const handleAuth = async (e: FormEvent) => {
    e.preventDefault();
    setError(null);
    setNotice(null);
    try {
      if (authTab === "login") {
        await api.login(email, password);
        setProfile(await api.me());
        setPassword("");
      } else if (authTab === "register") {
        await api.register(inviteToken.trim(), email, password);
        setNotice(
          "Account created. Check your organisation's private verification channel to activate sign-in.",
        );
        setAuthTab("login");
        setPassword("");
      }
    } catch (err) {
      if (err instanceof ApiError && err.status === 503) {
        setBackendOffline(true);
        setError(
          "No onsite Sovereign Meet backend is connected to this frontend yet. See the Onsite Setup guide to connect your organisation's server.",
        );
      } else {
        setError(err instanceof Error ? err.message : "Authentication failed");
      }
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
      <header
        className="row"
        style={{
          justifyContent: "space-between",
          borderBottom: "1px solid var(--border)",
          paddingBottom: "1rem",
          marginBottom: "1.25rem",
        }}
      >
        <div>
          <h1 style={{ margin: 0 }}>Sovereign Meet</h1>
          <p className="muted" style={{ margin: "0.25rem 0 0" }}>
            Data Sovereignty · Self-Hosted Communications · Part of Project 4 (
            <a href="https://ugadocs.dev" style={{ color: "var(--accent)" }}>
              ugadocs.dev
            </a>
            )
          </p>
        </div>
        <nav className="row" aria-label="Primary navigation">
          <button
            className={page === "app" ? "" : "secondary"}
            onClick={() => navigate("app", "/")}
          >
            Sign In / App
          </button>
          <button
            className={page === "setup" ? "" : "secondary"}
            onClick={() => navigate("setup", "/setup")}
          >
            Onsite Setup
          </button>
          <button
            className={page === "docs" ? "" : "secondary"}
            onClick={() => navigate("docs", "/docs")}
          >
            Docs
          </button>
          {profile && (
            <button className="secondary" onClick={handleLogout}>
              Sign Out
            </button>
          )}
        </nav>
      </header>

      {page === "not_found" ? (
        <section className="card" role="alert">
          <span className="badge warn">404 — Page Not Found</span>
          <h2>This page does not exist on Sovereign Meet</h2>
          <p className="muted">
            The address <code>{window.location.pathname}</code> was not found.
            Return to the main workspace or open the onsite setup documentation.
          </p>
          <div className="row" style={{ marginTop: "1rem" }}>
            <button onClick={() => navigate("app", "/")}>
              Go to Sovereign Meet
            </button>
            <button
              className="secondary"
              onClick={() => navigate("setup", "/setup")}
            >
              Onsite Infrastructure Setup
            </button>
            <button
              className="secondary"
              onClick={() => navigate("docs", "/docs")}
            >
              Read Documentation
            </button>
          </div>
        </section>
      ) : page === "setup" ? (
        <section className="card">
          <span className="badge ok">100% Self-Hosted · Air-Gap Ready</span>
          <h2>Deploy Sovereign Meet on Your Onsite Infrastructure</h2>
          <p>
            Sovereign Meet is built for{" "}
            <strong>complete data sovereignty</strong>. Ministries, banks,
            hospitals, universities, and private organisations host every
            component—identity, PostgreSQL 16, LiveKit SFU media, recordings,
            and optional offline ONNX AI—inside their own data centre or local
            network.
          </p>
          <h3>1. Quick Onsite Docker Compose Setup</h3>
          <pre
            style={{
              background: "#fff",
              border: "1px solid var(--border)",
              borderRadius: "6px",
              padding: "0.85rem",
              overflowX: "auto",
              fontSize: "0.85rem",
            }}
          >
            {`git clone https://github.com/JORO-NIMO/sovereign-meet.git
cd sovereign-meet

# Supply strong secrets via your secret manager (never commit secrets)
export MEET_DB_ADMIN_USER=meet_admin
export MEET_DB_ADMIN_PASSWORD="<strong-password>"
export MEET_REDIS_PASSWORD="<strong-password>"
export LIVEKIT_API_KEY="<api-key>"
export LIVEKIT_API_SECRET="<32+-byte-secret>"
export LIVEKIT_KEYS="\${LIVEKIT_API_KEY}: \${LIVEKIT_API_SECRET}"

# Launch PostgreSQL 16, Redis 7, LiveKit SFU & LiveKit Egress
docker compose -f deploy/docker-compose.sovereign.yml up -d`}
          </pre>
          <h3>2. Air-Gapped / Offline Network Installation</h3>
          <p className="muted">
            Export container images with <code>docker save</code> and SHA-256
            checksums on a staging host, verify checksums offline, and load on
            your restricted LAN. Meetings continue even when public internet is
            disconnected.
          </p>
          <h3>3. Connect Your Frontend</h3>
          <p className="muted">
            Serve <code>web-app/dist</code> via{" "}
            <code>deploy/Caddyfile</code> (onsite HTTPS) or set{" "}
            <code>BACKEND_ORIGIN</code> on your Cloudflare Worker to point to
            your organisation's <code>meet-session-api</code>.
          </p>
        </section>
      ) : page === "docs" ? (
        <section className="card">
          <h2>Sovereign Meet Documentation</h2>
          <ul>
            <li>
              <strong>Full Docs Portal:</strong>{" "}
              <a
                href="https://sovereign-meet-docs.port-4.workers.dev"
                target="_blank"
                rel="noopener noreferrer"
                style={{ color: "var(--accent)" }}
              >
                sovereign-meet-docs.port-4.workers.dev
              </a>{" "}
              (Technical &amp; Non-Technical guides)
            </li>
            <li>
              <strong>Data Sovereignty &amp; Security:</strong> Argon2id
              passphrases, Secure HttpOnly SameSite=Strict session cookies,
              PostgreSQL 16 Row-Level Security (RLS) per organisation, and
              server-enforced unanimous recording consent.
            </li>
            <li>
              <strong>WebRTC Media:</strong> Self-hosted LiveKit SFU with
              simulcast, adaptive bitrate (1080p down to audio-priority), and
              embedded TURN/TLS.
            </li>
            <li>
              <strong>Offline Private AI:</strong> Opt-in local Python + ONNX
              Runtime worker (disabled by default) supporting English and East
              African languages (Luganda, Runyankole-Rukiga, Acholi, Ateso,
              Lusoga, Swahili).
            </li>
            <li>
              <strong>Native Desktop App:</strong> Rust + Tauri v2 installer in{" "}
              <code>desktop-tauri/</code>.
            </li>
          </ul>
        </section>
      ) : loading ? (
        <section className="card">Checking session...</section>
      ) : !profile ? (
        <section className="card">
          {backendOffline && (
            <div
              className="card"
              style={{ background: "#ffffff", borderColor: "var(--accent)" }}
            >
              <strong>Onsite Backend Not Connected Yet</strong>
              <p className="muted" style={{ margin: "0.35rem 0 0" }}>
                This portal is running in sovereign frontend mode. To enable
                live sign-in and meetings, connect your organisation's onsite{" "}
                <code>meet-session-api</code> server (see{" "}
                <button
                  className="secondary"
                  style={{ padding: "0.15rem 0.5rem", fontSize: "0.85rem" }}
                  onClick={() => navigate("setup", "/setup")}
                >
                  Onsite Setup
                </button>
                ).
              </p>
            </div>
          )}

          <div className="row" style={{ marginBottom: "1rem" }}>
            <button
              className={authTab === "login" ? "" : "secondary"}
              onClick={() => {
                setAuthTab("login");
                setError(null);
              }}
            >
              Sign In
            </button>
            <button
              className={authTab === "register" ? "" : "secondary"}
              onClick={() => {
                setAuthTab("register");
                setError(null);
              }}
            >
              Create Account (Invite Code)
            </button>
            <button
              className={authTab === "invite" ? "" : "secondary"}
              onClick={() => {
                setAuthTab("invite");
                setError(null);
              }}
            >
              Get an Invite Code
            </button>
          </div>

          {authTab === "invite" ? (
            <div>
              <h3>How to Get an Organisation Invite Code</h3>
              <p>
                To guarantee <strong>data sovereignty and tenant isolation</strong>,
                Sovereign Meet does not allow anonymous public sign-ups. Every
                account is bound to a specific organisation via a single-use
                invite code issued by your organisation's administrator.
              </p>
              <ol>
                <li>
                  <strong>Joining an existing organisation:</strong> Request a
                  single-use enrollment invite code from your IT or Sovereign
                  Meet administrator, then switch to{" "}
                  <strong>Create Account (Invite Code)</strong>.
                </li>
                <li>
                  <strong>Setting up your own organisation:</strong> Deploy
                  Sovereign Meet on your own onsite server using the{" "}
                  <button
                    className="secondary"
                    style={{ padding: "0.15rem 0.5rem", fontSize: "0.85rem" }}
                    onClick={() => navigate("setup", "/setup")}
                  >
                    Onsite Setup Guide
                  </button>{" "}
                  and issue enrollment invite codes for your team from your
                  administrator account.
                </li>
              </ol>
            </div>
          ) : (
            <form onSubmit={handleAuth} className="row">
              {authTab === "register" && (
                <input
                  type="text"
                  placeholder="Organisation invite code"
                  value={inviteToken}
                  onChange={(e) => setInviteToken(e.target.value)}
                  required
                />
              )}
              <input
                type="email"
                placeholder="Work email address"
                value={email}
                onChange={(e) => setEmail(e.target.value)}
                required
              />
              <input
                type="password"
                placeholder="Passphrase (15+ characters)"
                value={password}
                onChange={(e) => setPassword(e.target.value)}
                required
              />
              <button type="submit">
                {authTab === "login" ? "Sign In" : "Create Account"}
              </button>
            </form>
          )}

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

      <footer
        className="muted"
        style={{
          marginTop: "2rem",
          paddingTop: "1rem",
          borderTop: "1px solid var(--border)",
        }}
      >
        Sovereign Meet — Part of Project 4 (Open-Sourcing Office Tools) ·{" "}
        <a href="https://ugadocs.dev" style={{ color: "var(--accent)" }}>
          ugadocs.dev
        </a>
      </footer>
    </main>
  );
}
