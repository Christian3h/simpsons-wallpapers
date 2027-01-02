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

interface UserProfile {
  id: string;
  displayName: string;
}

interface WallpaperRatingRow {
  wallpaper_id: string;
  user_id: string;
  display_name: string;
  score: number | null;
  banned: number;
}

interface WallpaperRating {
  user_id: string;
  display_name: string;
  score: number | null;
  banned: boolean;
}

interface UserOverrideRow {
  user_id: string;
  custom_r2_key: string | null;
  wallpaper_id: string | null;
  overlay_r2_key: string | null;
  overlay_text: string | null;
  position: string;
  size: string;
  starts_at: number | null;
  ends_at: number | null;
  active: number;
  last_shown_at: number | null;
  updated_at: number;
}

type OptionalEnv = Env & {
  API_TOKEN?: string;
  ADMIN_PIN?: string;
};

const DEFAULT_USER: UserProfile = { id: "default", displayName: "General" };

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

function parseUser(raw: string | null | undefined): UserProfile {
  if (typeof raw !== "string") return DEFAULT_USER;
  // Strip control chars, collapse whitespace, cap length to 40 chars
  const cleaned = raw.replace(/[\u0000-\u001F\u007F]/g, "").trim().replace(/\s+/g, " ").slice(0, 40);
  if (!cleaned) return DEFAULT_USER;
  return {
    id: cleaned.toLowerCase(),
    displayName: cleaned,
  };
}

function ensureUserStmt(db: D1Database, user: UserProfile): D1PreparedStatement {
  return db
    .prepare(`INSERT OR IGNORE INTO users (id, display_name) VALUES (?, ?)`)
    .bind(user.id, user.displayName);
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

function customUrl(key: string | null): string | null {
  if (!key) return null;
  return `/api/custom/${encodeURIComponent(key)}`;
}

async function getActiveOverride(db: D1Database, userId: string, now: number): Promise<UserOverrideRow | null> {
  const row = await db
    .prepare(
      `SELECT * FROM user_overrides
       WHERE user_id = ?
         AND active = 1
         AND (starts_at IS NULL OR starts_at <= ?)
         AND (ends_at IS NULL OR ends_at >= ?)`,
    )
    .bind(userId, now, now)
    .first<UserOverrideRow>();
  return row ?? null;
}

function formatOverride(row: UserOverrideRow | null) {
  if (!row) return null;
  return {
    user_id: row.user_id,
    custom_r2_key: row.custom_r2_key,
    custom_url: customUrl(row.custom_r2_key),
    wallpaper_id: row.wallpaper_id,
    overlay_r2_key: row.overlay_r2_key,
    overlay_url: customUrl(row.overlay_r2_key),
    text: row.overlay_text,
    position: row.position,
    size: row.size,
    starts_at: row.starts_at,
    ends_at: row.ends_at,
    active: row.active === 1,
    last_shown_at: row.last_shown_at ?? null,
  };
}
function withImageUrl(row: WallpaperRow, user: UserProfile, ratings: WallpaperRating[] = []) {
  return {
    ...row,
    banned: row.banned === 1,
    user: user.id,
    display_name: user.displayName,
    ratings,
    image_url: `/api/img/${encodeURIComponent(row.id)}`,
  };
}

async function fetchRatingsByWallpaper(
  db: D1Database,
  wallpaperIds: string[],
): Promise<Map<string, WallpaperRating[]>> {
  const map = new Map<string, WallpaperRating[]>();
  if (wallpaperIds.length === 0) return map;

  // D1 caps bound parameters per statement at 100; chunk safely at 80
  for (let i = 0; i < wallpaperIds.length; i += 80) {
    const chunk = wallpaperIds.slice(i, i + 80);
    const placeholders = chunk.map(() => "?").join(",");
    const res = await db
      .prepare(
        `SELECT uw.wallpaper_id, uw.user_id, u.display_name, uw.score, uw.banned
         FROM user_wallpapers uw
         JOIN users u ON u.id = uw.user_id
         WHERE uw.wallpaper_id IN (${placeholders})
           AND (uw.score IS NOT NULL OR uw.banned = 1)
         ORDER BY u.display_name COLLATE NOCASE ASC`,
      )
      .bind(...chunk)
      .all<WallpaperRatingRow>();

    for (const r of res.results) {
      const list = map.get(r.wallpaper_id) ?? [];
      list.push({
        user_id: r.user_id,
        display_name: r.display_name,
        score: r.score,
        banned: r.banned === 1,
      });
      map.set(r.wallpaper_id, list);
    }
  }
  return map;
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
      if (path === "/api/users" && request.method === "GET") {
        const res = await env.DB.prepare(
          `SELECT
             u.id,
             u.display_name,
             COALESCE(SUM(CASE WHEN uw.banned = 0 AND uw.score IS NOT NULL THEN 1 ELSE 0 END), 0) AS rated,
             COALESCE(SUM(CASE WHEN uw.banned = 1 THEN 1 ELSE 0 END), 0) AS banned,
             COALESCE(SUM(uw.shown_count), 0) AS shown,
             ROUND(AVG(CASE WHEN uw.banned = 0 AND uw.score IS NOT NULL THEN uw.score END), 2) AS avg_score
           FROM users u
           LEFT JOIN user_wallpapers uw ON uw.user_id = u.id
           GROUP BY u.id, u.display_name
           ORDER BY u.display_name COLLATE NOCASE ASC`,
        ).all();
        return json({ users: res.results });
      }

      if (path === "/api/stats" && request.method === "GET") {
        const user = parseUser(url.searchParams.get("user"));
        const stats = await env.DB.prepare(
          `SELECT
             COUNT(*) AS total,
             COALESCE(SUM(CASE WHEN COALESCE(uw.banned, 0) = 1 THEN 1 ELSE 0 END), 0) AS banned,
             COALESCE(SUM(CASE WHEN COALESCE(uw.banned, 0) = 0 AND uw.score IS NOT NULL THEN 1 ELSE 0 END), 0) AS rated,
             COALESCE(SUM(CASE WHEN COALESCE(uw.banned, 0) = 0 AND uw.score IS NULL THEN 1 ELSE 0 END), 0) AS unrated,
             ROUND(AVG(CASE WHEN COALESCE(uw.banned, 0) = 0 AND uw.score IS NOT NULL THEN uw.score END), 2) AS avg_score
           FROM wallpapers w
           LEFT JOIN user_wallpapers uw ON uw.wallpaper_id = w.id AND uw.user_id = ?`,
        )
          .bind(user.id)
          .first();
        return json({
          ...(stats ?? { total: 0, banned: 0, rated: 0, unrated: 0, avg_score: null }),
          user: user.id,
          display_name: user.displayName,
        });
      }

      if (path === "/api/next" && request.method === "GET") {
        const user = parseUser(url.searchParams.get("user"));
        const excludeRecent = Math.max(0, Math.min(200, Number(url.searchParams.get("exclude_recent") ?? "30") || 30));
        const category = url.searchParams.get("category");
        const extraParams: (string | number)[] = [];
        let catClause = "";
        if (category === "landscape" || category === "square") {
          catClause = "AND w.category = ?";
          extraParams.push(category);
        }

        const recentRes = await env.DB.prepare(
          `SELECT uw.wallpaper_id AS id
           FROM user_wallpapers uw
           JOIN wallpapers w ON w.id = uw.wallpaper_id
           WHERE uw.user_id = ?
             AND uw.banned = 0
             AND uw.last_shown_at IS NOT NULL
             ${catClause}
           ORDER BY uw.last_shown_at DESC
           LIMIT ?`,
        )
          .bind(user.id, ...extraParams, excludeRecent)
          .all<{ id: string }>();

        const recentIds = new Set(recentRes.results.map((r) => r.id));

        const allRes = await env.DB.prepare(
          `SELECT
             w.id, w.r2_key, w.category, w.orig_w, w.orig_h, w.enh_w, w.enh_h, w.aspect, w.frame_mode,
             uw.score AS score,
             COALESCE(uw.banned, 0) AS banned,
             uw.last_shown_at AS last_shown_at,
             COALESCE(uw.shown_count, 0) AS shown_count,
             COALESCE(uw.updated_at, w.updated_at) AS updated_at
           FROM wallpapers w
           LEFT JOIN user_wallpapers uw ON uw.wallpaper_id = w.id AND uw.user_id = ?
           WHERE COALESCE(uw.banned, 0) = 0 ${catClause}`,
        )
          .bind(user.id, ...extraParams)
          .all<WallpaperRow>();

        if (allRes.results.length === 0) {
          return json({ error: "no_eligible_wallpapers" }, 404);
        }

        const eligible = allRes.results.filter((r) => !recentIds.has(r.id));
        const pool = eligible.length > 0 ? eligible : allRes.results;
        const chosen = pickWeighted(pool);

        const now = Math.floor(Date.now() / 1000);
        const activeOverride = await getActiveOverride(env.DB, user.id, now);
        const ratingsMap = await fetchRatingsByWallpaper(env.DB, [chosen.id]);

        ctx.waitUntil(
          env.DB.batch([
            ensureUserStmt(env.DB, user),
            env.DB.prepare(
              `INSERT INTO user_wallpapers (user_id, wallpaper_id, last_shown_at, shown_count, updated_at)
               VALUES (?, ?, ?, 1, ?)
               ON CONFLICT(user_id, wallpaper_id) DO UPDATE SET
                 last_shown_at = excluded.last_shown_at,
                 shown_count = user_wallpapers.shown_count + 1,
                 updated_at = excluded.updated_at`,
            ).bind(user.id, chosen.id, now, now),
          ]),
        );

        const basePayload = withImageUrl(
          { ...chosen, last_shown_at: now, shown_count: chosen.shown_count + 1 },
          user,
          ratingsMap.get(chosen.id) ?? [],
        );

        let overridePayload: Record<string, unknown> | null = null;
        if (activeOverride) {
          let overrideImageUrl = basePayload.image_url;
          if (activeOverride.custom_r2_key) {
            overrideImageUrl = customUrl(activeOverride.custom_r2_key)!;
          } else if (activeOverride.wallpaper_id) {
            overrideImageUrl = `/api/img/${encodeURIComponent(activeOverride.wallpaper_id)}`;
          }
          basePayload.image_url = overrideImageUrl;
          overridePayload = {
            text: activeOverride.overlay_text,
            overlay_url: customUrl(activeOverride.overlay_r2_key),
            position: activeOverride.position,
            size: activeOverride.size,
            has_custom_image: Boolean(activeOverride.custom_r2_key || activeOverride.wallpaper_id),
          };
          ctx.waitUntil(
            env.DB.prepare(`UPDATE user_overrides SET last_shown_at = ? WHERE user_id = ?`).bind(now, user.id).run(),
          );
        }

        return json({ ...basePayload, override: overridePayload });
      }

      if (path === "/api/rate" && request.method === "POST") {
        const body = await request.json<{ id?: string; score?: number | null; user?: string }>();
        if (!body.id || typeof body.id !== "string") {
          return json({ error: "invalid_id" }, 400);
        }
        const score = body.score === undefined ? null : body.score;
        if (score !== null && (!Number.isInteger(score) || score < 1 || score > 5)) {
          return json({ error: "invalid_score" }, 400);
        }
        const exists = await env.DB.prepare(`SELECT id FROM wallpapers WHERE id = ?`).bind(body.id).first();
        if (!exists) return json({ error: "not_found" }, 404);

        const user = parseUser(body.user ?? url.searchParams.get("user"));
        const now = Math.floor(Date.now() / 1000);
        await env.DB.batch([
          ensureUserStmt(env.DB, user),
          env.DB.prepare(
            `INSERT INTO user_wallpapers (user_id, wallpaper_id, score, updated_at)
             VALUES (?, ?, ?, ?)
             ON CONFLICT(user_id, wallpaper_id) DO UPDATE SET
               score = excluded.score,
               updated_at = excluded.updated_at`,
          ).bind(user.id, body.id, score, now),
        ]);
        return json({ ok: true, id: body.id, user: user.id, display_name: user.displayName, score });
      }

      if (path === "/api/ban" && request.method === "POST") {
        const body = await request.json<{ id?: string; banned?: boolean; user?: string }>();
        if (!body.id || typeof body.id !== "string" || typeof body.banned !== "boolean") {
          return json({ error: "invalid_payload" }, 400);
        }
        const exists = await env.DB.prepare(`SELECT id FROM wallpapers WHERE id = ?`).bind(body.id).first();
        if (!exists) return json({ error: "not_found" }, 404);

        const user = parseUser(body.user ?? url.searchParams.get("user"));
        const now = Math.floor(Date.now() / 1000);
        const bannedInt = body.banned ? 1 : 0;
        await env.DB.batch([
          ensureUserStmt(env.DB, user),
          env.DB.prepare(
            `INSERT INTO user_wallpapers (user_id, wallpaper_id, banned, updated_at)
             VALUES (?, ?, ?, ?)
             ON CONFLICT(user_id, wallpaper_id) DO UPDATE SET
               banned = excluded.banned,
               updated_at = excluded.updated_at`,
          ).bind(user.id, body.id, bannedInt, now),
        ]);
        return json({ ok: true, id: body.id, user: user.id, display_name: user.displayName, banned: body.banned });
      }

      if (path === "/api/wallpapers" && request.method === "GET") {
        const user = parseUser(url.searchParams.get("user"));
        const filter = url.searchParams.get("filter") ?? "all";
        const limit = Math.max(1, Math.min(120, Number(url.searchParams.get("limit") ?? "48") || 48));
        const offset = Math.max(0, Number(url.searchParams.get("offset") ?? "0") || 0);

        let where = "";
        if (filter === "rated") where = "WHERE COALESCE(uw.banned, 0) = 0 AND uw.score IS NOT NULL";
        else if (filter === "unrated") where = "WHERE COALESCE(uw.banned, 0) = 0 AND uw.score IS NULL";
        else if (filter === "banned") where = "WHERE COALESCE(uw.banned, 0) = 1";
        else if (filter === "favorites") where = "WHERE COALESCE(uw.banned, 0) = 0 AND uw.score >= 4";
        else if (filter === "any_rated") {
          where = "WHERE EXISTS (SELECT 1 FROM user_wallpapers x WHERE x.wallpaper_id = w.id AND (x.score IS NOT NULL OR x.banned = 1))";
        }

        const res = await env.DB.prepare(
          `SELECT
             w.id, w.r2_key, w.category, w.orig_w, w.orig_h, w.enh_w, w.enh_h, w.aspect, w.frame_mode,
             uw.score AS score,
             COALESCE(uw.banned, 0) AS banned,
             uw.last_shown_at AS last_shown_at,
             COALESCE(uw.shown_count, 0) AS shown_count,
             COALESCE(uw.updated_at, w.updated_at) AS updated_at
           FROM wallpapers w
           LEFT JOIN user_wallpapers uw ON uw.wallpaper_id = w.id AND uw.user_id = ?
           ${where}
           ORDER BY COALESCE(uw.score, 0) DESC, uw.last_shown_at DESC, w.id DESC
           LIMIT ? OFFSET ?`,
        )
          .bind(user.id, limit, offset)
          .all<WallpaperRow>();

        const ratingsMap = await fetchRatingsByWallpaper(
          env.DB,
          res.results.map((r) => r.id),
        );

        return json({
          user: user.id,
          display_name: user.displayName,
          filter,
          limit,
          offset,
          items: res.results.map((r) => withImageUrl(r, user, ratingsMap.get(r.id) ?? [])),
        });
      }

      if (path === "/api/pin" && request.method === "POST") {
        const body = await request.json<{ pin?: string }>();
        const expected = env.ADMIN_PIN || "1234";
        const ok = typeof body.pin === "string" && timingSafeEqual(body.pin.trim(), expected);
        return json({ ok }, ok ? 200 : 403);
      }

      if (path === "/api/upload" && request.method === "POST") {
        const contentType = (request.headers.get("content-type") ?? "image/png").split(";")[0].trim().toLowerCase();
        const extMap: Record<string, string> = {
          "image/png": "png",
          "image/jpeg": "jpg",
          "image/jpg": "jpg",
          "image/webp": "webp",
        };
        const ext = extMap[contentType];
        if (!ext) {
          return json({ error: "unsupported_media_type" }, 400);
        }
        const key = `custom/${crypto.randomUUID()}.${ext}`;
        await env.IMAGES.put(key, request.body, {
          httpMetadata: { contentType },
        });
        return json({ ok: true, r2_key: key, url: customUrl(key) });
      }

      if (path.startsWith("/api/custom/") && request.method === "GET") {
        const key = decodeURIComponent(path.slice("/api/custom/".length));
        if (!key.startsWith("custom/") || key.includes("..")) {
          return json({ error: "invalid_key" }, 400);
        }
        const obj = await env.IMAGES.get(key);
        if (!obj) return json({ error: "not_found" }, 404);
        const headers = new Headers();
        obj.writeHttpMetadata(headers);
        headers.set("etag", obj.httpEtag);
        headers.set("cache-control", "public, max-age=31536000, immutable");
        return new Response(obj.body, { headers });
      }

      if (path === "/api/override" && request.method === "GET") {
        const user = parseUser(url.searchParams.get("user"));
        const row = await env.DB.prepare(`SELECT * FROM user_overrides WHERE user_id = ?`)
          .bind(user.id)
          .first<UserOverrideRow>();
        return json({ user: user.id, display_name: user.displayName, override: formatOverride(row ?? null) });
      }

      if (path === "/api/override" && request.method === "POST") {
        const body = await request.json<{
          user?: string;
          custom_r2_key?: string | null;
          wallpaper_id?: string | null;
          overlay_r2_key?: string | null;
          text?: string | null;
          position?: string;
          size?: string;
          starts_at?: number | null;
          ends_at?: number | null;
          active?: boolean;
        }>();
        const user = parseUser(body.user ?? url.searchParams.get("user"));
        const pos = ["top-left", "top-right", "bottom-left", "bottom-right"].includes(body.position ?? "")
          ? body.position!
          : "bottom-right";
        const size = ["small", "medium", "large"].includes(body.size ?? "") ? body.size! : "medium";
        const text = typeof body.text === "string" ? body.text.trim().slice(0, 120) || null : null;
        const active = body.active === false ? 0 : 1;
        const now = Math.floor(Date.now() / 1000);

        await env.DB.batch([
          ensureUserStmt(env.DB, user),
          env.DB.prepare(
            `INSERT INTO user_overrides (user_id, custom_r2_key, wallpaper_id, overlay_r2_key, overlay_text, position, size, starts_at, ends_at, active, updated_at)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
             ON CONFLICT(user_id) DO UPDATE SET
               custom_r2_key = excluded.custom_r2_key,
               wallpaper_id = excluded.wallpaper_id,
               overlay_r2_key = excluded.overlay_r2_key,
               overlay_text = excluded.overlay_text,
               position = excluded.position,
               size = excluded.size,
               starts_at = excluded.starts_at,
               ends_at = excluded.ends_at,
               active = excluded.active,
               updated_at = excluded.updated_at`,
          ).bind(
            user.id,
            body.custom_r2_key ?? null,
            body.wallpaper_id ?? null,
            body.overlay_r2_key ?? null,
            text,
            pos,
            size,
            body.starts_at ?? null,
            body.ends_at ?? null,
            active,
            now,
          ),
        ]);
        return json({ ok: true, user: user.id, display_name: user.displayName });
      }

      if (path === "/api/override" && request.method === "DELETE") {
        const user = parseUser(url.searchParams.get("user"));
        await env.DB.prepare(`DELETE FROM user_overrides WHERE user_id = ?`).bind(user.id).run();
        return json({ ok: true, user: user.id });
      }

      if (path.startsWith("/api/img/") && request.method === "GET") {
        const id = decodeURIComponent(path.slice("/api/img/".length));
        if (!id || id.includes("..") || id.includes("/")) {
          return json({ error: "invalid_id" }, 400);
        }
        const row = await env.DB.prepare(`SELECT r2_key FROM wallpapers WHERE id = ?`)
          .bind(id)
          .first<{ r2_key: string }>();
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
