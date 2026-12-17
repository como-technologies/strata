"use strict";
/* The dashboard of the observer. It reads the routes of the API, draws each screen with h``, and
   writes the page in one place: put(). Each value goes through e(), so a name from a record or from
   Palette shows as text and never as markup.

   The page has ten scripts. theme.js loads in the head, and it sets the theme before the first paint. All of its code is
   in one function, so it gives no name to the other scripts. The other nine are the scripts of the screens, and they share
   one scope.

   index.html loads the scripts of the screens in this order: app.js, sort.js, splash.js, ask.js, frame.js, screens.js,
   pack.js, clusters.js, and routes.js. app.js holds the template, the words of the API, the state, the read of the API,
   and the helpers. sort.js holds the sort and the filter of a table, splash.js holds the splash, and ask.js holds the
   question to Palette. frame.js holds the frame and the cards, screens.js holds the screens, and pack.js holds the
   comparison of a pack. clusters.js holds the screens of a set. routes.js holds the routes and the events, and it starts
   the page, so it loads last. */

/* ---- Escape and template ---- */
const ESCAPES = {"&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;"};
const e = s => String(s).replace(/[&<>"']/g, c => ESCAPES[c]);
// Safe is markup that the code wrote itself. h`` makes it, and raw() marks a fixed entity.
class Safe { constructor(s) { this.s = s; } }
const raw = s => new Safe(s);
const part = v => v instanceof Safe ? v.s : Array.isArray(v) ? v.map(part).join("") : v == null || v === false ? "" : e(v);
const h = (strings, ...vals) => new Safe(strings.reduce((out, s, i) => out + s + (i < vals.length ? part(vals[i]) : ""), ""));
const ARROW = raw(" &rarr; ");
const DASH = raw("&ndash;");

/* ---- The words of the API ---- */
const REFRESH_MS = 30000;
// The period of the refresh, as the page says it to a person.
const REFRESH_WORDS = `each ${REFRESH_MS / 1000} seconds`;
const PAGE = {OK: "ok", FIRST_LOAD: "first-load", NO_RECORDS: "no-records", STALE: "stale", LOST: "lost"};
const BASELINE = {APPROVED: "approved", FIRST_SEEN: "first-seen", UNKNOWN: "unknown"};
const COPY = {SAME: "same", SAME_CONTENT: "same-content", DIFFERS: "differs", NOT_ON_CLUSTER: "not-on-this-cluster", NOT_READ: "not-read"};
// A record of a profile version that the cluster does not run takes the word of its cluster copy as its status.
const STATUS = {DRIFT: "drift", NOT_ON_CLUSTER: COPY.NOT_ON_CLUSTER, NEWER: "newer", NOT_CHECKED: "not-checked", OK: "ok", NO_RECORD: "no-record"};
const VERIFY = {UNCHANGED: "unchanged", DRIFTED: "drifted", UNVERIFIED: "unverified", ERROR: "error"};
// A copy that strata read matches the record, also by content, or it differs.
const COPY_KEPT = [COPY.SAME, COPY.SAME_CONTENT];
const COPY_READ = [...COPY_KEPT, COPY.DIFFERS];
const KIND = {PUBLISHED: "published-changed", OVERWRITTEN: "overwritten", RENAMED: "renamed", GONE: "gone", CLUSTER: "cluster-differs", IMAGE_ID: "image-id-changed", IMAGE_MOVED: "image-moved", IMAGE_SPLIT: "image-split"};
// The findings of the pods. They set the status of no profile and no pack.
const IMAGE_KINDS = [KIND.IMAGE_MOVED, KIND.IMAGE_SPLIT];
const SIDE = {PUBLISHED: "published", CLUSTER: "cluster", NEWER: "newer", NEWEST: "newest"};
// The sides that come from the versions cycle: the move of a pack, and the move of its profile to the newest version.
const VERSION_SIDES = [SIDE.NEWER, SIDE.NEWEST];
const CAUSE = {NO_DIGEST: "no-upstream-digest", OLD_COPY: "older-registry-copy", NO_RECORD: "no-record", READ_ERROR: "read-error", PIN_ERROR: "pin-error", PODS_NOT_READ: "pods-not-read"};
const EVENT = {DRIFT: "drift", NEWER: "newer", NOT_CHECKED: "not-checked", INFO: "info"};
// The words of /v1/images: whether the observer reads pods, the status of an image, how it matched a pack, and the status of one digest.
const PODS = {OFF: "off", NOT_READ: "not-read", READ: "read"};
const IMAGE = {STEADY: "steady", MOVED: "moved", SPLIT: "split", NOT_CHECKED: "not-checked"};
const MATCH = {EXACT: "exact", NAME_AND_TAG: "name-and-tag", NONE: "none"};
const DIGEST = {FIRST: "first-digest", ANOTHER: "another-digest", NO_REPO: "no-repo-digest", NOT_STARTED: "not-started"};
// The words of /v1/asks. A move that nobody asked about has no answer. A no-answer is a request that
// failed: it is no finding, and it raises no severity.
const VERDICT = {NO_ERROR: "no-error", REFUSES: "refuses", NO_ANSWER: "no-answer"};
// The words of /v1/alerts. A rule has a level and a kind of news. Its state follows its subjects: a mute
// shows Muted while it holds, and a mute that ended shows Inactive.
const ALERT_STATE = {FIRING: "firing", PENDING: "pending", INACTIVE: "inactive", MUTED: "muted"};
const ALERT_BADGE = {
  [ALERT_STATE.FIRING]: ["r", "Firing"], [ALERT_STATE.PENDING]: ["a", "Pending"], [ALERT_STATE.INACTIVE]: ["g", "Inactive"], [ALERT_STATE.MUTED]: ["y", "Muted"],
};
const ALERT_LEVEL = {cluster: "Cluster", profile: "Profile", pack: "Pack"};
const ALERT_NEWS = {drift: "Drift", image: "Image split or moved", newer: "Newer version", lost: "Lost contact"};
const ALERT_SEND = {NOW: "now", DIGEST: "digest"};
// The period of a digest that the page calls weekly. The API writes it in hours.
const WEEK = "168h";
// What the page shows before the first read of /v1/alerts, and when the observer sends no alert.
const NO_ALERTS = {set: false, channels: [], digestEvery: "", waiting: 0, rules: [], sample: ""};
// What a row of the table of newer versions says for an answer.
const ASK_ROW = {[VERDICT.NO_ERROR]: "No error", [VERDICT.REFUSES]: "Refuses", [VERDICT.NO_ANSWER]: "No answer"};
const ASK_FAILED = "The observer could not ask now. Try again later.";
// What a click asks, and what an answer of no error covers. Strata sends Palette the packs of the profile, with the newest version of
// this pack and its default values in the place of the pin. Palette checks them against each cluster that runs the profile. The
// request changes nothing.
const ASK_WHAT = "Asks Palette whether it would take this move on the clusters that run this profile. It changes nothing.";
const ASK_COVERS = "Palette checked the profile with the new version and its default values against each cluster that runs the profile. It did not check your own values of the pack.";
// The two layouts of a diff, and the note of a last line that has no end of line.
const VIEWS = [["unified", "Unified"], ["split", "Split"]];
const NO_EOL = "\\ No newline at end of file";
// The tone of a splash sets the look of its mark and its animation. The size is the place: the page, a card, or a line.
// SAME is the mark of one comparison that strata read and found the same: it looks as CALM does. CALM speaks for the whole page, so a
// finding anywhere takes it away; SAME speaks for one place, and stays.
const TONE = {CALM: "calm", SAME: "same", BUILD: "build", OFF: "off", WARN: "warn", LOST: "lost"};
const SIZE = {PAGE: "lg", CARD: "md", LINE: "sm"};
// The geometry of the mark in assets/logo/strata-mark-dark.svg, one path for each slab, from the top one down.
// app.css gives each slab its color, because the policy of the page refuses an inline style.
const SLABS = [
  "M3.65 30.51Q3.1 29.8 3.97 29.56L74.23 10.24Q75.1 10 75.58 10.76L83.02 22.44Q83.5 23.2 82.61 23.36L9.39 36.54Q8.5 36.7 7.95 35.99Z",
  "M3.65 47.91Q3.1 47.2 3.99 47.04L75.11 34.46Q76 34.3 76.86 34.57L82.64 36.43Q83.5 36.7 84.02 37.43L90.48 46.47Q91 47.2 90.1 47.28L9.4 54.02Q8.5 54.1 7.95 53.39Z",
  "M3.56 65.07Q3.1 64.3 4 64.22L75.7 57.78Q76.6 57.7 77.49 57.86L84.11 59.04Q85 59.2 85.63 59.84L95.47 69.96Q96.1 70.6 95.2 70.61L8.5 71.79Q7.6 71.8 7.14 71.03Z",
  "M2.94 81.58Q2.5 80.8 3.4 80.79L76.6 79.61Q77.5 79.6 78.39 79.73L87.11 80.97Q88 81.1 88.65 81.73L96.35 89.17Q97 89.8 96.1 89.8L8.5 89.8Q7.6 89.8 7.16 89.02Z",
];
// The commands that the page gives for a next step. The namespace is the one of deploy/observer.
const LOG_COMMAND = "kubectl -n strata-observer logs deploy/strata-observer --tail=20";
const SEED_LOG_COMMAND = "kubectl -n strata-observer logs -l app.kubernetes.io/name=strata-observer-seed --tail=20";
// The page was reached on a local port of a port-forward, often not 8080 because that port is in use. The command keeps that port.
const portForwardCommand = () => `kubectl -n strata-observer port-forward deploy/strata-observer ${location.port || "80"}:8080`;
const RECORDS_COMMAND = "scripts/ci/observer-records.sh --revision \"$GIT_SHA\" releases/*.json | kubectl apply --server-side -f -";
// The next step of a choice that the install makes. The page names the section of the book, and no file of the repository: a
// reader of the page needs not know how strata keeps its manifests.
const PODS_NEXT = "Turn on the read of the pods when you install the observer: with the chart, set readPods to true and upgrade. The book of strata tells how, in The observer: The pods of the cluster.";
const ALERTS_NEXT = "Turn on the alerts when you install the observer. The book of strata tells how, in The observer: Alerts.";
const CAN_LIST_PODS_COMMAND = "kubectl auth can-i list pods --all-namespaces --as=system:serviceaccount:strata-observer:strata-observer";
// The records are in four Secrets, and the page does not know which one holds a record. A key is the name and the version
// of the profile, as scripts/ci/observer-records.sh writes it.
const RECORD_SECRETS = [0, 1, 2, 3];
const RECORD_FILE = "record.json";

// The color class and the word of a status, a kind of news, and an impact level.
const BADGE = {
  [STATUS.DRIFT]: ["r", "Drift"], [STATUS.NEWER]: ["b", "Newer"], [STATUS.NOT_CHECKED]: ["y", "Not checked"],
  [STATUS.OK]: ["g", "OK"], [STATUS.NO_RECORD]: ["y", "No record"], [STATUS.NOT_ON_CLUSTER]: ["y", "Not on this cluster"],
};
const EVENT_BADGE = {
  [EVENT.DRIFT]: ["r", "Drift"], [EVENT.NEWER]: ["b", "Newer"], [EVENT.NOT_CHECKED]: ["y", "Not checked"], [EVENT.INFO]: ["y", "Info"],
};
// The badge of the copy of this cluster. The row of the card and the head of the version card both read this table.
const COPY_BADGE = {
  [COPY.SAME]: BADGE[STATUS.OK], [COPY.SAME_CONTENT]: ["g", "Same content"], [COPY.DIFFERS]: BADGE[STATUS.DRIFT],
  [COPY.NOT_ON_CLUSTER]: BADGE[STATUS.NOT_ON_CLUSTER], [COPY.NOT_READ]: ["y", "Not read"],
};
const IMPACT = {
  "repave": ["a", "Repave"], "may-repave": ["a", "May repave"], "cluster-wide": ["b", "Cluster-wide"],
  "in-place": ["y", "In place"], "sync": ["y", "Sync"], "none": ["y", "None"],
};
const SEVERITY = [STATUS.DRIFT, STATUS.NEWER, STATUS.NOT_CHECKED, STATUS.NO_RECORD, STATUS.OK, STATUS.NOT_ON_CLUSTER];
// The words of the five change flags: when each one lights, and what that means. They come from the table in
// docs/src/reference/impact.md, and this table is their one copy on the page.
const FLAG_WORDS = {
  IDENTITY: {when: "the type, tag, version, pack uid, or registry uid of the pack changes", means: "The release points at another pack build."},
  UPSTREAM: {when: "the digest on the pack reference changes, and the version is the same", means: "The content of the pack changed under the same version."},
  AUTHORED: {when: "the values, the attached manifests, or the params change", means: "The settings of the pack in the profile changed."},
  IMAGES: {when: "the image list that the values declare, pack.content.images, changes", means: "An image was added, removed, or moved to another tag."},
  CHARTS: {when: "the chart list that the values declare, pack.content.charts, changes", means: "A chart was added, removed, or moved to another version."},
};
const FLAGS = Object.keys(FLAG_WORDS);
const FILTERS = [["all", "All"], [STATUS.DRIFT, "Drift"], [STATUS.NEWER, "Newer"], [STATUS.NOT_CHECKED, "Not checked"], [STATUS.OK, "OK"]];
const OPS = {added: "+", changed: "~", removed: "-"};
const PINNED = {deprecated: "deprecated", disabled: "disabled", deleted: "deleted", absent: "no longer listed"};
// The badge of an image, and of one digest of an image. A digest that is not a repo digest, and a pod
// that never started, read Not checked and never OK.
const IMAGE_BADGE = {
  [IMAGE.STEADY]: ["g", "First digest"], [IMAGE.MOVED]: ["a", "Image moved"], [IMAGE.SPLIT]: ["r", "Two digests"], [IMAGE.NOT_CHECKED]: ["y", "Not checked"],
};
const DIGEST_BADGE = {
  [DIGEST.FIRST]: ["g", "First digest"], [DIGEST.ANOTHER]: ["r", "Another digest"], [DIGEST.NO_REPO]: ["y", "Not checked"], [DIGEST.NOT_STARTED]: ["y", "Not checked"],
};
const DIGEST_WHY = {[DIGEST.NO_REPO]: "No repo digest", [DIGEST.NOT_STARTED]: "Not started"};
// A finding of the pods has the badge of its image, and not the badge of a drift.
const IMAGE_FINDING_BADGE = {[KIND.IMAGE_MOVED]: IMAGE_BADGE[IMAGE.MOVED], [KIND.IMAGE_SPLIT]: IMAGE_BADGE[IMAGE.SPLIT]};
const MATCH_WORDS = {[MATCH.EXACT]: "Exact", [MATCH.NAME_AND_TAG]: "Matched by name and tag", [MATCH.NONE]: "No pack"};

// What a finding says, by kind. Title is the heading, and line is the sentence for a profile.
const FINDING = {
  [KIND.PUBLISHED]: {title: "Published version changed after its record", line: "changed in the published version."},
  [KIND.OVERWRITTEN]: {title: "Another version replaced the recorded version", line: "Another version replaced the recorded version in place."},
  [KIND.RENAMED]: {title: "The recorded version has another name", line: "The recorded version has another name now."},
  [KIND.GONE]: {title: "Palette no longer holds the recorded version", line: "Palette no longer holds the recorded version."},
  [KIND.CLUSTER]: {title: "This cluster runs other content than its record", line: "changed on this cluster."},
  [KIND.IMAGE_ID]: {title: "A pack names another machine image", line: "changed the machine image on this cluster."},
  [KIND.IMAGE_MOVED]: {title: "A tag runs another digest than the first one seen", line: "ran another digest in pods than the first one seen."},
  [KIND.IMAGE_SPLIT]: {title: "One tag runs with two digests", line: "ran with two digests in pods at one time."},
};
// The kinds whose line starts with the names of the packs.
const NAMES_PACKS = [KIND.PUBLISHED, KIND.CLUSTER, KIND.IMAGE_ID, ...IMAGE_KINDS];
const CAUSE_TEXT = {
  [CAUSE.NO_DIGEST]: "Palette gives no upstream digest for this registry kind, so a change of the archive does not show.",
  [CAUSE.OLD_COPY]: "Current against an older copy of the registry. A newer version can be missing here.",
  [CAUSE.NO_RECORD]: "No record holds this profile version, so strata cannot say that anything changed. Your pipeline must publish its record: a check cannot add one.",
  [CAUSE.READ_ERROR]: "Strata could not read the record or its answer.",
  [CAUSE.PIN_ERROR]: "Strata could not look for a newer version of this pack, or could not compare it with the newest version.",
  [CAUSE.PODS_NOT_READ]: "The observer could not read the pods, so the list of images is old or empty.",
};
// What a profile says in the list for a cause, with the names of its packs.
// NO_RECORD_FIRST_SEEN is the cause of a profile version with no record while the records are first-seen: the observer records it
// itself at its next content check.
const NO_RECORD_FIRST_SEEN = "No record holds this profile version yet. The records are first-seen, so the observer records it at its next content check.";
const CAUSE_LINE = {
  [CAUSE.NO_DIGEST]: (names) => `${names} has no upstream digest.`,
  [CAUSE.OLD_COPY]: (names, registry) => `${names} is current against an older copy of ${registry}.`,
  [CAUSE.NO_RECORD]: () => "No record.",
  [CAUSE.READ_ERROR]: () => "Strata could not read the record.",
  [CAUSE.PIN_ERROR]: (names) => `Strata could not check ${names} for newer versions.`,
};
// wasRefused says that a server refused the key or the role: HTTP 401 or 403.
const wasRefused = status => status === 401 || status === 403;
const ERROR_TEXT = {
  api: status => wasRefused(status) ? `HTTP ${status}, the API key was refused` : `HTTP ${status}, Palette gave an error`,
  transport: () => "the link to Palette failed",
  "not-json": () => "Palette sent an answer that is not JSON",
  timeout: () => "Palette did not answer in time",
  "kube-api": status => wasRefused(status) ? `HTTP ${status}, the role of the observer was refused` : `HTTP ${status}, the API server gave an error`,
  "kube-transport": () => "the link to the API server failed",
  "kube-config": () => "the observer could not read its token or its CA file",
};
// The read of the pods says "the API server" where a call to Palette says "Palette".
const POD_ERROR_TEXT = {
  "not-json": () => "the API server sent an answer that is not JSON",
  timeout: () => "the API server did not answer in time",
};

/* ---- State ---- */
// D holds the last answers of the routes. S holds what the person did on the page: view is the layout of
// each diff, asking holds the moves with a question to Palette on its way, and askFailed holds the moves
// for which the observer could not ask.
let D = null;
const S = {filter: "all", q: "", qs: {}, sort: {}, tabs: {}, side: {}, open: {}, diffs: {}, view: "unified", asking: {}, askFailed: {}, now: {}, nowWait: {}, nowFailed: {}, offline: false, loadedAt: null};

async function getJSON(url) {
  const r = await fetch(url, {cache: "no-store"});
  if (!r.ok) throw Object.assign(new Error(url + " " + r.status), {status: r.status});
  return r.json();
}

// clusterData reads the seven summary routes of one cluster under base, the list of answers of Palette, and the rules of the
// alerts. A list of answers or of rules that cannot be read keeps the last one, and it never puts the page offline.
async function clusterData(base) {
  const [cluster, findings, profiles, newer, notChecked, events, images, asks, alerts] = await Promise.all([
    ...["cluster", "findings", "profiles", "newer", "notchecked", "events", "images"].map(r => getJSON(`${base}/${r}`)),
    getJSON(`${base}/asks`).catch(() => null), getJSON(`${base}/alerts`).catch(() => null)]);
  const answers = asks && Array.isArray(asks.asks) ? asks.asks : D ? D.asks : [];
  const rules = alerts && Array.isArray(alerts.rules) ? alerts : D ? D.alerts : NO_ALERTS;
  return {cluster, findings: findings.findings, profiles: profiles.profiles, newer: newer.newer, notChecked: notChecked.notChecked, limits: notChecked.limits, events: events.events, images, asks: answers, alerts: rules};
}

// load reads the routes of the page. The detail route of a pack is read when a screen needs it. Each read asks /v1/mode first, and
// then the routes of one cluster or of a set: see setData. After a restart in the other mode, the page forgets the data of the old one.
async function load() {
  const set = (await getJSON("/v1/mode")).set === true;
  if (set !== SET) { SET = set; D = null; }
  const next = SET ? await setData() : await clusterData("/v1");
  const cluster = next.cluster;
  if (D && (D.cluster.content.checkedAt !== cluster.content.checkedAt || D.cluster.versions.readAt !== cluster.versions.readAt)) {
    S.diffs = {};
  }
  D = next;
  S.loadedAt = new Date().toISOString();
  // A click "Check now" waits until a read shows its cycle: one that runs, one that ended, or no sign of it for a minute.
  for (const name of Object.keys(CYCLES)) {
    const p = S.now[name], c = cluster[name];
    if (p && (c.running || c[CYCLES[name].at] !== p.last || Date.now() - p.sent > NOW_WAIT_MS)) delete S.now[name];
  }
}

async function refresh() {
  try {
    await load();
    S.offline = false;
  } catch (err) {
    S.offline = true;
  }
  render();
}

// answering is true while the page renders because a detail request ended. The render shows the answer
// of that request and starts nothing new.
let answering = false;

// diffOf gives the state of one detail request, and starts the request the first time. The key holds
// the clock of the cycle that the side comes from, so a new cycle asks again. A request that failed is
// not kept: a 503 is a normal answer while a cycle holds the slot. So the next render that the person or
// the clock causes asks again. A render that an answer causes does not, or two requests that fail would
// ask each other again without end.
function diffOf(subject, p, side) {
  const stamp = VERSION_SIDES.includes(side) ? D.cluster.versions.readAt : D.cluster.content.checkedAt;
  const key = [subject, p.key, side, stamp].join("|");
  if (!answering && S.diffs[key] && S.diffs[key].state === "error") delete S.diffs[key];
  if (!S.diffs[key]) {
    S.diffs[key] = {state: "loading"};
    const diffs = S.diffs;
    fetchDiff(subject, p, side).then(r => {
      diffs[key] = r;
      answering = true;
      try { render(); } finally { answering = false; }
    });
  }
  return S.diffs[key];
}

async function fetchDiff(subject, p, side) {
  const url = `${apiBase()}/packs/${enc(profileKey(subject))}/${enc(p.layer)}/${enc(p.name)}/diff?side=${side}`;
  try {
    const r = await fetch(url, {cache: "no-store"});
    if (r.status === 404) return {state: "none"};
    if (!r.ok) return {state: "error", status: r.status};
    return {state: "ok", data: await r.json()};
  } catch (err) {
    return {state: "error", status: 0};
  }
}

/* ---- Small helpers ---- */
const enc = s => encodeURIComponent(s).replace(/%40/g, "@");
// shq quotes a value for a shell, because a name from Palette is text of a person. A value of safe characters stays as it is, so
// that a normal command reads easily. Any other value goes in single quotes, and each ' in it becomes '\''. Each builder of a
// command quotes the values it places in the command, and no other code puts a value in a command.
const SAFE_ARGUMENT = /^[A-Za-z0-9_@%+:,./-]+$/;
const shq = s => SAFE_ARGUMENT.test(s) ? String(s) : `'${String(s).replace(/'/g, `'\\''`)}'`;
const subjectOf = p => `${p.name}@${p.version}`;
// at writes a name and a version in the form of a ref, as strata does: name@version. move writes a move as two refs, as the head of
// strata compare does. A column with the head Version or Move shows the bare version, because the name has its own column.
const at = (name, version) => `${name}@${version}`;
// ref draws the same ref on the page: the name, then @version in a softer face, so the eye finds the name first. at stays for plain
// text, such as an option of a select, a command, and a tip.
const ref = (name, version) => h`${name}<span class="ver">@${version}</span>`;
// subjectParts splits a subject name@version at its last "@", or gives null for a subject with no "@" after its first letter.
const subjectParts = subject => { const i = subject.lastIndexOf("@"); return i > 0 ? [subject.slice(0, i), subject.slice(i + 1)] : null; };
const subjectRef = subject => { const parts = subjectParts(subject); return parts ? ref(...parts) : subject; };
const move = (name, from, to) => h`${ref(name, from)}${ARROW}${ref(name, to)}`;
const plural = (n, one, many) => n === 1 ? one : many;
// hex12 cuts a root to the first 12 digits. digest shows an upstream digest in the form sha256:12 digits.
const hex12 = s => s ? s.slice(0, 12) : "";
const digest = s => { const m = /^(?:sha256:)?([0-9a-f]{12})[0-9a-f]*$/.exec(s); return m ? "sha256:" + m[1] : s; };
const when = iso => iso ? Date.parse(iso) : NaN;
const clock = iso => Number.isNaN(when(iso)) ? "" : new Date(when(iso)).toISOString().slice(11, 16) + "Z";
const day = iso => Number.isNaN(when(iso)) ? "" : new Date(when(iso)).toISOString().slice(0, 10);
const ago = iso => {
  if (Number.isNaN(when(iso))) return "";
  const s = Math.max(0, Math.floor((Date.now() - when(iso)) / 1000));
  const d = Math.floor(s / 86400), hh = Math.floor(s % 86400 / 3600), mm = Math.floor(s % 3600 / 60);
  return d ? `${d}d` : hh ? (mm ? `${hh}h ${mm}m` : `${hh}h`) : s < 60 ? "under 1m" : `${mm}m`;
};
// neverChecked says that no content check has ended well, as at the first start or after a restart in an outage. The counts of the
// page are then 0 because nothing was read, and not because nothing is wrong. startInOutage adds that the page is lost or stale.
const neverChecked = () => !D.cluster.content.checkedAt;
const hasChecks = () => D.cluster.page !== PAGE.FIRST_LOAD && D.cluster.page !== PAGE.NO_RECORDS && !neverChecked();
const startInOutage = () => neverChecked() && [PAGE.LOST, PAGE.STALE].includes(D.cluster.page);
// heldOnly adds that the state holds findings, which the page names: no check read them now, and none clears until a check proves it.
const heldOnly = () => startInOutage() && D.findings.length > 0;
// NOT_READ_NOW is the badge of a finding that the state holds and that no check read now.
const NOT_READ_NOW = "Not read now";
const num = n => hasChecks() ? n : "-";
const known = n => neverChecked() ? "-" : n;
// podsRead says that the observer holds a read of the pods. A count of images is "-" before that, as num() is for a check.
// podsOff says that the observer does not read the pods, because the install has no --read-pods.
const podsOff = () => D.images.pods === PODS.OFF;
// versionsRead says that a read of the versions ended well since the observer started. Before it, a count of newer versions means nothing.
const versionsRead = () => !!D.cluster.versions.readAt;
const podsRead = () => D.images.pods === PODS.READ;
const imageNum = n => podsRead() ? n : "-";
const packName = key => key.slice(key.indexOf("/") + 1);
const profileOf = subject => D.profiles.find(p => subjectOf(p) === subject);
const impactOf = i => IMPACT[i] || ["y", i];

const badge = (cls, text) => h`<span class="badge ${cls}">${text}</span>`;
// newChip is the chip "new" after a version of the last 7 days, or "" when the version is older.
const newChip = on => on ? h` <span class="badge fresh">new</span>` : "";
// badgeOf draws the badge of a word from one of the tables above. A word that the table lacks shows as it is.
const badgeOf = (table, key) => { const [c, t] = table[key] || ["y", key]; return badge(c, t); };
const statusBadge = st => badgeOf(BADGE, st);
const impactBadge = i => badgeOf(IMPACT, i);
const imageBadge = st => badgeOf(IMAGE_BADGE, st);
const digestBadge = st => badgeOf(DIGEST_BADGE, st);
const lab = (k, v) => h`<span class="lab"><i>${k}=</i>"${v}"</span>`;
const hbar = x => h`<span class="hbar" role="img" aria-label="Status of each pack">${x.packs.map(p => h`<i class="${(BADGE[p.status] || ["y"])[0]}" title="${p.name}: ${(BADGE[p.status] || [0, p.status])[1]}"></i>`)}</span>`;
const mut = text => h`<span class="mut">${text}</span>`;
// spanList writes each name in a span of the class, with a comma between two names.
const spanList = (cls, names) => names.map((n, i) => h`${i ? ", " : ""}<span class="${cls}">${n}</span>`);
// The images of a pack in its record are the list that its values declare, pack.content.images. Many packs declare none, and they
// still run images: an OS pack, Kubernetes, a chart that names its images inside. So 0 reads as none listed, and not as no image.
const IMAGES_LISTED = "The images that the values of the pack list in pack.content.images. A pack that lists none can still run images.";
const imagesListed = n => n ? String(n) : h`<span class="mut" title="${IMAGES_LISTED}">none listed</span>`;
const openAttr = k => S.open[k] ? raw(" open") : "";
const root = r => r ? h`<span title="${r}">${hex12(r)}</span>` : "";

// newerRowOf finds the row of /v1/newer that a pack of a profile belongs to.
const newerRowOf = (subject, p) => D.newer.find(r => r.profiles.includes(subject) && r.name === p.name && r.version === p.version && r.registry === p.registry);
// copyStatusOf gives the status of the cluster copy of the profile x. It is undefined when the summary holds no cluster copy.
const copyStatusOf = x => x.clusterCopy && x.clusterCopy.status;
// notRunHere says that the cluster does not run the profile version x: its cluster copy is not on this cluster. The summary uses the
// same rule, and gives such a record no newer version. A record with a finding has the status drift, and the rule holds for it too.
const notRunHere = x => copyStatusOf(x) === COPY.NOT_ON_CLUSTER;
// NEWER_STATE is what strata knows of a newer version of a pack. Strata does not look for a newer version of a pack of a profile version
// that the cluster does not run. So such a pack is NOT_RUN, and never CURRENT. Each screen reads the state from newerStateOf. The state
// is no word of the API, so its values are numbers.
const NEWER_STATE = {NEWER: 0, NOT_CHECKED: 1, NOT_READ: 2, CURRENT: 3, NOT_RUN: 4};
function newerStateOf(x, p) {
  if (notRunHere(x)) return NEWER_STATE.NOT_RUN;
  if (p.newer) return NEWER_STATE.NEWER;
  if (p.status === STATUS.NOT_CHECKED) return NEWER_STATE.NOT_CHECKED;
  return versionsRead() ? NEWER_STATE.CURRENT : NEWER_STATE.NOT_READ;
}
// movePackOf finds a pack in the move of a profile to its newest version. It is undefined when the move does not change the pack, and
// when strata did not compare the record with that version.
const movePackOf = (x, key) => x.newerVersion && x.newerVersion.move ? x.newerVersion.move.packs.find(q => q.key === key) : undefined;
// packOfRow finds the pack of a profile that a row of /v1/newer moves. A profile that is not known gives null.
const packOfRow = (profile, r) => profile ? profile.packs.find(q => q.name === r.name && q.version === r.version) : null;
// causeNames says that a row of Not checked names the profile. The row has the cause when a cause is given, and it names the pack too
// when a key is given.
const causeNames = (cause, subject, key) => D.notChecked.some(r => (cause === undefined || r.cause === cause) && r.profiles.includes(subject) && (key === undefined || r.packs.includes(key)));
// moveUnread says that strata could not compare the two versions of a pack. The row has no counts, and Not checked names the pack.
const moveUnread = (subject, p) => !!p && causeNames(CAUSE.PIN_ERROR, subject, p.key);
const impactCell = (subject, p, row) => moveUnread(subject, p) ? badge("y", "Not read") : impactBadge(row.impact);
// readErrorOf says that the last read of a profile failed in part. The summary then holds the last good answer of that part, with no flag
// for it, and the cause read-error names the profile. So a side with no change reads as not checked, and never as unchanged or the same.
const readErrorOf = subject => causeNames(CAUSE.READ_ERROR, subject);
// CARRIED_WORDS tells why a side with no change reads as not checked.
const CARRIED_WORDS = "The last read failed, so strata cannot say that nothing changed.";
// NOT_ON_CLUSTER_WORDS tell a record of a profile version that the cluster does not run, on its row and on its card of the cluster copy.
const NOT_ON_CLUSTER_WORDS = "This cluster does not run this version.";
// orNone shows a blank value as the word none.
const orNone = v => v || "none";
// clusterName names the cluster of the page.
const clusterName = () => D.cluster.cluster.name || D.cluster.cluster.uid || "this cluster";

// errorWords tells a failed run in words. own holds the words of a read that has its own, as POD_ERROR_TEXT.
function errorWords(err, own = {}) {
  if (!err) return "";
  const f = own[err.kind] || ERROR_TEXT[err.kind];
  return f ? f(err.status) : "strata gave an error";
}
const podsErrorWords = err => errorWords(err, POD_ERROR_TEXT);
