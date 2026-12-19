import { expect,open,test } from "../runtime";
test("resize both sidebars and pages, retain widths between tabs",async()=>{
 const app=await open("..",{width:1440,height:1100,platform:"macos" as const});
 await app.drag("id:resize-left",{x:160,y:0});
 await app.drag("id:resize-right",{x:-90,y:0});
 await app.drag("id:resize-pages",{x:0,y:65});
 await app.press("id:Individual corners");
 await app.press("Agents");
 await app.press("File");
 await app.press("id:swatch-Fill color");
 await app.press("id:Close color");
 expect(app.value("id:Width")).toEqual("24");
});
test("choose a local paint from Libraries",async()=>{
 const app=await open("..",{width:1440,height:1229,platform:"macos" as const});
 await app.press("id:Fill styles");
 await app.press("id:Color source");
 await app.press("id:Color source This file");
 await app.press("id:Variable color 3");
 expect(app.value("id:Fill color")).toEqual("0D99FF");
});
test("rename page in expanded sidebar",async()=>{
 const app=await open("..",{width:1440,height:1229,platform:"macos" as const});
 await app.drag("id:resize-left",{x:140,y:0});
 await app.rightClick("id:page-0");
 await app.press("Rename page");
 await app.clear("id:rename");await app.type("id:rename","Testing");await app.submit("id:rename");
 expect(app.texts()).toContain("Testing");
});
test("editing hex does not open a floating color panel",async()=>{
 const app=await open("..",{width:1440,height:1229,platform:"macos" as const});
 await app.clear("id:Fill color");
 await app.type("id:Fill color","CC3366");
 expect(app.count("id:paint-variable-3")).toEqual(0);
 expect(app.count("id:Picker hex")).toEqual(0);
 await app.submit("id:Fill color");
 expect(app.value("id:Fill color")).toEqual("CC3366");
});

const desktop={width:1440,height:1160,platform:"macos" as const};
test("native comments and thread",async()=>{
 const app=await open("..",desktop);
 await app.keyboard.press("c");await app.press("id:canvas");
 await app.type("id:Comment text","Check the spacing between the title and the first line of text.");
 await app.press("id:Post comment");await app.press("Reply");
 await app.type("id:Comment text","Adjusted to 16 px.");
 await app.submit("id:Comment text");
 expect(app.texts()).toContain("Adjusted to 16 px.");
});
test("native typography and paint",async()=>{
 const app=await open("..",desktop);
 await app.press("id:add-page");await app.keyboard.press("t");await app.press("id:canvas");
 await app.type("id:inline-text","Sample");await app.submit("id:inline-text");
 await app.press("id:swatch-Fill color");await app.type("id:Picker hex","9747FF");
 await app.press("id:paint-type-1");await app.press("id:stop-1");
 await app.press("id:Close color");
 await app.keyboard.press("escape");await app.press("id:Page swatch");
});

test("selects bundled Chinese and monospace fonts and exports the selected family to CSS", async () => {
  const app = await open("..", {width:1440, height:1250, platform:"macos" as const});
  await app.press("id:add-page");
  await app.keyboard.press("t");
  await app.press("id:canvas");
  await app.type("id:inline-text", "中文 Micron 012");
  await app.keyboard.press("escape");
  await app.press("id:Font family");
  await app.press("id:Font family-6");
  expect(app.texts()).toContain("Noto Serif SC");
  await app.press("id:Font family");
  await app.press("id:Font family-13");
  expect(app.texts()).toContain("JetBrains Mono");
  await app.press("id:tool-false-3");
  expect(app.texts().join(" ")).toContain("font-family: 'JetBrains Mono'");
});
