use super::*;
pub(super) fn generate(
    css: &str,
    b: Option<&ComponentBehavior>,
    label: &str,
    initial: &str,
    options: &[String],
) -> String {
    use Kind::*;
    let mut code = String::from(
        r#"import * as React from "react";

export type Props = {
  label?: string;
  disabled?: boolean;
  required?: boolean;
  initial?: string;
  options?: string[];
  children?: React.ReactNode;
  style?: React.CSSProperties;
  onAction?: () => void;
  onValue?: (value: string) => void;
};

const design = {
"#,
    );
    let mut fields = std::collections::BTreeMap::new();
    for (name, value) in declarations(css) {
        let mut parts = name.split('-');
        let mut key = parts.next().unwrap().to_owned();
        for part in parts {
            let mut chars = part.chars();
            if let Some(first) = chars.next() {
                key.push(first.to_ascii_uppercase());
                key.push_str(chars.as_str());
            }
        }
        fields.insert(key, value);
    }
    for (key, value) in fields {
        code.push_str(&format!("  {key}: {},\n", literal(value)));
    }
    let items = serde_json::to_string(options)
        .unwrap()
        .replace('<', "\\u003c");
    code.push_str(&format!(
        r#"}} as React.CSSProperties;

export default function MicronComponent(props: Props) {{
  const label = props.label ?? {};
  const disabled = props.disabled ?? {};
  const required = props.required ?? {};
  const initial = props.initial ?? {};
  const options: string[] = props.options ?? {};
  const style = {{ ...design, ...props.style }};
"#,
        literal(label),
        b.is_some_and(|v| v.disabled),
        b.is_some_and(|v| v.required),
        literal(initial),
        items
    ));
    let kind = b.map(|v| v.kind);
    let body=match kind {
        None=>r#"  return <div style={style}>{props.children ?? label}</div>;"#.into(),
        Some(Button)=>r#"  return <button type="button" style={style} disabled={disabled} onClick={props.onAction}>{props.children ?? label}</button>;"#.into(),
        Some(Input)=>r#"  return <input style={style} aria-label={label} disabled={disabled} required={required} defaultValue={initial} onChange={e => props.onValue?.(e.currentTarget.value)} />;"#.into(),
        Some(Checkbox|Radio|Switch)=>{
            let attr=match kind {
                Some(Radio)=>format!(r#"type="radio" name={{{}}}"#,literal(&b.unwrap().group)),
                Some(Switch)=>r#"type="checkbox" role="switch""#.into(),
                _=>r#"type="checkbox" ref={el => { if (el) el.indeterminate = mixed.current; }}"#.into()
            };
            let mut body=String::new();
            if kind==Some(Checkbox){body.push_str("  const mixed = React.useRef(initial === \"mixed\");\n");}
            let clear=if kind==Some(Checkbox) {"mixed.current = false; "}else{""};
            body.push_str(&format!(r#"  return <label style={{style}}><input {attr} disabled={{disabled}} required={{required}}
    defaultChecked={{["on","true","1"].includes(initial)}}
    onChange={{e => {{ {clear}props.onValue?.(String(e.currentTarget.checked)); }}}} />{{label}}</label>;"#));body
        }
        Some(Slider)=>format!(r#"  return <input style={{style}} type="range" min={{0}} max={{100}} step={{{}}} aria-label={{label}} disabled={{disabled}} defaultValue={{initial || "0"}} onChange={{e => props.onValue?.(e.currentTarget.value)}} />;"#,b.unwrap().step),
        Some(Select)=>r#"  return <select style={style} aria-label={label} required={required} disabled={disabled} defaultValue={initial} onChange={e => props.onValue?.(e.currentTarget.value)}>
    {options.map((name, i) => <option key={i} value={name}>{name}</option>)}
  </select>;"#.into(),
        Some(Tabs)=>r#"  const id = React.useId();
  const [active, setActive] = React.useState(Math.max(0, options.indexOf(initial)));
  const current = active < options.length ? active : 0;
  const choose = (i: number) => { setActive(i); props.onValue?.(options[i]); };
  return <div style={style}>
    <div role="tablist" aria-label={label}>
      {options.map((name, i) => <button key={i} role="tab" type="button" disabled={disabled} id={id + i}
        aria-controls={id + "panel"} aria-selected={current === i} tabIndex={current === i ? 0 : -1}
        onClick={() => choose(i)} onKeyDown={e => {
          const n = options.length;
          const j = e.key === "ArrowRight" ? (i+1)%n : e.key === "ArrowLeft" ? (i+n-1)%n : e.key === "Home" ? 0 : e.key === "End" ? n-1 : -1;
          if (j >= 0) { e.preventDefault(); choose(j); document.getElementById(id+j)?.focus(); }
        }}>{name}</button>)}
    </div>
    {options.length > 0 && <div role="tabpanel" tabIndex={0} id={id+"panel"} aria-labelledby={id+current}>{React.Children.toArray(props.children)[current] ?? options[current]}</div>}
  </div>;"#.into(),
        Some(Dialog)=>r#"  const dialog = React.useRef<HTMLDialogElement>(null);
  return <>
    <button type="button" style={style} disabled={disabled} onClick={() => dialog.current?.showModal()}>{label}</button>
    <dialog ref={dialog} aria-label={label} onClose={() => props.onValue?.("closed")}>
      {props.children ?? initial}
      <button type="button" onClick={() => dialog.current?.close()}>Close</button>
    </dialog>
  </>;"#.into(),
        Some(Tooltip)=>r#"  return <button type="button" style={style} disabled={disabled} title={initial || label}>{props.children ?? label}</button>;"#.into(),
        Some(Accordion)=>r#"  const id = React.useId();
  const [open,setOpen] = React.useState(initial === "true");
  return <div style={style}>
    <button type="button" disabled={disabled} aria-expanded={open} aria-controls={id} onClick={() => {setOpen(!open); props.onValue?.(String(!open));}}>{label}</button>
    <div id={id} hidden={!open}>{props.children}</div>
  </div>;"#.into(),
        Some(ScrollArea)=>r#"  return <div aria-label={label} role="region" tabIndex={disabled ? -1 : 0} style={{ ...style, overflow: disabled ? "hidden" : "auto" }}>{props.children ?? options.join(" ")}</div>;"#.into(),
    };
    // Emit only the bindings used by this control, including under noUnusedLocals.
    let mut out = code
        .lines()
        .filter(|line| {
            if let Some(name) = line
                .strip_prefix("  const ")
                .and_then(|l| l.split([' ', ':']).next())
            {
                return body.contains(name);
            }
            true
        })
        .collect::<Vec<_>>()
        .join("\n");
    out.push('\n');
    out.push_str(&body);
    out.push_str("\n}\n");
    out
}

#[test]
fn typed_components_escape_labels_and_cover_all_controls() {
    for kind in Kind::ALL {
        let mut b = ComponentBehavior::new(kind);
        b.disabled = true;
        b.step = 5;
        let code = generate(
            "border-top: 1px solid #000;\nfont-family: \"Example\";",
            Some(&b),
            "</script>{x}",
            "1",
            &["A".into(), "B".into()],
        );
        assert!(code.contains("borderTop: \"1px solid #000\""));
        assert!(code.contains(r#"fontFamily: "\"Example\"""#));
        assert!(code.contains("export type Props") && !code.contains("</script>"));
        assert!(code.contains("disabled ?? true"));
        if kind == Kind::Slider {
            assert!(code.contains("step={5}"));
        }
    }
}
