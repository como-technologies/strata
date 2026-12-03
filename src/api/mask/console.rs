//! The mask of the console address of a pack of virtual machines.
//!
//! The console of such a pack forwards to an address that one value of the pack holds. The address
//! names the console of one cluster. Its schema format is not `password`, so Palette serves it in
//! clear. Strata writes `********` over it in each record and in each saved answer: see
//! [`packs`](super::packs). A question to Palette sends the address of the cluster in place of the
//! mask: see [`console_address`].

use serde_yaml::Value as Yaml;

use super::{MASKED, field_text, mask_values, put_values};
use crate::closed_set::impl_texts;
use crate::error::Result;

/// The field under `charts.<pack>` of the values that holds the address that the console of a
/// pack of virtual machines forwards to. Palette reads it, and writes no mask over it.
const ADDRESS_FIELD: &str = "appConfig.clusterInfo.consoleBaseAddress";

/// A pack of virtual machines whose console Palette serves.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum ConsolePack {
    /// The pack of the orchestrator of virtual machines.
    Orchestrator,
    /// The older name of [`ConsolePack::Orchestrator`].
    Dashboard,
    /// The pack that moves virtual machines into Palette.
    Migration,
}

// the names of the packs, as Palette finds them
impl_texts!(pub(super) ConsolePack {
    Orchestrator => "virtual-machine-orchestrator",
    Dashboard => "spectro-vm-dashboard",
    Migration => "vm-migration-assistant",
});

impl ConsolePack {
    /// The field of the values that holds the console address, as a path of keys with dots:
    /// `charts.<pack>.appConfig.clusterInfo.consoleBaseAddress`.
    fn address_field(self) -> String {
        format!("charts.{}.{ADDRESS_FIELD}", self.as_str())
    }

    /// `values` with `********` over the console address of this pack. The rules of
    /// [`mask_values`] apply: an empty value and a value that holds a variable stay as they are.
    /// `what` names the values in the error.
    pub(super) fn mask(self, values: &str, what: &str) -> Result<String> {
        mask_values(values, &[self.address_field()], what)
    }
}

/// `values`, the values of the pack `pack` in a question to Palette, with the console address of
/// `held` in place of the mask of strata. `None` when the values hold no such mask.
///
/// At `validate/repave`, Palette saves the address that the console forwards to from the values
/// of the question. It saves the mask of strata as an address too. So a question sends no such
/// mask. `held` is the values of the pack as the cluster runs it, when it runs the pack. A cluster
/// that does not run the pack gives an empty address. Palette then makes the address as for a
/// pack with no address.
pub(super) fn console_address(
    pack: ConsolePack,
    values: &str,
    held: Option<&str>,
) -> Result<Option<String>> {
    let field = [pack.address_field()];
    if field_text(values, &field[0]).as_deref() != Some(MASKED) {
        return Ok(None);
    }
    let address = held
        .and_then(|h| field_text(h, &field[0]))
        .unwrap_or_default();
    put_values(
        values,
        &field,
        &address,
        |v: &Yaml| v.as_str() == Some(MASKED),
        "the values of a question to Palette",
    )
    .map(Some)
}
