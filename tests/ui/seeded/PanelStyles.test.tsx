import {expect,open,test} from "../runtime";
const desktop={width:1440,height:1200,platform:"macos" as const};
test("picker formats share color and opacity across tab changes",async()=>{
 const app=await open("..",desktop);
 await app.press("id:swatch-Fill color");
 await app.type("id:Picker hex","9747FF");
 await app.press("id:Color format");
 expect(app.value("id:Picker red")).toEqual("151");
 expect(app.value("id:Picker green")).toEqual("71");
 expect(app.value("id:Picker blue")).toEqual("255");
 const set=async(id:string,value:string)=>{
  await app.clear("id:"+id);await app.type("id:"+id,value);await app.submit("id:"+id);
 };
 await set("Picker red","64");await set("Picker opacity","55");
 await app.press("Libraries");await app.press("Custom");
 await app.press("id:Color format");
 expect(app.value("id:Picker hex")).toEqual("4047FF");
 expect(app.value("id:Picker opacity")).toEqual("55");
 await app.press("id:Close color");
 expect(app.value("id:Fill color")).toEqual("4047FF");
});
test("comment settings control visibility, drafts dismiss without posting",async()=>{
 const app=await open("..",desktop);
 await app.keyboard.press("c");
 await app.press("id:canvas");
 await app.type("id:Comment text","Not submitted");
 await app.keyboard.press("escape");
 expect(app.count("id:comment-pin-0")).toEqual(0);
 await app.keyboard.press("c");await app.press("id:canvas");
 await app.type("id:Comment text","Review");await app.submit("id:Comment text");
 expect(app.count("id:comment-pin-0")).toEqual(1);
 await app.press("id:Comment settings");await app.press("id:Toggle comment pins");
 expect(app.count("id:comment-pin-0")).toEqual(0);
 expect(app.texts()).toContain("Review");
});

test("typography fields form two non-overlapping rows on a compact desktop", async () => {
  const app = await open("..", {width: 1024, height: 768, platform: "macos"});
  await app.press("id:add-page");
  await app.keyboard.press("t");
  await app.press("id:canvas");
  await app.type("id:inline-text", "Sample");
  await app.submit("id:inline-text");
  const size = app.layout("id:Font size")!;
  const leading = app.layout("id:Line height")!;
  const tracking = app.layout("id:Letter spacing")!;
  const paragraph = app.layout("id:Paragraph spacing")!;
  expect(size.y).toEqual(leading.y);
  expect(tracking.y).toEqual(paragraph.y);
  expect(size.y + size.height < tracking.y).toEqual(true);
  expect(size.x + size.width < leading.x).toEqual(true);
  expect(tracking.x + tracking.width < paragraph.x).toEqual(true);
  expect(size.x).toEqual(tracking.x);
  expect(leading.x).toEqual(paragraph.x);
  expect(paragraph.x + paragraph.width <= 1024).toEqual(true);
});

test("color controls and comment composer stay in a narrow viewport", async () => {
  const app = await open("..", {width: 960, height: 540, platform: "macos"});
  const inside = (id: string) => {
    const box = app.layout("id:" + id)!;
    expect(box.x >= 0 && box.y >= 0 && box.width > 0 && box.height > 0).toEqual(true);
    expect(box.x + box.width <= 960 && box.y + box.height <= 540).toEqual(true);
  };
  await app.press("id:swatch-Fill color");
  for (const id of ["Close color","SV","Hue","Alpha","Picker hex","Picker opacity"]) inside(id);
  await app.press("id:Close color");
  await app.keyboard.press("c");
  const {width, height} = app.layout("id:canvas")!;
  await app.press("id:canvas", {position: {x: width - 24, y: height - 110}});
  inside("Comment text");
  await app.type("id:Comment text","Review the spacing");
  inside("Post comment");
});


test("page styles save the current color and leave the canvas unchanged", async () => {
  const app = await open("..", {width: 1440, height: 930, platform: "macos" as const});
  await app.press("id:canvas", {position: {x: 32, y: 80}});
  await app.clear("id:Page color");
  await app.type("id:Page color", "19385B");
  await app.submit("id:Page color");
  await app.press("id:Save page color as variable");
  expect(app.value("id:var-0-true")).toEqual("19385B");
  await app.press("File");
  expect(app.value("id:Page color")).toEqual("19385B");
});

test("manage libraries searches, removes and restores a kit", async () => {
  const app = await open("..", { ...desktop, width: 820, height: 600 });
  await app.press("id:rail-2");
  await app.press("id:Libraries");
  const panel = app.layout("id:library-manager")!;
  expect(panel.width <= 788 && panel.height <= 568).toEqual(true);
  await app.type("id:library-search", "  BUTTONS ");
  expect(app.count("id:library-toggle-0")).toEqual(1);
  expect(app.count("id:library-toggle-1")).toEqual(0);
  await app.press("id:library-toggle-0");
  expect(app.texts()).toContain("No matching libraries");
  await app.press("id:library-browse");
  await app.press("id:library-toggle-0");
  await app.press("id:library-current");
  expect(app.count("id:library-toggle-0")).toEqual(1);
  await app.press("id:Close libraries");
  expect(app.count("id:library-manager")).toEqual(0);
});

test("tools clears an empty search and opens libraries without a create menu", async () => {
  const app = await open("..", desktop);
  await app.press("Tools");
  expect(app.texts().includes("Create")).toEqual(false);
  await app.type("id:tool-search", "missing-tool-xyz");
  expect(app.texts()).toContain("No matching tools");
  await app.press("id:reset-filter");
  expect(app.value("id:tool-search")).toEqual("");
  expect(app.texts()).toContain("Pixel stretch");
  await app.press("id:Tool libraries");
  expect(app.count("id:library-manager")).toEqual(1);
  await app.keyboard.press("escape");
  expect(app.count("id:library-manager")).toEqual(0);
});

test("external plugins require install and review, support undo and uninstall", async () => {
  const app = await open("..", desktop);
  await app.press("Tools");
  await app.type("id:tool-search", "Fixture Resize");
  await app.press("Fixture Resize");
  await app.press("id:install-plugin");
  expect(app.value("id:Width")).toEqual("24");
  await app.press("id:run-plugin");
  expect(app.value("id:Width")).toEqual("24");
  await app.press("Apply changes");
  expect(app.value("id:Width")).toEqual("67.5");
  await app.keyboard.press("mod+z");
  expect(app.value("id:Width")).toEqual("24");
  await app.press("Fixture Resize");
  await app.press("id:uninstall-plugin");
  expect(app.count("id:install-plugin")).toEqual(1);
});
