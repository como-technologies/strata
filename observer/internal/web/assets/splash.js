"use strict";
/* The splash of each place that has nothing to show, and of each state that the page tells. The head of app.js gives the
   order of the scripts. */

/* ---- The splash ----
   One component draws each place that has nothing to show, and each state that the page tells: splash(tone, title,
   body, extra, size). The headline can have some fun, and the body states the fact in plain words. It gives the next
   step when one exists. It never reads calmer than the check allows: calmOk() is the one gate of a calm tone. A
   finding always shows its data and never a splash, and a lost or stale page that holds findings stays a bar over them. */

// mark draws the mark of the logo. The tone is a class, and app.css sets the fill and the animation of each slab.
const mark = (tone, px) => h`<svg class="slabs tone-${tone}" viewBox="0 0 100 100" width="${px}" height="${px}" aria-hidden="true">${SLABS.map((d, i) => h`<path class="s s${i}" d="${d}"/>`)}</svg>`;

function splash(tone, title, body, extra = "", size = SIZE.PAGE) {
  return h`<div class="splash ${size} tone-${tone}">${mark(tone, size === SIZE.PAGE ? 112 : 72)}<h3>${title}</h3><p>${body}</p>${extra}</div>`;
}

// inline draws a small mark and one line, for a table or a list that has no row.
const inline = (tone, text, extra = "") => h`<div class="inl tone-${tone}">${mark(tone, 26)}<span>${text}</span>${extra}</div>`;
// cmd draws a command with a button that copies it.
const cmd = text => h`<div class="cmd"><code>${text}</code><button type="button" class="copy" data-copy="${text}">Copy</button></div>`;
// facts draws the values under a splash. A value with the class ok is a good one.
const facts = list => h`<div class="facts">${list.map(([value, label, cls]) => h`<div><b class="${cls || ""}">${value}</b><span>${label}</span></div>`)}</div>`;
// next draws the next step, with a command or a button after it.
const next = (words, rest = "") => h`<div class="next"><b>Next</b> ${words}</div>${rest}`;
const tryButton = what => h`<div class="actions"><button type="button" class="btn" data-retry="${what}">Try now</button></div>`;

// limits lists why a check does not speak for the whole cluster. A reason is a page that is lost or stale, a read that
// failed, or a cause in Not checked. A finding shows its own rows.
function limits() {
  const c = D.cluster, n = c.counts, out = [];
  if (c.page === PAGE.LOST) out.push("Palette is out of reach, so the counts are from the last good check.");
  if (c.page === PAGE.STALE) out.push("Checks stopped, so the counts are from the last good check.");
  if (c.page === PAGE.OK && c.content.failedRuns > 0) out.push(`The last ${c.content.failedRuns} content ${plural(c.content.failedRuns, "check", "checks")} failed.`);
  if (c.versions.failedRuns > 0) out.push(`The last ${c.versions.failedRuns} ${plural(c.versions.failedRuns, "read", "reads")} of the versions failed.`);
  if (D.images.error) out.push(`The last read of the pods failed: ${podsErrorWords(D.images.error)}.`);
  if (n.notChecked > 0) out.push(`${n.notChecked} ${plural(n.notChecked, "cause", "causes")} in Not checked limit what a check says.`);
  return out;
}

// trusted says that the checks can speak: the page holds data, it is not lost or stale, and it reaches the observer.
const trusted = () => hasChecks() && D.cluster.page === PAGE.OK && !S.offline;
// calmOk says that a calm tone is true. A calm tone needs a good check. The page holds data, and it is not lost, stale, or offline.
// No finding is open, no read failed, and no cause is in Not checked. Words that speak of versions need a read of the versions too:
// calmOk(true). Each calm word asks this, and no other test.
const calmOk = (aboutVersions = false) => trusted() && D.cluster.counts.findings === 0 && D.findings.length === 0 && limits().length === 0 && (!aboutVersions || !!D.cluster.versions.readAt);
// settledTone gives the tone of a place that has nothing to show: calm when the check allows it, amber for a limit, else the outline.
const settledTone = () => calmOk() ? TONE.CALM : limits().length ? TONE.WARN : TONE.OFF;

// failedChecks tells the failed content checks and their error, for a splash of a page that never had a good check.
function failedChecks() {
  const k = D.cluster.content;
  if (!k.failedRuns) return "";
  return h`The last ${k.failedRuns} ${plural(k.failedRuns, "check", "checks")} failed${k.lastError ? h`: <b>${errorWords(k.lastError)}.</b>` : "."} `;
}

// lostNext gives the next step for the error that lost the page.
function lostNext(err) {
  if (err && err.kind === "api" && wasRefused(err.status)) return h`Check the key in the Secret <span class="m">strata-observer-key</span>, then read the log.`;
  return "Check that the observer can reach Palette, then read the log.";
}

// firstSeenCommand gives the command that records what the profiles of this cluster hold now. A cluster with no uid gets a placeholder.
const firstSeenCommand = () => `scripts/ci/observer-records.sh --first-seen ${D.cluster.cluster.uid ? shq(D.cluster.cluster.uid) : "<cluster uid>"} | kubectl apply --server-side -f -`;

// stateSplash gives the splash for a page that holds nothing to show yet, or null when the page holds data. A page that is
// lost or stale after a good check is not here: it keeps its data under a bar.
function stateSplash() {
  if (hasChecks()) return null;
  const c = D.cluster;
  switch (c.page) {
    case PAGE.NO_RECORDS:
      return splash(TONE.OFF, "Nothing to compare against yet", "A record is the copy of a profile that the observer checks against. Start with what the cluster runs now, and let your pipeline approve records later.",
        h`<p class="sub"><b>Start now.</b> An install with the chart runs a job that records what each profile of this cluster holds now. Its log says what it did.</p>${cmd(SEED_LOG_COMMAND)}<p class="sub">With no chart, this command records the same. No pipeline approved that content.</p>${cmd(firstSeenCommand())}<p class="sub"><b>From your pipeline.</b> Publish the records that a review approved.</p>${cmd(RECORDS_COMMAND)}`);
    case PAGE.LOST:
      return splash(TONE.LOST, "We lost the signal from Palette", h`${failedChecks()}${noGoodCheck()}, and no finding clears until a check proves it.${keptWords()}`,
        next(lostNext(c.content.lastError), cmd(LOG_COMMAND)));
    case PAGE.STALE:
      return splash(TONE.WARN, "Checks stopped before one ended well", h`${failedChecks()}The content check runs every ${c.content.every}. ${noGoodCheck()}, so this page has nothing to show yet.${keptWords()}`,
        next("Read the log.", cmd(LOG_COMMAND)));
    default:
      return splash(TONE.BUILD, "Reading the layers", "The first check is running, and this page fills in when it ends. The observer reads each record, then asks Palette for the same version.");
  }
}

// withChecks gives the view of a screen that reads the checks. A page with nothing read shows the splash of its state, else the body.
// A screen that names the findings gives held: a page with nothing read but the findings of the state shows them under its bar.
function withChecks(nav, crumb, build, held) {
  const kept = !!held && heldOnly();
  return {nav, crumbs: crumb, body: h`${alertBars(kept)}${kept ? held() : stateSplash() || build()}`};
}

// noFindings is the splash of an empty list of findings. It reads calm only when the check allows it.
function noFindings() {
  const c = D.cluster, n = c.counts, when = `${ago(c.content.checkedAt)} ago`, lim = limits();
  if (calmOk()) {
    return splash(TONE.CALM, `All quiet on ${clusterName()}`, h`Nothing needs attention. <b>${n.packsInFull} of ${n.packs} packs</b> were checked in full, ${when}.`,
      facts(inOrder({
        findings: [n.profiles, plural(n.profiles, "profile matches its record", "profiles match their records")],
        newer: [c.versions.readAt ? n.newer : "-", plural(c.versions.readAt ? n.newer : 0, "newer version", "newer versions")],
        notchecked: [n.notChecked, "not checked"],
      })), SIZE.CARD);
  }
  const more = n.notChecked > 0 ? next(h`<a href="${link("notchecked")}">Read the causes in Not checked.</a>`) : "";
  return splash(settledTone(), "No finding", `${n.packsInFull} of ${n.packs} packs were checked in full, ${when}. ${lim.join(" ")}`, more, SIZE.CARD);
}

// noNewer is the splash of an empty list of newer versions. It says that each pack is current only for a read that ended well.
function noNewer(size) {
  const v = D.cluster.versions;
  if (!v.readAt) {
    if (v.failedRuns > 0) return splash(TONE.WARN, "No version was read yet", `The last ${v.failedRuns} ${plural(v.failedRuns, "read", "reads")} of the versions failed${v.lastError ? `: ${errorWords(v.lastError)}` : ""}.`, "", size);
    return splash(TONE.BUILD, "Reading the registries", "The first read of the versions has not ended. This page lists a newer version when it does.", "", size);
  }
  const read = `Read ${ago(v.readAt)} ago, every ${v.every}.`;
  if (calmOk(true)) return splash(TONE.CALM, "Nothing newer to dig up", `Every pack is current. The registries list nothing newer than what you pin. ${read}`, "", size);
  const lim = limits();
  return splash(settledTone(), "No newer version is listed", `${trusted() && !lim.length ? "Every pack is current." : "No newer version is listed for what was read."} ${read} ${lim.join(" ")}`, "", size);
}

// noCauses is the splash of an empty list of causes in Not checked.
function noCauses() {
  const more = h`<div class="next"><button type="button" class="lnk" data-jump="coverage">What a check does not cover</button></div>`;
  if (calmOk()) {
    return splash(TONE.CALM, "Every layer was read", "Each pack was checked in full. Strata read each record, and each answer came back. A check still does not cover the items below.", more, SIZE.CARD);
  }
  return splash(settledTone(), "Every pack was checked in full", `Each pack was checked in full. ${limits().join(" ")} A check still does not cover the items below.`, more, SIZE.CARD);
}

// offlineSplash is the screen of a page that cannot reach the observer and holds no data yet, as after a port-forward that ended. With
// data on the page, the same fault is a bar over that data.
const offlineSplash = () => splash(TONE.LOST, "This page lost its line to the observer",
  `The port-forward may have ended, or the pod may have restarted. This page asks again ${REFRESH_WORDS}.`,
  h`${cmd(portForwardCommand())}${tryButton("page")}`);

// missingSplash is the screen of a page that the data does not hold. w gives the title, the name, the reason, and the way back.
const missingSplash = w => splash(TONE.OFF, w.title, h`<span class="m">${w.name}</span> ${w.why}`, h`<div class="actions"><a class="btn" href="${w.home[0]}">${w.home[1]}</a></div>`);
