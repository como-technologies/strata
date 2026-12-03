# The variables of the packs of the versions of the release: k8s_identity_provider of the cluster of
# stage 10 of tiers.sh (#915), and packs_from_oci (#1053). The providers are mocks, so the test sends
# no request. `just live-values` runs it.
#
# The values of the Kubernetes pack have the form of the registry. They hold a line of presets, the
# line "pack:", and the kubeadm command of next_variable_in_values. With the default, 1.0.0 and
# 1.0.1 keep the values of each pack. With the variable, the Kubernetes pack gets the four lines of
# the identity provider under "pack:", and no other line changes.
#
# Three runs read the registry of each base pack. With the default, each comes from registry_name.
# With packs_from_oci, each comes from move_registry_name. A move of one pack takes that pack alone
# from move_registry_name. The last five runs read the profile version 1.0.9 of eks.sh and gke.sh:
# with each value of packs_from_oci, with move_os_registry, and with k8s_identity_provider.

# The run "values_with_no_line_pack_stop_the_plan" gives other values to the Kubernetes pack.
mock_provider "spectrocloud" {
  override_data {
    target = data.spectrocloud_pack.k8s
    values = {
      values = <<-EOT
        # spectrocloud.com/enabled-presets: Kube Controller Manager:loopback-ctrlmgr
        pack:
          content:
            images:
              - image: us-docker.pkg.dev/palette-images/k8s/kube-apiserver:v1.36.2
          podCIDR: "192.168.0.0/16"

        kubeadmconfig:
          postKubeadmCommands:
            - 'chmod 600 /var/lib/kubelet/config.yaml'
      EOT
    }
  }
  # The mock gives the same id to each data source of one type. The registry move_registry_name and
  # its packs get ids of their own, so a run can show which registry gives a pack.
  override_data {
    target = data.spectrocloud_registry.move
    values = { id = "move-registry-id" }
  }
  override_data {
    target = data.spectrocloud_pack.moved
    values = { id = "moved-pack-id" }
  }
  # The Kubernetes pack of the bump of eks.sh and gke.sh gets an id and values of its own. So a
  # run can tell it from the Kubernetes pack of 1.0.0. The values have the line "pack:", as the
  # values of 1.0.0 do.
  override_data {
    target = data.spectrocloud_pack.k8s_bump
    values = { id = "bump-pack-id", values = "# the values of the bump\npack:\n  podCIDR: \"100.64.0.0/16\"\n" }
  }
}
# The policy of the registry user is a JSON object, which the provider of AWS reads at the plan.
mock_provider "aws" {
  mock_data "aws_iam_policy_document" {
    defaults = { json = "{}" }
  }
}
mock_provider "time" {}
mock_provider "random" {}
mock_provider "external" {}

variables {
  palette_project    = "project"
  cloud_account_name = "account"
  region             = "us-east-2"
  az                 = "us-east-2a"
  ssh_key_name       = "key"
  oci_registry_name  = "oci"
  oci_pack           = "pack"
  oci_pack_version   = "1.0.0"
  aws_profile        = "profile"
  # A terraform.tfvars of the host can set these, and the runs need their defaults.
  cloud                   = "aws"
  k8s_identity_provider   = ""
  next_variable           = false
  next_variable_in_values = false
  packs_from_oci          = false
}

# With the default, the plan gives each pack of 1.0.0, and the Kubernetes pack of 1.0.1, the values
# of the registry.
run "the_default_keeps_the_values_of_each_pack" {
  command = plan

  assert {
    condition = alltrue([for v in [spectrocloud_cluster_profile.release, spectrocloud_cluster_profile.next] :
    [for p in v.pack : p.values if p.name == data.spectrocloud_pack.k8s.name] == [data.spectrocloud_pack.k8s.values]])
    error_message = "a version of the release does not keep the values of the Kubernetes pack"
  }
  assert {
    condition = jsonencode({ for p in spectrocloud_cluster_profile.release.pack : p.name => p.values }) == jsonencode({
      for d in [data.spectrocloud_pack.os, data.spectrocloud_pack.k8s, data.spectrocloud_pack.cni, data.spectrocloud_pack.csi] : d.name => d.values
    })
    error_message = "version 1.0.0 does not keep the values of each pack"
  }
}

# With the variable, the Kubernetes pack of 1.0.0 and 1.0.1 names the identity provider palette.
# The other packs, and each other line of the Kubernetes pack, stay.
run "the_variable_adds_only_the_identity_provider_to_the_kubernetes_pack" {
  command = plan

  variables {
    k8s_identity_provider = "palette"
  }

  assert {
    condition = [for p in spectrocloud_cluster_profile.release.pack : p.values if p.name == data.spectrocloud_pack.k8s.name] == [<<-EOT
      # spectrocloud.com/enabled-presets: Kube Controller Manager:loopback-ctrlmgr
      pack:
        palette:
          config:
            dashboard:
              identityProvider: palette
        content:
          images:
            - image: us-docker.pkg.dev/palette-images/k8s/kube-apiserver:v1.36.2
        podCIDR: "192.168.0.0/16"

      kubeadmconfig:
        postKubeadmCommands:
          - 'chmod 600 /var/lib/kubelet/config.yaml'
    EOT
    ]
    error_message = "the Kubernetes pack of 1.0.0 gets a change beside the four lines of the identity provider"
  }
  assert {
    condition = [for p in spectrocloud_cluster_profile.release.pack : yamldecode(p.values).pack.palette.config.dashboard.identityProvider
    if p.name == data.spectrocloud_pack.k8s.name] == ["palette"]
    error_message = "the Kubernetes pack of 1.0.0 does not name the identity provider palette"
  }
  assert {
    condition = jsonencode({ for p in spectrocloud_cluster_profile.release.pack : p.name => p.values if p.name != data.spectrocloud_pack.k8s.name }) == jsonencode({
      for d in [data.spectrocloud_pack.os, data.spectrocloud_pack.cni, data.spectrocloud_pack.csi] : d.name => d.values
    })
    error_message = "the variable changes the values of another pack of 1.0.0"
  }
  assert {
    condition = [for p in spectrocloud_cluster_profile.next.pack : p.values if p.name == data.spectrocloud_pack.k8s.name] == [
    for p in spectrocloud_cluster_profile.release.pack : p.values if p.name == data.spectrocloud_pack.k8s.name]
    error_message = "the Kubernetes pack of 1.0.1 differs from the Kubernetes pack of 1.0.0"
  }
}

# With the variable and the variable in the values of repave.sh, the Kubernetes pack of 1.0.1 has
# both edits.
run "version_1_0_1_keeps_the_identity_provider_with_the_variable_in_the_values" {
  command = plan

  variables {
    k8s_identity_provider   = "palette"
    next_variable           = true
    next_variable_in_values = true
  }

  assert {
    condition = [for p in spectrocloud_cluster_profile.next.pack : yamldecode(p.values).pack.palette.config.dashboard.identityProvider
    if p.name == data.spectrocloud_pack.k8s.name] == ["palette"]
    error_message = "the Kubernetes pack of 1.0.1 does not name the identity provider palette"
  }
  assert {
    condition = [for p in spectrocloud_cluster_profile.next.pack : yamldecode(p.values).kubeadmconfig.postKubeadmCommands
    if p.name == data.spectrocloud_pack.k8s.name] == [["chmod {{.spectro.var.strata_mode}} /var/lib/kubelet/config.yaml"]]
    error_message = "the Kubernetes pack of 1.0.1 loses the variable in its values"
  }
}

# Values with no line "pack:" get no identity provider, so the plan stops.
run "values_with_no_line_pack_stop_the_plan" {
  command = plan

  variables {
    k8s_identity_provider = "palette"
  }

  override_data {
    target = data.spectrocloud_pack.k8s
    values = { values = "kubeadmconfig:\n  postKubeadmCommands: []\n" }
  }

  expect_failures = [spectrocloud_cluster_profile.release]
}

# A name with a capital letter is not a name of an identity provider of the pack.
run "a_name_with_a_capital_letter_is_refused" {
  command = plan

  variables {
    k8s_identity_provider = "Palette"
  }

  expect_failures = [var.k8s_identity_provider]
}

# With the default, each pack of 1.0.0 and 1.0.1 has the uid of its pack in registry_name. It has no
# type and no registry, so the provider gives the type spectro. The plan reads nothing of
# move_registry_name. So a plan of the lab with the default changes nothing (#1053).
run "the_default_takes_each_base_pack_from_registry_name" {
  command = plan

  assert {
    condition = alltrue([for v in [spectrocloud_cluster_profile.release, spectrocloud_cluster_profile.next] :
      [for p in v.pack : p.uid] == [for d in [data.spectrocloud_pack.os, data.spectrocloud_pack.k8s, data.spectrocloud_pack.cni, data.spectrocloud_pack.csi] : d.id]
    ])
    error_message = "a version of the release does not take the uid of each pack in registry_name"
  }
  assert {
    condition = alltrue([for v in [spectrocloud_cluster_profile.release, spectrocloud_cluster_profile.next] :
    alltrue([for p in v.pack : coalesce(p.type, "spectro") == "spectro" && p.registry_uid == null])])
    error_message = "a pack of a version of the release names the type oci or a registry"
  }
  assert {
    condition     = length(data.spectrocloud_registry.move) == 0 && length(data.spectrocloud_pack.moved) == 0
    error_message = "the plan reads move_registry_name"
  }
}

# With packs_from_oci, each pack of 1.0.0 and 1.0.1 comes from move_registry_name, with the type oci.
# It has the uid of its pack there, at the same version, with the values of registry_name (#1053).
run "packs_from_oci_takes_each_base_pack_from_the_oci_registry_at_the_same_version_and_values" {
  command = plan

  variables {
    packs_from_oci = true
  }

  assert {
    condition     = data.spectrocloud_registry.move[0].name == var.move_registry_name && data.spectrocloud_registry.move[0].id != data.spectrocloud_registry.packs.id
    error_message = "the plan does not read the registry move_registry_name"
  }
  assert {
    condition = jsonencode({ for k, d in data.spectrocloud_pack.moved : k => [d.version, d.registry_uid] }) == jsonencode({
      for d in [data.spectrocloud_pack.os, data.spectrocloud_pack.k8s, data.spectrocloud_pack.cni, data.spectrocloud_pack.csi] : d.name => [d.version, data.spectrocloud_registry.move[0].id]
    })
    error_message = "the plan does not read each base pack in move_registry_name at its version"
  }
  assert {
    condition = jsonencode([for p in spectrocloud_cluster_profile.release.pack : [p.name, p.tag, p.uid, p.type, p.registry_uid]]) == jsonencode([
      for d in [data.spectrocloud_pack.os, data.spectrocloud_pack.k8s, data.spectrocloud_pack.cni, data.spectrocloud_pack.csi] :
      [d.name, d.version, data.spectrocloud_pack.moved[d.name].id, "oci", data.spectrocloud_registry.move[0].id]
    ])
    error_message = "a pack of 1.0.0 does not come from move_registry_name at its version, with the type oci"
  }
  assert {
    condition = jsonencode({ for p in spectrocloud_cluster_profile.release.pack : p.name => p.values }) == jsonencode({
      for d in [data.spectrocloud_pack.os, data.spectrocloud_pack.k8s, data.spectrocloud_pack.cni, data.spectrocloud_pack.csi] : d.name => d.values
    })
    error_message = "a pack of 1.0.0 does not keep the values of its pack in registry_name"
  }
  assert {
    condition = jsonencode([for p in spectrocloud_cluster_profile.next.pack : [p.name, p.tag, p.uid, p.type, p.registry_uid]]) == jsonencode(
    [for p in spectrocloud_cluster_profile.release.pack : [p.name, p.tag, p.uid, p.type, p.registry_uid]])
    error_message = "a pack of 1.0.1 does not come from the registry of the same pack of 1.0.0"
  }
}

# registry-move-nodes.sh takes the OS pack of 1.0.0 from move_registry_name (#135). registry-move.sh
# takes the CSI pack of the profile of the registry move from it (#24). Each other pack stays in
# registry_name, and 1.0.1 keeps the OS pack of registry_name.
run "a_move_of_one_pack_takes_that_pack_alone_from_the_oci_registry" {
  command = plan

  variables {
    move_os_registry = true
    registry_move    = true
    move_csi_to_oci  = true
  }

  assert {
    condition     = sort(keys(data.spectrocloud_pack.moved)) == sort([data.spectrocloud_pack.os.name, data.spectrocloud_pack.csi.name])
    error_message = "the plan reads another pack than the OS pack and the CSI pack in move_registry_name"
  }
  assert {
    condition = [for p in spectrocloud_cluster_profile.release.pack : [p.name, p.uid, p.registry_uid] if p.type == "oci"] == [
    [data.spectrocloud_pack.os.name, data.spectrocloud_pack.moved[data.spectrocloud_pack.os.name].id, data.spectrocloud_registry.move[0].id]]
    error_message = "1.0.0 does not take the OS pack alone from move_registry_name"
  }
  assert {
    condition     = [for p in spectrocloud_cluster_profile.next.pack : p.uid] == [for d in [data.spectrocloud_pack.os, data.spectrocloud_pack.k8s, data.spectrocloud_pack.cni, data.spectrocloud_pack.csi] : d.id]
    error_message = "1.0.1 does not keep each pack of registry_name"
  }
  assert {
    condition = jsonencode([for p in spectrocloud_cluster_profile.move[0].pack : [p.name, p.uid, p.type, p.registry_uid]]) == jsonencode(concat(
      [for d in [data.spectrocloud_pack.os, data.spectrocloud_pack.k8s, data.spectrocloud_pack.cni] : [d.name, d.id, "spectro", data.spectrocloud_registry.packs.id]],
      [[data.spectrocloud_pack.csi.name, data.spectrocloud_pack.moved[data.spectrocloud_pack.csi.name].id, "oci", data.spectrocloud_registry.move[0].id]],
    ))
    error_message = "the profile of the registry move does not take the CSI pack alone from move_registry_name"
  }
}

# The profile version 1.0.9 of eks.sh is the release with the Kubernetes pack at the version of the
# bump. With the default, that pack comes from registry_name, and each other pack is the pack of
# 1.0.0 (#1055).
run "the_bump_of_eks_changes_the_kubernetes_pack_of_1_0_0_alone" {
  command = plan

  variables {
    cloud        = "eks"
    eks_k8s_bump = "1.36"
  }

  # The role of the cloud account of EKS names the account of Palette, its external id, and the ARN
  # of each policy. The provider of AWS refuses a policy ARN that is not in the form of an ARN.
  override_data {
    target = data.external.palette_sts
    values = { result = { accountId = "000000000000", externalId = "external-id" } }
  }
  override_data {
    target = data.aws_iam_policy.palette_core
    values = { arn = "arn:aws:iam::000000000000:policy/palette-core" }
  }
  override_resource {
    target = aws_iam_policy.eks_controllers
    values = { arn = "arn:aws:iam::000000000000:policy/eks-controllers" }
  }

  assert {
    condition     = data.spectrocloud_pack.k8s_bump[0].version == var.eks_k8s_bump && data.spectrocloud_pack.k8s_bump[0].registry_uid == data.spectrocloud_registry.packs.id
    error_message = "the plan does not read the Kubernetes pack of the bump in registry_name"
  }
  assert {
    condition = jsonencode([for p in spectrocloud_cluster_profile.k8s_bump[0].pack : [p.name, p.tag, p.uid, p.type, p.registry_uid, p.values]]) == jsonencode([
      for p in spectrocloud_cluster_profile.release.pack : p.name == data.spectrocloud_pack.k8s.name
      ? [p.name, var.eks_k8s_bump, data.spectrocloud_pack.k8s_bump[0].id, p.type, p.registry_uid, data.spectrocloud_pack.k8s_bump[0].values]
      : [p.name, p.tag, p.uid, p.type, p.registry_uid, p.values]
    ])
    error_message = "1.0.9 differs from 1.0.0 in more than the Kubernetes pack of the bump"
  }
}

# With packs_from_oci, the Kubernetes pack of the bump of gke.sh comes from move_registry_name too.
# So 1.0.9 takes each pack from that registry, with the type oci, as 1.0.0 does (#1055).
run "packs_from_oci_takes_each_pack_of_the_bump_of_gke_from_the_oci_registry" {
  command = plan

  variables {
    cloud          = "gke"
    gke_k8s_bump   = "1.35"
    packs_from_oci = true
  }

  assert {
    condition     = data.spectrocloud_pack.k8s_bump[0].version == var.gke_k8s_bump && data.spectrocloud_pack.k8s_bump[0].registry_uid == data.spectrocloud_registry.move[0].id
    error_message = "the plan does not read the Kubernetes pack of the bump in move_registry_name"
  }
  assert {
    condition = jsonencode([for p in spectrocloud_cluster_profile.gke_k8s_bump[0].pack : [p.name, p.tag, p.uid, p.type, p.registry_uid, p.values]]) == jsonencode([
      for p in spectrocloud_cluster_profile.release.pack : p.name == data.spectrocloud_pack.k8s.name
      ? [p.name, var.gke_k8s_bump, data.spectrocloud_pack.k8s_bump[0].id, "oci", data.spectrocloud_registry.move[0].id, data.spectrocloud_pack.k8s_bump[0].values]
      : [p.name, p.tag, p.uid, "oci", data.spectrocloud_registry.move[0].id, p.values]
    ])
    error_message = "a pack of 1.0.9 does not come from move_registry_name with the type oci, or 1.0.9 differs from 1.0.0 in more than the Kubernetes pack"
  }
}

# With move_os_registry, 1.0.0 takes the OS pack from move_registry_name. 1.0.9 of gke.sh takes it
# from there too, and differs from 1.0.0 in the Kubernetes pack alone (#1077).
run "the_bump_takes_the_os_pack_of_1_0_0_from_the_oci_registry_with_move_os_registry" {
  command = plan

  variables {
    cloud            = "gke"
    gke_k8s_bump     = "1.35"
    move_os_registry = true
  }

  assert {
    condition = [for p in spectrocloud_cluster_profile.gke_k8s_bump[0].pack : [p.uid, p.type, p.registry_uid] if p.name == data.spectrocloud_pack.os.name] == [
    [data.spectrocloud_pack.moved[data.spectrocloud_pack.os.name].id, "oci", data.spectrocloud_registry.move[0].id]]
    error_message = "1.0.9 does not take the OS pack from move_registry_name, as 1.0.0 does"
  }
  assert {
    condition = jsonencode([for p in spectrocloud_cluster_profile.gke_k8s_bump[0].pack : [p.name, p.tag, p.uid, p.type, p.registry_uid, p.values]]) == jsonencode([
      for p in spectrocloud_cluster_profile.release.pack : p.name == data.spectrocloud_pack.k8s.name
      ? [p.name, var.gke_k8s_bump, data.spectrocloud_pack.k8s_bump[0].id, p.type, p.registry_uid, data.spectrocloud_pack.k8s_bump[0].values]
      : [p.name, p.tag, p.uid, p.type, p.registry_uid, p.values]
    ])
    error_message = "1.0.9 differs from 1.0.0 in more than the Kubernetes pack of the bump"
  }
}

# With k8s_identity_provider, the Kubernetes pack of 1.0.9 of gke.sh names the identity provider, as
# the pack of 1.0.0 does. The edit adds the four lines to the values of the bump. Each other pack of
# 1.0.9 is the pack of 1.0.0 (#1077).
run "the_bump_names_the_identity_provider_as_1_0_0_does" {
  command = plan

  variables {
    cloud                 = "gke"
    gke_k8s_bump          = "1.35"
    k8s_identity_provider = "palette"
  }

  assert {
    condition = [for p in spectrocloud_cluster_profile.gke_k8s_bump[0].pack : p.values if p.name == data.spectrocloud_pack.k8s.name] == [<<-EOT
      # the values of the bump
      pack:
        palette:
          config:
            dashboard:
              identityProvider: palette
        podCIDR: "100.64.0.0/16"
    EOT
    ]
    error_message = "the Kubernetes pack of 1.0.9 gets a change beside the four lines of the identity provider, or does not name it"
  }
  assert {
    condition = jsonencode([for p in spectrocloud_cluster_profile.gke_k8s_bump[0].pack : [p.name, p.tag, p.uid, p.type, p.registry_uid, p.values] if p.name != data.spectrocloud_pack.k8s.name]) == jsonencode(
    [for p in spectrocloud_cluster_profile.release.pack : [p.name, p.tag, p.uid, p.type, p.registry_uid, p.values] if p.name != data.spectrocloud_pack.k8s.name])
    error_message = "1.0.9 differs from 1.0.0 in another pack than the Kubernetes pack"
  }
}

# Values of the bump with no line "pack:" get no identity provider, so the plan stops, as for 1.0.0.
run "values_of_the_bump_with_no_line_pack_stop_the_plan" {
  command = plan

  variables {
    cloud                 = "gke"
    gke_k8s_bump          = "1.35"
    k8s_identity_provider = "palette"
  }

  override_data {
    target = data.spectrocloud_pack.k8s_bump
    values = { values = "kubeadmconfig:\n  postKubeadmCommands: []\n" }
  }

  expect_failures = [spectrocloud_cluster_profile.release]
}
