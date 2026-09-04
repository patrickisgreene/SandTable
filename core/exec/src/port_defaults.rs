use snd_graph::{PortDefaults, PortDirection, Ports};

use super::{PlainValue, PortValues, RuntimeValue};

/// Fills every `Input` port not already present in `inputs` (i.e. nothing linked upstream
/// supplied it) with its own stored literal value out of `defaults` -- see `node::PortDefaults`'s
/// docs for why that lives outside the node's own reflected struct. Node authors never need to
/// special-case "was this port linked?" in their own `CpuExecute::execute` -- `exec::input`/etc.
/// see a value either way. A port with no stored default (never touched, or an asset/vector-typed
/// port that never gets one -- see `Type::is_literal`) is simply left absent, surfacing as the
/// same `ExecutionError::MissingInput` a truly unlinked, never-defaulted port always has.
pub fn fill_default_inputs(ports: &Ports, defaults: &PortDefaults, inputs: &mut PortValues) {
    for (name, port) in ports {
        if port.direction != PortDirection::Input || inputs.contains_key(name) {
            continue;
        }
        if let Some(value) = defaults.0.get(name)
            && let Some(plain) = PlainValue::from_raw_value(value)
        {
            inputs.insert(name.clone(), RuntimeValue::Cpu(plain));
        }
    }
}
