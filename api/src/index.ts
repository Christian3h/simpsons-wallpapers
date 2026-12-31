export interface WallpaperRow {
  id: string;
  r2_key: string;
  category: "landscape" | "square";
  orig_w: number;
  orig_h: number;
  enh_w: number;
  enh_h: number;
  aspect: number;
  score: number | null;
  banned: number;
  frame_mode: string;
  last_shown_at: number | null;
  shown_count: number;
  updated_at: number;
}

type OptionalEnv = Env & {
  API_TOKEN?: string;
};

const WEIGHT_BY_SCORE: Record<string, number> = {
  "1": 1,
  "2": 2,
  null: 3,
  "3": 4,
  "4": 6,
  "5": 10,
};

function json(data: unknown, status = 200): Response {
  return new Response(JSON.stringify(data), {
    status,
    headers: {
      "content-type": "application/json; charset=utf-8",
      "cache-control": "no-store",
    },
  });
}

function timingSafeEqual(a: string, b: string): boolean {
  const enc = new TextEncoder();
  const ab = enc.encode(a);
  const bb = enc.encode(b);
  if (ab.length !== bb.length) return false;
  let diff = 0;
  for (let i = 0; i < ab.length; i++) {
    diff |= ab[i] ^ bb[i];
  }
  return diff === 0;
}

function isAuthorized(request: Request, env: OptionalEnv): boolean {
  if (!env.API_TOKEN) return true;
  const auth = request.headers.get("authorization") ?? "";
  const expected = `Bearer ${env.API_TOKEN}`;
  return timingSafeEqual(auth, expected);
}

function pickWeighted(rows: WallpaperRow[]): WallpaperRow {
  let total = 0;
  const weights = rows.map((r) => {
    const key = r.score === null ? "null" : String(r.score);
    const w = WEIGHT_BY_SCORE[key] ?? 3;
    total += w;
    return w;
  });
  const randBytes = new Uint32Array(1);
  crypto.getRandomValues(randBytes);
  let target = (randBytes[0] / 0xffffffff) * total;
  for (let i = 0; i < rows.length; i++) {
    target -= weights[i];
    if (target <= 0) return rows[i];
  }
  return rows[rows.length - 1];
}

function withImageUrl(row: WallpaperRow) {
  return {
    ...row,
    banned: row.banned === 1,
    image_url: `/api/img/${encodeURIComponent(row.id)}`,
  };
}

export default {
  async fetch(request: Request, env: OptionalEnv, ctx: ExecutionContext): Promise<Response> {
    const url = new URL(request.url);
    const path = url.pathname;

    if (!path.startsWith("/api/")) {
      return env.ASSETS.fetch(request);
    }

    if (path === "/api/health" && request.method === "GET") {
      return json({ ok: true, service: "simpsons-wallpapers-api" });
    }

    if (!path.startsWith("/api/img/") && !isAuthorized(request, env)) {
      return json({ error: "unauthorized" }, 401);
    }

    try {
      if (path === "/api/stats" && request.method === "GET") {
        const stats = await env.DB.prepare(
          `SELECT
             COUNT(*) AS total,
             SUM(CASE WHEN banned = 1 THEN 1 ELSE 0 END) AS banned,
             SUM(CASE WHEN banned = 0 AND score IS NOT NULL THEN 1 ELSE 0 END) AS rated,
             SUM(CASE WHEN banned = 0 AND score IS NULL THEN 1 ELSE 0 END) AS unrated,
             ROUND(AVG(CASE WHEN banned = 0 AND score IS NOT NULL THEN score END), 2) AS avg_score
           FROM wallpapers`
        ).first();
        return json(stats ?? { total: 0, banned: 0, rated: 0, unrated: 0, avg_score: null });
      }

      if (path === "/api/next" && request.method === "GET") {
        const excludeRecent = Math.max(0, Math.min(200, Number(url.searchParams.get("exclude_recent") ?? "30") || 30));
        const category = url.searchParams.get("category");
        const params: (string | number)[] = [];
        let catClause = "";
        if (category === "landscape" || category === "square") {
          catClause = "AND category = ?";
          params.push(category);
        }

        const recentRes = await env.DB.prepare(
          `SELECT id FROM wallpapers WHERE banned = 0 AND last_shown_at IS NOT NULL ${catClause} ORDER BY last_shown_at DESC LIMIT ?`
        ).bind(...params, excludeRecent).all<{ id: string }>();

        const recentIds = new Set(recentRes.results.map((r) => r.id));

        const allRes = await env.DB.prepare(
          `SELECT * FROM wallpapers WHERE banned = 0 ${catClause}`
        ).bind(...params).all<WallpaperRow>();

        if (allRes.results.length === 0) {
          return json({ error: "no_eligible_wallpapers" }, 404);
        }

        const eligible = allRes.results.filter((r) => !recentIds.has(r.id));
        const pool = eligible.length > 0 ? eligible : allRes.results;
        const chosen = pickWeighted(pool);

        const now = Math.floor(Date.now() / 1000);
        ctx.waitUntil(
          env.DB.prepare(
            `UPDATE wallpapers SET last_shown_at = ?, shown_count = shown_count + 1, updated_at = ? WHERE id = ?`
          ).bind(now, now, chosen.id).run()
        );

        return json(withImageUrl({ ...chosen, last_shown_at: now, shown_count: chosen.shown_count + 1 }));
      }

      if (path === "/api/rate" && request.method === "POST") {
        const body = await request.json<{ id?: string; score?: number | null }>();
        if (!body.id || typeof body.id !== "string") {
          return json({ error: "invalid_id" }, 400);
        }
        const score = body.score === undefined ? null : body.score;
        if (score !== null && (!Number.isInteger(score) || score < 1 || score > 5)) {
          return json({ error: "invalid_score" }, 400);
        }
        const now = Math.floor(Date.now() / 1000);
        const res = await env.DB.prepare(
          `UPDATE wallpapers SET score = ?, updated_at = ? WHERE id = ?`
        ).bind(score, now, body.id).run();
        if (res.meta.changes === 0) return json({ error: "not_found" }, 404);
        return json({ ok: true, id: body.id, score });
      }

      if (path === "/api/ban" && request.method === "POST") {
        const body = await request.json<{ id?: string; banned?: boolean }>();
        if (!body.id || typeof body.id !== "string" || typeof body.banned !== "boolean") {
          return json({ error: "invalid_payload" }, 400);
        }
        const now = Math.floor(Date.now() / 1000);
        const bannedInt = body.banned ? 1 : 0;
        const res = await env.DB.prepare(
          `UPDATE wallpapers SET banned = ?, updated_at = ? WHERE id = ?`
        ).bind(bannedInt, now, body.id).run();
        if (res.meta.changes === 0) return json({ error: "not_found" }, 404);
        return json({ ok: true, id: body.id, banned: body.banned });
      }

      if (path === "/api/wallpapers" && request.method === "GET") {
        const filter = url.searchParams.get("filter") ?? "all";
        const limit = Math.max(1, Math.min(120, Number(url.searchParams.get("limit") ?? "48") || 48));
        const offset = Math.max(0, Number(url.searchParams.get("offset") ?? "0") || 0);

        let where = "";
        if (filter === "rated") where = "WHERE banned = 0 AND score IS NOT NULL";
        else if (filter === "unrated") where = "WHERE banned = 0 AND score IS NULL";
        else if (filter === "banned") where = "WHERE banned = 1";
        else if (filter === "favorites") where = "WHERE banned = 0 AND score >= 4";

        const res = await env.DB.prepare(
          `SELECT * FROM wallpapers ${where} ORDER BY COALESCE(score, 0) DESC, last_shown_at DESC, id DESC LIMIT ? OFFSET ?`
        ).bind(limit, offset).all<WallpaperRow>();

        return json({
          filter,
          limit,
          offset,
          items: res.results.map(withImageUrl),
        });
      }

      if (path.startsWith("/api/img/") && request.method === "GET") {
        const id = decodeURIComponent(path.slice("/api/img/".length));
        if (!id || id.includes("..") || id.includes("/")) {
          return json({ error: "invalid_id" }, 400);
        }
        const row = await env.DB.prepare(
          `SELECT r2_key FROM wallpapers WHERE id = ?`
        ).bind(id).first<{ r2_key: string }>();
        if (!row) return json({ error: "not_found" }, 404);

        const obj = await env.IMAGES.get(row.r2_key);
        if (!obj) return json({ error: "image_not_found" }, 404);

        const headers = new Headers();
        obj.writeHttpMetadata(headers);
        headers.set("etag", obj.httpEtag);
        headers.set("content-type", "image/webp");
        headers.set("cache-control", "public, max-age=31536000, immutable");
        return new Response(obj.body, { headers });
      }

      return json({ error: "not_found" }, 404);
    } catch (err) {
      console.error(JSON.stringify({ event: "api_error", path, message: err instanceof Error ? err.message : String(err) }));
      return json({ error: "internal_error" }, 500);
    }
  },
} satisfies ExportedHandler<OptionalEnv>;
