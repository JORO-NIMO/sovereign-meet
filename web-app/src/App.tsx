import { useEffect, useState, type FormEvent } from "react";
import { api, ApiError, type Profile, type ScheduledMeeting } from "./api";
import { MeetingRoom } from "./MeetingRoom";

type Page = "app" | "docs" | "setup" | "not_found";
type AuthTab = "login" | "register" | "invite" | "verify";

function resolvePage(pathname: string): Page {
  if (pathname === "/" || pathname === "/index.html" || pathname.startsWith("/m/"))
    return "app";
  if (pathname === "/docs") return "docs";
  if (pathname === "/setup") return "setup";
  return "not_found";
}

function meetingIdFromPath(pathname: string): string | null {
  const match = pathname.match(/^\/m\/([^/]+)$/);
  return match ? decodeURIComponent(match[1]) : null;
}

export function App() {
  const [page, setPage] = useState<Page>(() =>
    resolvePage(window.location.pathname),
  );
  const [profile, setProfile] = useState<Profile | null>(null);
  const [loading, setLoading] = useState(true);
  const [backendOffline, setBackendOffline] = useState(false);
  const [authTab, setAuthTab] = useState<AuthTab>("login");
  const [docsMode, setDocsMode] = useState<"both" | "nontech" | "tech">("both");
  const [email, setEmail] = useState("");
  const [password, setPassword] = useState("");
  const [orgName, setOrgName] = useState("");
  const [inviteEmail, setInviteEmail] = useState("");
  const [generatedInvite, setGeneratedInvite] = useState<string | null>(null);
  const [inviteToken, setInviteToken] = useState("");
  const [verifyCode, setVerifyCode] = useState("");
  const [displayName, setDisplayName] = useState("");
  const [defaultMic, setDefaultMic] = useState(true);
  const [defaultCam, setDefaultCam] = useState(false);
  const [captionLang, setCaptionLang] = useState("en");
  const [meetingTitle, setMeetingTitle] = useState("");
  const [scheduledFor, setScheduledFor] = useState("");
  const [newMeetingPublic, setNewMeetingPublic] = useState(false);
  const [newMeetingWaitlist, setNewMeetingWaitlist] = useState(false);
  const [scheduledMeetings, setScheduledMeetings] = useState<ScheduledMeeting[]>([]);
  const [meetingIdInput, setMeetingIdInput] = useState(
    () => meetingIdFromPath(window.location.pathname) ?? "",
  );
  const [sharedMeetingPublic, setSharedMeetingPublic] = useState<boolean | null>(
    null,
  );
  const [guestName, setGuestName] = useState("");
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
    const sharedId = meetingIdFromPath(window.location.pathname);
    if (sharedId) {
      api
        .meetingInfo(sharedId)
        .then((info) => setSharedMeetingPublic(info.is_public))
        .catch(() => setSharedMeetingPublic(null));
    }
    api
      .me()
      .then((p) => {
        setProfile(p);
        setDisplayName(p.display_name ?? "");
        setBackendOffline(false);
        api
          .listMeetings()
          .then((res) => setScheduledMeetings(res.meetings))
          .catch(() => {});
        if (sharedId) {
          api
            .joinMeeting(sharedId)
            .then(() => setActiveMeetingId(sharedId))
            .catch(() => {});
        }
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
        const res = await api.register(inviteToken.trim(), email, password);
        setNotice(
          res.email_dispatched
            ? "Confirmation code sent to your email. Enter the 6-digit code below to activate your account."
            : "Account created (pending email confirmation). Enable Cloudflare Email Sending for ugadocs.dev in Port 4 to dispatch confirmation emails.",
        );
        setAuthTab("verify");
        setPassword("");
      } else if (authTab === "invite") {
        const res = await api.bootstrapOrg(orgName.trim(), email, password);
        setNotice(
          res.email_dispatched
            ? "Organisation created! Check your email for your 6-digit confirmation code to activate sign-in."
            : "Organisation created (pending email confirmation). Enable Cloudflare Email Sending for ugadocs.dev in Port 4 to dispatch confirmation emails.",
        );
        setAuthTab("verify");
        setPassword("");
      } else if (authTab === "verify") {
        await api.verify(email, verifyCode.trim());
        setNotice("Email confirmed! You can now sign in.");
        setVerifyCode("");
        setAuthTab("login");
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

  const handleCreateMeeting = async (startNow: boolean) => {
    setError(null);
    setNotice(null);
    try {
      const created = await api.createMeeting({
        title: meetingTitle.trim() || "Sovereign Meet",
        scheduled_for: scheduledFor || undefined,
        is_public: newMeetingPublic,
        waiting_room: newMeetingWaitlist,
      });
      setScheduledMeetings((prev) => [created, ...prev]);
      setMeetingTitle("");
      setScheduledFor("");
      if (startNow) {
        window.history.pushState({}, "", `/m/${created.meeting_id}`);
        setActiveMeetingId(created.meeting_id);
      } else {
        setNotice(`Scheduled "${created.title}". Share link: ${created.share_url}`);
      }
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
          <span className="badge warn">404 - Page Not Found</span>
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
            component-identity, PostgreSQL 16, LiveKit SFU media, recordings,
            and optional offline ONNX AI-inside their own data centre or local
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
          <span className="badge ok">Data Sovereignty · Online &amp; Offline</span>
          <h2>Sovereign Meet Documentation</h2>
          <p className="muted">
            Switch between plain-language leadership guides and step-by-step
            engineering instructions.
          </p>
          <div className="row" style={{ marginBottom: "1rem" }}>
            <button
              className={docsMode === "both" ? "" : "secondary"}
              onClick={() => setDocsMode("both")}
            >
              All Guides
            </button>
            <button
              className={docsMode === "nontech" ? "" : "secondary"}
              onClick={() => setDocsMode("nontech")}
            >
              Non-Technical Guide
            </button>
            <button
              className={docsMode === "tech" ? "" : "secondary"}
              onClick={() => setDocsMode("tech")}
            >
              Technical &amp; DevOps Guide
            </button>
          </div>

          <div className="card" style={{ background: "#ffffff" }}>
            <h3>1. Why Sovereign Meet?</h3>
            {docsMode !== "tech" && (
              <p>
                <strong>For Leaders &amp; Teams:</strong> Sovereign Meet gives
                your organisation private video meetings, unanimous recording
                consent, and optional local AI without sending your
                conversations to external cloud providers. Use it online at{" "}
                <code>meet.ugadocs.dev</code> or host it inside your own
                building-even when public internet is down.
              </p>
            )}
            {docsMode !== "nontech" && (
              <p className="muted">
                <strong>For Engineers:</strong> Control plane in Rust (Axum +
                SQLx + PostgreSQL 16 RLS) or Cloudflare Workers + D1 online,
                real-time WebRTC via self-hosted LiveKit SFU + Redis + TURN,
                React 19 + TypeScript + Tauri v2 clients, LiveKit Egress
                recording, and offline Python + ONNX Runtime AI.
              </p>
            )}
          </div>

          <div className="card" style={{ background: "#ffffff" }}>
            <h3>2. Accounts, Invite Codes &amp; Data Sovereignty</h3>
            {docsMode !== "tech" && (
              <p>
                <strong>For Teams:</strong> Click{" "}
                <strong>Create Organisation</strong> to set up your own private
                workspace as administrator, then generate single-use invite
                codes for teammates. Teammates redeem their code under{" "}
                <strong>Create Account (Invite Code)</strong> and sign in
                securely.
              </p>
            )}
            {docsMode !== "nontech" && (
              <p className="muted">
                <strong>For Engineers:</strong> Passphrases (8+ chars) are
                hashed with Argon2id (onsite Rust) or PBKDF2-SHA256 100k
                iterations (online Worker). Sessions use OS CSPRNG tokens stored
                as SHA-256 digests in <code>__Host-meet</code> Secure HttpOnly
                SameSite=Strict cookies with <code>X-Meet-CSRF: 1</code> on all
                POST mutations.
              </p>
            )}
          </div>

          <div className="card" style={{ background: "#ffffff" }}>
            <h3>3. Onsite, Air-Gapped &amp; Desktop (Tauri v2)</h3>
            {docsMode !== "tech" && (
              <p>
                <strong>For IT &amp; Operations:</strong> Your IT team can run
                Sovereign Meet on a single Linux server inside your office LAN,
                and distribute the lightweight native desktop app for Windows,
                macOS, and Linux.
              </p>
            )}
            {docsMode !== "nontech" && (
              <p className="muted">
                <strong>For Engineers:</strong> Use{" "}
                <code>deploy/docker-compose.sovereign.yml</code>,{" "}
                <code>deploy/Dockerfile.sovereign</code>, and{" "}
                <code>deploy/Caddyfile</code> for onsite/air-gapped deployments.
                Build native installers from{" "}
                <code>desktop-tauri/src-tauri</code> with{" "}
                <code>cargo tauri build</code>.
              </p>
            )}
          </div>

          <div className="card" style={{ background: "#ffffff" }}>
            <h3>4. MCP Support &amp; Offline Private AI</h3>
            {docsMode !== "tech" && (
              <p>
                <strong>For Teams:</strong> Private AI is{" "}
                <strong>off by default</strong>. When enabled by your
                organisation and meeting participants, transcription and
                translation run on your own hardware-supporting English and East
                African languages (Luganda, Runyankole-Rukiga, Acholi, Ateso,
                Lusoga, Swahili) with machine translations clearly labelled.
              </p>
            )}
            {docsMode !== "nontech" && (
              <p className="muted">
                <strong>For Engineers:</strong> Local worker in{" "}
                <code>ai-worker/worker.py</code> supports ONNX Runtime
                (CPU/CUDA/TensorRT/OpenVINO), rejects remote model URLs, and
                fails closed under E2EE or revoked consent. MCP integrations
                follow <code>docs/THREAT_MODEL.md</code> and{" "}
                <code>GET /api/openapi.json</code>.
              </p>
            )}
          </div>
        </section>
      ) : loading ? (
        <section className="card">Checking session...</section>
      ) : !profile ? (
        <section className="card">
          {meetingIdInput && sharedMeetingPublic === true && (
            <div
              className="card"
              style={{ background: "#ffffff", borderColor: "var(--ok)" }}
            >
              <span className="badge ok">Public Meeting Link</span>
              <h3>Join Meeting {meetingIdInput}</h3>
              <form
                onSubmit={async (e) => {
                  e.preventDefault();
                  setError(null);
                  try {
                    await api.guestJoin(meetingIdInput, guestName.trim());
                    setProfile(await api.me());
                    setActiveMeetingId(meetingIdInput);
                  } catch (err) {
                    setError(
                      err instanceof Error
                        ? err.message
                        : "Could not join public meeting",
                    );
                  }
                }}
                className="row"
              >
                <input
                  type="text"
                  placeholder="Your display name"
                  value={guestName}
                  onChange={(e) => setGuestName(e.target.value)}
                  required
                />
                <button type="submit">Join as Guest</button>
              </form>
            </div>
          )}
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
              Create Organisation
            </button>
            <button
              className={authTab === "verify" ? "" : "secondary"}
              onClick={() => {
                setAuthTab("verify");
                setError(null);
              }}
            >
              Confirm Email
            </button>
          </div>

          {authTab === "verify" ? (
            <div>
              <h3>Confirm Your Email Address</h3>
              <p className="muted">
                All signups must confirm their email address before signing in.
                Enter the 6-digit code sent to your inbox.
              </p>
              <form onSubmit={handleAuth} className="row">
                <input
                  type="email"
                  placeholder="Work email address"
                  value={email}
                  onChange={(e) => setEmail(e.target.value)}
                  required
                />
                <input
                  type="text"
                  placeholder="6-digit confirmation code"
                  value={verifyCode}
                  onChange={(e) => setVerifyCode(e.target.value)}
                  required
                />
                <button type="submit">Confirm Email</button>
              </form>
            </div>
          ) : authTab === "invite" ? (
            <div>
              <h3>Create Your Organisation (Admin Account)</h3>
              <p className="muted">
                Every organisation gets its own isolated tenant. Once signed in
                as administrator, you can issue single-use invite codes for your
                team-or deploy the exact same stack onsite for full air-gapped
                data sovereignty.
              </p>
              <form onSubmit={handleAuth} className="row">
                <input
                  type="text"
                  placeholder="Organisation name"
                  value={orgName}
                  onChange={(e) => setOrgName(e.target.value)}
                  required
                />
                <input
                  type="email"
                  placeholder="Admin email address"
                  value={email}
                  onChange={(e) => setEmail(e.target.value)}
                  required
                />
                <input
                  type="password"
                  placeholder="Passphrase (8+ characters)"
                  value={password}
                  onChange={(e) => setPassword(e.target.value)}
                  required
                />
                <button type="submit">Create Organisation</button>
              </form>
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
                placeholder="Passphrase (8+ characters)"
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
            Signed in as{" "}
            <strong>
              {profile.display_name || profile.email || profile.user_id}
            </strong>
            {profile.email && profile.display_name ? ` (${profile.email})` : ""}{" "}
            {profile.org_name ? `· ${profile.org_name} ` : ""}
            {profile.administrator ? "(Administrator)" : "(Member)"}
          </p>
          <div className="card" style={{ marginTop: "1rem", background: "#ffffff" }}>
            <h3>Start or Schedule a Meeting</h3>
            <div className="row">
              <input
                type="text"
                placeholder="Meeting title (optional)"
                value={meetingTitle}
                onChange={(e) => setMeetingTitle(e.target.value)}
              />
              <input
                type="datetime-local"
                aria-label="Schedule date and time"
                value={scheduledFor}
                onChange={(e) => setScheduledFor(e.target.value)}
              />
              <label className="row" style={{ gap: "0.35rem" }}>
                <input
                  type="checkbox"
                  style={{ minWidth: "auto" }}
                  checked={newMeetingPublic}
                  onChange={(e) => setNewMeetingPublic(e.target.checked)}
                />
                Public link
              </label>
              <label className="row" style={{ gap: "0.35rem" }}>
                <input
                  type="checkbox"
                  style={{ minWidth: "auto" }}
                  checked={newMeetingWaitlist}
                  onChange={(e) => setNewMeetingWaitlist(e.target.checked)}
                />
                Waiting room (waitlist)
              </label>
            </div>
            <div className="row" style={{ marginTop: "0.75rem" }}>
              <button onClick={() => handleCreateMeeting(true)}>
                Start Meeting Now
              </button>
              <button
                className="secondary"
                onClick={() => handleCreateMeeting(false)}
              >
                Schedule for Later
              </button>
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
          </div>

          {scheduledMeetings.length > 0 && (
            <div className="card" style={{ marginTop: "1rem", background: "#ffffff" }}>
              <h3>Scheduled &amp; Recent Meetings</h3>
              <ul style={{ listStyle: "none", padding: 0, margin: 0 }}>
                {scheduledMeetings.map((m) => (
                  <li
                    key={m.meeting_id}
                    className="row"
                    style={{
                      justifyContent: "space-between",
                      padding: "0.5rem 0",
                      borderBottom: "1px solid var(--border)",
                    }}
                  >
                    <div>
                      <strong>{m.title}</strong>{" "}
                      <span className="badge">
                        {m.is_public ? "Public" : "Private"}
                      </span>{" "}
                      {m.waiting_room && (
                        <span className="badge">Waitlist</span>
                      )}
                      {m.scheduled_for && (
                        <div className="muted">Scheduled: {m.scheduled_for}</div>
                      )}
                    </div>
                    <div className="row">
                      <button
                        className="secondary"
                        onClick={async () => {
                          await navigator.clipboard.writeText(m.share_url).catch(() => {});
                          setNotice(`Copied link: ${m.share_url}`);
                        }}
                      >
                        Copy Link
                      </button>
                      <button
                        onClick={async () => {
                          await api.joinMeeting(m.meeting_id);
                          window.history.pushState({}, "", `/m/${m.meeting_id}`);
                          setActiveMeetingId(m.meeting_id);
                        }}
                      >
                        Join
                      </button>
                    </div>
                  </li>
                ))}
              </ul>
            </div>
          )}

          <div
            className="card"
            style={{ marginTop: "1rem", background: "#ffffff" }}
          >
            <h3>Lobby Settings</h3>
            <form
              onSubmit={async (e) => {
                e.preventDefault();
                setError(null);
                setNotice(null);
                try {
                  await api.updateProfile(displayName.trim());
                  setProfile({
                    ...profile,
                    display_name: displayName.trim() || null,
                  });
                  setNotice("Lobby settings saved.");
                } catch (err) {
                  setError(
                    err instanceof Error
                      ? err.message
                      : "Could not save profile",
                  );
                }
              }}
              className="row"
            >
              <input
                type="text"
                placeholder="Display name"
                value={displayName}
                onChange={(e) => setDisplayName(e.target.value)}
              />
              <label className="row" style={{ gap: "0.35rem" }}>
                <input
                  type="checkbox"
                  style={{ minWidth: "auto" }}
                  checked={defaultMic}
                  onChange={(e) => setDefaultMic(e.target.checked)}
                />
                Mic on join
              </label>
              <label className="row" style={{ gap: "0.35rem" }}>
                <input
                  type="checkbox"
                  style={{ minWidth: "auto" }}
                  checked={defaultCam}
                  onChange={(e) => setDefaultCam(e.target.checked)}
                />
                Camera on join
              </label>
              <select
                value={captionLang}
                onChange={(e) => setCaptionLang(e.target.value)}
                style={{
                  padding: "0.55rem 0.75rem",
                  borderRadius: "6px",
                  border: "1px solid var(--border)",
                  background: "#ffffff",
                  color: "var(--text)",
                }}
                aria-label="Preferred caption language"
              >
                <option value="en">Captions: English</option>
                <option value="lg">Captions: Luganda</option>
                <option value="nyn">Captions: Runyankole-Rukiga</option>
                <option value="ach">Captions: Acholi</option>
                <option value="teo">Captions: Ateso</option>
                <option value="xog">Captions: Lusoga</option>
                <option value="sw">Captions: Swahili</option>
              </select>
              <button type="submit" className="secondary">
                Save Settings
              </button>
            </form>
            {notice && <p className="muted">{notice}</p>}
          </div>
          {profile.administrator && (
            <div className="card" style={{ marginTop: "1rem", background: "#ffffff" }}>
              <h3>Issue Single-Use Invite Code (Admin)</h3>
              <form
                onSubmit={async (e) => {
                  e.preventDefault();
                  setError(null);
                  try {
                    const res = await api.issueInvite(inviteEmail.trim());
                    setGeneratedInvite(res.invite_token);
                    setInviteEmail("");
                  } catch (err) {
                    setError(
                      err instanceof Error
                        ? err.message
                        : "Could not issue invite",
                    );
                  }
                }}
                className="row"
              >
                <input
                  type="email"
                  placeholder="Teammate email address"
                  value={inviteEmail}
                  onChange={(e) => setInviteEmail(e.target.value)}
                  required
                />
                <button type="submit">Generate Invite Code</button>
              </form>
              {generatedInvite && (
                <p className="muted" style={{ marginTop: "0.75rem" }}>
                  Single-use invite code (valid 24h):{" "}
                  <code>{generatedInvite}</code>
                </p>
              )}
            </div>
          )}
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
        Sovereign Meet - Part of Project 4 (Open-Sourcing Office Tools) ·{" "}
        <a href="https://ugadocs.dev" style={{ color: "var(--accent)" }}>
          ugadocs.dev
        </a>
      </footer>
    </main>
  );
}
