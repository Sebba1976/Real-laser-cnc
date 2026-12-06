import { useEffect, useRef, useState } from "react";
import type { Layer, Path, Point, Preview, Profile, Status } from "./types";
export type Tool = "select" | "rectangle" | "circle" | "line";
interface Props { profile: Profile; layers: Layer[]; selected: string; tool: Tool; preview: Preview | null; status: Status; onAdd: (path: Path) => void; onSelect: (id: string) => void }
export function WorkspaceCanvas({ profile, layers, selected, tool, preview, status, onAdd, onSelect }: Props) {
  const canvas = useRef<HTMLCanvasElement>(null);
  const host = useRef<HTMLDivElement>(null);
  const [size, setSize] = useState({ w: 640, h: 700 });
  const [zoom, setZoom] = useState(1); const [tilt, setTilt] = useState(0);
  const [pan, setPan] = useState({ x: 0, y: 0 });
  const [draft, setDraft] = useState<Path | null>(null);
  const drag = useRef<{ start: Point; screen: Point; pan: Point; moved: boolean } | null>(null);
  useEffect(() => { const observer = new ResizeObserver(([entry]) => setSize({ w: entry.contentRect.width, h: entry.contentRect.height })); if (host.current) observer.observe(host.current); return () => observer.disconnect(); }, []);
  useEffect(() => { setZoom(1); setPan({ x: 0, y: 0 }); }, [profile.x_max, profile.y_max]);
  const scale = Math.max(0.02, Math.min((size.w - 80) / profile.x_max, (size.h - 80) / profile.y_max)) * zoom;
  const fy = Math.cos(tilt * Math.PI / 180); const fz = Math.sin(tilt * Math.PI / 180);
  const origin = { x: (size.w - profile.x_max * scale) / 2 + pan.x, y: (size.h + profile.y_max * scale * fy) / 2 + pan.y };
  const project = (x: number, y: number, z = 0): Point => ({ x: origin.x + x * scale, y: origin.y - y * scale * fy - z * scale * fz });
  const world = (p: Point): Point => ({ x: Math.round((p.x - origin.x) / scale * 10) / 10, y: Math.round((origin.y - p.y) / scale / fy * 10) / 10 });
  useEffect(() => {
    const el = canvas.current; if (!el) return;
    const dpr = window.devicePixelRatio || 1; el.width = size.w * dpr; el.height = size.h * dpr;
    const ctx = el.getContext("2d"); if (!ctx) return; ctx.scale(dpr, dpr); ctx.clearRect(0, 0, size.w, size.h);
    const a = project(0, 0), b = project(profile.x_max, profile.y_max);
    ctx.fillStyle = "#fff"; ctx.fillRect(a.x, b.y, b.x - a.x, a.y - b.y);
    const spacing = zoom > 2 ? 10 : 50;
    ctx.strokeStyle = "#e6e9ec"; ctx.lineWidth = 1; ctx.beginPath();
    for (let x = 0; x <= profile.x_max; x += spacing) { const p = project(x, 0), q = project(x, profile.y_max); ctx.moveTo(p.x, p.y); ctx.lineTo(q.x, q.y); }
    for (let y = 0; y <= profile.y_max; y += spacing) { const p = project(0, y), q = project(profile.x_max, y); ctx.moveTo(p.x, p.y); ctx.lineTo(q.x, q.y); }
    ctx.stroke(); ctx.strokeStyle = "#64748b"; ctx.strokeRect(a.x, b.y, b.x - a.x, a.y - b.y);
    const draw = (path: Path, color: string, width: number, dashed = false) => { if (!path.length) return; ctx.strokeStyle = color; ctx.lineWidth = width; ctx.setLineDash(dashed ? [4, 4] : []); ctx.beginPath(); path.forEach((p, i) => { const q = project(p.x, p.y); if (i) ctx.lineTo(q.x, q.y); else ctx.moveTo(q.x, q.y); }); ctx.stroke(); ctx.setLineDash([]); };
    for (const l of layers) { ctx.globalAlpha = l.enabled ? 1 : 0.25; l.paths.forEach(p => draw(p, l.color, l.id === selected ? 2.5 : 1.5)); }
    ctx.globalAlpha = 1;
    for (const move of preview?.moves ?? []) { const p = project(move.from[0], move.from[1], move.from[2]), q = project(move.to[0], move.to[1], move.to[2]); ctx.strokeStyle = move.rapid ? "#94a3b8" : "#e0780b"; ctx.lineWidth = 1; ctx.setLineDash(move.rapid ? [3, 4] : []); ctx.beginPath(); ctx.moveTo(p.x, p.y); ctx.lineTo(q.x, q.y); ctx.stroke(); }
    ctx.setLineDash([]); if (draft) draw(draft, "#111827", 1, true);
    ctx.fillStyle = "#111827"; ctx.font = "11px monospace"; ctx.fillText("0,0", a.x + 7, a.y + 16); ctx.fillText(`${profile.x_max} × ${profile.y_max} mm`, a.x, b.y - 10);
    ctx.beginPath(); ctx.arc(a.x, a.y, 4, 0, Math.PI * 2); ctx.fill();
    if (status.connected) { const p = project(status.wpos[0], status.wpos[1], status.wpos[2]); ctx.strokeStyle = "#d12b2b"; ctx.lineWidth = 1.5; ctx.beginPath(); ctx.moveTo(p.x - 12, p.y); ctx.lineTo(p.x + 12, p.y); ctx.moveTo(p.x, p.y - 12); ctx.lineTo(p.x, p.y + 12); ctx.arc(p.x, p.y, 6, 0, Math.PI * 2); ctx.stroke(); }
  });
  const local = (e: React.PointerEvent<HTMLCanvasElement>): Point => { const r = e.currentTarget.getBoundingClientRect(); return { x: e.clientX - r.left, y: e.clientY - r.top }; };
  const makePath = (a: Point, b: Point): Path => {
    if (tool === "line") return [a, b];
    const x = Math.min(a.x, b.x), y = Math.min(a.y, b.y), w = Math.abs(a.x - b.x), h = Math.abs(a.y - b.y);
    if (tool === "rectangle") return [{ x, y }, { x: x + w, y }, { x: x + w, y: y + h }, { x, y: y + h }, { x, y }];
    const r = Math.min(w, h) / 2, cx = x + w / 2, cy = y + h / 2;
    const path = Array.from({ length: 64 }, (_, i) => ({ x: cx + r * Math.cos(i * Math.PI / 32), y: cy + r * Math.sin(i * Math.PI / 32) })); path.push(path[0]); return path;
  };
  return <section className="workspace"><div className="workspace-tools"><span>{tool === "select" ? "Drag to pan · click to select · wheel to zoom" : `Drag to draw ${tool} · 0.1 mm snap`}</span><button onClick={() => { setPan({ x: 0, y: 0 }); setZoom(1); }}>Fit bed</button><label>Tilt <input aria-label="Canvas tilt" type="range" min="0" max="55" value={tilt} onChange={e => setTilt(+e.target.value)} /></label></div>
    <div className="canvas-host" ref={host}><canvas ref={canvas} aria-label="Machine bed and vector workspace" style={{ width: size.w, height: size.h, cursor: tool === "select" ? "grab" : "crosshair" }}
      onWheel={e => setZoom(z => Math.min(8, Math.max(0.3, z * (e.deltaY < 0 ? 1.1 : 1 / 1.1))))}
      onPointerDown={e => { const screen = local(e); e.currentTarget.setPointerCapture(e.pointerId); drag.current = { start: world(screen), screen, pan, moved: false }; }}
      onPointerMove={e => { const d = drag.current; if (!d) return; const p = local(e); d.moved ||= Math.hypot(p.x - d.screen.x, p.y - d.screen.y) > 3; if (tool === "select") setPan({ x: d.pan.x + p.x - d.screen.x, y: d.pan.y + p.y - d.screen.y }); else setDraft(makePath(d.start, world(p))); }}
      onPointerCancel={() => { drag.current = null; setDraft(null); }}
      onPointerUp={e => { const d = drag.current; if (!d) return; drag.current = null; if (tool !== "select" && d.moved) onAdd(makePath(d.start, world(local(e)))); else if (tool === "select" && !d.moved) { const p = world(local(e)); const hit = [...layers].reverse().find(l => l.paths.some(path => { const xs = path.map(p => p.x), ys = path.map(p => p.y); return p.x >= Math.min(...xs) - 3 / scale && p.x <= Math.max(...xs) + 3 / scale && p.y >= Math.min(...ys) - 3 / scale && p.y <= Math.max(...ys) + 3 / scale; })); if (hit) onSelect(hit.id); } setDraft(null); }} /></div>
    <footer className="canvas-footer"><span>Geometry: machine mm · red crosshair: WPos</span><span>Orange: cut · dashed: rapid · {(zoom * 100).toFixed(0)}%</span></footer>
  </section>;
}
