package devdata

import (
	"encoding/json"
	"net/http"
	"path"
	"slices"
	"testing"
	"time"

	"github.com/como-technologies/strata/observer/internal/api"
	"github.com/como-technologies/strata/observer/internal/model"
	"github.com/como-technologies/strata/observer/internal/testkit"
)

func loadSet(t *testing.T, state State) *SetData {
	t.Helper()
	s, err := LoadSet(sets(), state, time.Time{})
	if err != nil {
		t.Fatal(err)
	}
	return s
}

// Each file of a set of clusters decodes into the type of its route, and the routes of the set serve them. Each row of
// the clusters has the set of its cluster under its uid, with the same uid and name. The route of the cluster answers.
// Each copy that differs names a cluster of the set.
func TestEachSetOfClustersMatchesTheTypesOfItsRoutesAndEachRowHasItsCluster(t *testing.T) {
	for _, state := range SetStates {
		s := loadSet(t, state)
		h := (&api.Server{Set: s}).Handler()
		for route, file := range map[string]string{api.PatternClusters: fileClusters, api.PatternShared: fileShared} {
			raw := testkit.ReadFile(t, path.Join("../testdata/api", string(state), file))
			rec := testkit.Get(h, route)
			if rec.Code != http.StatusOK {
				t.Errorf("%s: %s gave %d", state, route, rec.Code)
			}
			testkit.SamePlain(t, string(state)+": "+route, json.RawMessage(rec.Body.Bytes()), json.RawMessage(raw))
		}
		rows := s.Summary.Clusters
		for _, r := range rows {
			m, ok := s.Members[r.UID]
			if !ok || m.Cluster.Cluster.UID != r.UID || m.Cluster.Cluster.Name != r.Name {
				t.Errorf("%s: the row %+v has no set of its cluster", state, r)
				continue
			}
			if rec := testkit.Get(h, testkit.MemberPath(r.UID, api.PatternCluster)); rec.Code != http.StatusOK {
				t.Errorf("%s: the route of the cluster %s gave %d", state, r.UID, rec.Code)
			}
		}
		if len(s.Members) != len(rows) {
			t.Errorf("%s: %d rows, with %d sets of clusters", state, len(rows), len(s.Members))
		}
		for _, sh := range s.SharedList.Shared {
			for _, c := range sh.Copies.Differ {
				if !slices.ContainsFunc(rows, func(r model.ClusterRow) bool { return r.UID == c.UID }) {
					t.Errorf("%s: %s differs on %s, which is no cluster of the set", state, sh.UID, c.UID)
				}
			}
		}
	}
}

// fileMember is the file of a cluster of a set that holds Project, Here, and CheckedAt of model.Member. No route of the
// cluster gives them, and no route serves the file.
const fileMember = "member.json"

// membersOf gives what the model reads of each cluster of the set s of state, in the order of its rows. That is the
// summary of the set of the cluster, and its project, here, and the time that its state keeps, from its file
// member.json. The refusal of the key of its project comes from the projects of the set. So a wrong project, a wrong
// here, or a wrong time in clusters.json gives another row.
func membersOf(t *testing.T, s *SetData, state State) []model.Member {
	t.Helper()
	var out []model.Member
	for _, r := range s.Summary.Clusters {
		set, ok := s.Members[r.UID]
		if !ok {
			t.Fatalf("the row %s has no set of its cluster", r.UID)
		}
		var m model.Member
		raw := testkit.ReadFile(t, path.Join("../testdata/api", string(state), dirMembers, r.UID, fileMember))
		if err := Decode(raw, &m); err != nil {
			t.Fatalf("%s: %s of %s: %v", state, fileMember, r.UID, err)
		}
		if i := slices.IndexFunc(s.Summary.Projects, func(p model.Project) bool { return p.UID == m.Project.UID }); i >= 0 {
			m.LastError = s.Summary.Projects[i].LastError
		}
		m.Summary = set.Summary()
		out = append(out, m)
	}
	return out
}

// Each row of a set of clusters is the row that the model gives for the set of its cluster. The rows are in the order of
// the model, and the counts are the counts of the model. Each profile version of shared.json that a cluster runs has the
// copies that the model counts, and shared.json lists each copy that differs. So a copy that differs makes the row of
// its cluster differ.
func TestEachRowOfASetOfClustersIsTheRowThatTheModelGivesForItsCluster(t *testing.T) {
	for _, state := range SetStates {
		s := loadSet(t, state)
		members := membersOf(t, s, state)
		want := model.SetOf(model.SetInput{Members: members})
		testkit.SamePlain(t, string(state)+": the rows", s.Summary.Clusters, want.Clusters)
		if s.Summary.Counts != want.Counts {
			t.Errorf("%s: counts %+v, and the model gives %+v", state, s.Summary.Counts, want.Counts)
		}
		listed := map[string]model.Copies{}
		for _, sh := range s.SharedList.Shared {
			listed[sh.UID] = sh.Copies
		}
		for _, sh := range model.SharedOf(members) {
			copies, ok := listed[sh.UID]
			switch {
			case ok:
				testkit.SamePlain(t, string(state)+": the copies of "+sh.UID, copies, sh.Copies)
			case len(sh.Copies.Differ) > 0:
				t.Errorf("%s: the copy of %s differs on %v, and shared.json does not list it", state, sh.UID, sh.Copies.Differ)
			}
		}
	}
}

// The set of each cluster of a set of clusters agrees with itself, as a set of one cluster does. The counts agree with
// the lists, and each profile lists the findings that name it.
func TestTheSetOfEachClusterOfASetAgreesWithItself(t *testing.T) {
	for _, state := range SetStates {
		for uid, m := range loadSet(t, state).Members {
			t.Run(string(state)+"/"+uid, func(t *testing.T) {
				countsAgree(t, uid, m)
				profilesListTheirFindings(t, m)
			})
		}
	}
}

// The set fleet holds a cluster of each state: a drift, a copy that differs, and a cluster of a refused key. The cluster
// whose copy differs has a cause of Not checked, and the cause does not change its state. One selector selects no
// cluster.
func TestTheSetClustersHoldsEachStateOfACluster(t *testing.T) {
	s := loadSet(t, StateFleet)
	var statuses []model.ClusterStatus
	for _, r := range s.Summary.Clusters {
		statuses = append(statuses, r.Status)
	}
	if want := []model.ClusterStatus{model.RowDrift, model.RowDiffers, model.RowNotChecked}; !slices.Equal(statuses, want) {
		t.Errorf("the rows are %v, want %v, the worst first", statuses, want)
	}
	if !slices.ContainsFunc(s.Summary.Clusters, func(r model.ClusterRow) bool { return r.Status == model.RowDiffers && r.NotChecked > 0 }) {
		t.Errorf("no cluster whose copy differs has a cause of Not checked: %+v", s.Summary.Clusters)
	}
	if !slices.ContainsFunc(s.Summary.Selectors, func(sel model.Selector) bool { return sel.Clusters == 0 && !sel.Unread }) {
		t.Errorf("no selector selects no cluster: %+v", s.Summary.Selectors)
	}
}
