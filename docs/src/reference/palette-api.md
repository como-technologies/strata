# Palette API requests

Strata reads. Most requests are `GET` requests. Ten are `POST` requests. Four
are searches that Palette takes as a `POST`. With the other six,
`compare --repave`, `compare --validate`, `snapshot --validate`, and `behind`
ask Palette a question.

Eight of the ten `POST` requests change nothing. The other two go to the two
routes of `validate/repave`, which `compare --repave` asks. They change no
setting of a cluster. But Palette can save the address that the console
of a pack of virtual machines forwards to: see
[What the route saves](../internals/palette/validate-routes.md#what-the-route-saves).

Each request has the headers `ApiKey` and `Accept: application/json`. The
download of a version accepts `application/octet-stream` in place of JSON. A
request in a project has the header `ProjectUid` too. The
[Palette API reference](https://docs.spectrocloud.com/api/v1/) gives the shape
of each response.

## A profile version

| Request | Gives |
| --- | --- |
| `GET /v1/clusterprofiles/{uid}` | The metadata, the consumers, and the published pack references. `metadata.annotations.scope` gives the scope of the version: `project`, `tenant`, or `system`. `behind` reads `spec.versions[]`, the published versions of the profile, for each profile version that a record holds. It also reads the document of the newest of them, for `metadata.creationTimestamp`. For a pin that is behind, it reads the template of each newer version, newest first, until one pins a newer version of the pack. See [The newer profile version that carries a newer pack](../commands/behind.md#the-newer-profile-version-that-carries-a-newer-pack) and [The versions of a profile](../internals/palette/profiles.md#the-versions-of-a-profile). |
| `GET /v1/clusterprofiles/{uid}/packs/manifests` | The registry digests and the manifest contents. |
| `GET /v1/clusterprofiles/{uid}/variables` | The profile variables. |
| `GET /v1/packs/{uid}` | For each pack of the templates of a profile, a cluster, an edge host, or a cluster group, one time in a command. Strata reads it for each pack of a candidate too, but not for a record of a pack of a registry. It gives `packValues[].schema[]`, the `name` and the `format` of each value, and strata masks each value of the format `password`: see [Secrets in the values](../internals/palette/profiles.md#secrets-in-the-values). `strata preflight` with a key also reads it for the pack of each layer of the profiles of the entity. A pack that Palette does not give, with each 4xx but 401 and 429, has no entry in the world. `compare` and `verify` also read it for [the default values](./impact.md#the-values-that-came-with-the-new-version), `packValues[].values`, of the two versions of a pack whose version and values change. |
| `GET /v1/clusterprofiles/{uid}/packs/{packName}/manifests/{manifestUid}` | Only for a version with a draft, once for each manifest of its two templates: `spec.published.content` and `spec.draft.content`. While a draft waits, `packs/manifests` gives the content of neither template. See [Drafts](../internals/palette/profiles.md#drafts). |
| `GET /v1/dashboard/clusterprofiles/metadata` | The listing: `list`, and the uid of `<name>@<version>` and of `<name>@latest`. After a 404 for a ref with no version, the versions of a profile of that name: see [A name with no version](./refs.md#a-name-with-no-version). In a project, it holds the profiles of the project and the profiles of the tenant. |
| `POST /v1/dashboard/clusterprofiles?limit=50` | The profile search, with the filter `scope`: one item for each profile name of that scope, with the uid of each version in `specSummary.versions[]`. `list` reads it for the scope of each version. In a project, it reads the tenant versions and the system versions. At tenant scope, it reads the system versions. Palette gives 50 names on a page, and strata raises `offset` as for `/v1/packs`. A Palette with no profile search answers HTTP 404 or 405, and the scopes stay unknown. |
| `GET /v1/clusterprofiles/{uid}/spc/download` | Only for `same-release --allow renumber`, once for each published version of a renumber whose digest changed: the archive of each pack of the version. The request has the header `Accept: application/octet-stream`. Palette takes one download of a version in 10 seconds. See [The download of a version](../internals/palette/profiles.md#the-download-of-a-version). |
| `POST /v1/clusterprofiles/{uid}/validate/packs` | Whether Palette takes the packs of the version as an update of itself, for `snapshot <ref> --validate`. `behind` also sends it for a record of a profile version. For a record of a cluster, it sends the uid of the profile version that the cluster runs: see [What behind asks Palette](./cases/behind.md#what-behind-asks-palette). `compare --validate` sends it for a profile version that the cluster runs. The request changes nothing. |

A missing variables endpoint, HTTP 404 or 405 on an older Palette, counts as no
variables. The record says so in `source.variablesUnavailable`: see
[JSON documents](./documents.md#strata-snapshot1).

Palette also answers HTTP 404 when it does not have the profile. So after a
404, strata reads the profile document again. When that read answers HTTP 404,
the record fails, and `verify` reports the version as gone. A cluster does the
same with its own document. See
[The variables route](../internals/palette/profiles.md#the-variables-route).

## A cluster

| Request | Gives |
| --- | --- |
| `GET /v1/spectroclusters/{uid}` | `spec.clusterProfileTemplates`: one applied profile each, with its packs. The state, in `status.state`. `verify` reads `status.state`, `metadata.isDeleted`, and `metadata.deletionTimestamp`: Palette keeps the document of a deleted cluster. |
| `GET /v1/spectroclusters/{uid}/profiles/packs/manifests` | The registry digests and manifest contents, one entry for each applied profile. |
| `GET /v1/spectroclusters/{uid}/variables` | The variable definitions and values, one entry for each applied profile. Read by `strata preflight cluster:UID`: see [A cluster as Palette holds it](../commands/preflight/tiers.md#a-cluster-as-palette-holds-it). When the route is missing, the body of the create holds no variable. |
| `GET /v1/spectroclusters/{uid}/config/rbacs` | `items[]`: the role bindings of the cluster, each with `spec.bindings[]` of `namespace`, `role`, `subjects`, and `type`. In a role binding of the system, the answer depends on the user of the key: see [Cluster tiers](../internals/palette/clusters.md#cluster-tiers). A cluster record and `verify` read it for the `policy` tier. The hash of the tier does not cover a binding of the system: see [A role binding of the system](./cases/snapshot.md#a-role-binding-of-the-system). After an HTTP 404 or 405, `rbacs` holds `null`. After another HTTP error, the tier has no `rbacs`, `errors.rbacs` of the tier holds the error, and strata still writes the record. |
| `GET /v1/spectroclusters/{uid}/config/namespaces` | `items[]`: the namespaces of the cluster, each with `metadata.name`, `spec.isRegex`, and `spec.resourceAllocation`. A cluster record and `verify` read it for the `policy` tier. After an HTTP 404 or 405, `namespaces` holds `null`. After another HTTP error, the tier has no `namespaces`, `errors.namespaces` of the tier holds the error, and strata still writes the record. |
| `GET /v1/dashboard/spectroclusters/meta` | The listing: `list clusters`, the uid of a cluster name, and the second reading of `consumers` when the search takes no `clusterProfiles`. A cluster name goes out first as `GET /v1/spectroclusters/<name>`; strata reads the listing after that HTTP 404. |
| `GET /v1/dashboard/spectroclusters/{uid}` | The summary: the health of the cluster, in `status.health.state`. The cluster document does not carry it. `strata preflight --watch` reads it at each reading, and [the knurl adapter](../automation/knurl.md) reads it for each cluster. No other command reads it. |
| `GET /v1/notifications/spectrocluster/{uid}` | Whether an update waits for the cluster, every page. A cluster record and `list clusters --detail` read it. After an HTTP error, `errors.updatesPending` of the record holds the error, and strata still writes the record. |
| `GET /v1/events/components/spectrocluster/{uid}?limit=50` | The first 50 events of the cluster, in `items[]`. Palette gives `items: null` when the cluster has none. `strata preflight --watch` reads it at each reading, and keeps no other page. Each 4xx but 401 and 429 gives no event. |
| `GET /v1/cloudaccounts/{cloudType}/{uid}` | The cloud account that the entity names, for `strata preflight` with a key. A managed cluster uses the account of its cloud: `eks` uses `aws`. The world keeps no secret of it. Each 4xx but 401 and 429 gives `null`. |
| `GET /v1/spectroclusters/{uid}/repave/status` | The repave that waits for approval: its `source`, its reasons, and the time of its state. A cluster that had no repave has no record: Palette answers HTTP 404 with the code `ResourceNotFound`. A cluster record reads it only when the cluster document says `status.repave.state: Pending`. After an HTTP error, `errors.pendingRepave` of the record holds the error, and strata still writes the record. |
| `GET /v1/spectroclusters/{uid}/profileUpdates` | `profiles[]`: each profile of the cluster as the update that waits gives it, in the shape of `spec.clusterProfileTemplates`. `cluster:<cluster>@pending` reads it. |
| `GET /v1/clusterprofiles/{uid}/packs/manifests` | For `@pending`: the manifests of each profile in `profiles[]`. The cluster holds no copy of them yet. |
| `GET /v1/spectroclusters/{uid}/packs/resolvedValues` | The value that Palette gives each macro, for `snapshot --macros`, and `verify` of a record that holds macro digests. |
| `GET /v1/clustergroups/{uid}/packs/resolvedValues` | The value that Palette gives each macro for a cluster group, in the shape of the answer for a cluster. `snapshot clustergroup:<group> --macros` and `verify` of its record read it. |
| `GET /v1/clusterprofiles/{uid}/packs/resolvedValues` | The value that Palette gives each macro at the scope of a profile version, with no cluster, in one `resolved` map. `snapshot <name>@<version> --macros` and `verify` of its record read it. |
| `GET /v1/cloudconfigs/{cloudType}/{configUid}` | The machine pools and the cloud part of the cluster, for `snapshot --shape`, and `verify` of a record that holds the `shape` tier. |
| `POST /v1/spectroclusters/{uid}/validate/repave` | Whether a change of the profiles of the cluster replaces its nodes, for `compare --repave`. The change is a move to a profile version, or the update that waits. The request changes no setting. For a pack of virtual machines, Palette can save the address of its console: see [What the route saves](../internals/palette/validate-routes.md#what-the-route-saves). |
| `POST /v1/spectroclusters/clusterTemplates/{uid}/validate/repave` | The same answer for a cluster template, for `compare --repave` of a cluster that the template governs. The body names the profiles by uid, with `isUpgradeNow: false`. Palette saves the record of the route of a cluster for one cluster of the template. |
| `POST /v1/spectroclusters/{uid}/validate/packs` | Whether Palette accepts the packs of a change of the profiles of the cluster. `compare --validate` sends it with a profile version that the cluster does not run. It takes the body of `validate/repave`, and changes nothing. It checks no sent tag of a profile that the cluster runs. So no command sends it for such a profile: see [The sent tag](../internals/palette/validate-routes.md#the-sent-tag). |

## The fleet

| Request | Gives |
| --- | --- |
| `GET /v1/dashboard/spectroclusters/search/schema` | The properties that the cluster search takes. `list` searches when it names `tags`, and the second reading of `consumers` when it names `clusterProfiles`. `list clusters`, `cluster:<name>`, and the second reading of `consumers` ask the search for the virtual clusters when it names `environment`. |
| `POST /v1/dashboard/spectroclusters/search?limit=50` | The clusters that the body selects, every page, in the scope of the request: each with its labels, project, cloud, and profiles. The search gives a virtual cluster only when a condition asks for the environment `nested`, with its cluster group and its host cluster in `status.virtual`. `list --tag`, `list --filter`, and a `tag:` or `filter:` ref send it at tenant scope, or `list` in its `--project`, and again with that condition. `list clusters` and `cluster:<name>` send it with that one condition, in their scope. The second reading of `consumers` sends `clusterProfiles eq <profile name>`, a name and not a uid, in the scope of the profile. It sends it again with that condition when the search takes `environment`, and in each project for a [profile of the tenant](../internals/palette/clusters.md#the-reach-of-a-search). |
| `GET /v1/filters/metadata?filterType=tag` | The name and the uid of each saved tag filter of the tenant. A request that names a project gets HTTP 403. |
| `GET /v1/filters/tag/{uid}` | One saved tag filter: `spec.filterGroup`, its conjunction and its conditions. A request that names a project gets HTTP 403. |

The search takes no filter uid. So strata turns each condition of a saved
filter into a condition of the search. The property is `tags`, with the values
`<key>:<value>`, or `<key>` for a label that must be there.

## An edge host, a cluster group, and an app profile

| Request | Gives |
| --- | --- |
| `GET /v1/edgehosts/{uid}` | `spec.clusterProfileTemplates`: the profiles bound to the edge host. `verify` reads the state in `status.state`, and takes a 404 as a host that is gone. |
| `GET /v1/edgehosts/{uid}/pack/manifests/{manifestUid}` | `spec.published.content`: the copy of a manifest that the edge host holds, by the uid that its template names. |
| `POST /v1/dashboard/edgehosts/search?limit=50` | Every edge host that the key can list, every page, with a summary of its profiles. It gives the uid of an edge host name, and the edge hosts that `consumers` counts. The body has no filter. A Palette with no edge host search answers HTTP 404 or 405, and `consumers` counts no edge host. For a profile of the tenant or of the system, `consumers` also sends it in each project of the tenant listing. For a profile of a project, `consumers` also sends it in that project. |
| `GET /v1/clustergroups/{uid}` | `spec.clusterProfileTemplates`: the profiles that the group pins for its virtual clusters. `spec.clustersConfig`: the config that the group gives each virtual cluster, for the `policy` tier. `verify` reads `status.isActive`, and takes a 404 as a group that is gone. The second reading of `consumers` reads it for each group, to find the groups that pin the version. |
| `GET /v1/clusterprofiles/{uid}/packs/{packName}/manifests/{manifestUid}` | `spec.published.content`: the copy of a manifest that a cluster group holds, by the uid that its template names. |
| `GET /v1/clustergroups/hostCluster/metadata` | The name and the uid of each cluster group. It gives the uid of a group name. For the second reading of `consumers`, it gives the groups to read, at tenant scope and at the scope of the key. |
| `POST /v1/dashboard/clustergroups/{uid}/virtualClusters?limit=50` | The virtual clusters of the group, every page: `members[]` of the record. `verify` sends no such request. For the second reading of `consumers`, the virtual clusters of each group that pins the version. The body has no filter. |
| `GET /v1/clusterprofiles/{uid}/packs/manifests` and `GET /v1/clusterprofiles/{uid}/variables` | For an edge host and a cluster group: the manifests and the variable definitions of each profile. |
| `GET /v1/appProfiles/{uid}` | The metadata and the version of an app profile, and `status.inUseApps`: the app deployments that `consumers` lists. `metadata.annotations` gives the scope, and the project of an app profile of a project. |
| `POST /v1/dashboard/appDeployments?limit=50` | Every app deployment of the project, every page, with the app profile version that each one runs. `consumers` sends it in each project that can use an app profile version, and keeps each app deployment of the version. For an app profile of a project, that is its project. For an app profile of the tenant or of the system, it is each project of the tenant listing. The body has no filter: the filter takes no profile. |
| `GET /v1/appDeployments/{uid}` | One app deployment, for `consumers` of an app profile: its state, and the version its copy names. |
| `GET /v1/appProfiles/{uid}/tiers` | Each tier in full: its type, version, source tier, registry, values, properties, and manifests. |
| `GET /v1/appProfiles/{uid}/tiers/{tierUid}/manifests/{manifestUid}` | The content of one manifest of a tier. |
| `GET /v1/dashboard/appProfiles/metadata` | The name, the version, and the uid of each app profile: the uid of `<name>@<version>`. |

What each object holds, and what Palette does to it after an edit in place, is
in [Edge hosts, cluster groups, and app profiles](../internals/palette/other-objects.md).

## Other reads

| Request | Read by | Gives |
| --- | --- | --- |
| `GET /v1/dashboard/projects/metadata` | `list projects`; the name in `PALETTE_PROJECT` or `--project-name`; the warning when `PALETTE_PROJECT_UID` and `PALETTE_PROJECT` name two projects; `list` and `consumers`, to name each project. A ref `project:<project>/<ref>`, for the uid or the name of its project. `consumers` also searches each project of a profile of the tenant | Every project the key can see: name and uid. At tenant scope, each project of the tenant only for a key whose role gives `project.list` in the tenant: see [The reach of a search](../internals/palette/clusters.md#the-reach-of-a-search). |
| `GET /v1/registries/metadata` | `packs`, `behind`, a `pack:` ref, and `verify` on a pack record. `snapshot --from-candidate` when a layer names its registry by name, or when the listing does not have the version of a layer. `snapshot --from-candidate --validate`, for the registry of each pack in the body of the import validate route. Each record that Palette answers, when a pack names a registry: `snapshot`, and each side of `compare` and `same-release`. A snapshot of a set reads it one time for each project of the set, also when it answers 404 or 405. `list registries`, and `list --detail` and `list --pack` when a listed pack names a registry. | The registries the key can see: name, uid, and `kind`. Also `isPrivate`: Palette does not sync a Helm registry that is private. A record and a pack row of `list` take the name of a registry from it, because the pack ref gives the uid alone. A 404 or a 405 gives no name, and another error, such as a 403, stops them: see [The registry listing](./cases/snapshot.md#the-registry-listing). |
| `GET /v1/packs?filters=spec.name=<name>&limit=100&offset=<n>` | `snapshot --from-candidate` for each layer that is not a `manifest` layer, `packs`, `behind`, a `pack:` ref, and `verify` on a pack record | Each version of the pack in each registry. A version has the pack uid, the layer, the type, the default values, and the digest when the registry gives one. It also has the time when Palette first listed the version, and the architectures that it supports. |
| `GET /v1/packs/<name>/registries/<uid>` | `snapshot --from-candidate` for each layer that is not a `manifest` layer, `packs`, `behind`, a `pack:` ref, and `verify` on a pack record | The tags of the pack in one registry, with its values and its layer. |
| `GET /v1/packs/<name>/registries/<uid>?states=deprecated,disabled,deleted` | `packs` and `behind`, when the listing shows a `disabled` or a `deleted` version in the registry | The tags of the retired versions only. The request with no query does not include the disabled and the deleted versions. See [Pack states](../internals/palette/packs.md#pack-states). |
| `POST /v1/clusterprofiles/validate/packs` | `snapshot --from-candidate --validate` | Whether Palette takes the packs of the candidate in a new profile. The request changes nothing. See [The validate routes](../internals/palette/validate-routes.md#post-v1clusterprofilesvalidatepacks). |
| `GET /v1/clusterprofiles/validate/name?name=<name>&version=<version>` | `snapshot --from-candidate --validate` | Whether Palette takes the name and the version of the candidate for a new profile: `204` with no body, or a refusal. See [The validate routes](../internals/palette/validate-routes.md#get-v1clusterprofilesvalidatename). |
| `POST /v1/clusterprofiles/import/validate` | `snapshot --from-candidate --validate` | Whether Palette takes the candidate as an import, in the shape of a profile export. It checks the names of the packs and the manifests, a repeat of each, and a pack that Spectro Cloud disabled. The request changes nothing. See [The validate routes](../internals/palette/validate-routes.md#post-v1clusterprofilesimportvalidate). |
| `GET /v1/registries/oci/summary` | `snapshot --from-candidate`, a `pack:` ref, `verify` on a pack record, and `behind` | The provider type of each OCI registry: `pack`, `helm`, or `zarf`. A record names no provider type when Palette has no such listing: it answers HTTP 404 or 405. Another error, such as a 403, stops the record, because the provider type is part of it. Also `status.sync.isSyncSupported`, which `snapshot --from-candidate` reads when the listing does not have the version of a layer from an OCI registry. `verify` of a record of a pack of type `oci` reads `status.sync`, the last sync of the registry. `behind` reads it for a current pin of such a pack. |
| `GET /v1/registries/pack/summary` | `verify` on a record of a pack of type `spectro`, and `behind` on a pin of such a pack that is current | `status.sync` of each pack registry, the last sync: `isSyncSupported`, `lastSyncedTime`, `lastRunTime`, `status`, `message`, and `syncRecovery`. See [The sync of a registry](../internals/palette/packs.md#the-sync-of-a-registry). |
| `GET /v1/registries/helm/summary` | `verify` on a record of a pack of type `helm`, and `behind` on a pin of such a pack that is current | The same, for each Helm registry. The verdict and the pin have no sync note when Palette has no summary listing (HTTP 404 or 405). The same is true when the listing does not have the registry. After another error, such as a 403 or a 5xx, or a request that does not complete, they also have no sync note. Then `verify.registrySyncError` or `pins[].registrySyncError` gives the reason. |
| `GET /v1/cloudaccounts/aws` | The contract run of the maintainers. No command of strata sends it | The AWS accounts of the scope, as `items[].metadata.uid`. The run takes the account of the regions route from it. See [The weekly contract run](../development/facts.md#the-weekly-contract-run). |
| `GET /v1/users/info` | The header of `strata tui`, at its start | The user of the key, as `userUid`. It gives no role. See [The roles of the key](../internals/palette/clusters.md#the-roles-of-the-key). |
| `GET /v1/users/{uid}/roles` | The header of `strata tui` | The names of the roles of the user in the tenant: its own roles, and the roles of its teams. |
| `GET /v1/users/{uid}/projects` | The header of `strata tui`, when the UI reads a project | The names of the roles of the user in the project. A key whose roles give no `user.get` in the tenant gets HTTP 403. |
| `GET /v1/audits?resourceKind=<kind>&resourceUid=<uid>&startTime=<time>&limit=100` | `verify --who` | The writes to the object since the record, every page. The kind is `clusterprofile`, `appprofile`, `edgehost`, or `clustergroup`. For a cluster record, strata sends no `resourceKind`: the uid alone finds the entries of `spectrocluster` and of `virtualCluster`. Strata also reads the log of each profile of `profilesOverwritten`, as `clusterprofile`. A page has 100 entries, the most that Palette serves. After an error, such as a 403 or a 5xx, the verdict stays: `verify.whoError` gives the reason. |

- `list --detail`, and `list --pack`, read `GET /v1/clusterprofiles/{uid}` for
  each profile version, and the registry listing one time. Without them, `list`
  reads the profile search for the scope of each version.
- `list --detail`, and `list --cluster`, read `GET /v1/spectroclusters/{uid}`
  for each cluster.
- `list registries` reads the registry listing. A 404 or a 405 is its error
  too, because the listing is the answer.
- `consumers` reads each cluster that the profile lists, in its own project.
  Then it reads the cluster listing at tenant scope. It reads
  `GET /v1/spectroclusters/{uid}` for each cluster the profile did not name.
  [consumers](../commands/consumers.md) says why, and `--list-only` stops it.
  Then it searches the edge hosts. For a profile of the tenant or of the
  system, it also searches each project of the tenant listing.
- For an app profile, `consumers` reads `GET /v1/appDeployments/{uid}` for each
  app deployment that the app profile lists, in its own project. Then it lists
  the app deployments of each project that can use the version. For an app
  profile of the tenant or of the system, it also sends one page of the cluster
  search at tenant scope. The page has no condition. Palette refuses it to a key
  with no `project.list` in the tenant, so the answer shows if the project
  listing holds each project. `--list-only` stops both.
- `verify` on a cluster record reads each profile that the cluster runs.

A command reads the project listing of a scope one time. A record, a resolve
with its validate, and `behind` read each registry listing of a scope one time.
`verify` of many pack records reads the registry listings again for each record.
`behind` connects one time for each project of its pins and its profile versions. It
keeps the registry listings of that project for all its pins.

Palette serves `/v1/packs` 100 entries at a time. Strata raises `offset` by the
entries it got, until a page is short or `offset` reaches `listmeta.count`.

`--raw-dir` saves the three documents of a profile or a cluster, and
`scope.json`. `scope.json` holds the project, the time of the read, and
`variablesUnavailable`. So `--from-raw` rebuilds the same record, with the same
fetch time and the same flag. For a cluster, it also saves the notifications,
with the values of each pack masked. It also saves the role bindings and the
namespaces. When the record read the registry listing, it saves the listing as
`registries.json`: see
[The saved answers of Palette](./cases/snapshot.md#the-saved-answers-of-palette).

## The checks of `strata preflight`

`strata preflight` with a key asks Palette about the entity, its cloud account,
and its cluster. The table lists each route that a check of the catalog sends,
and the rules that send it. A run sends each request one time, and each rule of
the row reads the answer. The counts at the top of this page are of the
commands of strata, not of these checks. `strata preflight --rules --json`
lists the request of every rule.

Each request below changes nothing, except `validate/repave`. That request
changes no setting of the cluster. But Palette can save the address that the
console of a pack of virtual machines forwards to: see
[What the route saves](../internals/palette/validate-routes.md#what-the-route-saves).

| Request | Read by | Gives |
| --- | --- | --- |
| `GET /v1/cloudaccounts/{cloudType}/{uid}` | `account-missing` | The cloud account that the entity names: see [A cluster](#a-cluster). The rule fails when Palette gives no account of the cloud type of the entity. |
| `GET /v1/clouds/{aws,gcp,azure}/regions/{region}/instancetypes?cloudAccountUid=&subscriptionId=&cpuGtEq=0&memoryGtEq=0` | `instance-offering`, `aws-quotas`, `gcp-quotas`, `azure-vcpu-quota` | The instance types of the region, with the `cpu` of each. The query lifts the default filter of the route, which drops each type with fewer than 2 vCPUs or less than 4 GiB of memory. See [The list routes](../internals/palette/validate-routes.md#the-list-routes). |
| `GET /v1/clouds/aws/regions/{region}/vpcs?cloudAccountUid=` | `static-subnets` | The VPCs of the account in the region, each with its subnets. See [The list routes](../internals/palette/validate-routes.md#the-list-routes). |
| `GET /v1/clouds/aws/securitygroups?cloudAccountUid=&region=&vpcId=` | `sg-name-collision` | The security groups of the VPC, as `groups[]`. See [The list routes](../internals/palette/validate-routes.md#the-list-routes). |
| `GET /v1/clouds/aws/regions/{region}/keypairs?cloudAccountUid=` | `ssh-key-pair` | The key pairs of the account in the region. See [The list routes](../internals/palette/validate-routes.md#the-list-routes). |
| `GET /v1/clouds/aws/regions?cloudAccountUid=` | `aws-region-not-enabled` | The regions that the account has enabled, as `regions[].name`. See [The list routes](../internals/palette/validate-routes.md#the-list-routes). |
| `POST /v1/clouds/aws/account/validate` | `sts-account-not-assumable` | Whether Palette can assume the role of an STS cloud account, and call `ec2:DescribeRegions` with it. The body is the `spec` of the account. See [The account routes](../internals/palette/validate-routes.md#the-account-routes). |
| `POST /v1/clouds/aws/properties/validate` | `iaas-pod-identity` | The check of the cloud account and the key pair of an AWS cluster. See [The property routes](../internals/palette/validate-routes.md#the-property-routes). |
| `POST /v1/clouds/eks/properties/validate` | `eks-public-subnet-mapping` | The check of the key pair and the subnets of an EKS cluster. See [The property routes](../internals/palette/validate-routes.md#the-property-routes). |
| `POST /v1/clouds/aws/regions/{region}/resourceGroups/validateCapacity?hrgArn=` | `dedicated-hosts` | The check of the free capacity of the hosts of a host resource group for an instance type. The body holds `cloudAccountUid`, `instanceType`, and `replicaCount`. The answer holds `isValid`, `availableCapacity`, and `message`. |
| `GET /v1/clouds/aws/imageIds/{imageId}/volumeSize?region=&cloudAccountUid=` | `root-volume` | The size of the root snapshot of the AMI, as `sizeGB`. |
| `GET /v1/clouds/azure/regions?cloudAccountUid=&subscriptionId=` | `azure-location` | The regions that the account sees in the subscription, as `regions[].name`. |
| `GET /v1/clouds/azure/regions/{region}/subscriptions/{subscriptionId}/resourceGroups?cloudAccountUid=` | `azure-resource-group` | The resource groups of the subscription whose location is the region, as `resourceGroupList[].name`. |
| `GET /v1/clouds/azure/resourceGroups/{resourceGroup}/storageAccounts?cloudAccountUid=&subscriptionId=` | `azure-storage-account` | The storage accounts of the resource group, as `accounts[].name`. |
| `GET /v1/clouds/azure/regions/{region}/subscriptions/{subscriptionId}/networks?cloudAccountUid=&resourceGroup=` | `azure-vnet-static` | The virtual networks of the resource group, as `virtualNetworkList[]`. Each network has a `name`, `addressSpaces[]`, and `subnets[].name`. |
| `POST /v1/clouds/gcp/properties/validate` | `gcp-properties` | The check of the project and the zones. See [The property routes](../internals/palette/validate-routes.md#the-property-routes). |
| `GET /v1/cloudaccounts/maas/{uid}/properties/domains` | `maas-domain` | The DNS domains of MAAS, as `items[].name`. The route goes through the private cloud gateway (PCG) of the account. The PCG must be active. |
| `GET /v1/cloudaccounts/maas/{uid}/properties/resourcePools` | `maas-resource-pool` | The resource pools of MAAS, as `items[].name`. The route goes through the PCG of the account, and the PCG must be active. |
| `GET /v1/cloudaccounts/maas/{uid}/properties/tags` | `maas-tags` | The tags of MAAS, as `items[].name`. The route goes through the PCG of the account, and the PCG must be active. |
| `GET /v1/cloudaccounts/maas/{uid}/properties/azs` | `maas-zones` | The availability zones of MAAS, as `items[].name`. The route goes through the PCG of the account, and the PCG must be active. |
| `GET /v1/overlords/{uid}` | `pcg-running` | The name, the state, the activity, and the health of the PCG: `metadata.name`, `status.state`, `status.isActive`, and `status.health.state`. A PCG that works has the state `Running` and the health `Healthy`. `spec.isSystem` marks a system PCG. |
| `GET /v1/cloudaccounts/vsphere/{uid}/properties/datacenters` | `vsphere-datacenter` | Each datacenter in `items[]`, named by `datacenter`, with its compute clusters in `computeclusters[]` and its VM folders in `folders[]`. The route goes through the PCG of the account. |
| `GET /v1/cloudaccounts/vsphere/{uid}/properties/computecluster/resources?datacenter=&computecluster=` | `vsphere-compute-resources` | The datastores, the networks, and the resource pools of one compute cluster: `computecluster.datastores[]`, `networks[]`, and `resourcePools[]`. The route goes through the PCG of the account. |
| `GET /v1/overlords/vsphere/{uid}/pools` | `vsphere-ip-pool-capacity` | The IP pools of the PCG, as `items[]`. A pool has `metadata.uid`, `metadata.name`, `spec.pool.start`, `spec.pool.end`, and `spec.restrictToSingleCluster`. Its status has `allottedIps[]`, `inUse`, and `associatedClusters[]`. |
| `POST /v1/spectroclusters/{cloudType}/validate` | `palette-validate`, `pack-dependency`, `ecr-oci-images`, `worker-cpu-floor` | The validate route of a create, with the body of the create. The answer holds the errors of each profile, pack, and machine pool. See [The validate route of a create](../internals/palette/validate-routes.md#post-v1spectroclusterscloudtypevalidate). |
| `GET /v1/spectroclusters/{uid}` | `delete-pending-repave`, `delete-while-provisioning`, `pause-agent-upgrades`, `delete-blockers` | The cluster of `cluster:UID`, before a delete: `status.state`, `status.repave.state`, `status.virtual`, and `metadata.annotations`. See [A cluster](#a-cluster). |
| `GET /v1/clusterprofiles/{uid}` | `template-outside`, `variables-in-use`, `consumers-empty-on-error` | A profile of the entity: `status.inUseClusters` and `status.inUseClusterTemplates`. See [A profile version](#a-profile-version). |
| `GET /v1/edgehosts/{uid}` | `edge-host-in-use`, `edge-host-health`, `edge-host-arch`, `edge-host-resources`, `edge-host-nic`, `edge-agent-version` | Each edge host of the entity: `spec.device`, `spec.version`, and `status`. See [An edge host, a cluster group, and an app profile](#an-edge-host-a-cluster-group-and-an-app-profile). |
| `POST /v1/spectroclusters/{uid}/validate/repave` | `engine-repave-rules`, `eks-repave-answers`, `gke-repave-answers` | Whether the change of `cluster:UID CHANGE.json` replaces the nodes: `isRepaveRequired` and the reasons. The body holds the profiles of the entity after the change. The request changes no setting of the cluster. But Palette can save the address that the console of a pack of virtual machines forwards to: see [What the route saves](../internals/palette/validate-routes.md#what-the-route-saves). |
