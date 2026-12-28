/**
 * Typed same-origin cookie API client for Sovereign Meet.
 * Uses Secure, HttpOnly, SameSite=Strict __Host-meet cookies and X-Meet-CSRF: 1.
 * Never stores bearer tokens in localStorage or sessionStorage.
 */

export interface Profile {
  user_id: string;
  email?: string;
  display_name?: string | null;
  org_name?: string;
  administrator: boolean;
}

export interface ConsentStatus {
  meeting_id: string;
  ballot_id: string | null;
  roster_revision: number;
  eligible_voters: number;
  approved_voters: number;
  unanimous: boolean;
  recording_enabled: boolean;
}

export interface MediaTokenResponse {
  url: string;
  token: string;
  expires_in: number;
}

export class ApiError extends Error {
  constructor(
    public readonly status: number,
    message: string,
  ) {
    super(message);
  }
}

async function request<T>(
  method: "GET" | "POST",
  path: string,
  body?: unknown,
): Promise<T> {
  const headers: Record<string, string> = {};
  if (method === "POST") {
    headers["Content-Type"] = "application/json";
    headers["X-Meet-CSRF"] = "1";
  }
  const res = await fetch(path, {
    method,
    credentials: "same-origin",
    headers,
    body: method === "POST" ? JSON.stringify(body ?? {}) : undefined,
  });
  if (!res.ok) {
    let msg = `Request failed (${res.status})`;
    try {
      const data = (await res.json()) as { error?: string; message?: string };
      if (typeof data.message === "string" && data.message) msg = data.message;
      else if (typeof data.error === "string" && data.error) msg = data.error;
    } catch {
      // Non-JSON error body
    }
    throw new ApiError(res.status, msg);
  }
  if (res.status === 204) {
    return undefined as T;
  }
  return (await res.json()) as T;
}

export interface ScheduledMeeting {
  meeting_id: string;
  title: string;
  scheduled_for: string | null;
  is_public: boolean;
  waiting_room: boolean;
  share_url: string;
}

export const api = {
  me: () => request<Profile>("GET", "/api/auth/me"),
  bootstrapOrg: (org_name: string, email: string, password: string) =>
    request<{
      org_id: string;
      user_id: string;
      verification_required: boolean;
      email_dispatched: boolean;
    }>("POST", "/api/auth/bootstrap-org", {
      org_name,
      email,
      password,
    }),
  issueInvite: (email: string) =>
    request<{ invite_token: string; expires_in: number }>(
      "POST",
      "/api/auth/invites",
      { email },
    ),
  login: (email: string, password: string) =>
    request<void>("POST", "/api/auth/login", { email, password }),
  register: (invite_token: string, email: string, password: string) =>
    request<{ verification_required: boolean; email_dispatched: boolean }>(
      "POST",
      "/api/auth/register",
      {
        invite_token,
        email,
        password,
      },
    ),
  verify: (email: string, code: string) =>
    request<void>("POST", "/api/auth/verify", { email, code }),
  logout: () => request<void>("POST", "/api/auth/logout"),
  updateProfile: (display_name: string) =>
    request<void>("POST", "/api/peers/profile", { display_name }),
  listMeetings: () => request<{ meetings: ScheduledMeeting[] }>("GET", "/api/meetings"),
  createMeeting: (opts: {
    title?: string;
    scheduled_for?: string;
    is_public?: boolean;
    waiting_room?: boolean;
  } = {}) =>
    request<ScheduledMeeting>("POST", "/api/meetings", opts),
  meetingInfo: (meeting_id: string) =>
    request<{ meeting_id: string; is_public: boolean }>(
      "GET",
      `/api/meetings/${encodeURIComponent(meeting_id)}/info`,
    ),
  guestJoin: (meeting_id: string, display_name: string) =>
    request<void>(
      "POST",
      `/api/meetings/${encodeURIComponent(meeting_id)}/guest-join`,
      { display_name },
    ),
  inviteToMeetingEmail: (meeting_id: string, email: string) =>
    request<{ sent: boolean; share_url: string }>(
      "POST",
      `/api/meetings/${encodeURIComponent(meeting_id)}/invite-email`,
      { email },
    ),
  joinMeeting: (meeting_id: string) =>
    request<void>("POST", "/api/peers/join", { meeting_id }),
  admitPeer: (meeting_id: string, user_id: string) =>
    request<{ roster_revision: number }>("POST", "/api/peers/admit", {
      meeting_id,
      user_id,
    }),
  leaveMeeting: (meeting_id: string) =>
    request<{ roster_revision: number }>("POST", "/api/peers/leave", {
      meeting_id,
    }),
  requestConsent: (meeting_id: string) =>
    request<{ ballot_id: string }>("POST", "/api/consensus/request", {
      meeting_id,
    }),
  voteConsent: (meeting_id: string, ballot_id: string, approved: boolean) =>
    request<void>("POST", "/api/consensus/vote", {
      meeting_id,
      ballot_id,
      approved,
    }),
  revokeConsent: (meeting_id: string, ballot_id: string) =>
    request<void>("POST", "/api/consensus/revoke", { meeting_id, ballot_id }),
  consentStatus: (meeting_id: string) =>
    request<ConsentStatus>(
      "GET",
      `/api/meetings/${encodeURIComponent(meeting_id)}/consensus/status`,
    ),
  requestMediaToken: (meeting_id: string) =>
    request<MediaTokenResponse>(
      "POST",
      `/api/meetings/${encodeURIComponent(meeting_id)}/media-token`,
    ),
  meetingPeers: (meeting_id: string) =>
    request<{
      self_id: string;
      is_host?: boolean;
      peers: Array<{ user_id: string; label: string }>;
      waitlist?: Array<{ user_id: string; label: string }>;
    }>("GET", `/api/meetings/${encodeURIComponent(meeting_id)}/peers`),
  sendSignal: (meeting_id: string, to_user: string, payload: unknown) =>
    request<void>(
      "POST",
      `/api/meetings/${encodeURIComponent(meeting_id)}/signals`,
      { to_user, payload },
    ),
  pollSignals: (meeting_id: string) =>
    request<{ signals: Array<{ from_user: string; payload: unknown }> }>(
      "GET",
      `/api/meetings/${encodeURIComponent(meeting_id)}/signals`,
    ),
};
