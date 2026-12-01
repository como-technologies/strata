package model

import (
	"crypto/sha256"
	"encoding/hex"
	"maps"
	"slices"
	"strconv"
	"strings"
	"time"

	"github.com/como-technologies/strata/observer/internal/docs"
)

// idLength is the number of hex digits in the id of a finding.
const idLength = 16

// FindingID is the first 16 hex digits of the SHA-256 of the kind and the subject.
func FindingID(kind Kind, subject string) string {
	return shortID(string(kind), subject)
}

// shortID is the first 16 hex digits of the SHA-256 of a word and a subject. It makes the id of a
// finding and the id of an image in the state.
func shortID(word, subject string) string {
	sum := sha256.Sum256([]byte(word + "\n" + subject))
	return hex.EncodeToString(sum[:])[:idLength]
}

// FindingsOf gives one finding for each cause, in the order of the profile and the kind. The
// severity is a table in the page, and a finding never lowers a drift. It leaves the times empty.
// first holds the first digest of each image by ImageKey: the image findings read it.
func FindingsOf(c Content, first map[string]string) []Finding {
	out := []Finding{}
	for _, r := range c.Records {
		for _, f := range recordFindings(r) {
			f.ReBaselineNeeded = ReBaselineNeeded(r.Doc.Tool.Version, c.Strata)
			out = append(out, f)
		}
	}
	// A finding of the pods says nothing about a record, so a new version of strata does not move it.
	out = append(out, imageFindings(c, first)...)
	if c.Member != "" {
		for i := range out {
			out[i].ID = c.findingID(out[i].Kind, out[i].Profile)
		}
	}
	sortFindings(out)
	return out
}

// findingID gives the id of a finding of a profile of the content. With no set, it is the id of the kind and the
// profile, name@version. In a set, two projects can hold one name and version with two uids, and two clusters can run
// one profile version. So the id holds the uid of the cluster and the uid of the record of the profile.
func (c Content) findingID(kind Kind, subject string) string {
	if c.Member == "" {
		return FindingID(kind, subject)
	}
	uid := subject
	if r, ok := c.recordOf(subject); ok && r.Doc.Source.UID != "" {
		uid = r.Doc.Source.UID
	}
	return FindingID(kind, c.Member+"/"+uid)
}

// sortFindings puts the findings in the order of the profile and the kind.
func sortFindings(out []Finding) {
	slices.SortStableFunc(out, func(a, b Finding) int {
		if c := strings.Compare(a.Profile, b.Profile); c != 0 {
			return c
		}
		return strings.Compare(string(a.Kind), string(b.Kind))
	})
}

// KeptFinding is what the state keeps of a finding between two runs: its first and last sight, its kind,
// its profile, and its packs. These are the names that the summary shows, and no value. A finding of the
// pods keeps no image reference. An observer of 0.35.0 and before writes the first sight only.
type KeptFinding struct {
	FirstSeen time.Time `json:"firstSeen"`
	LastSeen  time.Time `json:"lastSeen"`
	Kind      Kind      `json:"kind,omitempty"`
	Profile   string    `json:"profile,omitempty"`
	Packs     []string  `json:"packs,omitempty"`
}

// Keep gives what the state keeps of a finding of the content of at. first is the first sight that the
// state holds, or the zero time for a new finding.
func Keep(f Finding, first, at time.Time) KeptFinding {
	at = utc(at)
	if first.IsZero() {
		first = at
	}
	return KeptFinding{FirstSeen: first, LastSeen: at, Kind: f.Kind, Profile: f.Profile, Packs: slices.Clone(f.Packs)}
}

// keptFindings gives the findings that the state keeps. No check of this process read them now, so each one is
// unread, and none clears until a check proves it. A finding with no kind, from an older state, is not here. Each
// finding keeps its id of the state, which holds the uid of the cluster in a set.
func keptFindings(kept map[string]KeptFinding) []Finding {
	out := []Finding{}
	for id, k := range kept {
		if k.Kind == "" {
			continue
		}
		f := newFinding(k.Kind, k.Profile, slices.Clone(k.Packs), "")
		f.ID = id
		f.FirstSeen, f.LastSeen, f.Unread = utc(k.FirstSeen), utc(k.LastSeen), true
		out = append(out, f)
	}
	sortFindings(out)
	return out
}

// heldFindings gives the findings that the state keeps, that the content cannot clear, and that given does not hold.
// After a restart, the memory holds no last answer of a part that the cycle could not read. So the finding of that
// part comes from the state.
func heldFindings(c Content, kept map[string]KeptFinding, given []Finding) []Finding {
	held := map[string]KeptFinding{}
	for id := range Held(c, slices.Collect(maps.Keys(kept))) {
		if k, ok := kept[id]; ok && !slices.ContainsFunc(given, func(f Finding) bool { return f.ID == id }) {
			held[id] = k
		}
	}
	return keptFindings(held)
}

// recordFindings reads the `verify` row and the `compare` of one record.
func recordFindings(r Record) []Finding {
	subject := r.subject()
	var published *Finding
	if r.Row != nil && r.Row.Status == docs.VerifyDrifted {
		f := publishedFinding(subject, *r.Row)
		published = &f
	}
	var out []Finding
	if d := r.Cluster.Diff; r.Cluster.Runs && d != nil {
		if !d.Same && !d.SameContent {
			f := newFinding(ClusterDiffers, subject, changedKeys(*d), d.Summary.MaxImpact)
			// One edit that reached the cluster is one cause. The roots tell it.
			if published != nil && published.Kind == PublishedChanged && r.Row.RootLive != "" && r.Row.RootLive == d.RootB {
				published.AlsoOnCluster = true
			} else {
				out = append(out, f)
			}
		}
		if len(d.ImageIDsChanged) > 0 {
			keys := make([]string, 0, len(d.ImageIDsChanged))
			for _, k := range d.ImageIDsChanged {
				keys = append(keys, k.Key)
			}
			out = append(out, newFinding(ImageIDChanged, subject, keys, d.Summary.MaxImpact))
		}
	}
	if published != nil {
		out = append(out, *published)
	}
	return out
}

func publishedFinding(subject string, row docs.VerifyRow) Finding {
	impact := row.MaxImpact
	var v *docs.Verify
	var keys []string
	if row.Diff != nil {
		v = row.Diff.Verify
		keys = changedKeys(*row.Diff)
		if impact == "" {
			impact = row.Diff.Summary.MaxImpact
		}
	}
	kind := PublishedChanged
	switch {
	case v != nil && v.OverwrittenBy != "":
		kind = Overwritten
	case v != nil && v.RenamedTo != "":
		kind = Renamed
	case v != nil && v.Gone:
		kind = Gone
	}
	f := newFinding(kind, subject, nil, impact)
	if kind == PublishedChanged {
		f.Packs = keys
	}
	if v != nil {
		f.Who = append(f.Who, v.Who...)
		f.WhoUnread = v.WhoError != ""
	}
	return f
}

func newFinding(kind Kind, subject string, packs []string, impact string) Finding {
	if packs == nil {
		packs = []string{}
	}
	return Finding{ID: FindingID(kind, subject), Kind: kind, Profile: subject, Packs: packs, Impact: impact, Who: []docs.Who{}}
}

// changedKeys lists the packs that a diff holds as changed, added, or removed.
func changedKeys(d docs.Diff) []string {
	keys := []string{}
	for _, p := range d.Packs {
		if p.Status != docs.PackUnchanged {
			keys = append(keys, p.Key)
		}
	}
	return keys
}

// ReBaselineNeeded says that the minor version of the strata that wrote a record is lower than the
// minor version of the binary. A new minor version can move a root with no change of content. It is
// the one compare of versions in the observer: `behind` gives the order of pack versions. A version
// that does not parse gives false.
func ReBaselineNeeded(recorded, binary string) bool {
	rMajor, rMinor, ok := majorMinor(recorded)
	if !ok {
		return false
	}
	bMajor, bMinor, ok := majorMinor(binary)
	if !ok {
		return false
	}
	return rMajor < bMajor || (rMajor == bMajor && rMinor < bMinor)
}

func majorMinor(version string) (int, int, bool) {
	parts := strings.SplitN(version, ".", 3)
	if len(parts) < 2 {
		return 0, 0, false
	}
	major, err := strconv.Atoi(parts[0])
	if err != nil {
		return 0, 0, false
	}
	minor, err := strconv.Atoi(parts[1])
	if err != nil {
		return 0, 0, false
	}
	return major, minor, true
}

// stamp gives each finding its times. A finding that the state does not know starts at seen.
func stamp(findings []Finding, kept map[string]KeptFinding, seen time.Time) {
	for i := range findings {
		findings[i].LastSeen = seen
		findings[i].FirstSeen = seen
		if k, ok := kept[findings[i].ID]; ok {
			findings[i].FirstSeen = k.FirstSeen
		}
	}
}
