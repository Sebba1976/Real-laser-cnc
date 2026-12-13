import { test, expect, chromium } from '@playwright/test';

test('startup updater notice, deferral, connection guard, consent, progress and offline recovery', async () => {
  const browser = await chromium.launch({ channel: 'msedge', headless: true });
  try {
    const page = await browser.newPage();
    await page.goto('http://127.0.0.1:1420/tests/updater-harness.html');
    await expect(page.getByRole('status')).toContainText('Update available: 99.0.0');
    await page.getByRole('button', { name: 'Review update', exact: true }).click();
    const dialog = page.getByRole('dialog', { name: 'Application update', exact: true });
    await expect(dialog).toContainText('99.0.0');
    await expect(dialog).toContainText('<script>never executed</script>');
    await dialog.getByRole('button', { name: 'Later', exact: true }).click();
    expect(await page.evaluate(() => (window as unknown as { updateTest: { calls: unknown[] } }).updateTest.calls)).toEqual([]);
    await page.getByRole('button', { name: 'Toggle connection', exact: true }).click();
    await page.getByRole('button', { name: 'Check for updates', exact: true }).click();
    await expect(dialog.getByRole('button', { name: 'Download, install & restart', exact: true })).toBeDisabled();
    await expect(dialog.getByRole('button', { name: 'E-STOP', exact: true })).toBeEnabled();
    await dialog.getByRole('button', { name: 'Later', exact: true }).click();
    await page.getByRole('button', { name: 'Toggle connection', exact: true }).click();
    await page.getByRole('button', { name: 'Check for updates', exact: true }).click();
    await dialog.getByRole('button', { name: 'Download, install & restart', exact: true }).click();
    await expect(dialog.getByRole('progressbar')).toHaveAttribute('value', '1048576');
    await expect(dialog.getByRole('alert')).toContainText('nothing installed');
    expect(await page.evaluate(() => (window as unknown as { updateTest: { calls: unknown[] } }).updateTest.calls)).toEqual([{ version: '99.0.0', confirmed: true }]);
    await dialog.getByRole('button', { name: 'Later', exact: true }).click();
    await page.evaluate(() => { (window as unknown as { updateTest: { offline: boolean } }).updateTest.offline = true; });
    await page.getByRole('button', { name: 'Check for updates', exact: true }).click();
    await expect(dialog.getByRole('alert')).toContainText('Offline');
    await dialog.getByRole('button', { name: 'Later', exact: true }).click();
    await expect(page.getByRole('button', { name: 'Toggle connection', exact: true })).toBeEnabled();
  } finally { await browser.close(); }
});
