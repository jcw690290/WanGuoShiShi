use crate::policy::*;
use anyhow::{Result, bail, ensure};
use std::sync::{Arc, Mutex};
use wasmi::{
    Caller, Config, Engine, ExternType, Linker, Module, Store, StoreLimits, StoreLimitsBuilder,
    ValType::{self, I32, I64},
};
use wasmparser::{Parser, Payload, Validator, WasmFeatures};
use wgss_kernel_api::Context;

pub fn compile(bytes: &[u8], rng: bool) -> Result<Module> {
    ensure!(bytes.len() <= CODE, "code limit");
    let mut locals = 0u64;
    for section in Parser::new(0).parse_all(bytes) {
        match section? {
            Payload::CodeSectionEntry(body) => {
                ensure!(body.range().len() <= BODY, "function size limit");
                for local in body.get_locals_reader()? {
                    locals += u64::from(local?.0);
                    ensure!(locals <= LOCALS, "module local limit");
                }
            }
            Payload::StartSection { .. } => bail!("start forbidden"),
            Payload::FunctionSection(s) => ensure!(s.count() <= FUNCTIONS, "function limit"),
            Payload::TypeSection(s) => ensure!(s.count() <= FUNCTIONS, "type limit"),
            Payload::GlobalSection(s) => ensure!(s.count() <= FUNCTIONS, "global limit"),
            Payload::ExportSection(s) => ensure!(s.count() <= DECLARATIONS as u32, "export limit"),
            Payload::ImportSection(s) => ensure!(s.count() <= 1, "import limit"),
            Payload::DataSection(s) => ensure!(s.count() <= SEGMENTS, "data segment limit"),
            Payload::ElementSection(s) => ensure!(s.count() <= SEGMENTS, "element limit"),
            Payload::TableSection(s) => {
                ensure!(s.count() <= 1, "table count");
                for t in s {
                    let t = t?.ty;
                    ensure!(
                        t.initial <= TABLE && t.maximum.is_none_or(|m| m <= TABLE),
                        "table limit"
                    )
                }
            }
            Payload::MemorySection(s) => {
                ensure!(s.count() == 1, "memory count");
                for m in s {
                    let m = m?;
                    ensure!(
                        !m.memory64
                            && !m.shared
                            && m.initial <= PAGES
                            && m.maximum.is_some_and(|n| n <= PAGES),
                        "memory limits"
                    )
                }
            }
            _ => (),
        }
    }
    Validator::new_with_features(WasmFeatures::WASM1).validate_all(bytes)?;
    let mut cfg = Config::default();
    cfg.consume_fuel(true)
        .allow_start_fn(false)
        .set_max_recursion_depth(RECURSION)
        .set_max_stack_height(STACK)
        .wasm_mutable_global(true)
        .wasm_sign_extension(false)
        .wasm_saturating_float_to_int(false)
        .wasm_multi_value(false)
        .wasm_multi_memory(false)
        .wasm_bulk_memory(false)
        .wasm_reference_types(false)
        .wasm_tail_call(false)
        .wasm_extended_const(false)
        .wasm_custom_page_sizes(false)
        .wasm_wide_arithmetic(false);
    let module = Module::new(&Engine::new(&cfg), bytes)?;
    fn signature(t: &ExternType, args: &[ValType], out: ValType) -> bool {
        matches!(t,ExternType::Func(f) if f.params()==args&&f.results()==[out])
    }
    for import in module.imports() {
        ensure!(
            rng && import.module() == "wgss_host_v1"
                && import.name() == "random_u64"
                && signature(import.ty(), &[], I64),
            "forbidden import or signature"
        )
    }
    ensure!(
        matches!(module.get_export("memory"), Some(ExternType::Memory(_))),
        "missing memory"
    );
    for (name, args) in [
        ("wgss_alloc", &[I32][..]),
        ("wgss_call", &[I32, I32]),
        ("wgss_response_ptr", &[]),
        ("wgss_response_len", &[]),
    ] {
        ensure!(
            module
                .get_export(name)
                .is_some_and(|t| signature(&t, args, I32)),
            "bad export {name}"
        )
    }
    Ok(module)
}

#[derive(Clone, Default)]
pub struct Budget(Arc<Mutex<Option<(u64, u32)>>>, Arc<Mutex<Usage>>);

/// Host diagnostics only. Never consulted by simulation or serialized into saves.
#[derive(Clone, Copy, Default, serde::Serialize)]
pub struct Usage {
    pub callbacks: u64,
    pub peak_callbacks: u32,
    pub peak_fuel: u64,
}

// Reserve before instantiation. Traps consume their share, and the scope
// covers every module and its implicit validation calls in one operation.
struct Scope<'a>(&'a Mutex<Option<(u64, u32)>>);
impl Drop for Scope<'_> {
    fn drop(&mut self) {
        *self.0.lock().unwrap() = None
    }
}
impl Budget {
    pub fn run<T>(&self, f: impl FnOnce() -> T) -> T {
        *self.0.lock().unwrap() = Some((OPERATION, CALLS));
        let _guard = Scope(&self.0);
        let result = f();
        let (fuel, calls) = self.0.lock().unwrap().unwrap();
        let mut stats = self.1.lock().unwrap();
        stats.callbacks += u64::from(CALLS - calls);
        stats.peak_callbacks = stats.peak_callbacks.max(CALLS - calls);
        stats.peak_fuel = stats.peak_fuel.max(OPERATION - fuel);
        result
    }
    pub fn usage(&self) -> Usage {
        *self.1.lock().unwrap()
    }
    fn reserve(&self) -> Result<u64> {
        let mut lock = self.0.lock().unwrap();
        let Some((left, calls)) = lock.as_mut() else {
            bail!("no active operation")
        };
        ensure!(*calls > 0 && *left > 0, "operation limit");
        *calls -= 1;
        let n = (*left).min(CALLBACK);
        *left -= n;
        Ok(n)
    }
}
struct Host<'a> {
    ctx: Option<&'a mut dyn Context>,
    remaining: u32,
    limits: StoreLimits,
}
pub fn execute(
    module: &Module,
    budget: &Budget,
    input: &[u8],
    ctx: Option<&mut dyn Context>,
) -> Result<Vec<u8>> {
    let engine = module.engine();
    let mut linker = Linker::new(engine);
    linker.func_wrap(
        "wgss_host_v1",
        "random_u64",
        |mut caller: Caller<'_, Host<'_>>| -> Result<i64, wasmi::Error> {
            let h = caller.data_mut();
            let Some(ctx) = h.ctx.as_mut() else {
                return Err(wasmi::Error::new("random forbidden in this phase"));
            };
            if h.remaining == 0 {
                return Err(wasmi::Error::new("random limit"));
            }
            h.remaining -= 1;
            Ok(ctx.random() as i64)
        },
    )?;
    let limits = StoreLimitsBuilder::new()
        .memory_size(PAGES as usize * 65536)
        .table_elements(TABLE as usize)
        .trap_on_grow_failure(true)
        .build();
    let mut store = Store::new(
        engine,
        Host {
            ctx: None,
            limits,
            remaining: RNG,
        },
    );
    store.limiter(|h| &mut h.limits);
    store.set_fuel(budget.reserve()?)?;
    let result = (|| {
        let instance = linker.instantiate_and_start(&mut store, module)?;
        let memory = instance.get_memory(&store, "memory").unwrap();
        let alloc = instance.get_typed_func::<i32, i32>(&store, "wgss_alloc")?;
        let call = instance.get_typed_func::<(i32, i32), i32>(&store, "wgss_call")?;
        let ptr = instance.get_typed_func::<(), i32>(&store, "wgss_response_ptr")?;
        let len = instance.get_typed_func::<(), i32>(&store, "wgss_response_len")?;
        let p = alloc.call(&mut store, input.len() as i32)?;
        ensure!(p != 0, "allocation failed");
        memory.write(&mut store, p as u32 as usize, input)?;
        store.data_mut().ctx = ctx;
        let code = call.call(&mut store, (p, input.len() as i32))?;
        store.data_mut().ctx = None;
        ensure!(code == 0, "ABI status {code}");
        let offset = ptr.call(&mut store, ())? as u32 as usize;
        let size = len.call(&mut store, ())? as u32 as usize;
        ensure!((1..=WIRE).contains(&size), "response length");
        let data = memory.data(&store);
        ensure!(
            offset <= data.len() && size <= data.len() - offset,
            "response pointer"
        );
        Ok(data[offset..offset + size].to_vec())
    })();
    budget.0.lock().unwrap().as_mut().unwrap().0 += store.get_fuel()?;
    result
}

#[cfg(test)]
impl Budget {
    pub(crate) fn set_test_limit(&self, fuel: u64, calls: u32) {
        *self.0.lock().unwrap() = Some((fuel, calls))
    }
}
