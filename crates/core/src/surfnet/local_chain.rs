//! Surfpool's normal chain policy over the local VM: the clock, blockhash queue, slot hashes,
//! epoch schedule and housekeeping that a normal surfnet's block production, time travel,
//! datasource alignment and reset apply to LiteSVM. Surfpool decides what and when from its own
//! chain state (chain tip, genesis slot, epoch info); the local backend holds the VM. This is the
//! only module with mutable implementation access to the local backend (`Backend::local_mut`);
//! on a historical fork every operation here is refused with a typed error.
//! It owns no store, index or event: those stay in `SurfnetSvm`'s workflows.

use agave_feature_set::FeatureSet;
use solana_clock::{Clock, Slot};
use solana_epoch_schedule::EpochSchedule;
use solana_pubkey::Pubkey;
use solana_slot_hashes::MAX_ENTRIES as MAX_SLOT_HASHES_ENTRIES;
use solana_sysvar::{last_restart_slot::LastRestartSlot, slot_history::SlotHistory};

use super::{
    BlockIdentifier, GeyserEvent,
    backend::LocalBackend,
    svm::{MAX_RECENT_BLOCKHASHES_STANDARD, SurfnetSvm},
};
use crate::{
    error::{SurfpoolError, SurfpoolResult},
    helpers::time_travel::clock_for_slot,
    types::{GeyserAccountUpdate, SyntheticBlockhash},
};

impl SurfnetSvm {
    /// The local VM this policy acts on. A historical fork refuses it: its clock, blockhashes and
    /// sysvars move only inside SVM Replay.
    pub(super) fn local_vm(&mut self) -> SurfpoolResult<&mut LocalBackend> {
        self.inner.local_mut().ok_or_else(|| {
            SurfpoolError::historical(
                "UNSUPPORTED_IN_HISTORICAL_MODE",
                "normal chain policy on a historical fork: its clock, blockhashes and sysvars move only inside SVM Replay",
                None,
            )
        })
    }

    /// Records a closed local slot before Geyser receives the block's metadata.
    pub(super) fn record_local_slot_history(&mut self, slot: Slot) -> SurfpoolResult<()> {
        let vm = self.local_vm()?;
        let mut history = vm.get_sysvar::<SlotHistory>();
        history.add(slot);
        vm.set_sysvar(&history);
        Ok(())
    }

    /// Streams local sysvar images without reading or mutating a historical fork.
    pub(super) fn stream_local_sysvars(
        &mut self,
        slot: Slot,
        sysvars: [Pubkey; 2],
    ) -> SurfpoolResult<()> {
        for pubkey in sysvars {
            let Some(account) = self.local_vm()?.get_account_no_db(&pubkey) else {
                continue;
            };
            let write_version = self.increment_write_version();
            self.geyser_events_tx
                .send(GeyserEvent::UpdateAccount(
                    GeyserAccountUpdate::block_update(pubkey, account, slot, write_version),
                ))
                .ok();
        }
        Ok(())
    }

    /// The local VM's own settings (its log limit), from the surfnet's configuration.
    pub(super) fn configure_local_vm(
        &mut self,
        log_bytes_limit: Option<usize>,
    ) -> SurfpoolResult<()> {
        self.local_vm()?.set_log_bytes_limit(log_bytes_limit);
        Ok(())
    }

    /// The surfnet's epoch schedule (its own, or the datasource's) applied to the local VM.
    pub(crate) fn apply_local_epoch_schedule(
        &mut self,
        epoch_schedule: &EpochSchedule,
    ) -> SurfpoolResult<()> {
        self.local_vm()?.set_sysvar(epoch_schedule);
        Ok(())
    }

    /// The clock Surfpool's block production or time travel moved to, applied to the local VM.
    pub(crate) fn apply_local_clock(&mut self, clock: &Clock) -> SurfpoolResult<()> {
        self.local_vm()?.set_sysvar(clock);
        Ok(())
    }

    /// Clears the local VM's account cache, keeping the database and the chain's sysvars.
    pub(super) fn collect_local_garbage(&mut self) -> SurfpoolResult<()> {
        let feature_set: FeatureSet = self.feature_set.clone();
        self.local_vm()?.garbage_collect(feature_set);
        Ok(())
    }

    /// The local VM's LastRestartSlot (the datasource's, once aligned).
    pub(crate) fn local_last_restart_slot(&mut self) -> SurfpoolResult<LastRestartSlot> {
        Ok(self.local_vm()?.get_sysvar::<LastRestartSlot>())
    }

    /// Applies a LastRestartSlot (the datasource's, or one kept across a reset) to the local VM.
    pub(crate) fn apply_local_last_restart_slot(
        &mut self,
        last_restart_slot: &LastRestartSlot,
    ) -> SurfpoolResult<()> {
        self.local_vm()?.set_sysvar(last_restart_slot);
        Ok(())
    }
}
