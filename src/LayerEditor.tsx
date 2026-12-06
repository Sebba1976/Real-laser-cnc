import type { CncKind, Layer, Offset, Operation } from "./types";
import { cncDefaults, laserDefaults } from "./types";
export function NumberField({ label, value, onChange, min, max, step = "any", disabled = false }: { label: string; value: number; onChange: (v: number) => void; min?: number; max?: number; step?: number | "any"; disabled?: boolean }) {
  return <label className="field"><span>{label}</span><input aria-label={label} type="number" value={Number.isFinite(value) ? value : ""} min={min} max={max} step={step} disabled={disabled} onChange={e => onChange(e.target.valueAsNumber)} /></label>;
}
interface Props { layers: Layer[]; selected: string; locked: boolean; onSelect: (id: string) => void; onChange: (layer: Layer) => void; onRemove: (id: string) => void }
export function LayerEditor({ layers, selected, locked, onSelect, onChange, onRemove }: Props) {
  const current = layers.find(l => l.id === selected);
  const update = (patch: Partial<Operation>) => { if (current) onChange({ ...current, operation: { ...current.operation, ...patch } as Operation }); };
  const op = current?.operation;
  const kind = op?.mode === "cnc" ? typeof op.kind === "string" ? op.kind : "Pocket" in op.kind ? "Pocket" : "Contour" : "";
  return <section className="panel layers-panel"><header><h2>Cuts / Layers</h2><span>{layers.length} layers</span></header>
    <div className="layer-list"><table><thead><tr><th>Use</th><th>Layer</th><th>Mode</th><th>Speed</th></tr></thead><tbody>{layers.map(l => <tr key={l.id} className={l.id === selected ? "selected" : ""} onClick={() => onSelect(l.id)}><td><input aria-label={`Enable ${l.name}`} type="checkbox" checked={l.enabled} disabled={locked} onChange={e => onChange({ ...l, enabled: e.target.checked })} /></td><td><span className="swatch" style={{ background: l.color }} />{l.name}</td><td><select aria-label={`Mode for ${l.name}`} disabled={locked} value={l.operation.mode} onChange={e => onChange({ ...l, operation: e.target.value === "cnc" ? cncDefaults() : laserDefaults() })}><option value="laser">Laser</option><option value="cnc">CNC</option></select></td><td>{l.operation.speed}</td></tr>)}</tbody></table>{!layers.length && <p className="empty">Import SVG / DXF or draw a shape to add a layer.</p>}</div>
    {current && op && <fieldset className="layer-settings" disabled={locked}><div className="layer-name"><input aria-label="Layer name" value={current.name} onChange={e => onChange({ ...current, name: e.target.value })} /><input aria-label="Layer color" type="color" value={current.color} onChange={e => onChange({ ...current, color: e.target.value })} /><button onClick={() => onRemove(current.id)}>Remove</button></div><div className="field-grid">
      <label className="field"><span>Operation</span><select aria-label="Layer operation" value={op.mode === "laser" ? op.kind : kind} onChange={e => { const v = e.target.value; update({ kind: op.mode === "laser" ? v as "Cut" | "Engrave" : v === "Drill" ? "Drill" : v === "Pocket" ? { Pocket: { stepover: 1 } } : { Contour: { offset: "OnLine" } } }); }}>
        {op.mode === "laser" ? <><option>Cut</option><option>Engrave</option></> : <><option>Contour</option><option>Pocket</option><option>Drill</option></>}</select></label>
      <NumberField label="Speed (mm/min)" value={op.speed} min={0.0001} onChange={speed => update({ speed })} />
      {op.mode === "laser" ? <>
        <NumberField label="Max power (%)" value={op.power_percent} min={0} max={100} onChange={power_percent => update({ power_percent })} />
        <NumberField label="Passes" value={op.passes} min={1} max={10000} step={1} onChange={passes => update({ passes })} />
        <NumberField label="Focus Z (mm)" value={op.z_focus_offset} onChange={z_focus_offset => update({ z_focus_offset })} />
        <label className="field"><span>Power mode</span><select value={op.power_mode} onChange={e => update({ power_mode: e.target.value as "Dynamic" | "Constant" })}><option value="Dynamic">M4 dynamic</option><option value="Constant">M3 constant</option></select></label>
      </> : <>
        <NumberField label="Tool diameter (mm)" value={op.tool_diameter} min={0.0001} onChange={tool_diameter => update({ tool_diameter })} />
        <NumberField label="Target Z (mm)" value={op.target_z_depth} max={-0.0001} onChange={target_z_depth => update({ target_z_depth })} />
        <NumberField label="Z step-down (mm)" value={op.z_step_down} min={0.0001} onChange={z_step_down => update({ z_step_down })} />
        <NumberField label="Safe Z (mm)" value={op.safe_z} min={0} onChange={safe_z => update({ safe_z })} />
        <NumberField label="Plunge (mm/min)" value={op.plunge_feed_rate} min={0.0001} onChange={plunge_feed_rate => update({ plunge_feed_rate })} />
        <NumberField label="Spindle (RPM)" value={op.spindle_rpm} min={1} step={1} onChange={spindle_rpm => update({ spindle_rpm })} />
        {kind === "Contour" && <label className="field"><span>Tool offset</span><select value={typeof op.kind !== "string" && "Contour" in op.kind ? op.kind.Contour.offset : "OnLine"} onChange={e => update({ kind: { Contour: { offset: e.target.value as Offset } } })}><option value="OnLine">On line</option><option value="Inside">Inside</option><option value="Outside">Outside</option></select></label>}
        {kind === "Pocket" && <NumberField label="Stepover (mm)" value={(op.kind as Extract<CncKind, { Pocket: unknown }>).Pocket.stepover} min={0.0001} onChange={stepover => update({ kind: { Pocket: { stepover } } })} />}
      </>}
    </div></fieldset>}
  </section>;
}
