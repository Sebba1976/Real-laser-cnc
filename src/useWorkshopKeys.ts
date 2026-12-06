import { useEffect, useRef } from "react";
import type { Status } from "./types";
type Action=(cmd:string,args?:Record<string,unknown>,long?:boolean)=>Promise<void>;
export function useWorkshopKeys(status:Status,pending:boolean,modal:boolean,step:number,feed:number,action:Action) {
  const current=useRef({status,pending,modal,step,feed,action});current.current={status,pending,modal,step,feed,action};
  useEffect(()=>{
    const keydown=(e:KeyboardEvent)=>{
      if(e.defaultPrevented||e.repeat||e.altKey||e.ctrlKey||e.metaKey)return;
      const target=e.target;
      if(target instanceof Element && target.closest('input,textarea,select,[contenteditable="true"],[role="textbox"],[role="spinbutton"]'))return;
      const s=current.current;if(!s.status.connected)return;
      if(e.key==="Escape") {e.preventDefault();void s.action("realtime_control",{action:"estop"});return;}
      if(e.code==="Space") {e.preventDefault();void s.action("realtime_control",{action:s.status.state==="Hold"?"resume":"hold"});return;}
      const direction:Record<string,[string,number]>={ArrowRight:["X",1],ArrowLeft:["X",-1],ArrowUp:["Y",1],ArrowDown:["Y",-1],PageUp:["Z",1],PageDown:["Z",-1]};
      const jog=direction[e.key];if(!jog||s.modal)return;
      e.preventDefault();if(s.pending||s.status.busy||!s.status.homed||s.status.state!=="Idle")return;
      void s.action("jog_machine",{axis:jog[0],distance:jog[1]*s.step,feed:s.feed},true);
    };
    window.addEventListener("keydown",keydown);return()=>window.removeEventListener("keydown",keydown);
  },[]);
}
