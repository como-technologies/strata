# Clusters

## Cluster tiers

```mermaid
flowchart LR
  doc["GET /v1/spectroclusters/{uid}"]
  cc["GET /v1/cloudconfigs/{kind}/{uid}<br/>with snapshot --shape"]
  release["the root<br/>the copies of the profiles"]
  applied["applied<br/>status.spcApply"]
  running["running<br/>status.packs"]
  config["GET /v1/spectroclusters/{uid}/config/rbacs<br/>GET /v1/spectroclusters/{uid}/config/namespaces"]
  policy["policy<br/>spec.clusterConfig, the bindings, the namespaces"]
  labels["labels<br/>metadata.labels"]
  shape["shape<br/>machine pools, cloud part"]
  doc --> release
  doc --> applied
  doc --> running
  doc --> policy
  config --> policy
  doc --> labels
  cc --> shape
```

Beside the copies of its profiles, the document of a cluster,
`GET /v1/spectroclusters/{uid}`, holds what Palette reports of the cluster
itself. A cluster on AWS gives these fields:

- `status.spcApply`: `spcHash` and `spcInfraHash`, two digests of 128 hex digits
  that Palette computes of the spec it applied, with `actionType`,
  `lastModifiedTime`, and `patchAppliedTime`. The field `crdDigest` is
  empty, and omitted, for a cluster of a built-in cloud; only a custom cloud
  type sets it.
- `status.packs[]`: each pack that the cluster reconciled, with `name`,
  `version`, `profileUid`, and a `condition` such as `InstallSuccess` or
  `PackServicesReady`.
- `spec.clusterConfig`: `machineManagementConfig.osPatchConfig`,
  `lifecycleConfig`, `machineHealthConfig`, `timezone`, `clusterResources`,
  `clusterRbac`, and the host and hybrid cluster config. `status.fips.mode` is
  beside it. Palette omits `updateWorkerPoolsInParallel`,
  `controlPlaneHealthCheckTimeout`, and `clusterMetaAttribute` when nobody set
  them: a cluster of the live example gives none of the three.
- `status.spcApply.actionType`: `DownloadAndInstall` for a cluster of the live
  example.
- `clusterResources` holds only references to the role bindings and the
  namespaces: a uid, a name, and a kind for each. The bindings and the
  namespaces are on routes of their own,
  `GET /v1/spectroclusters/{uid}/config/rbacs` and
  `GET /v1/spectroclusters/{uid}/config/namespaces`. Each answers `items`. A
  deleted cluster of the live example gives `{"items": []}` for each. For a
  uid that is not a cluster of the project, Palette answers HTTP 404 with the
  code `ResourceNotFound`. For the key of an active user with no role in the
  project, the bindings route answers HTTP 500, and not 403. The body holds the
  code `ResourceAccessDenied`, and a message that names the project.
- Three routes need `cluster.get`: the bindings route, the namespaces route,
  and `GET /v1/spectroclusters/{uid}/repave/status`. For a key whose role in the
  project does not give it, each answers HTTP 500, and not 403. The body holds
  the code `OperationForbidden`, and a message that names `cluster.get`. Stage
  8 of [tiers.sh](../../development/live-runs.md#tierssh) reads the three
  routes with such a key, and gets this answer from each one.
- An item of the bindings route with `spec.isSystem` true is a role binding of
  the system. In such an item, each binding holds only the subject that is the
  user of the key. The answer drops a binding with no such subject, and keeps
  the item. So the keys of two users get different bindings for one cluster:
  see [Two keys and a role binding of the system](#two-keys-and-a-role-binding-of-the-system).
  The code of Palette shows that this is true also for the key of a tenant
  admin. Strata keeps each such binding out of the hash of the policy tier: see
  [A role binding of the system](../../reference/cases/snapshot.md#a-role-binding-of-the-system).
- Palette takes an edit of the subjects of a binding through
  `PUT /v1/spectroclusters/{uid}/config/rbacs`, and the bindings route then
  gives the new subject. The edit also changes the `spcHash` of the cluster.
  Stage 5 of [tiers.sh](../../development/live-runs.md#tierssh) shows it.
- `metadata.labels`: the tags that the cluster was created with, as a map.
- `spec.cloudConfigRef`: the kind and uid of the cloud config, whose document,
  `GET /v1/cloudconfigs/{kind}/{uid}`, holds `spec.machinePoolConfig[]` and
  `spec.clusterConfig`.

The API reference of Palette gives each cloud type its own model of the cloud
config, with its own machine pool fields and cloud part fields. The cloud
config of AKS has the model of Azure, and that of GKE the model of GCP. The
cloud type of CloudStack is `apache-cloudstack`. On AWS,
each machine pool also gives `instanceConfig`, the CPUs and the memory of the
instance type, and `machinePoolProperties.archType`, such as `amd64`. See
[tiers.sh](../../development/live-runs.md#tierssh).

Palette omits a field that has no value. The AWS cluster of the live
example sets no override on a machine pool. So no pool of its cloud config holds
`overrideClusterAPIConfig`, `overrideHealthCheckConfiguration`, or
`overrideKubeadmConfiguration`. Its `spec.clusterConfig` holds `hybridConfig`,
`region`, and `sshKeyName`.

The API reference of Palette gives `overrideClusterAPIConfig` and
`overrideHealthCheckConfiguration` to each machine pool. A pool of the create
body holds them in `poolConfig`. Each pool of `spec.machinePoolConfig` of the
cloud config holds them as fields of the pool. The cloud config of an AWS
cluster also holds `overrideClusterAPIConfig` for the whole cluster, in
`spec.clusterConfig`. So the `shape` tier keeps the override of the cluster in
its cloud part, and the override of a pool in the pool.

Stage 7 of [tiers.sh](../../development/live-runs.md#tierssh) shows where
Palette holds each override of a pool. The PUT of the worker pool of the live
cluster takes both overrides in its `poolConfig`. The cloud config then holds
each one as a field of that pool in `spec.machinePoolConfig`. The cloud part
holds neither: `spec.clusterConfig` has no value for `overrideClusterAPIConfig`
or `overrideHealthCheckConfiguration`. An override of a pool does not reach the
level of the cluster. A new record keeps both overrides in the `shape` tier of
that pool alone. After the PUT of the pool as before, the cloud config holds
neither override again.

On a managed engine, the `spec.clusterConfig` of the cloud config also holds
the control plane that the cloud runs. On EKS it holds `endpointAccess` and
`addons`. On GKE it holds `managedClusterConfig`, with the `location`, and
`overrideClusterAPIConfig`, the cluster API override of the cluster, such as
its release channel. A GKE machine pool has no zones: its `azs` is null. See
[eks.sh](../../development/live-runs.md#ekssh) and
[gke.sh](../../development/live-runs.md#gkesh).

Two clusters from one definition give one `spcInfraHash`, and each its own
`spcHash`. A change of the timezone and the labels of a cluster, through the
API, changes its `spcHash`. The other tiers of the two clusters are the same:
`status.packs`, `spec.clusterConfig`, the machine pools, and the labels. See
[tiers.sh](../../development/live-runs.md#tierssh).

Strata records these as tiers: see
[More of the cluster than its release](../../commands/snapshot/cluster.md#more-of-the-cluster-than-its-release).
It omits the times and the conditions, which change with no change of the
cluster. Between two clusters, the `applied` tier compares `spcInfraHash` alone.

## Two keys and a role binding of the system

Stage 10 of [tiers.sh](../../development/live-runs.md#tierssh) reads the role
bindings of cluster A with the key of the example and with a second key. The
user of the second key has the role Project Viewer in the project. For a role
binding of the system, cluster A needs a setting of its own, beside a setting
of the tenant. The variable `k8s_identity_provider` of the live example gives
the setting of the cluster: see
[Prerequisites](../../development/live-example.md#prerequisites).

Both keys get HTTP 200, and each answer has a role binding of the system. In
each answer, that item holds one binding with one subject, the user of the key.
The role of the binding is `cluster-admin` for the key of the example, and
`view` for the second key. So each key reads only its own binding of the
system. The other bindings are the same in the two answers.

Each record of cluster A keeps the binding of the system out of the hash of the
policy tier. It names the binding in `systemRbacs`. So the policy tier of the
two records is the same: see
[A role binding of the system](../../reference/cases/snapshot.md#a-role-binding-of-the-system).

## Cluster copies

Each cluster runs its own copy of the manifests of a profile. The copy keeps
the uid of the profile, and each manifest of it is a document with a uid of its
own. `GET /v1/spectroclusters/<uid>/profiles/packs/manifests` serves it.
A `cluster:<uid>` ref records that copy. **So a cluster record shows what the
cluster got, and not what its profile holds now.**

```mermaid
sequenceDiagram
  actor Person
  participant V as profile version
  participant N as notification
  participant C as cluster copy
  Person->>V: an edit in place, and a publish
  Note over V: same uid, same version<br/>a record from before: DRIFT
  V->>N: opens: an update waits
  Note over C: keeps its copy<br/>a record of it verifies
  Person->>C: accepts the update
  Note over C: takes the edit
  C->>N: isDone: true
```

What follows from that, around an edit in place. The
`immutable-clusterprofiles` flag of the Spectro Cloud provider changes none of
it:

| Step | What Palette does |
| --- | --- |
| Edit a published version in place | The API takes it. With the flag, the provider refuses the same edit at plan time; without it, the provider plans an update in place. |
| A cluster that ran before the edit | Keeps its old copy. `verify` passes on its record, and the record of the version compares `IDENTICAL` with it. |
| The record of the version from before the edit | `verify` reports `DRIFT`. |
| A cluster created after the edit | Runs the edited content. A comparison of the two clusters shows the change, and notes that both sides are the same version. |
| The update pushed to the first cluster, with its notification left open | Its copy takes the edit within three minutes. |
| The update accepted on the first cluster | The two clusters match. The record from before the edit reports `DRIFT`. |

Case 1 of [platform.sh](../../development/live-runs.md#platformsh) shows the
`verify` of the second row on a cluster with nine profiles. The record of
`wilma` verifies while the edit in place of `wilma-security` waits.

So `compare` of two cluster records shows a change exactly when the clusters run
different content, and strata needs no record of the updates that wait for a
cluster.

Case 2 of [platform-boundary.sh](../../development/live-runs.md#platform-boundarysh)
shows that a cluster keeps its old copy also when the edit in place changes the
version. With the flag off, the apply changes `wilma-security` from 1.0.0 to
1.1.0 and the tag of vault, with the same uid. The record of `wilma` from before
the edit compares `IDENTICAL` with `cluster:wilma` after it.

A copy has the variables of its profile too. `GET
/v1/spectroclusters/<uid>/variables` is an array with one entry for each applied
profile that declares a variable: the profile uid, and each variable with the
fields that the profile endpoint serves, plus `value`, the value the cluster
gives it. The value that a cluster gives is in the record, under
`source.cluster.variables`, and not in the root.

The two endpoints mask one field in two ways. For a sensitive variable that is
not a dropdown, the cluster endpoint gives `defaultValue: "********"`, also when
the profile has no default value. For no default value, the profile endpoint
gives `defaultValue: ""`: see
[The variables route](./profiles.md#the-variables-route). Both endpoints give
`********` for the value of each option of a sensitive dropdown variable. The
code of Palette shows it; no live run shows it yet.

For a sensitive variable that is not a dropdown, the variables hash reads
`********` as an empty default value. See
[The node hash and the root](../hashes.md#the-node-hash-and-the-root). So the
copy of a profile with a variable has the variables hash of the profile, and its
root equals the root of the profile. The record of the copy holds the default
value as the cluster endpoint gives it.

The endpoint gives `********` in place of the value of a sensitive variable,
when the value is not empty and the variable is not a dropdown. A live run shows
it for a value that comes from the default value of the profile: see the check
`masked-cluster-value` of
[masked-default.sh](../../development/live-runs.md#masked-defaultsh). The value
of a sensitive dropdown variable is the label of an option, and the endpoint
gives it as it is. The code of Palette shows it; no live run shows it yet. A
record holds no value of a sensitive variable: see
[What a cluster record holds](../../commands/snapshot/cluster.md#what-a-cluster-record-holds).

A change of that value is a change to the cluster, and not to the copy. The
Spectro Cloud provider sends it as `variables` of the profile on the cluster
resource. The audit log gets a new entry for the cluster, and its action says
who "updated the cluster variables on the cluster `<name>`". The variables endpoint
gives the new value. A record of the copy from before verifies, and a comparison
of the records from before and after reports the copy unchanged and one
variable value changed.

Case 4 of [platform.sh](../../development/live-runs.md#platformsh) shows it for
the variable `domain` of five profiles of one cluster. The variables endpoint
gives each profile the new value, and `compare` of the records exits `0`.

Palette says when a copy is behind its profile
([Cluster updates](https://docs.spectrocloud.com/clusters/cluster-management/cluster-updates/)).
`GET /v1/notifications/spectrocluster/<uid>` lists the notifications of a
cluster, newest first, with `items: null` when there are none. An edit in place
of a profile that the cluster runs opens one notification: `action.actionType`
is `NotifyActionClusterProfileUpdate`, `action.isDone` is `false`, and
`action.events` names the profile uid and each change:

| Change | Event `type` | `message` |
| --- | --- | --- |
| A manifest | `PackManifestUpdate` | `Manifest '<m>' is updated in the pack '<p>(<p>)'` |
| Pack values | `PackValuesUpdate` | `<display name> <pack> <version> values are updated` |

The update stops waiting when:

- The cluster takes the change, and the notification is done
  (`isDone: true`). A push of the content without `resolveNotification` closes
  the events of values and manifests that the push takes; the notification is
  done when no event is left. An event of a version, an added pack, or a
  removed pack stays until the cluster takes it.
- An edit gives the profile the content of the cluster's copy again. Palette
  removes each event that the edit undoes, and the notification with the last
  one. The cluster does not update.

A new version number alone, in place, opens no notification: the copy holds
the same content. A notification that is done stays in the list.

`GET /v1/spectroclusters/<uid>/profileUpdates` is no flag: it lists each profile
of the cluster also when no update waits. So strata reads the notifications,
and a cluster record says whether an update waits: see
[Whether an update waits](../../commands/snapshot/cluster.md#whether-an-update-waits). It is the content of the
update: `cluster:<uid>@pending` reads it. See
[The update that waits](other-objects.md#the-update-that-waits).

### Behind is not different

Palette tells a cluster that an update of its profile waits. That is a
different question from the one that the record answers:

| Palette says | The record says | What happened |
| --- | --- | --- |
| an update waits | the release drifted, the cluster did not | somebody changed the published version; the cluster keeps its copy until a person accepts the update |
| no update waits | the cluster drifted | somebody changed the cluster, such as a value overridden on it; nothing in Palette waits for it |
| no update waits | nothing drifted | the cluster runs the approved release |

A value that a person overrides on a cluster opens no notification. Only the
record of the cluster shows it. See
[A cluster does not run its release](../../use-cases/cluster-release.md) and
[A published version is edited in place](../../use-cases/edited-in-place.md#read-the-two-verdicts-as-a-pair).

## An object that an edit drops from a manifest

A manifest layer holds manifests, and a manifest holds objects. Palette applies
the objects that the content names. An object that the content no longer names
stays.

When an edit in place drops an object from a manifest, and the cluster takes the
update, the object stays on the cluster. Palette does not delete it. A live run
shows this for a Deployment: the cluster took the update, and the Deployment was
still there after 20 minutes. See [image-digest.sh](../../development/live-runs.md#image-digestsh).

A person can remove the whole layer from the cluster. A live run did this, and
Palette deleted the Deployment of the layer. See
[observer.sh](../../development/live-runs.md#observersh).

| Step | What Palette does |
| --- | --- |
| An edit drops an object, and the cluster takes the update | The object stays. Palette applies the objects that the content still names. |
| A person changes a field that the content names, with `kubectl` | Palette gives the field the value of the content again. A live run shows it for the replicas of a Deployment: the field had its value again within 5 minutes. |
| A person deletes an object that the content still names, with `kubectl` | Palette does not make the object again. A live run shows it for a Deployment: it stayed gone for the 70 minutes of the reads. No run shows what Palette does with it at the next update of the layer. |
| A person removes the whole layer from the cluster | Palette deletes the objects that the content names at that time. A live run shows it for a Deployment. No run shows what Palette does with a namespace that the layer owns. |
| The same, for an object that an earlier edit dropped | No run shows this. The content at that time does not name the object. |

Palette reports no change and no delete with `kubectl`. After each one, the
condition of the pack of the layer stays `Ready`, with the reason
`PackServicesReady`. The cluster gets no event about it. After the change of a
field, `compare` of the cluster copy finds no change: the copy that Palette
holds for the cluster does not change. No check runs `compare` after the
delete. A live run shows each of these facts: see
[hand-edit.sh](../../development/live-runs.md#hand-editsh).

To remove an object that the content dropped, delete it on the cluster with
`kubectl`. Edit the content first, because Palette applies each object that the
content names. The check `undo-delete` of `image-digest.sh` does this, so the
run leaves the cluster clean.

## The pods of a cluster

Palette lists the pods of a cluster with `POST /v1/dashboard/spectroclusters/{uid}/workloads/pod`.
The request reads and changes nothing. A container has an `image` in its spec and an
`image` in its status. The answer has no field for the image ID, so it gives no digest.
The code of Palette shows this, and no run calls the route. So no route of Palette answers
[the question of the observer](../../automation/observer.md#the-pods-of-the-cluster):
which digest does each tag run as on this cluster?

The Kubernetes API of the cluster gives the digest, in the `imageID` of the status of
a container. A live run read the pods of cluster A and of a kind cluster. It shows
these facts of the cluster, which the observer uses:

| What | What the cluster does |
| --- | --- |
| The `imageID` of a container | It is `<repository>@sha256:<digest>`. All 78 containers of cluster A have this form. |
| An image for two architectures | The `imageID` holds the digest of the index, the same digest that `crane digest` prints. Two architectures give one digest. |
| A tag that moves in the registry | A pod that runs keeps its digest. A pod that a second node starts pulls the tag and runs the new digest. |
| A new pod on a node that holds the image | It runs the new digest, also with the pull policy `IfNotPresent`. The API server of cluster A runs the admission plugin `AlwaysPullImages`, which gives each pod the policy `Always`. |
| A container that never started | Its `imageID` is empty. |
| A container in a crash loop | Its `imageID` keeps the digest. |
| An image that kind loads from a local file | Its `imageID` is `sha256:<id>`, with no repository and no digest. |
| `status.image` | It differs from the image of the spec for 14 of the 78 containers of cluster A, because the runtime rewrites it. On kind, it named one image for two pods that the spec named differently, because the node held one image under several names. So the observer matches the image of the spec. |
| An image that a mirror at the level of the node serves | Containerd on the node asks the mirror first for the host of the image. `spec.image` and `imageID` keep the name of that host. The digest is the one that the mirror served. |
| An image string that a rule rewrites to the name of the mirror | `spec.image` and `imageID` name the mirror. So the image matches no pack by name and tag. |

A cluster that Palette builds also runs the agents of Palette. On cluster A, 29
images run in the pods. 16 of them match a pack by exact text, and 13 match none:
these are agents of Palette, such as `cluster-api` and `crony`. No pack names them.
[observer-images.sh](../../development/live-runs.md#observer-imagessh) shows each fact
about cluster A. The mirror rows come from the stage of
[observer-kind.sh](../../development/live-runs.md#observer-kindsh) that runs a mirror
on kind.

## The role that a key needs

A key has the role of its user. Each request of strata carries the uid of the
project. So a role in that project is enough for the requests of
[the observer](../../automation/observer.md), and it needs no tenant role. The
table gives the permission of each request.
[observer-role.sh](../../development/live-runs.md#observer-rolesh) shows the live run
of two roles.

| Requests | Permission | Built-in roles that hold it |
| --- | --- | --- |
| A profile version, its manifests, and its variables | `clusterProfile.get` | Cluster Profile Viewer, Cluster Viewer, Project Viewer, Tenant Viewer |
| A cluster, its variables, its role bindings, and its namespaces | `cluster.get` | Cluster Viewer, Project Viewer, Tenant Viewer |
| The manifests of a cluster | `cluster.get` and `clusterProfile.get` | Cluster Viewer, Project Viewer, Tenant Viewer |
| The audit log, for `verify --who` | `audit.list` | Project Viewer, Tenant Viewer. A Cluster or Cluster Profile role does not hold it. |
| The registries and their summaries | `packRegistry.list` | Cluster Profile Viewer, Cluster Viewer, Project Viewer, Tenant Viewer |
| The tags of a pack in one registry | `packRegistry.get` | The same roles. Any member of the project reads a registry of the system or the tenant. |
| The notifications of a cluster, and the list of packs | None | Any role in the project |

**Project Viewer is the least built-in role that gives every answer,
`verify --who` included.** A live run used a user with that role in the project and
no tenant role. Each request of the cycles answered HTTP 200. `verify`, the record of a
cluster, and `behind` each exited 0. The click "Ask Palette" of the observer sends one more
request, a `POST` to the validate route. With that role, it answered HTTP 200. That
request has a result for Project Viewer only.

Cluster Viewer alone gives every answer except the audit log. The audit log answers
HTTP 403 with the code `AccessDenied`, and the message names `audit.list`. Then
`verify --who` keeps its verdict and cannot name the writer: see
[When strata cannot read the log](../../reference/cases/verify.md#when-strata-cannot-read-the-log).

The live run used these two roles only. The column of the built-in roles comes from
the code of Palette. A custom role at project scope needs `cluster.get`,
`clusterProfile.get`, `packRegistry.get`, `packRegistry.list`, and `audit.list`. A
virtual cluster needs `virtualCluster.get` too.

Strata writes `********` over each copy of the key of the run in the body of an
error, before it prints or keeps the error. It also masks a copy that a letter
or a digit touches, as after the escape `\n` or the URL code `%3D`. A key of
fewer than 16 characters can be a part of a word, so strata masks only its
whole copies. So the terminal, `--json`, a record, and the log of a job hold
no copy of the key. Stage 9 of [tiers.sh](../../development/live-runs.md#tierssh)
sends a key that no tenant has. The output and the errors of
`strata list projects` hold no copy of it.

The tier `palette` of [`strata preflight`](../../commands/preflight/tiers.md#the-key-of-the-live-tier)
sends more requests. The validate route of a create needs a permission that a viewer role
does not give. The code of Palette shows this table. A live run shows its first
row for Project Viewer: see
[The permission of the route](./validate-routes.md#the-permission-of-the-route).

| Requests | Permission | Built-in roles that hold it | The answer without it |
| --- | --- | --- | --- |
| [The validate route of a create](./validate-routes.md#the-permission-of-the-route), `POST /v1/spectroclusters/{cloudType}/validate` | `cluster.create` | Project Admin, Cluster Admin, Tenant Admin, Tenant Project Admin. No viewer role and no editor role holds it. | HTTP 403, `AccessDenied` |
| A cloud account, and a list of the account with `cloudAccountUid`, such as the instance types | `cloudaccount.get` | Project Viewer and Cluster Viewer. Cluster Profile Viewer does not hold it. | HTTP 500, `OperationForbidden` |
| An edge host, `GET /v1/edgehosts/{uid}` | `edgehost.get` | Project Viewer and Cluster Viewer. Cluster Profile Viewer does not hold it. | HTTP 500, `OperationForbidden` |

A request without its permission gets one of these answers:

| Code | HTTP status | When |
| --- | --- | --- |
| `AccessDenied` | 403 | The route as a whole is refused: the audit log, the lists of registries, the saved tag filters, and the validate route of a create. |
| `OperationForbidden` | 500 | One object is refused: a profile, a cluster, or a registry. |
| `NoRolesAssociated` | 500 | The user has no role at all. |
| `ResourceAccessDenied` | 500 | No role of the user in the project of the request gives the access: the user has no role there, or a role without the permission of a listing. |

The profile listing and the cluster listing check the role in the project of
the request: `clusterProfile.list` and `cluster.list`. When no role there gives
the permission, each listing answers HTTP 500 with `ResourceAccessDenied`, and
not 403. The message names the project by its name, or by its uid when the key
has no role in the project, as in `Project 'dev' access denied`. Stage 8 of
[tiers.sh](../../development/live-runs.md#tierssh) runs `strata list` with a
role in the project that gives `clusterProfile.list` and not `cluster.list`. The
cluster listing answers HTTP 500 with `ResourceAccessDenied`, and the profile
listing gives the profiles. The code of Palette shows the refusal of the profile
listing and the message of each listing; no live run shows them yet.

The saved tag filters need `filter.list` in the tenant. Without it, Palette
answers HTTP 403 with `AccessDenied`, and the message names `filter.list`. A
live run shows the status and the code for a key with Project Viewer alone: see
[The reach of a search](#the-reach-of-a-search). The code of Palette shows the
message; no live run shows it yet.

Palette refuses a deleted key with HTTP 401 at the next request. Case 3 of
[platform-boundary.sh](../../development/live-runs.md#platform-boundarysh)
deletes the key of a user with `DELETE /v1/apiKeys/{uid}`, at tenant scope. A
live run shows the 401 at the first cycle of the observer after the delete. The
code of Palette shows the code `UnAuthorizedAccess`; no live run shows it yet.

Strata sends no denial again, and its message names what Palette denied: see
[Refusals that strata does not send again](../../reference/errors.md#refusals-that-strata-does-not-send-again).
`strata list` keeps each kind that it read: see
[A kind that the key cannot read](../../commands/list.md#a-kind-that-the-key-cannot-read).

## The roles of the key

The header of [`strata tui`](../../commands/tui.md#the-frame-and-the-keys) shows the
names of the roles of the key. Three routes give them, and strata sends each one
with no project. A live run shows the answer of each route for a key with
`user.get`: see [tui.sh](../../development/live-runs.md#tuish). The code of
Palette shows the two refusals; no live run shows them yet.

| Request | What Palette gives | Permission | The answer without it |
| --- | --- | --- | --- |
| `GET /v1/users/info` | The user of the key: `userUid`, `tenantUid`, and `orgName`. It gives no role. The answer is the same with each `ProjectUid`. | None | A key that Palette does not know gets HTTP 401 with `UnAuthorizedAccess`. |
| `GET /v1/users/{uid}/roles` | The roles of the user in the tenant, in `roles[]`. The roles of its teams are in `inheritedRoles[]`. Each role has a `name` and a `uid`. | None, for the user of the key | |
| `GET /v1/users/{uid}/projects` | Each project of the user in `projects[]`, with its `uid`, its `roles[]`, and its `inheritedRoles[]`. | `user.get` in the tenant, also for the user of the key | HTTP 403, `AccessDenied` |

So a key with roles in a project and no role in the tenant reads no project role.
The header then shows the refusal of `user.get`, with its code.

## The order of the profiles of a cluster

`spec.clusterProfileTemplates` of a cluster lists its profiles in the order the
request that made the cluster gave them. That order carries no meaning. Since
provider 0.28.1, the Spectro Cloud provider sends `cluster_profile` as a set,
hashed over the whole block with the profile uid in it. A new uid moves a
profile to another position. So two clusters built from one definition can list
the profiles in two orders. So strata orders them itself: a cluster record lists
the cluster or infra profile first and then the others by name, and merges their
packs in that order, so two clusters built from one definition have one merged
root. A check of what a cluster runs compares the set of profiles, and [the
knurl adapter](../../automation/knurl.md) gives the copies that a cluster holds by
name.

A `PUT` of a cluster's profiles in the other order, with the uids it has,
changes nothing: the document keeps the stored order. The audit log gets an
update of the cluster.

A `PUT` and a `PATCH` of the profiles of a cluster keep the order of the
profiles that the cluster has. Each new uid goes to the end, also when the
body gives it first. A `PUT` drops each profile that its body does not name. A
`PATCH` keeps them, and drops the profile that the field `replaceWithProfile`
of an entry names. Provider 0.30.1 and 0.30.7 send a new version of a profile
in that form, and the code of 0.30.9 does the same.

So an added profile goes to the end of the list. A new version of the
infrastructure profile has a new uid, so it goes to the end too. After that
upgrade, an add-on profile is at position 0 on each cluster that has one. The
cluster summary, `GET /v1/dashboard/spectroclusters/{uid}`, gives the profile
at position 0 as `spec.clusterProfileTemplate`, so it then names that add-on
profile. The rule `position-zero` of `strata preflight` warns about it.

The rule names two effects of an add-on profile at position 0. A client that
reads `spec.clusterProfileTemplate` gets that profile, and the FIPS guard of the
console reads it in a FIPS tenant. The position of an add-on profile does not
change the answer of the repave check. That check reads only the OS and the
Kubernetes layers: see
[The impact levels](../../reference/impact.md#the-impact-levels). An add-on
profile holds neither layer: see
[The gaps that strata fills](profiles.md#the-gaps-that-strata-fills).

A cluster with no change keeps its stored order. Stage 4 of
[order.sh](../../development/live-runs.md#ordersh) shows it, with a second
cluster as the control. The stage also shows that an added profile goes to the
end when the `PUT` gives it first. The `PATCH` of an upgrade puts the new
version of the infrastructure profile at the end. Then the summary of the
cluster names an add-on profile.

The order that strata gives a cluster record does not depend on the stored
order. So a change of the stored order changes no root of a record.

The stored order is no install order either. No run establishes the install
order of the packs of two add-on profiles: see
[What no run covers](limits.md#what-no-run-covers).

The order of the packs inside a profile is no install order either. Each add-on
pack has an install priority: the key `spectrocloud.com/install-priority` under
`pack:` in its values, `0` unless set. The lowest value installs first. Packs
with one value install together, and the next value waits for their readiness
checks
([Install Order](https://docs.spectrocloud.com/profiles/cluster-profiles/create-cluster-profiles/create-addon-profile/#install-order)).
The priority is in the values, so the values hash and the root cover it, and a
change to it is an `AUTHORED` change. The list order is content because Palette
keeps it: two orders are two published versions.

## One pack in two profiles of a cluster

Palette keeps one pack name in one profile of a workload scope of a cluster. The
two scopes are the system scope and the app scope. Each route below refuses a
second pin of that name in another profile of the same scope, at the point where
the second pin reaches the cluster. A live run of case 2 of
[platform.sh](../../development/live-runs.md#platformsh) shows each error code
of the table, and that the version keeps its content. It shows the HTTP status
of the move alone. The code of Palette shows the other statuses.

| Request | Answer of Palette |
| --- | --- |
| An edit in place, `PUT /v1/clusterprofiles/{uid}`, of a version that a cluster runs. The edit adds a pack that another profile of that cluster pins. | HTTP 500, `ClusterProfilePacksInConflict`. The message names each such cluster. The version keeps its content. |
| A new version with that pack, which no cluster runs. | Palette makes it, because no cluster runs it. |
| A move of the cluster to that version: `PUT` or `PATCH /v1/spectroclusters/{uid}/profiles`. | HTTP 500, `DuplicateClusterPacksForbidden`. The message names the pack. |
| The same move, as a question to `POST /v1/spectroclusters/{uid}/validate/packs`. | HTTP 500, `DuplicateClusterPacksForbidden`. See [The validate routes](validate-routes.md). |

Palette checks one name in two profiles before two versions of one pack. So
the move of a second pin at another version gives
`DuplicateClusterPacksForbidden`, and not `MultiPackVersionsForbidden`.

Strata asks Palette, and copies no rule. `compare --validate` prints the refusal
of the move as the answer of Palette, and `behind` prints it under `bump to`:
see [Errors](../../reference/errors.md).

## What the cluster listing answers

`GET /v1/dashboard/spectroclusters/meta` is the listing that `strata list
clusters` reads. **It names no profile.** Each entry holds:

| Part | Fields |
| --- | --- |
| `metadata` | `name`, `uid`, `creationTimestamp`, `lastModifiedTimestamp`, `deletionTimestamp`, the labels, and the annotations |
| `spec` | `cloudType`, `cloudAccountUid`, `cloudRegion`, `clusterType`, `archType`, `location`, and `tags` |
| `status` | `state` |

So the profiles that a cluster applies need the cluster document itself,
`GET /v1/spectroclusters/{uid}`, and its `spec.clusterProfileTemplates`. That is
one request for each cluster, which is why `strata list clusters --detail` asks
for them and a plain `strata list` does not.

The listing names no health either, and neither does the cluster document. The
cluster summary, `GET /v1/dashboard/spectroclusters/{uid}`, gives
`status.health.state`: `Healthy` or `UnHealthy`, with the conditions that made
it so. [The knurl adapter](../../automation/knurl.md) reads it there.

## An imported cluster

The listing gives each cluster a `clusterType`. `PureManage` is a cluster that
Palette built. `AlloyMonitor`, `AlloyAssist`, and `AlloyExtend` are the types
of a cluster that a person imported. They mean no cloud account, a cloud
account, and the extensions of Palette. The listing gives cluster A of the live
example `PureManage`: see
[The type of a cluster that Palette builds](../../development/live-runs.md#the-type-of-a-cluster-that-palette-builds).

A person imports a cluster in read-only mode or in full permission mode. In
read-only mode Palette applies no add-on profile to the cluster. In full
permission mode it applies add-on profiles, and in no mode a cluster profile
([Imported clusters](https://docs.spectrocloud.com/clusters/imported-clusters/)).

The listing gives no import mode: the console shows it. So the row of
`strata list clusters --detail` says only that the cluster is imported, when it
has no profile. No run imports a cluster: see
[What no run covers](limits.md).

The consumer list of a profile version, `status.inUseClusters`, is what Palette
computes when it is asked: in the project of the request, or in every project at
tenant scope. It names virtual clusters, and no deleted cluster. When Palette
cannot compute it, the list comes back empty, with no error in the answer. So
`consumers` asks the cluster search as well, and names a cluster that applies
the version and is not in the list.

**The listing omits each virtual cluster.** A virtual cluster has the cloud
type `nested`, and the listing has no cluster of that cloud type. The search
omits them too, unless a condition asks for the environment `nested`. Then
it gives them, with the cluster group and the host cluster of each in
`status.virtual`.

So `list clusters` and `cluster:<name>` send the search with that one
condition, in the scope of the listing. A query sends the search a second time,
with the condition added. The checks `member-listed`, `member-listed-group`,
and `member-by-name` of `cluster-group.sh` show it on a live tenant.
`list clusters` names the virtual cluster beside its host cluster, with its
group and its host in `virtual`. `cluster:<name>` of the virtual cluster
resolves to its uid. See
[cluster-group.sh](../../development/live-runs.md#cluster-groupsh).

The listing answers a JSON array at the top level, and not an object with
`items` ([Palette API reference](https://docs.spectrocloud.com/api/v1/)). Strata
reads both shapes.

**The search.** `POST /v1/dashboard/spectroclusters/search` is the listing that
Palette recommends. `GET .../search/schema` names the properties it takes,
`tags` among them. It gives each cluster with its labels, and a summary with the
cloud, the project by name and uid, and the profiles that the cluster runs, and
no `spec`. At tenant scope it searches
every project the key can read. It pages on `listmeta.continue`, 50 to a page.

**Tags are labels.** The provider writes `tags = ["env:prod"]` into
`metadata.labels` as `env=prod`, and a tag with no colon, `prod`, as
`prod=spectro__tag`. The search reads a value of `tags` as `<key>:<value>`, or
as `<key>` for a label that must be there, with the operator `eq`. The listing
and the cluster document carry the same labels.

**Saved tag filters** belong to the tenant: `GET /v1/filters/metadata?filterType=tag`
lists them, and `GET /v1/filters/tag/{uid}` gives the conditions of one. Neither route is an
operation of the project scope. A request that names a project gets HTTP 403 with the code
`ProjectUidIsNotEmpty`, also with `filterType=tag`. The key is right: the request must name no
project. Strata sends both requests at tenant scope.

The query takes `tag`, `meta`, or `resource`.
With no `filterType`, the listing gives the filters of each type. The
search takes no filter uid, so strata turns the conditions into a search. The
code of Palette gives the rest: a key with no value means the label is
there, `negation` turns a condition with values over, and the search lists no
virtual cluster unless its filter asks for the environment `nested`.

**The search by profile.** The property `clusterProfiles` takes the name of a
profile, and not its uid. Palette changes each name into the uids of every
profile with that name, with no scope, and then selects the clusters in the
scope of the request that run one of those uids. A value that is not the name
of a profile selects no cluster, so a search with the uid of a profile answers
nothing. So a search with `clusterProfiles eq <name>` gives the clusters that
run any version of the profile, and the same search with `environment eq
nested` gives the virtual clusters whose own profiles include it. It does not
give a virtual cluster that runs the version through its cluster group: the
search reads a summary of each cluster, and the summary of such a virtual
cluster does not name the profiles of its group. So `consumers` also reads the
virtual clusters of each cluster group that pins the version. The item of a cluster does not say which
version it runs: on a live tenant, `specSummary.clusterProfileTemplates` is
empty. So strata reads the document of each cluster that the search names, and
keeps the clusters that run the version. The checks `search-profile-runs`,
`search-nested-misses-member`, `member-consumer-group`, and
`group-virtual-clusters` of `cluster-group.sh` show it on a live tenant: see
[cluster-group.sh](../../development/live-runs.md#cluster-groupsh).

## The reach of a search

The code of Palette shows these facts:

- The cluster search and the edge host search at tenant scope need `project.list`
  in the tenant. Without it, Palette answers HTTP 403 with `AccessDenied`. A
  live run shows this refusal of the cluster search, in the next list. No live
  run shows the refusal of the edge host search yet.
- With it, each search gives the projects where a role of the key gives the
  listing. The cluster search needs `cluster.list`, and the edge host search
  needs `edgehost.list`. It omits each other project, with no error. A role of the tenant, such
  as Tenant Viewer, gives the listing in each project.
- The search of one project, with its `ProjectUid`, answers HTTP 500 with the
  code `ResourceAccessDenied` when no role of the key there gives the listing.
  The message names the project by its name, as in `Project 'staging' access
  denied`. No live run shows this refusal yet.
- At tenant scope, the project listing holds each project of the tenant only for
  a key whose role gives `project.list` in the tenant. For another key, it holds
  the projects of its roles. A live run shows it for a key with Project Viewer
  in one project: the listing holds that project alone.
- A profile of a project is for the clusters of its project. Each project of
  the tenant can use a profile of the tenant. The profile document names the
  project of a profile of a project in `metadata.annotations.projectUid`.

The code of Palette shows these facts of a key whose one role is Project Viewer in
one project:

- The role holds `project.list` and `cluster.list` in its project alone. So the
  cluster search at tenant scope answers HTTP 403 with `AccessDenied`, and the
  message names `project.list` in the scope `tenant`. A live run shows the
  status and the code. No live run shows the message yet.
- The search of its project, with that `ProjectUid`, gives the clusters of the
  project. Each item names its project in `specSummary.projectMeta` and in
  `metadata.annotations.projectUid`. A live run shows the clusters of the
  project, and the project in `specSummary.projectMeta`.
- The listing of the saved tag filters needs `filter.list` in the tenant, and one
  filter, `GET /v1/filters/tag/{uid}`, needs `filter.get`. No role of a project
  holds either. The listing answers HTTP 403 with `AccessDenied`, and one filter
  answers HTTP 500 with `OperationForbidden`. A live run shows both answers.
- Tenant Viewer, Tenant Admin, and Tenant Project Admin hold `filter.list`,
  `filter.get`, and `project.list` in the tenant.

So [the observer of a set of clusters](../../automation/observer-clusters.md)
searches the project of each key, and `filter:` needs a role of the tenant. The
checks `filters-role-says`, `filter-role-says`, `search-role-tenant-says`, and
`search-role-project-says` of
[observer-clusters.sh](../../development/live-runs.md#observer-clusterssh) show it
on a live tenant.

So [`strata consumers`](../../commands/consumers.md#a-profile-of-the-tenant)
searches each project of the tenant listing for a profile of the tenant or of
the system. It names each project whose search Palette refuses. A live run
shows the searches with a key that reads each project. The checks
`tenant-consumers` and `tenant-consumers-projects` of
[scope.sh](../../development/live-runs.md#scopesh) show that Palette answers the
search of each project of the tenant listing. The check
`release-consumers-edge-hosts` shows that the edge host search of one project
answers, beside the search at tenant scope.

## A deleted cluster

A deleted cluster leaves this listing and keeps its document:
`GET /v1/spectroclusters/<uid>` still answers `200`, with the state `Deleted`.
Strata resolves `cluster:<name>` through the listing and the search of the
virtual clusters. So the name does not go ambiguous when one cluster is deleted
and built again.

A deletion through the API behaves in the same way. `DELETE
/v1/spectroclusters/<uid>` is accepted at once. While the cluster goes, the
listing keeps it with the state `Deleting`, and `consumers` lists it with that
state and exits `1`. After, the listing drops it, the document reports
`Deleted`, and `consumers` lists nothing and exits `0`. An apply of the Spectro
Cloud provider then holds no cluster in the OpenTofu state.

The code of Palette gives the rest of the document. The delete sets
`metadata.isDeleted` to `true`, the time in `metadata.deletionTimestamp`, and
the annotation `deleted`, and keeps the spec. So `verify` of a record of the
cluster says `DRIFT: cluster <c> no longer exists: deleted <time>`, and not
`OK`. The states of a cluster are `Pending`, `Provisioning`, `Running`,
`Deleting`, `Deleted`, `Error`, `Importing`, `Adopting`, `Unknown`, `Paired`,
and `Pairing`. `verify` ends its verdict with each state that is not
`Running`. An edge host has the state `ready`, `unpaired`, or `in-use`, and a
cluster group has `status.isActive`. A 404 for the uid of an edge host or a
cluster group means that Palette no longer has it.

## The CAPA stack of an AWS account

Before Palette builds the cloud infrastructure of an AWS cluster, it applies a
CloudFormation stack to the account: `cluster-api-provider-aws-sigs-k8s-io`.
The stack holds six CAPA roles, four managed policies, and three instance
profiles. One stack serves each AWS cluster of the account.

Palette updates the stack at the first create after an upgrade of Palette. It
writes the tag `palette-version` on each role of the stack. One account shows
`4.9.24`, then `4.10.4`, then `4.10.12`. So the tag tells which release applied
the stack last. The updates of `4.9.24` and `4.10.4` changed only tags.

The update of `4.10.12` also changed the trust policy of the roles. That change
needs `iam:UpdateAssumeRolePolicy`, and the documented core policies of Palette
do not grant it. AWS refused the update with `AccessDenied`. Then AWS refused
the rollback for the same reason, and the stack stayed in
`UPDATE_ROLLBACK_FAILED`.

A stack in that state stops each AWS create of the account. Palette sends
`UpdateStack` again and again, and AWS refuses each one with `ValidationError`:
"is in UPDATE_ROLLBACK_FAILED state and can not be updated". The cluster stays
`Provisioning`, and no condition is `False`: the step
`CloudInfrastructureReady` does not start. Only the events of the cluster say
why. The documented policies do not grant `cloudformation:ContinueUpdateRollback`
or `cloudformation:DeleteStack`, so Palette cannot recover by itself. An
administrator of the account must continue the rollback, or delete the stack so
that Palette makes it again.

The rule `capa-manual-stack` describes the other way. With
`manageCloudFormationStackManually.enabled: true` in the values of the
Kubernetes pack, Palette makes no stack, and the roles and the instance
profiles must exist before the create. The landing zone of the account can own
them, so that a create does not change them. No live run shows this way yet.

`strata preflight` checks the stack before a build. `capa-bootstrap-stack`
reads its state, `capa-stack-update-denied` simulates the IAM actions of an
update, and `capa-stack-release-behind` compares the release in the tag with
`--release`. See
[After an upgrade of Palette](../../use-cases/stop-a-build.md#after-an-upgrade-of-palette).

## The API server behind an internal load balancer

Palette takes the create of a cluster whose API server is behind an internal
load balancer. A live run shows what the build does next:

| Cloud | The body | The build |
| --- | --- | --- |
| AWS | `controlPlaneLoadBalancer` is `internal` | The cluster stays `Provisioning` for one hour. The condition `ControlPlaneNodeAdditionDone` stays `False`, with the reason `LaunchControlPlaneNode`. |
| EKS | `controlPlaneLoadBalancer` is `internal`, and `endpointAccess.public` is `true` | The cluster gets to `Running`. |

`api-endpoint-reach` follows this result. It gives `FAIL` for the AWS body
before the build. On EKS, it does not read `controlPlaneLoadBalancer`, and it
gives `FAIL` for an endpoint that is private alone.
[api-server-reach.sh](../../development/live-runs.md#api-server-reachsh) gives
the checks. The API model of the cloud config of GCP and GKE holds no
`controlPlaneLoadBalancer` and no `endpointAccess`, so the rule names AWS and
EKS alone.

No live run shows an AKS cluster with a private API server yet, because the lab
has no cloud account of Azure. For a private API server, the AKS build reads
`apiServerAccessProfile.enablePrivateCluster` of the cloud config. Then it takes
`privateDNSZone` from `managedControlPlane.apiServerAccessProfile` of the values
of the Kubernetes pack, and not from the cloud config. Only the build of Azure
reads `infraLBConfig.apiServerLB`. The code of Palette shows it; no live run
shows it yet.

On AKS, `azure-private-api-server` reads the fields that the AKS build reads,
and checks the name of the zone that the docs of Palette give. The case
`aks-internal-lb` of `api-server-reach.sh` sets
`apiServerAccessProfile.enablePrivateCluster`. After a run of that case, the
rule follows its result.

## A cluster on GCP

A GCP cluster takes its node image from the project `spectro-image-build` of
Spectro Cloud, one image for each pair of OS and Kubernetes versions, such as
`u-2404-0-k-1356-0` for Ubuntu 24.04 and Kubernetes 1.35.6. Spectro Cloud shares
some of these images and not others: the image of Kubernetes 1.36.2 is not
shared, and that Kubernetes pack lists `gcp`. Palette takes such a profile and
such a cluster. The cluster then stays `Provisioning`, and each
attempt to make a machine fails with
`Required 'compute.images.useReadOnly' permission`.

The nodes of a GCP cluster run as the Compute Engine default service account of
the project, and the GCE cloud controller in the cluster calls the Compute API
with it. Without a role for that account on the project, the cloud controller
exits, the node keeps the taint `node.cloudprovider.kubernetes.io/uninitialized`,
no other pod starts, and the cluster stays `Provisioning` with its control plane
instance running. The cluster continues when the account gets
`roles/compute.admin`.

Strata reads a GCP cluster and its profiles with no change: see
[A second cloud: GCP](../../development/live-runs.md#a-second-cloud-gcp).
