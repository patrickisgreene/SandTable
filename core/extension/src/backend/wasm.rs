use std::{
    collections::HashMap,
    fs,
    path::PathBuf,
    sync::{Arc, Mutex, mpsc},
    time::SystemTime,
};

use wasmtime::{
    Config, Engine, Instance, Module, Store, StoreLimits, StoreLimitsBuilder, TypedFunc,
};

use super::{
    BackendError, EXECUTION_TIMEOUT, ExtensionBackend, decode, decode_panel, encode, encode_panel,
};
use crate::{ExtensionRequest, MAX_PROTOCOL_BYTES, PanelEventOutput, PanelEventRequest};

const MEMORY_LIMIT: usize = 64 * 1024 * 1024;
const FUEL_LIMIT: u64 = 100_000_000;

struct StoreData {
    limits: StoreLimits,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct ModuleKey {
    path:     PathBuf,
    length:   u64,
    modified: Option<SystemTime>,
}

pub struct WasmBackend {
    engine:  Engine,
    path:    PathBuf,
    modules: Mutex<HashMap<ModuleKey, Arc<Module>>>,
}

impl WasmBackend {
    pub fn new(path: PathBuf) -> Result<Self, BackendError> {
        let mut config = Config::new();
        config.consume_fuel(true);
        let engine = Engine::new(&config).map_err(wasm_error)?;
        Ok(Self {
            engine,
            path,
            modules: Mutex::new(HashMap::new()),
        })
    }

    fn module(&self) -> Result<Arc<Module>, BackendError> {
        let path = self
            .path
            .canonicalize()
            .map_err(|error| BackendError::Wasm(error.to_string()))?;
        let metadata =
            fs::metadata(&path).map_err(|error| BackendError::Wasm(error.to_string()))?;
        let key = ModuleKey {
            path:     path.clone(),
            length:   metadata.len(),
            modified: metadata.modified().ok(),
        };
        let mut modules = self
            .modules
            .lock()
            .map_err(|_| BackendError::Wasm("module cache lock poisoned".into()))?;
        if let Some(module) = modules.get(&key) {
            return Ok(module.clone());
        }
        modules.retain(|cached, _| cached.path != path);
        let module = Arc::new(Module::from_file(&self.engine, &path).map_err(wasm_error)?);
        modules.insert(key, module.clone());
        Ok(module)
    }
}

impl ExtensionBackend for WasmBackend {
    fn invoke(&self, request: &ExtensionRequest) -> Result<crate::ExtensionOutputs, BackendError> {
        decode(&self.invoke_bytes(encode(request)?)?)
    }

    fn invoke_panel(&self, request: &PanelEventRequest) -> Result<PanelEventOutput, BackendError> {
        decode_panel(&self.invoke_bytes(encode_panel(request)?)?)
    }
}

impl WasmBackend {
    fn invoke_bytes(&self, encoded: Vec<u8>) -> Result<Vec<u8>, BackendError> {
        let module = self.module()?;
        let engine = self.engine.clone();
        let (sender, receiver) = mpsc::sync_channel(1);
        std::thread::spawn(move || {
            let _ = sender.send(invoke_module(&engine, &module, &encoded));
        });
        receiver
            .recv_timeout(EXECUTION_TIMEOUT)
            .map_err(|_| BackendError::Timeout)?
    }
}

fn invoke_module(
    engine: &Engine,
    module: &Module,
    encoded: &[u8],
) -> Result<Vec<u8>, BackendError> {
    let limits = StoreLimitsBuilder::new()
        .memory_size(MEMORY_LIMIT)
        .memories(1)
        .build();
    let mut store = Store::new(engine, StoreData { limits });
    store.limiter(|data| &mut data.limits);
    store.set_fuel(FUEL_LIMIT).map_err(wasm_error)?;
    let instance = Instance::new(&mut store, module, &[]).map_err(wasm_error)?;
    let memory = instance
        .get_memory(&mut store, "memory")
        .ok_or_else(|| BackendError::Wasm("missing exported memory".into()))?;
    let alloc: TypedFunc<i32, i32> = instance
        .get_typed_func(&mut store, "sandtable_alloc")
        .map_err(wasm_error)?;
    let execute: TypedFunc<(i32, i32), i64> = instance
        .get_typed_func(&mut store, "sandtable_execute")
        .map_err(wasm_error)?;
    let dealloc: TypedFunc<(i32, i32), ()> = instance
        .get_typed_func(&mut store, "sandtable_dealloc")
        .map_err(wasm_error)?;
    let request_len = i32::try_from(encoded.len()).map_err(|_| BackendError::RequestTooLarge)?;
    let request_ptr = alloc.call(&mut store, request_len).map_err(wasm_error)?;
    memory
        .write(
            &mut store,
            usize::try_from(request_ptr).map_err(|_| invalid_pointer())?,
            &encoded,
        )
        .map_err(wasm_error)?;
    let packed = execute
        .call(&mut store, (request_ptr, request_len))
        .map_err(wasm_error);
    let _ = dealloc.call(&mut store, (request_ptr, request_len));
    let packed = packed? as u64;
    let response_ptr = (packed >> 32) as u32 as usize;
    let response_len = (packed & u32::MAX as u64) as usize;
    if response_len > MAX_PROTOCOL_BYTES {
        return Err(BackendError::ResponseTooLarge);
    }
    let end = response_ptr
        .checked_add(response_len)
        .ok_or_else(invalid_pointer)?;
    if end > memory.data_size(&store) {
        return Err(invalid_pointer());
    }
    let mut response = vec![0; response_len];
    memory
        .read(&store, response_ptr, &mut response)
        .map_err(wasm_error)?;
    let _ = dealloc.call(&mut store, (response_ptr as i32, response_len as i32));
    Ok(response)
}

fn wasm_error(error: impl std::fmt::Display) -> BackendError {
    BackendError::Wasm(error.to_string())
}
fn invalid_pointer() -> BackendError {
    BackendError::Wasm("guest returned an invalid memory range".into())
}
