import { useEffect, useRef, useState } from "react";
import type { Layer, Path, Point, Preview, Profile, Status } from "./types";
import { formatRuntime } from "./format";
export type Tool="select"|"rectangle"|"circle"|"line";
interface Props {profile:Profile;layers:Layer[];selected:string;tool:Tool;preview:Preview|null;status:Status;locked:boolean;onAdd:(p:Path)=>void;onSelect:(id:string)=>void;onEdit:(id:string,path:number,index:number,p:Point)=>void}
type Camera={zoom:number;x:number;y:number;yaw:number};
type Handle={id:string;path:number;index:number;point:Point};
type Drag={start:Point;screen:Point;camera:Camera;moved:boolean;handle?:Handle;pan:boolean};
const initialCamera:Camera={zoom:1,x:0,y:0,yaw:Math.PI/4};
const elevation=Math.atan(1/Math.sqrt(2));
const brighten=(hex:string)=>{if(!/^#[0-9a-f]{6}$/i.test(hex))return '#93c5fd';const c=[1,3,5].map(i=>parseInt(hex.slice(i,i+2),16));const blend=c[0]*.2126+c[1]*.7152+c[2]*.0722<70?.55:.28;return `rgb(${c.map(v=>Math.round(v*(1-blend)+255*blend)).join(',')})`;};
export function WorkspaceCanvas({profile,layers,selected,tool,preview,status,locked,onAdd,onSelect,onEdit}:Props) {
  const canvas=useRef<HTMLCanvasElement>(null),host=useRef<HTMLDivElement>(null);
  const [size,setSize]=useState({w:640,h:700});const [camera,setCamera]=useState(initialCamera);
  const actual=useRef(initialCamera),target=useRef(initialCamera);
  const [iso,setIso]=useState(false),[fit,setFit]=useState<'bed'|'job'>('bed'),[depthScale,setDepthScale]=useState(4);
  const [grid,setGrid]=useState(1),[gridSnap,setGridSnap]=useState(true),[objectSnap,setObjectSnap]=useState(true),[showRapids,setShowRapids]=useState(true);
  const [draft,setDraft]=useState<Path|null>(null),[edit,setEdit]=useState<Handle|null>(null),[snapMark,setSnapMark]=useState<{point:Point;kind:string}|null>(null);
  const drag=useRef<Drag|null>(null),pointers=useRef(new Map<number,Point>()),pinch=useRef<{distance:number;mid:Point;camera:Camera}|null>(null);
  const wheel=useRef<(e:WheelEvent)=>void>(()=>{});
  useEffect(()=>{const el=canvas.current;if(!el)return;const handle=(e:WheelEvent)=>wheel.current(e);el.addEventListener('wheel',handle,{passive:false});return()=>el.removeEventListener('wheel',handle);},[]);
  useEffect(()=>{const observer=new ResizeObserver(([entry])=>setSize({w:entry.contentRect.width,h:entry.contentRect.height}));if(host.current)observer.observe(host.current);return()=>observer.disconnect();},[]);
  const reset=()=>{target.current={...initialCamera};};
  useEffect(()=>{reset();setFit('bed');},[profile.x_max,profile.y_max]);
  useEffect(()=>{if(tool!=='select')setIso(false);},[tool]);
  useEffect(()=>{let id=0;const tick=()=>{const a=actual.current,b=target.current;const different=Math.abs(a.zoom-b.zoom)+Math.abs(a.x-b.x)+Math.abs(a.y-b.y)+Math.abs(a.yaw-b.yaw)>0.001;if(different){const k=.24;const next={zoom:a.zoom+(b.zoom-a.zoom)*k,x:a.x+(b.x-a.x)*k,y:a.y+(b.y-a.y)*k,yaw:a.yaw+(b.yaw-a.yaw)*k};actual.current=next;setCamera(next);}id=requestAnimationFrame(tick);};id=requestAnimationFrame(tick);return()=>cancelAnimationFrame(id);},[]);
  const rawProject=(x:number,y:number,z=0):Point=>iso?{x:x*Math.cos(camera.yaw)-y*Math.sin(camera.yaw),y:-(x*Math.sin(camera.yaw)+y*Math.cos(camera.yaw))*Math.sin(elevation)-z*depthScale*Math.cos(elevation)}:{x,y:-y};
  let x0=0,x1=profile.x_max,y0=0,y1=profile.y_max,z0=preview?.z_bounds[0]??0,z1=preview?.z_bounds[1]??0;
  if(fit==='job'){
    const points=preview?.moves.length?preview.moves.flatMap(m=>[m.from,m.to]):layers.filter(l=>l.enabled).flatMap(l=>l.paths.flatMap(p=>p.map(v=>[v.x,v.y,0])));
    if(points.length){x0=Infinity;x1=-Infinity;y0=Infinity;y1=-Infinity;z0=Infinity;z1=-Infinity;for(const p of points){x0=Math.min(x0,p[0]);x1=Math.max(x1,p[0]);y0=Math.min(y0,p[1]);y1=Math.max(y1,p[1]);z0=Math.min(z0,p[2]);z1=Math.max(z1,p[2]);}}
  }
  const corners=[x0,x1].flatMap(x=>[y0,y1].flatMap(y=>[z0,z1].map(z=>rawProject(x,y,z))));
  const lo={x:Math.min(...corners.map(p=>p.x)),y:Math.min(...corners.map(p=>p.y))},hi={x:Math.max(...corners.map(p=>p.x)),y:Math.max(...corners.map(p=>p.y))};
  const scale=Math.max(.002,Math.min((size.w-120)/Math.max(hi.x-lo.x,5),(size.h-120)/Math.max(hi.y-lo.y,5)))*camera.zoom;
  const origin={x:size.w/2+camera.x-(lo.x+hi.x)/2*scale,y:size.h/2+camera.y-(lo.y+hi.y)/2*scale};
  const project=(x:number,y:number,z=0):Point=>{const p=rawProject(x,y,z);return{x:origin.x+p.x*scale,y:origin.y+p.y*scale};};
  const world=(p:Point):Point=>({x:(p.x-origin.x)/scale,y:(origin.y-p.y)/scale});
  const handles:Handle[]=[];
  if(!iso&&!locked){const l=layers.find(l=>l.id===selected);if(l){let count=0;for(let i=0;i<l.paths.length;i++){const p=l.paths[i];const closed=p.length>2&&p[0].x===p[p.length-1].x&&p[0].y===p[p.length-1].y;const stride=Math.max(1,Math.ceil(p.length/256));for(let j=0;j<p.length-(closed?1:0)&&count<256;j+=stride){handles.push({id:l.id,path:i,index:j,point:p[j]});count++;}}}}
  const snap=(point:Point,exclude?:Handle)=>{
    if(objectSnap){let best:Point|null=null,bestDistance=12;const s=project(point.x,point.y);
      for(const l of layers.filter(l=>l.enabled))for(let i=0;i<l.paths.length;i++)for(let j=0;j<l.paths[i].length;j++){
        if(exclude&&l.id===exclude.id&&i===exclude.path&&(j===exclude.index||(exclude.index===0&&j===l.paths[i].length-1)))continue;
        const p=l.paths[i][j],q=project(p.x,p.y),d=Math.hypot(q.x-s.x,q.y-s.y);if(d<bestDistance){best=p;bestDistance=d;}}
      if(best){setSnapMark({point:best,kind:'Endpoint snap'});return best;}
    }
    if(gridSnap){const p={x:Math.round(point.x/grid)*grid,y:Math.round(point.y/grid)*grid};setSnapMark({point:p,kind:`Grid ${grid} mm`});return p;}
    setSnapMark(null);return point;
  };
  const displayPath=(l:Layer,path:Path,index:number)=>{
    if(!edit||edit.id!==l.id||edit.path!==index)return path;
    const closed=path.length>2&&path[0].x===path[path.length-1].x&&path[0].y===path[path.length-1].y;
    return path.map((p,i)=>i===edit.index||(closed&&edit.index===0&&i===path.length-1)?edit.point:p);
  };
  useEffect(()=>{
    const el=canvas.current;if(!el)return;const dpr=window.devicePixelRatio||1;el.width=size.w*dpr;el.height=size.h*dpr;const ctx=el.getContext('2d');if(!ctx)return;
    ctx.scale(dpr,dpr);ctx.fillStyle='#0c121b';ctx.fillRect(0,0,size.w,size.h);
    const stroke=(path:Point[],color:string,width=1,dashed=false,fill?:string)=>{if(!path.length)return;ctx.beginPath();path.forEach((p,i)=>i?ctx.lineTo(p.x,p.y):ctx.moveTo(p.x,p.y));if(fill){ctx.fillStyle=fill;ctx.fill();}ctx.strokeStyle=color;ctx.lineWidth=width;ctx.setLineDash(dashed?[5,5]:[]);ctx.stroke();ctx.setLineDash([]);};
    const bed=[[0,0],[profile.x_max,0],[profile.x_max,profile.y_max],[0,profile.y_max],[0,0]].map(([x,y])=>project(x,y));stroke(bed,'#536278',1,false,'#111c29');
    const spacing=fit==='job'?Math.max(grid,Math.pow(10,Math.floor(Math.log10(Math.max(x1-x0,y1-y0)/8)))):camera.zoom>2?10:50;
    // Restrict lines to the visible job/bed extent so high zoom never builds an enormous grid.
    const gx0=fit==='job'?Math.max(0,Math.floor(x0/spacing)*spacing-spacing):0,gx1=fit==='job'?Math.min(profile.x_max,x1+spacing):profile.x_max;
    const gy0=fit==='job'?Math.max(0,Math.floor(y0/spacing)*spacing-spacing):0,gy1=fit==='job'?Math.min(profile.y_max,y1+spacing):profile.y_max;
    for(let i=0;i<=200&&gx0+i*spacing<=gx1;i++){const x=gx0+i*spacing;stroke([project(x,gy0),project(x,gy1)],'#233248');}
    for(let i=0;i<=200&&gy0+i*spacing<=gy1;i++){const y=gy0+i*spacing;stroke([project(gx0,y),project(gx1,y)],'#233248');}
    for(const l of layers){ctx.globalAlpha=l.enabled?1:.28;l.paths.forEach((p,i)=>stroke(displayPath(l,p,i).map(p=>project(p.x,p.y)),brighten(l.color),l.id===selected?2:1.3));}ctx.globalAlpha=1;
    if(preview){const groups=new Map<string,{path:Path2D;color:string;rapid:boolean}>();
      for(const m of preview.moves){if(m.rapid&&!showRapids)continue;const key=m.layer_id+(m.rapid?'-rapid':'-cut');let group=groups.get(key);if(!group){group={path:new Path2D(),color:m.rapid?'#8a9caf':brighten(layers.find(l=>l.id===m.layer_id)?.color??'#38bdf8'),rapid:m.rapid};groups.set(key,group);}const a=project(m.from[0],m.from[1],m.from[2]),b=project(m.to[0],m.to[1],m.to[2]);group.path.moveTo(a.x,a.y);group.path.lineTo(b.x,b.y);}
      for(const group of [...groups.values()].sort((a,b)=>Number(b.rapid)-Number(a.rapid))){ctx.strokeStyle=group.color;ctx.lineWidth=group.rapid?1:1.8;ctx.setLineDash(group.rapid?[6,5]:[]);ctx.stroke(group.path);}ctx.setLineDash([]);
    }
    if(draft)stroke(draft.map(p=>project(p.x,p.y)),'#f8fafc',1.5,true);
    for(const h of handles){const p=project(edit&&h.id===edit.id&&h.path===edit.path&&h.index===edit.index?edit.point.x:h.point.x,edit&&h.id===edit.id&&h.path===edit.path&&h.index===edit.index?edit.point.y:h.point.y);ctx.fillStyle='#0c121b';ctx.strokeStyle='#bae6fd';ctx.lineWidth=1.5;ctx.fillRect(p.x-4,p.y-4,8,8);ctx.strokeRect(p.x-4,p.y-4,8,8);}
    if(snapMark&&!iso){const p=project(snapMark.point.x,snapMark.point.y);ctx.strokeStyle='#fbbf24';ctx.lineWidth=1.5;ctx.beginPath();ctx.arc(p.x,p.y,9,0,Math.PI*2);ctx.stroke();ctx.fillStyle='#fde68a';ctx.font='12px monospace';ctx.fillText(snapMark.kind,p.x+14,p.y-12);}
    const zero=project(0,0);ctx.fillStyle='#cbd5e1';ctx.font='11px monospace';ctx.fillText('0,0',zero.x+7,zero.y+16);ctx.beginPath();ctx.arc(zero.x,zero.y,3,0,Math.PI*2);ctx.fill();
    if(status.connected){const p=project(status.wpos[0],status.wpos[1],status.wpos[2]);ctx.strokeStyle='#fb7185';ctx.lineWidth=1.8;ctx.beginPath();ctx.moveTo(p.x-13,p.y);ctx.lineTo(p.x+13,p.y);ctx.moveTo(p.x,p.y-13);ctx.lineTo(p.x,p.y+13);ctx.stroke();ctx.beginPath();ctx.arc(p.x,p.y,6,0,Math.PI*2);ctx.stroke();}
    const o={x:40,y:size.h-38};for(const [label,dx,dy,color] of [['X',24,iso?-12:0,'#fb7185'],['Y',iso?-24:0,-24,'#34d399'],...(iso?[['Z',0,-38,'#38bdf8']]:[])] as [string,number,number,string][]){stroke([o,{x:o.x+dx,y:o.y+dy}],color,2);ctx.fillStyle=color;ctx.fillText(label,o.x+dx+4,o.y+dy+2);}
  },[camera,size,profile,layers,selected,preview,status,draft,edit,snapMark,iso,fit,depthScale,grid,showRapids,locked]);
  const local=(e:React.PointerEvent<HTMLCanvasElement>):Point=>{const r=e.currentTarget.getBoundingClientRect();return{x:e.clientX-r.left,y:e.clientY-r.top};};
  const zoomAt=(ratio:number,point:Point,base=target.current)=>{const zoom=Math.min(24,Math.max(.25,base.zoom*ratio)),r=zoom/base.zoom;target.current={...base,zoom,x:r*base.x+(1-r)*(point.x-size.w/2),y:r*base.y+(1-r)*(point.y-size.h/2)};};
  wheel.current=e=>{e.preventDefault();const r=canvas.current?.getBoundingClientRect();const delta=e.deltaY*(e.deltaMode===1?16:e.deltaMode===2?size.h:1);if(r)zoomAt(Math.exp(-delta*.0015),{x:e.clientX-r.left,y:e.clientY-r.top});};
  const makePath=(a:Point,b:Point):Path=>{if(tool==='line')return[a,b];const x=Math.min(a.x,b.x),y=Math.min(a.y,b.y),w=Math.abs(a.x-b.x),h=Math.abs(a.y-b.y);if(tool==='rectangle')return[{x,y},{x:x+w,y},{x:x+w,y:y+h},{x,y:y+h},{x,y}];const r=Math.min(w,h)/2,cx=x+w/2,cy=y+h/2;const p=Array.from({length:64},(_,i)=>({x:cx+r*Math.cos(i*Math.PI/32),y:cy+r*Math.sin(i*Math.PI/32)}));return[...p,p[0]];};
  return <section className="workspace"><div className="workspace-heading"><div><span className="eyebrow">INSPECT BEFORE MOTION</span><h2>Workspace</h2></div><div className="view-toggle"><button aria-pressed={!iso} className={!iso?'active':''} onClick={()=>{setIso(false);reset();}}>2D Plan</button><button aria-pressed={iso} className={iso?'active':''} onClick={()=>{setIso(true);reset();}}>3D Isometric</button></div></div>
    <div className="workspace-tools"><div className="view-actions"><button onClick={()=>{setFit('bed');reset();}}>Fit bed</button><button disabled={!layers.length} onClick={()=>{setFit('job');reset();}}>Fit job</button><label><input type="checkbox" checked={showRapids} onChange={e=>setShowRapids(e.target.checked)}/>Rapids</label></div>{iso?<label>Depth display <select aria-label="Depth display scale" value={depthScale} onChange={e=>setDepthScale(+e.target.value)}>{[1,2,4,8].map(v=><option key={v} value={v}>Z ×{v}</option>)}</select></label>:<div className="snap-controls"><label><input type="checkbox" checked={gridSnap} onChange={e=>setGridSnap(e.target.checked)}/>Grid</label><select aria-label="Grid snap size" value={grid} onChange={e=>setGrid(+e.target.value)}>{[.1,1,5,10].map(v=><option key={v} value={v}>{v} mm</option>)}</select><label><input type="checkbox" checked={objectSnap} onChange={e=>setObjectSnap(e.target.checked)}/>Objects</label></div>}</div>
    <div className="canvas-host" ref={host}><canvas ref={canvas} tabIndex={0} aria-label="Machine bed and vector workspace" data-view={iso?'3d':'2d'} style={{width:size.w,height:size.h,cursor:tool==='select'?'grab':'crosshair'}} onContextMenu={e=>e.preventDefault()}
      onPointerDown={e=>{e.currentTarget.focus();const screen=local(e);e.currentTarget.setPointerCapture(e.pointerId);pointers.current.set(e.pointerId,screen);if(pointers.current.size===2){const [a,b]=[...pointers.current.values()];pinch.current={distance:Math.hypot(a.x-b.x,a.y-b.y),mid:{x:(a.x+b.x)/2,y:(a.y+b.y)/2},camera:{...actual.current}};drag.current=null;setEdit(null);setDraft(null);return;}target.current={...actual.current};let handle:Handle|undefined;let nearest=14;if(tool==='select')for(const h of handles){const q=project(h.point.x,h.point.y),d=Math.hypot(q.x-screen.x,q.y-screen.y);if(d<nearest){nearest=d;handle=h;}}drag.current={start:tool==='select'?world(screen):snap(world(screen)),screen,camera:{...actual.current},moved:false,handle,pan:e.shiftKey||e.button===1};}}
      onPointerMove={e=>{const screen=local(e);if(pointers.current.has(e.pointerId))pointers.current.set(e.pointerId,screen);if(pinch.current&&pointers.current.size===2){const[a,b]=[...pointers.current.values()],mid={x:(a.x+b.x)/2,y:(a.y+b.y)/2};zoomAt(Math.hypot(a.x-b.x,a.y-b.y)/Math.max(1,pinch.current.distance),pinch.current.mid,pinch.current.camera);target.current.x+=mid.x-pinch.current.mid.x;target.current.y+=mid.y-pinch.current.mid.y;return;}const d=drag.current;if(!d)return;d.moved||=Math.hypot(screen.x-d.screen.x,screen.y-d.screen.y)>3;if(d.handle&&!locked){setEdit({...d.handle,point:snap(world(screen),d.handle)});}else if(tool==='select'){if(iso&&!d.pan)target.current={...d.camera,yaw:d.camera.yaw+(screen.x-d.screen.x)*.008};else target.current={...d.camera,x:d.camera.x+screen.x-d.screen.x,y:d.camera.y+screen.y-d.screen.y};}else if(!locked)setDraft(makePath(d.start,snap(world(screen))));}}
      onPointerCancel={e=>{pointers.current.delete(e.pointerId);pinch.current=null;drag.current=null;setDraft(null);setEdit(null);setSnapMark(null);}}
      onPointerUp={e=>{pointers.current.delete(e.pointerId);if(pinch.current){pinch.current=null;drag.current=null;return;}const d=drag.current;drag.current=null;if(!d)return;if(d.handle&&d.moved&&!locked)onEdit(d.handle.id,d.handle.path,d.handle.index,snap(world(local(e)),d.handle));else if(tool!=='select'&&d.moved&&!locked)onAdd(makePath(d.start,snap(world(local(e)))));else if(tool==='select'&&!d.moved&&!iso){const p=world(local(e));const hit=[...layers].reverse().find(l=>l.paths.some(path=>{let minX=Infinity,maxX=-Infinity,minY=Infinity,maxY=-Infinity;for(const v of path){minX=Math.min(minX,v.x);maxX=Math.max(maxX,v.x);minY=Math.min(minY,v.y);maxY=Math.max(maxY,v.y);}return p.x>=minX-6/scale&&p.x<=maxX+6/scale&&p.y>=minY-6/scale&&p.y<=maxY+6/scale;}));if(hit)onSelect(hit.id);}setEdit(null);setDraft(null);setSnapMark(null);}}/>
      <div className="canvas-overlay"><span>{profile.x_max} × {profile.y_max} mm</span>{preview?<span>≈ {formatRuntime(preview.estimated_seconds)} motion · Z {preview.z_bounds[0].toFixed(2)} → {preview.z_bounds[1].toFixed(2)} mm{iso?` · display Z ×${depthScale}`:''}</span>:<span>Generate a preview to inspect depths & runtime</span>}</div>
    </div><footer className="canvas-footer"><span>{iso?'Drag to orbit · Shift-drag to pan · pinch / wheel to zoom':tool==='select'?'Drag to pan · drag vertex handles to edit · pinch / wheel to zoom':`Drag to draw ${tool} · ${gridSnap?grid+' mm grid':'free placement'}`}</span><span>Solid: layer cuts · dashed: G0 · {(camera.zoom*100).toFixed(0)}%</span></footer>
  </section>;
}
