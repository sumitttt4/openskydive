// Run after building apps/web. This script never contacts GitHub or deploys.
import assert from "node:assert/strict";
import { readFileSync, existsSync, readdirSync } from "node:fs";
import { join, dirname } from "node:path";
import { fileURLToPath } from "node:url";

const root = dirname(dirname(fileURLToPath(import.meta.url)));
const read = file => readFileSync(join(root,file),"utf8");
const desktop = file => JSON.parse(read("apps/desktop/"+file));
const version = desktop("src-tauri/tauri.conf.json").version;
assert.match(version,/^\d+\.\d+\.\d+$/);
const lock = desktop("package-lock.json");
for (const v of [desktop("package.json").version, lock.version, lock.packages[""].version]) {
  assert.equal(v,version,"Desktop npm version mismatch");
}
for (const file of ["Cargo.toml","Cargo.lock"]) {
  const match = read("apps/desktop/src-tauri/"+file).match(/name = "openskydive"\r?\nversion = "([^"]+)"/);
  assert.equal(match?.[1], version, file+" version mismatch");
}

const out = "apps/web/out/";
const site = file => read(out+file);
const pages = readdirSync(join(root,out), {recursive:true}).filter(p=>p.endsWith(".html"));
assert(pages.includes("index.html"));
let links=0;
for (const page of pages) {
  const html = site(page);
  for (const element of ["header", "h1", "footer"]) {
    assert.equal(html.match(new RegExp("<"+element+"\\b","g"))?.length, 1, page+" needs one "+element);
  }
  const hero = page === "index.html" ? "skyHero" : "pageHero";
  assert(html.includes('class="'+hero+'"'), page+" missing shared sky header");
  for (const [,url] of html.matchAll(/<a\b[^>]*?\shref="(\/[^"]*)"/g)) {
    const {pathname,hash}=new URL(url,"https://openskydive.live");
    const dest=pathname==="/"?"index.html":pathname.slice(1)+".html";
    if (pathname==="/feed.xml") continue;
    assert(existsSync(join(root,out,dest)), page+" has a broken link to "+url);
    if(hash) assert(site(dest).includes('id="'+hash.slice(1)+'"'),page+" missing target "+url);
    links++;
  }
}
const templates=desktop("src/templates.json");
for(const slug of Object.keys(templates)) {
  for(const path of ["workflows.html","workflows/"+slug+".html"]) {
    assert(site(path).includes('href="openskydive://workflows/'+slug+'"'),path+" missing "+slug);
  }
}
for (const file of pages.filter(p=>p.startsWith("blog/")||p.startsWith("blog\\"))) {
  const slug=file.replaceAll("\\","/").slice(0,-5);
  for(const entry of ["blog.html","feed.xml","sitemap.xml"]) {
    assert(site(entry).includes("/"+slug),entry+" missing "+slug);
  }
}
console.log("Desktop", version, "·", pages.length, "HTML files ·", links, "internal links ·",Object.keys(templates).length,"workflow handoffs");

const privacy = site("privacy.html");
for (const topic of ["Dry-Run", "Windows Credential Manager", "Clear History", "Microphone and system sound"]) {
  assert(privacy.includes(topic), "Missing privacy disclosure: " + topic);
}
assert(site("download.html").includes('href="/privacy"'));
assert(site("download.html").includes('href="/terms"'));
assert(site("terms.html").includes("Apache License, Version 2.0"));
assert(site("_headers").includes("microphone=()"));
for(const page of ["index.html","download.html","docs.html"]) {
  assert(site(page).includes('href="/windows-062"'),page+" missing 0.6.2 notes");
}
// The static shell must never advertise a build before /api/release confirms it.
const badge = site("index.html").match(/<a [^>]*class="skyRelease"[^>]*>.*?<\/a>/s)?.[0];
assert(badge?.includes('href="/download"'), "Windows badge must lead to available builds");
assert.doesNotMatch(badge, /\d+\.\d+\.\d+/, "Windows badge has a hardcoded build");
assert(site("windows-062.html").includes('class="releaseStatus"'), "Show the current download alongside feature notes");
assert(site("windows-062.html").includes("Continue task"));
assert(site("privacy.html").includes("Hands-free listening and recovery"));
assert(site("docs.html").includes('href="/windows-04"'));
assert(site("windows-04.html").includes("Natural talk-back voices"));
assert(site("windows-03.html").includes("Windows Hello"));
assert(privacy.includes("Assistant data in 0.3"));
