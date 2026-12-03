package devdata

import (
	"context"
	"encoding/json"
	"errors"
	"fmt"
	"io/fs"
	"net/http"
	"net/http/httptest"
	"net/url"
	"os"
	"reflect"
	"slices"
	"strconv"
	"strings"
	"sync"
	"testing"
	"time"

	"github.com/como-technologies/strata/observer/internal/alert"
	"github.com/como-technologies/strata/observer/internal/api"
	"github.com/como-technologies/strata/observer/internal/baseline"
	"github.com/como-technologies/strata/observer/internal/docs"
	"github.com/como-technologies/strata/observer/internal/model"
	"github.com/como-technologies/strata/observer/internal/testkit"
)

// sets is the directory of the sets, as the dev server reads it.
func sets() fs.FS { return os.DirFS("../testdata/api") }

func load(t *testing.T, state State) *Set {
	t.Helper()
	s, err := Load(sets(), state, time.Time{})
	if err != nil {
		t.Fatal(err)
	}
	return s
}

// sameAsOK fails when a part of the set s of the state differs from the same part of the set ok. changed points to each
// part of s that the state changes, such as &s.Asks, and the test does not compare it.
func sameAsOK(t *testing.T, ok, s *Set, state State, changed ...any) {
	t.Helper()
	want, got := reflect.ValueOf(ok).Elem(), reflect.ValueOf(s).Elem()
	skipped := 0
	for i := range got.NumField() {
		if !got.Type().Field(i).IsExported() {
			continue
		}
		at := got.Field(i).Addr().Pointer()
		if slices.ContainsFunc(changed, func(p any) bool { return reflect.ValueOf(p).Pointer() == at }) {
			skipped++
			continue
		}
		if !reflect.DeepEqual(want.Field(i).Interface(), got.Field(i).Interface()) {
			t.Errorf("%s changes %s of ok", state, got.Type().Field(i).Name)
		}
	}
	if skipped != len(changed) {
		t.Fatalf("%s: %d of the %d parts that change are parts of the set", state, skipped, len(changed))
	}
}

// sameAsFile fails when the type v encodes to another document than the file raw holds.
func sameAsFile(t *testing.T, v any, raw []byte) {
	t.Helper()
	testkit.SamePlain(t, "the type", v, json.RawMessage(raw))
}

// Each file of each set decodes into the type of its route, and the decode refuses a field that the
// type lacks. It encodes to the same document. So a field that the API adds or drops makes this test
// fail.
func TestEachFileOfEachSetMatchesTheTypeOfItsRoute(t *testing.T) {
	for _, state := range States {
		s := load(t, state)
		for _, f := range []struct {
			name string
			v    any
		}{{fileCluster, s.Cluster}, {fileFindings, s.Findings}, {fileProfiles, s.Profiles}, {fileNewer, s.Newer},
			{fileNotChecked, s.NotChecked}, {fileEvents, s.Events}, {fileDiffs, s.Diffs}, {fileImages, s.Images}, {fileAsks, s.Asks}} {
			t.Run(string(state)+"/"+f.name, func(t *testing.T) {
				raw, err := Read(sets(), state, f.name)
				if err != nil {
					t.Fatal(err)
				}
				sameAsFile(t, f.v, raw)
			})
		}
		// The file of the replies is optional, and it has the shape of asks.json.
		if raw, err := Read(sets(), state, fileReplies); err == nil {
			t.Run(string(state)+"/"+fileReplies, func(t *testing.T) {
				sameAsFile(t, s.Replies, raw)
			})
		} else if !errors.Is(err, fs.ErrNotExist) || len(s.Replies.Asks) != 0 {
			t.Errorf("%s: the read of the replies gave %v and %d replies", state, err, len(s.Replies.Asks))
		}
		// The file of the alerts is optional too, and it has the shape of the answer of /v1/alerts.
		if raw, err := Read(sets(), state, fileAlerts); err == nil {
			t.Run(string(state)+"/"+fileAlerts, func(t *testing.T) {
				sameAsFile(t, s.AlertRules, raw)
			})
		} else if !errors.Is(err, fs.ErrNotExist) || s.AlertRules.Set {
			t.Errorf("%s: the read of the alerts gave %v and the view %+v", state, err, s.AlertRules)
		}
	}
}

func TestAFieldThatTheTypeDoesNotHaveIsRefused(t *testing.T) {
	var v api.EventsView
	if err := Decode([]byte(`{"events":[],"extra":1}`), &v); err == nil {
		t.Error("an extra field passed")
	}
	if err := Decode([]byte(`{"events":[]} {}`), &v); err == nil {
		t.Error("data after the document passed")
	}
}

// The server serves the files: each summary route gives the file of its route, and the detail route
// gives each entry of diffs.json. So the data that the page reads is the data of the files.
func TestTheRoutesServeTheFilesOfEachSet(t *testing.T) {
	for _, state := range States {
		s := load(t, state)
		h := (&api.Server{Source: s}).Handler()
		// serves fails when the route of path does not give the document want.
		serves := func(path string, want any) {
			t.Helper()
			rec := testkit.Get(h, path)
			if rec.Code != http.StatusOK {
				t.Errorf("%s: %s gave %d", state, path, rec.Code)
			}
			testkit.SamePlain(t, string(state)+": "+path, json.RawMessage(rec.Body.Bytes()), want)
		}
		for route, file := range map[string]string{api.PatternCluster: fileCluster, api.PatternFindings: fileFindings, api.PatternProfiles: fileProfiles,
			api.PatternNewer: fileNewer, api.PatternNotChecked: fileNotChecked, api.PatternEvents: fileEvents, api.PatternImages: fileImages, testkit.AsksRoute: fileAsks} {
			raw, err := Read(sets(), state, file)
			if err != nil {
				t.Fatal(err)
			}
			serves(route, json.RawMessage(raw))
		}
		serves(api.PatternAlerts, s.AlertRules)
		for _, img := range s.Images.Images {
			view, _ := s.Images.ImageOf(img.Ref)
			path := api.PatternImages + "/" + url.PathEscape(img.Ref)
			serves(path, view)
		}
		if code := testkit.Get(h, api.PatternImages+"/"+url.PathEscape(testkit.NoImage)).Code; code != http.StatusNotFound {
			t.Errorf("%s: an image that no pod runs gave %d", state, code)
		}
		for _, d := range s.Diffs {
			path := testkit.DiffPath(d.Profile, d.Key, string(d.Side))
			serves(path, d)
		}
		if _, found, _ := s.PackDiff(context.Background(), testkit.NobodyProfile, testkit.NoneKey, model.SideNewer); found {
			t.Errorf("%s: a pack that no entry names has a diff", state)
		}
	}
}

// Each set gives the value of `page` that its name says, and the counts agree with the lists.
func TestEachSetGivesItsPageAndConsistentCounts(t *testing.T) {
	pages := map[State]model.Page{StateOK: model.PageOK, StateQuiet: model.PageOK, StateFirstLoad: model.PageFirstLoad,
		StateNoRecords: model.PageNoRecords, StateStale: model.PageStale, StateLost: model.PageLost, StateFirstSeen: model.PageOK,
		StateStaleUnchecked: model.PageStale, StateLostUnchecked: model.PageLost, StateLostHeld: model.PageLost, StateReadError: model.PageOK,
		StateReadErrorHeld: model.PageOK, StateImages: model.PageOK, StateImagesSplit: model.PageOK, StateImagesOff: model.PageOK, StateImagesUnread: model.PageOK,
		StateAsks: model.PageOK, StateTextTooLarge: model.PageOK, StateAlerts: model.PageOK, StateAlertsUnset: model.PageOK,
		StateMovedDrift: model.PageOK, StateMovedUnchecked: model.PageOK, StateUpdateChecks: model.PageOK, StateProfileChecks: model.PageOK}
	if len(pages) != len(States) {
		t.Fatalf("States lists %d sets, and the table of pages %d", len(States), len(pages))
	}
	for _, state := range States {
		s := load(t, state)
		if s.Cluster.Page != pages[state] {
			t.Errorf("%s: page %q, want %q", state, s.Cluster.Page, pages[state])
		}
		countsAgree(t, string(state), s)
	}
}

// countsAgree fails when a count of the set s disagrees with its lists. what names the set in a failure.
func countsAgree(t *testing.T, what string, s *Set) {
	t.Helper()
	n := s.Cluster.Counts
	var drift, packs, here int
	for _, p := range s.Profiles.Profiles {
		if p.Status == model.StatusDrift {
			drift++
		}
		if p.Status != model.StatusNotOnThisCluster {
			here++
		}
		if p.ClusterCopy == nil || p.ClusterCopy.Status != model.CopyNotOnThisCluster {
			packs += len(p.Packs)
		}
	}
	profiles := map[string]bool{}
	for _, r := range s.Newer.Newer {
		for _, p := range r.Profiles {
			profiles[p] = true
		}
	}
	for count, got := range map[string][2]int{
		"findings": {n.Findings, len(s.Findings.Findings)}, "profiles": {n.Profiles, here}, "drift": {n.Drift, drift},
		"newer": {n.Newer, len(s.Newer.Newer)}, "newerProfiles": {n.NewerProfiles, len(profiles)},
		"notChecked": {n.NotChecked, len(s.NotChecked.NotChecked)}, "packs": {n.Packs, packs},
	} {
		if got[0] != got[1] {
			t.Errorf("%s: counts.%s is %d, and the lists give %d", what, count, got[0], got[1])
		}
	}
}

func TestTheStatesAreTheStatesOfTheRecipe(t *testing.T) {
	entries, err := fs.ReadDir(sets(), ".")
	if err != nil {
		t.Fatal(err)
	}
	dirs := map[string]bool{}
	for _, e := range entries {
		dirs[e.Name()] = true
	}
	for _, state := range append(slices.Clone(States), SetStates...) {
		if !dirs[string(state)] {
			t.Errorf("no directory for the state %s", state)
		}
		delete(dirs, string(state))
	}
	for name := range dirs {
		t.Errorf("the directory %s is no state", name)
	}
}

// The set ok holds the made-up data of the mock.
func TestTheOKSetHoldsTheDataOfTheMock(t *testing.T) {
	s := load(t, StateOK)
	n := s.Cluster.Counts
	if n.Profiles != 12 || n.Packs != 29 || n.Findings != 1 || n.Newer != 10 || n.NewerProfiles != 6 || n.NotChecked != 2 || n.PacksInFull != 26 {
		t.Errorf("counts %+v", n)
	}
	if s.Cluster.Records.Baseline != baseline.Approved || s.Cluster.Records.Revision == "" {
		t.Errorf("records %+v", s.Cluster.Records)
	}
}

func TestFirstSeenIsTheOKSetWithAFirstSeenBaseline(t *testing.T) {
	ok, first := load(t, StateOK), load(t, StateFirstSeen)
	if first.Cluster.Records.Baseline != baseline.FirstSeen || first.Cluster.Records.FirstSeenFrom == "" || first.Cluster.Records.Revision != "" {
		t.Errorf("records %+v", first.Cluster.Records)
	}
	sameAsOK(t, ok, first, StateFirstSeen, &first.Cluster)
}

// The set moved-drift holds the record of ok of a version that the cluster no longer runs, wilma-gateway@3.0.4, with a finding. A
// finding wins, so its status is drift, and its copy is not on this cluster. It and its packs have no newer version, and no row of the
// newer versions names it, as the summary gives them. The record that the cluster runs, wilma-gateway@3.1.2, has a newer pack.
func TestMovedDriftHoldsADriftOfAVersionThatTheClusterDoesNotRun(t *testing.T) {
	const moved, runs = testkit.GatewayMoved, testkit.GatewayProfile
	set := load(t, StateMovedDrift)
	p, mock, here := profileOf(set, moved), profileOf(load(t, StateOK), moved), profileOf(set, runs)
	if p == nil || mock == nil || here == nil {
		t.Fatalf("a set lacks %s or %s", moved, runs)
	}
	if p.Status != model.StatusDrift || p.ClusterCopy == nil || p.ClusterCopy.Status != model.CopyNotOnThisCluster || p.NewerVersion != nil ||
		len(p.Findings) != 1 || p.Findings[0].Kind != model.PublishedChanged {
		t.Errorf("%s: status %q, copy %+v, newer version %+v, findings %+v", moved, p.Status, p.ClusterCopy, p.NewerVersion, p.Findings)
	}
	if len(p.Packs) != len(mock.Packs) {
		t.Fatalf("%s: %d packs, and ok gives %d", moved, len(p.Packs), len(mock.Packs))
	}
	for i, k := range p.Packs {
		if k.Newer != "" || k.Carried != nil || k.Status == model.StatusNewer || k.Key != mock.Packs[i].Key || k.Version != mock.Packs[i].Version {
			t.Errorf("%s: the pack %+v", moved, k)
		}
	}
	for _, r := range set.Newer.Newer {
		if !slices.Equal(r.Profiles, []string{runs}) {
			t.Errorf("the newer row of %s names %v", r.Name, r.Profiles)
		}
	}
	if here.Status != model.StatusNewer || len(set.Newer.Newer) != 1 || set.Cluster.Counts.Profiles != 2 {
		t.Errorf("%s: status %q, %d newer rows, counts %+v", runs, here.Status, len(set.Newer.Newer), set.Cluster.Counts)
	}
}

// The set moved-unchecked holds the record of moved-drift of a version that the cluster no longer runs, wilma-gateway@3.0.4, with no
// finding. Its status is not-on-this-cluster. Strata could not read the upstream digest of traefik, so the pack is not-checked, and
// one cause no-upstream-digest names the record and the pack. Its newer versions, its pods, and its answers of Palette are those of
// moved-drift.
func TestMovedUncheckedHoldsACauseOfAVersionThatTheClusterDoesNotRun(t *testing.T) {
	const moved = testkit.GatewayMoved
	drift, set := load(t, StateMovedDrift), load(t, StateMovedUnchecked)
	sameAsOK(t, drift, set, StateMovedUnchecked, &set.Cluster, &set.Findings, &set.Profiles, &set.NotChecked, &set.Events, &set.Diffs)
	p := profileOf(set, moved)
	if p == nil {
		t.Fatalf("the set lacks %s", moved)
	}
	if p.Status != model.StatusNotOnThisCluster || p.ClusterCopy == nil || p.ClusterCopy.Status != model.CopyNotOnThisCluster || len(p.Findings) != 0 {
		t.Errorf("%s: status %q, copy %+v, findings %+v", moved, p.Status, p.ClusterCopy, p.Findings)
	}
	for _, k := range p.Packs {
		if want := k.Key == testkit.TraefikKey; (k.Status == model.StatusNotChecked) != want {
			t.Errorf("%s: the pack %s is %q", moved, k.Key, k.Status)
		}
	}
	want := model.NotChecked{Cause: model.NoUpstreamDigest, Profiles: []string{moved}, Packs: []string{testkit.TraefikKey}}
	if rows := set.NotChecked.NotChecked; len(rows) != 1 || !reflect.DeepEqual(rows[0], want) {
		t.Errorf("notChecked %+v", rows)
	}
	if len(set.Findings.Findings) != 0 || len(set.Diffs) != 1 || set.Diffs[0].Profile != testkit.GatewayProfile {
		t.Errorf("%d findings, diffs %+v", len(set.Findings.Findings), set.Diffs)
	}
}

func TestTheSetsWithNoRecordsAndNoFirstCheckHoldNoFinding(t *testing.T) {
	for _, state := range []State{StateQuiet, StateFirstLoad, StateNoRecords} {
		s := load(t, state)
		if len(s.Findings.Findings) != 0 || len(s.Newer.Newer) != 0 || len(s.Events.Events) != 0 {
			t.Errorf("%s holds a finding, a newer version, or an event", state)
		}
	}
	if load(t, StateNoRecords).Cluster.Records.Baseline != baseline.Unknown {
		t.Error("no-records has a baseline")
	}
}

func TestLoadMovesEachTimeByTheGapToTheReference(t *testing.T) {
	now := Reference.Add(90 * time.Minute)
	moved, err := Load(sets(), StateOK, now)
	if err != nil {
		t.Fatal(err)
	}
	plain := load(t, StateOK)
	if got, want := *moved.Cluster.Content.CheckedAt, plain.Cluster.Content.CheckedAt.Add(90*time.Minute); !got.Equal(want) {
		t.Errorf("checkedAt %v, want %v", got, want)
	}
	if got, want := moved.Findings.Findings[0].FirstSeen, plain.Findings.Findings[0].FirstSeen.Add(90*time.Minute); !got.Equal(want) {
		t.Errorf("firstSeen %v, want %v", got, want)
	}
	if moved.Newer.Newer[0].Listed == plain.Newer.Newer[0].Listed {
		t.Error("listed did not move")
	}
}

func TestAMissingFileIsAnError(t *testing.T) {
	if _, err := Load(os.DirFS(t.TempDir()), StateOK, time.Time{}); err == nil {
		t.Error("an empty directory loaded")
	}
}

// imageStatusOrder is the order of the rows of the list: the worst image first.
var imageStatusOrder = []model.ImageStatus{model.ImageStatusSplit, model.ImageStatusMoved, model.ImageStatusSteady, model.ImageStatusNotChecked}

// statusOfDigests is the rule of the status of an image: two real digests are a split, one that is not
// the first digest is a move, one that is the first digest is steady, and none is not checked.
func statusOfDigests(digests []model.Digest) model.ImageStatus {
	var real int
	var another bool
	for _, d := range digests {
		if d.Digest != "" {
			real++
			another = another || d.Status == model.AnotherDigest
		}
	}
	switch {
	case real >= 2:
		return model.ImageStatusSplit
	case real == 1 && another:
		return model.ImageStatusMoved
	case real == 1:
		return model.ImageStatusSteady
	}
	return model.ImageStatusNotChecked
}

// The document of the pods agrees with itself, with the rules of the model, and with the other files of
// its set: the counts match the rows, the rows are in order, a row has the status of its digests, and a
// pack that a row names is in the profile that it names.
func TestTheDocumentOfThePodsAgreesWithItselfAndWithItsSet(t *testing.T) {
	for _, state := range States {
		t.Run(string(state), func(t *testing.T) {
			s := load(t, state)
			o := s.Images
			if o.Schema != model.ObservedSchema {
				t.Errorf("schema %q", o.Schema)
			}
			if (o.Pods == model.PodsRead) != (o.ReadAt != nil) {
				t.Errorf("pods %q with readAt %v", o.Pods, o.ReadAt)
			}
			if (o.Pods == model.PodsUnread) != (o.Error != nil) {
				t.Errorf("pods %q with error %v", o.Pods, o.Error)
			}
			if o.Pods != model.PodsRead && (len(o.Images) != 0 || o.Counts != (model.ImageCounts{})) {
				t.Errorf("pods %q with images %d and counts %+v", o.Pods, len(o.Images), o.Counts)
			}
			var matched, changed int
			for i, img := range o.Images {
				if img.Match != model.MatchNone {
					matched++
				}
				if _, ok := img.Finding(); ok {
					changed++
				}
				if i > 0 {
					before := o.Images[i-1]
					a, b := slices.Index(imageStatusOrder, before.Status), slices.Index(imageStatusOrder, img.Status)
					if a > b || a == b && before.Ref >= img.Ref {
						t.Errorf("%s comes after %s: the rows go by status, then by reference", img.Ref, before.Ref)
					}
				}
				if got := statusOfDigests(img.Digests); got != img.Status {
					t.Errorf("%s has the status %s, and its digests give %s", img.Ref, img.Status, got)
				}
				if (img.Match == model.MatchNone) != (len(img.Packs) == 0) || img.Packs == nil {
					t.Errorf("%s has the match %s and %d packs", img.Ref, img.Match, len(img.Packs))
				}
				if img.ByDigest != strings.Contains(img.Ref, "@sha256:") {
					t.Errorf("%s has byDigest %v", img.Ref, img.ByDigest)
				}
				for _, d := range img.Digests {
					hasDigest := d.Status == model.FirstDigest || d.Status == model.AnotherDigest
					if hasDigest != (d.Digest != "") || d.Pods < 1 || d.Digest != "" && !strings.HasPrefix(d.Digest, "sha256:") {
						t.Errorf("%s has the digest %+v", img.Ref, d)
					}
				}
				for _, p := range img.Packs {
					if !hasPack(s, p.Profile, p.Key) {
						t.Errorf("%s names the pack %s of %s, which the profiles do not hold", img.Ref, p.Key, p.Profile)
					}
				}
			}
			if got := (model.ImageCounts{Images: len(o.Images), Matched: matched, Changed: changed}); o.Pods == model.PodsRead && got != o.Counts {
				t.Errorf("counts %+v, and the rows give %+v", o.Counts, got)
			}
		})
	}
}

// profileOf gives the profile of the set with this subject, or nil.
func profileOf(s *Set, subject string) *api.ProfileView {
	for i, p := range s.Profiles.Profiles {
		if model.Subject(p.Name, p.Version) == subject {
			return &s.Profiles.Profiles[i]
		}
	}
	return nil
}

// hasPack says whether the profiles hold a pack with this key in this profile.
func hasPack(s *Set, profile, key string) bool {
	p := profileOf(s, profile)
	return p != nil && slices.ContainsFunc(p.Packs, func(k model.Pack) bool { return k.Key == key })
}

// A finding of an image names the images of the document, and an image that makes a finding has one. The
// finding has an event, and the profile lists it. The other kinds of finding name no image.
func TestEachFindingOfAnImageNamesAnImageOfTheDocumentAndHasItsEvent(t *testing.T) {
	kinds := map[model.Kind]model.ImageStatus{model.ImageMoved: model.ImageStatusMoved, model.ImageSplit: model.ImageStatusSplit}
	for _, state := range States {
		t.Run(string(state), func(t *testing.T) {
			s := load(t, state)
			byRef := map[string]model.Image{}
			for _, img := range s.Images.Images {
				byRef[img.Ref] = img
			}
			named := map[string]bool{}
			var found int
			for _, f := range s.Findings.Findings {
				status, isImage := kinds[f.Kind]
				if !isImage {
					if len(f.Images) != 0 {
						t.Errorf("the finding %s of the kind %s names images", f.ID, f.Kind)
					}
					continue
				}
				found++
				if len(f.Images) == 0 || f.Impact != "" || f.ReBaselineNeeded || f.ID != model.FindingID(f.Kind, f.Profile) {
					t.Errorf("the finding %+v", f)
				}
				for _, ref := range f.Images {
					img, ok := byRef[ref]
					if !ok || img.Status != status || !slices.ContainsFunc(img.Packs, func(p model.ImagePack) bool { return p.Profile == f.Profile && slices.Contains(f.Packs, p.Key) }) {
						t.Errorf("the finding %s names %s, which the document does not hold as %s of this profile", f.ID, ref, status)
					}
					named[ref] = true
				}
				if !slices.ContainsFunc(s.Events.Events, func(e model.Event) bool {
					return e.Reason == f.Kind.Reason() && e.Object == f.Profile && e.Type == model.EventDrift
				}) {
					t.Errorf("the finding %s has no event %s", f.ID, f.Kind.Reason())
				}
			}
			for _, img := range s.Images.Images {
				if _, ok := img.Finding(); ok && !named[img.Ref] {
					t.Errorf("%s makes a finding, and no finding names it", img.Ref)
				}
			}
			var events int
			for _, e := range s.Events.Events {
				if e.Reason == model.ImageMoved.Reason() || e.Reason == model.ImageSplit.Reason() {
					events++
				}
			}
			if events != found {
				t.Errorf("%d events of an image, and %d findings", events, found)
			}
		})
	}
}

// A profile lists the findings of findings.json that name it. So the set cannot hold a finding that its
// profile does not list.
func TestEachProfileListsTheFindingsThatNameIt(t *testing.T) {
	for _, state := range States {
		t.Run(string(state), func(t *testing.T) {
			profilesListTheirFindings(t, load(t, state))
		})
	}
}

// profilesListTheirFindings fails when a profile of the set s does not list the findings of findings.json that name it.
func profilesListTheirFindings(t *testing.T, s *Set) {
	t.Helper()
	for _, p := range s.Profiles.Profiles {
		subject := model.Subject(p.Name, p.Version)
		var want, got []string
		for _, f := range s.Findings.Findings {
			if f.Profile == subject {
				want = append(want, f.ID)
			}
		}
		for _, f := range p.Findings {
			got = append(got, f.ID)
		}
		if !slices.Equal(got, want) {
			t.Errorf("%s lists the findings %v, and findings.json gives %v", subject, got, want)
		}
	}
}

// The sets of the pods hold the states that their names say, and they change nothing else of ok.
func TestTheSetsOfThePodsHoldTheirStates(t *testing.T) {
	ok := load(t, StateOK)
	if o := ok.Images; o.Pods != model.PodsRead || o.Counts.Images != 8 || o.Counts.Changed != 0 || ok.Cluster.Counts.Findings != 1 {
		t.Errorf("ok: pods %q, counts %+v", o.Pods, o.Counts)
	}
	var steady, notChecked, byTagMatch, byDigest, noPack, notStarted, noRepo int
	for _, img := range ok.Images.Images {
		switch img.Status {
		case model.ImageStatusSteady:
			steady++
		case model.ImageStatusNotChecked:
			notChecked++
		}
		if img.Match == model.MatchNameAndTag {
			byTagMatch++
		}
		if img.Match == model.MatchNone {
			noPack++
		}
		if img.ByDigest {
			byDigest++
		}
		for _, d := range img.Digests {
			switch d.Status {
			case model.NotStarted:
				notStarted++
			case model.NoRepoDigest:
				noRepo++
			}
		}
	}
	if steady != 7 || notChecked != 1 || byTagMatch != 1 || noPack < 1 || byDigest != 1 || notStarted != 1 || noRepo != 1 {
		t.Errorf("ok: %d steady, %d not checked, %d by name and tag, %d with no pack, %d by digest, %d never started, %d with no repo digest",
			steady, notChecked, byTagMatch, noPack, byDigest, notStarted, noRepo)
	}
	for _, state := range []State{StateQuiet, StateFirstLoad, StateNoRecords, StateReadError, StateImagesOff} {
		if o := load(t, state).Images; o.Pods != model.PodsOff || o.Error != nil {
			t.Errorf("%s: pods %q, error %v", state, o.Pods, o.Error)
		}
	}
	for state, want := range map[State]model.ImageStatus{StateImages: model.ImageStatusMoved, StateImagesSplit: model.ImageStatusSplit} {
		s := load(t, state)
		img := s.Images.Images[0]
		if img.Ref != testkit.VendorRef || img.Status != want || len(s.Findings.Findings) != 2 || s.Cluster.Counts.Findings != 2 ||
			s.Cluster.Counts.Drift != 1 || s.Images.Counts.Changed != 1 || img.Packs[0].Profile != testkit.GatewayProfile || img.Packs[0].Key != testkit.VendorPack {
			t.Errorf("%s: first image %+v, %d findings, counts %+v", state, img, len(s.Findings.Findings), s.Cluster.Counts)
		}
	}
	// Images and images-split change the findings, the events, and the profile of the image. The off set changes only the
	// pods. The unread set also changes the cluster and the list of what was not checked.
	for _, state := range []State{StateImages, StateImagesSplit} {
		s := load(t, state)
		sameAsOK(t, ok, s, state, &s.Cluster, &s.Findings, &s.Events, &s.Profiles, &s.Images)
		// Apart from the finding of the image and its count, the profiles and the cluster are those of ok.
		profileOf(s, testkit.GatewayProfile).Findings = profileOf(ok, testkit.GatewayProfile).Findings
		s.Cluster.Counts.Findings = ok.Cluster.Counts.Findings
		if !reflect.DeepEqual(s.Profiles, ok.Profiles) || !reflect.DeepEqual(s.Cluster, ok.Cluster) {
			t.Errorf("%s changes more of the profiles or of the cluster of ok than the finding of the image", state)
		}
	}
	off, unread := load(t, StateImagesOff), load(t, StateImagesUnread)
	sameAsOK(t, ok, off, StateImagesOff, &off.Images)
	sameAsOK(t, ok, unread, StateImagesUnread, &unread.Cluster, &unread.Images, &unread.NotChecked)
	row := model.NotChecked{Cause: model.PodsNotRead, Profiles: []string{}, Packs: []string{}}
	if unread.Images.Pods != model.PodsUnread || unread.Images.Error == nil || unread.Images.Error.Kind != docs.KindKubeAPI || unread.Images.Error.Status != 403 ||
		!slices.ContainsFunc(unread.NotChecked.NotChecked, func(r model.NotChecked) bool { return reflect.DeepEqual(r, row) }) ||
		unread.Cluster.Counts.NotChecked != ok.Cluster.Counts.NotChecked+1 || unread.Cluster.Counts.PacksInFull != ok.Cluster.Counts.PacksInFull {
		t.Errorf("images-unread: %+v, counts %+v", unread.Images, unread.Cluster.Counts)
	}
}

// lineCount reads the count of a hunk head. A head with no count means one line.
func lineCount(s string) int {
	if s == "" {
		return 1
	}
	n, _ := strconv.Atoi(s)
	return n
}

// beforeHunk is the problem of a line of a unified text that comes before the first hunk. hunkLines ends the problem of
// a hunk that has more or fewer lines than its head names.
const (
	beforeHunk = "before the first hunk"
	hunkLines  = " hunk does not hold the lines that its head names"
)

// unifiedProblem says what is wrong in a unified text, or it gives "". The text has two header lines,
// and each hunk has as many lines on each side as its head says.
func unifiedProblem(text string) string {
	if text == "" {
		return ""
	}
	lines := strings.Split(strings.TrimSuffix(text, "\n"), "\n")
	if len(lines) < 3 || !strings.HasPrefix(lines[0], "--- a: ") || !strings.HasPrefix(lines[1], "+++ b: ") {
		return "the header lines are missing"
	}
	var old, now, wantOld, wantNow, hunks int
	closed := func() bool { return old == wantOld && now == wantNow }
	for _, l := range lines[2:] {
		if m := testkit.HunkHead.FindStringSubmatch(l); m != nil {
			if hunks > 0 && !closed() {
				return "a" + hunkLines
			}
			hunks, old, now, wantOld, wantNow = hunks+1, 0, 0, lineCount(m[2]), lineCount(m[4])
			continue
		}
		switch {
		case hunks == 0:
			return "a line comes " + beforeHunk
		case strings.HasPrefix(l, "\\ "):
		case strings.HasPrefix(l, "-"):
			old++
		case strings.HasPrefix(l, "+"):
			now++
		case strings.HasPrefix(l, " "):
			old, now = old+1, now+1
		default:
			return "a line has no sign"
		}
	}
	if hunks == 0 || !closed() {
		return "the last" + hunkLines
	}
	return ""
}

// Each text of each set is a unified text that agrees with its hunk heads, so the page can trust it.
func TestEachUnifiedTextOfEachSetAgreesWithItsHunkHeads(t *testing.T) {
	var texts int
	for _, state := range States {
		for _, d := range load(t, state).Diffs {
			all := map[string]string{"values": d.Values.Unified}
			for _, m := range d.Manifests {
				all["manifest "+m.Name] = m.Unified
			}
			for what, text := range all {
				if text != "" {
					texts++
				}
				testkit.NoProblems(t, fmt.Sprintf("%s: %s %s %s of %s", state, d.Profile, d.Key, d.Side, what), []string{unifiedProblem(text)})
			}
		}
	}
	if texts == 0 {
		t.Error("no set holds a text")
	}
	for text, want := range map[string]string{
		"--- a: x\n+++ b: x\n@@ -1,2 +1,2 @@\n a\n-b\n": "the last hunk",
		"--- a: x\n+++ b: x\n@@ -1 +1 @@\n-a\n+b\nc\n":  "no sign",
		"@@ -1 +1 @@\n-a\n+b\n":                         "header lines",
		"--- a: x\n+++ b: x\n-a\n":                      beforeHunk,
	} {
		testkit.FindsProblem(t, fmt.Sprintf("%q", text), []string{unifiedProblem(text)}, want)
	}
	testkit.NoProblems(t, "a good text", []string{unifiedProblem("--- a: x\n+++ b: x\n@@ -0,0 +1,2 @@\n+a\n+b\n" + testkit.NoEOL + "\n")})
}

// The set ok holds text for the values of dex, for its manifest, and for the values of kubernetes. The
// text of the manifests covers the three operations, and one manifest has no end of line.
func TestTheOKSetHoldsTheTextOfTheViewer(t *testing.T) {
	s := load(t, StateOK)
	find := func(profile, key string, side model.Side) api.PackDiff {
		for _, d := range s.Diffs {
			if d.Profile == profile && d.Key == key && d.Side == side {
				return d
			}
		}
		t.Fatalf(testkit.NoDiff, profile, key, side)
		return api.PackDiff{}
	}
	dex := find(testkit.DexProfile, testkit.DexKey, model.SidePublished)
	if !strings.HasPrefix(dex.Values.Unified, testkit.DexValuesHead+"@@ -15,8 +15,8 @@\n") ||
		len(dex.Manifests) != 1 || dex.Manifests[0].Name != "fred-realm-config" || !strings.Contains(dex.Manifests[0].Unified, "+  sessionIdleMinutes: \"480\"\n") {
		t.Errorf("the text of dex: %+v", dex)
	}
	if k := find(testkit.BaseProfile, testkit.KubernetesKey, model.SideNewer); strings.Count(k.Values.Unified, "\n@@ ") != 3 {
		t.Errorf(testkit.KubernetesValues+" hold %d hunks, want 3", strings.Count(k.Values.Unified, "\n@@ "))
	}
	ops := map[string]bool{}
	var noEnd bool
	for _, m := range find(testkit.DexProfile, testkit.DexKey, model.SideNewer).Manifests {
		ops[m.Op] = true
		noEnd = noEnd || strings.Contains(m.Unified, "\n"+testkit.NoEOL+"\n")
	}
	if !ops["added"] || !ops["removed"] || !noEnd {
		t.Errorf("the manifests of the newer side of dex: ops %v, no end of line %v", ops, noEnd)
	}
}

// The set text-too-large is ok with two packs that keep no text, and the flag says so.
func TestTheSetTextTooLargeDropsTheTextOfTwoPacks(t *testing.T) {
	ok, big := load(t, StateOK), load(t, StateTextTooLarge)
	if len(ok.Diffs) != len(big.Diffs) {
		t.Fatalf("%d diffs, want %d", len(big.Diffs), len(ok.Diffs))
	}
	var dropped int
	for i, d := range big.Diffs {
		if !d.TextTooLarge {
			if !reflect.DeepEqual(d, ok.Diffs[i]) {
				t.Errorf("the diff %s %s %s differs from ok", d.Profile, d.Key, d.Side)
			}
			continue
		}
		dropped++
		if d.Values.Unified != "" || len(d.Manifests) != len(ok.Diffs[i].Manifests) {
			t.Errorf("the diff %s %s %s keeps some text", d.Profile, d.Key, d.Side)
		}
		for _, m := range d.Manifests {
			if m.Unified != "" {
				t.Errorf("the manifest %s keeps its text", m.Name)
			}
		}
	}
	if dropped != 2 {
		t.Errorf("%d diffs drop the text, want 2", dropped)
	}
	for _, d := range ok.Diffs {
		if d.TextTooLarge {
			t.Errorf("ok drops the text of %s %s %s", d.Profile, d.Key, d.Side)
		}
	}
}

// movesOf lists the moves of the Newer table: the profile, the key of the pack, and the newest version.
func movesOf(s *Set) []model.Answer {
	var out []model.Answer
	for _, p := range s.Profiles.Profiles {
		for _, k := range p.Packs {
			if k.Newer != "" {
				out = append(out, model.Answer{Profile: model.Subject(p.Name, p.Version), Key: k.Key, Newest: k.Newer})
			}
		}
	}
	return out
}

// moveOf gives the index of the move of the Newer table that an answer is about, or -1.
func moveOf(moves []model.Answer, a model.Answer) int {
	return slices.IndexFunc(moves, func(m model.Answer) bool { return m.Profile == a.Profile && m.Key == a.Key })
}

// notAMove is the failure of a check of an answer or a reply that is not about a move of the Newer table. clickGave is the
// failure of a check of a click and of the answers that the set holds after it.
const (
	notAMove  = "the %s for %s is not about a move of the table"
	clickGave = "the %s gave %+v and the set holds %d answers"
)

// isMove says whether an answer is about a move of the Newer table, to the newest version of the row.
func isMove(moves []model.Answer, a model.Answer) bool {
	i := moveOf(moves, a)
	return i >= 0 && moves[i].Newest == a.Newest
}

// The set asks holds one answer of each verdict, for three different moves of the Newer table, and it
// changes nothing else of ok. A reply of ok is about a move of the table too.
func TestTheSetAsksHoldsOneAnswerOfEachVerdict(t *testing.T) {
	ok, asks := load(t, StateOK), load(t, StateAsks)
	if len(ok.Asks.Asks) != 0 {
		t.Errorf("ok holds %d answers", len(ok.Asks.Asks))
	}
	moves := movesOf(asks)
	if len(moves) != 10 {
		t.Fatalf("%d moves in the table", len(moves))
	}
	got := map[model.Verdict]model.Answer{}
	seen := map[string]bool{}
	for _, a := range asks.Asks.Asks {
		got[a.Verdict] = a
		seen[a.Profile+" "+a.Key] = true
		if !isMove(moves, a) {
			t.Errorf(notAMove, "answer", a.Profile+" "+a.Key+" "+a.Newest)
		}
	}
	if len(got) != 3 || len(seen) != 3 {
		t.Fatalf("the verdicts are %v on %d moves, want 3 and 3", got, len(seen))
	}
	refuses := got[model.VerdictRefuses]
	if len(refuses.Refusals) != 1 || refuses.Refusals[0].Code != testkit.CodeDependency || refuses.Refusals[0].Message == "" ||
		len(refuses.Refusals[0].Clusters) == 0 || refuses.Status != 0 {
		t.Errorf("the refusal %+v", refuses)
	}
	if a := got[model.VerdictNoAnswer]; a.Status != 403 || len(a.Refusals) != 0 {
		t.Errorf("the answer that failed %+v", a)
	}
	if a := got[model.VerdictNoError]; a.Status != 0 || len(a.Refusals) != 0 {
		t.Errorf("the answer with no error %+v", a)
	}
	for _, r := range asks.Replies.Asks {
		if !isMove(moves, r) {
			t.Errorf(notAMove, "reply", r.Profile+" "+r.Key+" "+r.Newest)
		}
	}
	if len(ok.Replies.Asks) == 0 || len(ok.Replies.Asks) >= len(moves) {
		t.Errorf("ok holds %d replies for %d moves: a move with no reply must stay", len(ok.Replies.Asks), len(moves))
	}
	sameAsOK(t, ok, asks, StateAsks, &asks.Asks)
}

// The set update-checks holds the answers of the set asks, each with the checks of the update that strata gives beside
// it. It changes nothing else of ok. The registry gained kubernetes 1.37.0 after the versions cycle. The answer of that
// move is for 1.37.0. The move from the pin of the row skips a minor version to the newest version of the row.
func TestTheSetUpdateChecksHoldsEachCheckOfStrataBesideAnAnswer(t *testing.T) {
	ok, asks, checks := load(t, StateOK), load(t, StateAsks), load(t, StateUpdateChecks)
	moves := movesOf(checks)
	if len(checks.Asks.Asks) != len(asks.Asks.Asks) {
		t.Fatalf("%s holds %d answers, and asks %d", StateUpdateChecks, len(checks.Asks.Asks), len(asks.Asks.Asks))
	}
	var skips, variables int
	for i, a := range checks.Asks.Asks {
		held := asks.Asks.Asks[i]
		if a.Profile != held.Profile || a.Key != held.Key || a.Verdict != held.Verdict || a.Status != held.Status || !reflect.DeepEqual(a.Refusals, held.Refusals) {
			t.Errorf("the answer %+v is not the answer %+v of asks", a, held)
		}
		row := moveOf(moves, a)
		if row < 0 {
			t.Fatalf(notAMove, "answer", a.Profile+" "+a.Key)
		}
		if a.UpdateChecks == nil {
			t.Fatalf("the answer for %s %s holds no check", a.Profile, a.Key)
		}
		if s := a.UpdateChecks.SkippedMinor; s != nil {
			skips++
			if a.Key != testkit.KubernetesKey || s.To != a.Newest || s.NextStep != moves[row].Newest || a.Newest == moves[row].Newest {
				t.Errorf("the skip %+v of %s %s, the row gives %s", s, a.Profile, a.Key, moves[row].Newest)
			}
		} else if !isMove(moves, a) {
			t.Errorf("the answer for %s %s is for %s, and the row for %s", a.Profile, a.Key, a.Newest, moves[row].Newest)
		}
		if v := a.UpdateChecks.RequiredVariables; v != nil {
			variables += len(v.Names)
			if v.Code != testkit.CodeVariable || len(v.Names) == 0 || !slices.IsSorted(v.Names) {
				t.Errorf("the variables %+v of %s %s", v, a.Profile, a.Key)
			}
		}
	}
	if skips != 1 || variables != 3 {
		t.Errorf("%d skips and %d variables, want 1 and 3", skips, variables)
	}
	sameAsOK(t, ok, checks, StateUpdateChecks, &checks.Asks)
}

// The set profile-checks holds the checks of strata on the move of two profiles (#897). It changes nothing of ok but the
// profiles, the newer rows, the counts, the replies, and the diffs of kubernetes. The versions cycle read kubernetes 1.37.0.
// So the row of the pack, the move of barney-base, the reply for the pack, and the two sides of the move agree on it. The
// skip of the move of a profile has no next step, because the compare reads no registry.
func TestTheSetProfileChecksHoldsEachCheckOnTheMoveOfAProfile(t *testing.T) {
	ok, checks := load(t, StateOK), load(t, StateProfileChecks)
	moves := movesOf(checks)
	var versions, skips, variables int
	for _, p := range checks.Profiles.Profiles {
		n := p.NewerVersion
		if n == nil {
			continue
		}
		versions++
		subject := model.Subject(p.Name, p.Version)
		if n.Move == nil || n.Move.UpdateChecks == nil {
			t.Fatalf("the move of %s holds no check", subject)
		}
		if s := n.Move.UpdateChecks.SkippedMinor; s != nil {
			skips++
			i := slices.IndexFunc(n.Move.Packs, func(q model.MovePack) bool { return q.Key == testkit.KubernetesKey })
			row := moveOf(moves, model.Answer{Profile: subject, Key: testkit.KubernetesKey})
			if i < 0 || row < 0 || s.From != n.Move.Packs[i].From || s.To != n.Move.Packs[i].To || s.To != moves[row].Newest || s.NextStep != "" {
				t.Errorf("the skip %+v of %s", s, subject)
			}
			newer := slices.IndexFunc(checks.Newer.Newer, func(r model.Newer) bool { return r.Name == s.Pack })
			if newer < 0 || checks.Newer.Newer[newer].Newest != s.To {
				t.Errorf("the newer row of %s does not move to %s", s.Pack, s.To)
			}
		}
		if v := n.Move.UpdateChecks.RequiredVariables; v != nil {
			variables += len(v.Names)
			if v.Code != testkit.CodeVariable || len(v.Names) == 0 || !slices.IsSorted(v.Names) {
				t.Errorf("the variables %+v of %s", v, subject)
			}
		}
	}
	if versions != checks.Cluster.Counts.NewerProfileVersions || skips != 1 || variables != 3 {
		t.Errorf("%d newer profile versions, and the counts give %d; %d skips and %d variables, want 1 and 3",
			versions, checks.Cluster.Counts.NewerProfileVersions, skips, variables)
	}
	for _, a := range checks.Replies.Asks {
		if !isMove(moves, a) {
			t.Errorf(notAMove, "reply", a.Profile+" "+a.Key)
		}
	}
	sameAsOK(t, ok, checks, StateProfileChecks, &checks.Profiles, &checks.Newer, &checks.Cluster, &checks.Replies, &checks.Diffs)
	// The side newer of kubernetes moves to 1.37.0, and the side newest of barney-base holds that move. Each other diff is that of ok.
	notKubernetes := func(ds []api.PackDiff) []api.PackDiff {
		return slices.DeleteFunc(slices.Clone(ds), func(d api.PackDiff) bool { return d.Profile == testkit.BaseProfile && d.Key == testkit.KubernetesKey })
	}
	if !reflect.DeepEqual(notKubernetes(checks.Diffs), notKubernetes(ok.Diffs)) || len(checks.Diffs) != len(ok.Diffs)+1 {
		t.Errorf("%s holds %d diffs, and changes a diff of ok that is not of kubernetes", StateProfileChecks, len(checks.Diffs))
	}
}

// A click gives the answer that the set holds. A move with no answer gets its reply, and the set keeps
// it. A request that failed gets its reply, and a move with no reply is not found.
func TestAClickOnAMoveGivesItsReplyAndTheSetKeepsIt(t *testing.T) {
	ctx := context.Background()
	const dex, csi, longhorn = testkit.DexProfile, testkit.BaseProfile, testkit.LonghornProfile
	s := load(t, StateOK)
	a, found, err := s.Ask(ctx, dex, testkit.DexKey)
	if err != nil || !found || a.Verdict != model.VerdictNoError || a.Newest != "2.44.0" {
		t.Fatalf("the first click gave %+v, %v, %v", a, found, err)
	}
	if got := s.Answers(); len(got) != 1 || !reflect.DeepEqual(got[0], a) {
		t.Errorf("the set holds %+v after the click", got)
	}
	if again, found, _ := s.Ask(ctx, dex, testkit.DexKey); !found || !reflect.DeepEqual(again, a) || len(s.Answers()) != 1 {
		t.Errorf(clickGave, "second click", again, len(s.Answers()))
	}
	// A reply that is a request that failed: the next click asks again, and the set keeps one entry.
	failed, found, _ := s.Ask(ctx, csi, testkit.CSIKey)
	if !found || failed.Verdict != model.VerdictNoAnswer || failed.Status != 403 {
		t.Fatalf("the click on a move with a failed reply gave %+v", failed)
	}
	if again, found, _ := s.Ask(ctx, csi, testkit.CSIKey); !found || !reflect.DeepEqual(again, failed) || len(s.Answers()) != 2 {
		t.Errorf(clickGave, "next click", again, len(s.Answers()))
	}
	if a, found, err := s.Ask(ctx, longhorn, testkit.LonghornKey); found || err != nil || a.Profile != "" || len(s.Answers()) != 2 {
		t.Errorf("a move with no reply gave %+v, %v, %v", a, found, err)
	}
	if _, found, _ := load(t, StateReadError).Ask(ctx, dex, testkit.DexKey); found {
		t.Error("a set with no replies found a move")
	}

	// The set asks holds a request that failed for dex: a click asks again, and the reply replaces the entry.
	held := load(t, StateAsks)
	if got := held.Answers(); len(got) != 3 {
		t.Fatalf("asks holds %d answers", len(got))
	}
	if refused, found, _ := held.Ask(ctx, testkit.GatewayProfile, testkit.TraefikKey); !found || refused.Verdict != model.VerdictRefuses {
		t.Errorf("a held answer gave %+v", refused)
	}
	again, found, _ := held.Ask(ctx, dex, testkit.DexKey)
	if !found || again.Verdict != model.VerdictNoError || len(held.Answers()) != 3 {
		t.Errorf(clickGave, "click on the failed request", again, len(held.Answers()))
	}
	for _, a := range held.Answers() {
		if a.Profile == dex && a.Verdict != model.VerdictNoError {
			t.Errorf("the set keeps the old answer %+v", a)
		}
	}
}

// Clicks come together: the dev server takes each request in its own goroutine.
func TestClicksThatComeTogetherLeaveOneAnswerForEachMove(t *testing.T) {
	s := load(t, StateOK)
	moves := movesOf(s)
	var wg sync.WaitGroup
	for i := 0; i < 40; i++ {
		wg.Add(1)
		go func(m model.Answer) {
			defer wg.Done()
			_, _, _ = s.Ask(context.Background(), m.Profile, m.Key)
			_ = s.Answers()
		}(moves[i%len(moves)])
	}
	wg.Wait()
	if got, want := len(s.Answers()), len(s.Replies.Asks); got != want {
		t.Errorf("the set holds %d answers, want %d", got, want)
	}
}

// The routes: a POST with the header of the page gives the reply, and /v1/asks lists it after, as testkit.AskFlow
// checks.
func TestThePostOfTheAskRouteGivesTheReplyAndTheListShowsIt(t *testing.T) {
	s := load(t, StateOK)
	h := (&api.Server{Source: s}).Handler()
	answer := func(rec *httptest.ResponseRecorder) (int, string) { return rec.Code, rec.Body.String() }
	post := func(path string, page bool) (int, string) {
		site := ""
		if page {
			site = testkit.SameOrigin
		}
		return answer(testkit.Serve(h, http.MethodPost, path, testkit.LoopbackHost, site))
	}
	testkit.AskFlow(t, func(path string) (int, string) { return answer(testkit.Get(h, path)) }, post)
}

// The set alerts holds rules in each state. Their states are those that the engine gives for the findings
// and the newer versions of the set ok, when each message went at once and the digest went a moment ago.
// So the page shows what the observer can show.
func TestTheStatesOfTheRulesInTheSetAlertsAreThoseOfTheEngine(t *testing.T) {
	s := load(t, StateAlerts)
	v := s.AlertRules
	channels := map[string]map[string]string{}
	for _, name := range v.Channels {
		channels[name] = map[string]string{"urlFile": "f"}
	}
	list, _ := testkit.Plain(t, v.Rules).([]any)
	for _, r := range list {
		delete(r.(map[string]any), "state")
	}
	file := testkit.MustJSON(t, map[string]any{"channels": channels, "rules": list})
	parsed, err := alert.Parse(file)
	if err != nil {
		t.Fatalf("the rules of the set do not parse: %v", err)
	}
	if got := parsed.Names(); !slices.Equal(got, v.Channels) {
		t.Errorf("the channels of the set are %v, and the rules name %v", v.Channels, got)
	}
	engine := alert.New(parsed, nil, testkit.DigestEvery, nil)
	store := alert.NewStore()
	recent := Reference
	store.DigestAt = &recent
	subjects := alert.SubjectsOf(s.Summary())
	engine.Plan(&store, subjects, alert.Known{Content: true, Newer: true}, nil, s.Cluster.Cluster.Name, Reference)
	queue := slices.Clone(store.Outbox)
	store.Settle(queue, slices.Repeat([]bool{true}, len(queue)), Reference)
	want := engine.View(store, subjects, s.Cluster.Cluster.Name, Reference)
	testkit.SamePlain(t, "the view of the set", v, want)
	seen := map[alert.State]bool{}
	for _, r := range v.Rules {
		seen[r.State] = true
	}
	if len(seen) != 4 {
		t.Errorf("the set shows %d of the four states", len(seen))
	}
}

func TestTheSetAlertsUnsetIsAnObserverStartedWithoutAlerts(t *testing.T) {
	testkit.SamePlain(t, "the alerts of the set", load(t, StateAlertsUnset).AlertRules, alert.Unset())
}
