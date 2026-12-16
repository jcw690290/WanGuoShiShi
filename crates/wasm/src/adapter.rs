use crate::{
    engine::{self, Budget},
    json,
    policy::*,
};
use anyhow::{Result, bail, ensure};
use serde::Deserialize;
use serde_json::Value;
use wgss_kernel_api::*;

pub struct Guest {
    pub meta: Manifest,
    pub code: wasmi::Module,
    pub resources: std::collections::BTreeMap<String, Value>,
    pub budget: Budget,
    pub identity: Value,
    pub config: Value,
    pub state: Value,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Emission {
    name: String,
    schema: u32,
    payload: Value,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Change {
    status: String,
    next_state: Value,
    result: Value,
    events: Vec<Emission>,
    notes: Vec<String>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Read {
    status: String,
    result: Value,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ErrorReply {
    status: String,
    reason: String,
}

fn fault(e: impl ToString) -> Failure {
    Failure::Fault(e.to_string())
}
fn reason(e: Failure) -> String {
    match e {
        Failure::Fault(r) | Failure::Rejected(r) => r,
    }
}

impl Guest {
    fn request(
        &self,
        op: &str,
        state: &Value,
        msg: Option<&Message>,
        event: Option<&Event>,
        ctx: Option<&mut dyn Context>,
    ) -> Call {
        let step = ctx.as_ref().map(|c| c.step().to_string());
        let event = event.map(|e| json!({"seq":e.seq.to_string(),"message":e.message}));
        let config = if op == "validate_event" {
            &Value::Null
        } else {
            &self.config
        };
        let mut request = json!({"abi":1,"module_id":self.meta.id,"op":op,"config":config,"state":state,"message":msg,"step":step,"event":event});
        if let Some(resources) = self.resources.get(op) {
            request["resources"] = resources.clone();
        }
        if op == "query"
            && let Some(extra) = self.resources.get(&format!("query:{}", msg.unwrap().name))
        {
            for (key, value) in extra.as_object().unwrap() {
                request["resources"][key] = value.clone();
            }
        }
        let input = json::encode(&request, WIRE).map_err(fault)?;
        let bytes = engine::execute(&self.code, &self.budget, &input, ctx).map_err(fault)?;
        let reply = json::parse(&bytes).map_err(fault)?;
        if !reply.is_object() {
            return Err(fault("expected response object"));
        }
        if reply["status"] == "applied" {
            return Ok(reply);
        }
        let e: ErrorReply = serde_json::from_value(reply).map_err(fault)?;
        if e.reason.is_empty() || e.reason.len() > REASON {
            return Err(fault("invalid reason"));
        }
        match e.status.as_str() {
            "rejected" if matches!(op, "command" | "query") => Err(Failure::Rejected(e.reason)),
            "fault" => Err(fault(e.reason)),
            _ => Err(fault("invalid status")),
        }
    }
    fn read(&self, op: &str, state: &Value, msg: Option<&Message>) -> Call {
        let reply = self.request(op, state, msg, None, None)?;
        let r: Read = serde_json::from_value(reply).map_err(fault)?;
        if r.status != "applied" || (op != "query" && !r.result.is_null()) {
            return Err(fault("invalid read response"));
        }
        Ok(r.result)
    }
    fn check_state(&self, state: &Value) -> Result<(), String> {
        json::encode(state, STATE).map_err(|e| e.to_string())?;
        self.read("validate_state", state, None)
            .map(|_| ())
            .map_err(reason)
    }
    fn change(
        &mut self,
        op: &str,
        msg: Option<&Message>,
        event: Option<&Event>,
        ctx: &mut dyn Context,
    ) -> Call {
        let reply = self.request(op, &self.state, msg, event, Some(ctx))?;
        if !reply["events"]
            .as_array()
            .is_some_and(|a| a.iter().all(Value::is_object))
        {
            return Err(fault("expected event objects"));
        }
        let r: Change = serde_json::from_value(reply).map_err(fault)?;
        self.check_output(op, &r).map_err(fault)?;
        self.check_state(&r.next_state).map_err(Failure::Fault)?;
        for e in r.events {
            ctx.publish(&e.name, e.schema, e.payload)
                .map_err(Failure::Fault)?
        }
        for n in r.notes {
            ctx.note(n)
        }
        self.state = r.next_state;
        Ok(r.result)
    }
    fn check_output(&self, op: &str, r: &Change) -> Result<()> {
        ensure!(
            r.status == "applied" && (op == "command" || r.result.is_null()),
            "invalid write result"
        );
        ensure!(
            r.events.len() <= EFFECTS
                && r.notes.len() <= NOTES
                && r.notes.iter().all(|n| n.len() <= REASON),
            "effect limit"
        );
        for e in &r.events {
            ensure!(
                self.meta.publishes.contains(&(e.name.clone(), e.schema)),
                "undeclared event"
            );
            json::encode(&e.payload, PAYLOAD)?;
        }
        Ok(())
    }
}

pub fn unpack<'a>(identity: &Value, envelope: &'a Value) -> Result<&'a Value> {
    let mut actual = envelope.clone();
    let Some(obj) = actual.as_object_mut() else {
        bail!("invalid adapter envelope")
    };
    ensure!(
        obj.remove("state").is_some() && actual == *identity,
        "Wasm content identity or policy mismatch"
    );
    Ok(&envelope["state"])
}
impl Module for Guest {
    fn manifest(&self) -> Manifest {
        self.meta.clone()
    }
    fn init(&mut self, config: &Value, ctx: &mut dyn Context) -> Result<(), String> {
        json::encode(config, CONFIG).map_err(|e| e.to_string())?;
        self.config = config.clone();
        self.change("init", None, None, ctx)
            .map(|_| ())
            .map_err(reason)
    }
    fn command(&mut self, m: &Message, c: &mut dyn Context) -> Call {
        self.change("command", Some(m), None, c)
    }
    fn query(&self, m: &Message) -> Call {
        self.read("query", &self.state, Some(m))
    }
    fn validate_event(&self, m: &Message) -> Result<(), String> {
        json::encode(&m.payload, PAYLOAD).map_err(|e| e.to_string())?;
        self.read("validate_event", &Value::Null, Some(m))
            .map(|_| ())
            .map_err(reason)
    }
    fn on_event(&mut self, e: &Event, c: &mut dyn Context) -> Result<(), String> {
        self.change("on_event", None, Some(e), c)
            .map(|_| ())
            .map_err(reason)
    }
    fn on_step(&mut self, c: &mut dyn Context) -> Result<(), String> {
        self.change("on_step", None, None, c)
            .map(|_| ())
            .map_err(reason)
    }
    fn export(&self) -> Result<Value, String> {
        let mut v = self.identity.clone();
        v["state"] = self.state.clone();
        Ok(v)
    }
    fn restore(&mut self, v: Value) -> Result<(), String> {
        let state = unpack(&self.identity, &v).map_err(|e| e.to_string())?;
        self.check_state(state)?;
        self.state = state.clone();
        Ok(())
    }
}

// A data-only dependency participates in version and snapshot locking without
// a VM, callbacks, or mutable simulation state.
pub struct Data {
    pub meta: Manifest,
    pub identity: Value,
}
impl Module for Data {
    fn manifest(&self) -> Manifest {
        self.meta.clone()
    }
    fn init(&mut self, config: &Value, _: &mut dyn Context) -> Result<(), String> {
        if *config != serde_json::json!({}) {
            return Err("data package expects empty configuration".into());
        }
        Ok(())
    }
    fn export(&self) -> Result<Value, String> {
        let mut value = self.identity.clone();
        value["state"] = Value::Null;
        Ok(value)
    }
    fn restore(&mut self, value: Value) -> Result<(), String> {
        if self.export()? != value {
            return Err("invalid data package snapshot".into());
        }
        Ok(())
    }
}
