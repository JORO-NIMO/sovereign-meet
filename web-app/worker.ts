interface D1PreparedStatement {
  bind(...values: unknown[]): D1PreparedStatement;
  first<T = Record<string, unknown>>(): Promise<T | null>;
  all<T = Record<string, unknown>>(): Promise<{ results: T[] }>;
  run(): Promise<{ meta: { changes: number } }>;
}

interface D1Database {
  prepare(query: string): D1PreparedStatement;
}

interface EmailServiceBinding {
  send(message: {
    from: { email: string; name?: string };
    to: string[];
    subject: string;
    text: string;
    html: string;
  }): Promise<unknown>;
}

interface Env {
  ASSETS: { fetch(request: Request): Promise<Response> };
  DB?: D1Database;
  EMAIL?: EmailServiceBinding;
  BACKEND_ORIGIN?: string;
  MAIL_FROM?: string;
  LIVEKIT_URL?: string;
  LIVEKIT_API_KEY?: string;
  LIVEKIT_API_SECRET?: string;
  CF_CALLS_APP_ID?: string;
  CF_CALLS_APP_SECRET?: string;
}

const COOKIE = "__Host-meet";
const SESSION_TTL = 8 * 3600;

function json(data: unknown, status = 200, extra: Record<string, string> = {}): Response {
  return new Response(JSON.stringify(data), {
    status,
    headers: {
      "content-type": "application/json",
      "cache-control": "no-store",
      "x-content-type-options": "nosniff",
      ...extra,
    },
  });
}

function noContent(extra: Record<string, string> = {}): Response {
  return new Response(null, {
    status: 204,
    headers: {
      "cache-control": "no-store",
      "x-content-type-options": "nosniff",
      ...extra,
    },
  });
}

function hex(buf: ArrayBuffer | Uint8Array): string {
  const bytes = buf instanceof Uint8Array ? buf : new Uint8Array(buf);
  return Array.from(bytes, (b) => b.toString(16).padStart(2, "0")).join("");
}

function randomToken(): string {
  const bytes = new Uint8Array(32);
  crypto.getRandomValues(bytes);
  return "tok_" + hex(bytes);
}

async function sha256(value: string): Promise<string> {
  const digest = await crypto.subtle.digest("SHA-256", new TextEncoder().encode(value));
  return hex(digest);
}

async function hashPassword(password: string): Promise<string> {
  const salt = new Uint8Array(16);
  crypto.getRandomValues(salt);
  const key = await crypto.subtle.importKey(
    "raw",
    new TextEncoder().encode(password),
    "PBKDF2",
    false,
    ["deriveBits"],
  );
  const bits = await crypto.subtle.deriveBits(
    { name: "PBKDF2", hash: "SHA-256", salt, iterations: 100000 },
    key,
    256,
  );
  return `pbkdf2$100000$${hex(salt)}$${hex(bits)}`;
}

async function verifyPassword(password: string, stored: string): Promise<boolean> {
  const parts = stored.split("$");
  if (parts.length !== 4 || parts[0] !== "pbkdf2") return false;
  const iterations = Number(parts[1]);
  const saltHex = parts[2];
  const expected = parts[3];
  const salt = new Uint8Array(saltHex.length / 2);
  for (let i = 0; i < salt.length; i++) {
    salt[i] = parseInt(saltHex.slice(i * 2, i * 2 + 2), 16);
  }
  const key = await crypto.subtle.importKey(
    "raw",
    new TextEncoder().encode(password),
    "PBKDF2",
    false,
    ["deriveBits"],
  );
  const bits = await crypto.subtle.deriveBits(
    { name: "PBKDF2", hash: "SHA-256", salt, iterations },
    key,
    256,
  );
  const actual = hex(bits);
  if (actual.length !== expected.length) return false;
  let diff = 0;
  for (let i = 0; i < actual.length; i++) {
    diff |= actual.charCodeAt(i) ^ expected.charCodeAt(i);
  }
  return diff === 0;
}

function getCookie(req: Request): string | null {
  const header = req.headers.get("cookie") || "";
  for (const part of header.split(";")) {
    const [k, v] = part.trim().split("=");
    if (k === COOKIE && v && v.startsWith("tok_") && v.length === 68) {
      return v;
    }
  }
  return null;
}

function sessionCookie(token: string, remove = false): string {
  return `${COOKIE}=${token}; HttpOnly; Secure; SameSite=Strict; Path=/${remove ? "; Max-Age=0" : ""}`;
}

interface Principal {
  org_id: string;
  org_name: string;
  user_id: string;
  email: string;
  display_name: string | null;
  administrator: boolean;
}

async function resolveSession(db: D1Database, req: Request): Promise<Principal | null> {
  const token = getCookie(req);
  if (!token) return null;
  const digest = await sha256(token);
  const now = Math.floor(Date.now() / 1000);
  const row = await db
    .prepare(
      `SELECT s.org_id, o.name as org_name, s.user_id, u.email, u.display_name, u.role
       FROM sessions s
       JOIN users u ON s.org_id = u.org_id AND s.user_id = u.user_id
       JOIN organizations o ON s.org_id = o.org_id
       WHERE s.token_digest = ? AND s.revoked_at IS NULL AND s.expires_at > ?`,
    )
    .bind(digest, now)
    .first<{
      org_id: string;
      org_name: string;
      user_id: string;
      email: string;
      display_name: string | null;
      role: string;
    }>();
  if (!row) return null;
  return {
    org_id: row.org_id,
    org_name: row.org_name,
    user_id: row.user_id,
    email: row.email,
    display_name: row.display_name,
    administrator: row.role === "administrator",
  };
}

function validEmail(raw: string): string | null {
  const email = raw.trim().toLowerCase();
  if (!email.includes("@") || email.length < 3 || email.length > 254) return null;
  return email;
}

function randomCode(): string {
  const bytes = new Uint32Array(1);
  crypto.getRandomValues(bytes);
  return String(bytes[0] % 1000000).padStart(6, "0");
}

async function sendVerificationEmail(
  env: Env,
  to: string,
  code: string,
): Promise<boolean> {
  if (!env.EMAIL) return false;
  try {
    await env.EMAIL.send({
      from: {
        email: env.MAIL_FROM || "noreply@ugadocs.dev",
        name: "Sovereign Meet",
      },
      to: [to],
      subject: "Confirm your Sovereign Meet email",
      text: `Your Sovereign Meet email confirmation code is: ${code}\n\nThis code expires in 15 minutes.`,
      html: `<p>Your Sovereign Meet email confirmation code is: <strong>${code}</strong></p><p>This code expires in 15 minutes.</p>`,
    });
    return true;
  } catch {
    return false;
  }
}

function b64url(bytes: Uint8Array): string {
  let str = "";
  for (const b of bytes) str += String.fromCharCode(b);
  return btoa(str).replace(/\+/g, "-").replace(/\//g, "_").replace(/=+$/g, "");
}

async function signLiveKitJwt(
  apiKey: string,
  apiSecret: string,
  room: string,
  identity: string,
  roomAdmin: boolean,
  ttlSecs = 600,
): Promise<string> {
  const now = Math.floor(Date.now() / 1000);
  const enc = new TextEncoder();
  const header = b64url(enc.encode(JSON.stringify({ alg: "HS256", typ: "JWT" })));
  const claims = b64url(
    enc.encode(
      JSON.stringify({
        iss: apiKey,
        sub: identity,
        nbf: now,
        exp: now + ttlSecs,
        video: {
          roomJoin: true,
          room,
          canPublish: true,
          canSubscribe: true,
          canPublishData: true,
          roomAdmin,
        },
      }),
    ),
  );
  const input = `${header}.${claims}`;
  const key = await crypto.subtle.importKey(
    "raw",
    enc.encode(apiSecret),
    { name: "HMAC", hash: "SHA-256" },
    false,
    ["sign"],
  );
  const sig = new Uint8Array(await crypto.subtle.sign("HMAC", key, enc.encode(input)));
  return `${input}.${b64url(sig)}`;
}

async function issueEmailChallenge(
  db: D1Database,
  org_id: string,
  user_id: string,
): Promise<string> {
  const code = randomCode();
  const digest = await sha256(`${user_id}:${code}`);
  const now = Math.floor(Date.now() / 1000);
  await db
    .prepare(
      "INSERT INTO challenges (challenge_id, org_id, user_id, token_digest, expires_at) VALUES (?, ?, ?, ?, ?)",
    )
    .bind(crypto.randomUUID(), org_id, user_id, digest, now + 900)
    .run();
  return code;
}

async function createSession(db: D1Database, org_id: string, user_id: string): Promise<string> {
  const token = randomToken();
  const digest = await sha256(token);
  const now = Math.floor(Date.now() / 1000);
  await db
    .prepare(
      "INSERT INTO sessions (session_id, org_id, user_id, token_digest, expires_at) VALUES (?, ?, ?, ?, ?)",
    )
    .bind(crypto.randomUUID(), org_id, user_id, digest, now + SESSION_TTL)
    .run();
  return token;
}

async function closeOpenBallots(db: D1Database, org_id: string, meeting_id: string): Promise<void> {
  const now = Math.floor(Date.now() / 1000);
  await db
    .prepare("UPDATE ballots SET closed_at = ? WHERE org_id = ? AND meeting_id = ? AND closed_at IS NULL")
    .bind(now, org_id, meeting_id)
    .run();
}

export default {
  async fetch(request: Request, env: Env): Promise<Response> {
    const url = new URL(request.url);
    if (!url.pathname.startsWith("/api/")) {
      return env.ASSETS.fetch(request);
    }

    // If an organisation configured its own onsite backend, proxy /api/* directly.
    if (env.BACKEND_ORIGIN) {
      const upstream = new URL(url.pathname + url.search, env.BACKEND_ORIGIN);
      const headers = new Headers(request.headers);
      headers.delete("x-forwarded-for");
      headers.delete("x-forwarded-host");
      return fetch(
        new Request(upstream.toString(), {
          method: request.method,
          headers,
          body: request.method === "GET" || request.method === "HEAD" ? undefined : request.body,
          redirect: "manual",
        }),
      );
    }

    if (
      url.pathname === "/api/anticapture/status" ||
      url.pathname === "/api/quit" ||
      url.pathname.startsWith("/api/cloud/")
    ) {
      return json({ error: 410 }, 410);
    }

    if (request.method === "POST") {
      const origin = request.headers.get("origin");
      if (origin !== url.origin || request.headers.get("x-meet-csrf") !== "1") {
        return json({ error: 403 }, 403);
      }
    }

    if (url.pathname === "/api/health" && request.method === "GET") {
      return noContent();
    }

    const db = env.DB;
    if (!db) {
      return json({ error: "db_unavailable" }, 503);
    }

    const body = request.method === "POST" ? ((await request.json().catch(() => null)) as Record<string, unknown> | null) : null;

    // 1. Bootstrap a new organisation + admin account (same security rules)
    if (url.pathname === "/api/auth/bootstrap-org" && request.method === "POST") {
      const orgName = typeof body?.org_name === "string" ? body.org_name.trim() : "";
      const email = typeof body?.email === "string" ? validEmail(body.email) : null;
      const password = typeof body?.password === "string" ? body.password : "";
      if (!orgName || !email || password.length < 8 || password.length > 1024) {
        return json({ error: "Provide organisation name, valid email, and an 8+ character passphrase" }, 400);
      }
      const existing = await db.prepare("SELECT user_id FROM users WHERE email = ?").bind(email).first();
      if (existing) return json({ error: "Account already exists" }, 409);
      const orgId = crypto.randomUUID();
      const userId = crypto.randomUUID();
      const now = Math.floor(Date.now() / 1000);
      const pwHash = await hashPassword(password);
      await db.prepare("INSERT INTO organizations (org_id, name, created_at) VALUES (?, ?, ?)").bind(orgId, orgName, now).run();
      await db.prepare("INSERT INTO users (org_id, user_id, email, password_hash, role, created_at, verified_at) VALUES (?, ?, ?, ?, 'administrator', ?, NULL)").bind(orgId, userId, email, pwHash, now).run();
      const code = await issueEmailChallenge(db, orgId, userId);
      const sent = await sendVerificationEmail(env, email, code);
      return json(
        {
          org_id: orgId,
          user_id: userId,
          verification_required: true,
          email_dispatched: sent,
        },
        202,
      );
    }

    // 2. Issue single-use enrollment invite code (admin only)
    if (url.pathname === "/api/auth/invites" && request.method === "POST") {
      const p = await resolveSession(db, request);
      if (!p) return json({ error: 401 }, 401);
      if (!p.administrator) return json({ error: 403 }, 403);
      const email = typeof body?.email === "string" ? validEmail(body.email) : null;
      if (!email) return json({ error: "Valid email required" }, 400);
      const inviteToken = randomToken();
      const digest = await sha256(inviteToken);
      const now = Math.floor(Date.now() / 1000);
      await db
        .prepare("INSERT INTO enrollment_invitations (invitation_id, org_id, issued_by, email, role, token_digest, expires_at) VALUES (?, ?, ?, ?, 'member', ?, ?)")
        .bind(crypto.randomUUID(), p.org_id, p.user_id, email, digest, now + 86400)
        .run();
      return json({ invite_token: inviteToken, expires_in: 86400 }, 201);
    }

    // 3. Redeem single-use enrollment invite code
    if (url.pathname === "/api/auth/register" && request.method === "POST") {
      const invite = typeof body?.invite_token === "string" ? body.invite_token.trim() : "";
      const email = typeof body?.email === "string" ? validEmail(body.email) : null;
      const password = typeof body?.password === "string" ? body.password : "";
      if (!invite || !email || password.length < 8 || password.length > 1024) {
        return json({ error: "Valid invite code, email, and 8+ character passphrase required" }, 400);
      }
      const digest = await sha256(invite);
      const now = Math.floor(Date.now() / 1000);
      const inv = await db
        .prepare("SELECT invitation_id, org_id, role FROM enrollment_invitations WHERE token_digest = ? AND email = ? AND consumed_at IS NULL AND expires_at > ?")
        .bind(digest, email, now)
        .first<{ invitation_id: string; org_id: string; role: string }>();
      if (!inv) return json({ error: 401 }, 401);
      const consumed = await db
        .prepare("UPDATE enrollment_invitations SET consumed_at = ? WHERE invitation_id = ? AND consumed_at IS NULL")
        .bind(now, inv.invitation_id)
        .run();
      if (consumed.meta.changes !== 1) return json({ error: 401 }, 401);
      const userId = crypto.randomUUID();
      const pwHash = await hashPassword(password);
      await db
        .prepare("INSERT INTO users (org_id, user_id, email, password_hash, role, created_at, verified_at) VALUES (?, ?, ?, ?, ?, ?, NULL)")
        .bind(inv.org_id, userId, email, pwHash, inv.role, now)
        .run();
      const code = await issueEmailChallenge(db, inv.org_id, userId);
      const sent = await sendVerificationEmail(env, email, code);
      return json({ verification_required: true, email_dispatched: sent }, 202);
    }

    // 3b. Confirm email address with 6-digit code
    if (url.pathname === "/api/auth/verify" && request.method === "POST") {
      const email = typeof body?.email === "string" ? validEmail(body.email) : null;
      const code = typeof body?.code === "string" ? body.code.trim() : "";
      if (!email || code.length !== 6) {
        return json({ error: "Provide your email and 6-digit confirmation code" }, 400);
      }
      const user = await db
        .prepare("SELECT org_id, user_id, verified_at FROM users WHERE email = ?")
        .bind(email)
        .first<{ org_id: string; user_id: string; verified_at: number | null }>();
      if (!user) return json({ error: "Invalid confirmation code" }, 401);
      if (user.verified_at) return noContent();
      const digest = await sha256(`${user.user_id}:${code}`);
      const now = Math.floor(Date.now() / 1000);
      const consumed = await db
        .prepare("UPDATE challenges SET consumed_at = ? WHERE org_id = ? AND user_id = ? AND token_digest = ? AND consumed_at IS NULL AND expires_at > ?")
        .bind(now, user.org_id, user.user_id, digest, now)
        .run();
      if (consumed.meta.changes !== 1) {
        return json({ error: "Invalid or expired confirmation code" }, 401);
      }
      await db
        .prepare("UPDATE users SET verified_at = ? WHERE org_id = ? AND user_id = ?")
        .bind(now, user.org_id, user.user_id)
        .run();
      return noContent();
    }

    // 4. Login (requires confirmed email)
    if (url.pathname === "/api/auth/login" && request.method === "POST") {
      const email = typeof body?.email === "string" ? validEmail(body.email) : null;
      const password = typeof body?.password === "string" ? body.password : "";
      if (!email || !password) return json({ error: "Invalid email or passphrase" }, 401);
      const user = await db
        .prepare("SELECT org_id, user_id, password_hash, verified_at FROM users WHERE email = ?")
        .bind(email)
        .first<{ org_id: string; user_id: string; password_hash: string; verified_at: number | null }>();
      if (!user || !(await verifyPassword(password, user.password_hash))) {
        return json({ error: "Invalid email or passphrase" }, 401);
      }
      if (!user.verified_at) {
        return json({ error: "Please confirm your email address before signing in." }, 403);
      }
      const token = await createSession(db, user.org_id, user.user_id);
      return noContent({ "set-cookie": sessionCookie(token) });
    }

    // 5. Me & Logout
    if (url.pathname === "/api/auth/me" && request.method === "GET") {
      const p = await resolveSession(db, request);
      if (!p) return json({ error: 401 }, 401);
      return json({
        user_id: p.user_id,
        email: p.email,
        display_name: p.display_name,
        org_name: p.org_name,
        administrator: p.administrator,
      });
    }
    if (url.pathname === "/api/auth/logout" && request.method === "POST") {
      const token = getCookie(request);
      if (token) {
        const digest = await sha256(token);
        await db.prepare("UPDATE sessions SET revoked_at = ? WHERE token_digest = ?").bind(Math.floor(Date.now() / 1000), digest).run();
      }
      return noContent({ "set-cookie": sessionCookie("", true) });
    }

    // Public meeting metadata check (no org or participant details leaked)
    const infoMatch = url.pathname.match(/^\/api\/meetings\/([^/]+)\/info$/);
    if (infoMatch && request.method === "GET") {
      const meetingId = decodeURIComponent(infoMatch[1]);
      const m = await db
        .prepare("SELECT meeting_id, is_public FROM meetings WHERE meeting_id = ?")
        .bind(meetingId)
        .first<{ meeting_id: string; is_public: number }>();
      if (!m) return json({ error: "Meeting not found" }, 404);
      return json({ meeting_id: m.meeting_id, is_public: m.is_public === 1 });
    }

    // Guest join for PUBLIC meetings only
    const guestMatch = url.pathname.match(/^\/api\/meetings\/([^/]+)\/guest-join$/);
    if (guestMatch && request.method === "POST") {
      const meetingId = decodeURIComponent(guestMatch[1]);
      const displayName =
        typeof body?.display_name === "string" ? body.display_name.trim() : "";
      if (!displayName || displayName.length > 80) {
        return json({ error: "Provide a display name (1-80 characters)" }, 400);
      }
      const m = await db
        .prepare("SELECT org_id, is_public, waiting_room FROM meetings WHERE meeting_id = ?")
        .bind(meetingId)
        .first<{ org_id: string; is_public: number; waiting_room: number }>();
      if (!m) return json({ error: "Meeting not found" }, 404);
      if (m.is_public !== 1) {
        return json({ error: "This meeting is private. Please sign in to join." }, 403);
      }
      const guestId = crypto.randomUUID();
      const now = Math.floor(Date.now() / 1000);
      const guestEmail = `guest-${guestId.slice(0, 8)}@guest.invalid`;
      const pwHash = await hashPassword(randomToken());
      await db
        .prepare("INSERT INTO users (org_id, user_id, email, password_hash, role, created_at, verified_at, display_name) VALUES (?, ?, ?, ?, 'guest', ?, ?, ?)")
        .bind(m.org_id, guestId, guestEmail, pwHash, now, now, displayName)
        .run();
      await db
        .prepare("INSERT INTO participants (org_id, meeting_id, user_id, moderator, admitted_at) VALUES (?, ?, ?, 0, ?)")
        .bind(m.org_id, meetingId, guestId, m.waiting_room === 1 ? null : now)
        .run();
      const token = await createSession(db, m.org_id, guestId);
      return noContent({ "set-cookie": sessionCookie(token) });
    }

    // Authenticated meeting & consent endpoints
    const p = await resolveSession(db, request);
    if (!p) return json({ error: 401 }, 401);

    if (url.pathname === "/api/peers/profile" && request.method === "POST") {
      const displayName =
        typeof body?.display_name === "string" ? body.display_name.trim() : "";
      if (displayName.length > 80) {
        return json({ error: "Display name must be 80 characters or fewer" }, 400);
      }
      await db
        .prepare("UPDATE users SET display_name = ? WHERE org_id = ? AND user_id = ?")
        .bind(displayName || null, p.org_id, p.user_id)
        .run();
      return noContent();
    }

    if (url.pathname === "/api/meetings" && request.method === "GET") {
      const rows = await db
        .prepare(
          "SELECT meeting_id, title, scheduled_for, is_public, waiting_room, created_at FROM meetings WHERE org_id = ? ORDER BY created_at DESC LIMIT 25",
        )
        .bind(p.org_id)
        .all<{
          meeting_id: string;
          title: string;
          scheduled_for: string | null;
          is_public: number;
          waiting_room: number;
          created_at: number;
        }>();
      return json({
        meetings: rows.results.map((r) => ({
          meeting_id: r.meeting_id,
          title: r.title,
          scheduled_for: r.scheduled_for,
          is_public: r.is_public === 1,
          waiting_room: r.waiting_room === 1,
          share_url: `${url.origin}/m/${r.meeting_id}`,
        })),
      });
    }

    if (url.pathname === "/api/meetings" && request.method === "POST") {
      const meetingId = crypto.randomUUID();
      const title =
        typeof body?.title === "string" && body.title.trim()
          ? body.title.trim().slice(0, 160)
          : "Sovereign Meet";
      const scheduledFor =
        typeof body?.scheduled_for === "string" && body.scheduled_for.trim()
          ? body.scheduled_for.trim()
          : null;
      const isPublic = body?.is_public ? 1 : 0;
      const waitingRoom = body?.waiting_room ? 1 : 0;
      const now = Math.floor(Date.now() / 1000);
      await db
        .prepare("INSERT INTO meetings (org_id, meeting_id, host_id, title, scheduled_for, is_public, waiting_room, created_at) VALUES (?, ?, ?, ?, ?, ?, ?, ?)")
        .bind(p.org_id, meetingId, p.user_id, title, scheduledFor, isPublic, waitingRoom, now)
        .run();
      await db
        .prepare("INSERT INTO participants (org_id, meeting_id, user_id, moderator, admitted_at) VALUES (?, ?, ?, 1, ?)")
        .bind(p.org_id, meetingId, p.user_id, now)
        .run();
      return json(
        {
          meeting_id: meetingId,
          title,
          scheduled_for: scheduledFor,
          is_public: isPublic === 1,
          waiting_room: waitingRoom === 1,
          share_url: `${url.origin}/m/${meetingId}`,
        },
        201,
      );
    }

    // Invite participant to a meeting via Cloudflare Email Sending
    const inviteMailMatch = url.pathname.match(/^\/api\/meetings\/([^/]+)\/invite-email$/);
    if (inviteMailMatch && request.method === "POST") {
      const meetingId = decodeURIComponent(inviteMailMatch[1]);
      const to = typeof body?.email === "string" ? validEmail(body.email) : null;
      if (!to) return json({ error: "Provide a valid recipient email address" }, 400);
      const m = await db
        .prepare("SELECT is_public FROM meetings WHERE org_id = ? AND meeting_id = ?")
        .bind(p.org_id, meetingId)
        .first<{ is_public: number }>();
      if (!m) return json({ error: "Meeting not found" }, 404);
      const shareUrl = `${url.origin}/m/${meetingId}`;
      const accessLabel = m.is_public === 1 ? "Public (anyone with link)" : "Private (organisation account required)";
      const sender = p.display_name || p.email;
      if (!env.EMAIL) {
        return json({ sent: false, share_url: shareUrl }, 200);
      }
      try {
        await env.EMAIL.send({
          from: {
            email: env.MAIL_FROM || "noreply@ugadocs.dev",
            name: "Sovereign Meet",
          },
          to: [to],
          subject: `${sender} invited you to a Sovereign Meet`,
          text: `${sender} invited you to join a Sovereign Meet (${accessLabel}).\n\nJoin link: ${shareUrl}\n`,
          html: `<p><strong>${sender}</strong> invited you to join a Sovereign Meet (${accessLabel}).</p><p><a href="${shareUrl}">Join Meeting</a></p><p>Link: ${shareUrl}</p>`,
        });
        return json({ sent: true, share_url: shareUrl }, 200);
      } catch {
        return json({ sent: false, share_url: shareUrl }, 200);
      }
    }

    if (url.pathname === "/api/peers/join" && request.method === "POST") {
      const meetingId = typeof body?.meeting_id === "string" ? body.meeting_id : "";
      const m = await db
        .prepare("SELECT host_id, waiting_room FROM meetings WHERE org_id = ? AND meeting_id = ?")
        .bind(p.org_id, meetingId)
        .first<{ host_id: string; waiting_room: number }>();
      if (!m) return json({ error: 404 }, 404);
      const now = Math.floor(Date.now() / 1000);
      const autoAdmit = m.waiting_room === 0 || m.host_id === p.user_id ? now : null;
      await db
        .prepare("INSERT OR IGNORE INTO participants (org_id, meeting_id, user_id, admitted_at) VALUES (?, ?, ?, ?)")
        .bind(p.org_id, meetingId, p.user_id, autoAdmit)
        .run();
      await db
        .prepare("UPDATE participants SET left_at = NULL WHERE org_id = ? AND meeting_id = ? AND user_id = ?")
        .bind(p.org_id, meetingId, p.user_id)
        .run();
      return noContent();
    }

    if (url.pathname === "/api/peers/admit" && request.method === "POST") {
      const meetingId = typeof body?.meeting_id === "string" ? body.meeting_id : "";
      const targetUserId = typeof body?.user_id === "string" ? body.user_id : "";
      const m = await db
        .prepare("SELECT host_id FROM meetings WHERE org_id = ? AND meeting_id = ?")
        .bind(p.org_id, meetingId)
        .first<{ host_id: string }>();
      if (!m || m.host_id !== p.user_id) return json({ error: 403 }, 403);
      const now = Math.floor(Date.now() / 1000);
      await db
        .prepare("UPDATE participants SET admitted_at = ? WHERE org_id = ? AND meeting_id = ? AND user_id = ? AND admitted_at IS NULL")
        .bind(now, p.org_id, meetingId, targetUserId)
        .run();
      await db
        .prepare("UPDATE meetings SET roster_revision = roster_revision + 1 WHERE org_id = ? AND meeting_id = ?")
        .bind(p.org_id, meetingId)
        .run();
      await closeOpenBallots(db, p.org_id, meetingId);
      const rev = await db
        .prepare("SELECT roster_revision FROM meetings WHERE org_id = ? AND meeting_id = ?")
        .bind(p.org_id, meetingId)
        .first<{ roster_revision: number }>();
      return json({ roster_revision: rev?.roster_revision ?? 0 });
    }

    if (url.pathname === "/api/peers/leave" && request.method === "POST") {
      const meetingId = typeof body?.meeting_id === "string" ? body.meeting_id : "";
      const now = Math.floor(Date.now() / 1000);
      await db.prepare("UPDATE participants SET left_at = ? WHERE org_id = ? AND meeting_id = ? AND user_id = ?").bind(now, p.org_id, meetingId, p.user_id).run();
      await db.prepare("UPDATE meetings SET roster_revision = roster_revision + 1 WHERE org_id = ? AND meeting_id = ?").bind(p.org_id, meetingId).run();
      await closeOpenBallots(db, p.org_id, meetingId);
      const rev = await db.prepare("SELECT roster_revision FROM meetings WHERE org_id = ? AND meeting_id = ?").bind(p.org_id, meetingId).first<{ roster_revision: number }>();
      return json({ roster_revision: rev?.roster_revision ?? 0 });
    }

    if (url.pathname === "/api/consensus/request" && request.method === "POST") {
      const meetingId = typeof body?.meeting_id === "string" ? body.meeting_id : "";
      const m = await db.prepare("SELECT host_id, roster_revision FROM meetings WHERE org_id = ? AND meeting_id = ?").bind(p.org_id, meetingId).first<{ host_id: string; roster_revision: number }>();
      if (!m || m.host_id !== p.user_id) return json({ error: 403 }, 403);
      await closeOpenBallots(db, p.org_id, meetingId);
      const ballotId = crypto.randomUUID();
      const now = Math.floor(Date.now() / 1000);
      await db.prepare("INSERT INTO ballots (org_id, meeting_id, ballot_id, roster_revision, opened_at) VALUES (?, ?, ?, ?, ?)").bind(p.org_id, meetingId, ballotId, m.roster_revision, now).run();
      await db.prepare("INSERT INTO ballot_voters (org_id, meeting_id, ballot_id, user_id) SELECT org_id, meeting_id, ?, user_id FROM participants WHERE org_id = ? AND meeting_id = ? AND admitted_at IS NOT NULL AND left_at IS NULL").bind(ballotId, p.org_id, meetingId).run();
      return json({ ballot_id: ballotId }, 201);
    }

    if (url.pathname === "/api/consensus/vote" && request.method === "POST") {
      const meetingId = typeof body?.meeting_id === "string" ? body.meeting_id : "";
      const ballotId = typeof body?.ballot_id === "string" ? body.ballot_id : "";
      const approved = Boolean(body?.approved);
      const voter = await db.prepare("SELECT user_id FROM ballot_voters WHERE org_id = ? AND meeting_id = ? AND ballot_id = ? AND user_id = ?").bind(p.org_id, meetingId, ballotId, p.user_id).first();
      if (!voter) return json({ error: 403 }, 403);
      const now = Math.floor(Date.now() / 1000);
      const res = await db.prepare("INSERT OR IGNORE INTO consent_decisions (org_id, meeting_id, ballot_id, user_id, approved, decided_at) VALUES (?, ?, ?, ?, ?, ?)").bind(p.org_id, meetingId, ballotId, p.user_id, approved ? 1 : 0, now).run();
      if (res.meta.changes !== 1) return json({ error: 409 }, 409);
      if (!approved) await closeOpenBallots(db, p.org_id, meetingId);
      return noContent();
    }

    if (url.pathname === "/api/consensus/revoke" && request.method === "POST") {
      const meetingId = typeof body?.meeting_id === "string" ? body.meeting_id : "";
      const ballotId = typeof body?.ballot_id === "string" ? body.ballot_id : "";
      const now = Math.floor(Date.now() / 1000);
      await db.prepare("UPDATE consent_decisions SET revoked_at = ? WHERE org_id = ? AND meeting_id = ? AND ballot_id = ? AND user_id = ?").bind(now, p.org_id, meetingId, ballotId, p.user_id).run();
      await closeOpenBallots(db, p.org_id, meetingId);
      return noContent();
    }

    const statusMatch = url.pathname.match(/^\/api\/meetings\/([^/]+)\/consensus\/status$/);
    if (statusMatch && request.method === "GET") {
      const meetingId = decodeURIComponent(statusMatch[1]);
      const m = await db.prepare("SELECT roster_revision FROM meetings WHERE org_id = ? AND meeting_id = ?").bind(p.org_id, meetingId).first<{ roster_revision: number }>();
      if (!m) return json({ error: 404 }, 404);
      const b = await db.prepare("SELECT ballot_id FROM ballots WHERE org_id = ? AND meeting_id = ? AND closed_at IS NULL").bind(p.org_id, meetingId).first<{ ballot_id: string }>();
      let eligible = 0;
      let approved = 0;
      if (b) {
        const e = await db.prepare("SELECT count(*) as c FROM ballot_voters WHERE org_id = ? AND meeting_id = ? AND ballot_id = ?").bind(p.org_id, meetingId, b.ballot_id).first<{ c: number }>();
        const a = await db.prepare("SELECT count(*) as c FROM consent_decisions WHERE org_id = ? AND meeting_id = ? AND ballot_id = ? AND approved = 1 AND revoked_at IS NULL").bind(p.org_id, meetingId, b.ballot_id).first<{ c: number }>();
        eligible = e?.c ?? 0;
        approved = a?.c ?? 0;
      }
      return json({
        meeting_id: meetingId,
        ballot_id: b?.ballot_id ?? null,
        roster_revision: m.roster_revision,
        eligible_voters: eligible,
        approved_voters: approved,
        unanimous: Boolean(b && eligible > 0 && eligible === approved),
        recording_enabled: true,
      });
    }

    const mediaMatch = url.pathname.match(/^\/api\/meetings\/([^/]+)\/media-token$/);
    if (mediaMatch && request.method === "POST") {
      const meetingId = decodeURIComponent(mediaMatch[1]);
      if (!env.LIVEKIT_URL || !env.LIVEKIT_API_KEY || !env.LIVEKIT_API_SECRET) {
        return json(
          {
            error: "media_unconfigured",
            message:
              "LiveKit SFU is not configured on this Worker yet. Set LIVEKIT_URL, LIVEKIT_API_KEY, and LIVEKIT_API_SECRET to enable live audio/video tracks.",
          },
          503,
        );
      }
      const part = await db
        .prepare("SELECT moderator FROM participants WHERE org_id = ? AND meeting_id = ? AND user_id = ? AND admitted_at IS NOT NULL AND left_at IS NULL")
        .bind(p.org_id, meetingId, p.user_id)
        .first<{ moderator: number }>();
      if (!part) return json({ error: 403 }, 403);
      const token = await signLiveKitJwt(
        env.LIVEKIT_API_KEY,
        env.LIVEKIT_API_SECRET,
        `${p.org_id}:${meetingId}`,
        p.user_id,
        part.moderator === 1,
      );
      return json({ url: env.LIVEKIT_URL, token, expires_in: 600 });
    }

    // Authenticated meeting peers & waitlist for online WebRTC P2P
    const peersMatch = url.pathname.match(/^\/api\/meetings\/([^/]+)\/peers$/);
    if (peersMatch && request.method === "GET") {
      const meetingId = decodeURIComponent(peersMatch[1]);
      const m = await db
        .prepare("SELECT host_id FROM meetings WHERE org_id = ? AND meeting_id = ?")
        .bind(p.org_id, meetingId)
        .first<{ host_id: string }>();
      const admitted = await db
        .prepare(
          `SELECT p.user_id, COALESCE(u.display_name, u.email) as label
           FROM participants p JOIN users u ON p.org_id = u.org_id AND p.user_id = u.user_id
           WHERE p.org_id = ? AND p.meeting_id = ? AND p.admitted_at IS NOT NULL AND p.left_at IS NULL`,
        )
        .bind(p.org_id, meetingId)
        .all<{ user_id: string; label: string }>();
      const waitlist =
        m && m.host_id === p.user_id
          ? (
              await db
                .prepare(
                  `SELECT p.user_id, COALESCE(u.display_name, u.email) as label
                   FROM participants p JOIN users u ON p.org_id = u.org_id AND p.user_id = u.user_id
                   WHERE p.org_id = ? AND p.meeting_id = ? AND p.admitted_at IS NULL AND p.left_at IS NULL`,
                )
                .bind(p.org_id, meetingId)
                .all<{ user_id: string; label: string }>()
            ).results
          : [];
      return json({
        self_id: p.user_id,
        is_host: Boolean(m && m.host_id === p.user_id),
        peers: admitted.results,
        waitlist,
      });
    }

    // Authenticated WebRTC P2P signalling (server derives from_user from session cookie)
    const sigMatch = url.pathname.match(/^\/api\/meetings\/([^/]+)\/signals$/);
    if (sigMatch && request.method === "POST") {
      const meetingId = decodeURIComponent(sigMatch[1]);
      const toUser = typeof body?.to_user === "string" ? body.to_user : "";
      const payload = body?.payload ? JSON.stringify(body.payload) : "";
      if (!toUser || !payload || payload.length > 32768) {
        return json({ error: "Invalid signal payload" }, 400);
      }
      await db
        .prepare("INSERT INTO signals (signal_id, org_id, meeting_id, from_user, to_user, payload, created_at) VALUES (?, ?, ?, ?, ?, ?, ?)")
        .bind(crypto.randomUUID(), p.org_id, meetingId, p.user_id, toUser, payload, Math.floor(Date.now() / 1000))
        .run();
      return noContent();
    }
    if (sigMatch && request.method === "GET") {
      const meetingId = decodeURIComponent(sigMatch[1]);
      const rows = await db
        .prepare("SELECT signal_id, from_user, payload FROM signals WHERE org_id = ? AND meeting_id = ? AND to_user = ? ORDER BY created_at ASC LIMIT 50")
        .bind(p.org_id, meetingId, p.user_id)
        .all<{ signal_id: string; from_user: string; payload: string }>();
      for (const r of rows.results) {
        await db.prepare("DELETE FROM signals WHERE signal_id = ?").bind(r.signal_id).run();
      }
      return json({
        signals: rows.results.map((r) => ({
          from_user: r.from_user,
          payload: JSON.parse(r.payload),
        })),
      });
    }

    // Cloudflare Realtime (Calls) SFU session proxy (Option 1)
    const cfCallsMatch = url.pathname.match(/^\/api\/meetings\/([^/]+)\/cf-calls\/new$/);
    if (cfCallsMatch && request.method === "POST") {
      if (!env.CF_CALLS_APP_ID || !env.CF_CALLS_APP_SECRET) {
        return json({ error: "cf_calls_unconfigured" }, 503);
      }
      const upstream = await fetch(
        `https://rtc.live.cloudflare.com/v1/apps/${env.CF_CALLS_APP_ID}/sessions/new`,
        {
          method: "POST",
          headers: {
            Authorization: `Bearer ${env.CF_CALLS_APP_SECRET}`,
            "Content-Type": "application/json",
          },
          body: JSON.stringify(body ?? {}),
        },
      );
      const data = await upstream.json().catch(() => ({ error: "upstream_error" }));
      return json(data, upstream.status);
    }

    return json({ error: 404 }, 404);
  },
};
