package devdata

import (
	"fmt"
	"maps"
	"net/http"
	"reflect"
	"slices"
	"testing"

	"github.com/como-technologies/strata/observer/internal/api"
	"github.com/como-technologies/strata/observer/internal/docs"
	"github.com/como-technologies/strata/observer/internal/model"
	"github.com/como-technologies/strata/observer/internal/testkit"
)

// diffOf finds the diff of the side of the pack key of the profile in the set.
func diffOf(s *Set, profile, key string, side model.Side) (api.PackDiff, bool) {
	i := slices.IndexFunc(s.Diffs, func(d api.PackDiff) bool { return d.Profile == profile && d.Key == key && d.Side == side })
	if i < 0 {
		return api.PackDiff{}, false
	}
	return s.Diffs[i], true
}

// changeOf gives the two values of the field of the build of a diff, or nothing when the field is the same on both sides.
func changeOf(d api.PackDiff, field string) []string {
	for _, b := range d.Build {
		if b.Field == field {
			return []string{b.A, b.B}
		}
	}
	return nil
}

// agrees adds a problem to out when got is not want. what names the part of the diff.
func agrees(out *[]string, what string, got, want any) {
	if !reflect.DeepEqual(got, want) {
		*out = append(*out, fmt.Sprintf("%s: the diff gives %v, want %v", what, got, want))
	}
}

// fromRecord adds a problem to out when the build of the diff d starts at another digest than the pack k of the record. A
// build with the same digest on both sides gives no digest to compare.
func fromRecord(out *[]string, k model.Pack, d api.PackDiff) {
	if digest := changeOf(d, api.BuildUpstream); digest != nil {
		agrees(out, "the digest of the record", digest[0], k.Upstream)
	}
}

// rowProblems lists each part of the diff d of the side newer that differs from the row r of the move. It also compares the
// build with the pack k of the record. The model makes the row and the diff from one compare of the two versions of the
// pack. The side a of that compare is the version that the record pins. No pack of the test data changed in Palette after
// its record, so the side a holds the digest of the record.
func rowProblems(r model.Newer, k model.Pack, d api.PackDiff) []string {
	var out []string
	agrees(&out, "the flags", d.Flags, r.Flags)
	agrees(&out, "the level of the impact", d.Impact.Level, r.Impact)
	if r.ImpactText != "" {
		agrees(&out, "the words of the impact", d.Impact.Text, r.ImpactText)
	}
	fold := model.Fold{Settings: len(d.Values.Settings), Follows: len(d.Values.FollowsTheVersion), Repeats: len(d.Values.RepeatsTheLists)}
	agrees(&out, "the fold", fold, r.Fold)
	agrees(&out, "the image changes", len(d.ImageChanges), r.Images)
	agrees(&out, "the chart changes", len(d.ChartChanges), r.Charts)
	agrees(&out, "the version", changeOf(d, api.BuildVersion), []string{r.Version, r.Newest})
	fromRecord(&out, k, d)
	return out
}

// movePackProblems lists each part of the diff d of the side newest that differs from the pack p of the move of a profile.
// It also compares the build with the pack k of the record, because the side a of the move is the record.
func movePackProblems(p model.MovePack, k model.Pack, d api.PackDiff) []string {
	var out []string
	agrees(&out, "the status", d.Status, p.Status)
	agrees(&out, "the flags", d.Flags, p.Flags)
	values := len(d.Values.Settings)+len(d.Values.FollowsTheVersion)+len(d.Values.RepeatsTheLists) > 0
	agrees(&out, "a change of the values", values, p.ValuesChanged)
	var version []string
	if p.From != p.To && p.From != "" && p.To != "" {
		version = []string{p.From, p.To}
	}
	agrees(&out, "the version", changeOf(d, api.BuildVersion), version)
	fromRecord(&out, k, d)
	return out
}

// compareFailed says that Not checked names the move of the pack key of the profile with the cause pin-error.
func compareFailed(s *Set, profile, key string) bool {
	return slices.ContainsFunc(s.NotChecked.NotChecked, func(r model.NotChecked) bool {
		return r.Cause == model.PinError && slices.Contains(r.Profiles, profile) && slices.Contains(r.Packs, key)
	})
}

// The page asks the detail route for the side newer of each pack with a newer version. It also asks for the side newest
// of each pack of the move of a profile. In each set, the route answers 200 with the diff that the model gives.
//
// The model makes the row of a newer version and the diff of its side newer from one compare. So the diff has the flags,
// the impact, the counts, and the versions of the row. The diff of the side newest has the status, the flags, and the
// versions of the pack of the move. The build of each side starts at the digest of the record. A move that strata could
// not compare has the cause pin-error and no counts. The route answers 502 for it, as a real observer does when the
// compare fails again.
func TestTheDetailRouteAnswersEachMoveOfEachSetWithTheDiffOfTheModel(t *testing.T) {
	all := allSets(t)
	var newer, newest, failed int
	for _, name := range slices.Sorted(maps.Keys(all)) {
		s := all[name]
		h := (&api.Server{Source: s}).Handler()
		// answers fails when the route of the side does not give the status want.
		answers := func(profile, key string, side model.Side, want int) {
			t.Helper()
			if code := testkit.Get(h, testkit.DiffPath(profile, key, string(side))).Code; code != want {
				t.Errorf("%s: the side %s of %s %s gave %d, want %d", name, side, profile, key, code, want)
			}
		}
		for _, r := range s.Newer.Newer {
			for _, subject := range r.Profiles {
				x := profileOf(s, subject)
				i := -1
				if x != nil {
					i = slices.IndexFunc(x.Packs, func(k model.Pack) bool {
						return k.Name == r.Name && k.Version == r.Version && k.Registry == r.Registry
					})
				}
				if i < 0 {
					t.Errorf("%s: the row of %s names %s, which holds no such pack", name, r.Name, subject)
					continue
				}
				key := x.Packs[i].Key
				if compareFailed(s, subject, key) {
					failed++
					answers(subject, key, model.SideNewer, http.StatusBadGateway)
					continue
				}
				newer++
				answers(subject, key, model.SideNewer, http.StatusOK)
				d, ok := diffOf(s, subject, key, model.SideNewer)
				if !ok {
					t.Errorf("%s: "+testkit.NoDiff, name, subject, key, model.SideNewer)
					continue
				}
				testkit.NoProblems(t, fmt.Sprintf("%s: the side newer of %s %s", name, subject, key), rowProblems(r, x.Packs[i], d))
			}
		}
		for _, x := range s.Profiles.Profiles {
			if x.NewerVersion == nil || x.NewerVersion.Move == nil {
				continue
			}
			subject := model.Subject(x.Name, x.Version)
			for _, p := range x.NewerVersion.Move.Packs {
				// The page shows a pack of the record. A pack that only the newest version holds has no page.
				i := slices.IndexFunc(x.Packs, func(k model.Pack) bool { return k.Key == p.Key })
				if i < 0 {
					continue
				}
				newest++
				answers(subject, p.Key, model.SideNewest, http.StatusOK)
				d, ok := diffOf(s, subject, p.Key, model.SideNewest)
				if !ok {
					t.Errorf("%s: "+testkit.NoDiff, name, subject, p.Key, model.SideNewest)
					continue
				}
				testkit.NoProblems(t, fmt.Sprintf("%s: the side newest of %s %s", name, subject, p.Key), movePackProblems(p, x.Packs[i], d))
			}
		}
	}
	if newer == 0 || newest == 0 || failed == 0 {
		t.Errorf("%d sides newer, %d sides newest, and %d moves that strata could not compare", newer, newest, failed)
	}
}

// The checks of a diff against its move find each part that differs.
func TestTheChecksOfADiffFindEachPartThatDiffersFromItsMove(t *testing.T) {
	row := model.Newer{Version: "1.0.0", Newest: "1.1.0", Move: model.Move{Impact: "in-place", ImpactText: "words", Flags: []string{docs.FlagIdentity},
		Fold: model.Fold{Settings: 1}, Images: 1, Charts: 1}}
	diff := api.PackDiff{Flags: []string{docs.FlagAuthored}, Impact: docs.Impact{Level: "repave", Text: "other words"},
		Build: []api.BuildChange{{Field: api.BuildVersion, A: "1.0.0", B: "1.2.0"}, {Field: api.BuildUpstream, A: "sha256:a", B: "sha256:b"}}}
	record := model.Pack{Version: "1.0.0", Upstream: "sha256:r"}
	got := rowProblems(row, record, diff)
	for _, want := range []string{"the flags", "the level of the impact", "the words of the impact", "the fold", "the image changes", "the chart changes", "the version", "the digest of the record"} {
		testkit.FindsProblem(t, "a diff that differs from its row", got, want)
	}
	pack := model.MovePack{Status: docs.PackChanged, From: "1.0.0", To: "1.0.0", Flags: []string{docs.FlagAuthored}, ValuesChanged: true}
	got = movePackProblems(pack, record, api.PackDiff{Status: docs.PackAdded, Flags: []string{}, Build: diff.Build})
	for _, want := range []string{"the status", "the flags", "a change of the values", "the version", "the digest of the record"} {
		testkit.FindsProblem(t, "a diff that differs from the pack of its move", got, want)
	}
	var none []string
	fromRecord(&none, model.Pack{Upstream: "sha256:a"}, diff)
	fromRecord(&none, record, api.PackDiff{Build: diff.Build[:1]})
	testkit.NoProblems(t, "a build that starts at the digest of the record, or that keeps its digest", none)
}
