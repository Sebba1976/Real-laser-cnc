import {useEffect,useState} from 'react';
import {invoke} from '@tauri-apps/api/core';
import type {Profile,StarterCatalog,LaserPreset} from './types';
export function StarterRecipePicker({profile,focusZ,disabled,onChoose}:{profile:Profile;focusZ:number;disabled:boolean;onChoose:(preset:LaserPreset)=>void}){
  const [catalog,setCatalog]=useState<StarterCatalog|null>(null),[id,setId]=useState(''),[error,setError]=useState(''),[working,setWorking]=useState(false);
  useEffect(()=>{let live=true;void invoke<StarterCatalog>('starter_catalog').then(c=>{if(live)setCatalog(c);}).catch(e=>{if(live)setError(String(e));});return()=>{live=false;};},[]);
  const module=profile.machine_options.laser_module??'';
  const list=catalog?.materials.filter(m=>!module||!m.module_id||m.module_id===module)??[];
  const recipe=list.find(m=>m.id===id),matches=recipe?.module_id===''||recipe?.module_id===module;
  const use=async()=>{setError('');setWorking(true);try{onChoose(await invoke<LaserPreset>('laser_preset_from_starter',{id,profile,focusZ}));}catch(e){setError(String(e));}finally{setWorking(false);}};
  return <details className="starter-recipe"><summary>Manufacturer material starters</summary><p className="hint">Choose your installed module once in Machine Setup. These published starting points fill speed, power and passes; retain your focus height and test an offcut. They do not start the laser.</p><label className="field"><span>Material / thickness / module</span><select aria-label="Manufacturer material starter" disabled={disabled||working} value={id} onChange={e=>setId(e.target.value)}><option value="">Choose a sourced starter…</option>{list.map(m=><option key={m.id} value={m.id}>{m.name}</option>)}</select></label>{recipe&&<><p className="hint">{recipe.speed} mm/min · {recipe.power_percent}% · {recipe.passes} pass · {recipe.power_mode==="Constant"?"M3 constant":"M4 dynamic"}. {recipe.notes} <a href={recipe.source_url} target="_blank" rel="noreferrer">Manufacturer source</a> · reviewed {catalog?.reviewed}.</p>{!matches&&<p className="hint">Select the matching installed laser module in Machine Setup before using these values. Optical wattage alone is not a module identity.</p>}</>}<button disabled={disabled||working||!recipe||!matches} onClick={()=>void use()}>Use and review starter settings</button>{error&&<p role="alert" className="notice">{error}</p>}</details>;
}
