interface AssetsBinding {
  fetch(request: Request | string): Promise<Response>;
}

interface Env {
  ASSETS: AssetsBinding;
}

interface GitHubAsset {
  name?: string;
  size?: number;
  state?: string;
  browser_download_url?: string;
}

interface GitHubRelease {
  tag_name?: string;
  draft?: boolean;
  published_at?: string;
  assets?: GitHubAsset[];
}

interface ReleaseAssetInfo {
  name: string;
  size: number;
  url: string;
  upstreamUrl: string;
}

interface ResolvedRelease {
  available: boolean;
  version: string;
  publishedAt: string;
  exe: ReleaseAssetInfo | null;
  msi: ReleaseAssetInfo | null;
  checksums: ReleaseAssetInfo | null;
}

const REPO = "sumitttt4/openskydive";
const API_BASE = `https://api.github.com/repos/${REPO}`;
const ALLOWED_PREFIX = `https://github.com/${REPO}/releases/download/`;
const USER_AGENT = "OpenSkydive-Worker/1.0 (+https://openskydive.live)";

function isValidAsset(asset: GitHubAsset | undefined): asset is Required<Pick<GitHubAsset, "name" | "size" | "state" | "browser_download_url">> {
  return Boolean(
    asset &&
    typeof asset.name === "string" &&
    typeof asset.browser_download_url === "string" &&
    asset.browser_download_url.startsWith(ALLOWED_PREFIX) &&
    asset.state === "uploaded" &&
    typeof asset.size === "number" &&
    asset.size > 0
  );
}

function pickReleaseAssets(release: GitHubRelease | null): ResolvedRelease | null {
  if (!release || release.draft) return null;
  const files = Array.isArray(release.assets) ? release.assets.filter(isValidAsset) : [];
  const exeAsset =
    files.find((item) => /(?:x64|amd64).*setup\.exe$/i.test(item.name)) ??
    files.find((item) => /\.exe$/i.test(item.name));
  const msiAsset =
    files.find((item) => /(?:x64|amd64).*\.msi$/i.test(item.name)) ??
    files.find((item) => /\.msi$/i.test(item.name));
  const checksumAsset = files.find((item) => /^sha256sums\.txt$/i.test(item.name));

  if (!exeAsset && !msiAsset) return null;

  return {
    available: true,
    version: typeof release.tag_name === "string" ? release.tag_name : "",
    publishedAt: typeof release.published_at === "string" ? release.published_at : "",
    exe: exeAsset
      ? {
          name: exeAsset.name,
          size: exeAsset.size,
          url: "/download/windows",
          upstreamUrl: exeAsset.browser_download_url,
        }
      : null,
    msi: msiAsset
      ? {
          name: msiAsset.name,
          size: msiAsset.size,
          url: "/download/windows/msi",
          upstreamUrl: msiAsset.browser_download_url,
        }
      : null,
    checksums: checksumAsset
      ? {
          name: checksumAsset.name,
          size: checksumAsset.size,
          url: "/download/windows/sha256",
          upstreamUrl: checksumAsset.browser_download_url,
        }
      : null,
  };
}

async function fetchJson<T>(url: string): Promise<T | null> {
  const response = await fetch(url, {
    headers: {
      Accept: "application/vnd.github+json",
      "User-Agent": USER_AGENT,
    },
    cf: { cacheTtl: 180, cacheEverything: true },
  } as RequestInit);
  if (!response.ok) return null;
  return (await response.json()) as T;
}

async function resolveLatestRelease(): Promise<ResolvedRelease> {
  const empty: ResolvedRelease = {
    available: false,
    version: "",
    publishedAt: "",
    exe: null,
    msi: null,
    checksums: null,
  };

  try {
    const latest = await fetchJson<GitHubRelease>(`${API_BASE}/releases/latest`);
    const resolvedLatest = pickReleaseAssets(latest);
    if (resolvedLatest) return resolvedLatest;

    const list = await fetchJson<GitHubRelease[]>(`${API_BASE}/releases?per_page=10`);
    if (Array.isArray(list)) {
      for (const release of list) {
        const resolved = pickReleaseAssets(release);
        if (resolved) return resolved;
      }
    }
  } catch (err) {
    console.error(JSON.stringify({ event: "release_lookup_failed", error: String(err) }));
  }

  return empty;
}

function sanitizeFilename(name: string): string {
  return name.replace(/[^a-zA-Z0-9._-]/g, "_");
}

async function streamAsset(
  request: Request,
  asset: ReleaseAssetInfo | null,
  contentType: string
): Promise<Response> {
  if (!asset) {
    return new Response(null, {
      status: 302,
      headers: {
        Location: "/download",
        "Cache-Control": "no-store",
      },
    });
  }

  const upstreamHeaders = new Headers({
    "User-Agent": USER_AGENT,
    Accept: "application/octet-stream",
  });
  const range = request.headers.get("Range");
  if (range) {
    upstreamHeaders.set("Range", range);
  }

  const upstream = await fetch(asset.upstreamUrl, {
    method: request.method === "HEAD" ? "HEAD" : "GET",
    headers: upstreamHeaders,
    redirect: "follow",
  });

  if (!upstream.ok && upstream.status !== 206) {
    console.error(
      JSON.stringify({
        event: "asset_stream_failed",
        status: upstream.status,
        asset: asset.name,
      })
    );
    return new Response("Installer download is temporarily unavailable. Please try again shortly.", {
      status: 502,
      headers: { "Content-Type": "text/plain; charset=utf-8", "Cache-Control": "no-store" },
    });
  }

  const headers = new Headers();
  headers.set("Content-Type", contentType);
  headers.set("Content-Disposition", `attachment; filename="${sanitizeFilename(asset.name)}"`);
  headers.set("X-Content-Type-Options", "nosniff");
  headers.set("Cache-Control", "public, max-age=3600");

  const contentLength = upstream.headers.get("Content-Length") ?? String(asset.size);
  if (contentLength) headers.set("Content-Length", contentLength);

  const acceptRanges = upstream.headers.get("Accept-Ranges");
  if (acceptRanges) headers.set("Accept-Ranges", acceptRanges);

  const contentRange = upstream.headers.get("Content-Range");
  if (contentRange) headers.set("Content-Range", contentRange);

  const etag = upstream.headers.get("ETag");
  if (etag) headers.set("ETag", etag);

  return new Response(request.method === "HEAD" ? null : upstream.body, {
    status: upstream.status,
    headers,
  });
}

export default {
  async fetch(request: Request, env: Env): Promise<Response> {
    const url = new URL(request.url);
    const path = url.pathname.replace(/\/+$/, "") || "/";

    if (request.method === "GET" || request.method === "HEAD") {
      if (path === "/api/release") {
        const release = await resolveLatestRelease();
        const payload = {
          available: release.available,
          version: release.version,
          publishedAt: release.publishedAt,
          exe: release.exe ? { name: release.exe.name, size: release.exe.size, url: release.exe.url } : null,
          msi: release.msi ? { name: release.msi.name, size: release.msi.size, url: release.msi.url } : null,
          checksumsUrl: release.checksums ? release.checksums.url : null,
        };
        return new Response(request.method === "HEAD" ? null : JSON.stringify(payload), {
          status: 200,
          headers: {
            "Content-Type": "application/json; charset=utf-8",
            "Cache-Control": release.available ? "public, max-age=180, s-maxage=180" : "public, max-age=30, s-maxage=30",
          },
        });
      }

      if (path === "/download/windows" || path === "/download/windows/exe") {
        const release = await resolveLatestRelease();
        return streamAsset(request, release.exe ?? release.msi, "application/octet-stream");
      }

      if (path === "/download/windows/msi") {
        const release = await resolveLatestRelease();
        return streamAsset(request, release.msi ?? release.exe, "application/octet-stream");
      }

      if (path === "/download/windows/sha256") {
        const release = await resolveLatestRelease();
        return streamAsset(request, release.checksums, "text/plain; charset=utf-8");
      }
    }

    return env.ASSETS.fetch(request);
  },
};
