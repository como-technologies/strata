"use strict";
/* The question to Palette about one move, its answer, and the checks of an update. The head of app.js gives the order of the
   scripts. */

/* ---- The question to Palette ----
   Only a click on a button sends a question: nothing asks on a timer, and no render asks. One answer is for
   one move: the move of a pack of a profile to the newest version. */
const askId = (subject, p) => `${subject}|${p.key}`;
// answerOf finds the answer of Palette for the move of a pack. A move that nobody asked about has none. The observer holds one
// answer for a pack of a profile, and it drops the answer when the move changes. The registry can gain a version after the last
// cycle. The answer is then for a newer version than the row, and it shows.
const answerOf = (subject, p) => D.asks.find(a => a.profile === subject && a.key === p.key);
const isAnswer = a => !!a && ["profile", "key", "newest", "verdict"].every(k => typeof a[k] === "string");
// verdictOf reads the verdict of an answer. A word that the page does not know reads as no answer, and the page claims nothing.
const verdictOf = a => a.verdict === VERDICT.NO_ERROR || a.verdict === VERDICT.REFUSES ? a.verdict : VERDICT.NO_ANSWER;

// askButton draws the button of a move. It is off while the question is on its way.
function askButton(cls, subject, p, label) {
  const asking = S.asking[askId(subject, p)];
  return h`<button class="${cls}" data-ask="${subject}" data-pack="${p.key}"${asking ? raw(" disabled") : ""}>${asking ? "Asking..." : label}</button>`;
}

// askCell is the cell "Palette" of a row of the table of newer versions. The words of the checks of strata follow the word of the answer.
function askCell(subject, p) {
  const a = answerOf(subject, p);
  const failed = S.askFailed[askId(subject, p)] ? h`<div class="small mut askmsg">${ASK_FAILED}</div>` : "";
  if (!a) return h`${askButton("lnk", subject, p, "Ask Palette")}${failed}`;
  const verdict = verdictOf(a), checks = checksOf(a).map(c => h`<div class="small">${c.row}</div>`);
  if (verdict === VERDICT.NO_ANSWER) return h`<span class="mut">${ASK_ROW[verdict]}</span> ${askButton("lnk", subject, p, "Ask again")}${checks}${failed}`;
  return h`<span class="fw">${ASK_ROW[verdict]}</span>${checks}`;
}

// refusalLines draws one error that Palette gives: the code, the message, and the clusters.
const refusalLines = r => h`<div class="mt3"><b>Palette refuses:</b> <span class="m">${r.code}</span></div>${r.message ? h`<div>${r.message}</div>` : ""}${r.clusters && r.clusters.length ? h`<div class="mut">on ${r.clusters.join(", ")}</div>` : ""}`;

/* The checks of the update that strata gives beside the answer, and in the move of a profile. They are the rules that the question to Palette does not check. checksOf gives each check that found something, in the order of strata: the
   required variables, then the skip of a minor version. Each check has the words of its row in the table and the lines of the card. An observer of an older release gives none. */
function variablesCheck(v) {
  const names = v.names || [], n = names.length;
  const head = h`<div class="mt3"><b>${plural(n, "The move adds a required variable:", `The move adds ${n} required variables:`)}</b> ${spanList("m", names)}</div>`;
  const next = h`<div>${plural(n, "It has", "They have")} no default value. Give ${plural(n, "it", "each one")} a value at the update, or Palette refuses the update with <span class="m">${v.code}</span>.</div>`;
  return {row: plural(n, "Adds a required variable", `Adds ${n} required variables`), card: h`${head}${next}`};
}
function skipCheck(s) {
  const step = s.nextStep ? h`<span class="m">${ref(s.pack, s.nextStep)}</span>` : `a version of ${s.nextMinor}`;
  const head = h`<div class="mt3"><b>The move skips a minor version:</b> <span class="m">${move(s.pack, s.from, s.to)}</span></div>`;
  return {row: "Skips a minor version", card: h`${head}<div>Kubernetes moves one minor version at each upgrade. Move to ${step} first.</div>`};
}
const checksOf = a => {
  const c = a.updateChecks || {};
  return [c.requiredVariables && variablesCheck(c.requiredVariables), c.skippedMinor && skipCheck(c.skippedMinor)].filter(Boolean);
};
// The last sentence of the note of the checks, for one check and for more. The card "Move to" of a pack asks Palette about the move. The
// card of a profile asks nothing, because no question to Palette checks the move of a profile.
const CHECKS_WHY = {
  ask: ["Strata checks this rule, because the question to Palette does not check it.", "Strata checks these rules, because the question to Palette does not check them."],
  profile: ["Strata checks this rule, because no question to Palette checks it.", "Strata checks these rules, because no question to Palette checks them."],
};
// checkNote is the note of the checks of a on the card "Move to". The note is under the answer of Palette, or in the move of a profile.
// why gives its last sentence. It is empty when strata found nothing.
function checkNote(a, why = CHECKS_WHY.ask) {
  const list = checksOf(a);
  if (!list.length) return "";
  return h`<div class="note a small">${list.map(c => c.card)}<div class="mt6">${plural(list.length, why[0], why[1])}</div></div>`;
}

// askBlock is the part of the card "Move to" that asks Palette, or that shows its answer.
function askBlock(subject, p) {
  const a = answerOf(subject, p);
  const failed = S.askFailed[askId(subject, p)] ? h`<div class="note a small mt9">${ASK_FAILED}</div>` : "";
  if (!a) return h`<div class="small mut">${ASK_WHAT}</div><div class="mt9">${askButton("btn", subject, p, "Ask Palette about this move")}</div>${failed}`;
  switch (verdictOf(a)) {
    case VERDICT.NO_ERROR:
      return h`<div class="note small"><b>Palette gave no error.</b> ${ASK_COVERS}</div>${checkNote(a)}`;
    case VERDICT.REFUSES: {
      const list = a.refusals || [];
      return h`<div class="note a small">${list.length ? list.map(refusalLines) : h`<div><b>Palette refuses.</b></div>`}<div class="mt6">Palette would not take this move as the profile is now. Nothing on this cluster changed.</div></div>${checkNote(a)}`;
    }
    default:
      return h`<div class="note small"><b>Palette gave no answer${a.status ? `: HTTP ${a.status}` : ""}.</b> This is not a finding.</div>${checkNote(a)}<div class="mt9">${askButton("btn", subject, p, "Ask again")}</div>${failed}`;
  }
}

// askPalette sends the question about one move. A click calls it, and it sends one request. A good
// answer goes into the list. A request that fails leaves a short note, and the page keeps no answer.
async function askPalette(subject, key) {
  const x = profileOf(subject), p = x ? x.packs.find(q => q.key === key) : null;
  const id = p ? askId(subject, p) : "";
  if (!p || S.asking[id]) return;
  S.asking[id] = true;
  delete S.askFailed[id];
  render();
  let answer = null;
  try {
    const r = await fetch(`${apiBase()}/packs/${enc(profileKey(subject))}/${enc(p.layer)}/${enc(p.name)}/ask`, {method: "POST", cache: "no-store"});
    if (r.ok) answer = await r.json();
  } catch (err) {
    answer = null;
  }
  delete S.asking[id];
  if (isAnswer(answer)) {
    D.asks = [...D.asks.filter(a => !(a.profile === answer.profile && a.key === answer.key)), answer];
  } else {
    S.askFailed[id] = true;
  }
  render();
}
