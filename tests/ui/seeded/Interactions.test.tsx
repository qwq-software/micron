import { expect, open, test } from "../runtime";
const desktop = { width: 1440, height: 1020, platform: "macos" as const };
test("updates bound layers and respects manual property overrides", async()=>{
  const app=await open("..",desktop);
  await app.press("Variables");
  await app.press("id:apply-0");
  expect(app.value("id:Corner radius")).toEqual("4");
  for(const size of ["9","15"]){
    await app.press("Variables");
    await app.clear("id:var-0-true");
    await app.type("id:var-0-true",size);
    await app.submit("id:var-0-true");
    await app.press("File");
    expect(app.value("id:Corner radius")).toEqual(size==="9"?"9":"3");
    if(size==="9"){
      await app.clear("id:Corner radius");
      await app.type("id:Corner radius","3");
      await app.submit("id:Corner radius");
    }
  }
});

test("page paint survives navigation, duplication and undo",async()=>{
  const app=await open("..",desktop);
  await app.press("id:canvas", { position: { x: 35, y: 65 } });
  await app.clear("id:Page color");
  await app.type("id:Page color","112233");
  await app.submit("id:Page color");
  await app.clear("id:Page opacity");
  await app.type("id:Page opacity","70");
  await app.submit("id:Page opacity");
  expect(app.count("id:Export options")).toEqual(0);
  await app.press("id:Add export");
  await app.press("Show in exports");
  await app.rightClick("id:page-1");
  await app.press("Duplicate page");
  expect(app.value("id:Page color")).toEqual("112233");
  expect(app.value("id:Page opacity")).toEqual("70");
  await app.keyboard.press("mod+z");
  await app.press("⭐ Icon");
  expect(app.value("id:Page color")).toEqual("F5F5F5");
  await app.press("🧩 Components");
  expect(app.value("id:Page opacity")).toEqual("70");
});

test("browses local assets, resets a chat draft and enters a custom zoom",async()=>{
 const app=await open("..",desktop);
 await app.press("Assets");
 await app.type("id:asset-search","Compass");
 await app.press("id:asset-0");
 await app.press("Agents");
 await app.type("id:chat","Make this blue");
 await app.press("File");
 await app.press("Agents");
 expect(app.value("id:chat")).toEqual("Make this blue");
 await app.press("id:New chat");
 expect(app.value("id:chat")).toEqual("");
 await app.press("File");
 await app.press("100%");
 await app.type("id:Zoom value","93%");
 await app.submit("id:Zoom value");
 expect(app.texts()).toContain("93%");
 await app.press("id:Prototype view");
 await app.press("id:play-1");
 expect(app.texts()).toContain("Preview");
 await app.press("id:Close preview");
 expect(app.texts()).toContain("Layers");
});

test("edits paint, stroke, effects and layout guides",async()=>{
 const app=await open("..",{...desktop,height:1760});
 await app.press("id:swatch-Fill color");
 await app.type("id:Picker hex","27B392");
 await app.press("id:Close color");
 expect(app.value("id:Fill color")).toEqual("27B392");
 await app.press("Stroke");
 await app.press("id:Stroke position");
 await app.press("Outside");
 await app.press("Effects");
 await app.press("Layer blur");
 expect(app.texts()).toContain("Layer blur");
 await app.press("Layout guide");
 await app.press("id:Guide type");
 await app.press("Columns");
 expect(app.texts()).toContain("Columns");
 await app.keyboard.press("mod+z");
 expect(app.texts()).toContain("Grid");
});

test("grid layout keeps separate column and row gaps",async()=>{
 const app=await open("..",{...desktop,height:1300});
 await app.press("⭐ Icon");
 await app.keyboard.press("shift+0");
 for (const x of [120,330,550]){
   await app.keyboard.press("r");await app.press("id:canvas",{position:{x,y:200}});
 }
 await app.keyboard.press("mod+a");
 await app.press("id:Grid");
 expect(app.value("id:Columns")).toEqual("2");
 expect(app.value("id:Height")).toEqual("168");
 await app.clear("id:Cross gap");await app.type("id:Cross gap","27");await app.submit("id:Cross gap");
 expect(app.value("id:Height")).toEqual("187");
 await app.clear("id:Columns");await app.type("id:Columns","3");await app.submit("id:Columns");
 expect(app.value("id:Height")).toEqual("80");
});

test("instances inherit size and paint, reset overrides and undo detach",async()=>{
 const app=await open("..",{...desktop,height:1500});
 await app.press("Assets");
 await app.type("id:asset-search","Compass");
 await app.press("id:asset-0");
 await app.press("id:Go to component");
 const width=async(value:string)=>{
   await app.clear("id:Width");await app.type("id:Width",value);await app.submit("id:Width");
 };
 await width("72");
 await app.press("id:swatch-Fill color");
 await app.type("id:Picker hex","27B392");
 await app.press("id:Close color");
 await app.press("id:layer-4");
 expect(app.value("id:Width")).toEqual("72");
 expect(app.value("id:Fill color")).toEqual("27B392");
 await width("44");
 await app.press("Reset overrides");
 expect(app.value("id:Width")).toEqual("72");
 await app.press("Detach");
 expect(app.texts().includes("Reset overrides")).toEqual(false);
 await app.keyboard.press("mod+z");
 expect(app.texts()).toContain("Reset overrides");
});

test("frame captures enclosed shapes, hugs content and adds padding",async()=>{
 const app=await open("..",{...desktop,height:1450});
 await app.press("id:add-page");
 await app.keyboard.press("f");
 await app.press("id:canvas",{position:{x:120,y:200}});
 await app.keyboard.press("r");
 await app.press("id:canvas",{position:{x:170,y:220}});
 await app.press("id:layer-4");
 await app.press("id:Vertical");
 await app.press("id:Height sizing");await app.press("Hug contents");
 expect(app.value("id:Height")).toEqual("80");
 await app.clear("id:Padding");await app.type("id:Padding","12");await app.submit("id:Padding");
 expect(app.value("id:Height")).toEqual("104");
});

test("individual corners and shadow settings survive closing the panel",async()=>{
 const app=await open("..",{...desktop,height:1520});
 await app.press("id:Individual corners");
 const edit=async(id:string,value:string)=>{
  await app.clear("id:"+id);await app.type("id:"+id,value);await app.submit("id:"+id);
 };
 await edit("Top left","7");
 expect(app.value("id:Top right")).toEqual("0");
 await app.press("Effects");await app.press("Inner shadow");
 await app.press("id:Effect settings");
 await edit("Shadow Y","9");
 await edit("Blur","12");
 await app.press("id:Close settings");
 await app.press("id:Effect settings");
 expect(app.value("id:Shadow Y")).toEqual("9");
 expect(app.value("id:Blur")).toEqual("12");
 await app.press("id:Close settings");
 await edit("Corner radius","3");
 expect(app.value("id:Top left")).toEqual("3");
});

test("component configuration, drawing modes and motion keys",async()=>{
 const app=await open("..",{...desktop,height:1380});
 await app.press("id:Component configuration");
 await app.type("id:Description","Small icon");
 await app.press("id:Close settings");
 await app.press("id:Component configuration");
 expect(app.value("id:Description")).toEqual("Small icon");
 await app.press("id:Close settings");
 await app.press("id:tool-false-0");
 expect(app.texts()).toContain("Draw");
 await app.press("id:Brush");
 await app.drag("id:canvas",{x:140,y:50});
 expect(app.texts()).toContain("Brush");
 await app.keyboard.press("shift+l");await app.press("id:canvas");
 expect(app.texts()).toContain("Arrow");
 await app.press("id:tool-false-2");
 expect(app.texts()).toContain("Motion");
 await app.press("id:Toggle keyframe");
 await app.press("id:time-1000");await app.keyboard.press("right");
 await app.press("id:Toggle keyframe");
 expect(app.count("id:key-1000")).toEqual(1);
 await app.press("id:time-0");
 const start=app.value("id:Current time");
 await app.press("id:Play motion");await app.wait(160);
 expect(app.value("id:Current time") === start).toEqual(false);
 await app.press("id:Timeline controls");
 await app.press("id:Exit motion");
 expect(app.texts()).toContain("Design");
});

test("actions searches assets and runs a local tool",async()=>{
 const app=await open("..",desktop);
 await app.press("id:tool-true-7");
 await app.press("id:actions-1");
 await app.type("id:actions-query","Compass");
 await app.submit("id:actions-query");
 expect(app.texts()).toContain("Symbol / Compass / 24 instance");
 await app.keyboard.press("mod+k");
 await app.press("id:actions-2");
  for (let retry = 0; retry < 40 && !app.texts().includes("Pixel stretch"); retry++) {
    await app.wait(100);
  }
  await app.press("Pixel stretch");
 expect(app.value("id:Width")).toEqual("48");
 await app.press("Agents");await app.press("id:Add context");
 await app.press("Skills");
 expect(app.texts()).toContain("Pixel stretch");
});

test("nested frames retain descendants after copy, delete and undo",async()=>{
 const app=await open("..",{...desktop,height:1300});
 await app.press("id:add-page");
 await app.keyboard.press("f");await app.press("id:canvas",{position:{x:100,y:100}});
 await app.clear("id:Width");await app.type("id:Width","520");await app.submit("id:Width");
 await app.clear("id:Height");await app.type("id:Height","420");await app.submit("id:Height");
 await app.keyboard.press("f");await app.press("id:canvas",{position:{x:130,y:130}});
 await app.keyboard.press("r");await app.press("id:canvas",{position:{x:160,y:160}});
 await app.press("id:expand-4");await app.press("id:expand-5");
 expect(app.texts()).toContain("Rectangle 1");
 await app.press("id:layer-4");await app.keyboard.press("mod+c");
 await app.press("id:add-page");await app.keyboard.press("mod+v");
 await app.press("id:expand-7");await app.press("id:expand-8");
 expect(app.texts()).toContain("Rectangle 1");
 await app.keyboard.press("backspace");
 expect(app.texts().includes("Rectangle 1")).toEqual(false);
 await app.keyboard.press("mod+z");
 expect(app.texts()).toContain("Rectangle 1");
});

test("page menu targets the clicked page without navigating",async()=>{
 const app=await open("..",desktop);
 await app.rightClick("id:page-2");
 expect(app.texts()).toContain("Move to top");
 await app.press("Move to top");
 expect(app.value("id:Width")).toEqual("24");
 await app.rightClick("id:page-0");
 await app.press("Rename page");
 await app.clear("id:rename");await app.type("id:rename","Other");await app.submit("id:rename");
 expect(app.texts()).toContain("Other");
 await app.rightClick("id:page-0");await app.press("Delete page");
 expect(app.value("id:Width")).toEqual("24");
 await app.keyboard.press("mod+z");expect(app.texts()).toContain("Other");
});

test("nested hug follows text edits and fill follows the frame",async()=>{
 const app=await open("..",{...desktop,height:1380});
 const set=async(id:string,value:string)=>{
  await app.clear("id:"+id);await app.type("id:"+id,value);await app.submit("id:"+id);
 };
 await app.press("id:add-page");
 const draw=async(key:string,x:number)=>{await app.keyboard.press(key);await app.press("id:canvas",{position:{x,y:x}})};
 await draw("f",100);await set("Width","540");await set("Height","420");
 await draw("f",140);await draw("t",180);
 await app.keyboard.press("escape");
 await app.press("id:expand-4");await app.press("id:expand-5");
 await app.press("id:layer-5");await app.press("id:Horizontal");
 await app.press("id:Width sizing");await app.press("Hug contents");
 await app.press("id:Height sizing");await app.press("Hug contents");
 await set("Padding","8");
 await app.press("id:layer-4");await app.press("id:Vertical");
 await app.press("id:Height sizing");await app.press("Hug contents");
 await set("Padding","10");
 await app.press("id:layer-6");
 await set("Line height","34");
 await app.clear("id:Text content");await app.type("id:Text content","Save changes");
 const width=Number(app.value("id:Width"));
 expect(width>24).toEqual(true);
 await app.press("id:layer-5");
 expect(app.value("id:Width")).toEqual(String(width+16));
 expect(app.value("id:X")).toEqual("10");
 await app.press("id:Width sizing");await app.press("Fill container");
 expect(app.value("id:Width")).toEqual("520");
 await app.press("id:layer-4");
 expect(app.value("id:Height")).toEqual("70");
 await set("Width","400");await app.press("id:layer-5");
 expect(app.value("id:Width")).toEqual("380");
 await app.keyboard.press("mod+z");
 expect(app.value("id:Width")).toEqual("540");
});

test("gradient stops persist into CSS inspection",async()=>{
 const app=await open("..",{...desktop,height:1300});
 await app.keyboard.press("r");await app.press("id:canvas");
 await app.press("id:swatch-Fill color");await app.press("id:paint-type-1");
 await app.press("id:stop-1");await app.type("id:Picker hex","27B392");
 await app.press("id:Close color");
 await app.press("id:tool-false-3");
 expect(app.texts().join(" ")).toContain("linear-gradient(to right, #D9D9D9, #27B392)");
});

test("frame constraints preserve right distance and local coordinates",async()=>{
 const app=await open("..",{...desktop,height:1300});
 await app.press("id:add-page");
 await app.keyboard.press("f");await app.press("id:canvas",{position:{x:100,y:100}});
 await app.keyboard.press("r");await app.press("id:canvas",{position:{x:150,y:150}});
 const before=Number(app.value("id:X"));
 await app.press("id:Horizontal constraint");await app.press("id:constraint-0-1");
 await app.press("id:expand-4");await app.press("id:layer-4");
 await app.clear("id:Width");await app.type("id:Width","400");await app.submit("id:Width");
 await app.press("id:layer-5");
 expect(app.value("id:X")).toEqual(String(before+80));
 await app.keyboard.press("alt+l");expect(app.count("id:layer-5")).toEqual(1);
 await app.press("id:layer-4");
 await app.press("id:Collapse layers");
 expect(app.count("id:layer-5")).toEqual(0);
});

test("nested component children sync, override, reset and detach",async()=>{
 const app=await open("..",{...desktop,height:1350});
 const width=async(n:string)=>{await app.clear("id:Width");await app.type("id:Width",n);await app.submit("id:Width")};
 const layer=async(i:number)=>app.press("id:layer-"+i);
 await app.press("id:add-page");
 await app.keyboard.press("f");await app.press("id:canvas",{position:{x:100,y:100}});
 await app.keyboard.press("r");await app.press("id:canvas",{position:{x:140,y:140}});
 await layer(4);
 await app.keyboard.press("mod+k");await app.type("id:actions-query","Create component");await app.submit("id:actions-query");
 await app.press("Assets");await app.type("id:asset-search","Frame 1");await app.press("id:asset-4");
 await app.press("id:expand-4");await app.press("id:expand-6");
 await layer(5);await width("75");await layer(7);
 expect(app.value("id:Width")).toEqual("75");
 await width("38");await layer(5);await width("80");await layer(7);
 expect(app.value("id:Width")).toEqual("38");
 await layer(6);await app.press("Reset overrides");await layer(7);
 expect(app.value("id:Width")).toEqual("80");
 await layer(6);await app.press("Detach");await layer(5);await width("47");await layer(7);
 expect(app.value("id:Width")).toEqual("80");
});

test("drag into and out of a frame keeps world position and undoes parenting",async()=>{
 const app=await open("..",desktop);
 await app.press("id:add-page");
 await app.keyboard.press("f");await app.press("id:canvas",{position:{x:100,y:150}});
 await app.keyboard.press("r");await app.press("id:canvas",{position:{x:510,y:210}});
 const x=Number(app.value("id:X"));
 await app.drag("id:object-5",{x:-300,y:0});
 expect(app.value("id:X")).toEqual("110");
 expect(app.count("id:Horizontal constraint")).toEqual(1);
 const inside = app.layout("id:object-5")!;
 await app.dragAndHold("id:object-5",{x:300,y:0});
 // A captured child must be visible outside its former clipping frame before release.
 expect(app.count("id:object-5")).toEqual(1);
 expect(app.layout("id:object-5")!.x).toEqual(inside.x + 300);
 await app.drop();
 expect(app.layout("id:object-5")!.x).toEqual(inside.x + 300);
 expect(app.value("id:X")).toEqual(String(x));
 expect(app.count("id:Horizontal constraint")).toEqual(0);
 await app.keyboard.press("mod+z");
 expect(app.value("id:X")).toEqual("110");
});

test("panel dividers keep drawing aligned and do not edit the document", async () => {
  const app = await open("..", { width: 1440, height: 1100 });
  await app.press("id:add-page");
  const draw = async (y: number) => {
    await app.keyboard.press("r");
    await app.press("id:canvas", { position: { x: 100, y } });
    return Number(app.value("id:X"));
  };
  const initial = await draw(100);
  await app.drag("id:resize-left", { x: 160, y: 0 });
  await app.drag("id:resize-right", { x: -90, y: 0 });
  await app.drag("id:resize-pages", { x: 0, y: 64 });
  await app.press("Agents");
  await app.press("File");
  expect(await draw(300)).toEqual(initial + 125);
  await app.keyboard.press("mod+z");
  expect(app.texts().includes("Rectangle 2")).toEqual(false);
  await app.drag("id:resize-left", { x: -160, y: 0 });
  await app.drag("id:resize-right", { x: 90, y: 0 });
  expect(await draw(500)).toEqual(initial);
});

test("responsive frame uses independent insets, limits and absolute positioning",async()=>{
 const app=await open("..",{...desktop,height:1550});
 const set=async(id:string,value:string)=>{
  await app.clear("id:"+id);await app.type("id:"+id,value);await app.submit("id:"+id);
 };
 await app.press("id:add-page");
 await app.keyboard.press("f");await app.press("id:canvas",{position:{x:100,y:100}});
 await app.keyboard.press("r");await app.press("id:canvas",{position:{x:130,y:130}});
 await app.press("id:expand-4");await app.press("id:layer-4");
 await app.press("id:Horizontal");await app.press("id:Individual padding");
 await set("Padding left","19");await set("Padding right","11");await set("Padding top","8");
 await app.press("id:layer-5");
 expect(app.value("id:X")).toEqual("19");expect(app.value("id:Y")).toEqual("8");
 await app.press("id:Width sizing");await app.press("Fill container");
 expect(app.value("id:Width")).toEqual("290");
 await app.press("id:Size limits");await set("Max width","170");
 expect(app.value("id:Width")).toEqual("170");
 await app.press("id:layer-4");await app.press("id:layer-5");
 expect(app.value("id:Max width")).toEqual(null);
 expect(app.value("id:Width")).toEqual("170");
 await app.press("id:Size limits");
 expect(app.value("id:Max width")).toEqual("170");
 await app.press("id:Absolute position");await set("X","48");
 expect(app.value("id:X")).toEqual("48");
 await app.press("id:Absolute position");
 expect(app.value("id:X")).toEqual("19");
});

test("duplicate in place keeps an external prototype target and its keyframe",async()=>{
 const app=await open("..",desktop);
 await app.press("Prototype");
  await app.press("id:Add interaction");await app.press("Choose destination");await app.press("id:destination-1");
 await app.press("Design");await app.press("id:tool-false-2");
 await app.press("id:Toggle keyframe");
 await app.keyboard.press("mod+d");
 await app.press("id:time-0");
 expect(app.value("id:X")).toEqual("0");
 await app.press("id:Timeline controls");
 await app.press("id:Exit motion");await app.press("Prototype");await app.press("id:Play");
 await app.press("id:object-4");await app.press("Exit preview");
 expect(app.value("id:X")).toEqual("400");
});

test("text width cap wraps mixed content and keeps numeric weight in CSS",async()=>{
 const app=await open("..",{...desktop,height:1450});
 const set=async(id:string,value:string)=>{
  await app.clear("id:"+id);await app.type("id:"+id,value);await app.submit("id:"+id);
 };
 await app.press("id:add-page");await app.keyboard.press("t");await app.press("id:canvas");
 await app.type("id:inline-text","中文 Micron longwordlongword");await app.keyboard.press("escape");
 await app.press("id:Font family");await app.press("id:Font family-1");
 await set("Line height","20");await set("Font weight","500");await set("Letter spacing","2");
 await app.press("id:Size limits");await set("Max width","70");
 expect(app.value("id:Width")).toEqual("70");
 expect(Number(app.value("id:Height"))>=60).toEqual(true);
 await app.press("id:tool-false-3");
 expect(app.texts().join(" ")).toContain("font-weight: 500");
 expect(app.texts().join(" ")).toContain("letter-spacing: 2px");
 expect(app.texts().join(" ")).toContain("font-family: 'Arial'");
});

test("numeric movement outside a frame detaches in one undo step",async()=>{
 const app=await open("..",desktop);
 await app.press("id:add-page");
 await app.keyboard.press("f");await app.press("id:canvas",{position:{x:100,y:100}});
 await app.keyboard.press("r");await app.press("id:canvas",{position:{x:140,y:140}});
 const original=app.value("id:X");
 expect(app.count("id:Horizontal constraint")).toEqual(1);
 await app.clear("id:X");await app.type("id:X","400");await app.submit("id:X");
 expect(app.count("id:Horizontal constraint")).toEqual(0);
 await app.keyboard.press("mod+z");
 expect(app.value("id:X")).toEqual(original);
 expect(app.count("id:Horizontal constraint")).toEqual(1);
});

test("library search spans folders and restores the active category before insertion", async () => {
  const app = await open("..", desktop);
  await app.press("Assets");
  for(let i=0;i<40 && !app.texts().includes("Fixture Controls");i++) await app.wait(100);
  await app.press("Fixture Controls");
  await app.press("Buttons");
  expect(app.texts()).toContain("Floating button");
  await app.type("id:asset-search", "Chip");
  expect(app.texts()).toContain("Chip");
  expect(app.texts().includes("Floating button")).toEqual(false);
  await app.clear("id:asset-search");
  await app.press("id:asset-back");
  expect(app.texts()).toContain("Cards");
  await app.press("Buttons");
  await app.press("id:kit-1-Floating button");
  expect(app.value("id:Width")).toEqual("56");
});


test("asset filters change view and reopen at the native control", async () => {
  const app = await open("..", desktop);
  await app.press("Assets");
  await app.press("id:Asset view");
  expect(app.texts()).toContain("Show subfolders");
  await app.press("List");
  expect(app.texts().includes("Show subfolders")).toEqual(false);
  await app.press("id:Asset view");
  await app.press("text:Grid");
  await app.press("id:Asset view");
  expect(app.texts().includes("Created in this file")).toEqual(false);
  await app.press("text:All libraries >> nth=1");
  expect(app.count("id:asset-search")).toEqual(1);
});

test("exposed property alias and visibility follow the main component", async () => {
  const app = await open("..", {...desktop,height:1500});
  await app.press("id:add-page");
  await app.keyboard.press("f");
  await app.press("id:canvas",{position:{x:100,y:100}});
  await app.keyboard.press("r");
  await app.press("id:canvas",{position:{x:140,y:140}});
  await app.press("id:layer-4");
  await app.keyboard.press("mod+k");
  await app.type("id:actions-query","Create component");
  await app.submit("id:actions-query");
  await app.press("Assets");
  await app.type("id:asset-search","Frame 1");
  await app.press("id:asset-4");
  await app.press("id:expand-4");
  await app.press("id:layer-5");
  await app.press("id:Expose properties");
  await app.type("id:Property name","Mark");
  await app.submit("id:Property name");
  await app.press("text:Visibility");
  await app.press("id:layer-6");
  await app.press("Child properties");
  expect(app.texts()).toContain("Mark");
  expect(app.count("id:part-visible-7")).toEqual(0);
});

test("frame edge drag respects pins and Ctrl bypasses constraints for one resize", async () => {
  const app = await open("..", { ...desktop, height: 1300 });
  await app.press("id:add-page");
  await app.keyboard.press("shift+0");
  await app.keyboard.press("f");
  await app.press("id:canvas", { position: { x: 100, y: 100 } });
  await app.keyboard.press("r");
  await app.press("id:canvas", { position: { x: 150, y: 150 } });
  const x = Number(app.value("id:X"));
  await app.press("id:expand-4");
  await app.press("id:layer-4");
  await app.drag("id:resize-4--1-0", { x: -30, y: 0 });
  await app.press("id:layer-5");
  expect(app.value("id:X")).toEqual(String(x));
  await app.press("id:Horizontal constraint");
  await app.press("id:constraint-0-1");
  await app.press("id:layer-4");
  await app.keyboard.down("ctrl");
  await app.drag("id:resize-4-1-0", { x: 40, y: 0 });
  await app.keyboard.up("ctrl");
  expect(app.value("id:Width")).toEqual("390");
  await app.press("id:layer-5");
  expect(app.value("id:X")).toEqual(String(x));
  await app.press("id:layer-4");
  await app.drag("id:resize-4-1-0", { x: 20, y: 0 });
  await app.press("id:layer-5");
  expect(app.value("id:X")).toEqual(String(x + 20));
  await app.keyboard.press("mod+z");
  expect(app.value("id:Width")).toEqual("390");
  await app.keyboard.press("enter");
  expect(app.value("id:X")).toEqual(String(x));
});
