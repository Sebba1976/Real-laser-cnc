// Rebuild the standalone, printable operator manual without extra dependencies.
// Usage: node scripts/build-manual.mjs
import { readFileSync, writeFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';

const source = new URL('../docs/user-manual.md', import.meta.url);
const destination = new URL('../docs/user-manual.html', import.meta.url);
const escape = value => value.replaceAll('&', '&amp;').replaceAll('<', '&lt;').replaceAll('>', '&gt;').replaceAll('"', '&quot;');
const inline = value => escape(value)
  .replace(/`([^`]+)`/g, '<code>$1</code>')
  .replace(/\[([^\]]+)\]\(([^)]+)\)/g, '<a href="$2">$1</a>')
  .replace(/\*\*([^*]+)\*\*/g, '<strong>$1</strong>');
const slug = value => value.toLowerCase().replace(/[^a-z0-9]+/g, '-').replace(/^-|-$/g, '');
const lines = readFileSync(source, 'utf8').split(/\r?\n/);
const sections = lines.filter(line => /^## \d+\./.test(line)).map(line => ({ title: line.slice(3), id: slug(line.slice(3)) }));
const toc = sections.map(s => `<a href="#${s.id}">${escape(s.title)}</a>`).join('\n');
let body = '', list = null, code = null, table = false, skipContents = false;
const closeList = () => { if (list) body += `</${list}>\n`; list = null; };
const closeTable = () => { if (table) body += '</tbody></table></div>\n'; table = false; };
for (let i = 0; i < lines.length; i++) {
  const line = lines[i];
  if (line.startsWith('```')) {
    if (code !== null) { body += `<pre><code>${escape(code.join('\n'))}</code></pre>\n`; code = null; }
    else { closeList(); closeTable(); code = []; }
    continue;
  }
  if (code !== null) { code.push(line); continue; }
  if (line === '## Contents') { skipContents = true; body += `<nav class="contents" aria-label="Contents"><h2>Contents</h2>${toc}</nav>`; continue; }
  if (skipContents) { if (!line.startsWith('## ')) continue; skipContents = false; }
  if (line.startsWith('|')) {
    closeList();
    const cells = line.slice(1, -1).split('|').map(cell => cell.trim());
    if (cells.every(cell => /^:?-+:?$/.test(cell))) continue;
    if (!table) {
      body += `<div class="table-scroll"><table><thead><tr>${cells.map(cell => `<th scope="col">${inline(cell)}</th>`).join('')}</tr></thead><tbody>\n`; table = true;
    } else body += `<tr>${cells.map(cell => `<td>${inline(cell)}</td>`).join('')}</tr>\n`;
    continue;
  }
  closeTable();
  const heading = /^(#{1,3}) (.*)$/.exec(line);
  if (heading) { closeList(); const n = heading[1].length; body += `<h${n} id="${slug(heading[2])}">${inline(heading[2])}</h${n}>\n`; continue; }
  const item = /^(\d+\. |[-*] )(.*)$/.exec(line);
  if (item) { const type = /^\d/.test(item[1]) ? 'ol' : 'ul'; if (list !== type) { closeList(); body += `<${type}>`; list = type; } body += `<li>${inline(item[2])}</li>\n`; continue; }
  closeList();
  if (line.trim()) body += `<p>${inline(line)}</p>\n`;
}
closeList(); closeTable();
writeFileSync(destination, `<!doctype html>
<html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<title>Real Laser CNC — Operator Manual</title>
<style>
:root{color-scheme:light;--ink:#17212b;--muted:#425466;--line:#c8d1d8;--accent:#075985}
*{box-sizing:border-box}html{scroll-behavior:smooth;scroll-padding-top:2rem}
body{margin:0;background:#e8edf1;color:var(--ink);font:16px/1.6 system-ui,-apple-system,"Segoe UI",sans-serif}
.tools{max-width:1020px;margin:0 auto;padding:18px 28px;display:flex;gap:18px;align-items:center;flex-wrap:wrap}
.tools span{flex:1;font-size:14px;color:var(--muted)}button{font:inherit;font-weight:650;padding:10px 18px;border:1px solid #0c4a6e;border-radius:5px;background:var(--accent);color:white;cursor:pointer}button:hover{background:#0c4a6e}button:focus-visible,a:focus-visible{outline:3px solid #e29400;outline-offset:3px}
main{max-width:1020px;margin:0 auto 48px;background:white;padding:48px 64px;box-shadow:0 2px 12px #16212c12}
h1{font-size:2rem;line-height:1.2;margin:0 0 18px;letter-spacing:-.025em}h2{font-size:1.5rem;line-height:1.3;margin:2.6rem 0 .8rem;padding-top:.4rem;border-top:2px solid var(--line)}h3{font-size:1.12rem;line-height:1.4;margin:1.6rem 0 .6rem}p{margin:.65rem 0}li{margin:.45rem 0}a{color:var(--accent);text-underline-offset:3px}code{font-family:Consolas,"Liberation Mono",monospace;font-size:.91em;overflow-wrap:anywhere}pre{padding:16px;background:#f1f5f8;border:1px solid var(--line);white-space:pre-wrap;overflow-wrap:anywhere;font-size:13px;line-height:1.5}
.contents{padding:8px 22px 22px;background:#f1f5f8;margin:24px 0}.contents h2{border:0;margin:10px 0}.contents a{display:block;margin:5px 0}
.table-scroll{overflow-x:auto;margin:16px 0}table{border-collapse:collapse;width:100%;font-size:.94rem;line-height:1.5}th,td{text-align:left;vertical-align:top;border:1px solid var(--line);padding:10px 12px}th{background:#e8eef3;font-weight:700}td:first-child,th:first-child{width:29%}tr:nth-child(even) td{background:#f8fafc}
@media(max-width:700px){main{padding:28px 20px;margin-bottom:0}h1{font-size:1.7rem}.tools{padding:14px 20px}th,td{padding:8px;font-size:14px}}
@media print{@page{size:A4;margin:17mm 16mm 19mm}html{scroll-behavior:auto}body{background:white;color:#000;font:10.5pt/1.4 Arial,sans-serif}.tools{display:none}main{max-width:none;margin:0;padding:0;box-shadow:none}h1{font-size:23pt}h2{font-size:16pt;margin-top:20pt;padding-top:8pt;break-after:avoid}h3{font-size:12pt;break-after:avoid}p{orphans:3;widows:3}li{margin:5pt 0;orphans:2;widows:2}.contents{background:white;border:1px solid #bbb;break-inside:avoid}.contents a{margin:2pt 0}a{color:#000}a[href^="http"]::after{content:" (" attr(href) ")";font-size:8pt;overflow-wrap:anywhere}.table-scroll{overflow:visible}table{font-size:9.5pt;line-height:1.35}thead{display:table-header-group}tr{break-inside:avoid}th,td{padding:6pt 7pt}pre{font-size:8pt;break-inside:avoid;background:white}code{font-size:.92em}}
</style></head><body><div class="tools"><span>Offline operator guide. Print on A4 or Letter; use Save as PDF for a portable copy.</span><button type="button" onclick="window.print()">Print manual</button></div><main>
${body}
</main></body></html>\n`, 'utf8');
console.log(`Built ${fileURLToPath(destination)} (${sections.length} operator sections).`);
