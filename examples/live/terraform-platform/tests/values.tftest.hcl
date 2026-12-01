# The values that Palette requires of the packs of wilma (#1004). The providers of Palette and AWS
# are mocks, so the test sends no request. `just live-platform-values` runs it.
#
# Palette refuses a profile with ClusterProfileCreationValidationFailure in two cases. A chart of a
# Helm registry gives no value to `pack.namespace`: Palette starts the values of each such chart
# with `pack.namespace: ""`. Or prometheus-operator gives Grafana no password. Each run gives each
# pin the values of one form.
#
# The third run tests that prometheus-operator keeps the text of its registry, apart from the
# password (#700). The fourth run tests that a plan after the apply keeps the same text.
#
# A chart of the registry Bitnami names its images in docker.io/bitnami, which Docker Hub no longer
# serves (#700). The fifth run tests the images of bitnamilegacy, and the output images. The sixth
# run tests an image map with no registry, as in the values of kyverno. The seventh run tests that
# keycloak takes the Secret of the Certificate of its glue, and makes no Secret of that name (#700).
#
# The next three runs test pebbles in a second project (#701), and wilma with no second project.
# They also test the move of Vault of case 2 of platform-boundary.sh. The next run tests that each
# profile whose glue names the variable domain declares it. The three runs after it test the output
# images at each level of the values and with two charts, and the job of keycloak-config-cli (#970).
#
# The last three runs test packs_from_oci (#1053). The first keeps each pin and each team with the
# default. The second takes five packs from the OCI registry. The third stops case 3.

# Unless a run gives other values, the mock gives each pin the values of prometheus-operator in the
# registry. The text has comments, the line of the presets, quotes, and lists with an indent. The
# third and the fourth runs read it.
mock_provider "spectrocloud" {
  mock_data "spectrocloud_pack" {
    defaults = {
      values = <<-EOT
        # spectrocloud.com/enabled-presets: Email Alerts:disable-email-alert
        pack:
          namespace: "monitoring"
        charts:
          kube-prometheus-stack:
            alertmanager:
              config:
                inhibit_rules:
                  - source_matchers:
                      - 'severity = critical'
                    equal:
                      - 'namespace'
                route:
                  group_by: ['namespace']
            grafana:
              # adminPassword: strongpassword
              adminPassword: ""
            prometheus:
              prometheusSpec:
                retention: 10d
      EOT
    }
  }
}
mock_provider "spectrocloud" {
  alias = "second"
}
mock_provider "aws" {}

variables {
  palette_project    = "project"
  cloud_account_name = "account"
  region             = "us-east-2"
  az                 = "us-east-2a"
  ssh_key_name       = "key"
  aws_profile        = "profile"
  packs = {
    cert-manager              = { registry = "Public Repo", version = "1.0.0", type = "spectro" }
    vault                     = { registry = "Palette Registry", version = "1.0.0", type = "spectro" }
    external-secrets-operator = { registry = "Public Repo", version = "1.0.0", type = "spectro" }
    kyverno                   = { registry = "Public Repo", version = "1.0.0", type = "spectro" }
    envoy-gateway             = { registry = "Bitnami", version = "1.0.0", type = "helm" }
    external-dns              = { registry = "Bitnami", version = "1.0.0", type = "helm" }
    cloudnative-pg            = { registry = "Bitnami", version = "1.0.0", type = "helm" }
    keycloak                  = { registry = "Bitnami", version = "1.0.0", type = "helm" }
    argo-cd                   = { registry = "Public Repo", version = "1.0.0", type = "spectro" }
    prometheus-operator       = { registry = "Public Repo", version = "1.0.0", type = "spectro" }
    grafana                   = { registry = "Bitnami", version = "1.0.0", type = "helm" }
    loki                      = { registry = "Palette Community Registry", version = "1.0.0", type = "spectro" }
    fluentbit                 = { registry = "Public Repo", version = "1.0.0", type = "spectro" }
    crossplane                = { registry = "Public Repo", version = "1.0.0", type = "spectro" }
  }
}

# Each pin has the values of a chart of a Helm registry.
run "each_chart_of_a_helm_registry_gets_a_namespace" {
  command = apply

  override_data {
    target = data.spectrocloud_pack.pin
    values = { values = "pack:\n  namespace: \"\"\nreplicaCount: 1\n" }
  }

  assert {
    condition     = yamldecode(local.pack_values["envoy-gateway"]).pack.namespace == "envoy-gateway"
    error_message = "envoy-gateway gets no pack.namespace"
  }
  assert {
    condition     = yamldecode(local.pack_values["external-dns"]).pack.namespace == "external-dns"
    error_message = "external-dns gets no pack.namespace"
  }
  assert {
    condition     = yamldecode(local.pack_values["cloudnative-pg"]).pack.namespace == "cloudnative-pg"
    error_message = "cloudnative-pg gets no pack.namespace"
  }
  assert {
    condition     = yamldecode(local.pack_values["keycloak"]).pack.namespace == "keycloak"
    error_message = "keycloak gets no pack.namespace"
  }
  assert {
    condition     = yamldecode(local.pack_values["grafana"]).pack.namespace == "grafana"
    error_message = "grafana gets no pack.namespace"
  }
  assert {
    condition     = yamldecode(local.pack_values["keycloak"]).pack["spectrocloud.com/install-priority"] == local.keycloak_priority
    error_message = "keycloak loses its install priority"
  }
}

# Each pin has the values of a pack of Spectro Cloud: a namespace, and a Grafana with no password.
run "prometheus_operator_gets_a_password_of_grafana" {
  command = apply

  override_data {
    target = data.spectrocloud_pack.pin
    values = { values = "pack:\n  namespace: \"monitoring\"\ncharts:\n  kube-prometheus-stack:\n    grafana:\n      adminPassword: \"\"\n" }
  }

  assert {
    condition     = yamldecode(local.pack_values["prometheus-operator"]).charts.kube-prometheus-stack.grafana.adminPassword == "{{.spectro.var.grafana_password}}"
    error_message = "prometheus-operator gives Grafana no password"
  }
  assert {
    condition = [for v in module.team["observability"].profile.profile_variables[0].variable : length(v.default_value)
    if v.name == "grafana_password"] == [24]
    error_message = "the variable grafana_password of wilma-observability gives no password of 24 characters"
  }
  assert {
    condition     = local.pack_values["cert-manager"] == data.spectrocloud_pack.pin["cert-manager"].values
    error_message = "cert-manager does not keep the values of its registry"
  }
}

# Each pin has the text of the values of prometheus-operator in the registry: comments, the line of
# the presets, quotes, and lists with an indent. The values of prometheus-operator in both profiles
# that hold it are that text, with the variable grafana_password in its one line adminPassword. Each
# other line stays. Each of the two profiles declares the variable, and it is sensitive (#700).
run "prometheus_operator_keeps_the_text_of_its_registry_with_a_variable_for_the_password" {
  command = apply

  variables {
    second_project = "second"
  }

  assert {
    condition = [for i, l in split("\n", local.pack_values["prometheus-operator"]) : l
    if l != try(split("\n", data.spectrocloud_pack.pin["prometheus-operator"].values)[i], null)] == ["      adminPassword: \"{{.spectro.var.grafana_password}}\""]
    error_message = "the values of prometheus-operator change a line of the registry beside the line adminPassword"
  }
  assert {
    condition     = length(split("\n", local.pack_values["prometheus-operator"])) == length(split("\n", data.spectrocloud_pack.pin["prometheus-operator"].values))
    error_message = "the values of prometheus-operator add or remove a line of the registry"
  }
  assert {
    condition = alltrue([for p in concat(module.team["observability"].profile.pack, module.workload_team[0].profile.pack) :
    p.values == local.pack_values["prometheus-operator"] if p.name == "prometheus-operator"])
    error_message = "a profile does not send the values of prometheus-operator"
  }
  assert {
    condition = [for v in flatten([for p in [module.team["observability"].profile, module.workload_team[0].profile] : p.profile_variables[0].variable]) :
    { default = v.default_value, sensitive = v.is_sensitive } if v.name == "grafana_password"] == [for i in [1, 2] : { default = random_password.grafana.result, sensitive = true }]
    error_message = "a profile with prometheus-operator does not declare the sensitive variable grafana_password with the password"
  }
}

# The run plans after the apply of the run before, with the same text of the registry. Each profile
# with prometheus-operator keeps its values and its variable. The password is in the state.
run "a_plan_after_the_apply_gives_prometheus_operator_the_same_values" {
  command = plan

  variables {
    second_project = "second"
  }

  assert {
    condition = [for p in concat(module.team["observability"].profile.pack, module.workload_team[0].profile.pack) :
      p.values == replace(data.spectrocloud_pack.pin["prometheus-operator"].values, "adminPassword: \"\"", "adminPassword: \"{{.spectro.var.grafana_password}}\"")
    if p.name == "prometheus-operator"] == [true, true]
    error_message = "the plan changes the values of prometheus-operator"
  }
  assert {
    condition = [for v in flatten([for p in [module.team["observability"].profile, module.workload_team[0].profile] : p.profile_variables[0].variable]) :
    v.default_value if v.name == "grafana_password"] == [for i in [1, 2] : random_password.grafana.result]
    error_message = "the plan changes the password of Grafana"
  }
}

# Each pin has the values of a chart of Bitnami. They name an image at the top and an image one level
# down. They also have a map with a digest, a map with no tag, and the list of images of a pack.
run "each_chart_of_bitnami_names_the_images_of_bitnamilegacy" {
  command = apply

  override_data {
    target = data.spectrocloud_pack.pin
    values = {
      values = <<-EOT
        pack:
          namespace: ""
          content:
            images:
              - image: quay.io/team/tool:v1
        global:
          imageRegistry: ""
          security:
            allowInsecureImages: false
        image:
          registry: docker.io
          repository: bitnami/grafana
          tag: 12.1.1-debian-12-r0
          digest: ""
        volumePermissions:
          enabled: false
          image:
            registry: docker.io
            repository: bitnami/os-shell
            tag: 12-debian-12-r50
            digest: ""
        sidecar:
          image:
            registry: quay.io
            repository: team/sidecar
            tag: ""
        exporter:
          image:
            registry: quay.io
            repository: team/exporter
            tag: "2"
            digest: sha256:0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef
      EOT
    }
  }

  assert {
    condition = output.images["grafana"] == tolist([
      "docker.io/bitnamilegacy/grafana:12.1.1-debian-12-r0",
      "docker.io/bitnamilegacy/os-shell:12-debian-12-r50",
      "quay.io/team/exporter@sha256:0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef",
      "quay.io/team/tool:v1",
    ])
    error_message = "the images of grafana are not each image of bitnamilegacy: ${jsonencode(output.images["grafana"])}"
  }
  assert {
    condition     = yamldecode(local.pack_values["grafana"]).global == { imageRegistry = "", security = { allowInsecureImages = true } }
    error_message = "grafana does not take an image that its list of images does not name"
  }
  assert {
    condition     = yamldecode(local.pack_values["keycloak"]).global.security.allowInsecureImages && yamldecode(local.pack_values["keycloak"]).externalDatabase.host == "keycloak-db-rw"
    error_message = "keycloak loses its patch or the value of the images"
  }
  assert {
    condition     = contains(output.images["cert-manager"], "docker.io/bitnami/grafana:12.1.1-debian-12-r0") && !yamldecode(local.pack_values["cert-manager"]).global.security.allowInsecureImages
    error_message = "a pack of Public Repo changes the images of its values"
  }
}

# Each pin has the values of a pack of kyverno. The chart gives the registry of its images once, at
# global.image.registry, and most of its image maps have a registry with no value. The list of
# images of the pack names one of them with its host.
run "a_map_with_no_registry_takes_the_registry_of_its_chart" {
  command = apply

  override_data {
    target = data.spectrocloud_pack.pin
    values = {
      values = <<-EOT
        pack:
          namespace: "kyverno"
          content:
            images:
              - image: us-docker.pkg.dev/palette-images/packs/kyverno/1.19.2/kyverno:v1.19.2
        charts:
          kyverno:
            global:
              image:
                registry: us-docker.pkg.dev
            admissionController:
              container:
                image:
                  registry: ~
                  repository: palette-images/packs/kyverno/1.19.2/kyverno
                  tag: v1.19.2
            cleanupController:
              image:
                repository: palette-images/packs/kyverno/1.19.2/kyverno-cleanup-controller
                tag: v1.19.2
            webhooksCleanup:
              image:
                registry: quay.io
                repository: team/kubectl
                tag: v1
      EOT
    }
  }

  assert {
    condition = output.images["kyverno"] == tolist([
      "quay.io/team/kubectl:v1",
      "us-docker.pkg.dev/palette-images/packs/kyverno/1.19.2/kyverno-cleanup-controller:v1.19.2",
      "us-docker.pkg.dev/palette-images/packs/kyverno/1.19.2/kyverno:v1.19.2",
    ])
    error_message = "an image of kyverno does not take the registry of its chart: ${jsonencode(output.images["kyverno"])}"
  }
}

# Each pin has the values of TLS of the chart of keycloak 25.2.0. The chart makes a Secret with the
# name of tls.existingSecret when tls.enabled and tls.autoGenerated.enabled are true, and the engine
# is helm. It reads the PEM files of a Secret only when tls.usePemCerts is true. With TLS, it serves
# HTTP only when httpEnabled is true.
run "keycloak_takes_the_secret_of_its_certificate_and_makes_no_secret_of_that_name" {
  command = apply

  override_data {
    target = data.spectrocloud_pack.pin
    values = {
      values = <<-EOT
        pack:
          namespace: ""
        httpEnabled: false
        tls:
          enabled: false
          usePemCerts: false
          autoGenerated:
            enabled: true
            engine: helm
            certManager:
              existingIssuer: ""
              keySize: 2048
          existingSecret: ""
          certFilename: "tls.crt"
          certKeyFilename: "tls.key"
      EOT
    }
  }

  assert {
    condition     = yamldecode(local.pack_values["keycloak"]).tls.existingSecret == "keycloak-tls" && !yamldecode(local.pack_values["keycloak"]).tls.autoGenerated.enabled
    error_message = "keycloak names the Secret keycloak-tls, and its chart also makes a Secret of that name"
  }
  assert {
    condition     = { for k, v in yamldecode(local.pack_values["keycloak"]).tls.autoGenerated : k => v if k != "enabled" } == { engine = "helm", certManager = { existingIssuer = "", keySize = 2048 } }
    error_message = "the values of keycloak lose a value of tls.autoGenerated of the chart"
  }
  assert {
    condition     = yamldecode(local.pack_values["keycloak"]).tls.enabled && yamldecode(local.pack_values["keycloak"]).tls.usePemCerts
    error_message = "keycloak does not read the PEM files of the Secret keycloak-tls"
  }
  assert {
    condition     = !contains(keys(yamldecode(local.pack_values["keycloak"]).tls), "usePem")
    error_message = "the values of keycloak give tls.usePem, a key that the chart does not read"
  }
  assert {
    condition     = yamldecode(local.pack_values["keycloak"]).httpEnabled
    error_message = "keycloak serves no HTTP, so the job of keycloak-config-cli and the route of the glue reach no port"
  }
  assert {
    condition     = [for d in split("---\n", local.glue.identity) : yamldecode(d).spec.secretName if yamldecode(d).kind == "Certificate"] == [yamldecode(local.pack_values["keycloak"]).tls.existingSecret]
    error_message = "the Certificate of the glue of identity does not make the Secret that keycloak names"
  }
}

# The run gives a second project, so the state holds pebbles. pebbles runs the packs of the release
# profile of the lab, and the profile of its team. It also runs a copy of two profiles of wilma, and
# the profile of the tenant. Both clusters have the tag of the set.
run "pebbles_runs_a_copy_of_two_profiles_of_wilma_and_the_profile_of_the_tenant" {
  command = apply

  variables {
    second_project = "second"
  }

  override_data {
    target = data.spectrocloud_pack.pin
    values = { values = "pack:\n  namespace: \"monitoring\"\n" }
  }
  override_data {
    target = data.spectrocloud_cluster_profile.release
    values = { pack = [{ name = "ubuntu-aws", type = "spectro", tag = "22.04", uid = "os-1", values = "os: 1\n", registry_uid = "", manifest = [] }] }
  }

  assert {
    condition     = length(spectrocloud_cluster_aws.workload) == 1 && spectrocloud_cluster_aws.workload[0].name == "pebbles"
    error_message = "the state holds no pebbles"
  }
  assert {
    condition = alltrue([for t in ["data", "control"] : module.copy[t].profile.name == module.team[t].profile.name
      && module.copy[t].profile.version == module.team[t].profile.version
      && module.copy[t].profile.description == module.team[t].profile.description
    && jsonencode(module.copy[t].profile.pack) == jsonencode(module.team[t].profile.pack)])
    error_message = "a copy differs from its profile on wilma"
  }
  assert {
    condition     = spectrocloud_cluster_profile.shared[0].context == "tenant" && spectrocloud_cluster_profile.shared[0].name == "wilma-shared"
    error_message = "the profile wilma-shared is not of the tenant"
  }
  assert {
    condition = alltrue([for c in [spectrocloud_cluster_aws.wilma, spectrocloud_cluster_aws.workload[0]] :
    contains([for p in c.cluster_profile : p.id], spectrocloud_cluster_profile.shared[0].id) && contains(c.tags, "hub:wilma")])
    error_message = "a cluster does not run the profile of the tenant, or has no tag hub:wilma"
  }
  assert {
    condition = toset([for p in spectrocloud_cluster_aws.workload[0].cluster_profile : p.id]) == toset(concat(
      [spectrocloud_cluster_profile.workload_release[0].id, module.workload_team[0].profile.id, spectrocloud_cluster_profile.shared[0].id],
      [for t in ["data", "control"] : module.copy[t].profile.id],
    ))
    error_message = "pebbles does not run its five profiles"
  }
  assert {
    condition     = spectrocloud_cluster_profile.workload_release[0].pack[0].uid == "os-1" && spectrocloud_cluster_profile.workload_release[0].pack[0].values == "os: 1\n"
    error_message = "the cluster profile of pebbles does not hold the packs of the release profile of the lab"
  }
  assert {
    condition     = alltrue([for p in concat(local.workload_packs, flatten([for t in local.copied_teams : local.teams[t]])) : contains(keys(output.images), p)])
    error_message = "a pack of pebbles is not a pin, so platform.sh images does not resolve its images"
  }
  assert {
    condition     = [for d in split("---\n", local.glue.workload) : yamldecode(d).spec.provider.vault.server if yamldecode(d).kind == "ClusterSecretStore"] == ["https://vault.{{.spectro.var.domain}}"]
    error_message = "the store of secrets of pebbles does not read Vault on wilma"
  }
  assert {
    condition     = [for d in split("---\n", local.glue.security) : yamldecode(d).spec.hostnames if yamldecode(d).kind == "HTTPRoute"] == [["vault.{{.spectro.var.domain}}"]]
    error_message = "wilma has no route to Vault"
  }
  assert {
    condition     = module.workload_team[0].profile.profile_variables[0].variable[0].default_value == "wilma.strata-live.internal"
    error_message = "the profile of the team of pebbles does not give Grafana the domain of wilma"
  }
  assert {
    condition     = output.set_selector == "tag:hub=wilma" && output.workload_profile_names == tolist(["pebbles-release", "pebbles-apps", "wilma-data", "wilma-control"])
    error_message = "the outputs of pebbles: ${output.set_selector} ${jsonencode(output.workload_profile_names)}"
  }
}

# With no second project, the state holds wilma alone, with its tag of the set.
run "with_no_second_project_the_state_holds_wilma_alone" {
  command = apply

  override_data {
    target = data.spectrocloud_pack.pin
    values = { values = "pack:\n  namespace: \"monitoring\"\n" }
  }

  assert {
    condition     = length(spectrocloud_cluster_aws.workload) == 0 && length(spectrocloud_cluster_profile.shared) == 0 && length(module.copy) == 0
    error_message = "the state holds a part of pebbles"
  }
  assert {
    condition     = !contains(keys(local.on_cluster), "shared") && contains(spectrocloud_cluster_aws.wilma.tags, "hub:wilma")
    error_message = "wilma runs a profile of the tenant, or has no tag hub:wilma"
  }
  assert {
    condition     = output.workload_uid == "" && output.second_project_uid == "" && length(output.workload_profile_names) == 0 && length(output.copies) == 0
    error_message = "an output names a part of pebbles"
  }
}

# Case 2 of platform-boundary.sh: wilma-security 1.1.0 holds the other vault, beside 1.0.0, and wilma
# runs 1.1.0. The other vault gets the values of vault: a server in dev mode. Each other profile, pin,
# and version stays (#970).
run "case_2_of_the_boundary_makes_wilma_security_1_1_0_beside_1_0_0_and_wilma_runs_it" {
  command = apply

  variables {
    vault_version = "2.0.0"
  }

  override_data {
    target = data.spectrocloud_pack.pin
    values = { values = "pack:\n  namespace: \"vault\"\ncharts:\n  vault:\n    server:\n      dev:\n        enabled: false\n" }
  }
  # The mock gives each profile the same uid, so the profiles of the cases get one of their own.
  override_resource {
    target = module.next.spectrocloud_cluster_profile.this
    values = { id = "next-1" }
  }

  assert {
    condition     = keys(module.next) == ["security"] && module.next["security"].profile.name == "wilma-security" && module.next["security"].profile.version == "1.1.0"
    error_message = "the move of Vault makes no wilma-security 1.1.0, or makes another profile"
  }
  assert {
    condition     = alltrue([for t, m in module.team : m.profile.version == "1.0.0"]) && [for p in module.team["security"].profile.pack : p.tag if p.name == "vault"] == ["1.0.0"]
    error_message = "the move of Vault changes the profile of a team, so the change is in place"
  }
  assert {
    condition = [for p in module.next["security"].profile.pack : "${p.name} ${p.tag}"] == [
      "cert-manager 1.0.0", "vault 2.0.0", "external-secrets-operator 1.0.0", "kyverno 1.0.0", "wilma-security-glue 1.0.0",
      ] && jsonencode([for p in module.next["security"].profile.pack : [p.values, p.manifest[*].content] if p.name != "vault"]) == jsonencode(
    [for p in module.team["security"].profile.pack : [p.values, p.manifest[*].content] if p.name != "vault"]) && output.packs["vault"].version == "1.0.0"
    error_message = "wilma-security 1.1.0 does not hold vault 2.0.0 and the other packs of 1.0.0, or a pin changes"
  }
  assert {
    condition     = yamldecode([for p in module.next["security"].profile.pack : p.values if p.name == "vault"][0]).charts.vault.server.dev == { enabled = true, devRootToken = local.vault_token }
    error_message = "the other vault does not run a server in dev mode"
  }
  assert {
    condition     = local.on_cluster["security"] == "next-1" && contains([for p in spectrocloud_cluster_aws.wilma.cluster_profile : p.id], "next-1")
    error_message = "wilma does not run wilma-security 1.1.0 in place of 1.0.0"
  }
}

# The run makes each profile of each case. Each layer of glue that names the variable domain is in a
# profile that declares the variable. In a profile with no variable domain, the glue keeps the text
# {{.spectro.var.domain}}. So wilma refused the route of Vault of wilma-security, and wilma stayed
# Provisioning (#701). Each variable that the values of a pack name is a variable of its profile too:
# the values of prometheus-operator name grafana_password (#700). The run reads each profile from the
# local profiles of the module (#970).
run "each_glue_that_names_the_variable_domain_is_in_a_profile_that_declares_it" {
  command = apply

  variables {
    second_project       = "second"
    network_cert_manager = "2.0.0"
    vault_version        = "2.0.0"
    move_fluentbit       = true
  }

  override_data {
    target = data.spectrocloud_pack.pin
    values = { values = "pack:\n  namespace: \"monitoring\"\ncharts:\n  kube-prometheus-stack:\n    grafana:\n      adminPassword: \"\"\n" }
  }

  assert {
    condition     = [for k, c in local.profiles : k if length(c) == 0] == []
    error_message = "the run does not make each profile of each case"
  }
  assert {
    condition = alltrue([for p in flatten(values(local.profiles)) : contains(flatten([for v in p.profile_variables : v.variable[*].name]), "domain")
    if strcontains(join("", flatten([for k in p.pack : k.manifest[*].content])), local.domain)])
    error_message = "a layer of glue names ${local.domain} in a profile that declares no variable domain"
  }
  assert {
    condition = flatten([for p in flatten(values(local.profiles)) : [for n in distinct(flatten(regexall("{{\\.spectro\\.var\\.([a-z_]+)}}", join("", p.pack[*].values)))) : "${p.name}@${p.version}: ${n}"
    if !contains(flatten([for v in p.profile_variables : v.variable[*].name]), n)]]) == []
    error_message = "the values of a pack name a variable that its profile does not declare"
  }
  assert {
    condition = sort([for p in flatten(values(local.profiles)) : "${p.name}@${p.version}"
    if strcontains(join("", p.pack[*].values), "{{.spectro.var.grafana_password}}")]) == tolist(["pebbles-apps@1.0.0", "wilma-observability@1.0.0", "wilma-observability@1.1.0"])
    error_message = "the values of prometheus-operator do not name the variable grafana_password in each profile with prometheus-operator"
  }
  assert {
    condition     = sort([for t, m in module.team : t if contains(flatten([for v in m.profile.profile_variables : v.variable[*].name]), "domain")]) == sort(local.domain_teams)
    error_message = "the teams whose profiles declare the variable domain are not domain_teams"
  }
}

# Each pin has the values of a pack of Spectro Cloud. Its chart names an image in a list, an image
# seven levels deep, and an image as the text of a key image. One more text has its tag beside it.
# The chart gives the registry of its images (#970).
run "the_output_images_reads_an_image_in_a_list_in_a_deep_map_and_as_a_text" {
  command = apply

  override_data {
    target = data.spectrocloud_pack.pin
    values = {
      values = <<-EOT
        pack:
          namespace: "tools"
        charts:
          tools:
            global:
              image:
                registry: registry.example.com
            initContainers:
              - name: wait
                image:
                  repository: team/wait
                  tag: "1.0"
            a:
              b:
                c:
                  d:
                    e:
                      image:
                        registry: quay.io
                        repository: team/deep
                        tag: v7
            hook:
              image: ghcr.io/team/hook:v2
            exporter:
              enabled: false
              image: ghcr.io/team/exporter
              tag: v3
      EOT
    }
  }

  assert {
    condition = output.images["crossplane"] == tolist([
      "ghcr.io/team/exporter:v3",
      "ghcr.io/team/hook:v2",
      "quay.io/team/deep:v7",
      "registry.example.com/team/wait:1.0",
    ])
    error_message = "the images of the values: ${jsonencode(output.images["crossplane"])}"
  }
}

# Each pin has the values of a pack of Spectro Cloud with two charts. The first chart gives the
# registry of its images, and the second chart gives none. Each image map of the second chart has no
# registry, so its image has no host (#970).
run "each_chart_of_a_pack_keeps_its_own_registry" {
  command = apply

  override_data {
    target = data.spectrocloud_pack.pin
    values = {
      values = <<-EOT
        pack:
          namespace: "tools"
        charts:
          first:
            global:
              image:
                registry: first.example.com
            image:
              repository: team/first
              tag: v1
          second:
            image:
              repository: team/second
              tag: v2
      EOT
    }
  }

  assert {
    condition     = output.images["crossplane"] == tolist(["first.example.com/team/first:v1", "team/second:v2"])
    error_message = "a chart takes the registry of another chart: ${jsonencode(output.images["crossplane"])}"
  }
}

# Each pin has the values of keycloak-config-cli of the chart of keycloak 25.2.0. The job waits 120
# seconds for Keycloak by default, and its pod gets 1 more try. On a new database, Keycloak can start
# later, and the job fails (#970).
run "the_job_of_keycloak_config_cli_waits_600_seconds_and_gets_3_more_tries" {
  command = apply

  override_data {
    target = data.spectrocloud_pack.pin
    values = {
      values = <<-EOT
        pack:
          namespace: ""
        keycloakConfigCli:
          enabled: false
          backoffLimit: 1
          availabilityCheck:
            enabled: true
            timeout: ""
          configuration: {}
      EOT
    }
  }

  assert {
    condition     = yamldecode(local.pack_values["keycloak"]).keycloakConfigCli.availabilityCheck == { enabled = true, timeout = "600s" }
    error_message = "the job of keycloak-config-cli does not wait 600 seconds for Keycloak"
  }
  assert {
    condition     = yamldecode(local.pack_values["keycloak"]).keycloakConfigCli.backoffLimit == 3
    error_message = "the pod of the job of keycloak-config-cli does not get 3 more tries"
  }
  assert {
    condition     = yamldecode(local.pack_values["keycloak"]).keycloakConfigCli.enabled && keys(yamldecode(local.pack_values["keycloak"]).keycloakConfigCli.configuration) == ["wilma.json"]
    error_message = "the job of keycloak-config-cli does not run, or loses the realm"
  }
}

# With the default, the platform keeps each pin of terraform.tfvars and each team, and no pack leaves
# it (#1053).
run "the_default_keeps_each_pin_and_each_team" {
  command = apply

  override_data {
    target = data.spectrocloud_pack.pin
    values = { values = "pack:\n  namespace: \"monitoring\"\n" }
  }

  assert {
    condition     = jsonencode(output.packs) == jsonencode(var.packs) && length(output.left_out) == 0
    error_message = "the default changes a pin, or a pack leaves the platform"
  }
  assert {
    condition     = sort(keys(module.team)) == sort(keys(local.all_teams)) && jsonencode(output.teams) == jsonencode(local.all_teams)
    error_message = "the default leaves out a team or a pack of a team"
  }
  assert {
    condition     = jsonencode(output.profile_names) == jsonencode(concat([for t in keys(local.all_teams) : "wilma-${t}"], ["wilma-logging"]))
    error_message = "the output profile_names does not name each profile of the platform: ${jsonencode(output.profile_names)}"
  }
}

# With packs_from_oci, five pins of Public Repo come from the OCI registry, with the type oci, at the
# version of their pin. fluentbit and crossplane leave the platform, and
# wilma-control and its copy on pebbles with crossplane. No profile, glue, or output names them. The
# copy of the release of the lab on pebbles names the OCI registry of each pack of the type oci.
run "packs_from_oci_takes_the_five_pins_from_the_oci_registry_and_fluentbit_and_crossplane_leave" {
  command = apply

  variables {
    packs_from_oci = true
    second_project = "second"
  }

  override_data {
    target = data.spectrocloud_pack.pin
    values = { values = "pack:\n  namespace: \"monitoring\"\n" }
  }
  override_data {
    target = data.spectrocloud_cluster_profile.release
    values = { pack = [{ name = "ubuntu-aws", type = "oci", tag = "24.04", uid = "os-1", values = "os: 1\n", registry_uid = "", manifest = [] }] }
  }

  assert {
    condition     = jsonencode(output.left_out) == jsonencode(["fluentbit", "crossplane"])
    error_message = "the output left_out does not name fluentbit and crossplane: ${jsonencode(output.left_out)}"
  }
  assert {
    condition     = sort(local.oci_pins) == sort([for k, p in var.packs : k if p.registry == "Public Repo" && !contains(local.left_out, k)])
    error_message = "the packs from the OCI registry are not the pins of Public Repo that stay on the platform"
  }
  assert {
    condition = alltrue([for k in local.oci_pins : output.packs[k].registry == var.move_registry_name && output.packs[k].type == "oci"
    && output.packs[k].version == var.packs[k].version])
    error_message = "a pin of oci_pins does not come from the OCI registry at its version, with the type oci"
  }
  assert {
    condition = jsonencode({ for k, p in output.packs : k => p if !contains(local.oci_pins, k) }) == jsonencode(
    { for k, p in var.packs : k => p if !contains(concat(local.oci_pins, local.left_out), k) })
    error_message = "packs_from_oci changes another pin, or keeps fluentbit or crossplane"
  }
  assert {
    condition = length([for p in flatten([for m in flatten(values(local.profiles)) : m.pack]) : p if contains(local.oci_pins, p.name)]) > 0 && alltrue([
      for p in flatten([for m in flatten(values(local.profiles)) : m.pack]) : p.type == "oci" && p.registry_uid == data.spectrocloud_registry.this[var.move_registry_name].id
      if contains(local.oci_pins, p.name)
    ])
    error_message = "a pack of oci_pins in a profile does not name the OCI registry and the type oci"
  }
  assert {
    condition = [for m in flatten(values(local.profiles)) : m.name if anytrue([for p in m.pack : contains(["fluentbit", "crossplane"], p.name)
    || strcontains(join("", p.manifest[*].content), "fluent") || strcontains(join("", p.manifest[*].content), "crossplane")])] == []
    error_message = "a profile holds fluentbit or crossplane, or a glue that names one of them"
  }
  assert {
    condition = (sort(keys(module.team)) == sort([for t in keys(local.all_teams) : t if t != "control"]) && keys(module.copy) == ["data"]
    && [for p in module.team["observability"].profile.pack : p.name] == ["prometheus-operator", "grafana", "loki", "wilma-observability-glue"])
    error_message = "wilma-control or its copy stays, or wilma-observability keeps fluentbit"
  }
  assert {
    condition = (alltrue([for n in ["fluentbit", "crossplane"] : !contains(keys(output.images), n) && !contains(flatten(values(output.teams)), n)])
      && !contains(output.profile_names, "wilma-control") && !contains(output.profile_names, "wilma-logging")
    && jsonencode(output.workload_profile_names) == jsonencode(["pebbles-release", "pebbles-apps", "wilma-data"]))
    error_message = "an output names fluentbit, crossplane, or a profile that holds one of them"
  }
  assert {
    condition     = spectrocloud_cluster_profile.workload_release[0].pack[0].registry_uid == data.spectrocloud_registry.this[var.move_registry_name].id
    error_message = "the copy of the release of the lab on pebbles does not name the OCI registry of its pack"
  }
}

# Case 3 moves fluentbit, which packs_from_oci leaves out, so the plan stops (#1053).
run "packs_from_oci_stops_the_move_of_fluentbit_of_case_3" {
  command = plan

  variables {
    packs_from_oci = true
    move_fluentbit = true
  }

  expect_failures = [spectrocloud_cluster_aws.wilma]
}
