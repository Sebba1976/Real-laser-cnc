import { useRef } from "react";
import type { Preview } from "./types";
import { formatRuntime } from "./format";
import { useDialogFocus } from "./useDialogFocus";
export function GcodePreviewDialog({preview,onClose,onExport,connected,onStop}:{preview:Preview;onClose:()=>void;onExport:()=>void;connected:boolean;onStop:()=>void}) {
  const root=useRef<HTMLElement>(null);useDialogFocus(root);
  return <div className="modal-backdrop"><section ref={root} tabIndex={-1} className="modal preview-modal" role="dialog" aria-modal="true" aria-label="G-code preview"><header><h2>G-code preview</h2><span>{preview.line_count} commands · ≈ {formatRuntime(preview.estimated_seconds)}</span><button onClick={onClose}>Close</button></header><p className="hint">Soft limits validated · {preview.modes.join(' + ')} · Z {preview.z_bounds[0].toFixed(3)} to {preview.z_bounds[1].toFixed(3)} mm. Motion estimate excludes unknown initial positioning and acceleration.</p><pre>{preview.gcode}</pre><footer><button className="estop" aria-label="Emergency stop during preview" disabled={!connected} onClick={onStop}>E-STOP</button><button className="primary" onClick={onExport}>Export .nc…</button><button onClick={onClose}>Show toolpaths on canvas</button></footer></section></div>;
}
