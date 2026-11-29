//! Versioned canonical operation encoding for identity, not authentication.
//! Integer and float bit patterns are little endian; options and variants have
//! explicit tags. Sorted BTreeMap entries preserve retained field identities.
use super::{Actor, Endpoint, Operation, OperationKind, PrimaryResult, Value};
use crate::action_effects::holds::ActorHandle;
const MAGIC: &[u8; 8] = b"ACTOPS01";
const MAX_BYTES: usize = 16 * 1024 * 1024;
const MAX_OPS: usize = 16384;
struct Writer(Vec<u8>);
impl Writer {
    fn byte(&mut self, v: u8) {
        self.0.push(v);
    }
    fn u16(&mut self, v: u16) {
        self.0.extend(v.to_le_bytes());
    }
    fn u32(&mut self, v: u32) {
        self.0.extend(v.to_le_bytes());
    }
    fn u64(&mut self, v: u64) {
        self.0.extend(v.to_le_bytes());
    }
    fn boolean(&mut self, v: bool) {
        self.byte(u8::from(v));
    }
    fn float(&mut self, v: f32) -> Result<(), String> {
        if !v.is_finite() {
            return Err("nonfinite operation value".into());
        }
        self.u32(v.to_bits());
        Ok(())
    }
    fn life(&mut self, life: Option<ActorHandle>) {
        match life {
            None => self.byte(0),
            Some(v) => {
                self.byte(1);
                self.u32(v.entity);
                self.u64(v.generation);
            }
        }
    }
    fn endpoint(&mut self, endpoint: Endpoint) {
        match endpoint {
            Endpoint::Actor(life) => {
                self.byte(0);
                self.life(life);
            }
            Endpoint::Proxy { serial, actual } => {
                self.byte(1);
                self.u32(serial);
                self.life(actual);
            }
        }
    }
    fn value(&mut self, value: Value) -> Result<(), String> {
        match value {
            Value::Signed(v) => {
                self.byte(0);
                self.u32(v as u32);
            }
            Value::Unsigned(v) => {
                self.byte(1);
                self.u32(v);
            }
            Value::Float(v) => {
                self.byte(2);
                self.float(v)?;
            }
        }
        Ok(())
    }
    fn actor(&mut self, actor: &Actor) -> Result<(), String> {
        self.u32(actor.entity);
        for value in actor.predicates {
            match value {
                None => self.byte(0),
                Some(v) => {
                    self.byte(1);
                    self.value(v)?;
                }
            }
        }
        self.life(actor.state);
        match &actor.invocation {
            None => self.byte(0),
            Some(inv) => {
                if inv.resources.len() > 64 {
                    return Err("operation invocation resources exceed bound".into());
                }
                self.byte(1);
                self.byte(inv.resources.len() as u8);
                for &resource in &inv.resources {
                    self.u16(resource);
                }
                match inv.ranged_class {
                    None => self.byte(0),
                    Some(v) => {
                        self.byte(1);
                        self.byte(v as u8);
                    }
                }
                match inv.selection_suppressed {
                    None => self.byte(0),
                    Some(v) => {
                        self.byte(1);
                        self.boolean(v);
                    }
                }
            }
        }
        match actor.reaction {
            None => self.byte(0),
            Some(v) => {
                self.byte(1);
                self.boolean(v.state_backed);
                self.boolean(v.suppressed);
                self.boolean(v.excluded);
                self.boolean(v.alternate);
            }
        }
        Ok(())
    }
    fn primary(&mut self, p: &PrimaryResult) -> Result<(), String> {
        if p.variables.len() > 64 {
            return Err("operation retained values exceed bound".into());
        }
        self.u16(p.at);
        self.u16(p.task);
        self.u16(p.context);
        self.byte(p.record);
        self.u16(p.previous_ordinal);
        self.u16(p.next_ordinal);
        self.u32(p.category);
        for value in p.header {
            self.u32(value);
        }
        self.actor(&p.source)?;
        match &p.recipient {
            None => self.byte(0),
            Some(actor) => {
                self.byte(1);
                self.actor(actor)?;
            }
        }
        self.byte(p.variables.len() as u8);
        for (&key, &value) in &p.variables {
            self.u32(key);
            self.value(value)?;
        }
        Ok(())
    }
    fn operation(&mut self, op: &Operation) -> Result<(), String> {
        if op.task >= 1024
            || !op.scheduler_speed.is_finite()
            || !(0. ..=16.).contains(&op.scheduler_speed)
        {
            return Err("invalid operation scope or speed".into());
        }
        self.u16(op.at);
        self.u16(op.task);
        self.endpoint(op.source);
        self.endpoint(op.target);
        self.float(op.scheduler_speed)?;
        match &op.kind {
            OperationKind::Begin {
                parent,
                opcode,
                program,
            } => {
                self.byte(0);
                match parent {
                    None => self.byte(0),
                    Some(p) => {
                        self.byte(1);
                        self.u16(*p);
                    }
                }
                self.byte(*opcode);
                self.u16(*program);
            }
            OperationKind::Command(i) => {
                if i.args.len() > 30 || i.issue.as_ref().is_some_and(|s| s.len() > 512) {
                    return Err("operation command exceeds bound".into());
                }
                self.byte(1);
                self.byte(i.opcode);
                self.u16(i.delay as u16);
                self.u16(i.duration);
                self.byte(i.args.len() as u8);
                for &arg in &i.args {
                    self.u32(arg);
                }
                match i.link {
                    None => self.byte(0),
                    Some(link) => {
                        self.byte(1);
                        self.u32(link);
                    }
                }
                match &i.issue {
                    None => self.byte(0),
                    Some(issue) => {
                        self.byte(1);
                        self.u16(issue.len() as u16);
                        self.0.extend(issue.as_bytes());
                    }
                }
            }
            // Mode1 captures keep their original encoding (existing identities
            // stay stable); mode0 captures use their own tag.
            OperationKind::Captured {
                serial,
                source,
                follow,
            } => {
                self.byte(if *follow { 2 } else { 8 });
                self.u32(*serial);
                self.boolean(*source);
            }
            OperationKind::RestoredTarget => self.byte(3),
            OperationKind::RestoredSource => self.byte(4),
            OperationKind::PrimaryResult(p) => {
                self.byte(5);
                self.primary(p)?;
            }
            OperationKind::End => self.byte(6),
            OperationKind::Abort => self.byte(7),
        }
        if self.0.len() > MAX_BYTES {
            return Err("canonical operations exceed aggregate bound".into());
        }
        Ok(())
    }
}
/// Stable v1 bytes for a bounded ordered operation graph.
pub fn encode(operations: &[Operation]) -> Result<Vec<u8>, String> {
    if operations.len() > MAX_OPS {
        return Err("canonical operation count exceeds bound".into());
    }
    let mut writer = Writer(Vec::new());
    writer.0.extend(MAGIC);
    writer.u32(operations.len() as u32);
    for operation in operations {
        writer.operation(operation)?;
    }
    Ok(writer.0)
}
/// SHA-256 identity of canonical operation bytes; consistency, not trust.
pub fn identity(operations: &[Operation]) -> Result<[u8; 32], String> {
    Ok(crate::external_decode::sha256(&encode(operations)?))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::action_effects::scheduler::{Instruction, Invocation, ReactionActor};
    use std::collections::BTreeMap;
    fn fixture() -> Vec<Operation> {
        let life = Some(ActorHandle {
            entity: 7,
            generation: 42,
        });
        let actor = Actor {
            entity: 7,
            predicates: [Some(Value::Float(-0.)), None, None, None, None],
            state: life,
            invocation: Some(Invocation {
                resources: vec![2, 3],
                ranged_class: Some(-1),
                selection_suppressed: Some(false),
            }),
            reaction: Some(ReactionActor {
                state_backed: true,
                suppressed: false,
                excluded: false,
                alternate: true,
            }),
        };
        let primary = PrimaryResult {
            at: 1,
            task: 2,
            context: 0,
            record: 0,
            previous_ordinal: 0,
            next_ordinal: 1,
            category: 4,
            header: [1, 2, 3, 4],
            source: actor.clone(),
            recipient: Some(actor),
            variables: BTreeMap::from([(0x2d, Value::Signed(-1)), (0x2e, Value::Unsigned(0))]),
        };
        let op = |kind| Operation {
            at: 1,
            task: 2,
            source: Endpoint::Actor(life),
            target: Endpoint::Proxy {
                serial: 5,
                actual: life,
            },
            scheduler_speed: 1.,
            kind,
        };
        vec![
            op(OperationKind::Begin {
                parent: Some(1),
                opcode: 3,
                program: 2,
            }),
            op(OperationKind::Command(Instruction {
                opcode: 2,
                delay: 0,
                duration: 10,
                args: vec![1, 2],
                link: Some(3),
                issue: None,
            })),
            op(OperationKind::Captured {
                serial: 5,
                source: false,
                follow: true,
            }),
            op(OperationKind::RestoredTarget),
            op(OperationKind::RestoredSource),
            op(OperationKind::PrimaryResult(primary)),
            op(OperationKind::End),
            op(OperationKind::Abort),
        ]
    }
    #[test]
    fn canonical_operation_identity_distinguishes_order_options_and_float_bits() {
        let values = fixture();
        let bytes = encode(&values).unwrap();
        assert_eq!(&bytes[..8], MAGIC);
        let id = identity(&values).unwrap();
        assert_eq!(identity(&values).unwrap(), id);
        let mut changed = values.clone();
        changed.swap(0, 1);
        assert_ne!(identity(&changed).unwrap(), id);
        let mut changed = values.clone();
        changed[0].source = Endpoint::Actor(None);
        assert_ne!(identity(&changed).unwrap(), id);
        let mut changed = values.clone();
        changed[0].scheduler_speed = -0.;
        assert_ne!(identity(&changed).unwrap(), id);
        let mut changed = values.clone();
        if let OperationKind::PrimaryResult(p) = &mut changed[5].kind {
            p.variables.remove(&0x2e);
        }
        assert_ne!(identity(&changed).unwrap(), id);
        let mut changed = values.clone();
        if let OperationKind::Command(i) = &mut changed[1].kind {
            i.issue = Some(String::new());
        }
        assert_ne!(identity(&changed).unwrap(), id);
        let mut changed = values;
        changed[0].scheduler_speed = f32::NAN;
        assert!(encode(&changed).is_err());
    }
    #[test]
    fn canonical_operation_bounds_are_enforced() {
        let values = fixture();
        assert!(encode(&vec![values[0].clone(); MAX_OPS + 1]).is_err());
        let mut invalid = values;
        if let OperationKind::Command(i) = &mut invalid[1].kind {
            i.args = vec![0; 31];
        }
        assert!(encode(&invalid).is_err());
    }
}
