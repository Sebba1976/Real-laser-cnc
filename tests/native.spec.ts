import { test, expect, chromium, type Page } from "@playwright/test";
import path from "node:path";
async function reviewAndStart(page:Page) {
  await page.getByRole('button',{name:'Run Job',exact:true}).click();
  const review=page.getByRole('dialog',{name:'Pre-run safety review'});
  await expect(review.getByRole('button',{name:'Start validated job'})).toBeDisabled();
  await review.getByLabel('Mode and Z travel reviewed').check();
  await review.getByLabel('Work area and tooling ready').check();
  await review.getByRole('button',{name:'Start validated job'}).click();
}
// Attach to the real Tauri WebView. No mocked invoke/event APIs or second simulator.
// Start the app with WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--remote-debugging-port=9222.
test("native IPC: import, CNC preview, home, run, hold, resume, reset and recover", async () => {
  const browser = await chromium.connectOverCDP(process.env.CNCL_CDP_URL ?? "http://127.0.0.1:9222");
  const page = browser.contexts()[0].pages().find(p => p.url().includes("localhost:1420") || p.url().includes("127.0.0.1:1420"));
  if (!page) throw new Error("Running Tauri WebView was not found");
  const errors: string[] = []; page.on("pageerror", e => errors.push(e.message));
  await page.reload();
  await expect(page.getByRole("button", { name: "Connect", exact: true })).toBeEnabled();
  await page.getByLabel("Vector file", { exact: true }).setInputFiles(path.resolve("src-tauri/tests/fixtures/square.svg"));
  await expect(page.getByLabel("Mode for Test contour")).toBeVisible();
  await page.getByLabel("Mode for Test contour").selectOption("cnc");
  await expect(page.getByLabel("Target Z (mm)", { exact: true })).toHaveValue("-5");
  await page.getByRole("button", { name: "G-Code Preview / Export" }).click();
  const preview = page.getByRole("dialog", { name: "G-code preview" });
  await expect(preview).toContainText("$32=0"); await expect(preview).toContainText("Z-2.0000"); await expect(preview).toContainText("Z-4.0000"); await expect(preview).toContainText("Z-5.0000");
  await preview.getByRole("button", { name: "Show toolpaths on canvas" }).click();
  await page.getByRole("button", { name: "Connect", exact: true }).click();
  await expect(page.getByRole("button", { name: "Disconnect", exact: true })).toBeVisible();
  await page.getByRole("button", { name: "Home & Square Gantry", exact: true }).click();
  await expect(page.locator(".position-info")).toContainText("· Homed");
  await expect(page.locator(".dro")).toContainText("2.150");
  await reviewAndStart(page);
  await expect(page.getByLabel("Controller console", { exact: true })).toContainText("Job complete — controller Idle");
  await expect(page.locator(".badge")).toHaveText("IDLE");
  await page.getByRole("button", { name: "Jog X plus", exact: true }).click();
  await expect(page.getByRole("button", { name: "Run Job", exact: true })).toBeEnabled();
  await page.getByLabel("Target Z (mm)", { exact: true }).fill("-50");
  await page.getByLabel("Z step-down (mm)", { exact: true }).fill("0.5");
  await reviewAndStart(page);
  await expect(page.locator(".badge")).toHaveText("RUN");
  await page.getByRole("button", { name: "Pause (!)" }).click();
  await expect(page.locator(".badge")).toHaveText("HOLD");
  await page.getByRole("button", { name: "Resume (~)" }).click();
  await expect(page.locator(".badge")).toHaveText("RUN");
  await page.getByRole("button", { name: "E-STOP", exact: true }).click();
  await expect(page.locator(".badge")).toHaveText("ALARM");
  await expect(page.getByRole("button", { name: "Run Job", exact: true })).toBeDisabled();
  await expect(page.locator(".position-info")).toContainText("Not homed");
  await expect(page.getByRole("button", { name: "Unlock ($X)", exact: true })).toBeEnabled();
  await page.getByRole("button", { name: "Unlock ($X)", exact: true }).click();
  await expect(page.getByRole("button", { name: "Home & Square Gantry", exact: true })).toBeEnabled();
  await page.getByRole("button", { name: "Home & Square Gantry", exact: true }).click();
  await expect(page.locator(".position-info")).toContainText("· Homed");
  await page.getByLabel("Vector file", { exact: true }).setInputFiles(path.resolve("src-tauri/tests/fixtures/shapes.dxf"));
  await expect(page.getByLabel("Mode for Contour")).toBeVisible();await expect(page.getByLabel("Mode for Hole")).toBeVisible();
  await page.evaluate(()=>window.scrollTo(0,0));
  await page.screenshot({ path: "test-results/native-wireframe.png", fullPage: true });
  await page.getByRole("button", { name: "Disconnect", exact: true }).click();
  await expect(page.locator(".badge")).toHaveText("DISCONNECTED");
  expect(errors).toEqual([]);
  // Disconnect CDP without closing the user's app.
  await browser.close();
});

test('workshop: 3D inspection, shortcuts, safety review and dual-Y input wizard',async()=>{
  const browser=await chromium.connectOverCDP(process.env.CNCL_CDP_URL??'http://127.0.0.1:9222');
  const page=browser.contexts()[0].pages().find(p=>p.url().includes('localhost:1420'));if(!page)throw new Error('Tauri page missing');
  const errors:string[]=[];page.on('pageerror',e=>errors.push(e.message));
  await page.reload();await expect(page.getByRole('button',{name:'Connect',exact:true})).toBeEnabled();
  await page.getByLabel('Vector file',{exact:true}).setInputFiles(path.resolve('src-tauri/tests/fixtures/square.svg'));
  await page.getByLabel('Mode for Test contour').selectOption('cnc');
  await page.getByRole('button',{name:'G-Code Preview / Export'}).click();
  await expect(page.getByRole('dialog',{name:'G-code preview'})).toContainText('Z -5.000 to 5.000');
  await page.getByRole('button',{name:'Show toolpaths on canvas'}).click();
  await page.getByRole('button',{name:'3D Isometric',exact:true}).click();await page.getByRole('button',{name:'Fit job',exact:true}).click();
  const canvas=page.getByLabel('Machine bed and vector workspace');await expect(canvas).toHaveAttribute('data-view','3d');
  await page.getByLabel('Depth display scale').selectOption('8');await expect(page.locator('.canvas-overlay')).toContainText('display Z ×8');
  await page.screenshot({path:'test-results/workshop-3d.png'});
  await page.getByRole('button',{name:'Connect',exact:true}).click();await page.getByRole('button',{name:'Home & Square Gantry',exact:true}).click();
  await expect(page.locator('.position-info')).toContainText('· Homed');
  await canvas.focus();await page.keyboard.press('ArrowRight');await expect(page.locator('.dro>div').nth(0).locator('strong')).toHaveText('1.000');
  await page.keyboard.press('ArrowUp');await expect(page.locator('.dro>div').nth(1).locator('strong')).toHaveText('3.000');
  await page.keyboard.press('PageDown');await expect(page.locator('.dro>div').nth(3).locator('strong')).toHaveText('-1.000');
  const mdi=page.getByLabel('MDI command');await mdi.fill('G0 X99');await mdi.press('ArrowRight');await mdi.press('Space');await mdi.press('Escape');await expect(page.locator('.badge')).toHaveText('IDLE');await expect(page.locator('.dro>div').nth(0).locator('strong')).toHaveText('1.000');await mdi.fill('');
  await canvas.focus();await page.keyboard.press('Space');await expect(page.locator('.badge')).toHaveText('HOLD');await page.keyboard.press('Space');await expect(page.locator('.badge')).toHaveText('IDLE');
  await page.getByRole('button',{name:'Run Job',exact:true}).click();const review=page.getByRole('dialog',{name:'Pre-run safety review'});await expect(review).toContainText('CNC SPINDLE');await expect(review).toContainText('-5.000 → 5.000');await expect(review).toContainText('Soft limits validated');await review.getByLabel('Mode and Z travel reviewed').check();await expect(review.getByRole('button',{name:'Start validated job'})).toBeDisabled();
  await review.focus();await page.keyboard.press('Escape');await expect(page.locator('.badge')).toHaveText('ALARM');await expect(review.getByRole('button',{name:'Start validated job'})).toBeDisabled();await review.getByRole('button',{name:'Cancel',exact:true}).click();
  await page.getByRole('button',{name:'Unlock ($X)',exact:true}).click();await expect(page.getByRole('button',{name:'Machine Setup',exact:true})).toBeEnabled();
  await page.getByRole('button',{name:'Machine Setup',exact:true}).click();const setup=page.getByRole('dialog',{name:'Machine profile',exact:true});
  for(const axis of ['X','Y1','Y2','Z']) {const card=setup.getByTestId(`limit-${axis}`);await card.getByRole('button',{name:`Press ${axis} (simulate)`,exact:true}).click();await expect(card).toContainText('TRIGGERED');await card.getByRole('button',{name:`Release ${axis} (simulate)`,exact:true}).click();await expect(card).toContainText('Press & release verified');}
  await setup.getByRole('button',{name:'03 · Gantry squaring',exact:true}).click();await expect(setup.getByLabel('Y2 pull-off (mm)',{exact:true})).toBeDisabled();await setup.getByRole('button',{name:'Run test squaring cycle'}).click();await expect(setup.locator('.cycle-result')).toHaveText('Passed');await expect(setup.getByRole('img',{name:'Gantry pull-off difference diagram'})).toBeVisible();
  await page.screenshot({path:'test-results/workshop-setup.png'});
  await setup.getByRole('button',{name:'Disconnect to edit',exact:true}).click();await expect(setup.getByLabel('Y2 pull-off (mm)',{exact:true})).toBeEnabled();await setup.getByLabel('Y2 pull-off (mm)',{exact:true}).fill('2.3');await expect(setup.getByRole('img',{name:'Gantry pull-off difference diagram'})).toContainText('0.300');await setup.getByRole('button',{name:'Apply profile',exact:true}).click();
  expect(errors).toEqual([]);await page.reload();await expect(page.getByRole('button',{name:'Connect',exact:true})).toBeEnabled();await browser.close();
});

test("native IPC: calibration editor, drawing primitives and probe",async()=>{
  const browser=await chromium.connectOverCDP(process.env.CNCL_CDP_URL??"http://127.0.0.1:9222");
  const page=browser.contexts()[0].pages().find(p=>p.url().includes("localhost:1420"));if(!page)throw new Error("Tauri page missing");
  await page.reload();await expect(page.getByRole("button",{name:"Connect",exact:true})).toBeEnabled();
  await page.getByRole("button",{name:"Edit",exact:true}).click();
  const dialog=page.getByRole("dialog",{name:"Machine profile",exact:true});
  await dialog.getByLabel("Y2 pull-off (mm)",{exact:true}).fill("2.3");await dialog.getByRole("button",{name:"Apply profile"}).click();await expect(dialog).not.toBeVisible();
  await page.getByRole("button",{name:"Edit",exact:true}).click();await expect(dialog.getByLabel("Y2 pull-off (mm)",{exact:true})).toHaveValue("2.3");await dialog.getByRole("button",{name:"Close",exact:true}).click();
  await page.getByLabel("Machine profile selector").selectOption("0");
  const canvas=page.getByLabel("Machine bed and vector workspace");const box=await canvas.boundingBox();if(!box)throw new Error("Canvas missing");
  for(const [i,name] of ["Rectangle","Circle","Line"].entries()) {
    await page.getByRole("button",{name,exact:true}).click();const x=box.x+box.width*.48,y=box.y+box.height*.45+i*30;
    await page.mouse.move(x,y);await page.mouse.down();await page.mouse.move(x+24,y+24,{steps:4});await page.mouse.up();
  }
  await expect(page.locator(".statusbar")).toContainText("3 paths");
  await page.getByRole("button",{name:"G-Code Preview / Export"}).click();await expect(page.getByRole("dialog",{name:"G-code preview"})).toContainText("$32=1");await page.getByRole("dialog",{name:"G-code preview"}).getByRole("button",{name:"Close",exact:true}).click();
  await page.getByRole("button",{name:"Connect",exact:true}).click();await page.getByRole("button",{name:"Home & Square Gantry",exact:true}).click();await expect(page.locator(".position-info")).toContainText("· Homed");
  await page.locator(".probe-controls summary").click();await page.locator(".probe-controls").getByRole("button",{name:"Z-Probe",exact:true}).click();
  await expect(page.locator(".dro")).toContainText("-5.000");await expect(page.getByRole("button",{name:"Disconnect",exact:true})).toBeEnabled();await page.getByRole("button",{name:"Disconnect",exact:true}).click();await expect(page.locator(".badge")).toHaveText("DISCONNECTED");
  await page.reload();await expect(page.getByRole("button",{name:"Connect",exact:true})).toBeEnabled();
  await browser.close();
});

test('workshop: vertex grid/object snapping, smooth zoom and tablet layout',async()=>{
  const browser=await chromium.connectOverCDP(process.env.CNCL_CDP_URL??'http://127.0.0.1:9222');
  const page=browser.contexts()[0].pages().find(p=>p.url().includes('localhost:1420'));if(!page)throw new Error('Tauri page missing');
  await page.reload();await expect(page.getByRole('button',{name:'Connect',exact:true})).toBeEnabled();
  await page.getByLabel('Vector file',{exact:true}).setInputFiles(path.resolve('src-tauri/tests/fixtures/square.svg'));
  await page.getByLabel('Mode for Test contour').selectOption('cnc');await page.getByRole('button',{name:'Fit job',exact:true}).click();
  await page.getByLabel('Grid snap size').selectOption('10');await page.getByLabel('Objects',{exact:true}).uncheck();
  const canvas=page.getByLabel('Machine bed and vector workspace');const box=await canvas.boundingBox();if(!box)throw new Error('Canvas missing');
  // The fixture spans 10..40 × 60..90 mm. Hit its first visible corner handle.
  const scale=Math.min((box.width-120)/30,(box.height-120)/30);
  const a={x:box.x+box.width/2-15*scale,y:box.y+box.height/2-15*scale};
  await page.mouse.move(a.x,a.y);await page.mouse.down();await page.mouse.move(a.x+7.2*scale,a.y-3.2*scale,{steps:8});await page.mouse.up();
  await page.getByRole('button',{name:'G-Code Preview / Export'}).click();const preview=page.getByRole('dialog',{name:'G-code preview'});
  await expect(preview).toContainText('G53 G0 X20.0000 Y90.0000 Z5.0000');await expect(preview).toContainText('G53 G1 X20.0000 Y90.0000 Z-5.0000');await preview.getByRole('button',{name:'Close',exact:true}).click();
  await page.getByLabel('Grid',{exact:true}).uncheck();await page.getByLabel('Objects',{exact:true}).check();await page.getByRole('button',{name:'Line',exact:true}).click();
  const endpoint={x:box.x+box.width/2-5*scale,y:a.y};
  await page.mouse.move(endpoint.x+6,endpoint.y+5);await page.mouse.down();await page.mouse.move(endpoint.x+5*scale,endpoint.y+5*scale,{steps:8});await page.mouse.up();
  await expect(page.locator('.statusbar')).toContainText('2 paths');await page.getByRole('button',{name:'G-Code Preview / Export'}).click();
  await expect.poll(async()=>((await preview.innerText()).match(/G53 G0 X20\.0000 Y90\.0000 Z5\.0000/g)||[]).length).toBe(9);await preview.getByRole('button',{name:'Close',exact:true}).click();
  await page.mouse.move(box.x+box.width/2,box.y+box.height/2);await page.mouse.wheel(0,-400);await expect(page.locator('.canvas-footer')).not.toContainText('100%');
  const original=await page.evaluate(()=>({width:innerWidth,height:innerHeight}));await page.setViewportSize({width:820,height:900});
  await expect.poll(()=>page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth)).toBe(true);
  await expect(page.getByRole('button',{name:'Emergency stop (Escape)',exact:true})).toBeVisible();
  await page.screenshot({path:'test-results/workshop-tablet.png',fullPage:true});await page.setViewportSize(original);
  await page.reload();await expect(page.getByRole('button',{name:'Connect',exact:true})).toBeEnabled();await browser.close();
});
