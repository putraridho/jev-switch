// Renders Turnout design frames from Lunagraph's React code (`components/turnout/*.tsx`), in Playwright's Chromium.
// usage:
//   node render.mjs --src <dir> --jsx <dir> --npm <dir> --out <dir> --frames <frames.json> [--playwright <dir>] [--only name,name]
import fs from "node:fs";
import path from "node:path";
import { createRequire } from "node:module";
import { fileURLToPath } from "node:url";

const args = Object.fromEntries(process.argv.slice(2).reduce((a, v, i, all) => (v.startsWith("--") ? [...a, [v.slice(2), all[i + 1]]] : a), []));
const here = path.dirname(fileURLToPath(import.meta.url));
const need = (k) => args[k] || (console.error(`missing --${k}`), process.exit(2));
const srcDir = path.resolve(need("src")), jsxDir = path.resolve(need("jsx")), npmDir = path.resolve(need("npm")), outDir = path.resolve(need("out"));
const frames = JSON.parse(fs.readFileSync(path.resolve(need("frames")), "utf8"));
const only = args.only ? new Set(args.only.split(",")) : null;
const fontsDir = path.resolve(here, "../../../dashboard/native/crates/waffle/assets/fonts");
const buildDir = path.join(path.dirname(jsxDir), "build");
const esbuild = createRequire(path.join(npmDir, "x.js"))("esbuild");
const pwEntry = args.playwright || (fs.existsSync("/opt/node-tools/node_modules/playwright/index.js") ? "/opt/node-tools/node_modules/playwright/index.js" : path.join(npmDir, "x.js"));
const { chromium } = createRequire(pwEntry)("playwright");

const PRIORITY = ["Turnout", "DotIcon", "parts-composer", "parts-menus", "parts-settings", "parts-states"];
const owner = new Map();
for (const f of PRIORITY) {
  const file = path.join(srcDir, f + ".tsx");
  if (!fs.existsSync(file)) continue;
  const text = fs.readFileSync(file, "utf8");
  const names = [...text.matchAll(/^export (?:default )?(?:function|const|class) (\w+)/gm)].map((m) => m[1]);
  for (const m of text.matchAll(/^export \{([^}]+)\}/gm)) names.push(...m[1].split(",").map((s) => s.trim().split(/\s+as\s+/).pop()).filter(Boolean));
  for (const n of names) if (!owner.has(n)) owner.set(n, file);
}

const stubRe = /\{\/\* lunagraph:truncated id="([^"]+)" tag="[^"]*" \*\/\}/g;
function expand(id, depth = 0) {
  const file = path.join(jsxDir, id + ".jsx");
  if (!fs.existsSync(file) || depth > 40) return null;
  return fs.readFileSync(file, "utf8").replace(stubRe, (all, sid) => expand(sid, depth + 1) ?? all);
}

fs.rmSync(buildDir, { recursive: true, force: true });
fs.mkdirSync(buildDir, { recursive: true });
const containers = [...new Set(frames.filter((f) => !only || only.has(f.name)).map((f) => f.id))];
const missing = new Set();
let entry = 'import React from "react";\nimport { createRoot } from "react-dom/client";\nconst F = {};\n';
containers.forEach((cid, i) => {
  const jsx = expand(cid);
  if (!jsx) { console.error(`no jsx for ${cid}`); return; }
  const used = [...new Set([...jsx.matchAll(/<([A-Z]\w*)/g)].map((m) => m[1]))];
  const byFile = new Map();
  for (const n of used) {
    const f = owner.get(n);
    if (!f) { missing.add(n); continue; }
    byFile.set(f, [...(byFile.get(f) || []), n]);
  }
  const stub = [...missing].filter((n) => used.includes(n)).map((n) => `const ${n} = () => null;`).join("\n");
  const imports = [...byFile].map(([f, ns]) => `import { ${ns.join(", ")} } from ${JSON.stringify(f)};`).join("\n");
  fs.writeFileSync(path.join(buildDir, `c${i}.jsx`), `import React from "react";\n${imports}\n${stub}\nexport default () => (\n<div id="frame-root" style={{ display: "inline-flex" }}>\n${jsx.replace(/<lunagraph-webview[^>]*\/>/g, "<div/>")}\n</div>\n);\n`);
  entry += `import C${i} from "./c${i}.jsx"; F[${JSON.stringify(cid)}] = C${i};\n`;
});
entry += 'window.__render = (id) => createRoot(document.getElementById("root")).render(React.createElement(F[id]));\n';
fs.writeFileSync(path.join(buildDir, "entry.jsx"), entry);
if (missing.size) console.error("unknown components:", [...missing].join(", "));

await esbuild.build({
  entryPoints: [path.join(buildDir, "entry.jsx")], bundle: true, outfile: path.join(buildDir, "bundle.js"), format: "iife",
  nodePaths: [path.join(npmDir, "node_modules")], jsx: "automatic", loader: { ".tsx": "tsx", ".jsx": "jsx" }, logLevel: "error",
  define: { "process.env.NODE_ENV": '"production"' },
  plugins: [{ name: "flat", setup(b) { b.onResolve({ filter: /^\.\.?\/(?:.*\/)?([\w-]+)$/ }, (a) => { const base = a.path.split("/").pop(); const f = path.join(srcDir, base + ".tsx"); return fs.existsSync(f) && !a.path.startsWith("./c") ? { path: f } : undefined; }); } }],
});

const face = (family, file, weight, style = "normal") => `@font-face{font-family:"${family}";font-weight:${weight};font-style:${style};src:url(data:font/ttf;base64,${fs.readFileSync(path.join(fontsDir, file)).toString("base64")})}`;
const html = `<!doctype html><html><head><meta charset="utf-8"><style>
${face("DM Sans", "DMSans-Regular.ttf", 400)}${face("DM Sans", "DMSans-Medium.ttf", 500)}${face("DM Sans", "DMSans-SemiBold.ttf", 600)}${face("DM Sans", "DMSans-SemiBold.ttf", 700)}
${face("DM Sans", "DMSans-Italic.ttf", 400, "italic")}${face("DM Sans", "DMSans-MediumItalic.ttf", 500, "italic")}
${face("Instrument Serif", "InstrumentSerif-Regular.ttf", 400)}${face("Instrument Serif", "InstrumentSerif-Italic.ttf", 400, "italic")}
${face("DM Mono", "DMMono-Regular.ttf", 400)}${face("DM Mono", "DMMono-Regular.ttf", 500)}
html{line-height:1.5;-webkit-text-size-adjust:100%;tab-size:4}body{margin:0;background:#1B1B1E;line-height:inherit}
*,*::before,*::after{box-sizing:border-box;border-width:0;border-style:solid;border-color:#e5e7eb}
h1,h2,h3,h4,h5,h6{font-size:inherit;font-weight:inherit}h1,h2,h3,h4,h5,h6,p,dl,dd,ul,ol,blockquote,figure,pre{margin:0}
ol,ul{list-style:none;padding:0}a{color:inherit;text-decoration:inherit}b,strong{font-weight:bolder}
img,svg,video,canvas{display:block;vertical-align:middle}table{text-indent:0;border-color:inherit;border-collapse:collapse}
button,input,select,textarea{font-family:inherit;font-size:100%;font-weight:inherit;line-height:inherit;color:inherit;margin:0;padding:0}
button{background-color:transparent;background-image:none;text-transform:none;cursor:pointer}
code,kbd,pre,samp{font-family:ui-monospace,monospace;font-size:1em}</style></head><body><div id="root"></div></body></html>`;

fs.mkdirSync(outDir, { recursive: true });
const browser = await chromium.launch({ args: ["--allow-file-access-from-files", "--disable-gpu"] });
const bundle = fs.readFileSync(path.join(buildDir, "bundle.js"), "utf8");
const page = await browser.newPage({ viewport: { width: 1600, height: 1200 }, deviceScaleFactor: 1, reducedMotion: "reduce" });
page.on("pageerror", (e) => console.error("page error:", String(e).split("\n")[0]));
await page.setContent(html);
await page.addScriptTag({ content: bundle });
await page.evaluate(() => Promise.all(["400 14px 'DM Sans'", "500 14px 'DM Sans'", "600 14px 'DM Sans'", "italic 400 14px 'DM Sans'", "400 14px 'Instrument Serif'", "italic 400 14px 'Instrument Serif'", "400 14px 'DM Mono'"].map((x) => document.fonts.load(x))).then(() => document.fonts.ready));
for (const f of frames) {
  if (only && !only.has(f.name)) continue;
  await page.setViewportSize({ width: 1600, height: 1200 });
  await page.evaluate((id) => {
    document.body.innerHTML = '<div id="root"></div>';
    window.__render(id);
  }, f.id);
  await page.waitForTimeout(50);
  const el = page.locator("#frame-root > *").first();
  if (!(await el.count())) { console.error(`${f.name}: element not found`); continue; }
  const box = await el.evaluate((n) => { const b = n.getBoundingClientRect(); return { w: Math.ceil(b.width), h: Math.ceil(b.height) }; });
  await page.setViewportSize({ width: Math.max(box.w, 320), height: Math.max(box.h, 200) });
  await page.waitForTimeout(30);
  await el.screenshot({ path: path.join(outDir, f.name + ".png"), animations: "disabled" });
  console.log("ok", f.name, `${box.w}x${box.h}`);
}
await page.close();
await browser.close();
