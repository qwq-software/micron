import { expect, open, test } from "../runtime";

test("posts, replies, filters and reopens a page comment", async () => {
  const app = await open("..", { width: 1440, height: 1100, platform: "macos" as const });
  await app.keyboard.press("c");
  expect(app.texts()).toContain("Comments");
  await app.press("id:canvas");
  await app.type("id:Comment text", "Review spacing");
  await app.press("id:Post comment");
  expect(app.texts()).toContain("Review spacing");
  await app.press("Reply");
  await app.type("id:Comment text", "Updated");
  await app.submit("id:Comment text");
  expect(app.texts()).toContain("Updated");
  await app.press("Resolve");
  expect(app.texts().includes("Updated")).toEqual(false);
  await app.press("id:Filter comments");
  await app.press("Resolved");
  expect(app.texts()).toContain("Updated");
  await app.press("Reopen");
  await app.press("id:Filter comments");
  await app.press("Open");
  await app.type("id:Search comments", "updated");
  expect(app.texts()).toContain("Review spacing");
});

test("selects a nested layer from the canvas menu and moves its frame to another page", async () => {
  const app = await open("..", { width: 1440, height: 1100, platform: "macos" as const });
  await app.keyboard.press("r");
  await app.press("id:canvas");
  await app.rightClick("id:object-4");
  await app.press("id:context-Frame selection");
  await app.rightClick("id:object-4");
  await app.press("id:context-Select layer");
  await app.press("id:select-stack-5");
  await app.rightClick("id:object-4");
  await app.press("id:context-Move to page");
  await app.press("id:transfer-0");
  expect(app.texts().includes("Light / Components")).toEqual(false);
  expect(app.texts()).toContain("Rectangle 1");
  await app.keyboard.press("mod+z");
  expect(app.texts()).toContain("Light / Components");
});

test("scales proportionally, replaces the selection and undoes in one step", async () => {
  const app = await open("..", { width: 1440, height: 1100, platform: "macos" as const });
  await app.keyboard.press("r");
  await app.press("id:canvas");
  await app.keyboard.press("mod+c");
  await app.keyboard.press("k");
  await app.drag("id:resize-4-1-0", { x: 60, y: 0 });
  expect(app.value("id:Width")).toEqual("180");
  expect(app.value("id:Height")).toEqual("120");
  await app.keyboard.press("mod+shift+r");
  expect(app.value("id:Width")).toEqual("120");
  await app.keyboard.press("mod+z");
  expect(app.value("id:Width")).toEqual("180");
});

test("combines components and changes the state of an instance", async () => {
  const app = await open("..", { width: 1440, height: 1100, platform: "macos" as const });
  await app.press("id:add-page");
  for (let i = 0; i < 2; i++) {
    await app.keyboard.press("r");
    await app.press("id:canvas", { position: { x: 100 + 240 * i, y: 140 } });
    await app.rightClick("id:object-" + (4+i));
    await app.press("id:context-Create component");
  }
  await app.clear("id:Width");
  await app.type("id:Width", "160");
  await app.submit("id:Width");
  await app.keyboard.press("mod+a");
  await app.rightClick("id:object-4");
  await app.press("id:context-Combine as variants");
  expect(app.count("id:variant-State")).toEqual(1);
  await app.press("Assets");
  await app.type("id:asset-search", "State=Rectangle 1");
  await app.press("id:asset-4");
  await app.press("id:variant-State");
  await app.press("id:variant-option-0-5");
  expect(app.value("id:Width")).toEqual("160");
  await app.keyboard.press("mod+z");
  expect(app.value("id:Width")).toEqual("120");
});

test("blank canvas context does not offer actions on the previous layer", async () => {
  const app = await open("..", { width: 1280, height: 800, platform: "windows" });
  await app.press("id:add-page");
  await app.keyboard.press("r");
  await app.press("id:canvas", { position: { x: 90, y: 100 } });
  await app.rightClick("id:object-4");
  expect(app.count("id:context-Delete")).toEqual(1);
  await app.keyboard.press("escape");
  await app.rightClick("id:canvas");
  expect(app.count("id:context-Delete")).toEqual(0);
  expect(app.count("id:context-Zoom to fit")).toEqual(1);
  expect(app.count("id:context-Paste here")).toEqual(1);
});

test("paste into frame preserves local coordinates while paste over stays outside", async () => {
  const app = await open("..", { width: 1440, height: 1100, platform: "macos" as const });
  await app.press("⭐ Icon");
  await app.keyboard.press("shift+0");
  const draw = async (key: string, x: number, y: number) => {
    await app.keyboard.press(key);
    await app.press("id:canvas", { position: { x, y } });
  };
  await draw("f", 100, 100);
  await draw("r", 140, 130);
  const local = [app.value("id:X"), app.value("id:Y")];
  await app.keyboard.press("mod+c");
  await draw("f", 480, 100);
  const destination = [app.value("id:X"), app.value("id:Y")];
  await app.keyboard.press("mod+v");
  expect([app.value("id:X"), app.value("id:Y")]).toEqual(local);
  await app.keyboard.press("shift+enter");
  expect([app.value("id:X"), app.value("id:Y")]).toEqual(destination);
  await app.keyboard.press("mod+shift+v");
  expect(app.value("id:Width")).toEqual("120");
  expect([app.value("id:X"), app.value("id:Y")]).toEqual(destination);
  expect(app.count("id:Horizontal constraint")).toEqual(0);
  await app.keyboard.press("mod+z");
  expect(app.value("id:Width")).toEqual("320");
});
