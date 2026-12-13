// Test-only page served by Vite, excluded from the application build entrypoint.
import { useState } from 'react';
import { createRoot } from 'react-dom/client';
import { mockIPC } from '@tauri-apps/api/mocks';
import { emit } from '@tauri-apps/api/event';
import { AppUpdates } from '../src/AppUpdates';
import '../src/style.css';

const calls: unknown[] = [];
const checks: string[] = [];
Object.assign(window, { isTauri: true, updateTest: { calls, checks, offline: false } });
mockIPC(async (command, args) => {
  if (command === 'check_for_updates') {
    checks.push(command);
    if ((window as unknown as { updateTest: { offline: boolean } }).updateTest.offline) throw new Error('Offline: keep working and retry later');
    return { current_version: '0.1.0', version: '99.0.0', notes: 'Test release <script>never executed</script>' };
  }
  if (command === 'install_update') {
    calls.push(args);
    await emit('update-progress', { phase: 'downloading', downloaded: 1048576, total: 2097152 });
    await new Promise(resolve => setTimeout(resolve, 300));
    throw new Error('Test verification failure: nothing installed');
  }
}, { shouldMockEvents: true });
function Harness() {
  const [connected, setConnected] = useState(false);
  const [, setModal] = useState(false);
  return <><button onClick={() => setConnected(v => !v)}>Toggle connection</button><AppUpdates connected={connected} busy={false} onModal={setModal} onStop={() => {}} /></>;
}
createRoot(document.getElementById('root')!).render(<Harness />);
