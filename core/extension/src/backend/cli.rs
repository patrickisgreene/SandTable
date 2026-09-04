use std::{
    io::{Read, Write},
    path::PathBuf,
    process::{Command, Stdio},
    thread,
    time::Instant,
};

use super::{
    BackendError, EXECUTION_TIMEOUT, ExtensionBackend, decode, decode_panel, encode, encode_panel,
};
use crate::{ExtensionRequest, MAX_PROTOCOL_BYTES, PanelEventOutput, PanelEventRequest};

pub struct CliBackend {
    executable: PathBuf,
}

impl CliBackend {
    pub fn new(executable: PathBuf) -> Self { Self { executable } }
}

impl ExtensionBackend for CliBackend {
    fn invoke(&self, request: &ExtensionRequest) -> Result<crate::ExtensionOutputs, BackendError> {
        decode(&self.invoke_bytes(encode(request)?)?)
    }

    fn invoke_panel(&self, request: &PanelEventRequest) -> Result<PanelEventOutput, BackendError> {
        decode_panel(&self.invoke_bytes(encode_panel(request)?)?)
    }
}

impl CliBackend {
    fn invoke_bytes(&self, encoded: Vec<u8>) -> Result<Vec<u8>, BackendError> {
        let mut child = Command::new(&self.executable)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|error| BackendError::Process(error.to_string()))?;
        let mut stdin = child
            .stdin
            .take()
            .ok_or_else(|| BackendError::Process("stdin was not piped".into()))?;
        let writer = thread::spawn(move || stdin.write_all(&encoded));
        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| BackendError::Process("stdout was not piped".into()))?;
        let stderr = child
            .stderr
            .take()
            .ok_or_else(|| BackendError::Process("stderr was not piped".into()))?;
        let out_reader = thread::spawn(move || read_limited(stdout));
        let err_reader = thread::spawn(move || read_limited(stderr));
        let started = Instant::now();
        let status = loop {
            match child
                .try_wait()
                .map_err(|error| BackendError::Process(error.to_string()))?
            {
                Some(status) => break status,
                None if started.elapsed() >= EXECUTION_TIMEOUT => {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err(BackendError::Timeout);
                },
                None => thread::sleep(std::time::Duration::from_millis(10)),
            }
        };
        writer
            .join()
            .map_err(|_| BackendError::Process("stdin writer panicked".into()))?
            .map_err(|error| BackendError::Process(error.to_string()))?;
        let stdout = out_reader
            .join()
            .map_err(|_| BackendError::Process("stdout reader panicked".into()))??;
        let stderr = err_reader
            .join()
            .map_err(|_| BackendError::Process("stderr reader panicked".into()))??;
        if !status.success() {
            return Err(BackendError::Process(format!(
                "exit status {status}: {}",
                String::from_utf8_lossy(&stderr)
            )));
        }
        Ok(stdout)
    }
}

fn read_limited(mut reader: impl Read) -> Result<Vec<u8>, BackendError> {
    let mut bytes = Vec::new();
    let mut chunk = [0_u8; 8192];
    let mut exceeded = false;
    loop {
        let count = reader
            .read(&mut chunk)
            .map_err(|error| BackendError::Process(error.to_string()))?;
        if count == 0 {
            break;
        }
        if bytes.len() < MAX_PROTOCOL_BYTES + 1 {
            let remaining = MAX_PROTOCOL_BYTES + 1 - bytes.len();
            bytes.extend_from_slice(&chunk[..count.min(remaining)]);
        }
        exceeded |= bytes.len() > MAX_PROTOCOL_BYTES;
    }
    if exceeded {
        Err(BackendError::ResponseTooLarge)
    } else {
        Ok(bytes)
    }
}
