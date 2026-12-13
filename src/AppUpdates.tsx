import { useEffect, useRef, useState } from "react";
import { invoke, isTauri } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { useDialogFocus } from "./useDialogFocus";

type Info = { current_version: string; version: string | null; notes: string | null };
type Progress = { phase: "downloading" | "installing"; downloaded: number; total: number | null };

export function AppUpdates({ connected, busy, onModal, onStop }: { connected: boolean; busy: boolean; onModal: (open: boolean) => void; onStop: () => void }) {
  const [info, setInfo] = useState<Info | null>(null);
  const [checking, setChecking] = useState(false), [open, setOpen] = useState(false);
  const [error, setError] = useState(""), [installing, setInstalling] = useState(false);
  const [progress, setProgress] = useState<Progress | null>(null), [dismissed, setDismissed] = useState(false);
  const mounted = useRef(false), checkingRef = useRef(false), installingRef = useRef(false);
  const check = async () => {
    if (checkingRef.current || installingRef.current || !isTauri()) return;
    checkingRef.current = true; setChecking(true); setError("");
    try {
      const next = await invoke<Info>("check_for_updates");
      if (mounted.current) { setInfo(next); setDismissed(false); }
    } catch (e) { if (mounted.current) { setInfo(null); setError(String(e)); } }
    finally { checkingRef.current = false; if (mounted.current) setChecking(false); }
  };
  useEffect(() => {
    mounted.current = true;
    let unlisten: (() => void) | undefined;
    if (isTauri()) {
      void listen<Progress>("update-progress", e => { if (mounted.current) setProgress(e.payload); }).then(f => { if (mounted.current) unlisten = f; else f(); }).catch(e => { if (mounted.current) setError(String(e)); });
      void check();
    }
    return () => { mounted.current = false; unlisten?.(); };
  }, []);
  useEffect(() => { onModal(open); return () => onModal(false); }, [open, onModal]);
  const install = async () => {
    if (!info?.version || connected || busy || installingRef.current) return;
    installingRef.current = true; setInstalling(true); setError(""); setProgress(null);
    try { await invoke("install_update", { version: info.version, confirmed: true }); }
    catch (e) { if (mounted.current) setError(String(e)); }
    finally { installingRef.current = false; if (mounted.current) setInstalling(false); }
  };
  return <>
    <div className="update-strip" aria-label="Application updates">
      <span role="status">{checking ? "Checking Latest Build…" : info?.version && !dismissed ? `Update available: ${info.version}` : error ? "Update check unavailable — you can keep working" : info ? `Version ${info.current_version}${info.version ? "" : " · Up to date"}` : "Application updates"}</span>
      {info?.version && !dismissed && <><button onClick={() => setOpen(true)}>Review update</button><button onClick={() => setDismissed(true)}>Later</button></>}
      <button disabled={checking || installing || !isTauri()} onClick={() => { setOpen(true); void check(); }}>Check for updates</button>
    </div>
    {open && <UpdateDialog info={info} checking={checking} error={error} blocked={connected || busy} connected={connected} onStop={onStop} installing={installing} progress={progress} onClose={() => { if (!installing) { setOpen(false); setDismissed(true); } }} onInstall={() => void install()} />}
  </>;
}

function UpdateDialog({ info, checking, error, blocked, connected, onStop, installing, progress, onClose, onInstall }: {
  info: Info | null; checking: boolean; error: string; blocked: boolean; connected: boolean; onStop: () => void; installing: boolean; progress: Progress | null; onClose: () => void; onInstall: () => void;
}) {
  const root = useRef<HTMLElement>(null);
  useDialogFocus(root);
  return <div className="modal-backdrop"><section ref={root} tabIndex={-1} className="modal update-modal" role="dialog" aria-modal="true" aria-label="Application update">
    <header><h2>Application update</h2><button disabled={installing} onClick={onClose}>Close</button></header>
    <p>Source: Sebba1976/Real-laser-cnc · Latest Build (prerelease)</p>
    {checking ? <p role="status">Checking for a newer version…</p> : info && <p>Installed: <strong>{info.current_version}</strong> · {info.version ? <>Available: <strong>{info.version}</strong></> : "You are up to date."}</p>}
    {info?.version && <>
      {info.notes && <pre className="update-notes">{info.notes}</pre>}
      <p>Save or export your work first. Confirming downloads a signed installer, verifies it, and closes the app to install the update. You may see an operating system permission prompt. Reopen the app if it does not restart automatically.</p>
      {blocked && <p className="notice" role="status">Stop any job and disconnect the machine before installing.</p>}
    </>}
    {installing && <div role="status"><p>{progress?.phase === "installing" ? "Signature verified · Starting installer…" : `Downloading and verifying… ${progress ? `${(progress.downloaded / 1048576).toFixed(1)} MiB` : ""}`}</p><progress aria-label="Update download" max={progress?.total || undefined} value={progress?.total ? progress.downloaded : undefined} /></div>}
    {error && <p className="notice" role="alert">{error}</p>}
    <footer>{connected && <button className="estop" onClick={onStop}>E-STOP</button>}<button disabled={installing} onClick={onClose}>Later</button>{info?.version && <button className="primary" disabled={blocked || checking || installing} onClick={onInstall}>Download, install &amp; restart</button>}</footer>
  </section></div>;
}
