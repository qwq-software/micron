import { expect, open, test } from "../runtime";

test("selects a component and switches pages", async () => {
  const app = await open("..", { width: 1440, height: 1000 });
  expect(app.texts()).toContain("Micron");
  expect(app.value("id:Width")).toEqual("24");
  await app.press("id:layer-2");
  expect(app.value("id:Width")).toEqual("240");
  await app.press("⭐ Icon");
  expect(app.texts().includes("Symbol / Compass / 24")).toEqual(false);
  await app.press("🧩 Components");
  expect(app.texts()).toContain("Light / Components");
});

test("component names stay in the layer list and out of presentation artwork", async () => {
  const app = await open("..", { width: 1440, height: 1000 });
  const name = "Example / 示例导航";
  expect(app.texts().filter(t => t === name).length).toEqual(1);
  await app.press("id:layer-2");
  await app.press("id:Play");
  expect(app.texts()).toContain("Exit preview");
  expect(app.texts().includes("Prototype destination")).toEqual(false);
  await app.press("Exit preview");
  expect(app.count("id:layer-2")).toEqual(1);
});

test("edits width and retains changes on reselection", async () => {
  const app = await open("..", { width: 1440, height: 1000 });
  await app.clear("id:Width");
  await app.type("id:Width", "64");
  await app.submit("id:Width");
  await app.press("id:layer-2");
  await app.press("id:layer-0");
  expect(app.value("id:Width")).toEqual("64");
  await app.press("id:Rotate 90");
  expect(app.value("id:Rotation")).toEqual("90°");
});

test("switches inspector, opens export and changes format", async () => {
  const app = await open("..", { width: 1440, height: 1280 });
  await app.press("Prototype");
  expect(app.count("id:Add interaction")).toEqual(1);
  await app.press("Design");
  await app.press("Export");
  expect(app.texts()).toContain("PNG");
  await app.press("PNG");
  expect(app.texts()).toContain("SVG");
  await app.press("id:pick-JPEG");
  expect(app.texts()).toContain("JPEG");
  await app.press("JPEG");
  expect(app.layout("id:pick-HTML")!.clipped).toEqual(false);
  await app.press("id:pick-HTML");
  expect(app.texts()).toContain("HTML");
  await app.press("1x");
  await app.press("id:pick-3x");
  expect(app.texts()).toContain("3x");
});

test("filters layers and restores the list", async () => {
  const app = await open("..", { width: 1440, height: 1000 });
  await app.press("id:search");
  await app.type("id:query", "example");
  expect(app.texts()).toContain("Example / 示例导航");
  expect(app.texts().includes("Light / Components")).toEqual(false);
  await app.press("id:search");
  expect(app.texts()).toContain("Light / Components");
});

test("draws, moves, duplicates and previews an object", async () => {
  const app = await open("..", { width: 1440, height: 1000 });
  await app.press("id:tool-true-2");
  await app.press("id:canvas");
  expect(app.texts()).toContain("Rectangle 1");
  const x = Number(app.value("id:X"));
  await app.drag("id:object-4", { x: 36, y: 12 });
  expect(app.value("id:X")).toEqual(String(x + 36));
  await app.keyboard.press("mod+d");
  expect(app.texts()).toContain("Rectangle 2");
  await app.keyboard.press("mod+d");
  expect(app.texts()).toContain("Rectangle 3");
  await app.press("id:Play");
  expect(app.texts()).toContain("Exit preview");
  await app.press("Exit preview");
  expect(app.texts()).toContain("Dimensions");
  expect(app.texts().includes("Clip content")).toEqual(false);
});

test("zooms, locks proportions and opens the share menu", async () => {
  const app = await open("..", { width: 1440, height: 1000 });
  await app.press("100%");
  await app.press("Zoom to 200%");
  expect(app.texts()).toContain("200%");
  await app.press("id:Lock ratio");
  await app.type("id:Width", "72");
  await app.submit("id:Width");
  expect(app.value("id:Height")).toEqual("72");
  await app.press("Share");
  expect(app.texts()).toContain("Copy as SVG");
});

test("connects two layers and follows the link in preview", async () => {
  const app = await open("..", { width: 1440, height: 1280 });
  await app.press("Prototype");
  await app.press("id:Add interaction");
  await app.press("Choose destination");
  await app.press("id:destination-1");
  await app.press("id:Play");
  await app.press("id:object-0");
  await app.press("Exit preview");
  expect(app.value("id:X")).toEqual("400");
});

test("keeps new pages across navigation in a compact desktop window", async () => {
  const app = await open("..", { width: 960, height: 540 });
  await app.press("id:add-page");
  await app.press("Assets");
  await app.press("File");
  expect(app.texts()).toContain("Page 4");
  await app.press("id:tool-true-4");
  await app.press("id:canvas");
  expect(app.texts()).toContain("Text 1");
});

test("inserts an asset and applies a variable", async () => {
  const app = await open("..", { width: 1440, height: 1000 });
  await app.press("Assets");
  await app.type("id:asset-search","Compass");
  await app.press("id:asset-0");
  expect(app.texts()).toContain("Symbol / Compass / 24 instance");
  await app.press("Variables");
  await app.press("Light");
  await app.type("id:var-search", "purple");
  await app.press("Apply");
  expect(app.value("id:Fill color")).toEqual("8638E5");
});

const desktop = { width: 1440, height: 1020, platform: "macos" as const };

test("drags out a rectangle, resizes, undoes and redoes", async () => {
  const app = await open("..", desktop);
  await app.keyboard.press("r");
  await app.drag("id:canvas", { x: 148, y: 74 });
  expect(app.value("id:Width")).toEqual("148");
  expect(app.value("id:Height")).toEqual("74");
  await app.drag("id:resize-4-1-1", { x: 22, y: 16 });
  expect(app.value("id:Width")).toEqual("170");
  expect(app.value("id:Height")).toEqual("90");
  await app.keyboard.press("mod+z");
  expect(app.value("id:Width")).toEqual("148");
  await app.keyboard.press("mod+shift+z");
  expect(app.value("id:Width")).toEqual("170");
});

test("multi-select, group, move, delete and undo", async () => {
  const app = await open("..", desktop);
  await app.press("⭐ Icon");
  await app.keyboard.press("r");
  await app.press("id:canvas", { position: { x: 115, y: 180 } });
  await app.keyboard.press("o");
  await app.press("id:canvas", { position: { x: 320, y: 270 } });
  await app.keyboard.down("shift");
  await app.press("id:object-4");
  await app.keyboard.up("shift");
  await app.keyboard.press("mod+g");
  await app.keyboard.press("escape");
  await app.press("id:object-5");
  await app.keyboard.press("shift+right");
  await app.keyboard.press("backspace");
  expect(app.texts().includes("Rectangle 1")).toEqual(false);
  expect(app.texts().includes("Ellipse 1")).toEqual(false);
  await app.keyboard.press("mod+z");
  expect(app.texts()).toContain("Rectangle 1");
  expect(app.texts()).toContain("Ellipse 1");
});

test("renames, copies across pages, and restores selection", async () => {
  const app = await open("..", desktop);
  await app.keyboard.press("f2");
  await app.type("id:rename", "Logo");
  await app.submit("id:rename");
  expect(app.texts()).toContain("Logo");
  await app.keyboard.press("mod+c");
  await app.press("🖥️ UI");
  expect(app.texts()).toContain("100%");
  await app.keyboard.press("mod+v");
  expect(app.texts()).toContain("Logo 1");
  await app.press("🧩 Components");
  expect(app.value("id:Width")).toEqual("24");
});

test("draws a path, edits text in place and toggles lock", async () => {
  const app = await open("..", desktop);
  await app.keyboard.press("p");
  for(const [x, y] of [[130,180],[290,210],[140,240]]) {
    await app.press("id:canvas", {position:{x,y}});
  }
  await app.keyboard.press("enter");
  expect(app.value("id:Width")).toEqual("160");
  await app.keyboard.press("t");
  await app.press("id:canvas");
  await app.type("id:inline-text","Hello world");
  await app.keyboard.press("escape");
  expect(app.value("id:Text content")).toEqual("Hello world");
  const x=app.value("id:X");
  await app.keyboard.press("mod+shift+l");
  await app.keyboard.press("right");
  expect(app.value("id:X")).toEqual(x);
  await app.keyboard.press("mod+shift+l");
  await app.keyboard.press("right");
  expect(app.value("id:X")).toEqual(String(Number(x)+1));
});

test("opens the tool picker and uses the canvas context menu", async () => {
  const app = await open("..", desktop);
  await app.press("id:tool-menu-2");
  await app.press("Star");
  await app.press("id:canvas");
  expect(app.texts()).toContain("Star 1");
  await app.rightClick("id:object-4");
  await app.press("id:context-Duplicate");
  expect(app.texts()).toContain("Star 2");
});

test("marquee selects and aligns two layers", async () => {
  const app = await open("..", desktop);
  await app.press("id:add-page");
  await app.keyboard.press("shift+0");
  const {width,height}=app.layout("id:canvas")!;
  for(const [x,y] of [[width/2+50,height/2+40],[width/2+200,height/2+110]]){
    await app.keyboard.press("r");
    await app.press("id:canvas",{position:{x,y}});
  }
  await app.drag("id:canvas",{x:380,y:240});
  expect(app.texts().includes("Distribute")).toEqual(false);
  await app.press("id:Left");
  const left=app.value("id:X");
  await app.press("id:layer-4");
  expect(app.value("id:X")).toEqual(left);
  expect(app.layout("id:object-4")!.x).toEqual(app.layout("id:object-5")!.x);
  await app.keyboard.press("r");
  await app.press("id:canvas", {position: {x: width/2+250, y: height/2+50}});
  await app.keyboard.press("mod+a");
  expect(app.texts()).toContain("Distribute");
});

test("lays out a selection and reflows it when spacing changes", async () => {
  const app = await open("..", desktop);
  await app.press("⭐ Icon");
  await app.keyboard.press("shift+0");
  for (const x of [140, 380]) {
    await app.keyboard.press("r");
    await app.press("id:canvas", { position: { x, y: 240 } });
  }
  await app.keyboard.press("mod+a");
  await app.keyboard.press("shift+a");
  expect(app.value("id:Gap")).toEqual("120");
  expect(app.value("id:Width")).toEqual("360");
  await app.clear("id:Gap");
  await app.type("id:Gap", "36");
  await app.submit("id:Gap");
  expect(app.value("id:Width")).toEqual("276");
  await app.keyboard.press("mod+z");
  expect(app.value("id:Width")).toEqual("360");
  await app.keyboard.press("mod+z");
  expect(app.value("id:Width")).toEqual("120");
});

test("updates text size and weight and inspects CSS", async () => {
  const app = await open("..", desktop);
  await app.keyboard.press("t");
  await app.press("id:canvas");
  await app.type("id:inline-text", "Sample");
  await app.keyboard.press("escape");
  await app.clear("id:Font size");
  await app.type("id:Font size", "24");
  await app.submit("id:Font size");
  await app.press("id:Bold");
  await app.press("id:tool-false-3");
  await app.press("id:Copy CSS");
  expect(app.clipboard()).toContain("font-size: 24px");
  expect(app.clipboard()).toContain("font-weight: 700;");
  expect(app.texts().join(" ")).toContain("font-size: 24px");
  expect(app.texts().join(" ")).toContain("font-weight: 700");
});

test("duplicates prototype targets within a page and undoes page deletion", async () => {
  const app = await open("..", desktop);
  await app.press("Prototype");
  await app.press("id:Add interaction");
  await app.press("Choose destination");
  await app.press("id:destination-1");
  await app.rightClick("id:page-1");
  await app.press("Duplicate page");
  expect(app.texts()).toContain("🧩 Components 1");
  await app.press("id:Play");
  await app.press("id:object-7");
  await app.press("Exit preview");
  expect(app.value("id:X")).toEqual("400");
  await app.keyboard.press("f2");
  await app.type("id:rename", "Local destination");
  await app.submit("id:rename");
  expect(app.texts()).toContain("Local destination");
  await app.rightClick("id:page-3");
  await app.press("Delete page");
  expect(app.texts().includes("🧩 Components 1")).toEqual(false);
  await app.keyboard.press("mod+z");
  expect(app.texts()).toContain("Local destination");
  await app.press("id:page-1");
  expect(app.texts().includes("Local destination")).toEqual(false);
});

test("snaps edges on drag and option-drags a copy in one undo step", async () => {
  const app = await open("..", desktop);
  await app.press("⭐ Icon");
  await app.keyboard.press("shift+0");
  for (const x of [140, 380]) {
    await app.keyboard.press("r");
    await app.press("id:canvas", { position: { x, y: 240 } });
  }
  const before = Number(app.value("id:X"));
  await app.drag("id:object-5", { x: -117, y: 2 });
  expect(app.value("id:X")).toEqual(String(before - 120));
  await app.keyboard.down("alt");
  await app.drag("id:object-5", { x: 75, y: 90 });
  await app.keyboard.up("alt");
  expect(app.texts()).toContain("Rectangle 3");
  expect(app.value("id:X")).toEqual(String(before - 45));
  await app.keyboard.press("mod+z");
  expect(app.texts().includes("Rectangle 3")).toEqual(false);
});

test("renames the file from the main menu and minimizes and restores the UI", async () => {
  const app = await open("..", desktop);
  await app.press("id:Main menu");
  await app.press("id:main-2");
  await app.press("Rename file");
  await app.type("id:rename-file","Interface");
  await app.submit("id:rename-file");
  expect(app.texts()).toContain("Interface");
  await app.press("id:Pages");
  expect(app.texts().includes("⭐ Icon")).toEqual(false);
  await app.press("id:Minimize UI");
  expect(app.texts().includes("Layers")).toEqual(false);
  await app.press("id:Expand UI");
  expect(app.texts()).toContain("Layers");
  await app.press("id:Pages");
  expect(app.texts()).toContain("⭐ Icon");
  await app.keyboard.press("mod+z");
  expect(app.texts()).toContain("Micron");
});

test("searches commands and duplicates from the keyboard",async()=>{
  const app=await open("..",desktop);
  await app.keyboard.press("mod+k");
  await app.type("id:actions-query","dup");
  await app.submit("id:actions-query");
  expect(app.texts()).toContain("Symbol / Compass / 24 1");
});

test("edits and applies a numeric variable", async()=>{
  const app=await open("..",desktop);
  await app.press("Variables");
  await app.clear("id:var-0-true");
  await app.type("id:var-0-true","12");
  await app.submit("id:var-0-true");
  await app.press("id:apply-0");
  expect(app.value("id:Corner radius")).toEqual("12");
});


test("filters suggested tools, executes a local action and inspects the MCP dialog", async () => {
  const app=await open("..",desktop);
  await app.press("Tools");
  await app.type("id:tool-search","stretch");
  expect(app.texts().includes("Table builder")).toEqual(false);
  for (let retry = 0; retry < 40 && !app.texts().includes("Pixel stretch"); retry++) {
    await app.wait(100);
  }
  await app.press("Pixel stretch");
  expect(app.value("id:Width")).toEqual("24");
  await app.press("id:close-tool");
  await app.press("Pixel stretch");
  await app.press("id:apply-tool");
  expect(app.value("id:Width")).toEqual("48");
  await app.press("Agents");
  await app.press("Generate designs");
  await app.press("Create frame");
  expect(app.value("id:chat")).toEqual("Create frame");
  expect(app.value("id:Width")).toEqual("48");
  await app.press("File");
  await app.keyboard.press("escape");
  await app.press("MCP");
  expect(app.texts()).toContain("Copy command");
  await app.press("id:copy-mcp-config");
  expect(app.clipboard()).toContain("codex mcp add micron --");
  expect(app.clipboard()).toContain("--mcp");
  await app.press("Cursor");
  expect(app.texts()).toContain("Copy config");
  await app.press("id:copy-mcp-config");
  expect(JSON.parse(app.clipboard() ?? "{}").mcpServers.micron.args).toEqual(["--mcp"]);
  await app.press("Codex");
  expect(app.texts()).toContain("Copy command");
  await app.press("Done");
  expect(app.texts().includes("Copy command")).toEqual(false);
});
