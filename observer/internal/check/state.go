package check

import (
	"bytes"
	"encoding/json"
	"errors"
	"os"
	"path/filepath"
	"time"

	"github.com/como-technologies/strata/observer/internal/alert"
	"github.com/como-technologies/strata/observer/internal/model"
)

// stateFile names the file of the state in the directory of the state.
const stateFile = "state.json"

// State is what the observer keeps between two runs. It holds each finding with its two sights, the
// counts of each move, and the failed runs of each timer. It also holds the first digest of each image, and the
// open alerts with the messages that did not go. It keeps the name of the cluster, and the end of its last good
// check. The state of a member of a set also holds the name of its cluster from the search, and its project. So a
// copy of the file names the cluster, its project, its profiles, and their packs. It holds no value of a variable,
// no old value, and no new value.
type State struct {
	StartedAt time.Time                    `json:"startedAt"`
	Findings  map[string]model.KeptFinding `json:"findings"`
	Moves     map[string]model.Move        `json:"moves"`
	Content   ClockState                   `json:"content"`
	Versions  ClockState                   `json:"versions"`
	Images    ImagesState                  `json:"images"`
	Alerts    alert.Store                  `json:"alerts"`
	// ClusterName is the name of the cluster that the last good content cycle read. So a restart in an outage names
	// the cluster, and not only its uid. It is absent before the first good content cycle.
	ClusterName string `json:"clusterName,omitempty"`
	// CheckedAt is the end of the last good content cycle. So after a restart, the row of a cluster of a set gives the
	// time of its last good check. It is absent before the first good content cycle.
	CheckedAt *time.Time `json:"checkedAt,omitempty"`
	// Member names the cluster of a member of a set, with its project. So a restart lists the clusters of the set
	// before its first search, and a search that fails keeps them. It is absent with no --clusters.
	Member *MemberState `json:"member,omitempty"`
}

// MemberState is what the state of a member of a set keeps of its cluster: its name and its project.
type MemberState struct {
	Name    string           `json:"name"`
	Project model.ProjectRef `json:"project"`
}

// ImagesState is what the observer keeps of the pods. First maps the id of an image, ImageKey, to the
// first digest that the observer saw for it. Revision is the revision of the records that the digests
// belong to. It holds no reference, no pod, and no namespace.
type ImagesState struct {
	Revision string            `json:"revision"`
	First    map[string]string `json:"first"`
}

// ClockState is what the observer keeps of a timer.
type ClockState struct {
	FailedRuns int             `json:"failedRuns"`
	LastError  *model.ErrorRef `json:"lastError"`
}

func emptyState() State {
	return State{Findings: map[string]model.KeptFinding{}, Moves: map[string]model.Move{}, Images: ImagesState{First: map[string]string{}}, Alerts: alert.NewStore()}
}

// loadState reads the state. A file that is absent gives an empty state. A file that cannot be read
// gives an empty state and the error, so that the caller writes a log line.
func loadState(dir string) (State, error) {
	raw, err := os.ReadFile(filepath.Join(dir, stateFile))
	if errors.Is(err, os.ErrNotExist) {
		return emptyState(), nil
	}
	if err != nil {
		return emptyState(), err
	}
	s := emptyState()
	if err := json.Unmarshal(raw, &s); err != nil {
		return emptyState(), err
	}
	if s.Findings == nil {
		s.Findings = map[string]model.KeptFinding{}
	}
	if s.Moves == nil {
		s.Moves = map[string]model.Move{}
	}
	if s.Images.First == nil {
		s.Images.First = map[string]string{}
	}
	s.Alerts.Fill()
	return s, nil
}

// saveState writes the state to a temporary file and renames it, so that a reader never sees half
// of the file.
func saveState(dir string, s State) error {
	if err := os.MkdirAll(dir, 0o700); err != nil {
		return err
	}
	var raw bytes.Buffer
	enc := json.NewEncoder(&raw)
	enc.SetEscapeHTML(false)
	if err := enc.Encode(s); err != nil {
		return err
	}
	tmp, err := os.CreateTemp(dir, stateFile+".*.tmp")
	if err != nil {
		return err
	}
	_, werr := tmp.Write(raw.Bytes())
	cerr := tmp.Close()
	if err := errors.Join(werr, cerr); err != nil {
		return errors.Join(err, os.Remove(tmp.Name()))
	}
	if err := os.Rename(tmp.Name(), filepath.Join(dir, stateFile)); err != nil {
		return errors.Join(err, os.Remove(tmp.Name()))
	}
	return nil
}
