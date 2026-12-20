use super::*;

// Dynamic data is serialized only into script literals, never into Vue templates.
pub(super) fn render(
    css: &str,
    behavior: Option<&ComponentBehavior>,
    label: &str,
    initial: &str,
    options: &[String],
) -> String {
    use Kind::*;
    let kind = behavior.map(|b| b.kind);
    let mut script = String::from("<script setup lang=\"ts\">\n");
    if matches!(kind, Some(Checkbox | Tabs | Accordion | Dialog)) {
        script.push_str("import { ref } from 'vue'\n");
    }
    if matches!(kind, Some(Tabs | Accordion)) {
        script.push_str("import { useId } from 'vue'\nconst uid = useId()\n");
    }
    let style = serde_json::to_string(&declarations(css))
        .unwrap()
        .replace('<', "\\u003c");
    let items = serde_json::to_string(options)
        .unwrap()
        .replace('<', "\\u003c");
    script.push_str(&format!(
        r#"const design = {style}
const props = withDefaults(defineProps<{{
  label?: string
  disabled?: boolean
  required?: boolean
  initial?: string
  options?: string[]
}}>(), {{
  label: {},
  disabled: {},
  required: {},
  initial: {},
  options: () => {items}
}})
"#,
        literal(label),
        behavior.is_some_and(|b| b.disabled),
        behavior.is_some_and(|b| b.required),
        literal(initial)
    ));
    if kind.is_some() {
        script.push_str("const emit = defineEmits<{ action: []; change: [value: string] }>()\n");
    }
    let body = match kind {
        None => r#"<div :style="design"><slot>{{ props.label }}</slot></div>"#,
        Some(Button) => {
            r#"<button type="button" :style="design" :disabled="props.disabled" @click="emit('action')"><slot>{{ props.label }}</slot></button>"#
        }
        Some(Input | Slider | Select) => {
            script.push_str("function update(e: Event) { emit('change', (e.target as HTMLInputElement | HTMLSelectElement).value) }\n");
            match kind {
                Some(Input) => {
                    r#"<input :style="design" :aria-label="props.label" :disabled="props.disabled" :required="props.required" :value="props.initial" @input="update" />"#
                }
                Some(Slider) => {
                    script.push_str(&format!("const step = {}\n", behavior.unwrap().step));
                    r#"<input type="range" :style="design" min="0" max="100" :step="step" :aria-label="props.label" :disabled="props.disabled" :value="props.initial || '0'" @input="update" />"#
                }
                _ => {
                    r#"<select :style="design" :aria-label="props.label" :disabled="props.disabled" :required="props.required" :value="props.initial" @change="update">
    <option v-for="(option,i) in props.options" :key="i" :value="option">{{ option }}</option>
  </select>"#
                }
            }
        }
        Some(Radio | Switch | Checkbox) => {
            script.push_str("const checked = ['true','on','1'].includes(props.initial)\nfunction change(e: Event) { emit('change', String((e.target as HTMLInputElement).checked)) }\n");
            match kind {
                Some(Radio) => {
                    script.push_str(&format!(
                        "const group = {}\n",
                        literal(&behavior.unwrap().group)
                    ));
                    r#"<label :style="design"><input type="radio" :name="group" :disabled="props.disabled" :required="props.required" :checked="checked" @change="change" />{{ props.label }}</label>"#
                }
                Some(Switch) => {
                    r#"<label :style="design"><input type="checkbox" role="switch" :disabled="props.disabled" :required="props.required" :checked="checked" @change="change" />{{ props.label }}</label>"#
                }
                _ => {
                    script.push_str("const mixed = ref(props.initial === 'mixed')\n");
                    r#"<label :style="design"><input type="checkbox" :indeterminate="mixed" :disabled="props.disabled" :required="props.required" :checked="checked" @change="mixed = false; change($event)" />{{ props.label }}</label>"#
                }
            }
        }
        Some(Accordion) => {
            script.push_str("const open = ref(props.initial === 'true')\nfunction toggle() { open.value = !open.value; emit('change', String(open.value)) }\n");
            r#"<div :style="design">
    <button type="button" :aria-controls="uid" :aria-expanded="open" :disabled="props.disabled" @click="toggle">{{ props.label }}</button>
    <div v-show="open" :id="uid"><slot /></div>
  </div>"#
        }
        Some(Tabs) => {
            script.push_str(
                r#"const active = ref(Math.max(0, props.options.indexOf(props.initial)))
function choose(i: number) {
  const name = props.options[i]
  if (name == null) return
  active.value = i
  emit('change', name)
  document.getElementById(uid + '-' + i)?.focus()
}
function move(step: number) {
  const n = props.options.length
  if (n) choose((active.value + n + step) % n)
}
"#,
            );
            r#"<div :style="design">
    <div role="tablist" :aria-label="props.label">
      <button v-for="(name,i) in props.options" :key="i" :id="uid+'-'+i" type="button" role="tab"
        :disabled="props.disabled" :aria-selected="active===i" :tabindex="active===i ? 0 : -1"
        :aria-controls="uid" @click="choose(i)" @keydown.left.prevent="move(-1)" @keydown.right.prevent="move(1)"
        @keydown.home.prevent="choose(0)" @keydown.end.prevent="choose(props.options.length-1)">{{ name }}</button>
    </div>
    <div v-if="props.options.length" :id="uid" role="tabpanel" tabindex="0" :aria-labelledby="uid+'-'+active">
      <slot :name="'panel-'+active">{{ props.options[active] }}</slot>
    </div>
  </div>"#
        }
        Some(Dialog) => {
            script.push_str("const dialog = ref<HTMLDialogElement | null>(null)\n");
            r#"<button type="button" :style="design" :disabled="props.disabled" @click="dialog?.showModal()">{{ props.label }}</button>
  <dialog ref="dialog" :aria-label="props.label" @close="emit('change','closed')">
    <slot>{{ props.initial }}</slot>
    <button type="button" @click="dialog?.close()">Close</button>
  </dialog>"#
        }
        Some(Tooltip) => {
            r#"<button type="button" :style="design" :title="props.initial || props.label" :disabled="props.disabled" @click="emit('action')"><slot>{{ props.label }}</slot></button>"#
        }
        Some(ScrollArea) => {
            r#"<div role="region" :aria-label="props.label" :tabindex="props.disabled ? -1 : 0" @scroll="emit('action')"
    :style="[design, { overflow: props.disabled ? 'hidden' : 'auto' }]"><slot>{{ props.options.join(' ') }}</slot></div>"#
        }
    };
    format!("{script}</script>\n\n<template>\n  {body}\n</template>\n")
}
