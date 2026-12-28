interface Env {
  ASSETS: { fetch(request: Request): Promise<Response> };
  BACKEND_ORIGIN?: string;
}

export default {
  async fetch(request: Request, env: Env): Promise<Response> {
    const url = new URL(request.url);
    if (url.pathname.startsWith("/api/")) {
      if (!env.BACKEND_ORIGIN) {
        return new Response(
          JSON.stringify({
            error: "backend_unconfigured",
            message:
              "Configure BACKEND_ORIGIN on the sovereign-meet Worker to connect your self-hosted Sovereign Meet API.",
          }),
          {
            status: 503,
            headers: {
              "content-type": "application/json",
              "cache-control": "no-store",
            },
          },
        );
      }
      const upstream = new URL(url.pathname + url.search, env.BACKEND_ORIGIN);
      const headers = new Headers(request.headers);
      headers.delete("x-forwarded-for");
      headers.delete("x-forwarded-host");
      return fetch(
        new Request(upstream.toString(), {
          method: request.method,
          headers,
          body:
            request.method === "GET" || request.method === "HEAD"
              ? undefined
              : request.body,
          redirect: "manual",
        }),
      );
    }
    return env.ASSETS.fetch(request);
  },
};
