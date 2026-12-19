import { expect, open, test } from "../runtime";
const desktop = { width: 1440, height: 1280, platform: "macos" as const };

test("named variable modes restore their own values and update linked layers", async () => {
  const app = await open("..", desktop);
  await app.press("id:Create project");
  await app.keyboard.press("r");
  await app.press("id:canvas");
  await app.press("Variables");
  await app.press("id:Add variable");
  await app.press("id:apply-0");
  await app.press("Variables");
  await app.type("id:mode-name", "Compact");
  await app.submit("id:mode-name");
  await app.clear("id:var-0-true");
  await app.type("id:var-0-true", "17");
  await app.submit("id:var-0-true");
  await app.press("id:mode-Default");
  expect(app.value("id:var-0-true")).toEqual("0");
  await app.press("id:mode-Compact");
  expect(app.value("id:var-0-true")).toEqual("17");
  await app.press("File");
  expect(app.value("id:Corner radius")).toEqual("17");
});

test("conditional overlay closes without navigating away", async () => {
  const app = await open("..", { width: 1440, height: 1280 });
  await app.press("id:Create project");
  for(const x of [120,420]){
    await app.keyboard.press("r");
    await app.press("id:canvas",{position:{x,y:200}});
  }
  await app.press("id:layer-0");
  const width = app.value("id:Width");
  await app.press("Variables");
  await app.press("id:Add variable");
  await app.press("File");
  await app.press("Prototype");
  await app.press("id:Add interaction");
  await app.press("id:Prototype action");
  await app.press("id:Prototype action-1");
  await app.type("id:prototype-condition","Radius/Variable 1=0");
  await app.submit("id:prototype-condition");
  await app.press("Choose destination");
  await app.press("id:destination-1");
  await app.press("id:Play");
  await app.press("id:object-0");
  expect(app.texts()).toContain("Close overlay");
  await app.press("id:Close overlay");
  expect(app.texts()).toContain("Exit preview");
  await app.press("Exit preview");
  expect(app.value("id:Width")).toEqual(width);
});

test("grid track sizing updates and undo restores automatic sizing",async()=>{
  const app=await open("..",{...desktop,height:1600});
  await app.press("id:Create project");
  await app.keyboard.press("shift+0");
  for(const x of [120,330,550]){
    await app.keyboard.press("r");
    await app.press("id:canvas",{position:{x,y:200}});
  }
  await app.keyboard.press("mod+a");
  await app.press("id:Grid");
  await app.type("id:Column tracks","80px Auto 2fr");
  await app.submit("id:Column tracks");
  expect(app.value("id:Columns")).toEqual("3");
  expect(app.value("id:Column tracks")).toEqual("80px 1fr 2fr");
  await app.keyboard.press("mod+z");
  expect(app.value("id:Columns")).toEqual("2");
});

test("vector points use canvas editing and absolute coordinates", async () => {
  const app = await open("..", { ...desktop, height: 1600 });
  await app.press("id:Create project");
  await app.keyboard.press("r");
  await app.press("id:canvas");
  expect(app.texts().includes("Vector path")).toEqual(false);
  await app.keyboard.press("enter");
  await app.press("id:vertex-0");
  const x = app.value("id:Vector X");
  await app.clear("id:Vector X");
  await app.type("id:Vector X", "25");
  await app.submit("id:Vector X");
  expect(app.value("id:Vector X")).toEqual("25");
  await app.keyboard.press("mod+z");
  await app.keyboard.press("enter");
  await app.press("id:vertex-0");
  expect(app.value("id:Vector X")).toEqual(x);
});

test("layer range and toggle keep visible artwork stationary", async () => {
  const app = await open("..", desktop);
  await app.press("id:Create project");
  for (const x of [130, 320, 510]) {
    await app.keyboard.press("r");
    await app.press("id:canvas", { position: { x, y: 300 } });
  }
  const before = app.layout("id:object-0")!;
  await app.press("id:layer-0");
  expect(app.layout("id:object-0")!.x).toEqual(before.x);
  expect(app.layout("id:object-0")!.y).toEqual(before.y);
  await app.keyboard.down("shift");
  await app.press("id:layer-2");
  await app.keyboard.up("shift");
  await app.keyboard.down("ctrl");
  await app.press("id:layer-1");
  await app.keyboard.up("ctrl");
  await app.keyboard.press("backspace");
  expect(app.count("id:layer-0")).toEqual(0);
  expect(app.count("id:layer-1")).toEqual(1);
  expect(app.count("id:layer-2")).toEqual(0);
  await app.keyboard.press("mod+z");
  expect(app.layout("id:object-0")!.x).toEqual(before.x);
});

test("Shift click selects the visible layer range and deleting it is undoable", async () => {
  const app = await open("..", desktop);
  await app.press("id:Create project");
  for (const x of [100, 280, 460, 640]) {
    await app.keyboard.press("r");
    await app.press("id:canvas", { position: { x, y: 240 } });
  }
  await app.press("id:layer-0");
  await app.keyboard.down("shift");
  await app.press("id:layer-2");
  await app.keyboard.up("shift");
  await app.keyboard.press("backspace");
  for (const id of [0, 1, 2]) expect(app.count("id:layer-" + id)).toEqual(0);
  expect(app.count("id:layer-3")).toEqual(1);
  await app.keyboard.press("mod+z");
  for (const id of [0, 1, 2, 3]) expect(app.count("id:layer-" + id)).toEqual(1);
});

function dimensions(app: Awaited<ReturnType<typeof open>>) {
  return async (id: "Width" | "Height", value: string) => {
    await app.clear("id:" + id);
    await app.type("id:" + id, value);
    await app.submit("id:" + id);
  };
}

test("Resize to fit changes frame edges without zooming or moving the child", async () => {
  const app = await open("..", desktop);
  await app.press("id:Create project");
  await app.keyboard.press("shift+0");
  const set = dimensions(app);
  await app.keyboard.press("f");
  await app.press("id:canvas",{position:{x:100,y:100}});
  await set("Width","520");
  await set("Height","420");
  await app.keyboard.press("r");
  await app.press("id:canvas",{position:{x:190,y:200}});
  await set("Width","83.5");
  await set("Height","42");
  const before=app.layout("id:object-1")!;
  await app.keyboard.press("shift+enter");
  await app.press("id:Resize to fit");
  expect(app.value("id:Width")).toEqual("83.5");
  expect(app.value("id:Height")).toEqual("42");
  expect(app.layout("id:object-1")!.x).toEqual(before.x);
  expect(app.layout("id:object-1")!.y).toEqual(before.y);
  expect(app.texts()).toContain("100%");
  await app.keyboard.press("mod+z");
  expect(app.value("id:Width")).toEqual("520");
  expect(app.value("id:Height")).toEqual("420");
  await app.keyboard.press("alt+mod+shift+r");
  expect(app.value("id:Width")).toEqual("83.5");
});

test("Resize to fit uses both padding axes and keeps automatic layout responsive", async () => {
  const app = await open("..", { ...desktop, height: 1500 });
  await app.press("id:Create project");
  await app.keyboard.press("f");
  await app.press("id:canvas", { position: { x: 120, y: 200 } });
  const set = dimensions(app);
  await set("Width", "320");
  await set("Height", "240");
  await app.keyboard.press("r");
  await app.press("id:canvas", { position: { x: 170, y: 220 } });
  await set("Width", "120");
  await set("Height", "80");
  await app.keyboard.press("shift+enter");
  await app.press("id:Vertical");
  await app.press("id:Resize to fit");
  expect(app.value("id:Width")).toEqual("120");
  expect(app.value("id:Height")).toEqual("80");
  await app.clear("id:Padding");
  await app.type("id:Padding", "12");
  await app.submit("id:Padding");
  expect(app.value("id:Width")).toEqual("144");
  expect(app.value("id:Height")).toEqual("104");
});

test("An oversized comment keeps the draft and does not post an invalid thread", async () => {
  const app = await open("..", desktop);
  await app.press("id:Create project");
  await app.keyboard.press("c");
  await app.press("id:canvas");
  const text = "评".repeat(2731);
  await app.type("id:Comment text", text);
  await app.submit("id:Comment text");
  expect(app.texts()).toContain("Comment exceeds 8192 bytes");
  expect(app.value("id:Comment text")).toEqual(text);
  await app.clear("id:Comment text");
  await app.type("id:Comment text", "Review");
  await app.submit("id:Comment text");
  expect(app.count("id:comment-pin-0")).toEqual(1);
  expect(app.count("id:comment-pin-1")).toEqual(0);
});

test("Smart Animate follows a frame link when clicking a child", async () => {
  const app = await open("..",{width:1440,height:1280,platform:"macos"});
  await app.press("id:Create project");
  const set = dimensions(app);
  for (const [tool,x,y] of [["f",80,160],["r",115,190],["f",510,160]] as const) {
    await app.keyboard.press(tool);
    await app.press("id:canvas",{position:{x,y}});
    if (tool === "f") {
      await set("Width", "320");
      await set("Height", "240");
    }
  }
  await app.press("id:layer-0");
  await app.press("Prototype");
  await app.press("id:Add interaction");
  await app.press("id:Prototype transition");
  await app.press("id:Prototype transition-1");
  expect(app.value("id:Transition duration")).toEqual("300");
  await app.press("Choose destination");
  await app.press("id:destination-2");
  await app.press("id:Play");
  expect(app.texts()).toContain("Frame 1");
  await app.press("id:object-1");
  await app.wait(390);
  expect(app.texts()).toContain("Frame 2");
  await app.press("Exit preview");
  expect(app.count("id:layer-0")).toEqual(1);
});
