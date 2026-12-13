import { useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import type { Profile, Status, ControllerSettings,StarterCatalog } from "./types";
import { NumberField } from "./LayerEditor";
import { useDialogFocus } from "./useDialogFocus";
export type SetupSection="profile"|"switches"|"calibration";
type Props={value:Profile;error?:string;status:Status;pending:boolean;initialSection:SetupSection;onClose:()=>void;onApply:(p:Profile)=>Promise<void>;onConnect:()=>Promise<void>;onAction:(cmd:string,args?:Record<string,unknown>,long?:boolean)=>Promise<void>;controllerSettings:ControllerSettings|null;onReadSettings:()=>Promise<void>};
const signals=[['X','x'],['Y1','y1'],['Y2','y2'],['Z','z']] as const;
export function SetupWizard({value,error,status,pending,initialSection,onClose,onApply,onConnect,onAction,controllerSettings,onReadSettings}:Props) {
  const [p,set]=useState<Profile>(()=>structuredClone(value)),[section,setSection]=useState(initialSection);
  const [proof,setProof]=useState<Record<string,{pressed:boolean;released:boolean}>>({});
  const [cycle,setCycle]=useState(""),[cycleError,setCycleError]=useState("");
  const [checkedUnknown,setCheckedUnknown]=useState(false);
  const [catalog,setCatalog]=useState<StarterCatalog|null>(null),[starter,setStarter]=useState(''),[guided,setGuided]=useState(false);
  useEffect(()=>{let live=true;void invoke<StarterCatalog>('starter_catalog').then(c=>{if(live)setCatalog(c);}).catch(e=>{if(live)setCycleError(String(e));});return()=>{live=false;};},[]);
  const chosen=catalog?.machines.find(m=>m.id===starter);
  const useStarter=async(id=starter)=>{try{set(await invoke<Profile>('profile_from_starter',{id,profile:p}));setStarter(id);setGuided(true);setCycleError('');}catch(e){setCycleError(String(e));}};
  const root=useRef<HTMLElement>(null);useDialogFocus(root);
  const fresh=status.connected&&status.limits_sampled_at_ms!=null&&Date.now()-status.limits_sampled_at_ms<750;
  const limits=status.limits??{x:null,y1:null,y2:null,z:null};
  useEffect(()=>{setProof({});setCheckedUnknown(false);},[status.connected,status.connection]);
  useEffect(()=>{if(status.state==='Alarm'){setProof({});setCheckedUnknown(false);setCycle('Stopped');}},[status.state]);
  useEffect(()=>setCycle(''),[p.dual_y.y1_pulloff_mm,p.dual_y.y2_pulloff_mm,p.dual_y.squaring_mode,p.dual_y.slave_axis_letter]);
  useEffect(()=>{if(!fresh)return;setProof(previous=>{
    const next={...previous};let changed=false;
    for(const [axis,key] of signals){const v=limits[key];const old=previous[axis]??{pressed:false,released:false};
      const result={pressed:old.pressed||v===true,released:old.released||(old.pressed&&v===false)};
      if(result.pressed!==old.pressed||result.released!==old.released){next[axis]=result;changed=true;}}
    return changed?next:previous;
  });},[status.limits_sampled_at_ms,fresh,limits]);
  const busy=pending||status.busy||cycle==="Testing";
  const dirty=JSON.stringify(p)!==JSON.stringify(value);
  const patch=(v:Partial<Profile>)=>set({...p,...v,dual_y:v.dialect&&v.dialect!==p.dialect?{...p.dual_y,firmware_calibration_verified:false,independent_axis_homing_verified:false}:p.dual_y});
  const dual=(v:Partial<Profile['dual_y']>)=>set({...p,dual_y:{...p.dual_y,...(v.slave_axis_letter&&v.slave_axis_letter!==p.dual_y.slave_axis_letter?{firmware_calibration_verified:false,independent_axis_homing_verified:false}:{}),...v}});
  const relevantSignals=signals.filter(([axis])=>axis==='Z'?p.machine_options.has_z_axis:axis==='Y2'?p.dual_y.has_dual_y&&p.dual_y.squaring_mode!=='Disabled':true);
  const unknown=relevantSignals.some(([,key])=>limits[key]===null);
  const options=(v:Partial<Profile['machine_options']>)=>set({...p,machine_options:{...p.machine_options,...v}});
  const useReadback=async()=>{try{set(await invoke<Profile>('profile_from_controller_settings',{profile:p,settings:controllerSettings}));setCycleError('');}catch(e){setCycleError(String(e));}};
  const released=fresh&&!signals.some(([,key])=>limits[key]===true)&&(!unknown||checkedUnknown);
  const difference=p.dual_y.y2_pulloff_mm-p.dual_y.y1_pulloff_mm;
  const slope=Number.isFinite(difference)?Math.max(-28,Math.min(28,difference*22)):0;
  const testCycle=async()=>{setCycle("Testing");setCycleError("");try{await invoke("home_square");const completed=await invoke<Status>('machine_status');if(!completed.homed||completed.state!=='Idle')throw new Error('Squaring was interrupted before Idle');setCycle("Passed");}catch(e){setCycle("Stopped");setCycleError(String(e));}};
  const calibration=<><h3>Independent pull-off calibration</h3><div className="field-grid">
    <label className="field"><span>Slave motor / axis</span><select value={p.dual_y.slave_axis_letter} onChange={e=>dual({slave_axis_letter:e.target.value as Profile['dual_y']['slave_axis_letter']})}><option>Y2</option><option>A</option><option>B</option></select></label>
    <label className="field"><span>Squaring mode</span><select value={p.dual_y.squaring_mode} onChange={e=>dual({squaring_mode:e.target.value as Profile['dual_y']['squaring_mode']})}><option>FirmwareAuto</option><option>DualSwitchManual</option><option>Disabled</option></select></label>
    <NumberField label="Y1 pull-off (mm)" value={p.dual_y.y1_pulloff_mm} step={0.01} min={0} onChange={v=>dual({y1_pulloff_mm:v,firmware_calibration_verified:false})}/>
    <NumberField label="Y2 pull-off (mm)" value={p.dual_y.y2_pulloff_mm} step={0.01} min={0} onChange={v=>dual({y2_pulloff_mm:v,firmware_calibration_verified:false})}/>
    <NumberField label="Squaring feed (mm/min)" value={p.dual_y.squaring_feed_rate} min={0.0001} onChange={v=>dual({squaring_feed_rate:v})}/>
  </div><label className="check"><input type="checkbox" checked={p.dual_y.has_dual_y} onChange={e=>dual({has_dual_y:e.target.checked})}/>Dual Y motors</label>
  <p className="hint">Apply offsets while disconnected. Hardware pull-offs must also be provisioned and verified in the controller; saving this profile does not write firmware calibration.</p>
  <label className="check"><input type="checkbox" checked={p.dual_y.firmware_calibration_verified} onChange={e=>dual({firmware_calibration_verified:e.target.checked})}/>Firmware Y1/Y2 calibration verified on hardware</label>
  <label className="check"><input type="checkbox" checked={p.dual_y.independent_axis_homing_verified} onChange={e=>dual({independent_axis_homing_verified:e.target.checked})}/>Independent Y + A/B switch homing verified</label></>;
  return <div className="modal-backdrop"><section ref={root} tabIndex={-1} role="dialog" aria-modal="true" aria-label="Machine profile" className="modal setup-modal">
    <header><div><span className="eyebrow">COMMISSION & CALIBRATE</span><h2>Machine Setup & Dual-Y Calibration</h2></div><button onClick={onClose}>Close</button></header>
    <nav className="setup-tabs" aria-label="Setup steps">{([['profile','01 · Machine profile'],['switches','02 · Limit inputs'],['calibration','03 · Gantry squaring']] as const).map(([id,label])=><button aria-pressed={section===id} className={section===id?'active':''} key={id} onClick={()=>setSection(id)}>{label}</button>)}</nav>
    <div className="setup-connection"><span><span className={`status-dot ${status.state.toLowerCase()}`}/>{status.connected?`${status.connection} · ${status.state.toUpperCase()}`:'Disconnected'}</span><button disabled={busy||(!status.connected&&dirty)} onClick={()=>void onConnect()}>{status.connected?'Disconnect to edit':'Connect selected machine'}</button></div>
    {(error||cycleError)&&<p className="notice" role="alert">{cycleError||error}</p>}
    <div className="setup-body">
    {section==='profile'&&<section className="starter-card"><h3>Start with a common machine</h3><label className="field"><span>Machine family / model</span><select aria-label="Machine starter" disabled={status.connected||busy} value={starter} onChange={e=>setStarter(e.target.value)}><option value="">Choose a starter…</option>{catalog?.machines.map(m=><option key={m.id} value={m.id}>{m.name}</option>)}</select></label>{chosen&&<><p className="hint">{chosen.x_mm&&chosen.y_mm?`Nominal XY ${chosen.x_mm} × ${chosen.y_mm} mm. `:''}{chosen.notes} <a href={chosen.source_url} target="_blank" rel="noreferrer">Source</a> · reviewed {catalog?.reviewed}</p><strong>Check only the details unique to your installation</strong><ul>{chosen.adjustments.map(a=><li key={a}>{a}</li>)}</ul></>}<button disabled={!starter||status.connected||busy} onClick={()=>void useStarter()}>Use machine starter</button>{starter&&<button disabled={busy} onClick={()=>setGuided(!guided)}>{guided?'Show all machine settings':'Show relevant settings'}</button>}<p className="hint">Selection fills local settings only. No firmware writes, homing or motion. Read controller settings and verify coordinate references before use.</p></section>}
    <section className="controller-readback"><h3>Settings uploaded to controller</h3><button disabled={!status.connected||busy} onClick={()=>void onReadSettings()}>Read controller settings</button>
      {controllerSettings&&<><p className="hint">{controllerSettings.firmware.join(' · ')} · {Object.keys(controllerSettings.values).length} settings read. Import is a proposal; disconnect, review, Apply and save before reconnecting.</p><button disabled={status.connected||busy} onClick={()=>void useReadback()}>Use read settings in profile</button><details><summary>Readback values and warnings</summary><pre className="settings-values">{Object.entries(controllerSettings.values).map(([k,v])=>`$${k}=${v}`).join('\n')}</pre>{controllerSettings.warnings.map((w,i)=><p className="hint" key={i}>{w}</p>)}</details></>}
    </section>
    {section==='profile'&&<fieldset disabled={status.connected||busy}><label className="field"><span>Name</span><input value={p.name} onChange={e=>patch({name:e.target.value})}/></label><div className="field-grid">
      {!guided&&<><label className="field"><span>Controller dialect</span><select value={p.dialect} onChange={e=>patch({dialect:e.target.value as Profile['dialect']})}><option value="grblhal">grblHAL</option><option value="fluidnc">FluidNC</option><option value="grbl_1_1">GRBL 1.1</option></select></label>
      <label className="field"><span>Origin corner (layout metadata)</span><select value={p.origin_corner} onChange={e=>patch({origin_corner:e.target.value as Profile['origin_corner']})}>{['front_left','front_right','rear_left','rear_right'].map(v=><option key={v}>{v}</option>)}</select></label></>}
      {([['Bed X max (mm)','x_max'],['Bed Y max (mm)','y_max'],['Z min (mm)','z_min'],['Z max (mm)','z_max'],['Max feed (mm/min)','max_feed_rate'],['Max rapid (mm/min)','max_rapid_rate'],['Max spindle (RPM)','max_spindle_rpm']] as const).filter(([,key])=>!guided||((!key.startsWith("z_")||p.machine_options.has_z_axis)&&(key!=="max_spindle_rpm"||p.machine_options.spindle_enabled))).map(([label,key])=><NumberField key={key} label={label} value={p[key]} onChange={v=>patch({[key]:v})}/>)}
    </div><section className="machine-capabilities"><h3>Installed machine equipment</h3>
      <button onClick={()=>void useStarter('grbl-xy-shared')}>Use GRBL 1.1 XY laser preset</button>
      <label className="check"><input type="checkbox" checked={p.machine_options.laser_enabled} onChange={e=>options({laser_enabled:e.target.checked})}/>Laser module fitted</label>
      {p.machine_options.laser_enabled&&<label className="field"><span>Installed laser module</span><select aria-label="Installed laser module" value={p.machine_options.laser_module??''} onChange={e=>options({laser_module:e.target.value})}><option value="">Other / not specified (configure manually)</option>{catalog?.modules.map(m=><option key={m.id} value={m.id}>{m.name}</option>)}</select></label>}
      <label className="check"><input type="checkbox" checked={p.machine_options.spindle_enabled} onChange={e=>options({spindle_enabled:e.target.checked})}/>Spindle fitted</label>
      <label className="check"><input type="checkbox" checked={p.machine_options.has_z_axis} onChange={e=>options({has_z_axis:e.target.checked})}/>Z axis fitted</label>
      <label className="check"><input type="checkbox" checked={p.machine_options.estop_connected} onChange={e=>options({estop_connected:e.target.checked})}/>Physical E-stop connected</label>
      <label className="field"><span>Physical E-stop contact</span><select aria-label="Physical E-stop contact" value={p.machine_options.estop_contact} onChange={e=>options({estop_contact:e.target.value as 'NO'|'NC'})}><option value="NC">NC — normally closed</option><option value="NO">NO — normally open</option></select></label>
      <p className="hint">E-stop choices record your wiring; they do not invert controller pins, disable alarms or prove a safety circuit. Set and verify physical input polarity in the board/firmware configuration. Standard GRBL often uses Reset or independent power isolation, not a dedicated E-stop input.</p>
      <p className="hint">XY laser preset disables independent squaring and Z commands. Configure firmware for XY-only homing if it would otherwise seek a missing Z switch. Two X-end switches may share one reported X input; a shared Y drive is not independently squareable.</p>
    </section>{(!guided||p.dual_y.squaring_mode!=='Disabled')&&calibration}</fieldset>}
    {section==='switches'&&<><div className="section-intro"><h3>Press → observe → release</h3><p>Check each switch by hand with the machine stationary. A completed check requires both a triggered and a released signal in this session.</p></div>
      <div className="switch-grid">{relevantSignals.map(([axis,key])=>{const signal=fresh?limits[key]:null;const passed=proof[axis]?.released;return <div className={`switch-card ${signal===true?'triggered':''}`} key={axis} data-testid={`limit-${axis}`}><header><strong>{axis}</strong><span className={`signal ${signal===true?'triggered':signal===false?'clear':'unknown'}`}>{signal===true?'TRIGGERED':signal===false?'RELEASED':'UNREPORTED'}</span></header><p>{passed?'✓ Press & release verified':proof[axis]?.pressed?'Release the switch to finish':'Waiting for press / release'}</p>{status.connection==='Simulator'&&<button disabled={!fresh||busy} onClick={()=>void onAction('set_simulator_limit',{axis,triggered:signal!==true},true)}>{signal===true?'Release':'Press'} {axis} (simulate)</button>}</div>;})}</div>
      <p className="hint">Live telemetry · 8 Hz. Unreported inputs cannot be verified here. Standard GRBL often reports only shared Y, so independent Y2 requires controller/driver telemetry. No switch input is inferred from motor position.</p>
    </>}
    {section==='calibration'&&<><div className="gantry-illustration"><svg viewBox="0 0 520 190" role="img" aria-label="Gantry pull-off difference diagram"><path d="M90 35V155 M430 35V155" stroke="#64748b" strokeWidth="9"/><path d="M70 90H450" stroke="#64748b" strokeDasharray="5 5"/><path d={`M90 ${90-slope} L430 ${90+slope}`} stroke="#38bdf8" strokeWidth="12" strokeLinecap="round"/><circle cx="90" cy={90-slope} r="13" fill="#34d399"/><circle cx="430" cy={90+slope} r="13" fill="#34d399"/><text x="68" y="22">Y1</text><text x="410" y="22">Y2</text><text x="140" y="175">Δ pull-off {Number.isFinite(difference)?difference.toFixed(3):'—'} mm</text></svg><p>Illustration exaggerated. Offset difference is not a measurement of physical gantry squareness.</p></div><fieldset disabled={status.connected||busy}>{calibration}</fieldset>
      <div className="test-cycle"><div><h3>Test squaring cycle</h3><p className="hint">Runs the existing validated Home & Square sequence with the connected profile. Release all inputs first; preserve clear travel.</p>{unknown&&<label className="check"><input type="checkbox" checked={checkedUnknown} onChange={e=>setCheckedUnknown(e.target.checked)}/>Unreported inputs checked at the controller</label>}</div><span className={`cycle-result ${cycle==='Passed'?'success':''}`} role="status">{cycle}</span><button className="primary" disabled={!status.connected||busy||!released||status.state!=='Idle'} onClick={()=>void testCycle()}>Run test squaring cycle</button>{status.connected&&status.state==='Alarm'&&<button disabled={busy} onClick={()=>void onAction('send_mdi',{line:'$X'},true)}>Unlock ($X)</button>}</div>
    </>}
    </div><footer><button className="estop" aria-label="Emergency stop in setup" disabled={!status.connected} onClick={()=>void onAction('realtime_control',{action:'estop'})}>E-STOP</button><div className="footer-actions">{section!=='profile'&&<button onClick={()=>setSection(section==='calibration'?'switches':'profile')}>Back</button>}{section!=='calibration'&&<button onClick={()=>setSection(section==='profile'?'switches':'calibration')}>Next step →</button>}<button className="primary" disabled={status.connected||busy} onClick={()=>void onApply(p)}>Apply profile</button></div></footer>
  </section></div>;
}
