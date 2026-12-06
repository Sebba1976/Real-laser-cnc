import { useEffect, useRef, useState } from "react";
import { invoke, isTauri } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { WorkspaceCanvas, type Tool } from "./Canvas";
import { LayerEditor } from "./LayerEditor";
import { MachinePanel } from "./MachinePanel";
import { ProfileEditor } from "./ProfileEditor";
import { disconnected, laserDefaults, type ConsoleLine, type Layer, type Path, type Preview, type Profile, type Status } from "./types";

export function App() {
  const [profile, setProfile] = useState<Profile | null>(null), [profiles, setProfiles] = useState<Profile[]>([]);
  const [status, setStatus] = useState<Status>(disconnected), [layers, setLayers] = useState<Layer[]>([]), [selected, setSelected] = useState("");
  const [connection, setConnection] = useState("simulator"), [ports, setPorts] = useState<{ name: string; kind: string }[]>([]), [port, setPort] = useState(""), [baud, setBaud] = useState(115200), [url, setUrl] = useState("ws://192.168.1.100:81/");
  const [tool, setTool] = useState<Tool>("select"), [preview, setPreview] = useState<Preview | null>(null), [showPreview, setShowPreview] = useState(false), [showProfile, setShowProfile] = useState(false);
  const [pending, setPending] = useState(false), [message, setMessage] = useState(""), [logs, setLogs] = useState<ConsoleLine[]>([]);
  const revision = useRef(0);
  const importInput = useRef<HTMLInputElement>(null);
  const log = (direction: string, line: string) => setLogs(l => [...l.slice(-499), { direction, line }]);
  const report = (error: unknown) => { const text = String(error); setMessage(text); log("ERR", text); };
  const refreshPorts = async () => { const p = await invoke<{ name: string; kind: string }[]>("list_serial_ports"); setPorts(p); setPort(current => current || p[0]?.name || ""); };
  useEffect(() => {
    if (!isTauri()) { setMessage("Open the desktop app with npm run tauri dev to use the Rust engine and machine controls."); return; }
    let disposed = false; const cleanup: (() => void)[] = [];
    void (async () => {
      for (const [event, callback] of [["machine-status", (payload: unknown) => setStatus(payload as Status)], ["console-log", (payload: unknown) => { const l = payload as ConsoleLine; log(l.direction, l.line); }]] as const) {
        const unlisten = await listen(event, e => { if (!disposed) callback(e.payload); }); if (disposed) unlisten(); else cleanup.push(unlisten);
      }
      const p = await invoke<Profile>("default_profile"); if (!disposed) { setProfile(p); setProfiles([p]); setStatus(await invoke<Status>("machine_status")); await refreshPorts(); }
    })().catch(report);
    return () => { disposed = true; cleanup.forEach(f => f()); };
  }, []);
  const changeLayers = (next: Layer[]) => { revision.current++; setLayers(next); setPreview(null); };
  const mergeImported = (incoming: Layer[]) => { const merged = incoming.map(l => ({ ...l, id: crypto.randomUUID() })); changeLayers([...layers, ...merged]); if (merged[0]) setSelected(merged[0].id); setTool("select"); };
  const action = async (cmd: string, args: Record<string, unknown> = {}, long = false) => {
    if (long) setPending(true); setMessage("");
    try {
      if (cmd === "run") { await invoke("start_stream", { layers }); log("APP", "Job complete — controller Idle"); }
      else await invoke(cmd, args);
    } catch (e) { report(e); } finally { if (long) setPending(false); }
  };
  const connect = async () => {
    if (!profile) return; setPending(true); setMessage("");
    try { if (status.connected) { await invoke("disconnect_machine"); setStatus(disconnected); } else { const request = connection === "serial" ? { kind: "serial", port, baud } : connection === "websocket" ? { kind: "websocket", url } : { kind: "simulator" }; setStatus(await invoke<Status>("connect_machine", { connection: request, profile })); log("APP", `Connected to ${connection}`); } } catch (e) { report(e); } finally { setPending(false); }
  };
  const importFile = async (file: File) => { setPending(true); try { if (file.size>8*1024*1024) throw new Error("Vector file exceeds 8 MiB"); const incoming=await invoke<Layer[]>("parse_vectors",{filename:file.name,content:await file.text()});mergeImported(incoming); } catch (e) { report(e); } finally {setPending(false);} };
  const loadProfile = async () => { setPending(true); try { const p = await invoke<Profile | null>("load_profile"); if (p) { setProfile(p); setProfiles(ps => [...ps, p]); setPreview(null); } } catch (e) { report(e); } finally {setPending(false);} };
  const generate = async () => { if (!profile) return; const version = revision.current; try { const p = await invoke<Preview>("preview_job", { profile, layers }); if (version === revision.current) { setPreview(p); setShowPreview(true); setMessage(""); } } catch (e) { report(e); } };
  const addPath = (path: Path) => { if (status.busy || pending) return; if (path.length < 2) return; const current = layers.find(l => l.id === selected); if (current) changeLayers(layers.map(l => l.id === current.id ? { ...l, paths: [...l.paths, path] } : l)); else { const id = crypto.randomUUID(); changeLayers([...layers, { id, name: `Layer ${layers.length + 1}`, color: "#2563eb", enabled: true, paths: [path], operation: laserDefaults() }]); setSelected(id); } setTool("select"); };
  const busy = status.busy || pending;
  return <div className="app-shell"><header className="app-title"><div><strong>Real Laser CNC</strong><span>Functional wireframe</span></div><span>{status.connected ? status.connection : "No machine connected"}</span></header>
    <nav className="toolbar" aria-label="Workspace toolbar"><div className="toolbar-group"><input aria-label="Vector file" hidden ref={importInput} type="file" accept=".svg,.dxf" onChange={e=>{const file=e.target.files?.[0];if(file)void importFile(file);e.target.value="";}}/><button disabled={busy} onClick={() => importInput.current?.click()}>Import SVG / DXF</button>{([['select', 'Select / Pan'], ['rectangle', 'Rectangle'], ['circle', 'Circle'], ['line', 'Line']] as const).map(([value, label]) => <button key={value} className={tool === value ? "active" : ""} disabled={busy} onClick={() => setTool(value)}>{label}</button>)}</div>
      <div className="toolbar-group"><label>Profile <select aria-label="Machine profile selector" disabled={status.connected || busy} value={profile ? Math.max(0, profiles.findIndex(p => p === profile)) : 0} onChange={e => { setProfile(profiles[+e.target.value]); setPreview(null); }}>{profiles.map((p, i) => <option key={i} value={i}>{p.name}</option>)}</select></label><button disabled={status.connected || busy} onClick={() => void loadProfile()}>Load</button><button disabled={!profile || status.connected || busy} onClick={() => {setMessage("");setShowProfile(true);}}>Edit</button><button disabled={!profile || busy} onClick={() => void action("save_profile", { profile })}>Save</button></div>
      <div className="toolbar-group"><select aria-label="Connection type" disabled={status.connected || busy} value={connection} onChange={e => setConnection(e.target.value)}><option value="simulator">Simulator</option><option value="serial">Serial</option><option value="websocket">WebSocket</option></select>
        {connection === "serial" && <><select aria-label="Serial port" value={port} disabled={status.connected} onChange={e => setPort(e.target.value)}>{!ports.length && <option value="">No ports found</option>}{ports.map(p => <option key={p.name} title={p.kind}>{p.name}</option>)}</select><button aria-label="Refresh serial ports" disabled={status.connected} onClick={() => void refreshPorts().catch(report)}>↻</button><input className="baud-input" aria-label="Serial baud" type="number" value={baud} disabled={status.connected} onChange={e => setBaud(+e.target.value)} /></>}
        {connection === "websocket" && <input aria-label="WebSocket URL" value={url} disabled={status.connected} onChange={e => setUrl(e.target.value)} />}
        <button className="primary" disabled={!profile || (pending && !status.connected) || (connection === "serial" && !port && !status.connected)} onClick={() => void connect()}>{status.connected ? "Disconnect" : "Connect"}</button></div>
      <button disabled={!profile || !layers.length || busy} onClick={() => void generate()}>G-Code Preview / Export</button>
    </nav>
    {message && <div className="notice" role="alert"><span>{message}</span><button aria-label="Dismiss message" onClick={() => setMessage("")}>×</button></div>}
    <main className="main-layout">{profile ? <WorkspaceCanvas profile={profile} layers={layers} selected={selected} tool={tool} preview={preview} status={status} onAdd={addPath} onSelect={setSelected} /> : <section className="workspace empty">Waiting for the desktop Rust engine…</section>}<aside className="right-panels"><LayerEditor layers={layers} selected={selected} locked={busy} onSelect={setSelected} onChange={l => changeLayers(layers.map(old => old.id === l.id ? l : old))} onRemove={id => { changeLayers(layers.filter(l => l.id !== id)); setSelected(layers.find(l => l.id !== id)?.id ?? ""); }} /><MachinePanel status={status} pending={pending} hasLayers={layers.some(l => l.enabled)} logs={logs} action={action} /></aside></main>
    <footer className="statusbar"><span>{layers.reduce((n, l) => n + l.paths.length, 0)} paths · {profile?.dialect ?? "—"} · all distances in mm</span><span>{busy ? "Operation in progress" : status.connected ? "Ready" : "Connect → Home & Square → Run Job"}</span></footer>
    {showPreview && preview && <div className="modal-backdrop"><section className="modal preview-modal" role="dialog" aria-modal="true" aria-label="G-code preview"><header><h2>G-code preview</h2><span>{preview.line_count} commands · {preview.moves.length} moves</span><button onClick={() => setShowPreview(false)}>Close</button></header><p className="hint">Coordinates checked against the active profile. Preview uses the same Rust generator as Run Job.</p><pre>{preview.gcode}</pre><footer><button className="primary" onClick={() => void action("export_gcode", { profile, layers })}>Export .nc…</button><button onClick={() => setShowPreview(false)}>Show toolpaths on canvas</button></footer></section></div>}
    {showProfile && profile && <ProfileEditor value={profile} error={message} onClose={() => setShowProfile(false)} onApply={async p => { try { const validated = await invoke<Profile>("update_calibration", { profile: p, y1PulloffMm: p.dual_y.y1_pulloff_mm, y2PulloffMm: p.dual_y.y2_pulloff_mm }); validated.dual_y.firmware_calibration_verified = p.dual_y.firmware_calibration_verified; setProfile(validated); setProfiles(ps => [...ps, validated]); setPreview(null); setShowProfile(false); } catch (e) { report(e); } }} />}
  </div>;
}
