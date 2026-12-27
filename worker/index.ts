interface AssetsBinding {
  fetch(request: Request | string): Promise<Response>;
}

interface Env {
  ASSETS: AssetsBinding;
}

interface GitHubAsset {
  digest?: string;
  name?: string;
  size?: number;
  state?: string;
  browser_download_url?: string;
}

interface GitHubRelease {
  tag_name?: string;
  prerelease?: boolean;
  draft?: boolean;
  published_at?: string;
  assets?: GitHubAsset[];
}

interface ReleaseAssetInfo {
  name: string;
  size: number;
  url: string;
  upstreamUrl: string;
  contentType: string;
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
const USER_AGENT = "OpenSkydive-Worker/1.1 (+https://openskydive.live)";

function isValidAsset(asset: GitHubAsset | undefined): asset is GitHubAsset & Required<Pick<GitHubAsset, "name" | "size" | "state" | "browser_download_url">> {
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

function sanitizeSegment(value: string): string {
  return value.replace(/[^a-zA-Z0-9._-]/g, "_");
}

function contentTypeFor(filename: string): string {
  const lower = filename.toLowerCase();
  if (lower.endsWith(".exe")) return "application/vnd.microsoft.portable-executable";
  if (lower.endsWith(".apk")) return "application/vnd.android.package-archive";
  if (lower.endsWith(".msi")) return "application/x-msi";
  if (lower.endsWith(".txt")) return "text/plain; charset=utf-8";
  return "application/octet-stream";
}

function buildAssetInfo(version: string, asset: Required<Pick<GitHubAsset, "name" | "size" | "browser_download_url">>): ReleaseAssetInfo {
  const safeVersion = sanitizeSegment(version || "latest");
  const safeName = sanitizeSegment(asset.name);
  return {
    name: asset.name,
    size: asset.size,
    url: `/releases/${safeVersion}/${safeName}`,
    upstreamUrl: asset.browser_download_url,
    contentType: contentTypeFor(asset.name),
  };
}

async function metadata(url: string): Promise<string> {
  const r = await fetch(url, {signal: AbortSignal.timeout(6000)});
  if (!r.ok || Number(r.headers.get("Content-Length")) > 8192) return "";
  const bytes = await r.arrayBuffer();
  return bytes.byteLength <= 8192 ? new TextDecoder().decode(bytes).trim() : "";
}

async function pickReleaseAssets(release: GitHubRelease | null): Promise<ResolvedRelease | null> {
  if (!release || release.draft || release.prerelease || !release.tag_name) return null;
  const tag = release.tag_name;
  if (typeof tag !== "string" || !/^v[0-9]+(?:[.][0-9]+)*$/.test(tag)) return null;
  const files = (release.assets ?? []).filter(isValidAsset).filter(asset =>
    asset.browser_download_url === ALLOWED_PREFIX + tag + "/" + encodeURIComponent(asset.name));
  if (new Set(files.map(f=>f.name)).size !== files.length) return null;
  // CI publishes this marker after checking Authenticode. The Worker trusts the release publisher.
  const exe = files.filter(item => /(?:x64|amd64).*setup\.exe$/i.test(item.name));
  const msi = files.filter(item => /(?:x64|amd64).*\.msi$/i.test(item.name));
  const checksumAsset = files.find(item => item.name === "SHA256SUMS.txt");
  const marker = files.find(item => item.name === "WINDOWS-SIGNED.txt");
  if (!marker || marker.size > 8192 ||
      !checksumAsset || exe.length !== 1 || msi.length !== 1) return null;
  if (checksumAsset.size > 8192) return null;
  const [stamp, sums] = await Promise.all([
    metadata(marker.browser_download_url), metadata(checksumAsset.browser_download_url)
  ]);
  if (stamp !== "Windows Authenticode signatures validated for " + tag.slice(1)) return null;
  const rows = sums.split(/\r?\n/);
  if (rows.length !== 2) return null;
  for (const asset of [exe[0], msi[0]]) {
    if (!/^sha256:[a-f0-9]{64}$/.test(asset.digest ?? "") ||
        !rows.includes(asset.digest!.slice(7) + "  " + asset.name)) return null;
  }
  const [exeAsset] = exe;
  const [msiAsset] = msi;

  const version = typeof release.tag_name === "string" ? release.tag_name : "";
  return {
    available: true,
    version,
    publishedAt: typeof release.published_at === "string" ? release.published_at : "",
    exe: exeAsset ? buildAssetInfo(version, exeAsset) : null,
    msi: msiAsset ? buildAssetInfo(version, msiAsset) : null,
    checksums: checksumAsset ? buildAssetInfo(version, checksumAsset) : null,
  };
}

// GitHub limits anonymous lookups per address, and Cloudflare's addresses are shared, so some are
// refused. Keep the last good answer for a day and use it then. A 404 is a real answer: the release is gone.
async function fetchJson<T>(url: string): Promise<T | null> {
  const store = typeof caches === "undefined" ? null : (caches as unknown as { default: Cache }).default;
  const key = "https://openskydive.live/_github/" + encodeURIComponent(url);
  let response: Response | null = null;
  try {
    response = await fetch(url, {
      headers: { Accept: "application/vnd.github+json", "User-Agent": USER_AGENT },
      signal: AbortSignal.timeout(4000),
      // Never cache a refusal: only good answers and missing releases.
      cf: { cacheEverything: true, cacheTtlByStatus: { "200-299": 300, "404": 60, "400-403": 0, "405-599": 0 } },
    } as RequestInit);
    if (response.ok) {
      const text = await response.text();
      const data = JSON.parse(text) as T;
      await store?.put(key, new Response(text, { headers: { "Cache-Control": "public, max-age=86400" } })).catch(() => {});
      return data;
    }
  } catch {
    response = null;
  }
  if (response?.status === 404) {
    await store?.delete(key).catch(() => {});
    return null;
  }
  console.error(JSON.stringify({ event: "github_lookup_failed", status: response?.status ?? 0 }));
  const saved = await store?.match(key).catch(() => undefined);
  return saved ? ((await saved.json()) as T) : null;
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
    const resolvedLatest = await pickReleaseAssets(latest);
    if (resolvedLatest) return resolvedLatest;

  } catch (err) {
    console.error(JSON.stringify({ event: "release_lookup_failed", error: String(err) }));
  }

  return empty;
}

async function streamAsset(request: Request, asset: ReleaseAssetInfo | null): Promise<Response> {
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
  headers.set("Content-Type", asset.contentType);
  headers.set("Content-Disposition", `attachment; filename="${sanitizeSegment(asset.name)}"`);
  headers.set("X-Content-Type-Options", "nosniff");
  headers.set("Cache-Control", "public, max-age=86400");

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

function redirectToVersionedAsset(asset: ReleaseAssetInfo | null): Response {
  return new Response(null, {
    status: 302,
    headers: {
      Location: asset ? asset.url : "/download",
      "Cache-Control": asset ? "public, max-age=180" : "no-store",
    },
  });
}

// Only expose this reviewed prerelease. Stable routes and updater never use it.
// Reviewed preview builds, newest first. The first one that is published with exactly these files is offered,
// so a new build can be listed here before a person publishes it.
const PREVIEWS = [
  {
    version: "0.6.2", tag: "test-0.6.2-52122164073",
    exe: "11056e66618e8c76a2ec242a99851a62ed3700047885a593f4868b72ad50279a",
    msi: "ef537327fc13916f66ac386cf9c24f0d8e80ab7ebabc5567a255ec45807ec1f6",
    sums: "2b8c24725fe851f9b43ac5e223cf02ff1f35e69b49cedc64a2c5874237a76b27",
  },
  {
    version: "0.6.1", tag: "test-0.6.1-52111634276",
    exe: "73a9292981be69c25ecf0b55830444ae430730bc46508ad41f8d700afb20a1e4",
    msi: "dbf4b8725ea4b663fbdc8a6b5e88aad78dbbbf744e0df68666d3f18c64445032",
    sums: "3021afaa485126e4be6f4aab481ff3310f16a70f13a3a2e703bf2e4c859f5da8",
  },
  {
    version: "0.6.0", tag: "test-0.6.0-52101739927",
    exe: "398df8250f129730954d597e59fe8821db8dcc5e34e212be27a67dd6e55f58e3",
    msi: "d1318b90fde7382bf2ebdce8385841aa89d8a6aa3250552f2aecf8502171f3a5",
    sums: "dbd98f0404a979ce25087666ec0f7905684d150a14296a633ee6d4a7e1330645",
  },
  {
    version: "0.4.0", tag: "test-0.4.0-50593159353",
    exe: "22a018e27acd29569c0daf22742d2bf688730cdb1fe08ecb6ddb4518e8218c9b",
    msi: "23c2f83fb435172afc0e38f2b07c745dee5e5da9cf1483ff5f7fd334fa9ef749",
    sums: "d9f6dae1e234e4fb0f95f00377f893f4081e92a806c553597ea5d6d8d8684a88",
  },
];

async function publicBeta() {
  for (const preview of PREVIEWS) {
    const found = await publishedPreview(preview);
    if (found) return found;
  }
  return null;
}

async function publishedPreview({version, tag, exe, msi, sums}: (typeof PREVIEWS)[number]) {
  try {
    const release = await fetchJson<GitHubRelease>(API_BASE + "/releases/tags/" + tag);
    if (!release) return null;
    if (release.tag_name !== tag || release.draft !== false || release.prerelease !== true) return null;
    const pinned = (name: string, hash: string) => {
      const asset = release.assets?.find(a => a.name === name);
      const url = ALLOWED_PREFIX + tag + "/" + name;
      if (!isValidAsset(asset) || asset.browser_download_url !== url || asset.digest !== "sha256:" + hash) return null;
      return { name, size: asset.size, url };
    };
    const setup = pinned(`OpenSkydive_${version}_x64-setup.exe`, exe);
    const installer = pinned(`OpenSkydive_${version}_x64_en-US.msi`, msi);
    const checksums = pinned("SHA256SUMS.txt", sums);
    return setup && installer && checksums
      ? {version: version + " Preview", exe: setup, msi: installer, checksumsUrl: checksums.url} : null;
  } catch {
    return null;
  }
}

// The newest published android-vX.Y.Z release. CI only drafts one when the APK carries our signing
// certificate, and a person publishes it. Phones refuse updates signed with any other key.
async function androidRelease(): Promise<{version: string; sha256: string; asset: ReleaseAssetInfo} | null> {
  try {
    const list = await fetchJson<GitHubRelease[]>(`${API_BASE}/releases?per_page=30`);
    const newest = (Array.isArray(list) ? list : [])
      .map(release => ({release, parts: /^android-v([0-9]+)[.]([0-9]+)[.]([0-9]+)$/.exec(release.tag_name ?? "")?.slice(1).map(Number)}))
      .filter(item => item.parts && item.release.draft === false)
      .sort((a, b) => b.parts![0] - a.parts![0] || b.parts![1] - a.parts![1] || b.parts![2] - a.parts![2])[0];
    if (!newest) return null;
    const tag = newest.release.tag_name!;
    const version = newest.parts!.join(".");
    const file = (name: string) => {
      const asset = newest.release.assets?.find(a => a.name === name);
      return isValidAsset(asset) && asset.browser_download_url === ALLOWED_PREFIX + tag + "/" + name ? asset : null;
    };
    const apk = file(`OpenSkydive-${version}.apk`);
    const sums = file("SHA256SUMS.txt");
    if (!apk || !sums || !/^sha256:[a-f0-9]{64}$/.test(apk.digest ?? "")) return null;
    const sha256 = apk.digest!.slice(7);
    if ((await metadata(sums.browser_download_url)) !== `${sha256}  ${apk.name}`) return null;
    return {version, sha256, asset: buildAssetInfo(tag, apk)};
  } catch {
    return null;
  }
}

export default {
  async fetch(request: Request, env: Env): Promise<Response> {
    const url = new URL(request.url);
    const path = url.pathname.replace(/\/+$/, "") || "/";

    if (request.method === "GET" || request.method === "HEAD") {
      if (path === "/api/release") {
        const [release, android] = await Promise.all([resolveLatestRelease(), androidRelease()]);
        const payload = {
          android: android && {version: android.version, name: android.asset.name, size: android.asset.size, sha256: android.sha256, url: "/download/android"},
          beta: release.available ? null : await publicBeta(),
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

      if (path.startsWith("/releases/")) {
        const parts = path.split("/").filter(Boolean);
        if (parts.length === 3) {
          const [, versionParam, filenameParam] = parts;
          const release = await resolveLatestRelease();
          const candidates = [release.exe, release.msi, release.checksums].filter(
            (item): item is ReleaseAssetInfo => Boolean(item)
          );
          const match = candidates.find(
            (item) =>
              sanitizeSegment(release.version) === versionParam &&
              sanitizeSegment(item.name) === filenameParam
          );
          if (match) {
            return streamAsset(request, match);
          }
        }
        return new Response("Release file not found.", {
          status: 404,
          headers: { "Content-Type": "text/plain; charset=utf-8", "Cache-Control": "no-store" },
        });
      }

      if (path === "/download/android") {
        const android = await androidRelease();
        const response = await streamAsset(request, android?.asset ?? null);
        // This address always means the newest version, so it must not be kept for a day.
        if (android) response.headers.set("Cache-Control", "public, max-age=300");
        return response;
      }

      if (path === "/download/windows" || path === "/download/windows/exe") {
        const release = await resolveLatestRelease();
        return redirectToVersionedAsset(release.exe ?? release.msi);
      }

      if (path === "/download/windows/msi") {
        const release = await resolveLatestRelease();
        return redirectToVersionedAsset(release.msi ?? release.exe);
      }

      if (path === "/download/windows/sha256") {
        const release = await resolveLatestRelease();
        return redirectToVersionedAsset(release.checksums);
      }
    }

    return env.ASSETS.fetch(request);
  },
};
