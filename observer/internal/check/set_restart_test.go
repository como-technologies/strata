package check

import (
	"context"
	"maps"
	"path/filepath"
	"slices"
	"testing"
	"time"

	"github.com/como-technologies/strata/observer/internal/docs"
	"github.com/como-technologies/strata/observer/internal/model"
	"github.com/como-technologies/strata/observer/internal/testkit"
)

// cQueue is a second cluster of the project other.
const cQueue = "c-1004"

// projectError gives the error of a project in the summary of a set, and fails the test when no row names the project.
func projectError(t *testing.T, sum model.SetSummary, uid string) *model.ErrorRef {
	t.Helper()
	i := slices.IndexFunc(sum.Projects, func(p model.Project) bool { return p.UID == uid })
	if i < 0 {
		t.Fatalf("the set has no project %s: %+v", uid, sum.Projects)
	}
	return sum.Projects[i].LastError
}

// refused says that an error is the refusal of a key of the fake: the kind api with HTTP 403.
func refused(err *model.ErrorRef) bool {
	return err != nil && err.Kind == docs.KindAPI && err.Status == 403
}

// The copy of search differs from its record, so search has a finding and an item of the alerts. queue has no finding.
// After a restart, Palette refuses the key of other. The rows of the two clusters of other come from the state, with
// the error of the project. The row of search has the status of its finding, as with no restart. The state and the
// item stay.
func TestARestartWithARefusedKeyKeepsTheClustersOfItsProjectWithTheirStateAndTheirAlerts(t *testing.T) {
	r := twoProjects(t)
	r.cluster(cQueue, other, "queue", []string{dbHome}, prod)
	r.f.differs[cSearch+"/"+dbHome] = true
	sender := &capture{}
	s := r.set()
	withRules(t, r.rig, s.Observer, sender, everyone)
	contentOnce(t, s)
	if len(sender.texts) != 1 {
		t.Fatalf(testkit.OpenMessage, sender.texts)
	}
	r.f.refused[other] = true
	again := r.set()
	withRules(t, r.rig, again.Observer, sender, everyone)
	contentOnce(t, again)
	sum := again.Clusters()
	for uid, want := range map[string]struct {
		name   string
		status model.ClusterStatus
	}{cSearch: {"search", model.RowDiffers}, cQueue: {"queue", model.RowNotChecked}} {
		row := rowOf(t, sum, uid)
		if row.Name != want.name || row.Status != want.status || row.Project != (model.ProjectRef{UID: other, Name: projectName(other)}) || !refused(row.LastError) {
			t.Errorf("%s: %+v, want %s with the status %s and the error of its project", uid, row, want.name, want.status)
		}
		if st, err := loadState(filepath.Join(membersOf(r.state), uid)); err != nil || st.Member == nil || st.Member.Project.UID != other {
			t.Errorf("the state of %s: %+v, %v", uid, st.Member, err)
		}
	}
	if !refused(projectError(t, sum, other)) || sum.Counts.Clusters != 4 {
		t.Errorf("projects %+v, counts %+v", sum.Projects, sum.Counts)
	}
	sv, _ := again.Member(cSearch)
	if f := sv.Summary().Findings; len(f) != 1 || f[0].Kind != model.ClusterDiffers || !f[0].Unread {
		t.Errorf("the findings of search: %+v", f)
	}
	items := slices.Collect(maps.Values(again.state.Alerts.Items))
	if len(items) != 1 || items[0].ClusterUID != cSearch {
		t.Errorf("the store of the alerts keeps %+v", items)
	}
	if len(sender.texts) != 1 {
		t.Errorf("the restart sent %q", sender.texts[1:])
	}
}

// No read of ledger ends well, so its state names it with the name of the search alone. After a restart, Palette
// refuses each key. Each row names its cluster: payments and search with the name of their last read, and ledger with
// the name of the search.
func TestARestartInAnOutageNamesEachClusterOfTheSet(t *testing.T) {
	r := twoProjects(t)
	r.f.broken[cLedger] = true
	contentOnce(t, r.set())
	r.f.refused[home], r.f.refused[other] = true, true
	s := r.set()
	if err := s.RunContent(context.Background()); err == nil {
		t.Fatal("a cycle with each key refused ended well")
	}
	sum := s.Clusters()
	for uid, name := range map[string]string{cPayments: testkit.PaymentsName, cLedger: "ledger", cSearch: "search"} {
		if row := rowOf(t, sum, uid); row.Name != name || row.Status != model.RowNotChecked || !refused(row.LastError) {
			t.Errorf("%s: %+v, want the name %s", uid, row, name)
		}
	}
}

// Three runs of `once` share one state directory. In the first, Palette refuses the key of other, and no state names
// its clusters. So the project has the error, and no row is in it. The second run reads them. In the third, Palette
// refuses the key again, and the state of the second run gives the row of search.
func TestAOneShotCycleKeepsTheClustersOfARefusedKeyFromTheStateOfARunBefore(t *testing.T) {
	r := twoProjects(t)
	once := func() model.SetSummary {
		t.Helper()
		sum, err := r.set().Once(context.Background())
		if err != nil {
			t.Fatal(err)
		}
		return sum
	}
	inOther := func(c model.ClusterRow) bool { return c.Project.UID == other }
	r.f.refused[other] = true
	sum := once()
	if slices.ContainsFunc(sum.Clusters, inOther) || !refused(projectError(t, sum, other)) {
		t.Errorf("a first run with the key of other refused: clusters %+v, projects %+v", sum.Clusters, sum.Projects)
	}
	r.f.refused[other] = false
	if sum := once(); !slices.ContainsFunc(sum.Clusters, inOther) {
		t.Fatalf("a run with the key of other gave no row in it: %+v", sum.Clusters)
	}
	r.f.refused[other] = true
	sum = once()
	if row := rowOf(t, sum, cSearch); row.Status != model.RowNotChecked || !refused(row.LastError) || !refused(projectError(t, sum, other)) {
		t.Errorf("search after a run with the key: %+v", row)
	}
}

// The first run checks each cluster at t0. An hour later, a new process starts, and Palette refuses the key of other.
// Before the first cycle of the new process, and after it, the row of search gives t0. The cycle checks payments and
// ledger again, so their rows give the time of that cycle.
func TestAfterARestartEachRowGivesTheTimeOfTheLastGoodCheckOfItsCluster(t *testing.T) {
	r := twoProjects(t)
	contentOnce(t, r.set())
	r.f.refused[other] = true
	later := t0.Add(time.Hour)
	again := r.setAt(later)
	checkedAt := func(when string, want map[string]time.Time) {
		t.Helper()
		sum := again.Clusters()
		for _, uid := range slices.Sorted(maps.Keys(want)) {
			switch row, at := rowOf(t, sum, uid), want[uid]; {
			case row.CheckedAt == nil:
				t.Errorf("%s: the row of %s has no checkedAt, want %s", when, uid, at)
			case !row.CheckedAt.Equal(at):
				t.Errorf("%s: the row of %s has checkedAt %s, want %s", when, uid, *row.CheckedAt, at)
			}
		}
	}
	checkedAt("before the first cycle", map[string]time.Time{cPayments: t0, cLedger: t0, cSearch: t0})
	contentOnce(t, again)
	checkedAt("after the first cycle", map[string]time.Time{cPayments: later, cLedger: later, cSearch: t0})
	if row := rowOf(t, again.Clusters(), cSearch); row.Status != model.RowNotChecked || !refused(row.LastError) {
		t.Errorf("search: %+v, want not checked with the error of its project", row)
	}
}
