# Edge hosts, cluster groups, and app profiles

A cluster is not the only object of Palette that holds profiles. An edge host,
a cluster group, and the update that waits for a cluster hold them in the shape
of `spec.clusterProfileTemplates`, which a cluster record already reads. An app
profile holds tiers, which are close to packs. This page states what each one
holds, and what an edit in place does to it.

```mermaid
flowchart LR
  profile["profile version"]
  cluster["cluster<br/>its own copy"]
  pending["update that waits<br/>profileUpdates"]
  host["edge host<br/>values: a copy<br/>manifests: by uid"]
  group["cluster group<br/>the pin"]
  member["virtual cluster<br/>its own copy"]
  profile -- "apply" --> cluster
  profile -- "an edit in place: the profile as it is now" --> pending
  profile -- "bind" --> host
  profile -- "pin" --> group
  group -- "at creation" --> member
```

## The update that waits

`GET /v1/spectroclusters/<uid>/profileUpdates` gives `profiles[]`, each a
profile template in the shape of `spec.clusterProfileTemplates`:

- It lists each profile of the cluster, also when no update waits. Then each
  entry is the copy that the cluster runs, and a record of
  `cluster:<uid>@pending` has the root of the cluster.
- After an edit in place of a profile, the entry of that profile is the profile
  as it is now, and a record of `@pending` has another root. Compare of the
  cluster with `@pending` names the pack that the edit changed, and no other: a
  manifest of the add-on version, or one value of the CSI pack of the release
  version.
- When the cluster takes the update, it runs the root of the pending record.
- Palette masks the sensitive values in the answer. When nothing waits, the
  pending record and the cluster record have one root all the same.

The code of Palette gives the rule: Palette puts the profile as it is now
in place of each profile that the open notification names, and keeps the other
profiles of the cluster.

A live run asks the repave question with the update that waits. For a manifest
of the add-on version, Palette answers no repave. For one more kubeadm command
in the Kubernetes pack of the release version, Palette answers repave:
`PackValuesUpdated` for `kubernetes` and `kubeadmconfig.postKubeadmCommands`.
The checks `addon-repave` and `k8s-repave` of
[pending.sh](../../development/live-runs.md#pendingsh) show it. See
[Ask about the update that waits](../../commands/compare/repave.md#ask-about-the-update-that-waits).

## Edge hosts

`GET /v1/edgehosts/<uid>` gives the profiles bound to an edge host in
`spec.clusterProfileTemplates`. `PUT /v1/edgehosts/<uid>/profiles` binds them,
and Palette does not check the type of the profile. An edge host that is
registered with no device is in state `unpaired`, and holds its profiles all the
same.

- **The values are a copy.** An edit in place of a value of the profile does not
  reach the edge host: the template of the host keeps the value from before.
- **Each manifest is a copy too.** Palette copies each manifest when it binds
  the profile, under a uid of its own. The template of the host names the copy
  by that uid, with no content, and
  `GET /v1/edgehosts/<uid>/pack/manifests/<manifest uid>` gives its content.
  An edit in place of the profile does not reach the copy, as it does not reach
  the copy of a cluster. Strata reads each copy by its uid.
- `POST /v1/dashboard/edgehosts/search` lists the edge hosts, with a summary of
  each template: uid, name, and version. `GET /v1/edgehosts/metadata` lists
  them with no profiles.
- `status.inUseClusters` of a profile names clusters and never an edge host. So
  `consumers` searches the edge hosts.
- The edge host search gives the edge hosts of the projects where a role of the
  key gives `edgehost.list`: see
  [The reach of a search](clusters.md#the-reach-of-a-search). So the row
  `edge hosts` of `consumers` says `none found` when the search names no edge
  host that the key can list.

## Cluster groups

A cluster group pins add-on profiles for its virtual clusters in
`spec.clusterProfileTemplates`. The profiles go to the virtual clusters, and not
to the host clusters of the group.

- A virtual cluster that is created in the group runs the pinned profiles in its
  own `spec.clusterProfileTemplates`, with its own copy of each manifest.
- The template of the group names its own copy of each manifest by a uid of
  its own, with no content, as an edge host does.
  `GET /v1/clusterprofiles/<profile uid>/packs/<pack>/manifests/<manifest uid>`
  gives the content of a copy. After an edit in place of a manifest of a pinned
  profile, the group and its member keep their copies, and still agree.
- `status.inUseClusters` of the pinned profile names the virtual cluster. The
  cluster listing, `GET /v1/dashboard/spectroclusters/meta`, does not list it.
  So `consumers` finds a virtual cluster through the consumer list of Palette.
  Its second reading asks the cluster search with the environment `nested`,
  so it finds a virtual cluster that the list omits too: see
  [The search by profile](clusters.md#what-the-cluster-listing-answers).
  `list clusters` asks the search with the same condition, so it names each
  virtual cluster with its group. `cluster:<name>` finds a virtual cluster the
  same way: see
  [The virtual clusters](../../reference/cases/list.md#the-virtual-clusters).
- `POST /v1/dashboard/clustergroups/<uid>/virtualClusters` lists the virtual
  clusters of a group. `GET /v1/clustergroups/hostCluster/metadata` gives the
  name and the uid of each group.
- `spec.clustersConfig` of the group is the config that the group gives each
  virtual cluster: `endpointType`, `kubernetesDistroType`, `limitConfig`,
  `values`, and `hostClustersConfig[]`. `limitConfig` gives each limit in two
  units: `cpu` in cores and `cpuMilliCore`, and `memory` and `memoryMiB`, with
  the same value. `values` is YAML with its comments. Each entry of
  `hostClustersConfig[]` has the `clusterUid` and the `endpointConfig` of a
  host cluster.
- A change of the CPU limit of the group through the provider, from 6000 to
  4000 millicores, also changes `cpu` from 6 to 4. Palette changes the two
  units together. [cluster-group.sh](../../development/live-runs.md#cluster-groupsh)
  shows it.
- The live run gives a virtual cluster a CPU limit of 3 cores. The API sets no
  lower limit: it checks a virtual cluster against the upper limits of the
  group alone.

## App profiles

An app profile holds tiers: `GET /v1/appProfiles/<uid>/tiers` gives each tier
with its type, version, source tier, registry, values, properties, and
manifests. The content of a manifest comes from
`GET /v1/appProfiles/<uid>/tiers/<tierUid>/manifests/<manifestUid>`, with a
`digest` of the content.

- A plain update of a tier changes the app profile. The uid and the version
  stay, and no new version appears: an app profile has no publish step.
- `spec.installOrder` of a tier is the order in which Palette installs the
  tiers. Palette does not give the field for a tier whose order is 0, and it
  does not list the tiers in install order. The code of Palette gives these
  two rules, and no run shows them. Strata does not depend on them: it sorts
  the tiers by the order itself, and a tier with no order is at 0.
- An app profile that is made with an install order on each tier keeps the
  orders, and the tiers route gives them. The document of the app profile gives
  no order. A plain update of a tier with another order,
  `PUT /v1/appProfiles/<uid>/tiers/<tierUid>`, gets a 2xx answer with no error,
  and the tier keeps its order. So the order comes only from the create: a new
  order needs a new app profile. [app-profile.sh](../../development/live-runs.md#app-profilesh)
  shows it.
- `spec.containerRegistryUid` of a container tier is the registry of its image.
  Palette does not give the field when the tier names no registry.
- A tier has no digest of its chart or its operator, so a record of an app
  profile cannot show a push again under one version.
- `metadata.annotations.scope` of `GET /v1/appProfiles/<uid>` gives the scope
  of the app profile, as for a cluster profile. An app profile of a project
  names its project in `metadata.annotations.projectUid`. Only the app
  deployments of its project can use it. Each project of the tenant can use an
  app profile of the tenant. The code of Palette gives these rules. The check
  `consumers-scope` of [app-profile.sh](../../development/live-runs.md#app-profilesh)
  shows the scope `project` and the project of an app profile of a project.
- `status.inUseApps` of `GET /v1/appProfiles/<uid>` names the app deployments
  that use the app profile version, each with `uid`, `name`, `projectUid`, and
  `kind`. Palette computes the list when it is asked: each app deployment that
  is not deleted and whose `spec.profile.metadata.uid` is the version. The code
  of Palette gives these rules, and no live run shows them yet:
  - For an app profile of a project, the list names them only when a role of
    the key gives `cluster.get` in that project. A role of the tenant, such as
    Tenant Viewer, gives it.
  - For a key with no such role, the list is empty, with no error. A role that
    gives only the app deployments, such as App Deployment Viewer, gives an
    empty list.
- `GET /v1/appDeployments/<uid>` gives one app deployment: the version its copy
  names in `spec.profile.metadata.version`, and its state in `status.state`:
  `Pending`, `Deploying`, `Deployed`, or `Updating`.
- Palette refuses the delete of an app profile while an app deployment uses it.
  The code of Palette gives this rule. The check reads the
  deployments of all projects, and not only those the key can read. So a
  deployment that is not in `status.inUseApps` still stops the delete.
  `consumers` reads the list:
  [consumers](../../commands/consumers.md#app-profiles).
- The listing of the app deployments, `POST /v1/dashboard/appDeployments`,
  gives each app deployment of the scope in `appDeployments`, every page. Each
  one names the app profile version that it runs in `spec.profile.metadata`:
  `uid`, `name`, and `version`. Its filter takes the name and the cluster, and
  not the profile. In a project where no role of the key gives
  `appDeployment.list`, Palette answers HTTP 500 with the code
  `ResourceAccessDenied`. The code of Palette shows the refusal. No live run
  shows it yet.

So `consumers` lists the app deployments of each project that can use the
version, and keeps each one that runs the version. For an app profile of the
tenant or of the system, these are the projects of the tenant listing. A
project that refuses the listing is not checked. The tenant listing holds each
project only for a key whose role gives `project.list` in the tenant. So strata
also sends one page of the cluster search at tenant scope, and Palette refuses
it to another key: see
[The reach of a search](clusters.md#the-reach-of-a-search). For an app profile
of a project, the checks `consumers-project` and `consumers-scope` of
[app-profile.sh](../../development/live-runs.md#app-profilesh) show that Palette
answers the listing of its project.

A live run shows each rule on this page, except a rule that comes from the
code of Palette. See
[What the live example verifies](../../development/live-runs.md).
