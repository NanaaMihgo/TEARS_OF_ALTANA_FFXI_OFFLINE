//! Optional real named-task host bridge. Observer-only events keep their
//! explicitly limited legacy trace behavior; strict events cannot turn a
//! pending/unavailable provider into a ready-missing routine.
use super::*;
use std::sync::atomic::{AtomicU64, Ordering};
static NEXT_EPOCH: AtomicU64 = AtomicU64::new(1);
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NamedTaskScope {
    Actor,
    Area,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NamedTaskAction {
    Start,
    Stop,
    Query,
    LoadStart {
        file: u32,
        race: bool,
        load_only: bool,
    },
}
#[derive(Clone, Debug, PartialEq)]
pub struct NamedTaskRequest {
    pub epoch: u64,
    pub serial: u64,
    pub tick: f32,
    pub scope: NamedTaskScope,
    pub action: NamedTaskAction,
    pub source: u32,
    pub target: u32,
    pub name: [u8; 4],
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NamedTaskReply {
    Ready,
    ReadyMissing,
    Busy,
    Unavailable(String),
}
#[derive(Debug)]
struct Pending {
    request: NamedTaskRequest,
    waiter: Option<(usize, usize, usize)>,
    reply: Option<NamedTaskReply>,
    inflight: bool,
}
#[derive(Debug)]
pub(super) struct NamedTasks {
    epoch: u64,
    next: u64,
    pending: BTreeMap<u64, Pending>,
    queue: Vec<u64>,
}
impl NamedTasks {
    pub(super) fn finish(&mut self, normal: bool) {
        if normal {
            self.pending.retain(|_, p| p.waiter.is_none());
            self.queue.retain(|id| self.pending.contains_key(id));
        } else {
            self.pending.clear();
            self.queue.clear();
        }
    }

    pub(super) fn new() -> Result<Self, String> {
        let mut old = NEXT_EPOCH.load(Ordering::Relaxed);
        loop {
            let next = old.checked_add(1).ok_or("Named bridge epoch exhausted")?;
            match NEXT_EPOCH.compare_exchange_weak(old, next, Ordering::Relaxed, Ordering::Relaxed)
            {
                Ok(_) => {
                    return Ok(Self {
                        epoch: old,
                        next: 0,
                        pending: BTreeMap::new(),
                        queue: vec![],
                    })
                }
                Err(now) => old = now,
            }
        }
    }
}
impl Player {
    pub fn named_task_epoch(&self) -> Option<u64> {
        self.named_tasks.as_ref().map(|tasks| tasks.epoch)
    }
    pub fn named_tasks_strict(&self) -> bool {
        self.named_tasks.is_some()
    }
    pub fn pending_named_tasks(&self) -> usize {
        self.named_tasks
            .as_ref()
            .map_or(0, |tasks| tasks.pending.len())
    }
    /// A real host may discover a provider/rig failure after the VM's END.
    /// Record it independently of VM completion and retract undelivered work.
    pub fn refuse_named_tasks(&mut self, error: impl Into<String>) {
        self.named_task_failure = Some(error.into());
        if let Some(tasks) = &mut self.named_tasks {
            tasks.finish(false);
        }
        self.aborted = true;
        self.finish();
    }
    pub fn named_task_failure(&self) -> Option<&str> {
        self.named_task_failure.as_deref()
    }
    /// Selective draining lets the PC motion host and area-scene host retain
    /// distinct real provider registries, without stealing one another's tasks.
    pub fn take_named_tasks(
        &mut self,
        accept: impl Fn(&NamedTaskRequest) -> bool,
    ) -> Vec<NamedTaskRequest> {
        let Some(tasks) = &mut self.named_tasks else {
            return vec![];
        };
        tasks.pending.retain(|id, pending| {
            pending.waiter.is_none_or(|(r, s, ip)| {
                self.actors[r].threads[s].named_ticket == Some(*id)
                    && self.actors[r].threads[s].ip == ip
            })
        });
        let mut result = vec![];
        let mut queue = vec![];
        for id in std::mem::take(&mut tasks.queue) {
            let Some(p) = tasks.pending.get(&id) else {
                continue;
            };
            if p.waiter.is_some_and(|(r, s, ip)| {
                self.actors[r].threads[s].named_ticket != Some(id)
                    || self.actors[r].threads[s].ip != ip
            }) {
                tasks.pending.remove(&id);
                continue;
            }
            if accept(&p.request) {
                if p.inflight {
                    continue;
                }
                result.push(p.request.clone());
                tasks.pending.get_mut(&id).unwrap().inflight = true;
            } else {
                queue.push(id);
            }
        }
        tasks.queue = queue;
        result
    }
    pub fn reply_named_task(
        &mut self,
        request: &NamedTaskRequest,
        reply: NamedTaskReply,
    ) -> Result<(), String> {
        let tasks = self
            .named_tasks
            .as_mut()
            .ok_or("Named task bridge not bound")?;
        if request.epoch != tasks.epoch {
            return Err("Foreign named-task reply epoch".into());
        }
        let pending = tasks
            .pending
            .get_mut(&request.serial)
            .ok_or("Stale/duplicate named-task reply")?;
        if pending.request != *request || pending.reply.is_some() || !pending.inflight {
            return Err("Forged/duplicate named-task request identity".into());
        }
        if let Some((r, s, ip)) = pending.waiter {
            if self.actors[r].threads[s].named_ticket != Some(request.serial)
                || self.actors[r].threads[s].ip != ip
            {
                return Err("Named-task requesting thread was replaced".into());
            }
            pending.inflight = false;
            pending.reply = Some(reply);
        } else {
            if reply == NamedTaskReply::Busy {
                // Keep undispatched asynchronous work pending; a provider
                // which is not ready is not a successful missing lookup.
                pending.inflight = false;
                tasks.queue.push(request.serial);
                return Ok(());
            }
            if let NamedTaskReply::Unavailable(error) = reply {
                self.named_task_failure = Some(error);
                // A queued asynchronous start can be refused after VM END.
                // That is still a failed strict presentation, not a completed
                // scene whose error may later be overwritten by another reply.
                tasks.finish(false);
                self.aborted = true;
                self.abort();
            } else {
                tasks.pending.remove(&request.serial);
            }
        }
        Ok(())
    }
    pub(super) fn named_request(
        &mut self,
        waiter: Option<(usize, usize, usize)>,
        scope: NamedTaskScope,
        action: NamedTaskAction,
        source: u32,
        target: u32,
        name: [u8; 4],
    ) -> Option<NamedTaskReply> {
        if let Some((r, s, _)) = waiter {
            if let Some(id) = self.actors[r].threads[s].named_ticket {
                let tasks = self.named_tasks.as_mut()?;
                let pending = tasks.pending.get_mut(&id)?;
                let reply = pending.reply.take()?;
                tasks.pending.remove(&id);
                self.actors[r].threads[s].named_ticket = None;
                if let NamedTaskReply::Unavailable(error) = &reply {
                    self.named_task_failure = Some(error.clone());
                    self.abort();
                }
                return Some(reply);
            }
        }
        let tasks = self.named_tasks.as_mut()?;
        if tasks.pending.len() >= 4096 || tasks.next == u64::MAX {
            self.named_task_failure = Some("Named task queue exhausted".into());
            self.abort();
            return Some(NamedTaskReply::Unavailable(
                "Named task queue exhausted".into(),
            ));
        }
        tasks.next += 1;
        let serial = tasks.next;
        let request = NamedTaskRequest {
            epoch: tasks.epoch,
            serial,
            tick: self.clock,
            scope,
            action,
            source,
            target,
            name,
        };
        tasks.pending.insert(
            serial,
            Pending {
                request,
                waiter,
                reply: None,
                inflight: false,
            },
        );
        tasks.queue.push(serial);
        if let Some((r, s, _)) = waiter {
            self.actors[r].threads[s].named_ticket = Some(serial);
        }
        None
    }
}
