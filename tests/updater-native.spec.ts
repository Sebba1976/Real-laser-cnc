import { test, expect, chromium } from '@playwright/test';

test('native updater rejects missing consent and any connected machine before downloading', async () => {
  const browser = await chromium.connectOverCDP(process.env.CNCL_CDP_URL ?? 'http://127.0.0.1:9222');
  const page = browser.contexts()[0].pages().find(p => p.url().includes(':1420'));
  if (!page) throw new Error('Native WebView missing');
  const refuse = (confirmed: boolean) => page.evaluate(async confirmed => {
    const internals = (window as unknown as { __TAURI_INTERNALS__: { invoke: (cmd: string, args?: unknown) => Promise<unknown> } }).__TAURI_INTERNALS__;
    try { await internals.invoke('install_update', { version: '99.0.0', confirmed }); return ''; }
    catch (e) { return String(e); }
  }, confirmed);
  try {
    await page.reload();
    await expect(page.getByRole('button', { name: 'Connect', exact: true })).toBeEnabled();
    expect(await refuse(false)).toContain('Confirm download');
    await page.getByRole('button', { name: 'Connect', exact: true }).click();
    await expect(page.getByRole('button', { name: 'Disconnect', exact: true })).toBeEnabled();
    expect(await refuse(true)).toContain('disconnect');
    await page.getByRole('button', { name: 'Check for updates', exact: true }).click();
    const dialog = page.getByRole('dialog', { name: 'Application update', exact: true });
    await expect(dialog.getByRole('button', { name: 'E-STOP', exact: true })).toBeEnabled();
    await dialog.getByRole('button', { name: 'Later', exact: true }).click();
    await page.getByRole('button', { name: 'Disconnect', exact: true }).click();
  } finally {
    await page.evaluate(async () => {
      const internals = (window as unknown as { __TAURI_INTERNALS__: { invoke: (cmd: string, args?: unknown) => Promise<unknown> } }).__TAURI_INTERNALS__;
      const s = await internals.invoke('machine_status') as { connected: boolean; connection: string };
      if (s.connected && s.connection === 'Simulator') await internals.invoke('disconnect_machine');
    });
    await page.reload();
    await browser.close();
  }
});
