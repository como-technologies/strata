// Package model holds the summary of the observer, and the rules that build it from the documents
// of strata.
//
// The summary is the one type that the observer shows. It holds no old value, no new value, and no
// value of a variable, and its types do not use docs.Leaf. A finding names a profile, a pack, and a
// path, and never what the path holds.
package model

import (
	"time"

	"github.com/como-technologies/strata/observer/internal/docs"
)

// Summary is the answer of the observer. `once` prints it, and each summary route serves a part.
type Summary struct {
	Cluster       Cluster       `json:"cluster"`
	Page          Page          `json:"page"`
	StrataVersion string        `json:"strataVersion"`
	Records       Records       `json:"records"`
	Content       ContentClock  `json:"content"`
	Versions      VersionsClock `json:"versions"`
	Counts        Counts        `json:"counts"`
	Findings      []Finding     `json:"findings"`
	Profiles      []Profile     `json:"profiles"`
	Newer         []Newer       `json:"newer"`
	NotChecked    []NotChecked  `json:"notChecked"`
	Limits        Limits        `json:"limits"`
	Events        []Event       `json:"events"`
}

// Cluster names the cluster. The flags of Palette appear only when a finding exists. Palette shows
// them on its own page, and the observer does not repeat a status that Palette shows. Name comes from
// the last good read of the cluster. The state keeps it, so the page and a message name the cluster
// after a restart in an outage. It is empty before the first good read.
type Cluster struct {
	UID            string `json:"uid"`
	Name           string `json:"name"`
	UpdatesPending *bool  `json:"updatesPending,omitempty"`
	RepavePending  *bool  `json:"repavePending,omitempty"`
}

// Records says what the observer compares with. StartedAt is the first start with this state.
type Records struct {
	Count         int       `json:"count"`
	Baseline      string    `json:"baseline"`
	Revision      string    `json:"revision,omitempty"`
	FirstSeenFrom string    `json:"firstSeenFrom,omitempty"`
	StartedAt     time.Time `json:"startedAt"`
}

// ErrorRef is the kind and the status of a failed cycle, and never a message.
type ErrorRef struct {
	Kind   string `json:"kind"`
	Status int    `json:"status,omitempty"`
}

// Health is the state of one timer.
type Health struct {
	Every      string    `json:"every"`
	FailedRuns int       `json:"failedRuns"`
	LastError  *ErrorRef `json:"lastError"`
	// Running is the progress of the cycle that runs now. It is absent between two cycles.
	Running *Running `json:"running,omitempty"`
}

// Running is the progress of a cycle: when it started, and how many strata processes it ran of the
// ones that it knows of. Total grows when a step finds more work: a versions cycle knows its moves only
// after its behind of each record.
type Running struct {
	StartedAt time.Time `json:"startedAt"`
	Done      int       `json:"done"`
	Total     int       `json:"total"`
}

// The names of the two cycles. The route of the click "Check now", Start.Cycle, the log, the progress, and the
// context of a cycle hold them.
const (
	CycleContent  = "content"
	CycleVersions = "versions"
)

// The states of an answer to the click "Check now".
const (
	// StartStarted says that the cycle starts now.
	StartStarted = "started"
	// StartRunning says that a cycle of that kind runs now, and the click joins it.
	StartRunning = "running"
	// StartWait says that a cycle of that kind ended less than a minute ago, and no cycle starts.
	StartWait = "wait"
)

// Start is the answer to the click "Check now" on one cycle. RetryAfter is the number of seconds until a
// click can start a cycle. It is 0 unless the state is wait.
type Start struct {
	Cycle      string `json:"cycle"`
	State      string `json:"state"`
	RetryAfter int    `json:"retryAfter,omitempty"`
}

// ContentClock is the timer of the content cycle. CheckedAt is the end of the last good cycle.
type ContentClock struct {
	CheckedAt *time.Time `json:"checkedAt"`
	Health
}

// VersionsClock is the timer of the versions cycle. ReadAt is the end of the last good cycle.
type VersionsClock struct {
	ReadAt *time.Time `json:"readAt"`
	Health
}

// Counts holds the numbers that the page shows at the top.
type Counts struct {
	Findings      int `json:"findings"`
	Drift         int `json:"drift"`
	Newer         int `json:"newer"`
	NewerProfiles int `json:"newerProfiles"`
	// NewerProfileVersions counts the profiles with a newer published version. NewerProfiles counts the
	// profiles with a pack that has a newer version.
	NewerProfileVersions int `json:"newerProfileVersions"`
	NotChecked           int `json:"notChecked"`
	Packs                int `json:"packs"`
	PacksInFull          int `json:"packsInFull"`
	Profiles             int `json:"profiles"`
}

// Finding is one cause of drift in one profile. Images names the image references of a finding of the
// pods, image-moved or image-split, and the other kinds have none. WhoUnread says that strata could
// not read the audit log, so Who is empty and does not name the writer. The summary carries the flag
// and never the text of the error: the log of the observer holds the text. Unread says that the finding
// comes from the state, and no check read it now. No content cycle of this process ended well. Or the
// cycle could not read the part of the finding, and the memory holds no last answer of that part.
type Finding struct {
	ID               string     `json:"id"`
	Kind             Kind       `json:"kind"`
	Profile          string     `json:"profile"`
	Packs            []string   `json:"packs"`
	Images           []string   `json:"images,omitempty"`
	Impact           string     `json:"impact"`
	AlsoOnCluster    bool       `json:"alsoOnCluster"`
	ReBaselineNeeded bool       `json:"reBaselineNeeded"`
	FirstSeen        time.Time  `json:"firstSeen"`
	LastSeen         time.Time  `json:"lastSeen"`
	Who              []docs.Who `json:"who"`
	WhoUnread        bool       `json:"whoUnread"`
	Unread           bool       `json:"unread,omitempty"`
}

// Profile is one profile of the cluster or of the baseline. NewerVersion is the newest published version
// of the profile, when it is newer than the version of the record.
type Profile struct {
	// UID is the uid of the profile version. Only a cluster of a set names it. A route of a set finds a profile by its
	// uid, because two projects can hold one name and version.
	UID          string        `json:"uid,omitempty"`
	Name         string        `json:"name"`
	Version      string        `json:"version"`
	Type         string        `json:"type"`
	Scope        string        `json:"scope,omitempty"`
	Status       Status        `json:"status"`
	Published    *Published    `json:"published,omitempty"`
	ClusterCopy  *ClusterCopy  `json:"clusterCopy,omitempty"`
	NewerVersion *NewerVersion `json:"newerVersion,omitempty"`
	Packs        []Pack        `json:"packs"`
}

// NewerVersion is the newest published version of a profile. Created is the time of its create in
// Palette, and New says that it is in the last 7 days. Move is what a move from the record to this
// version changes. It is absent when the compare failed, and Unread then says so.
type NewerVersion struct {
	Version string       `json:"version"`
	Created string       `json:"created"`
	New     bool         `json:"new"`
	Move    *ProfileMove `json:"move,omitempty"`
	Unread  bool         `json:"unread,omitempty"`
}

// ProfileMove is what the observer keeps of the compare of a record and the newest version of its
// profile. It holds the impact level, each flag of its packs, and each pack that changes. It holds no
// value. UpdateChecks holds the checks of the move that strata gives, as the compare gives them. It is nil
// when strata finds nothing, as in the document.
type ProfileMove struct {
	Impact       string             `json:"impact"`
	Flags        []string           `json:"flags"`
	Packs        []MovePack         `json:"packs"`
	UpdateChecks *docs.UpdateChecks `json:"updateChecks,omitempty"`
}

// MovePack is one pack that the move of a profile changes, adds, or removes. From is absent for a
// pack that the move adds, and To for a pack that it removes. ValuesChanged says that the values of
// the pack differ.
type MovePack struct {
	Key           string   `json:"key"`
	Status        string   `json:"status"`
	From          string   `json:"from,omitempty"`
	To            string   `json:"to,omitempty"`
	Flags         []string `json:"flags"`
	ValuesChanged bool     `json:"valuesChanged"`
}

// Published is the answer of `verify` for the record.
type Published struct {
	Status       string `json:"status"`
	RootRecorded string `json:"rootRecorded,omitempty"`
	RootLive     string `json:"rootLive,omitempty"`
}

// ClusterCopy is the answer of the compare of the record and the cluster side.
type ClusterCopy struct {
	Status CopyStatus `json:"status"`
	RootB  string     `json:"rootB,omitempty"`
}

// Pack is one pack of a record.
type Pack struct {
	Key            string   `json:"key"`
	Name           string   `json:"name"`
	Layer          string   `json:"layer"`
	Version        string   `json:"version"`
	Status         Status   `json:"status"`
	Registry       string   `json:"registry"`
	Kind           string   `json:"kind"`
	Upstream       string   `json:"upstream"`
	UpstreamSource string   `json:"upstreamSource"`
	Images         int      `json:"images"`
	Newer          string   `json:"newer,omitempty"`
	Carried        *Carried `json:"carried,omitempty"`
	Flags          []string `json:"flags"`
	Fold           *Fold    `json:"fold,omitempty"`
}

// Carried says which newer version of a profile carries a newer version of a pack that is behind.
// Profile is the profile version that pins the pack, name@version. Version is the newest newer
// version of that profile that pins a newer version of the pack, and Pack is that version of the
// pack. Version is empty when no newer version of the profile does. Unread says that strata could not
// read a newer version.
type Carried struct {
	Profile string `json:"profile"`
	Version string `json:"version,omitempty"`
	Pack    string `json:"pack,omitempty"`
	Unread  bool   `json:"unread,omitempty"`
}

// Move is what the observer keeps of the comparison of a pinned version and the newest version. The
// counts go to the state. The changed values never do.
type Move struct {
	Impact string `json:"impact"`
	// ImpactText is the words of strata for the impact of the pack, such as "node repave (OS image change)".
	ImpactText string   `json:"impactText,omitempty"`
	Flags      []string `json:"flags"`
	Fold       Fold     `json:"fold"`
	Images     int      `json:"images"`
	Charts     int      `json:"charts"`
}

// Newer is one pack that a newer version exists for.
type Newer struct {
	Name        string   `json:"name"`
	Registry    string   `json:"registry"`
	RegistryUID string   `json:"registryUid"`
	Version     string   `json:"version"`
	Newest      string   `json:"newest"`
	Listed      string   `json:"listed"`
	New         bool     `json:"new"`
	Floating    bool     `json:"floating"`
	PinnedState string   `json:"pinnedState"`
	Drops       []string `json:"drops"`
	Profiles    []string `json:"profiles"`
	// Steps lists each newer version that the registry gives, from the oldest to the newest, with the
	// time that the registry listed it. The page draws them as a timeline of the pack.
	Steps []Step `json:"steps,omitempty"`
	// Carriers names, for each profile of Profiles that has a newer version, the newer version that
	// carries a newer version of the pack.
	Carriers []Carried `json:"carriers,omitempty"`
	Move
}

// Step is one newer version of a pack, and the time that the registry listed it.
type Step struct {
	Version string `json:"version"`
	Listed  string `json:"listed"`
}

// NotChecked is one cause that a check did not cover some profiles or packs.
type NotChecked struct {
	Cause    Cause    `json:"cause"`
	Profiles []string `json:"profiles"`
	Packs    []string `json:"packs"`
	Registry string   `json:"registry"`
}

// Limits counts what a check does not cover.
type Limits struct {
	ImagesNamedByATag int `json:"imagesNamedByATag"`
	HelmPacks         int `json:"helmPacks"`
	MaskedPaths       int `json:"maskedPaths"`
}

// Event is one line for the list of events, in the way of an event of Kubernetes. The list holds the
// last 7 days.
type Event struct {
	Type    EventType `json:"type"`
	Reason  string    `json:"reason"`
	Time    time.Time `json:"time"`
	Object  string    `json:"object"`
	Message string    `json:"message"`
}
