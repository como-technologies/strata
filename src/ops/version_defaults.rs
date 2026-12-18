//! The read of the default values of the two versions of each pack whose version moves, for
//! `compare` and `verify`.

use crate::api::{Palette, PaletteApi};
use crate::diff::{Diff, Side, VersionDefaults};
use crate::error::Result;
use crate::reference::Ref;
use crate::term::progress::Progress;

/// Read the default values of the two versions of each pack of `d` whose version moves, and mark
/// each changed value that came with the new version: see [`VersionDefaults`].
///
/// `a` and `b` are the refs of the two sides of `d`. A record file connects to nothing, so the
/// read goes through the connection of a side that Palette answers: side B, else side A.
/// `connect` gives the [`Palette`] of that side. When each side is a record file, strata does not
/// connect, and each such pack gets [`VersionDefaults::NoConnection`]. Strata connects only when a
/// pack needs the default values.
///
/// # Errors
///
/// The error of `connect`, and each error of `GET /v1/packs/{uid}`, apart from 404.
pub fn read_version_defaults<A, F>(
    d: &mut Diff,
    a: &Ref,
    b: &Ref,
    connect: F,
    progress: &Progress,
) -> Result<()>
where
    A: PaletteApi,
    F: FnOnce(Side) -> Result<Palette<A>>,
{
    if !d.packs.iter().any(|p| p.version_uids().is_some()) {
        return Ok(());
    }
    let live = [(Side::B, b), (Side::A, a)]
        .into_iter()
        .find(|(_, r)| !r.is_record_file())
        .map(|(side, _)| side);
    let palette = live.map(connect).transpose()?;
    add_version_defaults(d, palette.as_ref(), progress)
}

/// Mark each changed value of `d` that came with the new version of its pack, from the default
/// values that `palette` gives. With no `palette`, each pack whose version moves gets
/// [`VersionDefaults::NoConnection`].
///
/// A pack version with no pack uid gives no default values, and strata sends no request for it.
///
/// # Errors
///
/// Each error of a read of a pack, apart from 404: see [`Palette::pack_values`].
pub(crate) fn add_version_defaults<A: PaletteApi>(
    d: &mut Diff,
    palette: Option<&Palette<A>>,
    progress: &Progress,
) -> Result<()> {
    for p in &mut d.packs {
        let Some((a, b)) = p.version_uids() else {
            continue;
        };
        let read = match palette {
            Some(palette) => {
                progress.note(&format!(
                    "reading the default values of the two versions of pack {}",
                    p.key
                ));
                let a = default_values(palette, &a)?;
                let b = default_values(palette, &b)?;
                p.values.mark_new_version(a.as_deref(), b.as_deref())
            }
            None => VersionDefaults::NoConnection,
        };
        p.values.version_defaults = Some(read);
    }
    Ok(())
}

/// The default values of the pack version `uid`: see [`Palette::pack_values`]. An empty `uid`
/// names no pack version, so it gives `None` with no request.
fn default_values<A: PaletteApi>(palette: &Palette<A>, uid: &str) -> Result<Option<String>> {
    if uid.is_empty() {
        return Ok(None);
    }
    palette.pack_values(uid)
}

#[cfg(test)]
mod tests;
