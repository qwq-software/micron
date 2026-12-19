import { expect, open, test } from "../runtime";
test("a new local project starts with one empty page and numbers new shapes by type", async () => {
  const app = await open("..", {width:1440,height:1000,platform:"macos"});
  await app.press("id:Create project");
  expect(app.texts()).toContain("Untitled");
  expect(app.texts()).toContain("Page 1");
  expect(app.count("id:page-1")).toEqual(0);
  expect(app.count("id:layer-0")).toEqual(0);
  await app.keyboard.press("r");
  await app.press("id:canvas");
  expect(app.texts()).toContain("Rectangle 1");
  await app.keyboard.press("r");
  await app.press("id:canvas");
  expect(app.texts()).toContain("Rectangle 2");
  await app.keyboard.press("mod+z");
  await app.keyboard.press("mod+z");
  expect(app.count("id:layer-0")).toEqual(0);
});

test("new pages start at actual size", async () => {
  const app = await open("..", {width:1440,height:1000,platform:"macos"});
  await app.press("id:Create project");
  for (const name of ["Page 1", "Page 2", "Page 3"]) {
    if (name !== "Page 1") await app.press("id:add-page");
    expect(app.texts()).toContain(name);
    expect(app.texts()).toContain("100%");
    expect(app.count("id:layer-0")).toEqual(0);
  }
});

test("locked layers survive Delete, Select all and a mixed selection deletion", async () => {
  const app = await open("..", {width:1280,height:800,platform:"macos"});
  await app.press("id:Create project");
  await app.keyboard.press("r");
  await app.press("id:canvas");
  await app.keyboard.press("mod+shift+l");
  await app.keyboard.press("backspace");
  expect(app.count("id:layer-0")).toEqual(1);
  await app.keyboard.press("r");
  await app.press("id:canvas");
  await app.keyboard.press("mod+a");
  await app.keyboard.press("backspace");
  expect(app.count("id:layer-0")).toEqual(1);
  expect(app.count("id:layer-1")).toEqual(0);
  await app.keyboard.press("mod+z");
  expect(app.count("id:layer-1")).toEqual(1);
});
