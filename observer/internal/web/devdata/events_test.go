package devdata

import (
	"maps"
	"path"
	"slices"
	"strings"
	"testing"
	"time"

	"github.com/como-technologies/strata/observer/internal/model"
)

// allSets gives the set of each state, and of each cluster of each set of clusters, by the path of its directory. A test
// reads them in the order of the paths, so that its failures come in one order.
func allSets(t *testing.T) map[string]*Set {
	t.Helper()
	out := map[string]*Set{}
	for _, state := range States {
		out[string(state)] = load(t, state)
	}
	for _, state := range SetStates {
		for uid, m := range loadSet(t, state).Members {
			out[path.Join(string(state), dirMembers, uid)] = m
		}
	}
	return out
}

// Each event of a drift names a finding of its set. The profile of the finding is its object, and the kind of the finding
// gives its reason. Its message is the sentence of that kind.
func TestTheMessageOfEachEventOfADriftIsTheSentenceOfTheKindOfItsFinding(t *testing.T) {
	all := allSets(t)
	for _, name := range slices.Sorted(maps.Keys(all)) {
		s := all[name]
		for _, e := range s.Events.Events {
			if e.Type != model.EventDrift {
				continue
			}
			i := slices.IndexFunc(s.Findings.Findings, func(f model.Finding) bool { return f.Profile == e.Object && f.Kind.Reason() == e.Reason })
			if i < 0 {
				t.Errorf("%s: the event %s of %s names no finding of the set", name, e.Reason, e.Object)
				continue
			}
			if want := s.Findings.Findings[i].Kind.Sentence(); e.Message != want {
				t.Errorf("%s: the event %s of %s says %q, and the model writes %q", name, e.Reason, e.Object, e.Message, want)
			}
		}
	}
}

// listing gives the time, the object, and the message of an event of a newer version, in one line.
func listing(at, object, message string) string {
	return at + " " + object + ": " + message
}

// The events of a newer version of a set are the events that the model gives for the rows of newer.json. Each row that is
// new gives one event at the time of its listing. The object names the profiles of the row, and the message is the sentence
// of the listing.
func TestTheEventsOfANewerVersionAreTheEventsOfTheNewRowsOfTheSet(t *testing.T) {
	all := allSets(t)
	for _, name := range slices.Sorted(maps.Keys(all)) {
		s := all[name]
		var got, want []string
		for _, e := range s.Events.Events {
			if e.Reason == model.ReasonNewVersion {
				got = append(got, listing(e.Time.UTC().Format(time.RFC3339), e.Object, e.Message))
			}
		}
		for _, r := range s.Newer.Newer {
			if r.New {
				want = append(want, listing(r.Listed, strings.Join(r.Profiles, ", "), model.ListedSentence(r.Name, r.Newest)))
			}
		}
		slices.Sort(got)
		slices.Sort(want)
		if !slices.Equal(got, want) {
			t.Errorf("%s: the events of a newer version are %q, and the model gives %q", name, got, want)
		}
	}
}
