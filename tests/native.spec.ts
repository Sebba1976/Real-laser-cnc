import { test, expect, chromium } from "@playwright/test";
import path from "node:path";
// Attach to the real Tauri WebView. No mocked invoke/event APIs or second simulator.
// Start the app with WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--remote-debugging-port=9222.
test("native IPC: import, CNC preview, home, run, hold, resume, reset and recover", async () => {
  const browser = await chromium.connectOverCDP(process.env.CNCL_CDP_URL ?? "http://127.0.0.1:9222");
  const page = browser.contexts()[0].pages().find(p => p.url().includes("localhost:1420") || p.url().includes("127.0.0.1:1420"));
  if (!page) throw new Error("Running Tauri WebView was not found");
  const errors: string[] = []; page.on("pageerror", e => errors.push(e.message));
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
  await page.getByRole("button", { name: "Run Job", exact: true }).click();
  await expect(page.getByLabel("Controller console", { exact: true })).toContainText("Job complete — controller Idle");
  await expect(page.locator(".badge")).toHaveText("IDLE");
  await page.getByRole("button", { name: "Jog X plus", exact: true }).click();
  await expect(page.getByRole("button", { name: "Run Job", exact: true })).toBeEnabled();
  await page.getByLabel("Target Z (mm)", { exact: true }).fill("-50");
  await page.getByLabel("Z step-down (mm)", { exact: true }).fill("0.5");
  await page.getByRole("button", { name: "Run Job", exact: true }).click();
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
