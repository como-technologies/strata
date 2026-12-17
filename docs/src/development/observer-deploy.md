# The image and the manifests of the observer

Each release of strata publishes the observer as a signed image, and
`deploy/observer/` holds its manifests. The pipeline of a team writes the records
into four Secrets with `scripts/ci/observer-records.sh`. This page is for a
maintainer. It tells what each file does and how to check it. For the code, see [The
checks of the observer](./observer.md).

## The image

`deploy/observer/Dockerfile` builds the image in two stages. The first stage
builds `strata-observer` from `observer/`, for the platform of the image. The
second stage is `distroless/static`, with the `strata` binary of one release
beside the observer. Each base has a digest in the file, and the version of Go
is the version of `observer/go.mod`. The image has no shell, so a probe runs
`strata-observer health` in the container.

The image holds the binary of a release, never a build of the same commit. The
binary is the static `musl` build that the release signed. The version of the
image is the version of that binary.

The workflow `observer-image.yml` builds the image for `linux/amd64` and
`linux/arm64`, and pushes it to `ghcr.io/como-technologies/strata-observer`.
It takes two inputs. `version` is the release of the binaries, such as
`v0.29.0`, or `latest`. `tag` is the tag of the image.

| Start | `version` | `tag` |
| --- | --- | --- |
| The job `observer-image` of `release.yml`, after the workflow publishes the release | The tag of the release | The tag of the release |
| A pull request that changes `observer/`, `deploy/observer/`, or the workflow | `latest` | `test-` and the first seven characters of the commit |
| A manual run (`workflow_dispatch`) | `latest`, or your value | Your value, or the tag of a pull request |

A manual run starts only when the workflow is on the default branch, so it
cannot test a branch. Use it after a merge to build a test tag of `main`. A
test tag stays in the registry. Delete it when the check ends.

A test tag holds the `strata` binary of the last release, and never the binary of the
commit. So a test tag cannot run a change that adds a flag of `strata` in the same
pull request. The observer then calls a flag that its binary does not have. A
maintainer runs such a check on the image of the release.

The workflow does these steps in order:

1. It installs `cosign`.
2. It installs the binaries of both platforms with
   `install-strata.sh --bin-only --require-signature`. The installer checks the
   signature and the checksums. The workflow has no copy of that check.
3. It builds the image for both platforms, and it pushes the image.
4. It makes sure that the image lists both platforms.
5. It signs the digest with `cosign sign`.
6. It checks the signature with `cosign verify`. The check names the workflow that
   signs.

To check a signature by hand, give the digest of the image:

```bash
cosign verify ghcr.io/como-technologies/strata-observer@sha256:<digest> \
  --certificate-identity-regexp '^https://github.com/como-technologies/strata/\.github/workflows/observer-image\.yml@' \
  --certificate-oidc-issuer https://token.actions.githubusercontent.com
```

> **Set the permissions of the job that calls the workflow.** A workflow that a job
> calls cannot have more permission than that job. When the job grants less, GitHub
> refuses the whole run at its start, and the workflow publishes no release. The job
> `observer-image` of `release.yml` sets `contents: read`, `packages: write`, and
> `id-token: write`. `tests/workflows.rs` requires the three.

The image and the chart are public, so a pod pulls the image with no Secret. A team
that keeps a copy of the image in a registry with a login names a pull Secret in
`imagePullSecrets`. The value `image.pullSecret` of the chart does it.

## The manifests

`kubectl kustomize deploy/observer` renders four objects.

| File | Object | What it does |
| --- | --- | --- |
| `namespace.yaml` | `Namespace` | Sets `pod-security.kubernetes.io/enforce: restricted`. |
| `serviceaccount.yaml` | `ServiceAccount` | Has no role. The pod gets no token, because the base calls no Kubernetes API. [The component](#the-component-that-reads-the-pods) adds both. |
| `networkpolicy.yaml` | `NetworkPolicy` | Lets no pod connect to the observer. The observer connects to DNS and to HTTPS only. A team that narrows the HTTPS rule must list Palette and each webhook. With the read of the pods, it must also list the API server: see [What you give the observer](../automation/observer.md#what-you-give-the-observer). |
| `deployment.yaml` | `Deployment` | Runs one pod with `Recreate`, as non-root, with a read-only root and no capability. |

`reader-role.yaml` is outside the kustomization, because a team binds it to its
own group. The role gives `get` on the Deployment, `get` and `list` on pods, and
`create` on `pods/portforward`. It gives no Secret and no `exec`. A person with
this role opens the page with `kubectl port-forward deploy/strata-observer
8080`.

The pod mounts three volumes:

- `records` is a projected volume of the four Secrets
  `strata-observer-records-0` to `strata-observer-records-3`. It is read-only,
  and each Secret is optional.
- `work` is in memory. A cycle writes the values of a cluster there and removes
  them.
- `state` is on the disk of the node. It holds no value.

A team makes two objects that the kustomization does not hold:

- The ConfigMap `strata-observer` with the keys `cluster-uid`, `palette-api`,
  and `project-uid`.
- The Secret `strata-observer-key` with the key `api-key`.

A kustomization of the team sets the image tag. The key of Palette is never a
profile variable. A profile variable is in clear in the copy of the cluster.

## The component that reads the pods

The base of `deploy/observer` calls no Kubernetes API. The component
`deploy/observer/pods/` lets the observer read the pods of the cluster, for the
digest of each pod image. It is optional. A team lists it under `components:` of
its own kustomization:

```yaml
namespace: strata-observer
resources:
  - deploy/observer
components:
  - deploy/observer/pods
```

`examples/observer-pods/kustomization.yaml` is such a kustomization.
`just observer-manifests-pods` renders it, and makes sure that it holds six
objects and the flag `--read-pods`. CI runs that recipe. The folder is outside
`deploy/observer/`, because kustomize stops with a cycle when a kustomization
that lists the base is inside the base.

| File | What it adds |
| --- | --- |
| `clusterrole.yaml` | A `ClusterRole` with one rule: `get` and `list` on `pods`. It has no other verb, resource, or group. |
| `clusterrolebinding.yaml` | A binding of that role to the service account `strata-observer` of the namespace `strata-observer`. |
| `kustomization.yaml` | A patch of the Deployment and a patch of the NetworkPolicy. |

The patch of the Deployment adds the flags `--read-pods` and `--kube-dir`. It
adds a `projected` volume, which the pod mounts read-only at
`/var/run/secrets/kubernetes.io/serviceaccount`. The volume holds a token of the
service account and `ca.crt` of the ConfigMap `kube-root-ca.crt`. The token
expires in 3600 seconds, and the kubelet renews it. The observer reads both files
again at each call.

The pod keeps `automountServiceAccountToken: false`. The volume of the component
is the only token in the pod, and its name does not start with `kube-api-access`.

The patch of the NetworkPolicy adds an egress rule for TCP 6443 beside 443. The
service of the API server uses port 443. A CNI can apply the policy after the
address of the service changes to the address of a node, and that address uses
port 6443. The lab cluster runs Cilium.

> **Ask the owner of the cluster before you list the component.** The verb `list`
> on pods gives the token the whole spec of each pod. The spec holds the `env` of
> each container. The observer decodes no `env`, but the token can read it.

A delete of the namespace does not delete the role or the binding, because they
are not in a namespace. Delete both by name:

```bash
kubectl delete clusterrolebinding,clusterrole strata-observer-pods
```

With the component, the observer shows the digest that each pod runs, and the
findings `image-moved` and `image-split`. With no component, `/v1/images` says
that the observer does not read pods, and the observer makes no call to
Kubernetes.

## The component that sends the alerts

The base sends no alert. The component `deploy/observer/alerts/` lets the observer send
a message to a webhook. It is optional, and a team lists it as it lists the other
component:

```yaml
namespace: strata-observer
resources:
  - deploy/observer
components:
  - deploy/observer/alerts
configMapGenerator:
  - name: strata-observer-alerts
    files:
      - alerts.json
generatorOptions:
  disableNameSuffixHash: true
```

`examples/observer-alerts/kustomization.yaml` is such a kustomization, with the file
`alerts.json` beside it. `just observer-manifests-alerts` renders it, and makes sure
that it holds five objects and the flag `--alerts`. CI runs that recipe. The component
holds one file, `kustomization.yaml`, and it adds no object.

The patch of the Deployment adds the flag `--alerts=/alerts/alerts.json` and two
read-only volumes:

| Volume | Mount | Source |
| --- | --- | --- |
| `alert-rules` | `/alerts` | The ConfigMap `strata-observer-alerts`, which holds the file `alerts.json`. |
| `alert-channels` | `/alert-channels` | The Secret `strata-observer-alert-channels`, with one key for each channel. |

A team makes the Secret with `kubectl`, because the address of a webhook holds a token.
The key of a channel has the name of the channel, so `urlFile` in the rules is
`/alert-channels/<channel>`. The pod does not start while the ConfigMap or the Secret is
absent. The network policy of the base already lets the observer connect to port 443,
and the observer sends to an `https` address only. The component changes no other
object.

The observer reads the address of each channel when it starts. It exits 2 when a file
is absent or does not hold an `https` address. It reads the files again at each send,
because the kubelet renews a Secret.

## The chart

`deploy/helm/strata-observer/` installs the same objects as the manifests, and a job
that writes the first-seen records: see [The seed](./observer.md#the-seed). Its
version is the version of strata, so `just version` sets it with the others.

| File | Holds |
| --- | --- |
| `values.yaml` | The uids, the name of the Secret of the key, the name of the pull Secret, the periods, `readPods`, and the seed. It also holds the block `pack`, which a layer of a profile in Palette reads. |
| `templates/deployment.yaml`, `networkpolicy.yaml`, `serviceaccount.yaml`, `configmap.yaml` | The objects of `deploy/observer/`, with the values. |
| `templates/records.yaml` | The four Secrets of the records, empty. An upgrade keeps their data, because the chart names none. |
| `templates/seed.yaml` | The job of the seed, its service account, its role on the four Secrets by name, and its network policy. Each revision of the release has its own job. |
| `templates/pods.yaml`, `templates/reader.yaml` | The role of the read of the pods, and the role that opens the page. |
| `templates/publisher.yaml` | The service account of a pipeline, its token Secret, and its role on the four Secrets by name. Off by default. |

The chart holds no key and no token. The release workflow packages the chart, pushes
it to `oci://ghcr.io/<owner>/charts`, and signs its digest with cosign, as it does for
the image. `just observer-chart` lints the chart and renders it with the least values
and with each option.

A run on kind showed three facts. Both pods pass the Pod Security standard
`restricted`. The seed can get and update the four Secrets and do nothing else. A
second run of the seed writes nothing. A second run on kind showed that the publisher
has the same rights as the seed. The kubeconfig commands of [Approve the records with a
pipeline](../automation/observer.md#approve-the-records-with-a-pipeline) gave it a
kubeconfig that works.

## The records

`observer-records.sh` writes the records as Secrets on standard output. It
calls no Kubernetes API, so the pipeline gives the output to kubectl. An apply
makes the Secrets, and a replace changes them:

```bash
scripts/ci/observer-records.sh --first-seen <cluster uid> \
  | kubectl apply --server-side -f -
scripts/ci/observer-records.sh --revision "$GIT_SHA" releases/*.json \
  | kubectl replace -f -
```

Use `--server-side` for an apply. A client-side apply copies each Secret to an
annotation, and that annotation has a limit of 256 KiB. A replace sends each Secret
whole, so it removes each key that the output does not hold. An apply keeps a key
that another writer made, such as a key of the seed. A run on kind showed both: after
a seed, an apply kept a first-seen record beside the approved records, and a replace
removed it. A `helm upgrade` after a replace kept the records.

| Option | Meaning |
| --- | --- |
| `--revision REV` | The records are the files that you name. `REV` is the Git revision that a review approved. `meta.json` says `approved`. |
| `--first-seen UID` | The records are what each profile of the cluster holds now. No person approved that content, so `meta.json` says `first-seen`, and each screen of the observer says so. |
| `--namespace NAME` | The namespace of the Secrets. The default is `strata-observer`. |

The script gzips each record. It puts the records in four Secrets, each in the
first Secret that has room, with a limit of 900 000 characters for each Secret.
`meta.json` is in the first Secret. A Secret with no record is empty, and the
apply then removes the content that an older apply put there. The step shows the
names of the Secrets and of the records, and cuts the content:

```text
{{#include ../output/observer-records.txt}}
```

The script stops with exit `2`, and writes nothing to standard output, in these
cases:

| Case | Message |
| --- | --- |
| An option with no value, an empty value, or a value of only spaces | `<option> needs a value` |
| No flag, or both flags | `give --revision or --first-seen, and not both` |
| `--first-seen` with a file | `--first-seen takes no record file` |
| A file that is not a record of a profile | `<file> is not a profile record` |
| Two records of one profile version | `two records are for <key>` |
| No record | `no record` |
| Records that do not fit in four Secrets | `the records do not fit in four Secrets: <key>` |

A record of a cluster is never in a Secret. It holds the clear values of the
variables, so the script refuses it. `--first-seen` reads the cluster, and it
writes only the records of its profiles.

## Check the files

```bash
just observer-manifests     # kubectl kustomize deploy/observer holds four objects
just observer-manifests-pods # examples/observer-pods, which lists the base and the component: six objects and the flag --read-pods
just observer-manifests-alerts # examples/observer-alerts, which lists the base and the component: five objects and the flag --alerts
just observer-image         # strata-observer:dev, from the static binary of this tree
just live-observer-kind     # the observer on kind
just live-observer          # the observer on cluster A, from a kubectl apply and from a profile
just live-observer-images   # the observer on cluster A reads the digest of each pod image
```

`just observer-image` needs `cross` and Docker. `just live-observer-kind` runs
[`observer-kind.sh`](./live-runs.md#observer-kindsh) on a kind cluster. It makes
sure of these facts:

- The pod is Ready, runs as non-root, has a read-only root, and has no token.
- `kubectl apply --server-side` accepts the output of the records script, also for
  `--first-seen`.
- The page answers through `kubectl port-forward deploy/strata-observer` for a
  user with only the reader role.
- Another pod does not reach the page.
- A mirror for `vendor.example` serves a pod, and the component lets the observer read
  the pods (stage 7).

`tests/observer_deploy.rs` compares each manifest and the component with the code of
the observer and with the records script. `tests/ci_scripts.rs` tests the script with a stand-in
for `strata`. `tests/workflows.rs` tests the steps of the workflow.

## Check a real cluster

`just live-observer` runs [`observer.sh`](./live-runs.md#observersh) on cluster
A of the live example. It needs `kubectl` and `go`. The nodes pull the public image
with no pull Secret. `OBSERVER_IMAGE` names the image. The default is the image of
the version in `Cargo.toml`.

The script installs the observer in two ways, one after the other. Way 1 is a
plain `kubectl apply` of the output of `kubectl kustomize`. An overlay in the
folder of the run sets the image and two short periods. Way 2
is an add-on profile in Palette. The profile holds the rendered manifests as one
manifest layer. The script makes the namespace and the Secret of the key with
`kubectl` first, because the key must not be in a profile.

The script makes sure of these facts:

- The namespace enforces `restricted`, the standard admits the pod, and the pod is
  Ready.
- The pod runs the public image and names no pull Secret.
- The first cycle of the pod reaches Palette from a node of the cluster.
- The page holds no finding at the baseline, and its status of each profile is
  the status of `strata verify` and `strata compare`.
- A user with only the reader role opens the page. A user with no role does not.
  A pod of another namespace cannot connect.
- An edit in place of the add-on version gives the finding `published-changed`
  with the actor. No route and no line of the log shows the value of a variable.
- A wrong key gives the page state `lost`, and the right key gives `ok` again. A
  restart empties the state.
- A profile of the observer shows as `no-record` under "Not checked". It is not a
  drift, and the other profiles of the cluster stay the same.

The script counts the requests of a content cycle and of a versions cycle.
`count-requests` is between `strata` and Palette, and it writes one line for each
request. The lines hold the method and the path, and no query and no key.

The undo runs at the end, also after a failed check. It reverts the edit, removes
the profile from the cluster, and deletes the namespace. The script deletes no
cluster. `just live-down` deletes it.

## Check the digests on a real cluster

`just live-observer-images` runs
[`observer-images.sh`](./live-runs.md#observer-imagessh) on cluster A. It needs
`kubectl` and `crane`. `OBSERVER_IMAGE`
names the image of the observer, and the image must hold the code of the commit
that you test. The script installs the observer with the component. Cluster A is
billable until `just live-down`.

The nodes pull the image of the observer from its public package with no pull
Secret, as in [Check a real cluster](#check-a-real-cluster). The script never
pushes that image to another registry. A pull request that changes the observer
builds the image with the tag `test-<short sha>`.

A temporary tag on `ttl.sh` holds one image, and then another. The images on
`ttl.sh` are copies of public images. The script runs pods on the tag and makes
sure of these facts:

- The first pod shows the first digest, and no finding names the tag.
- A new pod on the moved tag gives the finding `image-split`. When a new pod
  replaces the first pod, the finding is `image-moved`.
- A container that never started reads "Not checked". A container in a crash loop
  keeps its digest.
- The images that match no pack, such as the images of the agents of Palette,
  make no finding.
- The token of the observer gets and lists pods, and does nothing else.

The check `pull-policy` shows what the cluster does with a pod that has the pull
policy `IfNotPresent`. The undo removes the pods, the observer, the role, and the
binding, and it restores the values of the add-on.

[`observer-kind.sh`](./live-runs.md#observer-kindsh) has a stage with a local
registry and a containerd mirror for `vendor.example`. It shows how pods reach a
mirror.
