#!/usr/bin/env node
/**
 * Checks that an installed shop serves every file of the admin panel's builds: each file both
 * Vite manifests name (the core bundle in public/themes/admin/panel and the shop's extensions in
 * public/themes/admin/extensions), each url() their stylesheets reference, and every same-origin
 * script, stylesheet, image and preload the login page links. Prints what it fetched and exits 1
 * on any response that isn't 200.
 *
 *     node tools/acceptance/assets.mjs <app root> <base url> <panel prefix>
 *
 * `/cache/logo/bagisto.png` is left out: Bagisto fetches that logo from updates.bagisto.com, so
 * it answers 404 on a machine without that host, before and after the port alike.
 */
import fs from "node:fs";
import path from "node:path";

const [appRoot, base, prefix = "admin"] = process.argv.slice(2);
if (!appRoot || !base) {
    console.error("usage: assets.mjs <app root> <base url> <panel prefix>");
    process.exit(2);
}

const IGNORED = new Set(["/cache/logo/bagisto.png"]);
const urls = new Set();

function fromManifest(build) {
    const dir = path.join(appRoot, "public", build);
    const manifest = path.join(dir, "manifest.json");
    if (!fs.existsSync(manifest)) {
        return 0;
    }
    const entries = Object.values(JSON.parse(fs.readFileSync(manifest, "utf8")));
    for (const entry of entries) {
        for (const file of [entry.file, ...(entry.css ?? []), ...(entry.assets ?? [])]) {
            if (!file) continue;
            urls.add(`/${build}/${file}`);
            if (file.endsWith(".css")) {
                const css = fs.readFileSync(path.join(dir, file), "utf8");
                for (const [, ref] of css.matchAll(/url\(\s*["']?([^"')]+)["']?\s*\)/g)) {
                    if (/^(data:|https?:|#)/.test(ref)) continue;
                    urls.add(new URL(ref, `http://x/${build}/${file}`).pathname);
                }
            }
        }
    }
    return entries.length;
}

const panelEntries = fromManifest("themes/admin/panel");
const extensionEntries = fromManifest("themes/admin/extensions");
if (!panelEntries) {
    console.error("no panel manifest in public/themes/admin/panel");
    process.exit(1);
}

const login = await fetch(`${base}/${prefix}/login`);
if (login.status !== 200) {
    console.error(`GET /${prefix}/login answered ${login.status}`);
    process.exit(1);
}
const html = await login.text();
for (const [, ref] of html.matchAll(/(?:src|href)="([^"]+)"/g)) {
    const url = new URL(ref.replaceAll("&amp;", "&"), `${base}/${prefix}/login`);
    if (url.origin !== new URL(base).origin) continue;
    if (/\.(js|mjs|css|png|jpe?g|svg|webp|gif|ico|woff2?|ttf)$/.test(url.pathname)) {
        urls.add(url.pathname);
    }
}

const failed = [];
for (const url of [...urls].sort()) {
    if (IGNORED.has(url)) continue;
    const response = await fetch(`${base}${url}`);
    if (response.status !== 200) failed.push(`${response.status} ${url}`);
    await response.arrayBuffer();
}

console.log(
    `assets: ${urls.size} files (${panelEntries} panel and ${extensionEntries} extension manifest entries, ` +
        `the login page's links), ${failed.length} not served`,
);
for (const line of failed) console.log(`  ${line}`);
process.exit(failed.length ? 1 : 0);
