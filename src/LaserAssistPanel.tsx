import { useEffect, useState } from 'react';
import type { Layer, Profile, Status } from './types';
import { NumberField } from './LayerEditor';

type Item={layer_id:string;path_index:number};
type Props={profile:Profile;layers:Layer[];selected:string;status:Status;pending:boolean;action:(command:string,args?:Record<string,unknown>,long?:boolean)=>Promise<void>};
export function LaserAssistPanel({profile,layers,selected,status,pending,action}:Props){
  const [power,setPower]=useState(1),[feed,setFeed]=useState(600),[seconds,setSeconds]=useState(1);
  const [scope,setScope]=useState('project'),[mode,setMode]=useState('rectangle'),[items,setItems]=useState<Item[]>([]),[checked,setChecked]=useState(false);
  useEffect(()=>{setChecked(false);setFeed(f=>Math.min(f,profile.max_feed_rate));},[profile,status.connection]);
  useEffect(()=>{if(!status.connected||status.state==='Alarm')setChecked(false);},[status.connected,status.state]);
  if(!profile.machine_options.laser_enabled)return null;
  const ready=status.connected&&status.homed&&status.state==='Idle'&&!status.busy&&!pending;
  const validItems=items.filter(item=>layers.some(l=>l.enabled&&l.id===item.layer_id&&item.path_index<l.paths.length));
  const fire=(frame:boolean)=>void action('laser_assist',{layers:frame?layers:[],request:frame?{selected_ids:null,selected_items:scope==='selected'?validItems:null,mode,power_percent:power,feed}:null,powerPercent:power,seconds,acknowledged:checked},true);
  return <section className="panel laser-assist"><header><h2>Laser alignment &amp; frame</h2><span>LOW POWER</span></header><details><summary className="assist-toggle">Center / frame controls</summary><div className="assist-body">
    <p className="hint">Requires homing and verified $13=0, $30=1000, $31=0 read from the controller. Low power can still burn and injure eyes. Uses current machine Z; no focus move.</p>
    <div className="field-grid"><NumberField label="Alignment power (%)" value={power} min={0.1} max={5} step={0.1} onChange={setPower}/><NumberField label="Frame feed (mm/min)" value={feed} min={0.0001} max={profile.max_feed_rate} onChange={setFeed}/><NumberField label="Center pulse (seconds)" value={seconds} min={0.1} max={5} step={0.1} onChange={setSeconds}/><label className="field"><span>Frame shape</span><select aria-label="Frame shape" value={mode} onChange={e=>setMode(e.target.value)}><option value="rectangle">Bounding rectangle</option><option value="outlines">Actual outlines</option></select></label><label className="field"><span>Frame scope</span><select aria-label="Frame scope" value={scope} onChange={e=>setScope(e.target.value)}><option value="project">Whole enabled project</option><option value="selected">Selected items</option></select></label></div>
    {scope==='selected'&&<details open><summary>{validItems.length} selected items</summary><button disabled={!selected||pending||status.busy} onClick={()=>setItems(layers.filter(l=>l.enabled&&l.id===selected).flatMap(l=>l.paths.map((_,path_index)=>({layer_id:l.id,path_index}))))}>Use selected layer</button><div className="frame-items">{layers.filter(l=>l.enabled).flatMap(l=>l.paths.map((_,path_index)=>{const has=validItems.some(item=>item.layer_id===l.id&&item.path_index===path_index);return <label className="check" key={`${l.id}:${path_index}`}><input type="checkbox" checked={has} disabled={pending||status.busy} onChange={e=>setItems(e.target.checked?[...validItems,{layer_id:l.id,path_index}]:validItems.filter(item=>item.layer_id!==l.id||item.path_index!==path_index))}/>{l.name} — item {path_index+1}</label>;}))}</div></details>}
    <label className="check"><input aria-label="Laser alignment safety confirmed" type="checkbox" checked={checked} onChange={e=>setChecked(e.target.checked)}/>Laser output/scale verified; guarded area and material ready.</label>
    <div className="action-grid"><button disabled={!ready||!checked} onClick={()=>fire(false)}>Center beam pulse</button><button disabled={!ready||!checked||!layers.some(l=>l.enabled)||scope==='selected'&&!validItems.length} onClick={()=>fire(true)}>Frame {scope==='selected'?'selected items':'project'}</button><button className="estop" disabled={!status.connected} onClick={()=>void action('realtime_control',{action:'estop'})}>Stop beam / reset</button></div>
    <p className="hint">Pulse ends automatically. Frame is one pass, maximum 120 seconds. Stop beam resets the controller and requires homing again. Frame follows source geometry, not cutter offsets.</p>
  </div></details></section>;
}
