import { useEffect, type RefObject } from "react";
export function useDialogFocus(ref:RefObject<HTMLElement>) {
  useEffect(()=>{
    const root=ref.current;if(!root)return;const previous=document.activeElement;root.focus();
    const trap=(e:KeyboardEvent)=>{
      if(e.key!=="Tab")return;
      const items=Array.from(root.querySelectorAll<HTMLElement>('button:not(:disabled),input:not(:disabled),select:not(:disabled),textarea:not(:disabled),[tabindex="0"]')).filter(el=>el.getClientRects().length);
      if(!items.length){e.preventDefault();root.focus();return;}
      const index=items.indexOf(document.activeElement as HTMLElement);
      if(e.shiftKey&&index<=0){e.preventDefault();items[items.length-1].focus();}
      else if(!e.shiftKey&&(index===items.length-1||index<0)){e.preventDefault();items[0].focus();}
    };
    root.addEventListener("keydown",trap);return()=>{root.removeEventListener("keydown",trap);if(previous instanceof HTMLElement&&previous.isConnected)previous.focus();};
  },[ref]);
}
