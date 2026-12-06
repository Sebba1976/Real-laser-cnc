import { useEffect, useRef, useState } from "react";
import { useDialogFocus } from "./useDialogFocus";
import type { Preview, Status } from "./types";
import { formatRuntime } from "./format";
export function PreRunChecklist({preview,status,pending,onCancel,onConfirm,onStop}:{preview:Preview;status:Status;pending:boolean;onCancel:()=>void;onConfirm:()=>void;onStop:()=>void}) {
  const [reviewed,setReviewed]=useState(false),[ready,setReady]=useState(false);
  const root=useRef<HTMLElement>(null);useDialogFocus(root);
  useEffect(()=>{if(!status.connected||!status.homed||status.state==='Alarm'){setReviewed(false);setReady(false);}},[status.connected,status.homed,status.state]);
  const permitted=status.connected&&status.homed&&!status.busy&&!pending&&status.state==="Idle"&&preview.soft_limits_validated;
  return <div className="modal-backdrop"><section ref={root} tabIndex={-1} role="dialog" aria-modal="true" aria-label="Pre-run safety review" className="modal preflight-modal">
    <header><div><span className="eyebrow">BEFORE MOTION</span><h2>Review this job</h2></div><button onClick={onCancel}>Cancel</button></header>
    <div className="preflight-banner"><span className="check-icon">✓</span><div><strong>Soft limits validated by Rust</strong><p>Run revalidates every coordinate against the connected machine profile.</p></div></div>
    <div className="preflight-stats"><div><span>ACTIVE MODE</span><strong>{preview.modes.join(" + ")}</strong></div><div><span>Z TRAVEL</span><strong>{preview.z_bounds[0].toFixed(3)} → {preview.z_bounds[1].toFixed(3)} mm</strong></div><div><span>MOTION ESTIMATE</span><strong>≈ {formatRuntime(preview.estimated_seconds)}</strong></div><div><span>CONTROLLER</span><strong>{status.state.toUpperCase()} · {status.homed?"HOMED":"NOT HOMED"}</strong></div></div>
    <p className="hint">Estimate excludes unknown initial positioning, acceleration, spindle spin-up and operator time.</p>
    <label className="check checklist-item"><input aria-label="Mode and Z travel reviewed" type="checkbox" checked={reviewed} onChange={e=>setReviewed(e.target.checked)}/><span>I reviewed the active mode, tool/focus and Z travel.</span></label>
    <label className="check checklist-item"><input aria-label="Work area and tooling ready" type="checkbox" checked={ready} onChange={e=>setReady(e.target.checked)}/><span>Work area, material and tooling are ready for motion.</span></label>
    {!permitted&&<p role="status" className="inline-warning">Connect, home and wait for Idle before starting. Hold or Alarm blocks motion.</p>}
    <footer><button className="estop" aria-label="Emergency stop during review" disabled={!status.connected} onClick={onStop}>E-STOP</button><button className="primary run-confirm" disabled={!permitted||!reviewed||!ready} onClick={onConfirm}>Start validated job</button></footer>
  </section></div>;
}
