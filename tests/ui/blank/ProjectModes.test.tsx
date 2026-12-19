import {expect,open,test} from "../runtime";
const desktop = {width:1440,height:1120,platform:"macos" as const};
test("local workspace exposes tools, assets, AI and MCP without sign-in",async()=>{
 const app=await open("..",desktop);
 await app.press("id:Create project");
 expect(app.count("Tools")).toEqual(1);
 await app.press("Share");
 expect(app.texts()).toContain("Share page");
 expect(app.count("id:Share dialog")).toEqual(1);
 expect(app.count("id:Project ID")).toEqual(0);
 expect(app.count("id:Room name")).toEqual(0);
 await app.press("id:Close share");
 await app.press("Assets");
 expect(app.count("id:Libraries")).toEqual(1);
 expect(app.texts().includes("UI kits")).toEqual(false);
 await app.press("Agents");
 expect(app.texts()).toContain("New chat");
 await app.press("File");
 await app.keyboard.press("escape");
 await app.press("MCP");
 expect(app.count("id:toggle-mcp")).toEqual(1);
 expect(app.count("id:toggle-local-mcp")).toEqual(0);
 expect(app.texts()).toContain("Disconnect");
 await app.press("id:toggle-mcp");
 expect(app.texts()).toContain("MCP off");
 await app.press("id:toggle-mcp");
 expect(app.texts()).toContain("Disconnect");
 await app.press("Codex");
 expect(app.texts().some(t=>t.includes("--mcp") && !t.includes("--url"))).toEqual(true);
 await app.press("id:Close MCP");
 await app.press("id:Open projects");
 expect(app.count("id:Personal projects")).toEqual(1);
});

test("multi-select projects across recents, starred, trash and personal",async()=>{
 const app=await open("..",desktop);
 const prefix="Multi-"+Date.now();
 for(const name of ["A","B"]){
   await app.press("id:Create project");
   await app.press("id:Main menu");
   await app.press("id:main-2");
   await app.press("Rename file");
   await app.type("id:rename-file",prefix+name);
   await app.submit("id:rename-file");
   await app.press("id:Open projects");
 }
 await app.press("id:Recents");
 await app.type("id:Search projects",prefix);
 await app.press("id:Select project >> nth=0");
 await app.press("id:Select project >> nth=1");
 expect(app.texts()).toContain("2 selected");
 await app.press("id:List view");
 await app.press("id:Star selected");
 await app.press("id:Starred");
 await app.press("id:Select visible");
 expect(app.texts()).toContain("2 selected");
 await app.press("id:Move to trash >> nth=0");
 await app.press("id:Cancel delete");
 await app.press("id:Move to trash >> nth=0");
 await app.press("id:Confirm delete");
 await app.press("id:Trash");
 expect(app.count("id:Select project")).toEqual(2);
 await app.press("id:Select visible");
 await app.press("id:Restore selected");
 await app.press("id:Personal projects");
 await app.press("id:Grid view");
 await app.keyboard.press("mod+a");
 expect(app.texts()).toContain("2 selected");
 await app.keyboard.press("escape");
 expect(app.count("id:Clear selection")).toEqual(0);
 await app.press("id:Select visible");
 await app.press("id:Move to trash >> nth=0");
 await app.press("id:Confirm delete");
 await app.press("id:Trash");
 await app.press("id:Select visible");
 await app.press("id:Delete permanently >> nth=0");
 await app.press("id:Confirm delete");
 expect(app.count("id:Select project")).toEqual(0);
});

test("sharing describes the entire selection and keeps exports in one dialog", async () => {
  const app = await open("..", { ...desktop, width: 1024, height: 640 });
  await app.press("id:Create project");
  for (const x of [120, 280]) {
    await app.keyboard.press("r");
    await app.press("id:canvas", {position: {x, y: 200}});
  }
  await app.keyboard.press("mod+a");
  await app.press("Share");
  expect(app.texts()).toContain("Share selection");
  expect(app.texts()).toContain("2 layers");
  expect(app.layout("id:Save PNG…")!.y).toEqual(app.layout("id:Save SVG…")!.y);
  await app.press("id:Close share");
  expect(app.count("id:Share dialog")).toEqual(0);
});
