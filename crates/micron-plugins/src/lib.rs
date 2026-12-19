//! One-shot document transformations. Each call uses fresh memory and a bounded transaction builder.
use serde_json::Value;
use wasmi::{Caller, Config, Engine, Linker, Module, Store, StoreLimits, StoreLimitsBuilder};

struct Host {
    limits: StoreLimits,
    steps: Vec<Value>,
    remaining: usize,
}
fn emit(mut caller: Caller<'_, Host>, ptr: i32, len: i32) -> Result<i32, wasmi::Error> {
    let n = len as u32 as usize;
    if n == 0 || n > caller.data().remaining || caller.data().steps.len() >= 256 {
        return Err(wasmi::Error::new("Step budget exceeded"));
    }
    let memory = caller
        .get_export("memory")
        .and_then(|e| e.into_memory())
        .ok_or_else(|| wasmi::Error::new("Missing memory"))?;
    let mut data = vec![0; n];
    memory
        .read(&caller, ptr as u32 as usize, &mut data)
        .map_err(|_| wasmi::Error::new("Invalid step range"))?;
    let step: Value =
        serde_json::from_slice(&data).map_err(|_| wasmi::Error::new("Invalid step"))?;
    if !step["op"].is_string() {
        return Err(wasmi::Error::new("Missing operation"));
    }
    let host = caller.data_mut();
    host.remaining -= n;
    host.steps.push(step);
    Ok(host.steps.len() as i32)
}

pub const MAX_MODULE: usize = 2 * 1024 * 1024;
fn compile(bytes: &[u8]) -> Result<(Engine, Module), String> {
    if bytes.len() > MAX_MODULE {
        return Err("Plugin too large".into());
    }
    let mut cfg = Config::default();
    cfg.consume_fuel(true);
    let engine = Engine::new(&cfg);
    let module = Module::new(&engine, bytes).map_err(|_| "Invalid WebAssembly plugin")?;
    if module
        .imports()
        .any(|i| i.module() != "micron" || i.name() != "emit_step")
    {
        return Err("Plugin imports restricted to micron.emit_step".into());
    }
    use wasmi::{
        ExternType,
        core::ValType::{I32, I64},
    };
    let signature = |name, params: &[_], results: &[_]| matches!(module.get_export(name),Some(ExternType::Func(f)) if f.params()==params && f.results()==results);
    if !matches!(module.get_export("memory"),Some(ExternType::Memory(_)))
        || !signature("micron_alloc",&[I32],&[I32])
        || !signature("micron_run",&[I32,I32],&[I64])
        || module.imports().any(|i|!matches!(i.ty(),ExternType::Func(f) if f.params()==[I32,I32] && f.results()==[I32])){
        return Err("Invalid Micron plugin ABI".into())
    }
    Ok((engine, module))
}

/// Compile without instantiating or executing module code.
pub fn validate(bytes: &[u8]) -> Result<(), String> {
    compile(bytes).map(|_| ())
}
pub fn run(bytes: &[u8], input: &[u8]) -> Result<Value, String> {
    if bytes.len() > MAX_MODULE || input.len() > 8 * 1024 * 1024 {
        return Err("Plugin or document too large".into());
    }
    let (engine, module) = compile(bytes)?;
    let limits = StoreLimitsBuilder::new()
        .memory_size(32 * 1024 * 1024)
        .table_elements(4096)
        .instances(1)
        .tables(1)
        .memories(1)
        .build();
    let mut store = Store::new(
        &engine,
        Host {
            limits,
            steps: Vec::new(),
            remaining: 256 * 1024,
        },
    );
    store.limiter(|state| &mut state.limits);
    store
        .set_fuel(8_000_000)
        .map_err(|_| "Plugin budget unavailable")?;
    let mut linker = Linker::new(&engine);
    linker
        .func_wrap("micron", "emit_step", emit)
        .map_err(|_| "Cannot link plugin API")?;
    let instance = linker
        .instantiate(&mut store, &module)
        .and_then(|pre| pre.start(&mut store))
        .map_err(|_| "Plugin initialization failed")?;
    let memory = instance
        .get_memory(&store, "memory")
        .ok_or("Missing memory")?;
    let alloc = instance
        .get_typed_func::<i32, i32>(&store, "micron_alloc")
        .map_err(|_| "Missing micron_alloc")?;
    let execute = instance
        .get_typed_func::<(i32, i32), i64>(&store, "micron_run")
        .map_err(|_| "Missing micron_run")?;
    let len = input.len() as i32;
    let ptr = alloc
        .call(&mut store, len)
        .map_err(|_| "Plugin allocation failed")?;
    memory
        .write(&mut store, ptr as u32 as usize, input)
        .map_err(|_| "Invalid plugin buffer")?;
    let result = execute
        .call(&mut store, (ptr, len))
        .map_err(|_| "Plugin stopped or exceeded budget")? as u64;
    if !store.data().steps.is_empty() {
        if result != 0 {
            return Err("Choose either emit_step or a returned transaction".into());
        }
        return Ok(serde_json::json!({"steps":store.data().steps}));
    }
    let size = result as u32 as usize;
    if size > 256 * 1024 {
        return Err("Plugin output too large".into());
    }
    let mut output = vec![0; size];
    memory
        .read(&store, (result >> 32) as usize, &mut output)
        .map_err(|_| "Invalid plugin result")?;
    let plan: Value = serde_json::from_slice(&output).map_err(|_| "Invalid plugin JSON")?;
    if !plan["steps"]
        .as_array()
        .is_some_and(|s| (1..=256).contains(&s.len()))
    {
        return Err("Expected 1–256 steps".into());
    }
    Ok(plan)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn plugin(body: &str) -> Vec<u8> {
        wat::parse_str(format!(
            r#"(module (memory (export "memory") 1)
    (func (export "micron_alloc") (param i32) (result i32) i32.const 1024)
    (func (export "micron_run") (param i32 i32) (result i64) {body}))"#
        ))
        .unwrap()
    }
    #[test]
    fn roundtrip() {
        let src = br#"{"steps":[{"op":"select","ids":[]}]}"#;
        let wasm = plugin(
            "local.get 0 i64.extend_i32_u i64.const 32 i64.shl local.get 1 i64.extend_i32_u i64.or",
        );
        assert_eq!(run(&wasm, src).unwrap()["steps"][0]["op"], "select");
    }
    #[test]
    fn validates_exports_without_running_code() {
        assert!(validate(&plugin("unreachable")).is_ok());
        assert!(validate(&wat::parse_str("(module)").unwrap()).is_err());
    }
    #[test]
    fn enforce_limits() {
        for body in [
            "i64.const -1",
            "i64.const 429496729600000",
            "(loop br 0) unreachable",
            "unreachable",
        ] {
            assert!(run(&plugin(body), b"{}").is_err());
        }
        assert!(
            run(
                &wat::parse_str(r#"(module (import "env" "read" (func)))"#).unwrap(),
                b"{}"
            )
            .unwrap_err()
            .contains("imports")
        );
    }
}

#[test]
fn step_builder_is_isolated_and_rejects_overflow() {
    let plugin = |len: i32| {
        wat::parse_str(format!(
            r#"(module
        (import "micron" "emit_step" (func $emit (param i32 i32) (result i32)))
        (memory (export "memory") 1)
        (func (export "micron_alloc") (param i32) (result i32) i32.const 0)
        (func (export "micron_run") (param i32 i32) (result i64)
           local.get 0 i32.const {len} call $emit drop i64.const 0))"#
        ))
        .unwrap()
    };
    let data = br#"{"op":"select","ids":[]}"#;
    let wasm = plugin(data.len() as i32);
    for _ in 0..2 {
        let plan = run(&wasm, data).unwrap();
        assert_eq!(plan["steps"].as_array().unwrap().len(), 1);
    }
    assert!(run(&plugin(-1), data).is_err());
}
