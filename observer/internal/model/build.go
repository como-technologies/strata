package model

import (
	"slices"
	"strings"
	"time"

	"github.com/como-technologies/strata/observer/internal/baseline"
	"github.com/como-technologies/strata/observer/internal/docs"
)

// newWindow is the time that a version counts as new after its listing. It is also the window of
// the list of events.
const newWindow = 7 * 24 * time.Hour

// Build joins the last good content cycle and the last good versions cycle into the summary. The
// page state is computed here, at each call, from the clocks and the time. It writes no value of
// a variable and no old or new value, because it reads none: see the types of docs.
func Build(in Input) Summary {
	now := utc(in.Now)
	in.Versions = forThisCluster(in.Versions, in.Content)
	s := Summary{
		Page:     PageOf(in.FilesKnown, in.Files, in.ContentClock, now),
		Content:  ContentClock{CheckedAt: utcPtr(in.ContentClock.Last), Health: in.ContentClock.health()},
		Versions: VersionsClock{ReadAt: utcPtr(in.VersionsClock.Last), Health: in.VersionsClock.health()},
		Records:  Records{StartedAt: utc(in.StartedAt)},
		Findings: []Finding{}, Profiles: []Profile{}, Newer: []Newer{}, NotChecked: []NotChecked{}, Events: []Event{},
	}
	s.Cluster.UID, s.Cluster.Name = in.ClusterUID, in.ClusterName
	s.Records.Baseline = baseline.Unknown
	c := newCauses()
	c.fromContent(in.Content)
	c.fromVersions(in.Versions)
	v := newView(in, c)
	s.Findings = v.findings
	if in.Content != nil {
		s.fromContent(in, v)
	}
	if in.Versions != nil {
		s.StrataVersion = in.Versions.Strata
		s.Newer = newerRows(in.Versions, v, now)
	}
	if in.Content != nil && in.Content.Strata != "" {
		s.StrataVersion = in.Content.Strata
	}
	s.NotChecked = c.list()
	s.Events = eventsOf(v.findings, in.Versions, now)
	s.Counts = s.counts(in, v)
	s.Counts.Newer = len(s.Newer)
	s.Counts.NewerProfiles = distinctProfiles(s.Newer)
	for _, p := range s.Profiles {
		if p.NewerVersion != nil {
			s.Counts.NewerProfileVersions++
		}
	}
	return s
}

// forThisCluster gives the answers of the versions cycle for the profile versions that the cluster runs.
// The cycle asks about each record, also about a version that the cluster no longer runs. An example is
// a first-seen record after a move to the next version. A newer version of that version is no news for
// this cluster. So the answers name no such record, and a pin or a profile version that only such
// records hold leaves.
//
// Before the first good content cycle, the observer does not know what the cluster runs, and it keeps
// each answer. The answers of the cycle stay as they are.
func forThisCluster(vs *Versions, c *Content) *Versions {
	if vs == nil || c == nil {
		return vs
	}
	away := map[string]bool{}
	for _, r := range c.Records {
		if !r.Cluster.Runs {
			away[r.subject()] = true
		}
	}
	if len(away) == 0 {
		return vs
	}
	out := *vs
	out.Pins, out.Profiles = nil, nil
	for _, pin := range vs.Pins {
		var held bool
		if pin.PinnedBy, held = heldHere(pin.PinnedBy, away); !held {
			continue
		}
		pin.Carriers = slices.DeleteFunc(slices.Clone(pin.Carriers), func(k docs.PinCarrier) bool { return away[Subject(k.Profile, k.Version)] })
		out.Pins = append(out.Pins, pin)
	}
	for _, p := range vs.Profiles {
		var held bool
		if p.PinnedBy, held = heldHere(p.PinnedBy, away); held {
			out.Profiles = append(out.Profiles, p)
		}
	}
	return &out
}

// heldHere drops the records that the cluster does not run from the records that hold an answer, in a
// new list. The second result is false when it drops each of them.
func heldHere(by []docs.PinnedBy, away map[string]bool) ([]docs.PinnedBy, bool) {
	held := slices.DeleteFunc(slices.Clone(by), func(b docs.PinnedBy) bool { return away[b.Subject] })
	return held, len(held) > 0 || len(by) == 0
}

func (c Clock) health() Health {
	return Health{Every: ShortDuration(c.Every), FailedRuns: c.FailedRuns, LastError: c.LastError, Running: c.Running}
}

// view holds what the rows need from the two cycles, so that a row does not search for it.
type view struct {
	causes *causes
	// registries maps the uid of a registry to its name: the name that a record gives, else the name in a
	// pin of behind. A pack row and a row of a newer version read it, so the page joins the two rows.
	registries map[string]string
	// newest maps a pack of a profile to the newest version that a pin names. carried maps a pack of a
	// profile to the newer version of the profile that carries a newer version of the pack.
	newest  map[string]string
	carried map[string]Carried
	// newerProfiles holds the profiles that a pin that is behind names.
	newerProfiles map[string]bool
	// newerVersions maps a profile to the newest published version of its profile, when it is newer.
	newerVersions map[string]NewerVersion
	// findingProfiles and findingPacks hold the profiles and the packs that a finding names.
	// packlessProfiles holds the profiles with a finding that names no pack, such as overwritten.
	findingProfiles  map[string]bool
	findingPacks     map[string]bool
	packlessProfiles map[string]bool
	findings         []Finding
	// member says that the cluster is a member of a set, so a profile row names its uid.
	member bool
}

func newView(in Input, c *causes) *view {
	v := &view{causes: c, registries: map[string]string{}, newest: map[string]string{}, carried: map[string]Carried{}, newerProfiles: map[string]bool{},
		newerVersions: map[string]NewerVersion{}, findingProfiles: map[string]bool{}, findingPacks: map[string]bool{}, packlessProfiles: map[string]bool{}}
	v.member = in.Content != nil && in.Content.Member != ""
	if in.Content != nil {
		v.nameRegistries(in.Content.Records)
	}
	if in.Versions != nil {
		v.readNewerVersions(in.Versions, utc(in.Now))
		for _, pin := range in.Versions.Pins {
			if pin.Registry != "" && v.registries[pin.RegistryUID] == "" {
				v.registries[pin.RegistryUID] = pin.Registry
			}
			if !pin.Behind || len(pin.Newer) == 0 {
				continue
			}
			for _, by := range pin.PinnedBy {
				v.newest[packID(by.Subject, PackKey(pin))] = pin.Newer[0].Version
				v.newerProfiles[by.Subject] = true
			}
			for _, c := range carriersOf(pin) {
				v.carried[packID(c.Profile, PackKey(pin))] = c
			}
		}
	}
	if in.Content != nil {
		v.findings = FindingsOf(*in.Content, in.FirstDigests)
		stamp(v.findings, in.Kept, utc(in.Content.At))
		v.findings = append(v.findings, heldFindings(*in.Content, in.Kept, v.findings)...)
		sortFindings(v.findings)
	} else {
		// Before the first good content cycle of this process, the findings come from the state.
		v.findings = keptFindings(in.Kept)
	}
	for _, f := range v.findings {
		// A finding of the pods is not a drift of the content: it changes no status of a profile or a pack.
		if f.Kind.IsImage() {
			continue
		}
		v.findingProfiles[f.Profile] = true
		if len(f.Packs) == 0 {
			v.packlessProfiles[f.Profile] = true
		}
		for _, key := range f.Packs {
			v.findingPacks[packID(f.Profile, key)] = true
		}
	}
	return v
}

// readNewerVersions keeps the newest published version of each profile that is behind, with the move
// to it. A profile version that strata could not check has none: the page then says nothing about a
// newer version.
func (v *view) readNewerVersions(vs *Versions, now time.Time) {
	for _, p := range vs.Profiles {
		newest, ok := NewestProfile(p)
		if !ok {
			continue
		}
		n := NewerVersion{Version: newest.Version, Created: newest.Created, New: listedWithin(newest.Created, now)}
		subject := Subject(p.Name, p.Version)
		if d, ok := vs.ProfileMoves[subject]; ok {
			move := ProfileMoveOf(d)
			n.Move = &move
		}
		n.Unread = vs.ProfileUnread[subject]
		for _, by := range p.PinnedBy {
			v.newerVersions[by.Subject] = n
		}
	}
}

// nameRegistries keeps the name of each registry that a record names. A record of strata 0.33.0 and
// before names none, so a pin of behind names its registry then.
func (v *view) nameRegistries(records []Record) {
	for _, r := range records {
		for _, p := range r.Doc.Packs {
			if p.RegistryName != "" && v.registries[p.RegistryUID] == "" {
				v.registries[p.RegistryUID] = p.RegistryName
			}
		}
	}
}

func (v *view) registry(uid string) string {
	if name := v.registries[uid]; name != "" {
		return name
	}
	return uid
}

// fromContent fills the parts of the summary that only a content cycle gives.
func (s *Summary) fromContent(in Input, v *view) {
	c := in.Content
	cluster := c.Cluster.Source.Cluster
	s.Cluster.Name = cluster.Name
	if cluster.UID != "" {
		s.Cluster.UID = cluster.UID
	}
	s.Records.Count = len(c.Records)
	s.Records.Baseline = c.Meta.Baseline
	s.Records.Revision = c.Meta.Revision
	s.Records.FirstSeenFrom = c.Meta.FirstSeenFrom
	if len(v.findings) > 0 {
		updates, repave := cluster.UpdatesPending, cluster.RepavePending
		s.Cluster.UpdatesPending, s.Cluster.RepavePending = &updates, &repave
	}
	for _, r := range c.Records {
		s.Profiles = append(s.Profiles, profileRow(r, v))
	}
	for _, p := range noRecordProfiles(c) {
		row := Profile{Name: p.Name, Version: p.Version, Type: p.Type, Status: StatusNoRecord, Packs: []Pack{}}
		if v.member {
			row.UID = p.UID
		}
		s.Profiles = append(s.Profiles, row)
	}
	s.Limits = limitsOf(c)
}

func profileRow(r Record, v *view) Profile {
	subject := r.subject()
	p := Profile{Name: r.Doc.Source.Name, Version: r.Doc.Source.Version, Type: r.Doc.Source.Type, Scope: ScopeTenant, Packs: []Pack{}}
	if r.Doc.Source.ProjectUID != "" {
		p.Scope = ScopeProject
	}
	// a record of strata 0.36.0 and later names the scope of its profile. A profile of the tenant that a project
	// records has the uid of the project too
	if r.Doc.Source.Scope != "" {
		p.Scope = r.Doc.Source.Scope
	}
	if v.member {
		p.UID = r.Doc.Source.UID
	}
	if r.Row != nil {
		p.Published = &Published{Status: r.Row.Status, RootRecorded: r.Row.RootRecorded, RootLive: r.Row.RootLive}
	}
	p.ClusterCopy = copyOf(r.Cluster)
	if newer, ok := v.newerVersions[subject]; ok {
		p.NewerVersion = &newer
	}
	for _, rp := range r.Doc.Packs {
		p.Packs = append(p.Packs, packRow(r, rp, v))
	}
	switch {
	case v.findingProfiles[subject]:
		p.Status = StatusDrift
	// a record of a version that the cluster does not run has no newer version: see forThisCluster
	case !r.Cluster.Runs:
		p.Status = StatusNotOnThisCluster
	// a newer version of a pack, or of the profile itself: the page gives each its own words
	case v.newerProfiles[subject], p.NewerVersion != nil:
		p.Status = StatusNewer
	case v.causes.profiles[subject]:
		p.Status = StatusNotChecked
	default:
		p.Status = StatusOK
	}
	return p
}

func copyOf(side ClusterSide) *ClusterCopy {
	switch {
	case !side.Runs:
		return &ClusterCopy{Status: CopyNotOnThisCluster}
	case side.Diff == nil:
		return &ClusterCopy{Status: CopyNotRead}
	case side.Diff.Same:
		return &ClusterCopy{Status: CopySame, RootB: side.Diff.RootB}
	case side.Diff.SameContent:
		return &ClusterCopy{Status: CopySameContent, RootB: side.Diff.RootB}
	}
	return &ClusterCopy{Status: CopyDiffers, RootB: side.Diff.RootB}
}

func packRow(r Record, rp docs.RecordPack, v *view) Pack {
	id := packID(r.subject(), rp.Key)
	p := Pack{Key: rp.Key, Name: rp.Name, Layer: rp.Layer, Version: rp.Version, Registry: v.registry(rp.RegistryUID), Kind: rp.RegistryProviderType,
		Upstream: rp.Hash.UpstreamRaw, UpstreamSource: rp.Hash.UpstreamSource, Images: len(rp.Images), Newer: v.newest[id]}
	if p.Kind == "" {
		p.Kind = rp.Type
	}
	if c, ok := v.carried[id]; ok {
		p.Carried = &c
	}
	p.Flags, p.Fold = changesOf(r, rp.Key)
	switch {
	// One finding names the profile and no pack. A pack that has changes then belongs to it.
	case v.findingPacks[id], v.packlessProfiles[r.subject()] && p.Fold != nil:
		p.Status = StatusDrift
	case p.Newer != "":
		p.Status = StatusNewer
	case v.causes.packs[id]:
		p.Status = StatusNotChecked
	default:
		p.Status = StatusOK
	}
	return p
}

// changesOf joins the flags of a pack and folds its changed values, from the two diffs of a record.
// They are the `verify` diff and the `compare` with the cluster. The fold counts the joined paths, so
// a path that the two diffs share counts once. A path can hold the name of a list item, which is a
// value of the cluster, so the paths stay here and only their count leaves.
func changesOf(r Record, key string) ([]string, *Fold) {
	flags, paths := []string{}, []string{}
	var diffs []*docs.Diff
	if r.Row != nil {
		diffs = append(diffs, r.Row.Diff)
	}
	diffs = append(diffs, r.Cluster.Diff)
	for _, d := range diffs {
		if d == nil {
			continue
		}
		for _, p := range d.Packs {
			if p.Key != key || p.Status == docs.PackUnchanged {
				continue
			}
			for _, f := range p.Flags() {
				if !slices.Contains(flags, f) {
					flags = append(flags, f)
				}
			}
			paths = append(paths, p.Values.Paths()...)
		}
	}
	if len(flags) == 0 && len(paths) == 0 {
		return flags, nil
	}
	slices.Sort(paths)
	fold := FoldOf(slices.Compact(paths))
	return flags, &fold
}

// newerRows gives one row for each pin that is behind, in the order of the pins.
func newerRows(vs *Versions, v *view, now time.Time) []Newer {
	rows := []Newer{}
	for _, pin := range vs.Pins {
		if !pin.Behind || len(pin.Newer) == 0 {
			continue
		}
		newest := pin.Newer[0]
		move, ok := vs.Moves[MoveKey(pin)]
		if !ok || move.Flags == nil {
			move.Flags = []string{}
		}
		drops := newest.Drops
		if drops == nil {
			drops = []string{}
		}
		rows = append(rows, Newer{Name: pin.Name, Registry: v.registry(pin.RegistryUID), RegistryUID: pin.RegistryUID, Version: pin.Version,
			Newest: newest.Version, Listed: newest.Listed, New: listedWithin(newest.Listed, now), Floating: pin.Floating,
			PinnedState: pin.PinnedState, Drops: drops, Profiles: pinProfiles(pin.PinnedBy), Steps: stepsOf(pin), Carriers: carriersOf(pin),
			Move: move})
	}
	return rows
}

// carriersOf gives the carriers of a pin that `behind` names, one for each profile version that holds
// the pin, in the order of strata. The row of a pack and the row of the newer versions read the same.
func carriersOf(pin docs.Pin) []Carried {
	out := make([]Carried, 0, len(pin.Carriers))
	for _, c := range pin.Carriers {
		k := Carried{Profile: Subject(c.Profile, c.Version), Unread: c.Error != nil}
		if c.Carrier != nil {
			k.Version, k.Pack = c.Carrier.Version, c.Carrier.PackVersion
		}
		out = append(out, k)
	}
	return out
}

// stepsOf lists the newer versions of a pin from the oldest to the newest. Strata gives them newest first.
func stepsOf(pin docs.Pin) []Step {
	steps := make([]Step, 0, len(pin.Newer))
	for i := len(pin.Newer) - 1; i >= 0; i-- {
		steps = append(steps, Step{Version: pin.Newer[i].Version, Listed: pin.Newer[i].Listed})
	}
	return steps
}

// listedWithin says that a version came in the last 7 days. A time that does not parse is not new.
func listedWithin(listed string, now time.Time) bool {
	t, ok := parseTime(listed)
	return ok && within(t, now)
}

func distinctProfiles(rows []Newer) int {
	seen := map[string]bool{}
	for _, r := range rows {
		for _, p := range r.Profiles {
			seen[p] = true
		}
	}
	return len(seen)
}

// counts reads the numbers of the page from the rows. A pack counts for the records that the
// cluster runs, so a record of another cluster adds none. A profile counts unless its status is
// not-on-this-cluster.
func (s Summary) counts(in Input, v *view) Counts {
	n := Counts{Findings: len(s.Findings), NotChecked: len(s.NotChecked)}
	for _, p := range s.Profiles {
		if p.Status == StatusDrift {
			n.Drift++
		}
		if p.Status != StatusNotOnThisCluster {
			n.Profiles++
		}
	}
	if in.Content == nil {
		return n
	}
	for _, r := range in.Content.Records {
		if !r.Cluster.Runs {
			continue
		}
		for _, p := range r.Doc.Packs {
			n.Packs++
			if !v.causes.packs[packID(r.subject(), p.Key)] {
				n.PacksInFull++
			}
		}
	}
	return n
}

// utc gives a time in UTC, to the second, as the page shows it.
func utc(t time.Time) time.Time {
	return t.UTC().Truncate(time.Second)
}

func utcPtr(t *time.Time) *time.Time {
	if t == nil {
		return nil
	}
	u := utc(*t)
	return &u
}

// ShortDuration writes 15m0s as 15m and 6h0m0s as 6h.
func ShortDuration(d time.Duration) string {
	s := d.String()
	if strings.HasSuffix(s, "m0s") {
		s = strings.TrimSuffix(s, "0s")
	}
	if strings.HasSuffix(s, "h0m") {
		s = strings.TrimSuffix(s, "0m")
	}
	return s
}
