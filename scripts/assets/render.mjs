import { mkdirSync, readFileSync, readdirSync, statSync, writeFileSync } from "node:fs";
import { basename, dirname, join, relative } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import { chromium } from "playwright-core";

const root = join(dirname(fileURLToPath(import.meta.url)), "..", "..");
const shotsDir = join(root, "shots", "assets");
const mode = process.argv[2] ?? "shots";
const filter = process.argv[3];

function listSvgs(dir) {
  return readdirSync(dir, { withFileTypes: true }).flatMap((entry) => {
    const full = join(dir, entry.name);
    if (entry.isDirectory()) return listSvgs(full);
    return entry.name.endsWith(".svg") ? [full] : [];
  });
}

function dimensions(file) {
  const head = readFileSync(file, "utf8").slice(0, 400);
  return { width: Number(/ width="([\d.]+)"/.exec(head)[1]), height: Number(/ height="([\d.]+)"/.exec(head)[1]) };
}

const browser = await chromium.launch({ channel: "msedge" });

async function shoot(file, scheme, background, out, scale = 1, extra = 0) {
  const { width, height } = dimensions(file);
  const context = await browser.newContext({
    viewport: { width: Math.ceil(width) + extra * 2, height: Math.ceil(height) + extra * 2 },
    colorScheme: scheme,
    deviceScaleFactor: scale,
  });
  const page = await context.newPage();
  const failures = [];
  page.on("requestfailed", (request) => failures.push(request.url()));
  const encoded = readFileSync(file).toString("base64");
  await page.setContent(
    `<html><body style="margin:0;background:${background};padding:${extra}px"><img id="i" src="data:image/svg+xml;base64,${encoded}" style="display:block"></body></html>`,
  );
  await page.waitForTimeout(150);
  const ok = await page.evaluate(() => document.getElementById("i").complete && document.getElementById("i").naturalWidth > 0);
  await page.screenshot({ path: out, omitBackground: background === "transparent" });
  await context.close();
  return { ok, failures };
}

if (mode === "shots") {
  mkdirSync(shotsDir, { recursive: true });
  const files = [...listSvgs(join(root, "branding")), ...listSvgs(join(root, "docs", "assets"))].filter((f) => !filter || f.includes(filter));
  for (const file of files) {
    const name = relative(root, file).replace(/[\\/]/g, "_").replace(".svg", "");
    const size = statSync(file).size;
    const light = await shoot(file, "light", "#ffffff", join(shotsDir, `${name}.light.png`));
    const dark = await shoot(file, "dark", "#0d1117", join(shotsDir, `${name}.dark.png`));
    console.log(`${light.ok && dark.ok ? "OK " : "BAD"} ${(size / 1024).toFixed(1)}KB ${name}`);
  }
}

function icoFrom(pngs) {
  const header = Buffer.alloc(6);
  header.writeUInt16LE(0, 0);
  header.writeUInt16LE(1, 2);
  header.writeUInt16LE(pngs.length, 4);
  const entries = [];
  let offset = 6 + 16 * pngs.length;
  for (const { size, data } of pngs) {
    const entry = Buffer.alloc(16);
    entry.writeUInt8(size >= 256 ? 0 : size, 0);
    entry.writeUInt8(size >= 256 ? 0 : size, 1);
    entry.writeUInt16LE(1, 4);
    entry.writeUInt16LE(32, 6);
    entry.writeUInt32LE(data.length, 8);
    entry.writeUInt32LE(offset, 12);
    offset += data.length;
    entries.push(entry);
  }
  return Buffer.concat([header, ...entries, ...pngs.map((p) => p.data)]);
}

async function rasterize(svgPath, size, outPath) {
  const svg = readFileSync(svgPath, "utf8");
  const context = await browser.newContext({ viewport: { width: size, height: size }, deviceScaleFactor: 1 });
  const page = await context.newPage();
  const encoded = Buffer.from(svg).toString("base64");
  await page.setContent(
    `<html><body style="margin:0;background:transparent"><img id="i" src="data:image/svg+xml;base64,${encoded}" style="display:block;width:${size}px;height:${size}px"></body></html>`,
  );
  await page.waitForTimeout(100);
  const data = await page.screenshot({ omitBackground: true });
  if (outPath) writeFileSync(outPath, data);
  await context.close();
  return data;
}

if (mode === "png") {
  const logo = join(root, "branding", "logo");
  await rasterize(join(logo, "icon-1024.svg"), 1024, join(logo, "icon-1024.png"));
  await rasterize(join(logo, "symbol.svg"), 512, join(logo, "symbol-512.png"));
  const sizes = [16, 32, 48];
  const frames = [];
  for (const size of sizes) {
    frames.push({ size, data: await rasterize(join(logo, "favicon.svg"), size, join(logo, `favicon-${size}.png`)) });
  }
  await rasterize(join(logo, "icon-1024.svg"), 180, join(logo, "apple-touch-icon-180.png"));
  writeFileSync(join(logo, "favicon.ico"), icoFrom(frames));
  console.log("png ok");
}

if (mode === "validate") {
  const files = [...listSvgs(join(root, "branding")), ...listSvgs(join(root, "docs", "assets"))];
  const page = await browser.newPage();
  let failed = 0;
  for (const file of files) {
    const source = readFileSync(file, "utf8");
    const size = statSync(file).size;
    const problems = [];
    const parseError = await page.evaluate((xml) => {
      const doc = new DOMParser().parseFromString(xml, "image/svg+xml");
      return doc.getElementsByTagName("parsererror").length ? doc.getElementsByTagName("parsererror")[0].textContent : "";
    }, source);
    if (parseError) problems.push("xml parse error");
    if (size > 60 * 1024) problems.push("larger than 60 KB");
    const externals = [...source.matchAll(/(?:href|src)="(?!#|data:)([^"]+)"|url\((?!#|"#|'#)([^)]+)\)|@import|@font-face/g)];
    if (externals.length) problems.push("external reference");
    if (/<script|<foreignObject|\son[a-z]+=/i.test(source)) problems.push("script or foreignObject");
    const urls = [...source.matchAll(/https?:\/\/[^"'\s)<]+/g)].map((m) => m[0]).filter((u) => !u.startsWith("http://www.w3.org/"));
    if (urls.length) problems.push(`url: ${urls.join(",")}`);
    if (problems.length) failed += 1;
    console.log(`${problems.length ? "FAIL" : "ok  "} ${(size / 1024).toFixed(1)}KB ${relative(root, file)} ${problems.join("; ")}`);
  }
  process.exitCode = failed ? 1 : 0;
}

await browser.close();
