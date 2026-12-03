# strata live example: one cluster that runs profile version 1.0.0, and a version 1.0.1 of the
# same profile that nothing runs. 1.0.1 differs by one value, the EBS storage class reclaimPolicy,
# so every strata check has a known answer. An add-on profile runs on the cluster next to it. A
# third profile, attached to nothing, holds one pack from a Helm registry and one from an OCI
# registry, for their pack-ref digests. The variables of examples/live/in-place.sh add a second
# cluster, edit the add-on profile in place, bump its version, and move a profile's CSI pack to an
# OCI registry. docs/src/development/live-example.md lists the checks.
#
# The cloud is var.cloud. cloud-aws.tf, cloud-gcp.tf, and cloud-eks.tf hold what changes with
# it: the cloud account, the clusters, and the names and versions of the infrastructure packs.
# This file holds the rest.
#
# Billable while it exists: tear it down with `just live-down`.

locals {
  # The packs and the text of the cloud that var.cloud names.
  cloud        = { aws = local.aws_cloud, gcp = local.gcp_cloud, eks = local.eks_cloud, gke = local.gke_cloud }[var.cloud]
  csi_version  = var.csi_version != "" ? var.csi_version : local.cloud.csi_version
  k8s_version  = var.k8s_version != "" ? var.k8s_version : local.cloud.k8s_version
  os_version   = var.os_version != "" ? var.os_version : local.cloud.os_version
  cni_version  = var.cni_version != "" ? var.cni_version : local.cloud.cni_version
  profile_name = "${var.name_prefix}-profile"
  tags         = ["purpose:strata-live-example", "managed-by:opentofu"]

  # With k8s_identity_provider, the Kubernetes pack names that identity provider in 1.0.0, 1.0.1,
  # and each other version that copies the packs of 1.0.0. The parameter identityProvider of the
  # pack keeps its value at pack.palette.config.dashboard.identityProvider. The values of the pack
  # do not have that key. So the edit adds four lines under the line "pack:", and changes no other
  # line (#915).
  k8s_identity_lines = "  palette:\n    config:\n      dashboard:\n        identityProvider: ${var.k8s_identity_provider}\n"
  # The values of each Kubernetes pack with that edit: the pack of 1.0.0, and then the pack of the
  # bump of 1.0.9, when it exists. So 1.0.9 names the identity provider too (#1077).
  k8s_edited = [
    for d in concat([data.spectrocloud_pack.k8s], data.spectrocloud_pack.k8s_bump) :
    var.k8s_identity_provider == "" ? d.values : replace(d.values, "/(?m)^pack:\n/", "pack:\n${local.k8s_identity_lines}")
  ]
  k8s_values = local.k8s_edited[0]
  release_packs = [
    for p in [data.spectrocloud_pack.os, data.spectrocloud_pack.k8s, data.spectrocloud_pack.cni, data.spectrocloud_pack.csi] :
    { name = p.name, tag = p.version, uid = p.id, values = p.name == data.spectrocloud_pack.k8s.name ? local.k8s_values : p.values }
  ]
  # A base pack in move_registry_name, by name: its uid there, the type oci, and that registry.
  oci_packs = {
    for name, p in data.spectrocloud_pack.moved : name => { uid = p.id, type = "oci", registry_uid = data.spectrocloud_registry.move[0].id }
  }
  # The base packs of the versions of the release. With packs_from_oci, each pack comes from
  # move_registry_name at the same version, with the same values (#1053).
  base_packs = [
    for p in local.release_packs :
    merge(p, var.packs_from_oci ? local.oci_packs[p.name] : { uid = p.uid, type = null, registry_uid = null })
  ]
  # The packs of version 1.0.0. With move_os_registry, the OS pack comes from move_registry_name
  # at the same version, with the same values (registry-move-nodes.sh, #135).
  release_version_packs = [
    for p in local.base_packs :
    var.move_os_registry && p.name == data.spectrocloud_pack.os.name ? merge(p, local.oci_packs[p.name]) : p
  ]
  # The one difference between the two versions.
  next_csi_values = replace(data.spectrocloud_pack.csi.values, local.cloud.csi_reclaim, local.cloud.csi_next)
  # With next_variable_in_values, a kubeadm command of the Kubernetes pack of 1.0.1 reads the
  # profile variable strata_mode in place of its 600 (repave.sh, stage 8). The default of the
  # variable is 600, so the command that it gives is the command of 1.0.0.
  next_k8s_values = var.next_variable_in_values ? replace(local.k8s_values,
    "chmod 600 /var/lib/kubelet/config.yaml", "chmod {{.spectro.var.strata_mode}} /var/lib/kubelet/config.yaml"
  ) : local.k8s_values
  next_packs = [
    for p in local.base_packs :
    p.name == data.spectrocloud_pack.csi.name ? merge(p, { values = local.next_csi_values }) : (
      p.name == data.spectrocloud_pack.k8s.name ? merge(p, { values = local.next_k8s_values }) : p
    )
  ]
  # The Kubernetes version of the profile version 1.0.9 of eks.sh or gke.sh. It is empty with
  # another cloud.
  k8s_bump = lookup({ eks = var.eks_k8s_bump, gke = var.gke_k8s_bump }, var.cloud, "")
  # The packs of version 1.0.9: the packs of 1.0.0, with the Kubernetes pack of the bump alone. With
  # packs_from_oci or move_os_registry, each pack comes from the registry of the pack of 1.0.0
  # (#1055, #1077).
  bump_packs = flatten([for d in data.spectrocloud_pack.k8s_bump : [
    for p in local.release_version_packs : p.name == d.name ? merge(p, { tag = d.version, uid = d.id, values = local.k8s_edited[1] }) : p
  ]])

  # The add-on profile's one layer: a ConfigMap, so it installs anywhere and an edit to it changes
  # nothing a running cluster depends on, unlike a storage class field, which Kubernetes does not
  # let change. With edit_addon_in_place, one data value changes in place.
  # The line purpose must not hold the default of the variable purpose. A detail route shows this
  # text, and the check no-value-leaves of observer.sh finds that value in each route.
  addon_manifest_base = <<-EOT
    apiVersion: v1
    kind: ConfigMap
    metadata:
      name: strata-live
      namespace: default
    data:
      purpose: the add-on of the live example
      edited: "no"
  EOT
  addon_manifest      = var.edit_addon_in_place ? replace(local.addon_manifest_base, "edited: \"no\"", "edited: \"yes\"") : local.addon_manifest_base
  # The add-on profile version the clusters run: a pinned uid, else the resource's current one.
  cluster_addon_uid = var.cluster_addon_profile_uid != "" ? var.cluster_addon_profile_uid : spectrocloud_cluster_profile.addon.id
  # The release profile version the clusters run: a pinned uid, else 1.0.0.
  cluster_release_uid = var.cluster_release_profile_uid != "" ? var.cluster_release_profile_uid : spectrocloud_cluster_profile.release.id

  # The registry-move profile: the release packs of registry_name, with the CSI pack from the OCI
  # registry when move_csi_to_oci is set.
  move_packs = var.registry_move ? [
    for p in local.release_packs :
    p.name == data.spectrocloud_pack.csi.name && var.move_csi_to_oci
    ? merge(p, local.oci_packs[p.name])
    : merge(p, { type = "spectro", registry_uid = data.spectrocloud_registry.packs.id })
  ] : []
}

data "spectrocloud_project" "this" {
  name = var.palette_project
}

data "spectrocloud_registry" "packs" {
  name = var.registry_name
}

data "spectrocloud_pack" "os" {
  name         = local.cloud.os_pack
  version      = local.os_version
  registry_uid = data.spectrocloud_registry.packs.id
}

data "spectrocloud_pack" "k8s" {
  name         = local.cloud.k8s_pack
  version      = local.k8s_version
  registry_uid = data.spectrocloud_registry.packs.id
}

data "spectrocloud_pack" "cni" {
  name         = local.cloud.cni_pack
  version      = local.cni_version
  registry_uid = data.spectrocloud_registry.packs.id
}

data "spectrocloud_pack" "csi" {
  name         = local.cloud.csi_pack
  version      = local.csi_version
  registry_uid = data.spectrocloud_registry.packs.id
}

resource "spectrocloud_cluster_profile" "release" {
  name         = local.profile_name
  version      = "1.0.0"
  description  = "strata live example: the version the cluster runs"
  cloud        = var.cloud
  type         = "cluster"
  skip_destroy = var.immutable_profiles

  dynamic "pack" {
    for_each = local.release_version_packs
    content {
      name         = pack.value.name
      tag          = pack.value.tag
      uid          = pack.value.uid
      type         = pack.value.type
      registry_uid = pack.value.registry_uid
      values       = pack.value.values
    }
  }

  lifecycle {
    create_before_destroy = true
    # The edit of k8s_edited needs the line "pack:" in the values of each pack, and no key palette
    # under it.
    precondition {
      condition = var.k8s_identity_provider == "" || alltrue([
        for v in local.k8s_edited : try(yamldecode(v).pack.palette.config.dashboard.identityProvider, "") == var.k8s_identity_provider
      ])
      error_message = "k8s_identity_provider sets no pack.palette.config.dashboard.identityProvider: the values of the Kubernetes pack of 1.0.0 or of the bump have no line \"pack:\", or have a key palette under it."
    }
  }
}

resource "spectrocloud_cluster_profile" "next" {
  name         = local.profile_name
  version      = "1.0.1"
  description  = "strata live example: a newer version nothing runs"
  cloud        = var.cloud
  type         = "cluster"
  skip_destroy = var.immutable_profiles

  dynamic "pack" {
    for_each = local.next_packs
    content {
      name         = pack.value.name
      tag          = pack.value.tag
      uid          = pack.value.uid
      type         = pack.value.type
      registry_uid = pack.value.registry_uid
      values       = pack.value.values
    }
  }

  # The profile variable of repave.sh, stage 8, while next_variable is set.
  dynamic "profile_variables" {
    for_each = var.next_variable ? [1] : []
    content {
      variable {
        name          = "strata_mode"
        display_name  = "strata mode"
        format        = "string"
        description   = "The mode of a kubeadm command, for the repave check of a variable"
        default_value = "600"
        required      = false
      }
    }
  }

  depends_on = [spectrocloud_cluster_profile.release]

  lifecycle {
    create_before_destroy = true
  }
}

# Versions of the release that differ from 1.0.0 only in the tag name the OS pack is pinned under,
# for examples/live/tag-only.sh (#19): the same pack uid, from the registry's other names for it.
resource "spectrocloud_cluster_profile" "tagged" {
  for_each     = var.tag_only_versions
  name         = local.profile_name
  version      = each.key
  description  = "strata live example: the release with the OS pack pinned under the tag ${each.value}"
  cloud        = var.cloud
  type         = "cluster"
  skip_destroy = var.immutable_profiles

  dynamic "pack" {
    for_each = local.base_packs
    content {
      name         = pack.value.name
      tag          = pack.value.name == data.spectrocloud_pack.os.name ? each.value : pack.value.tag
      uid          = pack.value.uid
      type         = pack.value.type
      registry_uid = pack.value.registry_uid
      values       = pack.value.values
    }
  }

  depends_on = [spectrocloud_cluster_profile.next]

  lifecycle {
    create_before_destroy = true
  }
}

data "spectrocloud_registry" "helm" {
  name = var.helm_registry_name
}

data "spectrocloud_registry" "oci" {
  name = var.oci_registry_name
}

data "spectrocloud_pack" "helm" {
  name         = var.helm_chart
  version      = var.helm_chart_version
  registry_uid = data.spectrocloud_registry.helm.id
}

data "spectrocloud_pack" "oci" {
  name         = var.oci_pack
  version      = var.oci_pack_version
  registry_uid = data.spectrocloud_registry.oci.id
}

resource "spectrocloud_cluster_profile" "registries" {
  name         = "${var.name_prefix}-registries"
  version      = "1.0.0"
  description  = "strata live example: a Helm pack and an OCI pack; nothing runs it"
  cloud        = "all"
  type         = "add-on"
  skip_destroy = var.immutable_profiles

  pack {
    name         = data.spectrocloud_pack.helm.name
    type         = "helm"
    tag          = data.spectrocloud_pack.helm.version
    uid          = data.spectrocloud_pack.helm.id
    registry_uid = data.spectrocloud_registry.helm.id
    values       = data.spectrocloud_pack.helm.values
  }

  pack {
    name         = data.spectrocloud_pack.oci.name
    type         = "oci"
    tag          = data.spectrocloud_pack.oci.version
    uid          = data.spectrocloud_pack.oci.id
    registry_uid = data.spectrocloud_registry.oci.id
    values       = data.spectrocloud_pack.oci.values
  }

  lifecycle {
    create_before_destroy = true
  }
}

resource "spectrocloud_cluster_profile" "addon" {
  name         = "${var.name_prefix}-addon"
  version      = var.addon_version
  description  = "strata live example: an add-on profile the clusters run next to the release"
  cloud        = "all"
  type         = "add-on"
  skip_destroy = var.immutable_profiles

  pack {
    name   = "strata-live-config"
    type   = "manifest"
    tag    = "1.0.0"
    values = ""
    manifest {
      name    = "strata-live-config"
      content = local.addon_manifest
    }
  }

  # One profile variable, with a default, so the cluster variables endpoint has an entry for this
  # profile. verify.sh checks that the copy the cluster holds has the variables hash of the
  # profile (#66).
  profile_variables {
    variable {
      name          = "purpose"
      display_name  = "Purpose"
      format        = "string"
      description   = "What this profile is for"
      default_value = "strata live example"
      required      = false
    }
  }

  lifecycle {
    create_before_destroy = true
  }
}

# The profile that pins the pack of the example's own registry. It exists after registry.sh has
# pushed the pack and Palette has read the registry: the pack lookup needs both.
data "spectrocloud_pack" "owned" {
  count        = var.owned_pack_profile ? local.own : 0
  name         = local.pack_name
  version      = var.owned_pack_version
  registry_uid = spectrocloud_registry_oci.pack[0].id
}

resource "spectrocloud_cluster_profile" "owned" {
  count        = var.owned_pack_profile ? local.own : 0
  name         = "${var.name_prefix}-owned"
  version      = "1.0.0"
  description  = "strata live example: a pack from the example's own registry; nothing runs it"
  cloud        = "all"
  type         = "add-on"
  skip_destroy = var.immutable_profiles

  pack {
    name         = local.pack_name
    type         = "oci"
    tag          = var.owned_pack_tag
    uid          = data.spectrocloud_pack.owned[0].id
    registry_uid = spectrocloud_registry_oci.pack[0].id
    values       = data.spectrocloud_pack.owned[0].values
  }

  lifecycle {
    create_before_destroy = true
  }
}

# The profile of the dependency check (registry.sh, step 6): strata-live-pack 1.1.0, which
# requires strata-live-dep, alone or with that pack. Both packs exist after the pushes and the
# sync.
data "spectrocloud_pack" "requiring" {
  count        = var.dep_profile == "none" ? 0 : local.own
  name         = local.pack_name
  version      = "1.1.0"
  registry_uid = spectrocloud_registry_oci.pack[0].id
}

data "spectrocloud_pack" "dep" {
  count        = var.dep_profile == "both" ? local.own : 0
  name         = local.dep_name
  version      = "1.0.0"
  registry_uid = spectrocloud_registry_oci.pack[0].id
}

resource "spectrocloud_cluster_profile" "dep" {
  count        = var.dep_profile == "none" ? 0 : local.own
  name         = "${var.name_prefix}-dep"
  version      = "1.0.0"
  description  = "strata live example: a pack that requires another pack; nothing runs it"
  cloud        = "all"
  type         = "add-on"
  skip_destroy = var.immutable_profiles

  pack {
    name         = local.pack_name
    type         = "oci"
    tag          = "1.1.0"
    uid          = data.spectrocloud_pack.requiring[0].id
    registry_uid = spectrocloud_registry_oci.pack[0].id
    values       = data.spectrocloud_pack.requiring[0].values
  }

  dynamic "pack" {
    for_each = data.spectrocloud_pack.dep
    content {
      name         = local.dep_name
      type         = "oci"
      tag          = "1.0.0"
      uid          = pack.value.id
      registry_uid = spectrocloud_registry_oci.pack[0].id
      values       = pack.value.values
    }
  }

  lifecycle {
    create_before_destroy = true
  }
}

# The profile that pins the chart of the example's own OCI Helm registry, after registry.sh has
# pushed it and Palette has read the registry.
data "spectrocloud_pack" "owned_chart" {
  count        = var.owned_chart_profile ? local.own : 0
  name         = local.chart_name
  version      = var.owned_chart_version
  registry_uid = spectrocloud_registry_oci.helm[0].id
}

resource "spectrocloud_cluster_profile" "owned_helm" {
  count        = var.owned_chart_profile ? local.own : 0
  name         = "${var.name_prefix}-owned-helm"
  version      = "1.0.0"
  description  = "strata live example: a chart from the example's own OCI Helm registry; nothing runs it"
  cloud        = "all"
  type         = "add-on"
  skip_destroy = var.immutable_profiles

  # Palette lists the chart of an OCI Helm registry as a pack of type oci, and refuses helm here.
  pack {
    name         = local.chart_name
    type         = "oci"
    tag          = var.owned_chart_version
    uid          = data.spectrocloud_pack.owned_chart[0].id
    registry_uid = spectrocloud_registry_oci.helm[0].id
    values       = data.spectrocloud_pack.owned_chart[0].values
  }

  lifecycle {
    create_before_destroy = true
  }
}

data "spectrocloud_registry" "move" {
  count = var.registry_move || var.move_os_registry || var.packs_from_oci ? 1 : 0
  name  = var.move_registry_name
}

# The base packs in move_registry_name, by name, at the version of the cloud. packs_from_oci reads
# each pack, move_os_registry the OS pack, and registry_move the CSI pack.
data "spectrocloud_pack" "moved" {
  for_each = {
    for p in local.release_packs : p.name => p.tag
    if var.packs_from_oci || (var.move_os_registry && p.name == data.spectrocloud_pack.os.name) || (var.registry_move && p.name == data.spectrocloud_pack.csi.name)
  }
  name         = each.key
  version      = each.value
  registry_uid = data.spectrocloud_registry.move[0].id
}

# The Kubernetes pack of the profile version 1.0.9, at the version of the bump. It comes from the
# registry of the base packs: move_registry_name with packs_from_oci, or registry_name.
data "spectrocloud_pack" "k8s_bump" {
  count        = local.k8s_bump != "" ? 1 : 0
  name         = local.cloud.k8s_pack
  version      = local.k8s_bump
  registry_uid = var.packs_from_oci ? data.spectrocloud_registry.move[0].id : data.spectrocloud_registry.packs.id
}

resource "spectrocloud_cluster_profile" "move" {
  count        = var.registry_move ? 1 : 0
  name         = "${var.name_prefix}-move"
  version      = var.move_version
  description  = "strata live example: the release packs, for a real registry move; nothing runs it"
  cloud        = var.cloud
  type         = "cluster"
  skip_destroy = var.immutable_profiles

  dynamic "pack" {
    for_each = local.move_packs
    content {
      name         = pack.value.name
      tag          = pack.value.tag
      uid          = pack.value.uid
      type         = pack.value.type
      registry_uid = pack.value.registry_uid
      values       = pack.value.values
    }
  }

  lifecycle {
    create_before_destroy = true
  }
}

# The clusters: A always, and B while second_cluster is set, for examples/live/in-place.sh. The
# resource of the cloud makes them, from one definition, so the two differ only in their names.
# Billable while they exist. An apply waits for each to be Running.
locals {
  clusters = merge(
    var.cluster ? { a = var.cluster_name } : {},
    var.second_cluster ? { b = var.second_cluster_name } : {},
  )
}

# The IDs of the clusters, from the resource of the cloud that var.cloud names.
locals {
  cluster_uids = merge(
    { for k, c in spectrocloud_cluster_aws.cluster : k => c.id },
    { for k, c in spectrocloud_cluster_gcp.cluster : k => c.id },
    { for k, c in spectrocloud_cluster_eks.cluster : k => c.id },
    { for k, c in spectrocloud_cluster_gke.cluster : k => c.id },
  )
}
