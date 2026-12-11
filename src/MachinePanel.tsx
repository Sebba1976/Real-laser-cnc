import { useEffect, useRef, useState } from "react";
import type { ConsoleLine, Status } from "./types";
import { NumberField } from "./LayerEditor";
interface Props { status: Status; pending: boolean; hasLayers: boolean; logs: ConsoleLine[]; step:number;feed:number;setStep:(v:number)=>void;setFeed:(v:number)=>void; action: (cmd: string, args?: Record<string, unknown>, long?: boolean) => Promise<void> }
export function MachinePanel({ status: s, pending, hasLayers, logs, action,step,feed,setStep,setFeed,hasZ=true,canSquare=true }: Props & {hasZ?:boolean;canSquare?:boolean}) {
  const [travel, setTravel] = useState(-10), [probeFeed, setProbeFeed] = useState(100), [mdi, setMdi] = useState("");
  const [terminal, setTerminal] = useState(true); const scroll = useRef<HTMLPreElement>(null);
  useEffect(() => { if (scroll.current) scroll.current.scrollTop = scroll.current.scrollHeight; }, [logs]);
  const busy = s.busy || pending; const ready = s.connected && s.homed && s.state === "Idle" && !busy;
  const jog = (axis: string, direction: number) => void action("jog_machine", { axis, distance: step * direction, feed }, true);
  return <section className="panel machine-panel"><header><h2>Machine control</h2><span className={`badge ${s.state.toLowerCase()}`}>{s.state.toUpperCase()}</span></header>
    <div className="dro">{([['X', s.mpos[0]], ['Y1', s.mpos[1]], ['Y2', s.y2], ['Z', s.mpos[2]]] as const).map(([axis, v]) => <div key={axis}><span>{axis}</span><strong>{v === null ? "—" : v.toFixed(3)}</strong></div>)}</div>
    <p className="position-info">MPos mm · WPos {s.wpos.map(v => v.toFixed(3)).join(" / ")} · {s.homed ? "Homed" : "Not homed"}{s.connected && s.y2 === null ? " · Y2 telemetry unavailable" : ""}</p>
    <div className="jog-area"><fieldset disabled={!ready} className="jog-pad"><button aria-label="Jog Y plus" className="north" onClick={() => jog("Y", 1)}>Y+</button><button aria-label="Jog X minus" className="west" onClick={() => jog("X", -1)}>X−</button><span className="jog-center">XY</span><button aria-label="Jog X plus" className="east" onClick={() => jog("X", 1)}>X+</button><button aria-label="Jog Y minus" className="south" onClick={() => jog("Y", -1)}>Y−</button></fieldset>
      <fieldset disabled={!ready||!hasZ} className="z-jog"><button onClick={() => jog("Z", 1)}>Z+</button><button onClick={() => jog("Z", -1)}>Z−</button></fieldset>
      <div className="jog-settings"><label className="field"><span>Step (mm)</span><select value={step} onChange={e => setStep(+e.target.value)}>{[0.1, 1, 10, 50].map(v => <option key={v}>{v}</option>)}</select></label><NumberField label="Jog feed (mm/min)" value={feed} min={0.0001} onChange={setFeed} /></div>
    </div>
    <div className="action-grid"><button disabled={!s.connected || busy} onClick={() => void action("home_square", {}, true)}>{canSquare?'Home & Square Gantry':'Home machine ($H)'}</button><button disabled={!s.connected || busy} onClick={() => void action("send_mdi", { line: "$X" }, true)}>Unlock ($X)</button>
      <button className="primary" disabled={!ready || !hasLayers} onClick={() => void action("run", {}, true)}>Run Job</button><button disabled={!s.connected || s.state === "Hold" || s.state === "Alarm"} onClick={() => void action("realtime_control", { action: "hold" })}>Pause (!)</button>
      <button disabled={!s.connected || s.state !== "Hold"} onClick={() => void action("realtime_control", { action: "resume" })}>Resume (~)</button><button className="estop" disabled={!s.connected} onClick={() => void action("realtime_control", { action: "estop" })}>E-STOP</button>
    </div>
    <details className="probe-controls"><summary>Z-Probe</summary><div className="field-grid"><NumberField label="Probe travel (−mm)" value={travel} max={-0.0001} onChange={setTravel} /><NumberField label="Probe feed (mm/min)" value={probeFeed} min={0.0001} onChange={setProbeFeed} /></div><button disabled={!ready||!hasZ} onClick={() => void action("probe_z", { travel, feed: probeFeed }, true)}>Z-Probe</button><p className="hint">Stops on probe contact; simulator contact is halfway through travel.</p></details>
    <div className="terminal-heading"><button aria-expanded={terminal} onClick={() => setTerminal(!terminal)}>{terminal ? "▾" : "▸"} Controller console</button><span>{logs.length} lines</span></div>
    {terminal && <><pre className="terminal" ref={scroll} aria-label="Controller console">{logs.map((l, i) => <div key={i} className={l.direction === "ERR" ? "log-error" : ""}>{l.direction.padEnd(4)} {l.line}</div>)}</pre><form className="mdi" onSubmit={e => { e.preventDefault(); if (mdi.trim()) { void action("send_mdi", { line: mdi }, true); setMdi(""); } }}><input aria-label="MDI command" placeholder="$X, $$, M5, ?, !, ~" disabled={!s.connected} value={mdi} onChange={e => setMdi(e.target.value)} /><button disabled={!s.connected || busy}>Send</button></form><p className="hint">Motion uses the validated jog, probe and job controls.</p></>}
  </section>;
}
