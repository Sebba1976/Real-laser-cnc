import {test,expect,chromium} from '@playwright/test';
import path from 'node:path';

test('native laser library: colored recipes, persistence, portable import and ordered operations',async()=>{
  const browser=await chromium.connectOverCDP(process.env.CNCL_CDP_URL??'http://127.0.0.1:9222');
  const page=browser.contexts()[0].pages().find(p=>p.url().includes(':1420'));
  if(!page)throw new Error('Running native Tauri WebView was not found');
  const errors:string[]=[];page.on('pageerror',e=>errors.push(e.message));
  const stamp=Date.now(),name=`Native preset ${stamp}`,importName=`Imported preset ${stamp}`;
  try {
    await page.reload();await expect(page.getByRole('button',{name:'Connect',exact:true})).toBeEnabled();
    await page.getByLabel('Vector file',{exact:true}).setInputFiles(path.resolve('src-tauri/tests/fixtures/square.svg'));
    await page.getByRole('button',{name:'Apply preset Vector engrave — example',exact:true}).click();
    await expect(page.getByLabel('Layer operation',{exact:true})).toHaveValue('Engrave');await expect(page.getByLabel('Max power (%)',{exact:true})).toHaveValue('10');await expect(page.getByLabel('Layer color',{exact:true})).toHaveValue('#38bdf8');
    await page.getByRole('button',{name:'Laser profile library',exact:true}).click();
    const library=page.getByRole('dialog',{name:'Laser profile library',exact:true});
    await library.getByRole('button',{name:'Create from selected layer',exact:true}).click();
    await library.getByLabel('Laser profile name',{exact:true}).fill(name);await library.getByLabel('Preset material',{exact:true}).fill('Native test material');await library.getByLabel('Material thickness (mm, optional)',{exact:true}).fill('3');
    await library.getByLabel('Speed (mm/min)',{exact:true}).fill('900');await library.getByLabel('Max power (%)',{exact:true}).fill('12');await library.getByLabel('Passes',{exact:true}).fill('2');
    await library.getByRole('button',{name:'Save as new profile',exact:true}).click();await expect(library.getByRole('status')).toContainText('Saved locally');
    await library.getByRole('button',{name:'Apply to selected layer',exact:true}).click();await expect(page.getByLabel('Max power (%)',{exact:true})).toHaveValue('12');
    await page.getByRole('button',{name:'G-Code Preview / Export',exact:true}).click();let preview=page.getByRole('dialog',{name:'G-code preview',exact:true});await expect(preview).toContainText('F900.0000 S120');await expect(preview).toContainText('Laser pass 2/2');await preview.getByRole('button',{name:'Close',exact:true}).click();
    await page.getByRole('button',{name:'Laser profile library',exact:true}).click();await library.getByLabel('Search laser profiles',{exact:true}).fill(name);await library.getByRole('group',{name:'Saved laser profiles'}).getByRole('button').filter({hasText:name}).click();
    await library.getByLabel('Max power (%)',{exact:true}).fill('18');await library.getByRole('button',{name:'Update stored profile',exact:true}).click();await expect(library.getByRole('status')).toContainText('Saved locally');await library.getByRole('button',{name:'Close',exact:true}).click();
    await expect(page.getByLabel('Max power (%)',{exact:true})).toHaveValue('12');
    await page.reload();await expect(page.getByRole('button',{name:'Laser profile library',exact:true})).toBeEnabled();
    await page.getByRole('button',{name:'Laser profile library',exact:true}).click();await library.getByLabel('Search laser profiles',{exact:true}).fill(name);await library.getByRole('group',{name:'Saved laser profiles'}).getByRole('button').filter({hasText:name}).click();await expect(library.getByLabel('Max power (%)',{exact:true})).toHaveValue('18');await expect(library.getByLabel('Preset material',{exact:true})).toHaveValue('Native test material');
    const imported={schema_version:1,presets:[{id:`native-import-${stamp}`,name:importName,material:'Native imported material',thickness_mm:null,notes:'Automated simulator test only',color:'#f97316',machine_scope:null,operation:{mode:'laser',kind:'Cut',power_percent:20,speed:600,passes:1,z_focus_offset:0,power_mode:'Dynamic'}}]};
    await library.getByLabel('Laser library file',{exact:true}).setInputFiles({name:'laser-presets.json',mimeType:'application/json',buffer:Buffer.from(JSON.stringify(imported))});await expect(library.getByRole('status')).toContainText('Imported custom profiles');
    await library.getByLabel('Search laser profiles',{exact:true}).fill(importName);await library.getByRole('group',{name:'Saved laser profiles'}).getByRole('button').filter({hasText:importName}).click();await library.getByRole('button',{name:'New preset layer',exact:true}).click();
    await expect(page.getByLabel(`Enable ${importName}`,{exact:true})).not.toBeChecked();
    const canvas=page.getByLabel('Machine bed and vector workspace');const box=await canvas.boundingBox();if(!box)throw new Error('Canvas missing');await page.getByRole('button',{name:'Rectangle',exact:true}).click();const x=box.x+box.width*.48,y=box.y+box.height*.45;await page.mouse.move(x,y);await page.mouse.down();await page.mouse.move(x+24,y+24,{steps:4});await page.mouse.up();await expect(page.getByLabel(`Enable ${importName}`,{exact:true})).toBeChecked();
    await page.getByRole('button',{name:'Laser profile library',exact:true}).click();await library.getByLabel('Search laser profiles',{exact:true}).fill('Vector engrave — example');await library.getByRole('group',{name:'Saved laser profiles'}).getByRole('button').filter({hasText:'Vector engrave — example'}).click();await library.getByRole('button',{name:'Copy geometry to preset layer',exact:true}).click();await page.getByRole('button',{name:'Move layer earlier',exact:true}).click();
    await expect(page.locator('.statusbar')).toContainText('2 paths');await page.getByRole('button',{name:'G-Code Preview / Export',exact:true}).click();preview=page.getByRole('dialog',{name:'G-code preview',exact:true});const code=await preview.innerText();expect(code.indexOf('F1500.0000 S100')).toBeLessThan(code.indexOf('F600.0000 S200'));await preview.getByRole('button',{name:'Close',exact:true}).click();
    await page.getByLabel('Connection type',{exact:true}).selectOption('simulator');await page.getByRole('button',{name:'Connect',exact:true}).click();await page.getByRole('button',{name:'Home & Square Gantry',exact:true}).click();await page.getByRole('button',{name:'Run Job',exact:true}).click();const review=page.getByRole('dialog',{name:'Pre-run safety review'});await review.getByLabel('Mode and Z travel reviewed').check();await review.getByLabel('Work area and tooling ready').check();await review.getByRole('button',{name:'Start validated job'}).click();await expect(page.getByLabel('Controller console',{exact:true})).toContainText('Job complete — controller Idle');await page.getByRole('button',{name:'Disconnect',exact:true}).click();
    // Remove only the uniquely named entries created by this test.
    for(const entry of [name,importName]){await page.getByRole('button',{name:'Laser profile library',exact:true}).click();await library.getByLabel('Search laser profiles',{exact:true}).fill(entry);await library.getByRole('group',{name:'Saved laser profiles'}).getByRole('button').filter({hasText:entry}).click();await library.getByRole('button',{name:'Delete profile',exact:true}).click();await library.getByRole('button',{name:'Confirm delete profile',exact:true}).click();await expect(library.getByRole('group',{name:'Saved laser profiles'}).getByRole('button').filter({hasText:entry})).toHaveCount(0);await library.getByRole('button',{name:'Close',exact:true}).click();}
    expect(errors).toEqual([]);await page.reload();
  } finally {await browser.close();}
});
