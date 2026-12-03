package web

import (
	"maps"
	"net/http"
	"net/http/httptest"
	"os"
	"path/filepath"
	"regexp"
	"slices"
	"strings"
	"testing"
	"time"

	"github.com/como-technologies/strata/observer/internal/api"
	"github.com/como-technologies/strata/observer/internal/docs"
	"github.com/como-technologies/strata/observer/internal/model"
	"github.com/como-technologies/strata/observer/internal/testkit"
	"github.com/como-technologies/strata/observer/internal/web/devdata"
)

/* The tests below hold the page of a set of clusters, with the set fleet of testdata/api. With no --clusters, the page
is the page of one cluster, and the tests of the other files hold it. */

// The clusters of the set fleet: quarry-1 runs the observer and has a drift. The copy of wilma-gateway@3.1.2 on ledger
// differs from its record. ledger has two causes of Not checked, and one is edge-agent@1.0.0, which has no record. The
// key of the project of search is refused.
const (
	quarryHash = "#c-" + testkit.ClusterUID
	ledgerUID  = "c-ledger"
	ledgerHash = "#c-" + ledgerUID
	searchUID  = "c-search"
	searchHash = "#c-" + searchUID
	// wilmaShared is the profile version whose copy on ledger differs from its record, by its uid.
	wilmaShared = "u-wilma-gateway-312"
)

// linkValues finds the target of each link and each row of a screen.
var linkValues = regexp.MustCompile(`(?:href|data-go)="(#[^"]*)"`)

// screenOf finds the screen of a hash, with no variant.
func screenOf(t *testing.T, screens []screen, hash string) string {
	t.Helper()
	i := slices.IndexFunc(screens, func(s screen) bool { return s.Hash == hash && s.Variant == "" })
	if i < 0 {
		t.Fatalf("the crawl did not reach %s", hash)
	}
	return screens[i].HTML
}

func TestEachScreenOfASetRendersAndEachLinkOfAClusterStaysInItsCluster(t *testing.T) {
	screens := crawl(t, devdata.StateFleet)
	hashes := map[string]bool{}
	for _, s := range screens {
		checkMarkup(t, s)
		hashes[s.Hash] = true
		if !strings.HasPrefix(s.Hash, "#c-") {
			continue
		}
		prefix := s.Hash[:strings.Index(s.Hash+"/", "/")+1]
		for _, m := range linkValues.FindAllStringSubmatch(s.HTML, -1) {
			if m[1] != "#clusters" && !strings.HasPrefix(m[1], "#c-") {
				t.Errorf("%s %s: the link %s leaves the clusters of the set", s.Hash, s.Variant, m[1])
			}
			if strings.HasPrefix(m[1], prefix) || m[1] == "#clusters" || strings.HasSuffix(m[1], "/overview") {
				continue
			}
			t.Errorf("%s %s: the link %s goes to another cluster", s.Hash, s.Variant, m[1])
		}
	}
	for _, want := range []string{"#clusters", "#shared", "#alerts", quarryHash + "/overview", ledgerHash + "/overview", ledgerHash + "/p-" + wilmaShared} {
		if !hashes[want] {
			t.Errorf("the crawl did not reach %s", want)
		}
	}
}

// The rows show the worst first: the drift of quarry-1, the copy of ledger that differs, and search, whose key is
// refused. The tile Drift counts the two clusters of a drift or of a copy that differs.
func TestTheScreenOfTheClustersShowsTheWorstFirstARefusedKeyAndASelectorThatSelectsNoCluster(t *testing.T) {
	html := screenOf(t, crawl(t, devdata.StateFleet), "#clusters")
	mustHold(t, "the clusters", html, "Clusters", "Drift", newerVersions, wordNotChecked, "Drift 1", "runs the observer",
		"HTTP 403, the API key was refused", "No cluster matches", "tag:env=nowhere", "Check the label on the clusters, or the saved filter in Palette.")
	mustHold(t, "the tile Drift", html, tileStart("r")+tileLink("#clusters", "Drift")+tileValue("2")+tileSub("2 clusters"))
	mustHoldInOrder(t, "the rows", html, ">quarry-1<", ">ledger<", ">search<")
	// a cluster that is not checked, and a selector with no cluster, keep the calm away
	mustNotHold(t, "the clusters", html, calmChanged, calmQuiet)
}

// causesLine gives the line of a row of the clusters that counts the causes of Not checked, such as "1 cause".
func causesLine(count string) string {
	return `<div class="small mut">` + count + " in " + wordNotChecked + "</div>"
}

// The copy of ledger differs, and quarry-1 has a drift. Each of the two has two causes of Not checked. Each row keeps the
// status of its content and names the count of its causes. The code gives two causes to search, whose key is refused:
// its row is not checked, and it names no cause.
func TestARowOfACheckedClusterKeepsTheStatusOfItsContentAndNamesTheCountOfItsCauses(t *testing.T) {
	html := screenOf(t, crawl(t, devdata.StateFleet), "#clusters")
	mustHold(t, "the row of ledger", rowTo(t, html, ledgerHash+"/overview"), badge("r", "Differs"), causesLine("2 causes"))
	mustHold(t, "the row of quarry-1", rowTo(t, html, quarryHash+"/overview"), badge("r", "Drift 1"), causesLine("2 causes"))
	causes := pageWith(t, "testdata/api", devdata.StateFleet, "#clusters", `D.set.clusters.find(c => c.uid === "`+searchUID+`").notChecked = 2`)
	search := rowTo(t, causes, searchHash+"/overview")
	mustHold(t, "the row of search", search, badge("y", wordNotChecked))
	mustNotHold(t, "the row of search", search, causesLine("2 causes"))
}

// The code keeps the row of ledger alone, with the selector that selects it. It makes the row OK, with no finding and one
// cause of Not checked. So the screen of the clusters does not read calm. With no cause, the same screen reads calm.
func TestACauseOfNotCheckedOfACheckedClusterKeepsTheCalmAwayFromTheScreenOfTheClusters(t *testing.T) {
	alone := `D.set.clusters = D.set.clusters.filter(c => c.uid === "` + ledgerUID + `"); D.set.selectors = D.set.selectors.filter(s => s.clusters > 0);
		Object.assign(D.set.clusters[0], {status: "ok", drift: 0, notChecked: 1}); D.cluster.counts.findings = 0; D.cluster.counts.notChecked = 0;`
	withCause := pageWith(t, "testdata/api", devdata.StateFleet, "#clusters", alone)
	mustHold(t, "ledger with one cause", withCause, badge("g", "OK"), "None in what was checked", causesLine("1 cause"))
	mustNotHold(t, "ledger with one cause", withCause, calmChanged)
	noCause := pageWith(t, "testdata/api", devdata.StateFleet, "#clusters", alone+` D.set.clusters[0].notChecked = 0;`)
	mustHold(t, "ledger with no cause", noCause, calmChanged)
}

func TestAScreenOfAClusterOfASetNamesTheSetAndItsImagesSayThatTheObserverReadsItsOwnClusterOnly(t *testing.T) {
	pages := shown(t, devdata.StateFleet, ledgerHash+"/overview", ledgerHash+"/images", quarryHash+"/images")
	mustHold(t, "the overview of ledger", pages[0], `<a href="#clusters">Clusters</a>`, `<a href="`+ledgerHash+`/overview">ledger</a>`, "Own cluster only")
	mustHold(t, "the images of ledger", pages[1], "Pods of another cluster", "The observer reads the pods of its own cluster only.")
	mustNotHold(t, "the images of quarry-1", pages[2], "Own cluster only", "Pods of another cluster")
}

// referenceClock stops the clock of the page at devdata.Reference, the time that the data is written for. So an age on
// the page is the same in each run.
var referenceClock = `Date.now = () => Date.parse("` + devdata.Reference.Format(time.RFC3339) + `")`

// keptAgo and keptClock are the age and the time of the last good check of search, as its row gives them. The clock of the
// page is at 12:00. keptFact is the sentence of the splash and the bar that gives them.
const (
	keptAgo   = "52m ago"
	keptClock = "11:08Z"
	keptFact  = lastGoodCheck + " " + keptAgo + ", at " + keptClock + "."
)

// The state of search keeps the end of its last good check, 11:08, and its key is refused after a restart. With the clock
// of the page at 12:00, the row of search gives 52m ago. Its screen says that no check since the restart has ended well,
// and it gives the same age, with the time.
func TestTheScreenOfAClusterOfASetWithNoGoodCheckSinceTheRestartGivesTheTimeOfItsRow(t *testing.T) {
	row := rowTo(t, pageWith(t, "testdata/api", devdata.StateFleet, "#clusters", referenceClock), searchHash+"/overview")
	mustHold(t, "the row of search", row, badge("y", wordNotChecked), `<td class="mut nw">`+keptAgo+`</td>`)
	html := pageWith(t, "testdata/api", devdata.StateFleet, searchHash+"/overview", referenceClock)
	mustHold(t, "the screen of search", html, lostTitle, noGoodSinceRestart+", and "+noClear+". "+keptFact)
	mustNotHold(t, "the screen of search", html, noGoodCheck)
}

// memberCluster gives the script that changes each answer of the route of the cluster uid of a set. change is the code that
// edits that answer, c, before the page reads it.
func memberCluster(uid, change string) string {
	return `const pass = fetch; fetch = async (u, o) => { const r = await pass(u, o); if (u !== "` + testkit.MemberPath(uid, api.PatternCluster) +
		`") return r; const c = await r.json(); ` + change + ` return {ok: true, status: 200, json: async () => c}; };`
}

// staleSearch and firstLoadSearch change the answer of the route of search, which is lost after the restart, because its key
// is refused. staleSearch makes its page stale, with an error that is no loss of Palette. firstLoadSearch makes its page a
// first load, with no failed check.
var (
	staleSearch     = `c.page = "` + string(model.PageStale) + `"; c.content.lastError = {kind: "` + docs.KindUnknown + `"};`
	firstLoadSearch = `c.page = "` + string(model.PageFirstLoad) + `"; c.content.failedRuns = 0; c.content.lastError = null;`
)

// searchAfterRestart shows the overview of search after a restart, with the clock of the page at 12:00. change edits the
// answer of the route of search, as memberCluster does, and code runs in the page after it.
func searchAfterRestart(t *testing.T, change, code string) string {
	t.Helper()
	return pageWith(t, "testdata/api", devdata.StateFleet, searchHash+"/overview", referenceClock+"; "+memberCluster(searchUID, change)+" "+code)
}

// The test shows the screen of search after a restart, with the clock of the page at 12:00. search is lost, because its key
// is refused. The code also makes it stale with an error that is no loss of Palette, and a first load with no failed check.
// On a lost or a stale page, the chip gives the age of the last good check of the row, as the splash does. The splash of a
// first load gives no such time, and its chip says that no check ended yet.
func TestTheChipOfAClusterOfASetAfterARestartGivesTheTimeOfItsRowWhenTheSplashGivesIt(t *testing.T) {
	for _, c := range []struct {
		name, change, fact, chip string
		kept                     bool
	}{
		{"lost", "", noGoodSinceRestart, `<span class="dot r"></span>Palette <b>lost</b> · content checked <b>` + keptAgo + `</b>`, true},
		{"stale", staleSearch, noGoodSinceRestart, `<span class="dot a"></span>Content <b>` + keptAgo + `</b> · every 15m`, true},
		{"first load", firstLoadSearch, firstCheck, `<span class="dot a"></span>Content <b>not checked yet</b> · every 15m`, false},
	} {
		html := searchAfterRestart(t, c.change, "")
		mustHold(t, c.name, html, c.fact, cycleMenu+model.CycleContent+chipSummary, c.chip)
		if c.kept {
			mustHold(t, c.name, html, keptFact)
		} else {
			mustNotHold(t, c.name, html, lastGoodCheck)
		}
	}
}

// The test opens the menu of the content pill on the screen of search after a restart, with the clock of the page at 12:00.
// On a lost and on a stale page, the menu gives the age and the time of the row as the last good end. It gives no next
// cycle. On a first load, the menu says none yet, as its chip gives no time.
func TestTheMenuOfTheContentPillAfterARestartGivesTheTimeOfTheRowAndNoNextCycle(t *testing.T) {
	for _, c := range []struct{ name, change, last string }{
		{"lost", "", keptAgo + " · " + keptClock},
		{"stale", staleSearch, keptAgo + " · " + keptClock},
		{"first load", firstLoadSearch, "none yet"},
	} {
		html := searchAfterRestart(t, c.change, openContent)
		mustHold(t, c.name, html, contentOpen, labelRow(lastGoodEnd, c.last))
		mustNotHold(t, c.name, html, span(nextCycle))
	}
}

// The test makes a content cycle run on the screen of search after a restart, with 3 of 12 done. The clock of the page is
// at 12:00. On a stale page, the pill gives the age of the row as the age of the last good check. On a first load, the
// pill gives no age, as its splash gives no time.
func TestThePillOfARunningContentCycleAfterARestartGivesTheAgeOfTheRowOnAStalePage(t *testing.T) {
	running := runningIn("c", model.CycleContent, "", 3, 12)
	for _, c := range []struct {
		name, change string
		kept         bool
	}{{"stale", staleSearch, true}, {"first load", firstLoadSearch, false}} {
		html := searchAfterRestart(t, c.change+" "+running, "")
		mustHold(t, c.name, html, runningSummary, checkingContent)
		if c.kept {
			mustHold(t, c.name, html, checkingContent+" · last "+keptAgo)
		} else {
			mustNotHold(t, c.name, html, checkingContent+" · last")
		}
	}
}

func TestTheScreenOfTheSharedVersionsCountsTheClustersAndLinksEachCopyThatDiffers(t *testing.T) {
	html := screenOf(t, crawl(t, devdata.StateFleet), "#shared")
	mustHold(t, "the shared versions", html, "2 clusters in 1 project", "1 of 2 same", `href="`+ledgerHash+`/p-`+wilmaShared+`"`, "No record", "1 not read")
}

// checkSet names a directory with the answers of /v1/clusters, /v1/shared, and /v1/alerts of a real server, and an empty
// folder members. scripts/observer-contract.sh serves the set of the chapter observer-clusters, and sets it. Without it, the
// test skips.
const checkSet = "STRATA_CHECK_SET"

// The set of the chapter observer-clusters holds platform-addons@1.0.0 in dev and in prod, by two uids. The test draws the
// screen of the shared versions from the answers of a real server.
func TestEachRowOfProjectScopeOfTheSharedVersionsOfTheStandInNamesItsProject(t *testing.T) {
	dir := os.Getenv(checkSet)
	if dir == "" {
		t.Skip(checkSet + " is not set: " + testkit.RunContract)
	}
	sets, state := filepath.Dir(dir), devdata.State(filepath.Base(dir))
	set, err := devdata.LoadSet(os.DirFS(sets), state, time.Time{})
	if err != nil {
		t.Fatal(err)
	}
	names := map[string]string{}
	for _, p := range set.Summary.Projects {
		names[p.UID] = p.Name
	}
	html := showIn(t, sets, state, "#shared")[0]
	uids := map[string]int{}
	for _, s := range set.SharedList.Shared {
		if s.Scope != model.ScopeProject {
			continue
		}
		var projects []string
		for _, uid := range s.Projects {
			projects = append(projects, names[uid])
		}
		mustHold(t, "the shared versions", html, ref(s.Name, s.Version)+"</td>"+narrowCell+s.Scope+" · "+strings.Join(projects, ", ")+"</td>")
		uids[model.Subject(s.Name, s.Version)]++
	}
	if !slices.ContainsFunc(slices.Collect(maps.Values(uids)), func(n int) bool { return n > 1 }) {
		t.Errorf("no profile version of project scope has two uids: %v", uids)
	}
}

// prod has no shared version, because no check of search, its one cluster, ended well since the restart. The choice of
// prod keeps search and no version of dev, and the choice of dev keeps the versions of dev.
func TestTheChoiceOfAProjectFiltersTheClustersAndTheSharedVersions(t *testing.T) {
	// noVersion is the line of the screen of the shared versions when it has no row.
	const noVersion = "No cluster of the set runs a profile version yet."
	clusters := pageWith(t, "testdata/api", devdata.StateFleet, "#clusters", `S.project = "p-prod"`)
	mustHold(t, "the clusters of prod", clusters, ">search<", `<option value="p-prod" selected>prod</option>`)
	mustNotHold(t, "the clusters of prod", clusters, ">ledger<", ">quarry-1<")
	shared := pageWith(t, "testdata/api", devdata.StateFleet, "#shared", `S.project = "p-prod"`)
	mustHold(t, "the shared versions of prod", shared, noVersion)
	mustNotHold(t, "the shared versions of prod", shared, "wilma-gateway", "edge-agent")
	dev := pageWith(t, "testdata/api", devdata.StateFleet, "#shared", `S.project = "p-dev"`)
	mustHold(t, "the shared versions of dev", dev, "wilma-gateway", "edge-agent")
	mustNotHold(t, "the shared versions of dev", dev, noVersion)
}

// The crawl of the set fleet sends each request to the server of the dev server, with the data of fleet. The first request
// reads the mode, and a route of the server serves each request. Each request of a summary route gets 200, so the console of
// the browser logs no error at the start of a screen. A read of a cluster names its uid. The detail tier is out of the check
// of the status: it answers 404 for a diff that the data does not hold.
func TestThePageOfASetAsksOnlyTheRoutesThatTheServerOfASetServes(t *testing.T) {
	set, err := devdata.LoadSet(os.DirFS("testdata/api"), devdata.StateFleet, time.Time{})
	if err != nil {
		t.Fatal(err)
	}
	srv := &api.Server{Set: set}
	h, routes, tiers := srv.Handler(), http.NewServeMux(), map[string]api.Tier{}
	for _, r := range srv.Routes() {
		pattern := r.Method + " " + r.Pattern
		routes.Handle(pattern, h)
		tiers[pattern] = r.Tier
	}
	var paths []string
	for _, r := range requestsOf(t, devdata.StateFleet) {
		paths = append(paths, r.Path)
		_, pattern := routes.Handler(httptest.NewRequest(r.Method, r.Path, nil))
		tier, served := tiers[pattern]
		if !served {
			t.Errorf("no route of a set serves %s %s", r.Method, r.Path)
		}
		if rec := testkit.Get(h, r.Path); tier == api.TierSummary && rec.Code != http.StatusOK {
			t.Errorf("the server of a set answers %s with %d", r.Path, rec.Code)
		}
	}
	if len(paths) == 0 || paths[0] != api.PatternMode {
		t.Errorf("the first request is not %s: %q", api.PatternMode, paths)
	}
	if !slices.Contains(paths, testkit.MemberPath(ledgerUID, api.PatternProfiles)) {
		t.Errorf("the page did not read a cluster under its uid: %q", paths)
	}
}

// The page holds the other mode, as after a restart of the observer with or without --clusters. Its next read asks the mode
// again, and the page shows the screen of the new mode.
func TestAfterARestartInTheOtherModeTheNextReadShowsTheScreenOfTheNewMode(t *testing.T) {
	for _, c := range []struct {
		state      devdata.State
		hash, code string
		want       []string
	}{
		{devdata.StateFleet, "#clusters", "SET = false; refresh()", []string{"Clusters<b>3</b>", `href="` + ledgerHash + `/overview"`}},
		{devdata.StateOK, "#overview", "SET = true; refresh()", []string{"Cluster<b>quarry-1</b>", `href="#p-` + testkit.DexProfile + `"`}},
	} {
		mustHold(t, string(c.state), pageWith(t, "testdata/api", c.state, c.hash, c.code), c.want...)
	}
}

func TestAValueWithMarkupShowsAsTextOnEachScreenOfASet(t *testing.T) {
	screens := render(t, devdata.StateFleet, true)
	var all strings.Builder
	for _, s := range screens {
		checkMarkup(t, s)
		all.WriteString(s.HTML)
	}
	mustNotHold(t, "the screens", all.String(), "<img")
	mustHold(t, "the screens", all.String(), injection)
}

// With no --clusters, the hashes of the page are the hashes of one cluster. No screen names a cluster, and the page asks no
// route of a set.
func TestWithNoClustersTheHashesOfThePageAreTheHashesOfOneCluster(t *testing.T) {
	hashes := map[string]bool{}
	for _, s := range crawl(t, devdata.StateOK) {
		hashes[s.Hash] = true
		if strings.HasPrefix(s.Hash, "#c-") || strings.Contains(s.HTML, `href="#c-`) || strings.Contains(s.HTML, `href="#clusters"`) {
			t.Errorf("%s %s names a cluster of a set", s.Hash, s.Variant)
		}
	}
	for _, want := range []string{"#overview", "#profiles", "#p-" + testkit.DexProfile, packPage(testkit.DexProfile, "addon", "dex"), "#images"} {
		if !hashes[want] {
			t.Errorf("the crawl of one cluster did not reach %s", want)
		}
	}
	for _, r := range requestsOf(t, devdata.StateOK) {
		if strings.HasPrefix(r.Path, api.PatternClusters) || strings.HasPrefix(r.Path, api.PatternShared) {
			t.Errorf("the page of one cluster asked %s", r.Path)
		}
	}
}
