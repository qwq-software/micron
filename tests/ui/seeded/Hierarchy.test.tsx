import { expect, open, test } from "../runtime";

const desktop = { width: 1440, height: 1020, platform: "macos" as const };
async function pair() {
  const app = await open("..", desktop);
  await app.press("⭐ Icon");
  await app.keyboard.press("shift+0");
  for (const x of [140, 380]) {
    await app.keyboard.press("r");
    await app.press("id:canvas", { position: { x, y: 240 } });
  }
  return app;
}

test("Tab starts from either end of the layer list and skips locked rows", async () => {
  const app = await pair();
  const top = app.value("id:X");
  await app.keyboard.press("escape");
  await app.keyboard.press("tab");
  expect(app.value("id:X")).toEqual(top);
  await app.keyboard.press("escape");
  await app.keyboard.press("shift+tab");
  const bottom = app.value("id:X");
  expect(Number(top) - Number(bottom)).toEqual(240);
  await app.keyboard.press("mod+shift+l");
  await app.keyboard.press("tab");
  expect(app.value("id:X")).toEqual(top);
  await app.keyboard.press("shift+tab");
  expect(app.value("id:X")).toEqual(top);
  await app.keyboard.press("mod+z");
  expect(app.value("id:X")).toEqual(bottom);
});

test("zoom keyboard equivalents match the menu without changing selection", async () => {
  const app = await pair();
  const x = app.value("id:X");
  await app.keyboard.press("mod+=");
  expect(app.texts()).toContain("200%");
  await app.keyboard.press("mod+-");
  expect(app.texts()).toContain("100%");
  await app.keyboard.press("shift+=");
  expect(app.texts()).toContain("200%");
  await app.keyboard.press("shift+0");
  expect(app.value("id:X")).toEqual(x);
});

test("navigate nested selection and insert a duplicate in layout order", async () => {
  const app = await pair();
  await app.keyboard.press("mod+a");
  await app.keyboard.press("shift+a");
  expect(app.value("id:Width")).toEqual("360");
  await app.keyboard.press("enter");
  expect(app.value("id:X")).toEqual("0");
  await app.keyboard.press("tab");
  expect(app.value("id:X")).toEqual("240");
  await app.keyboard.press("shift+tab");
  expect(app.value("id:X")).toEqual("0");
  await app.keyboard.press("mod+d");
  expect(app.value("id:X")).toEqual("240");
  await app.keyboard.press("tab");
  expect(app.value("id:X")).toEqual("480");
  await app.keyboard.press("shift+enter");
  expect(app.value("id:Width")).toEqual("600");
  await app.keyboard.press("mod+z");
  await app.keyboard.press("shift+enter");
  expect(app.value("id:Width")).toEqual("360");
});

test("group wraps children and ungroup restores world coordinates", async () => {
  const app = await pair();
  const right = app.value("id:X");
  await app.keyboard.press("mod+a");
  await app.keyboard.press("mod+g");
  expect(app.value("id:Width")).toEqual("360");
  await app.keyboard.press("escape");
  await app.press("id:object-5");
  expect(app.value("id:Width")).toEqual("360");
  await app.keyboard.press("enter");
  expect(app.value("id:Width")).toEqual("120");
  await app.keyboard.press("shift+enter");
  await app.keyboard.press("mod+shift+g");
  await app.press("id:layer-5");
  expect(app.value("id:X")).toEqual(right);
});

test("arithmetic, invalid feedback, mixed widths and batch undo", async () => {
  const app = await pair();
  const width = async (s: string) => {
    await app.clear("id:Width");
    await app.type("id:Width", s);
    await app.submit("id:Width");
  };
  await width("60+8");
  expect(app.value("id:Width")).toEqual("68");
  await width("error");
  expect(app.value("id:Width")).toEqual("Invalid");
  await width("83.5*2");
  expect(app.value("id:Width")).toEqual("167");
  await app.keyboard.press("mod+a");
  expect(app.value("id:Width")).toEqual("Mixed");
  await width("168");
  expect(app.value("id:Width")).toEqual("168");
  await app.keyboard.press("mod+z");
  expect(app.value("id:Width")).toEqual("Mixed");
  await app.press("id:layer-4");
  expect(app.value("id:Width")).toEqual("120");
  await app.drag("id:scrub-Width", { x: 12, y: 0 });
  expect(app.value("id:Width")).toEqual("132");
});

test("same-page copies stay in a plain frame and cross-page copies detach", async () => {
  const app = await pair();
  await app.keyboard.press("mod+a");
  await app.keyboard.press("alt+mod+g");
  await app.press("id:layer-4");
  await app.keyboard.press("mod+d");
  expect(app.value("id:X")).toEqual("0");
  expect(app.count("id:Horizontal constraint")).toEqual(1);
  await app.keyboard.press("mod+c");
  await app.keyboard.press("mod+v");
  expect(app.value("id:X")).toEqual("16");
  await app.keyboard.press("shift+enter");
  expect(app.value("id:Width")).toEqual("360");
  await app.press("id:add-page");
  await app.keyboard.press("mod+v");
  expect(app.count("id:Horizontal constraint")).toEqual(0);
  expect(app.value("id:Width")).toEqual("120");
});

test("vertical auto layout infers the gap and wraps a single undo step", async () => {
  const app = await open("..", desktop);
  await app.press("⭐ Icon");
  await app.keyboard.press("shift+0");
  for (const y of [180, 300]) {
    await app.keyboard.press("r");
    await app.press("id:canvas", { position: { x: 140, y } });
  }
  await app.keyboard.press("mod+a");
  await app.keyboard.press("shift+a");
  expect(app.value("id:Gap")).toEqual("40");
  expect(app.value("id:Height")).toEqual("200");
  await app.keyboard.press("mod+z");
  expect(app.value("id:Height")).toEqual("80");
  expect(app.count("id:layer-6")).toEqual(0);
});

test("page icon is editable text and survives duplicate and undo", async () => {
  const app = await open("..", desktop);
  await app.rightClick("id:page-0");
  await app.press("Rename page");
  expect(app.value("id:rename")).toEqual("⭐ Icon");
  await app.clear("id:rename");
  await app.type("id:rename", "✦ Symbols");
  await app.submit("id:rename");
  expect(app.texts()).toContain("✦ Symbols");
  await app.rightClick("id:page-0");
  await app.press("Duplicate page");
  expect(app.texts()).toContain("✦ Symbols 1");
  await app.keyboard.press("mod+z");
  await app.keyboard.press("mod+z");
  expect(app.texts()).toContain("⭐ Icon");
});

test("fractional width survives a selection change and undo", async () => {
  const app = await pair();
  await app.clear("id:Width");
  await app.type("id:Width", "167/2");
  await app.submit("id:Width");
  await app.press("id:layer-4");
  await app.press("id:layer-5");
  expect(app.value("id:Width")).toEqual("83.5");
  await app.keyboard.press("mod+z");
  expect(app.value("id:Width")).toEqual("120");
});

test("reorder siblings in Layers and undo", async () => {
  const app = await pair();
  const before = app.layout("id:layer-5")!.y;
  await app.drag("id:layer-5", {x: 0, y: 36});
  expect(app.layout("id:layer-5")!.y > before).toEqual(true);
  await app.keyboard.press("mod+z");
  expect(app.layout("id:layer-5")!.y).toEqual(before);
});

test("edit gap on canvas then restore by undo", async () => {
  const app=await pair();
  await app.keyboard.press("mod+a");
  await app.keyboard.press("shift+a");
  const gap=Number(app.value("id:Gap"));
  await app.drag("id:Layout gap",{x:16,y:0});
  expect(app.value("id:Gap")).toEqual(String(gap+16));
  await app.keyboard.press("mod+z");
  expect(app.value("id:Gap")).toEqual(String(gap));
});

test("stack a fill and undo the paint layer",async()=>{
  const app=await pair();
  await app.press("id:Add fill");
  expect(app.value("id:Layer alpha")).toEqual("40");
  await app.keyboard.press("mod+z");
  expect(app.value("id:Layer alpha")).toEqual(null);
});

test("Shift constrains a drag, Escape cancels an in-progress move",async()=>{
 const app=await pair();
 const x=Number(app.value("id:X"));
 const y=app.value("id:Y");
 await app.keyboard.down("shift");
 await app.drag("id:object-5",{x:60,y:14});
 await app.keyboard.up("shift");
 expect(app.value("id:X")).toEqual(String(x+60));
 expect(app.value("id:Y")).toEqual(y);
 await app.dragAndHold("id:object-5",{x:60,y:90});
 await app.keyboard.press("escape");
 await app.drop();
 expect(app.value("id:X")).toEqual(String(x+60));
 expect(app.value("id:Y")).toEqual(y);
});

test("fractional zoom survives a page switch and steps to the next preset", async () => {
  const app = await open("..", desktop);
  await app.press("100%");
  await app.type("id:Zoom value", "93.4%");
  await app.submit("id:Zoom value");
  await app.press("id:page-0");
  await app.press("id:page-1");
  await app.press("93%");
  expect(app.value("id:Zoom value")).toEqual("93.4%");
  await app.press("Zoom in");
  expect(app.texts()).toContain("100%");
});

test("centered resize, undo and cancel a second resize without losing redo", async () => {
  const app = await pair();
  const x = Number(app.value("id:X"));
  const width = Number(app.value("id:Width"));
  await app.keyboard.down("alt");
  await app.drag("id:resize-5-1-0", { x: 22, y: 0 });
  await app.keyboard.up("alt");
  expect(app.value("id:X")).toEqual(String(x - 22));
  expect(app.value("id:Width")).toEqual(String(width + 44));
  await app.keyboard.press("mod+z");
  await app.dragAndHold("id:resize-5-1-0", { x: 50, y: 0 });
  expect(app.value("id:Width")).toEqual(String(width + 50));
  await app.keyboard.press("escape");
  await app.drop();
  expect(app.value("id:Width")).toEqual(String(width));
  await app.keyboard.press("mod+shift+z");
  expect(app.value("id:Width")).toEqual(String(width + 44));
});

test("Dev Mode exposes selected layer CSS and live export preview", async () => {
  const app = await open("..", desktop);
  await app.keyboard.press("r");
  await app.drag("id:canvas", { x: 148, y: 74 });
  await app.press("id:tool-false-3");
  const css = app.layout("id:Copy CSS")!;
  const format = app.layout("id:Inspect format")!;
  expect(css.x >= format.x + format.width).toEqual(true);
  expect(css.x + css.width <= desktop.width).toEqual(true);
  expect(app.texts()).toContain("148 × 74");
  expect(app.texts().join(" ")).toContain("width: 148px");
  await app.press("id:Export preview");
  expect(app.texts()).toContain("148 × 74");
  await app.press("1x");
  await app.press("id:pick-2x");
  expect(app.texts()).toContain("296 × 148");
  await app.press("PNG");
  await app.press("id:pick-SVG");
  expect(app.texts()).toContain("SVG");
  await app.press("id:Export options");
  expect(app.texts()).toContain("Include id attribute");
  expect(app.texts()).toContain("Outline text");
});

test("Dev Mode clipboard contains the CSS, JSON and SVG of the selected rectangle", async () => {
  const app = await open("..", desktop);
  await app.keyboard.press("r");
  await app.drag("id:canvas", { x: 148, y: 74 });
  await app.press("id:tool-false-3");
  await app.press("id:Copy CSS");
  const css = app.clipboard();
  expect(css).toContain("width: 148px");
  await app.keyboard.press("escape");
  await app.press("id:Inspect format");
  await app.press("id:format-JSON");
  await app.press("id:Copy JSON");
  const spec = JSON.parse(app.clipboard() ?? "{}");
  expect(spec.width).toEqual(148);
  expect(spec.css).toEqual(css);
  await app.keyboard.press("escape");
  await app.press("id:Inspect SVG");
  expect(app.clipboard()).toContain('width="148" height="74"');
});

test("Lock ratio also constrains a canvas edge handle", async () => {
  const app = await open("..", desktop);
  await app.keyboard.press("r");
  await app.drag("id:canvas", { x: 148, y: 74 });
  await app.press("id:Lock ratio");
  await app.drag("id:resize-4-1-0", { x: 40, y: 0 });
  expect(app.value("id:Width")).toEqual("188");
  expect(app.value("id:Height")).toEqual("94");
  await app.clear("id:Width");
  await app.type("id:Width", "83.5");
  await app.submit("id:Width");
  expect(app.value("id:Width")).toEqual("83.5");
  expect(app.value("id:Height")).toEqual("41.75");
  await app.keyboard.press("mod+z");
  expect(app.value("id:Width")).toEqual("188");
  expect(app.value("id:Height")).toEqual("94");
  await app.keyboard.down("ctrl");
  await app.drag("id:resize-4-1-0", { x: 12, y: 0 });
  await app.keyboard.up("ctrl");
  expect(app.value("id:Width")).toEqual("200");
  expect(app.value("id:Height")).toEqual("94");
});

test("scrollbar pans the viewport without changing the selection or geometry", async () => {
  const app = await pair();
  const x = app.value("id:X");
  const before = app.layout("id:object-5")!;
  await app.drag("id:Scroll canvas horizontally", { x: 30, y: 0 });
  const after = app.layout("id:object-5")!;
  expect(after.x < before.x).toEqual(true);
  expect(after.y).toEqual(before.y);
  expect(app.value("id:X")).toEqual(x);
});

test("fractional frame coordinates agree with handoff after parent moves", async () => {
  const app = await pair();
  const set = async (key:string, value:string) => {
    await app.clear("id:"+key);
    await app.type("id:"+key,value);
    await app.submit("id:"+key);
  };
  await app.keyboard.press("mod+a");
  await app.keyboard.press("mod+g");
  await set("X","-85.375");
  await app.keyboard.press("enter");
  await set("X","12.875");
  await set("Width","83.5");
  await app.press("id:tool-false-3");
  const spec=app.texts().join(" ");
  expect(spec).toContain("83.5 × 80");
  expect(spec).toContain("width: 83.5px");
  expect(spec).toContain("left: 12.875px;");
  expect(app.texts()).toContain("23.625");
  await app.press("id:Inspect format");
  await app.press("id:format-JSON");
  await app.press("id:Copy JSON");
  const handoff = JSON.parse(app.clipboard() ?? "{}");
  expect(handoff.width).toEqual(83.5);
  expect(handoff.parent).toEqual("Group");
  expect(handoff.left).toEqual(12.875);
  expect(handoff.right).toEqual(23.625);
  expect(handoff.bottom).toEqual(0);
  expect(handoff.css).toContain("left: 12.875px;");
});

test("canvas padding modifiers, cancel and remove auto layout preserve history", async () => {
  const app = await pair();
  await app.keyboard.press("mod+a");
  await app.keyboard.press("shift+a");
  const gap = Number(app.value("id:Gap"));
  await app.keyboard.down("shift");
  await app.drag("id:Layout gap", {x: 17, y: 0});
  await app.keyboard.up("shift");
  expect(app.value("id:Gap")).toEqual(String(gap + 20));
  await app.keyboard.down("alt");
  await app.keyboard.down("shift");
  await app.drag("id:Inset top", {x: 0, y: 13});
  await app.keyboard.up("shift");
  await app.keyboard.up("alt");
  expect(app.value("id:Padding")).toEqual("13");
  await app.keyboard.down("alt");
  await app.drag("id:Inset right", {x: -5, y: 0});
  await app.keyboard.up("alt");
  expect(app.value("id:Padding left")).toEqual("18");
  expect(app.value("id:Padding right")).toEqual("18");
  expect(app.value("id:Padding bottom")).toEqual("13");
  await app.dragAndHold("id:Inset bottom", {x: 0, y: -9});
  await app.keyboard.press("escape");
  await app.drop();
  expect(app.value("id:Padding bottom")).toEqual("13");
  await app.keyboard.press("mod+z");
  expect(app.value("id:Padding")).toEqual("13");
  const width = app.value("id:Width");
  await app.keyboard.press("alt+shift+a");
  expect(app.value("id:Gap")).toEqual(null);
  expect(app.value("id:Width")).toEqual(width);
  await app.keyboard.press("mod+z");
  expect(app.value("id:Gap")).toEqual(String(gap + 20));
  expect(app.value("id:Padding")).toEqual("13");
});

test("grid row and column gaps drag independently on canvas", async () => {
  const app = await pair();
  await app.keyboard.press("r");
  await app.press("id:canvas", { position: {x: 580, y: 240} });
  await app.keyboard.press("mod+a");
  await app.press("id:Grid");
  const x = Number(app.value("id:Gap"));
  const y = Number(app.value("id:Cross gap"));
  await app.drag("id:Layout cross gap", {x: 0, y: 12});
  expect(app.value("id:Cross gap")).toEqual(String(y + 12));
  expect(app.value("id:Gap")).toEqual(String(x));
  await app.drag("id:Layout gap", {x: 9, y: 0});
  expect(app.value("id:Gap")).toEqual(String(x + 9));
  await app.keyboard.press("mod+z");
  expect(app.value("id:Gap")).toEqual(String(x));
  expect(app.value("id:Cross gap")).toEqual(String(y + 12));
});

test("spacing input on canvas supports opposite and all sides, expressions and escape", async () => {
  const app = await pair();
  await app.keyboard.press("mod+a");
  await app.keyboard.press("shift+a");
  const enter = async (value: string) => {
    await app.clear("id:Canvas spacing");
    await app.type("id:Canvas spacing", value);
    await app.submit("id:Canvas spacing");
  };
  await app.keyboard.down("alt");
  await app.drag("id:Inset left", { x: 0, y: 0 });
  await app.keyboard.up("alt");
  await enter("6*3");
  expect(app.value("id:Padding left")).toEqual("18");
  expect(app.value("id:Padding right")).toEqual("18");
  await app.keyboard.down("alt");
  await app.keyboard.down("shift");
  await app.drag("id:Inset top", { x: 0, y: 0 });
  await app.keyboard.up("shift");
  await app.keyboard.up("alt");
  await enter("11");
  expect(app.value("id:Padding")).toEqual("11");
  await app.drag("id:Layout gap", { x: 0, y: 0 });
  const before = app.value("id:Gap");
  await enter("8/0");
  expect(app.value("id:Gap")).toEqual(before);
  await app.keyboard.press("escape");
  expect(app.value("id:Canvas spacing")).toEqual(null);
  await app.keyboard.press("mod+z");
  expect(app.value("id:Padding left")).toEqual("18");
});

test("spacing inspector keeps mixed insets on collapse and can edit all sides", async () => {
  const app = await pair();
  await app.keyboard.press("mod+a");
  await app.keyboard.press("shift+a");
  await app.press("id:Individual padding");
  const set = async (value: string) => {
    await app.clear("id:Padding top");
    await app.type("id:Padding top", value);
    await app.submit("id:Padding top");
  };
  await set("17");
  await app.press("id:Individual padding");
  expect(app.value("id:Padding")).toEqual("Mixed");
  await app.press("id:Individual padding");
  expect(app.value("id:Padding top")).toEqual("17");
  await app.keyboard.down("ctrl");
  await app.drag("id:Padding top", { x: 0, y: 0 });
  await app.keyboard.up("ctrl");
  await set("27");
  for (const edge of ["top","left","bottom","right"]) {
    expect(app.value("id:Padding " + edge)).toEqual("27");
  }
  await app.keyboard.press("mod+z");
  expect(app.value("id:Padding top")).toEqual("17");
});

test("matching layers selects the same child in a duplicate frame and undo restores both widths", async () => {
  const app = await pair();
  await app.keyboard.press("mod+a");
  await app.keyboard.press("shift+a");
  await app.keyboard.press("mod+d");
  await app.keyboard.press("enter");
  const width = async (value: string) => {
    await app.clear("id:Width");
    await app.type("id:Width", value);
    await app.submit("id:Width");
  };
  await width("88");
  await app.keyboard.press("alt+mod+a");
  expect(app.value("id:Width")).toEqual("Mixed");
  await width("96");
  expect(app.value("id:Width")).toEqual("96");
  await app.keyboard.press("mod+z");
  expect(app.value("id:Width")).toEqual("Mixed");
});

test("actions select by fill across different sizes without recording a document edit", async () => {
  const app = await pair();
  await app.clear("id:Width");
  await app.type("id:Width","84");
  await app.submit("id:Width");
  await app.keyboard.press("mod+k");
  await app.type("id:actions-query","Select all with same fill");
  await app.submit("id:actions-query");
  expect(app.value("id:Width")).toEqual("Mixed");
  await app.keyboard.press("mod+z");
  expect(app.value("id:Width")).toEqual("120");
});

test("stack commands move one sibling or to the edge without moving the canvas object", async () => {
  const app = await pair();
  await app.keyboard.press("r");
  await app.press("id:canvas", {position:{x:580,y:240}});
  const y = (i: number) => app.layout("id:layer-" + i)!.y;
  const x = app.value("id:X");
  const first = y(6), middle = y(5), last = y(4);
  await app.keyboard.press("mod+[");
  expect(y(6)).toEqual(middle);
  expect(y(4)).toEqual(last);
  await app.rightClick("id:object-6");
  await app.press("id:context-Send to back");
  expect(y(6)).toEqual(last);
  expect(app.value("id:X")).toEqual(x);
  await app.keyboard.press("mod+z");
  expect(y(6)).toEqual(middle);
  await app.keyboard.press("mod+]");
  expect(y(6)).toEqual(first);
  await app.keyboard.press("mod+]");
  await app.keyboard.press("mod+z");
  expect(y(6)).toEqual(middle);
  await app.keyboard.press("mod+shift+z");
  expect(y(6)).toEqual(first);
});

test("flow arrows reorder instead of nudging and retain history at the boundary", async () => {
  const app = await pair();
  await app.keyboard.press("mod+a");
  await app.keyboard.press("shift+a");
  await app.keyboard.press("enter");
  expect(app.value("id:X")).toEqual("0");
  await app.keyboard.press("right");
  expect(app.value("id:X")).toEqual("240");
  await app.keyboard.press("down");
  expect(app.value("id:Y")).toEqual("0");
  await app.keyboard.press("right");
  await app.keyboard.press("mod+z");
  expect(app.value("id:X")).toEqual("0");
  await app.keyboard.press("left");
  await app.keyboard.press("mod+shift+z");
  expect(app.value("id:X")).toEqual("240");
  await app.keyboard.press("mod+]");
  expect(app.value("id:X")).toEqual("0");
  await app.keyboard.press("mod+[");
  expect(app.value("id:X")).toEqual("240");
});

test("grid arrows cross rows in the same column and undo restores the cell", async () => {
  const app = await pair();
  await app.keyboard.press("r");
  await app.press("id:canvas", {position:{x:580,y:240}});
  await app.keyboard.press("mod+a");
  await app.press("id:Grid");
  expect(app.value("id:Columns")).toEqual("2");
  await app.keyboard.press("enter");
  const x = app.value("id:X"), y = app.value("id:Y");
  await app.keyboard.press("down");
  expect(app.value("id:X")).toEqual(x);
  expect(Number(app.value("id:Y")) > Number(y)).toEqual(true);
  await app.keyboard.press("mod+z");
  expect(app.value("id:Y")).toEqual(y);
});

test("Shift alignment preserves the selection shape and centering undoes in one step", async () => {
  const app = await open("..", desktop);
  await app.press("id:add-page");
  await app.keyboard.press("shift+0");
  await app.keyboard.press("f");
  await app.press("id:canvas", {position: {x: 100, y: 100}});
  for (const [x, y] of [[120,120], [260,180]]) {
    await app.keyboard.press("r");
    await app.press("id:canvas", {position: {x, y}});
  }
  await app.press("id:expand-4");
  await app.keyboard.down("shift");
  await app.press("id:layer-5");
  await app.press("id:Right");
  await app.keyboard.up("shift");
  const pos = (i: number) => {
    const {x,y} = app.layout("id:object-" + i)!;
    const parent = app.layout("id:object-4")!;
    return [x-parent.x,y-parent.y];
  };
  expect(pos(5)).toEqual([60,20]);
  expect(pos(6)).toEqual([200,80]);
  await app.press("id:Center both");
  expect(pos(5)).toEqual([130,50]);
  expect(pos(6)).toEqual([130,50]);
  await app.keyboard.press("mod+z");
  expect(pos(5)).toEqual([60,20]);
  expect(pos(6)).toEqual([200,80]);
  await app.keyboard.press("mod+z");
  expect(pos(5)).toEqual([20,20]);
  expect(pos(6)).toEqual([160,80]);
});

test("ungroup a frame or auto layout without deleting children and undo once", async () => {
  const app = await pair();
  const geometry = () => [4,5].map(i => {
    const {x,y,width,height} = app.layout("id:object-"+i)!;
    return [x,y,width,height];
  });
  const initial = geometry();
  await app.keyboard.press("mod+a");
  await app.keyboard.press("alt+mod+g");
  expect(app.count("id:layer-6")).toEqual(1);
  await app.keyboard.press("mod+shift+g");
  expect(app.count("id:layer-6")).toEqual(0);
  expect(geometry()).toEqual(initial);
  await app.keyboard.press("mod+z");
  expect(app.count("id:layer-6")).toEqual(1);
  await app.keyboard.press("shift+a");
  const arranged = geometry();
  await app.keyboard.press("mod+backspace");
  expect(app.count("id:layer-6")).toEqual(0);
  expect(geometry()).toEqual(arranged);
  await app.keyboard.press("mod+z");
  expect(app.count("id:layer-6")).toEqual(1);
  expect(app.count("id:Gap")).toEqual(1);
  expect(geometry()).toEqual(arranged);
});

test("sibling fill resizes both children and undoes the parent sizing change", async () => {
  const app = await pair();
  await app.keyboard.press("mod+a");
  await app.keyboard.press("shift+a");
  await app.keyboard.press("enter");
  await app.keyboard.press("mod+a");
  await app.press("id:Width sizing");
  await app.press("Fill container");
  await app.keyboard.press("shift+enter");
  await app.clear("id:Width");
  await app.type("id:Width", "460");
  await app.submit("id:Width");
  for (const id of [4, 5]) {
    await app.press("id:layer-" + id);
    expect(app.value("id:Width")).toEqual("170");
  }
  await app.keyboard.press("mod+z");
  await app.keyboard.press("mod+z");
  expect(app.value("id:Width")).toEqual("120");
  await app.keyboard.press("shift+enter");
  expect(app.count("Hug")).toEqual(2);
});

test("frame constraints apply to both children in one edit", async () => {
  const app = await pair();
  await app.keyboard.press("mod+a");
  await app.keyboard.press("alt+mod+g");
  await app.press("id:layer-4");
  await app.keyboard.press("mod+a");
  await app.press("id:Horizontal constraint");
  await app.press("id:constraint-0-1");
  await app.keyboard.press("shift+enter");
  await app.clear("id:Width");
  await app.type("id:Width", "460");
  await app.submit("id:Width");
  await app.press("id:layer-4");
  expect(app.value("id:X")).toEqual("100");
  await app.press("id:layer-5");
  expect(app.value("id:X")).toEqual("340");
});

test("mixed constraints resolve to the same pin and undo together", async () => {
  const app = await pair();
  await app.keyboard.press("mod+a");
  await app.keyboard.press("alt+mod+g");
  await app.press("id:layer-4");
  await app.press("id:Horizontal constraint");
  await app.press("id:constraint-0-1");
  await app.keyboard.press("mod+a");
  expect(app.count("Mixed")).toEqual(1);
  await app.press("id:constraint-pin-0-1");
  expect(app.count("Mixed")).toEqual(0);
  await app.keyboard.press("mod+z");
  expect(app.count("Mixed")).toEqual(1);
  await app.press("id:constraint-center");
  expect(app.count("Mixed")).toEqual(0);
});

test("ignore auto layout switches the whole selection and restores fill on undo", async () => {
  const app = await pair();
  await app.keyboard.press("mod+a");
  await app.keyboard.press("shift+a");
  await app.keyboard.press("enter");
  await app.keyboard.press("mod+a");
  await app.press("id:Width sizing");
  await app.press("Fill container");
  await app.press("id:Absolute position");
  expect(app.count("id:Width sizing")).toEqual(0);
  expect(app.count("id:Horizontal constraint")).toEqual(1);
  await app.keyboard.press("mod+z");
  expect(app.count("id:Width sizing")).toEqual(1);
  expect(app.count("id:Horizontal constraint")).toEqual(0);
});

test("duplicate repeats a fractional translation and rotation as one undo step", async () => {
  const app = await pair();
  const x = Number(app.value("id:X"));
  await app.keyboard.press("mod+d");
  expect(app.value("id:X")).toEqual(String(x));
  for (const [id, value] of [["X", String(x + 20.25)], ["Rotation", "15"]]) {
    await app.clear("id:" + id);
    await app.type("id:" + id, value);
    await app.submit("id:" + id);
  }
  await app.keyboard.press("mod+d");
  expect(app.value("id:X")).toEqual(String(x + 40.5));
  expect(app.value("id:Rotation")).toEqual("30°");
  await app.keyboard.press("mod+z");
  expect(app.value("id:X")).toEqual(String(x + 20.25));
  expect(app.value("id:Rotation")).toEqual("15°");
});
