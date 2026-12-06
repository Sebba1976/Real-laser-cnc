import { useState } from "react";
import type { Profile } from "./types";
import { NumberField } from "./LayerEditor";
export function ProfileEditor({ value, error, onClose, onApply }: { value: Profile; error?: string; onClose: () => void; onApply: (profile: Profile) => Promise<void> }) {
  const [p, set] = useState<Profile>(() => structuredClone(value));
  const patch = (v: Partial<Profile>) => set({ ...p, ...v });
  const dual = (v: Partial<Profile["dual_y"]>) => set({ ...p, dual_y: { ...p.dual_y, ...v } });
  return <div className="modal-backdrop"><section role="dialog" aria-modal="true" aria-label="Machine profile" className="modal profile-modal"><header><h2>Machine profile</h2><button onClick={onClose}>Close</button></header>
    {error && <p className="notice" role="alert">{error}</p>}<label className="field"><span>Name</span><input value={p.name} onChange={e => patch({ name: e.target.value })} /></label>
    <div className="field-grid"><label className="field"><span>Controller dialect</span><select value={p.dialect} onChange={e => patch({ dialect: e.target.value as Profile["dialect"] })}><option value="grblhal">grblHAL</option><option value="fluidnc">FluidNC</option><option value="grbl_1_1">GRBL 1.1</option></select></label>
      <label className="field"><span>Origin corner (layout metadata)</span><select value={p.origin_corner} onChange={e => patch({ origin_corner: e.target.value as Profile["origin_corner"] })}>{["front_left", "front_right", "rear_left", "rear_right"].map(v => <option key={v}>{v}</option>)}</select></label>
      {([['Bed X max (mm)', 'x_max'], ['Bed Y max (mm)', 'y_max'], ['Z min (mm)', 'z_min'], ['Z max (mm)', 'z_max'], ['Max feed (mm/min)', 'max_feed_rate'], ['Max rapid (mm/min)', 'max_rapid_rate'], ['Max spindle (RPM)', 'max_spindle_rpm']] as const).map(([label, key]) => <NumberField key={key} label={label} value={p[key]} onChange={v => patch({ [key]: v })} />)}
    </div><h3>Dual-Y squaring</h3><label className="check"><input type="checkbox" checked={p.dual_y.has_dual_y} onChange={e => dual({ has_dual_y: e.target.checked })} />Dual Y motors</label><div className="field-grid">
      <label className="field"><span>Slave motor / axis</span><select value={p.dual_y.slave_axis_letter} onChange={e => dual({ slave_axis_letter: e.target.value as Profile["dual_y"]["slave_axis_letter"] })}><option>Y2</option><option>A</option><option>B</option></select></label>
      <label className="field"><span>Squaring mode</span><select value={p.dual_y.squaring_mode} onChange={e => dual({ squaring_mode: e.target.value as Profile["dual_y"]["squaring_mode"] })}><option>FirmwareAuto</option><option>DualSwitchManual</option><option>Disabled</option></select></label>
      <NumberField label="Y1 pull-off (mm)" value={p.dual_y.y1_pulloff_mm} min={0} onChange={v => dual({ y1_pulloff_mm: v, firmware_calibration_verified: false })} />
      <NumberField label="Y2 pull-off (mm)" value={p.dual_y.y2_pulloff_mm} min={0} onChange={v => dual({ y2_pulloff_mm: v, firmware_calibration_verified: false })} />
      <NumberField label="Squaring feed (mm/min)" value={p.dual_y.squaring_feed_rate} min={0.0001} onChange={v => dual({ squaring_feed_rate: v })} />
    </div><p className="hint">Hardware calibration values must match the controller configuration. The simulator provisions its virtual motors automatically.</p>
    <label className="check"><input type="checkbox" checked={p.dual_y.firmware_calibration_verified} onChange={e => dual({ firmware_calibration_verified: e.target.checked })} />Firmware Y1/Y2 calibration verified on hardware</label>
    <label className="check"><input type="checkbox" checked={p.dual_y.independent_axis_homing_verified} onChange={e => dual({ independent_axis_homing_verified: e.target.checked })} />Independent Y + A/B switch homing verified</label>
    <footer><button className="primary" onClick={() => void onApply(p)}>Apply profile</button></footer>
  </section></div>;
}
