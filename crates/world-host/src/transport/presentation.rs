use super::*;
static NONCE: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
pub(super) fn next_nonce() -> Result<u64, String> {
    loop {
        let value = NONCE.load(Ordering::Relaxed);
        let next = value.checked_add(1).ok_or("Save ticket nonce exhausted")?;
        if NONCE
            .compare_exchange_weak(value, next, Ordering::Relaxed, Ordering::Relaxed)
            .is_ok()
        {
            return Ok(value);
        }
    }
}

/// One-use save anchor. Gameplay remains owned by the worker.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SaveTicket {
    pub nonce: u64,
    pub selection: WorldSelection,
    pub area_identity: u64,
    pub tick: u64,
    pub gameplay_digest: u64,
}
pub(crate) struct SaveBarrier {
    pub ticket: SaveTicket,
    pub store: SaveStore,
    pub frozen: crate::save::Snapshot,
    pub expires: Instant,
}
impl SaveBarrier {
    /// As `Host::save`: the quest monsters and the field monsters' pets leave
    /// first (no save holds one); `Host::recall_after_save` brings back those
    /// still called up.
    pub fn new(
        host: &mut Host,
        store: SaveStore,
        camera: Camera,
        nonce: u64,
    ) -> Result<Self, String> {
        host.authority.dismiss_quest_spawns()?;
        host.settle_departed_companions();
        let frozen = host
            .prepare_presentation_snapshot(&store, camera)
            .inspect_err(|_| host.recall_after_save())?;
        let ticket = SaveTicket {
            nonce,
            selection: frozen.world_selection()?,
            area_identity: frozen.area_identity,
            tick: frozen.clock.ticks(),
            gameplay_digest: crate::save::fingerprint(&frozen.encode()),
        };
        Ok(Self {
            ticket,
            store,
            frozen,
            expires: Instant::now() + Duration::from_secs(30),
        })
    }
    pub fn commit(
        self,
        host: &mut Host,
        ticket: SaveTicket,
        payload: Option<Vec<u8>>,
    ) -> Result<(), String> {
        if self.ticket != ticket || Instant::now() >= self.expires {
            return Err("Presentation save ticket is stale or mismatched".into());
        }
        host.commit_presentation_snapshot(&self.store, self.frozen, payload)
    }
}
pub struct PendingPresentationSave(pub(super) PendingReply);
impl PendingPresentationSave {
    pub fn poll(&mut self, client: &mut Client) -> Option<Result<SaveTicket, String>> {
        self.0.poll(client).map(|reply| {
            reply.and_then(|reply| {
                reply.outcome?;
                reply
                    .save_ticket
                    .ok_or("Host omitted prepared save ticket".into())
            })
        })
    }
}
impl Client {
    pub fn begin_presentation_save(
        &mut self,
        store: &SaveStore,
        camera: Camera,
    ) -> Result<PendingPresentationSave, String> {
        self.submit_storage(
            Operation::PreparePresentationSave(store.clone(), camera),
            "Prepare Save",
        )
        .map(PendingPresentationSave)
    }
    pub fn commit_presentation_save(
        &mut self,
        ticket: SaveTicket,
        payload: Option<Vec<u8>>,
    ) -> Result<PendingSave, String> {
        self.submit_save(Operation::CommitPresentationSave(ticket, payload))
    }
    pub fn abort_presentation_save(&mut self, ticket: SaveTicket) -> Result<(), String> {
        self.call(Operation::AbortPresentationSave(ticket))?
            .outcome
            .map(|_| ())
    }
}
