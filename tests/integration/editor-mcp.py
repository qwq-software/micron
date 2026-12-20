"""Exercise the built editor and local stdio MCP endpoint in a disposable local workspace."""
import base64, zipfile
import json
import os
from pathlib import Path
import subprocess
import tempfile
import time

root = Path(__file__).resolve().parents[2]
bin_dir = Path(os.environ.get("MICRON_TEST_BIN_DIR", root / "target/debug"))
suffix = ".exe" if os.name == "nt" else ""


def check(client):
    def request(method, params):
        request = dict(jsonrpc="2.0", id=1, method=method, params=params)
        return client(request)["result"]
    def call(tool="inspect", reject=False, **args):
        reply = request("tools/call", dict(name="editor_" + tool, arguments=args))
        content = reply["content"]
        text = content[0]["text"]
        assert reply["isError"] == reject, text[:180]
        if reject or text.startswith("<svg"):
            return text
        if len(content) == 2:
            assert base64.b64decode(content[1]["data"]).startswith(b"\x89PNG")
        return json.loads(text)

    assert "tools" in request("initialize", {})["capabilities"]
    assert {"editor_project","editor_edit","editor_export","editor_action","editor_inspect"} <= {t["name"] for t in request("tools/list", {})["tools"]}
    call("project",action="new",revision=call()["revision"])
    for _ in range(80):
        state = call()
        if call(view="catalog")["data"]["items"]["kits"]:
            break
        if state["data"]["catalog"] and _ in (10, 40):
            call("action",action="refresh")
        time.sleep(0.1)
    time.sleep(0.4)
    empty = call(view="document")
    assert empty["data"]["pages"] == ["Page 1"]
    assert all(empty["data"][key] == [] for key in ("layers", "variables", "order", "selection"))
    def arrange(name):
        return call("action", action="command", name=name)
    call("edit",revision=empty["revision"],steps=[
        dict(op="create",kind="Rectangle",props=dict(x=x,y=20,w=w,h=40,radius=r))
        for x,w,r in [(10,20,9),(60,40,2),(170,80,3)]
    ] + [dict(op="select",ids=[0,1,2])])
    for action, name, expected in [
        ("pack", "horizontal", [10, 30, 70]),
        ("distribute_edges", "left", [10, 90, 170]),
    ]:
        call("action", action=action, name=name)
        assert [row["bounds"][0] for row in call(view="layers")["data"]] == expected
        arrange("Undo")
    capabilities = call(view="commands")["data"]
    assert {"set_layers","outline","canvas_option"} <= set(capabilities["actions"])
    grid = capabilities["canvas_options"]["Pixel grid"]
    for enabled in (not grid, grid):
        call("action", action="canvas_option", name="Pixel grid", enabled=enabled)
        assert call(view="commands")["data"]["canvas_options"]["Pixel grid"] == enabled
    rev = call()["revision"]
    call("action", action="set_layers", ids=[1,1], visible=False, revision=rev, reject=True)
    call("action", action="set_layers", ids=[1,2], visible=False, locked=True, revision=rev)
    assert all(row["locked"] and not row["visible"] for row in call(view="layers")["data"] if row["id"] in (1,2))
    arrange("Undo")
    assert call()["revision"] == rev
    snap = call()["data"]["snap"]
    for enabled in (not snap, snap):
        call("action", action="snap", enabled=enabled)
        assert call()["data"]["snap"] == enabled
    call("action", action="set_radii", ids=[2], revision=call()["revision"], radii=[1, 2, 3, 4])
    call("action", action="mode", name="dev")
    spec = call(view="handoff", ids=[2])["data"][0]["spec"]
    assert spec["box_model"]["corners"] == [1, 2, 3, 4]
    call("action", action="mode", name="design")
    arrange("Undo")
    revision = call()["revision"]
    noise = dict(op="effect", kind="Noise", id=2, props=dict(density=45))
    call("edit", revision=revision, steps=[noise, dict(noise, kind="Invalid")], reject=True)
    assert call()["revision"] == revision
    call("edit", revision=revision, steps=[noise])
    assert call(view="document", path="/layers/2/style/effect_options/density")["data"] == 45
    caps = call(view="commands")["data"]
    assert {"save_effect_style", "apply_effect_style", "remove_effect_style"} <= set(caps["edit_steps"])
    revision = call()["revision"]
    save = dict(op="save_effect_style", id=2, name="Grain")
    call("edit", revision=revision, steps=[save, save], reject=True)
    assert call()["revision"] == revision
    call("edit", revision=revision, steps=[save, dict(op="apply_effect_style", id=1, name="Grain"),
        dict(op="update", id=1, props={"style":{"stroke_join":"bevel"}})])
    assert "Grain" in call(view="commands")["data"]["effect_styles"]
    assert call(view="document", path="/layers/1/style/stroke_join")["data"] == 2
    assert call(view="document", path="/layers/1/style/effect_options/density")["data"] == 45
    assert call("export", name="PNG", ids=[1], include_overlaps=True, resampling="pixelated")["format"] == "PNG"
    call("export", name="PNG", resampling=1, reject=True)
    arrange("Undo")
    assert "Grain" not in call(view="commands")["data"]["effect_styles"]
    arrange("Undo")
    assert call(view="document")["data"]["layers"][2]["shadow"] is False
    for name,expected in [("Pack horizontal",[10,30,70]),("Distribute left",[10,90,170]),
                          ("Distribute horizontal centers",[10,95,170]),("Distribute right",[10,100,170]),
                          ("Distribute horizontally",[10,80,170]),("Tidy up",[10,80,170])]:
        arrange(name)
        assert [item["bounds"][0] for item in call(view="layers")["data"]]==expected, name
        arrange("Undo")
    call("action", action="set_spacing", name="horizontal", gap=12.5, reject=True)
    arrange("Tidy up")
    for revision,ids in [("stale",[1]),(call()["revision"],[1,1])]:
        call("action", action="smart_resize", revision=revision, ids=ids, x=5.5, y=0, name="center", reject=True)
    call("action", action="smart_resize", revision=call()["revision"], ids=[1], x=5.5, y=0, name="center")
    assert [item["bounds"][0] for item in call(view="layers")["data"]] == [7.25,77.25,172.75]
    arrange("Undo")
    assert [item["bounds"][0] for item in call(view="layers")["data"]] == [10,80,170]
    for action in ("smart_duplicate", "smart_delete"):
        call("action",action=action,revision="stale",ids=[0],reject=True)
        call("action",action=action,revision=call()["revision"],ids=[0,0],reject=True)
    call("action",action="smart_duplicate",revision=call()["revision"],ids=[0,1])
    assert sorted(item["bounds"][0] for item in call(view="layers")["data"]) == [10,80,150,240,330]
    arrange("Undo")
    call("action",action="smart_delete",revision=call()["revision"],ids=[0,1])
    assert [item["bounds"][0] for item in call(view="layers")["data"]] == [10]
    arrange("Undo")
    call("action",action="smart_reorder",revision=call()["revision"],ids=[1,0,2],name="insert")
    assert [item["bounds"][0] for item in call(view="layers")["data"]] == [140,210,10]
    arrange("Undo")
    for mode, expected in [("insert",[230,10,100]),("swap",[230,140,10])]:
        call("action", action="smart_reorder", revision="stale", name=mode, ids=[0,2], reject=True)
        call("action", action="smart_reorder", revision=call()["revision"], name=mode, ids=[0,2])
        assert [item["bounds"][0] for item in call(view="layers")["data"]] == expected
        arrange("Undo")
    call("action", action="set_spacing", name="horizontal", gap=12.5)
    assert [item["bounds"][0] for item in call(view="layers")["data"]] == [10, 42.5, 95]
    arrange("Undo")
    assert [item["bounds"][0] for item in call(view="layers")["data"]] == [10, 80, 170]
    arrange("Undo")
    call("action",action="select",ids=[0])
    arrange("Copy properties")
    call("action",action="select",ids=[1,2])
    arrange("Paste properties")
    assert [l["radius"] for l in call(view="document")["data"]["layers"]]==[9,9,9]
    arrange("Undo")
    assert [l["radius"] for l in call(view="document")["data"]["layers"]]==[9,2,3]
    assert arrange("Undo")["revision"]==empty["revision"]
    call("edit",revision=empty["revision"],steps=[
        dict(op="create", kind="Frame",props=dict(x=10,y=10,w=300,h=100)),
        dict(op="create", kind="Rectangle",props=dict(parent=0,x=30,y=25,w=50,h=60)),
        dict(op="create", kind="Rectangle",props=dict(parent=0,x=105,y=25,w=150,h=60)),
        dict(op="select",ids=[0])])
    before=[l["bounds"] for l in call(view="layers")["data"]]
    arrange("Add auto layout")
    assert [l["bounds"] for l in call(view="layers")["data"]]==before
    assert call(view="document",path="/layers/0/style/insets")["data"]==[15,55,25,20]
    arrange("Undo")
    assert arrange("Undo")["revision"]==empty["revision"]
    print("PASS pack, edge and gap distribution, batch appearance and inferred padding")
    call("edit",revision=empty["revision"],steps=[
        {"op":"create","kind":"Frame","as":"panel","props":{"x":0,"y":0,"w":160,"h":56}},
        {"op":"create","kind":"Rectangle","as":"chip","props":{"parent":"panel","x":12.875,"y":12,"w":83.5,"h":24}},
        {"op":"update","id":"panel","props":{"x":-85.375}},
        {"op":"select","ids":["chip"]}
    ])
    assert call(view="selection")["data"][0]["bounds"] == [-72.5,12,83.5,24]
    call("action",action="select",ids=[0])
    call("action",action="command",name="Resize to fit")
    assert call(view="selection")["data"][0]["bounds"] == [-72.5,12,83.5,24]
    call("action",action="command",name="Undo")
    assert call(view="selection")["data"][0]["bounds"] == [-85.375,0,160,56]
    assert call("action",action="command",name="Undo")["revision"] == empty["revision"]
    call("edit",revision=empty["revision"],steps=[
        {"op":"create","kind":"Rectangle","as":"target","props":{"w":24,"h":24}},
        {"op":"select","ids":["target"]}
    ])
    original = call(view="document")
    rev = original["revision"]
    assert original["data"]["version"] == 1
    catalog = lambda: call(view="catalog")["data"]["items"]
    plugin = catalog()["tools"][-1]["plugin"]
    assert plugin["id"]=="test.resize" and not plugin["installed"] and "plan" not in plugin
    call("action",action="run",name="Fixture Resize",reject=True)
    call("action",action="install_plugin",name=plugin["id"])
    assert catalog()["tools"][-1]["plugin"]["installed"]
    call("action",action="run",name="Fixture Resize")
    assert call(view="summary")["data"]["popup"]=="Review changes"
    call("action",action="escape")
    call("action",action="uninstall_plugin",name=plugin["id"])
    assert not catalog()["tools"][-1]["plugin"]["installed"]
    kit = catalog()["kits"][0]
    call("action",action="disable_kit",name=kit["name"])
    call("action",action="insert",name=kit["items"][0]["name"],kit=kit["name"],reject=True)
    call("action",action="enable_kit",name=kit["name"])
    assert call(view="document")["revision"]==rev
    steps = [
        {"op": "create", "kind": "Frame", "as": "card",
         "props": {"name": "Card", "flow": 1, "fill": "#aabbcc", "w": 210, "h": 120, "gap": 8}},
        {"op": "create", "kind": "Text", "as": "label",
         "props": {"content": "Hello", "parent": "card", "w": 100, "h": 24}},
        {"op": "update", "id": "label", "props": {"content": "你好", "w": 83.5, "name": "Fractional label"}},
        {"op": "select", "ids": ["card"]},
    ]
    assert call("edit", revision=rev, steps=steps, dry_run=True)["revision"] == rev
    for bad in (dict(op="set", path="/version", value=0),
                dict(op="update", id="card", props={"parent": "card"}),
                dict(op="update", id="label", props={"w": -1})):
        call("edit", revision=rev, steps=steps + [bad], reject=True)
        assert call()["revision"] == rev
    result = call("edit", revision=rev, steps=steps)
    assert result["selection"] == [result["refs"]["card"]]
    call("edit", revision=rev, steps=steps, reject=True)
    assert call(view="document", path=f'/layers/{result["refs"]["label"]}/content')["data"] == "你好"
    assert call(view="layers", name="Fractional label")["data"][0]["bounds"][2] == 83.5
    assert 'width="210"' in call("export", name="SVG")
    portable = call("export",name="SVG",outline_text=True,include_ids=True)
    assert "<path" in portable and "<text" not in portable and 'width="210"' in portable
    assert call("export", name="PNG")["format"] == "PNG"
    assert call("action", action="command", name="Undo")["revision"] == rev
    call("action", action="insert", name="Primary Button")
    assert call(view="selection")["data"][0]["layer"]["w"] == 144
    assert call("action", action="command", name="Undo")["revision"] == rev
    call("action", action="run", name="Pixel stretch")
    assert call(view="selection")["data"][0]["layer"]["w"] == 48
    assert call("action", action="command", name="Undo")["revision"] == rev
    animated = call("edit",revision=rev,steps=[
        {"op":"keyframe","id":0,"track":4,"ms":500,"props":{"opacity":24}},
        {"op":"keyframe","id":0,"track":1,"ms":500,"props":{"x":45,"ease":2}},
    ])
    keys=call(view="document",path="/layers/0/style/keys")["data"]
    assert [k["track"] for k in keys]==[1,4] and keys[0]["x"]==45 and keys[1]["opacity"]==24
    call("edit",revision=animated["revision"],steps=[
        {"op":"remove_keyframe","id":0,"track":4,"ms":500},
        {"op":"keyframe","id":0,"track":1,"ms":500,"props":{"opacity":15}}
    ],reject=True)
    assert call()["revision"]==animated["revision"]
    assert call("action",action="command",name="Undo")["revision"]==rev
    pair = call("edit", revision=rev, steps=[
        {"op":"create", "kind":"Rectangle", "as":"base", "props":{"x":0,"y":0,"w":80,"h":60}},
        {"op":"create", "kind":"Rectangle", "as":"top", "props":{"x":40,"y":0,"w":80,"h":60}},
        {"op":"select", "ids":["base","top"]},
    ])
    for command, width in [("Union",120), ("Subtract",40), ("Intersect",40), ("Exclude",120)]:
        call("action", action="command", name=command)
        selected = call(view="selection")["data"]
        assert len(selected) == 1 and selected[0]["bounds"][2] == width, command
        assert selected[0]["layer"]["style"]["contours"]
        assert call("action", action="command", name="Undo")["revision"] == pair["revision"]
    call("action", action="command", name="Use as mask")
    assert call(view="document", path=f'/layers/{pair["refs"]["top"]}/parent')["data"] == pair["refs"]["base"]
    assert call("action", action="command", name="Undo")["revision"] == pair["revision"]
    assert call("action", action="command", name="Undo")["revision"] == rev
    group = call("edit",revision=rev,steps=[
        {"op":"create","kind":"Ellipse","as":"mask","props":{"x":0,"y":0,"w":90,"h":50}},
        {"op":"create","as":"left","props":{"x":0,"y":0,"w":50,"h":60}},
        {"op":"create","as":"right","props":{"x":50,"y":0,"w":50,"h":60}},
        {"op":"select","ids":["mask","left","right"]},
    ])
    masked=call("action",action="command",name="Use as mask")
    for name in ["left","right"]:
        assert call(view="document",path=f'/layers/{group["refs"][name]}/parent')["data"]==group["refs"]["mask"]
    assert 'clip-rule="evenodd"' in call("export",name="SVG")
    call("edit",revision=masked["revision"],steps=[{"op":"delete","id":group["refs"]["mask"]}])
    assert call(view="document",path="/order")["data"]==[0]
    for before in [masked,group,original]:
        assert call("action",action="command",name="Undo")["revision"]==before["revision"]
    print("PASS editor transactions, independent tracks, booleans, vector masks, undo, catalog and export", flush=True)
    # Exercise the same bridge, filesystem and renderers as an external MCP client.
    def project(action, **kwargs):
        return call("project", action=action, revision=call()["revision"], **kwargs)

    project("save", name="Original")
    blank = project("new")
    design = [
        dict(op="create", kind="Frame", **{"as":"screen"}, props=dict(
            name="Checkout", x=20, y=30, w=320, h=100, flow=1, gap=12,
            style=dict(padding=16, sizing=["Fixed","Hug"]))),
        dict(op="create", kind="Frame", **{"as":"row"}, props=dict(
            parent="screen", flow=2, gap=8, h=40, style=dict(padding=0, sizing=["Fill","Fixed"]))),
        dict(op="create", kind="Rectangle", **{"as":"icon"}, props=dict(
            parent="row", w=24, h=24, fill="#4567ef")),
        dict(op="create", kind="Text", **{"as":"label"}, props=dict(
            parent="row", name="Title", content="Confirm", w=40, h=24, style=dict(sizing=["Fill","Fixed"]))),
        dict(op="create", kind="Rectangle", **{"as":"button"}, props=dict(
            parent="screen", h=48, fill="#1188ff", style=dict(sizing=["Fill","Fixed"]))),
        dict(op="select", ids=["screen"])
    ]
    def draw(dry):
        return call("edit", revision=blank["revision"], steps=design, dry_run=dry)
    preview = draw(True)
    assert call()["revision"] == blank["revision"]
    built = draw(False)
    assert preview["proposed"] == built["proposed"]
    assert built["proposed"]["revision"] == built["revision"]
    expected = [[20,30,320,132],[36,46,288,40],[36,46,24,24],[68,46,256,24],[36,98,288,48]]
    def geometry():
        return [l["bounds"] for l in call(view="layers")["data"]]
    assert geometry() == expected, geometry()
    call("action", action="navigate", name="enter")
    assert call()["data"]["selection"][0] in (1,4)
    call("action", action="navigate", name="shift+enter")
    assert call()["data"]["selection"] == [0]
    call("action", action="present")
    assert call()["data"]["preview"]
    call("action", action="exit_preview")
    assert not call()["data"]["preview"]
    call("action", action="select", ids=[0])
    before_align = call()["revision"]
    call("edit", revision=before_align, steps=[
        {"op":"create","as":"other","props":{"x":-120.25,"y":20,"w":20,"h":20}},
        {"op":"select","ids":[0,1,"other"]}
    ])
    call("action", action="align", name="left")
    assert [b[0] for b in geometry()] == [-120.25,-104.25,-104.25,-72.25,-104.25,-120.25], geometry()
    for _ in range(2):
        call("action", action="command", name="Undo")
    assert call()["revision"] == before_align
    call("action", action="select", ids=[0,0], reject=True)
    call("action", action="move", x=-0.375, y=1.125)
    expected = [[x-.375,y+1.125,w,h] for x,y,w,h in expected]
    assert geometry() == expected, geometry()
    call("action", action="add_page", name="Notes")
    call("action", action="rename_page", page=1, name="Details")
    call("action", action="move_page", page=1, to=0)
    call("action", action="page", page=1)
    call("action", action="select", ids=[3])
    doc = call(view="document")
    assert doc["data"]["pages"] == ["Details","Page 1"]
    project("save", name="../outside", reject=True)
    saved = project("save", name="结算")
    assert "结算" in project("list")["names"]
    disk = Path(d)/"结算.micron"
    original = disk.read_bytes()
    with zipfile.ZipFile(disk) as z:
        manifest = json.loads(z.read("manifest.json"))
        assert manifest["format"] == "micron" and manifest["version"] == 3
        assert [p["name"] for p in manifest["pages"]] == doc["data"]["pages"]
        assert z.testzip() is None
    svg = call("export", name="SVG", ids=[0])
    assert 'width="320" height="132"' in svg[:100] and "Confirm" in svg, svg[:300]
    for fmt, signature in [("PNG",b"\x89PNG"),("JPEG",b"\xff\xd8"),("PDF",b"%PDF"),("SVG",b"<svg"),("HTML",b"<!doctype html>")]:
        result = call("export", name=fmt, filename="screen-"+fmt, ids=[0], revision=doc["revision"])
        data = (Path(d)/result["file"]).read_bytes()
        assert len(data) == result["bytes"] and data.startswith(signature)
        if fmt=="SVG":
            assert data.decode()==svg
    call("export", name="SVG", filename="screen-SVG", reject=True)
    call("export", name="PNG", scale=0, reject=True)
    call("export", name="PNG", ids=[999], reject=True)
    assert call(view="document") == doc
    project("new")
    project("save", name="结算", reject=True)
    project("open", name="结算", file_revision="stale", reject=True)
    project("open", name="结算", file_revision=saved["file_revision"])
    assert call(view="document") == doc and geometry()==expected
    assert call("export", name="SVG", ids=[0]) == svg
    call("edit",revision=doc["revision"],steps=[dict(op="update",id=0,props=dict(w=280))])
    assert geometry()[3][2] == 216
    # Resize an inactive page and check that the other page remains intact.
    call("action", action="page", page=0)
    side = call("edit",revision=call()["revision"],steps=[
        {"op":"create","kind":"Text","props":{"content":"Details","w":83.5,"h":21.25}}
    ])
    side_before=call(view="document",path="/layers/5")["data"]
    call("edit",revision=side["revision"],steps=[{"op":"update","id":0,"props":{"w":279.625}}])
    assert call(view="document",path="/layers/5")["data"]==side_before
    call("action",action="page",page=1)
    assert geometry()[3][2]==215.625, geometry()
    assert "Confirm" in call("export",name="SVG",ids=[])
    call("action", action="select", ids=[0])
    before_bad=call()["revision"]
    call("edit",revision=before_bad,steps=[
        {"op":"update","id":0,"props":{"x":9999990}},
        {"op":"update","id":0,"props":{"flow":1,"style":42}}
    ],reject=True)
    assert call()["revision"]==before_bad
    project("save", name="结算", file_revision=saved["file_revision"])
    assert disk.with_suffix(".previous").read_bytes() == original
    project("save", name="结算", file_revision=saved["file_revision"], reject=True)
    (Path(d)/"damaged.micron").write_bytes(b"{")
    before = call()["revision"]
    project("open", name="damaged", reject=True)
    assert call()["revision"]==before
    # Aliases, modes, manual overrides and preview triggers use editor semantics.
    project("new")
    def change(*steps):
        return call("edit",revision=call()["revision"],steps=steps)
    def field(path):
        return call(view="document",path=path)["data"]
    change(
        {"op":"append","path":"/variables","value":{"id":1,"name":"Base","group":"Height","value":"38","alias":None,"modes":None}},
        {"op":"append","path":"/variables","value":{"id":2,"name":"Control","group":"Height","value":"38","alias":1,"modes":None}},
        {"op":"create","kind":"Frame","as":"panel","props":{"w":200,"h":80}},
        {"op":"create","props":{"bindings":{"Height":2},"target":"panel","interaction":{"events":["hover"],"overlay":True,"condition":None,"smart_ms":None}}},
        {"op":"select","ids":[1]})
    assert field("/layers/1/h")==38
    change({"op":"create_mode","value":"Large"},{"op":"set","path":"/variables/0/value","value":"52"})
    assert field("/layers/1/h")==52 and field("/variables/1/value")=="52"
    change({"op":"switch_mode","value":"Default"})
    assert field("/layers/1/h")==38
    change({"op":"update","id":1,"props":{"h":44.75}},{"op":"switch_mode","value":"Large"})
    assert field("/layers/1/bindings")=={} and geometry()[1][3]==44.75
    call("action",action="present")
    call("action",action="preview_trigger",ids=[1],name="click")
    assert call()["data"]["overlay"] is None
    call("action",action="preview_trigger",ids=[1],name="hover")
    assert call()["data"]["overlay"]==0
    call("action",action="preview_back")
    assert call()["data"]["overlay"] is None
    call("action",action="exit_preview")
    print("PASS bound geometry, aliases, modes, manual overrides, hover overlay and back", flush=True)
    project("new")
    kinds = call(view="commands")["data"]["tools"]
    for tool in kinds:
        call("action",action="tool",name=tool)
        assert call()["data"]["tool"]==kinds.index(tool)
    call("action",action="tool",name="Move")
    drawable = [k for k in kinds if k not in ("Comment","Move","Hand")]
    change(*[dict(op="create",kind=k,props={"x":n*150,"name":k+" sample"})
             for n,k in enumerate(drawable)])
    layers = field("/layers")
    assert len(layers)==len(drawable)
    for i,k in enumerate(drawable):
        layer=layers[i]
        assert layer["kind"]==kinds.index(k)
        if k in ("Triangle","Star","Polygon"):
            assert len(layer["points"])=={"Triangle":3,"Star":10,"Polygon":3}[k]
        if k in ("Pencil","Brush","Arrow","Vector"):
            assert layer["stroke"] and len(layer["points"])>=2
        svg=call("export",name="SVG",ids=[i])
        if k=="Text":
            assert "Text sample" in svg
        assert "<svg " in svg
    print("PASS tool selection and individual SVG export for every drawable kind",flush=True)
    project("new")
    change(
        {"op":"create","kind":"Frame","as":"left","props":{"x":0,"y":0,"w":100,"h":100}},
        {"op":"create","props":{"parent":"left","name":"Label","x":10,"y":10,"w":30,"h":30}},
        {"op":"create","kind":"Frame","as":"right","props":{"x":200,"y":0,"w":100,"h":100}},
        {"op":"create","props":{"parent":"right","name":"Label","x":210,"y":10,"w":30,"h":30}},
        {"op":"create","props":{"parent":"right","name":"Other","x":250,"y":10,"w":30,"h":30}},
        {"op":"select","ids":[1]})
    def region(mode,**options):
        args=dict(revision=call()["revision"],x=195,y=-5,width=110,height=110,name=mode)
        return call("action",action="select_region",**(args|options))
    region("toggle",revision="stale",reject=True)
    region("replace",height=0,reject=True)
    assert region("toggle")["selection"]==[1,3]
    assert region("toggle")["selection"]==[1]
    assert set(arrange("Select matching layers")["selection"])=={1,3}
    call("action", action="command", name="Select matching layers", reject=True)
    assert region("replace")["selection"]==[2]
    assert region("deep",x=205,y=5,width=40,height=40)["selection"]==[3]
    print("PASS matching selection, scoped Shift marquee and deep selection",flush=True)
    project("new")
    change(
        {"op":"create","kind":"Frame","as":"frame","props":{"name":"Group"}},
        {"op":"create","props":{"parent":"frame"}},
        {"op":"create","props":{"parent":"frame","locked":True}},
        {"op":"create","props":{"parent":"frame","visible":False}},
        {"op":"create","props":{"locked":True}},
        {"op":"select","ids":[1]})
    assert call("action", action="command", name="Invert selection")["selection"] == []
    assert call("action", action="command", name="Invert selection")["selection"] == [0]
    call("action", action="select", ids=[1])
    assert call("action",action="command",name="Select all")["selection"]==[1]
    call("action",action="camera",x=50000,y=-40000,zoom=100)
    call("action",action="select",ids=[])
    assert call("action",action="navigate",name="tab")["selection"]==[0]
    revealed=call()["data"]
    assert revealed["zoom"]==100 and max(map(abs,revealed["camera"]))<5000
    assert call("action",action="navigate",name="enter")["selection"]==[1]
    assert call("action",action="navigate",name="tab")["selection"]==[1]
    change({"op":"update","id":0,"props":{"locked":True}},{"op":"select","ids":[1]})
    before_move=geometry()
    call("action",action="move",x=15,y=10)
    assert geometry()==before_move
    call("action",action="command",name="Undo")
    assert not field("/layers/0/locked")
    call("action",action="select",ids=[0,1])
    call("action",action="move",x=10,y=0)
    assert geometry()==[[x+(10 if i<4 else 0),y,w,h] for i,(x,y,w,h) in enumerate(before_move)]
    call("action",action="command",name="Undo")
    call("action",action="select",ids=[0,4])
    call("action",action="command",name="Delete")
    assert field("/order")==[4]
    call("action",action="command",name="Undo")
    assert field("/order")==[0,1,2,3,4]
    print("PASS sibling selection, mixed locked deletion and undo",flush=True)
    project("new")
    call("action",action="add_page",name="Temporary")
    change({"op":"create","kind":"Frame","as":"root","props":{}},
           {"op":"create","props":{"parent":"root"}})
    call("action",action="delete_page",page=1)
    assert field("/order")==[]
    project("save",name="After removal")
    change({"op":"create","props":{"x":0,"y":0,"w":64.5,"h":80}})
    assert geometry()[0][2]==64.5
    project("save",name="Edited")
    project("open",name="After removal")
    assert field("/order")==[] and len(field("/pages"))==1
    project("open",name="Edited")
    assert geometry()==[[0,0,64.5,80]]
    print("PASS deleting a populated last page, saving and continuing edits",flush=True)
    def tool(name, reject=False, **args):
        reply = request("tools/call", dict(name=name, arguments=args))
        assert reply["isError"] == reject, (name, reply["content"][0]["text"][:120])
        if not reject:
            return json.loads(reply["content"][0]["text"])
    initial = tool("get_comments")
    assert not initial["items"]
    def pin(action, **args):
        return tool("editor_comment", action=action, revision=tool("get_comments")["revision"], **args)
    pin("create", body="Review", x=12, y=-9)
    tool("editor_comment", True, action="create", revision=initial["revision"], body="stale", x=0, y=0)
    pin("resolve", thread=0)
    assert tool("get_comments", resolved=True)["items"][0]["point"] == [12,-9]
    pin("reopen", thread=0)
    pin("move", thread=0, x=42, y=7)
    pin("reply", thread=0, body="Changed")
    pin("create", body="Next", x=0, y=1)
    assert tool("get_comments",limit=1)["next_offset"] == 1
    assert tool("get_comments",offset=1)["items"][0]["thread"] == 1
    thread = tool("get_comments",search="CHANGED",resolved=False)["items"][0]
    assert thread["point"] == [42,7] and thread["replies"][0]["body"] == "Changed"
    project("save",name="Pins")
    project("open",name="Pins")
    assert len(tool("get_comments")["items"]) == 2
    print("PASS draft comment lifecycle, stale guard, search, pagination and reopen")
    call("action", action="select",ids=[0])
    ctx=tool("get_design_context")
    assert ctx["selection"] == [0] and ctx["layers"][0]["bounds"][2] == 64.5
    assert tool("get_metadata")["layers"][0]["id"] == 0
    assert not tool("get_variable_defs")["variables"]
    assert not tool("check_design")["layers"]
    shot=request("tools/call",dict(name="get_screenshot",arguments={}))
    assert base64.b64decode(shot["content"][1]["data"]).startswith(b"\x89PNG")
    uri="data:image/png;base64,"+shot["content"][1]["data"]
    tool("image_asset",action="replace",id=0,uri=uri,revision=ctx["revision"])
    assert tool("image_asset",action="extract",id=0)["uri"] == uri
    def write(name, **args):
        return tool(name,revision=call()["revision"],**args)
    write("manage_component",action="create")
    write("code_mapping",id=0,mapping="ui/Button#Button")
    assert tool("get_components")["layers"][0]["mapping"]=="ui/Button#Button"
    write("manage_component",action="update",id=0,props={"name":"Button"})
    write("manage_component",action="instantiate")
    assert len(tool("get_components")["layers"]) == 2
    print("PASS design context, screenshot, images, component mapping and instances")
    project("open", name="Original")
    print("PASS MCP nested layout, fractional move, pages, save, reopen, guarded overwrite and five export formats and SVG options", flush=True)
def check_windows_icon(binary):
    # Native Shell requests icon group 1, not just any icon in the PE file.
    import ctypes as c
    kernel = c.windll.kernel32
    kernel.LoadLibraryExW.restype = c.c_void_p
    module = kernel.LoadLibraryExW(str(binary.resolve()), None, 2)  # LOAD_LIBRARY_AS_DATAFILE
    assert module, "Cannot read Windows executable resources"
    try:
        assert c.windll.user32.LoadIconW(c.c_void_p(module), 1), "Missing Micron window icon"
    finally:
        kernel.FreeLibrary(c.c_void_p(module))



with tempfile.TemporaryDirectory() as d:
    import shutil
    binary = Path(os.environ.get("MICRON_TEST_BINARY", bin_dir / ("micron"+suffix)))
    if os.name == "nt":
        check_windows_icon(binary)
    # IPC is scoped by executable path. A separate copy cannot edit a running user's document.
    isolated = Path(d) / binary.name
    shutil.copy2(binary, isolated)
    shutil.copyfile(root/"tests/ui/catalog.json", Path(d)/"catalog.json")
    env = {k: v for k, v in os.environ.items() if not k.startswith("MICRON_")}
    env.update(MICRON_SETTINGS_DIR=d, MICRON_PROJECTS_DIR=d)
    (Path(d)/"settings.json").write_text(json.dumps(dict(name="Editor",ui=dict(dark=False,language="English"),endpoint="",model="",keyed=False)))
    editor = subprocess.Popen([isolated],env=env)
    try:
        with subprocess.Popen([isolated,"--mcp"],env=env,stdin=subprocess.PIPE,stdout=subprocess.PIPE) as pipe:
            def client(q):
                pipe.stdin.write(json.dumps(q).encode()+b"\n")
                pipe.stdin.flush()
                return json.loads(pipe.stdout.readline())
            deadline = time.monotonic() + 60
            while time.monotonic() < deadline:
                if editor.poll() is not None:
                    raise RuntimeError(f"Editor exited during startup with code {editor.returncode}")
                time.sleep(0.1)
                response = client(dict(jsonrpc="2.0",id=1,method="tools/call",params=dict(name="editor_inspect",arguments={})))["result"]
                if not response["isError"]:
                    break
            else:
                raise RuntimeError(f"Editor did not become ready: {response['content'][0]['text'][:180]}")
            check(client)
    finally:
        editor.terminate()
        editor.wait(timeout=5)
