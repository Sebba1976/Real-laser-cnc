import { useEffect, useRef, useState } from "react";
import { invoke, isTauri } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { WorkspaceCanvas, type Tool } from "./Canvas";
import { LayerEditor } from "./LayerEditor";
import { MachinePanel } from "./MachinePanel";
import { SetupWizard, type SetupSection } from "./SetupWizard";
import { PreRunChecklist } from "./PreRunChecklist";
import { useWorkshopKeys } from "./useWorkshopKeys";
import { GcodePreviewDialog } from "./GcodePreviewDialog";
import { LaserAssistPanel } from "./LaserAssistPanel";
import { LaserPresetLibrary } from "./LaserPresetLibrary";
import { AppUpdates } from "./AppUpdates";
import type { LaserPreset,PresetTarget } from "./types";
import type { ControllerSettings } from "./types";
import { disconnected, laserDefaults, type ConsoleLine, type Layer, type Path, type Preview, type Profile, type Status } from "./types";

export function App() {
  const [updateModal,setUpdateModal]=useState(false);
  const [profile, setProfile] = useState<Profile | null>(null), [profiles, setProfiles] = useState<Profile[]>([]);
  const [status, setStatus] = useState<Status>(disconnected), [layers, setLayers] = useState<Layer[]>([]), [selected, setSelected] = useState("");
  const [connection, setConnection] = useState("simulator"), [ports, setPorts] = useState<{ name: string; kind: string }[]>([]), [port, setPort] = useState(""), [baud, setBaud] = useState(115200), [url, setUrl] = useState("ws://192.168.1.100:81/");
  const [tool, setTool] = useState<Tool>("select"), [preview, setPreview] = useState<Preview | null>(null), [showPreview, setShowPreview] = useState(false), [showProfile, setShowProfile] = useState(false);
  const [pending, setPending] = useState(false), [message, setMessage] = useState(""), [logs, setLogs] = useState<ConsoleLine[]>([]);
  const revision = useRef(0);
  const runGate=useRef(false);
  const [jogStep,setJogStep]=useState(1),[jogFeed,setJogFeed]=useState(500);
  const [setupSection,setSetupSection]=useState<SetupSection>('profile');
  const [controllerSettings,setControllerSettings]=useState<ControllerSettings|null>(null);
  const readSettings=async()=>{setPending(true);setMessage('');try{const s=await invoke<ControllerSettings>('read_controller_settings');setControllerSettings(s);log('APP',`Read ${Object.keys(s.values).length} firmware settings (read only)`);}catch(e){report(e);}finally{setPending(false);}};
  const [review,setReview]=useState<{preview:Preview;layers:Layer[];revision:number}|null>(null);
  const [laserPresets,setLaserPresets]=useState<LaserPreset[]>([]),[showLaserLibrary,setShowLaserLibrary]=useState(false);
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
      const p = await invoke<Profile>("default_profile"); if (!disposed) { setProfile(p); setProfiles([p]); setStatus(await invoke<Status>("machine_status")); await refreshPorts(); const presets=await invoke<LaserPreset[]>('list_laser_presets');if(!disposed)setLaserPresets(presets); }
    })().catch(report);
    return () => { disposed = true; cleanup.forEach(f => f()); };
  }, []);
  const changeLayers = (next: Layer[]) => { revision.current++; setLayers(next); setPreview(null); setReview(null); };
  const selectProfile=(p:Profile)=>{revision.current++;setProfile(p);setPreview(null);setReview(null);};
  const requestRun=async()=>{
    setPending(true);setMessage('');const version=revision.current;const snapshot=structuredClone(layers);
    try{const p=await invoke<Preview>('preflight_job',{layers:snapshot});if(version===revision.current){setPreview(p);setReview({preview:p,layers:snapshot,revision:version});}}catch(e){report(e);}finally{setPending(false);}
  };
  const confirmRun=async()=>{
    if(!review||runGate.current||review.revision!==revision.current||!status.connected||!status.homed||status.state!=='Idle'||status.busy||pending)return;
    runGate.current=true;setPending(true);setMessage('');const snapshot=review.layers;setReview(null);
    try{await invoke('start_stream',{layers:snapshot});log('APP','Job complete — controller Idle');}catch(e){report(e);}finally{runGate.current=false;setPending(false);}
  };
  const mergeImported = (incoming: Layer[]) => { const merged = incoming.map(l => ({ ...l, id: crypto.randomUUID() })); changeLayers([...layers, ...merged]); if (merged[0]) setSelected(merged[0].id); setTool("select"); };
  const action = async (cmd: string, args: Record<string, unknown> = {}, long = false) => {
    if(cmd==='run'){await requestRun();return;}
    if (long) setPending(true); setMessage("");
    try {
      await invoke(cmd, args);
    } catch (e) { report(e); } finally { if (long) setPending(false); }
  };
  const connect = async () => {
    if (!profile) return; setPending(true); setMessage("");
    try { if (status.connected) { await invoke("disconnect_machine"); setStatus(disconnected); } else { setControllerSettings(null); const request = connection === "serial" ? { kind: "serial", port, baud } : connection === "websocket" ? { kind: "websocket", url } : { kind: "simulator" }; setStatus(await invoke<Status>("connect_machine", { connection: request, profile })); log("APP", `Connected to ${connection}`); await readSettings(); } } catch (e) { report(e); } finally { setPending(false); }
  };
  const importFile = async (file: File) => { setPending(true); try { if (file.size>8*1024*1024) throw new Error("Vector file exceeds 8 MiB"); const incoming=await invoke<Layer[]>("parse_vectors",{filename:file.name,content:await file.text()});mergeImported(incoming); } catch (e) { report(e); } finally {setPending(false);} };
  const loadProfile = async () => { setPending(true); try { const p = await invoke<Profile | null>("load_profile"); if (p) { selectProfile(p); setProfiles(ps => [...ps, p]); } } catch (e) { report(e); } finally {setPending(false);} };
  const generate = async () => { if (!profile) return; const version = revision.current; try { const p = await invoke<Preview>("preview_job", { profile, layers }); if (version === revision.current) { setPreview(p); setShowPreview(true); setMessage(""); } } catch (e) { report(e); } };
  const addPath = (path: Path) => { if (status.busy || pending) return; if (path.length < 2) return; const current = layers.find(l => l.id === selected); if (current) changeLayers(layers.map(l => l.id === current.id ? { ...l, enabled:l.paths.length===0?true:l.enabled, paths: [...l.paths, path] } : l)); else { const id = crypto.randomUUID(); changeLayers([...layers, { id, name: `Layer ${layers.length + 1}`, color: "#f87171", enabled: true, paths: [path], operation: laserDefaults() }]); setSelected(id); } setTool("select"); };
  const busy = status.busy || pending;
  const applyPreset=async(preset:LaserPreset,target:PresetTarget)=>{
    if(busy||!profile)throw new Error('Wait until the machine is ready to edit layers');
    const current=layers.find(l=>l.id===selected);
    if(target!=='new'&&!current)throw new Error('Select a layer first');
    if(target!=='selected'&&layers.length>=128)throw new Error('Maximum 128 layers; remove a layer first');
    const version=revision.current;
    const candidate:Layer=target==='selected'?structuredClone(current!):{id:crypto.randomUUID(),name:target==='copy'?`${current!.name} — ${preset.name}`:preset.name,color:preset.color,enabled:target==='copy'?current!.enabled:false,paths:target==='copy'?structuredClone(current!.paths):[],operation:structuredClone(preset.operation)};
    setPending(true);setMessage('');
    try{const changed=await invoke<Layer>('apply_laser_preset',{profile,layer:candidate,preset});if(version!==revision.current)throw new Error('Job changed while applying preset; apply again');changeLayers(target==='selected'?layers.map(l=>l.id===changed.id?changed:l):[...layers,changed]);setSelected(changed.id);}
    finally{setPending(false);}
  };
  const updateLibrary=async(command:string,args:Record<string,unknown>)=>{setPending(true);try{setLaserPresets(await invoke<LaserPreset[]>(command,args));}finally{setPending(false);}};
  const moveLayer=(id:string,direction:number)=>{if(busy)return;const from=layers.findIndex(l=>l.id===id),to=from+direction;if(from<0||to<0||to>=layers.length)return;const next=[...layers];const [layer]=next.splice(from,1);next.splice(to,0,layer);changeLayers(next);};
  useWorkshopKeys(status,pending,updateModal||showProfile||showPreview||showLaserLibrary||review!==null,jogStep,jogFeed,action);
  return <div className="app-shell"><header className="app-title"><div className="brand"><span className="brand-mark" aria-hidden="true">⌖</span><div><strong>Real Laser CNC</strong><span>WORKSHOP · CAM & MACHINE CONTROL</span></div></div><div className="header-machine"><span className={`status-dot ${status.state.toLowerCase()}`}/><span>{status.connected ? status.connection : "No machine connected"}</span><button className="estop header-stop" aria-label="Emergency stop (Escape)" disabled={!status.connected} onClick={()=>void action('realtime_control',{action:'estop'})}>E-STOP <kbd>Esc</kbd></button></div></header>
    <nav className="toolbar" aria-label="Workspace toolbar"><div className="toolbar-group"><input aria-label="Vector file" hidden ref={importInput} type="file" accept=".svg,.dxf" onChange={e=>{const file=e.target.files?.[0];if(file)void importFile(file);e.target.value="";}}/><button disabled={busy} onClick={() => importInput.current?.click()}>Import SVG / DXF</button>{([['select', 'Select / Pan'], ['rectangle', 'Rectangle'], ['circle', 'Circle'], ['line', 'Line']] as const).map(([value, label]) => <button key={value} className={tool === value ? "active" : ""} disabled={busy} onClick={() => setTool(value)}>{label}</button>)}</div>
      <div className="toolbar-group"><label>Profile <select aria-label="Machine profile selector" disabled={status.connected || busy} value={profile ? Math.max(0, profiles.findIndex(p => p === profile)) : 0} onChange={e => selectProfile(profiles[+e.target.value])}>{profiles.map((p, i) => <option key={i} value={i}>{p.name}</option>)}</select></label><button disabled={status.connected || busy} onClick={() => void loadProfile()}>Load</button><button disabled={!profile || status.connected || busy} onClick={() => {setMessage("");setSetupSection('profile');setShowProfile(true);}}>Edit</button><button disabled={!profile || busy} onClick={() => void action("save_profile", { profile })}>Save</button></div>
      <div className="toolbar-group"><select aria-label="Connection type" disabled={status.connected || busy} value={connection} onChange={e => setConnection(e.target.value)}><option value="simulator">Simulator</option><option value="serial">Serial</option><option value="websocket">WebSocket</option></select>
        {connection === "serial" && <><select aria-label="Serial port" value={port} disabled={status.connected} onChange={e => setPort(e.target.value)}>{!ports.length && <option value="">No ports found</option>}{ports.map(p => <option key={p.name} title={p.kind}>{p.name}</option>)}</select><button aria-label="Refresh serial ports" disabled={status.connected} onClick={() => void refreshPorts().catch(report)}>↻</button><input className="baud-input" aria-label="Serial baud" type="number" value={baud} disabled={status.connected} onChange={e => setBaud(+e.target.value)} /></>}
        {connection === "websocket" && <input aria-label="WebSocket URL" value={url} disabled={status.connected} onChange={e => setUrl(e.target.value)} />}
        <button className="primary" disabled={!profile || (pending && !status.connected) || (connection === "serial" && !port && !status.connected)} onClick={() => void connect()}>{status.connected ? "Disconnect" : "Connect"}</button></div>
      <button disabled={!profile || !layers.length || busy} onClick={() => void generate()}>G-Code Preview / Export</button>
      <button className="setup-button" disabled={!profile||busy} onClick={()=>{setMessage('');setSetupSection('switches');setShowProfile(true);}}>Machine Setup</button>
    </nav>
    <AppUpdates connected={status.connected} busy={busy} onModal={setUpdateModal} onStop={()=>void action('realtime_control',{action:'estop'})}/>
    {message && <div className="notice" role="alert"><span>{message}</span><button aria-label="Dismiss message" onClick={() => setMessage("")}>×</button></div>}
    <main className="main-layout">{profile ? <WorkspaceCanvas profile={profile} layers={layers} selected={selected} tool={tool} preview={preview} status={status} locked={busy} onAdd={addPath} onSelect={setSelected} onEdit={(id,path,index,point)=>changeLayers(layers.map(l=>l.id!==id?l:{...l,paths:l.paths.map((p,i)=>{if(i!==path)return p;const closed=p.length>2&&p[0].x===p[p.length-1].x&&p[0].y===p[p.length-1].y;return p.map((v,j)=>j===index||(closed&&index===0&&j===p.length-1)?point:v);})}))}/> : <section className="workspace empty">Waiting for the desktop Rust engine…</section>}<aside className="right-panels"><LayerEditor presets={laserPresets} onLibrary={()=>setShowLaserLibrary(true)} onPreset={preset=>void applyPreset(preset,selected?"selected":"new").catch(report)} onMove={moveLayer} layers={layers} selected={selected} locked={busy} onSelect={setSelected} onChange={l => changeLayers(layers.map(old => old.id === l.id ? l : old))} onRemove={id => { changeLayers(layers.filter(l => l.id !== id)); setSelected(layers.find(l => l.id !== id)?.id ?? ""); }} />{profile && <LaserAssistPanel profile={profile} layers={layers} selected={selected} status={status} pending={pending} action={action}/>}<MachinePanel canSquare={!!profile?.dual_y.has_dual_y && profile.dual_y.squaring_mode!=="Disabled"} hasZ={profile?.machine_options.has_z_axis ?? true} status={status} pending={pending} hasLayers={layers.some(l => l.enabled)} logs={logs} action={action} step={jogStep} feed={jogFeed} setStep={setJogStep} setFeed={setJogFeed} /></aside></main>
    <footer className="statusbar"><span>{layers.reduce((n, l) => n + l.paths.length, 0)} paths · {profile?.dialect ?? "—"} · mm</span><span className="shortcut-legend"><kbd>↑↓←→</kbd> XY <kbd>PgUp/Dn</kbd> Z <kbd>Space</kbd> Hold/Resume <kbd>Esc</kbd> E-stop · shortcuts pause in inputs</span><span>{busy ? "Operation in progress" : status.connected ? "Ready" : "Connect → Home & Square → Run Job"}</span></footer>
    {showPreview&&preview&&<GcodePreviewDialog preview={preview} connected={status.connected} onStop={()=>void action('realtime_control',{action:'estop'})} onClose={()=>setShowPreview(false)} onExport={()=>void action('export_gcode',{profile,layers})}/>}
    {review&&<PreRunChecklist key={review.revision} preview={review.preview} status={status} pending={pending} onCancel={()=>setReview(null)} onConfirm={()=>void confirmRun()} onStop={()=>void action('realtime_control',{action:'estop'})}/>}
    {showProfile && profile && <SetupWizard controllerSettings={controllerSettings} onReadSettings={readSettings} value={profile} error={message} status={status} pending={pending} initialSection={setupSection} onConnect={connect} onAction={action} onClose={() => setShowProfile(false)} onApply={async p => { try { const validated = await invoke<Profile>("update_calibration", { profile: p, y1PulloffMm: p.dual_y.y1_pulloff_mm, y2PulloffMm: p.dual_y.y2_pulloff_mm }); validated.dual_y.firmware_calibration_verified = p.dual_y.firmware_calibration_verified; selectProfile(validated); setProfiles(ps => [...ps, validated]); setShowProfile(false); } catch (e) { report(e); } }} />}
    {showLaserLibrary&&profile&&<LaserPresetLibrary presets={laserPresets} profile={profile} layer={layers.find(l=>l.id===selected)} pending={busy} connected={status.connected} onClose={()=>setShowLaserLibrary(false)} onApply={applyPreset} onSave={(preset,bind)=>updateLibrary('save_laser_preset',{preset,bindProfile:bind?profile:null})} onDelete={id=>updateLibrary('delete_laser_preset',{id})} onImport={content=>updateLibrary('import_laser_library',{content})} onExport={async()=>{setPending(true);try{await invoke('export_laser_library');}finally{setPending(false);}}} onStop={()=>void action('realtime_control',{action:'estop'})}/>}
  </div>;
}
