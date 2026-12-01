# The platform cluster wilma (#700): the cluster profile of the lab and seven add-on profiles, one
# for each team of a platform group. Each profile pins the community packs of one team, and a
# manifest layer holds the glue that the team writes: glue.tf. The pins are in terraform.tfvars of
# this folder, and `examples/live/platform.sh pins` writes them from the tenant.
#
# The state is apart from the live example: `just live-platform-up` builds it, and
# `just live-platform-down` removes it. A normal live window costs the same as before. The cluster
# needs the release profile of the lab, so `just live-profiles` or `just live-up` runs first, and
# `just live-down` runs after `just live-platform-down`.
#
# The variables of the cases in variables.tf change one thing each. platform.sh sets them, and
# the defaults are the baseline of wilma. Billable while it exists. pebbles.tf adds the workload
# cluster pebbles in a second project, when the state has one (#701).

locals {
  # The tag of the set of the observer, on wilma and on pebbles (#701). It is the label hub=wilma, and
  # the selector of the set is tag:hub=wilma.
  set_tag = "hub:${var.cluster_name}"
  tags    = ["purpose:strata-live-platform", "managed-by:opentofu", local.set_tag]

  # The packs of each profile, in the order of the profile. The table of #700 gives them.
  all_teams = {
    security      = ["cert-manager", "vault", "external-secrets-operator", "kyverno"]
    network       = ["envoy-gateway", "external-dns"]
    data          = ["cloudnative-pg"]
    identity      = ["keycloak"]
    gitops        = ["argo-cd"]
    observability = ["prometheus-operator", "grafana", "loki", "fluentbit"]
    control       = ["crossplane"]
  }
  # With packs_from_oci, the packs of Public Repo that move_registry_name holds come from it, at the
  # version of their pin. That registry does not hold fluentbit and crossplane, so these two leave
  # the platform (#1053).
  oci_pins = ["cert-manager", "external-secrets-operator", "kyverno", "argo-cd", "prometheus-operator"]
  left_out = var.packs_from_oci ? ["fluentbit", "crossplane"] : []
  # The packs of each profile of the platform. A pack that leaves goes from its team, and a team with
  # no pack left goes too, with its glue: wilma-control goes with crossplane.
  teams = { for team, packs in {
    for team, packs in local.all_teams : team => [for p in packs : p if !contains(local.left_out, p)]
  } : team => packs if length(packs) > 0 }
  # The pin of each pack of the platform: the pin of terraform.tfvars, or its OCI form.
  packs = {
    for k, p in var.packs : k => (var.packs_from_oci && contains(local.oci_pins, k) ? merge(p, { registry = var.move_registry_name, type = "oci" }) : p)
    if !contains(local.left_out, k)
  }
  # The profiles that declare the profile variable domain: each profile whose glue names it, as
  # tests/values.tftest.hcl shows.
  domain_teams = ["security", "network", "identity", "gitops", "observability"]
  # A manifest layer of glue installs after each pack of priority 0, because it needs their CRDs.
  # Keycloak installs after the glue, because the glue makes its database. A pack waits for each
  # pack of a lower priority.
  glue_priority     = "10"
  keycloak_priority = "20"
  # The lab values of the SSO and of the Vault server in dev mode. Each is a value of the lab, and
  # no secret: the zone is private, and the records of the cases hold them.
  vault_token = "strata-live-${var.cluster_name}"
  sso_secret  = { argo-cd = "strata-live-${var.cluster_name}-argo-cd", grafana = "strata-live-${var.cluster_name}-grafana" }
  realm       = "wilma"
  domain      = "{{.spectro.var.domain}}"
  issuer      = "https://keycloak.${local.domain}/realms/${local.realm}"
}

data "spectrocloud_project" "this" {
  name = var.palette_project
}

data "spectrocloud_cloudaccount_aws" "this" {
  name = var.cloud_account_name
}

data "spectrocloud_cluster_profile" "release" {
  name    = var.release_profile_name
  version = var.release_profile_version
}

data "spectrocloud_registry" "this" {
  for_each = toset([for p in values(local.packs) : p.registry])
  name     = each.value
}

data "spectrocloud_pack" "pin" {
  for_each     = local.pack_sources
  name         = each.value.name
  version      = each.value.version
  registry_uid = data.spectrocloud_registry.this[each.value.registry].id
}

# ---- the values -----------------------------------------------------------------------------------
#
# Most packs keep the values that the registry lists. Five packs change some values, each chart of a
# Helm registry gets a namespace, and the glue reads the namespace of six. prometheus-operator
# changes one line of the text of the registry: the password of Grafana. The values of a chart are
# under charts.<chart> in a pack of Spectro Cloud, and at the top in a chart of a Helm registry. A
# patch goes into the values of the chart, three levels deep. A map of a patch merges into the map
# of the chart. Each other value replaces the value of the chart. The text that a patch gives is
# YAML with no comments.

locals {
  # The packs whose values come from a registry, by key: each pin, with the name of its pack as its
  # key. A case can add another version of a pack beside its pin, with the key <pack>-next. Case 2
  # adds cert-manager, and case 2 of platform-boundary.sh adds vault. That version gets the changes
  # of its pack, so its values change as the values of the pin do.
  next_versions = { cert-manager = var.network_cert_manager, vault = var.vault_version }
  pack_sources = merge(
    { for k, p in local.packs : k => merge(p, { name = k }) },
    { for k, v in local.next_versions : "${k}-next" => merge(local.packs[k], { name = k, version = v }) if v != "" },
  )

  # Docker Hub no longer serves the images of docker.io/bitnami that the charts of the registry
  # Bitnami name. The repository bitnamilegacy holds each of them with the same tag. So each
  # repository bitnami/ of such a chart becomes bitnamilegacy/, at each level of its values.
  bitnami       = [for k, p in local.pack_sources : k if p.registry == "Bitnami"]
  source_values = { for k, d in data.spectrocloud_pack.pin : k => contains(local.bitnami, k) ? replace(d.values, "/(?m)^( *repository: *)bitnami//", "$${1}bitnamilegacy/") : d.values }
  # Some of these charts refuse an image that their list of images does not name, unless this
  # value is true.
  insecure_images = { global = { security = { allowInsecureImages = true } } }

  sso_realm = {
    realm   = local.realm
    enabled = true
    clients = [for app, host in { argo-cd = "argocd", grafana = "grafana" } : {
      clientId                  = app
      secret                    = local.sso_secret[app]
      protocol                  = "openid-connect"
      publicClient              = false
      standardFlowEnabled       = true
      directAccessGrantsEnabled = false
      redirectUris              = ["https://${host}.${local.domain}/*"]
    }]
  }

  patches = {
    # A server in dev mode is unsealed, so its pod is ready, and External Secrets reads it with the
    # token of the lab.
    vault = { server = { dev = { enabled = true, devRootToken = local.vault_token } } }
    # A Bitnami chart takes the provider as a name; the chart of external-dns takes it as a map.
    external-dns = merge(concat(
      [{
        domainFilters = [local.domain]
        sources       = ["gateway-httproute"]
        txtOwnerId    = var.cluster_name
        policy        = "sync"
      }],
      [for c in [local.chart["external-dns"]] : { provider = "aws", aws = { zoneType = "private", region = var.region } } if !can(keys(c.provider))],
      [for c in [local.chart["external-dns"]] : {
        provider  = { name = "aws" }
        extraArgs = ["--aws-zone-type=private"]
        env       = [{ name = "AWS_DEFAULT_REGION", value = var.region }]
      } if can(keys(c.provider))],
    )...)
    keycloak = merge(
      {
        postgresql = { enabled = false }
        externalDatabase = {
          host                      = "keycloak-db-rw"
          port                      = 5432
          user                      = "keycloak"
          database                  = "keycloak"
          existingSecret            = "keycloak-db-app"
          existingSecretPasswordKey = "password"
        }
        # The Certificate of the glue makes the Secret keycloak-tls. It holds the PEM files that the
        # chart reads when usePemCerts is true. The chart also makes a Secret of that name when
        # autoGenerated.enabled is true, and then its install fails, because the Secret exists.
        tls = { enabled = true, existingSecret = "keycloak-tls", usePemCerts = true, autoGenerated = { enabled = false } }
        # With TLS, Keycloak serves HTTP only when httpEnabled is true. The job of keycloak-config-cli
        # and the route of the glue use the HTTP port.
        httpEnabled = true
      },
      [for r in [local.sso_realm] : { keycloakConfigCli = {
        enabled       = true
        configuration = { "wilma.json" = jsonencode(r) }
        # On a new database, Keycloak can start after the 120 seconds that the job waits by
        # default, and the job fails (#970). The job waits 600 seconds, and its pod gets 3 more tries.
        availabilityCheck = { enabled = true, timeout = "600s" }
        backoffLimit      = 3
      } } if var.sso]...
    )
    grafana = merge({}, [for s in [local.sso_secret.grafana] : {
      grafana = {
        extraEnvVars = [for k, v in {
          GF_SERVER_ROOT_URL                  = "https://grafana.${local.domain}"
          GF_AUTH_GENERIC_OAUTH_ENABLED       = "true"
          GF_AUTH_GENERIC_OAUTH_NAME          = "Keycloak"
          GF_AUTH_GENERIC_OAUTH_CLIENT_ID     = "grafana"
          GF_AUTH_GENERIC_OAUTH_CLIENT_SECRET = s
          GF_AUTH_GENERIC_OAUTH_SCOPES        = "openid profile email"
          GF_AUTH_GENERIC_OAUTH_AUTH_URL      = "${local.issuer}/protocol/openid-connect/auth"
          GF_AUTH_GENERIC_OAUTH_TOKEN_URL     = "${local.issuer}/protocol/openid-connect/token"
          GF_AUTH_GENERIC_OAUTH_API_URL       = "${local.issuer}/protocol/openid-connect/userinfo"
        } : { name = k, value = v }]
      }
    } if var.sso]...)
    argo-cd = merge({}, [for s in [local.sso_secret.argo-cd] : {
      configs = {
        cm = {
          url = "https://argocd.${local.domain}"
          "oidc.config" = yamlencode({
            name            = "Keycloak"
            issuer          = local.issuer
            clientID        = "argo-cd"
            clientSecret    = s
            requestedScopes = ["openid", "profile", "email"]
          })
        }
      }
    } if var.sso]...)
  }
  # The values of a chart of a Helm registry start with `pack.namespace: ""`. Palette refuses a
  # profile that gives such a pack no namespace: ClusterProfileCreationValidationFailure. So each
  # such chart gets the pack section below, with no patch. Each pack of the registry Bitnami also
  # gets insecure_images.
  helm_charts = [for k, d in data.spectrocloud_pack.pin : k if try(yamldecode(d.values).pack.namespace, null) == ""]
  # The key of each pack that a patch, the pack section, or insecure_images changes
  patched_keys = setunion(local.helm_charts, local.bitnami, [for k, p in local.pack_sources : k if contains(keys(local.patches), p.name)])
  patched = { for k in local.patched_keys : k => merge(
    try(local.patches[local.pack_sources[k].name], {}),
    [for i in [local.insecure_images] : i if contains(local.bitnami, k)]...
  ) }
  # The pack section of a patched pack: the namespace when its values name none, and the priority.
  # A pack with no default namespace here gets its name.
  default_namespaces = { cert-manager = "cert-manager", vault = "vault", external-dns = "external-dns", keycloak = "keycloak", grafana = "grafana", argo-cd = "argocd" }
  pack_extra         = { keycloak = { "spectrocloud.com/install-priority" = local.keycloak_priority } }

  # Each pack with a patch has a default namespace, so it is in decoded.
  decoded = { for k in setunion(local.helm_charts, local.bitnami, [for k, p in local.pack_sources : k if contains(keys(local.default_namespaces), p.name)]) :
  k => yamldecode(local.source_values[k]) }
  wrapped    = { for k, d in local.decoded : k => can(keys(d.charts)) }
  chart_key  = { for k, d in local.decoded : k => try(keys(d.charts)[0], "") }
  chart      = { for k, d in local.decoded : k => try(d.charts[local.chart_key[k]], d) }
  namespaces = { for k, d in local.decoded : k => try(coalesce(d.pack.namespace), lookup(local.default_namespaces, local.pack_sources[k].name, local.pack_sources[k].name)) }

  patched_chart = { for p, patch in local.patched : p => {
    for k, v in merge(local.chart[p], patch) : k => try(
      { for k2, v2 in merge(local.chart[p][k], patch[k]) : k2 => try(merge(local.chart[p][k][k2], patch[k][k2]), v2) },
    v)
  } }
  patched_values = { for p, c in local.patched_chart : p => yamlencode(merge(concat(
    [local.decoded[p]],
    [for w in [local.wrapped[p]] : { charts = merge(local.decoded[p].charts, { (local.chart_key[p]) = c }) } if w],
    [for w in [local.wrapped[p]] : c if !w],
    [{ pack = merge(try(local.decoded[p].pack, {}), { namespace = local.namespaces[p] }, try(local.pack_extra[local.pack_sources[p].name], {})) }],
  )...)) }
  # The values of prometheus-operator are the text of the registry, with the profile variable
  # grafana_password in its one line `adminPassword: ""`. The password of Grafana goes through a
  # sensitive profile variable, so the text that Palette keeps is the text that the example sends.
  # Then a plan finds no change. Without that line, Palette refuses the profile:
  # ClusterProfileCreationValidationFailure.
  password_values = { for k, v in local.source_values : k => replace(v, "/(?m)^( *adminPassword: )\"\"$/", "$${1}\"{{.spectro.var.${local.grafana_password.name}}}\"") if k == "prometheus-operator" }
  pack_values     = { for k, v in local.source_values : k => lookup(local.password_values, k, lookup(local.patched_values, k, v)) }
  # The variable of the password of Grafana, in each profile with prometheus-operator. Palette masks
  # the default of a sensitive variable in its answer, and the provider then keeps the default of the
  # state. A live run shows it: a plan right after just live-platform-up finds no change.
  grafana_password = {
    name          = "grafana_password"
    display_name  = "Grafana password"
    description   = "The password of the admin of Grafana in prometheus-operator"
    default_value = random_password.grafana.result
    is_sensitive  = true
  }

  # The images that the values of each pack name, for `platform.sh images` before the apply. No
  # patch names an image. The password of Grafana is not known before the first apply, so the
  # images come from source_values, and not from pack_values.
  #
  # The values of each chart are a scope of their own. A scope has the registry that its chart
  # gives each of its images, global.image.registry, as the chart of kyverno does. A pack of
  # Spectro Cloud has the values of each chart under charts.<chart>, and the rest of the pack is
  # one more scope. A chart of a Helm registry is one scope.
  source_docs = { for k, v in local.source_values : k => yamldecode(v) }
  image_scopes = { for k, d in local.source_docs : k => concat(
    [for c in try(values(d.charts), []) : { json = jsonencode(c), registry = try(tostring(c.global.image.registry), "") }],
    [{ json = jsonencode(try({ for key, v in d : key => v if key != "charts" }, {})), registry = try(tostring(d.global.image.registry), "") }],
  ) }
  # The JSON text of a scope gives each image at each level of the values, also in a list. An image
  # is each text of a key image, as in pack.content.images, or each map with a repository and a tag.
  # The read takes each map that holds no other map. A map names its image as a chart of Bitnami
  # does: registry/repository, then @digest, or :tag when the digest is empty. A map with no registry
  # takes the registry of its scope. With no registry, the image has no host, and the container
  # runtime asks Docker Hub. A text with no tag and no digest takes the key tag of its map. The
  # exporter of the chart redis-ha of argo-cd has such a map: image is the repository, and tag is
  # beside it.
  images = { for k, scopes in local.image_scopes : k => sort(distinct(flatten([for s in scopes : [
    for maps in [[for o in regexall("\\{[^{}]*\\}", s.json) : try(jsondecode(o), {})]] : [
      for tagged in [[for m in maps : m if try(length(tostring(m.image)) > 0 && length(tostring(m.tag)) > 0 && !can(regex("@|:[^/]*$", tostring(m.image))), false)]] : concat(
        [for t in flatten(regexall("\"image\":\"([^\"]+)\"", s.json)) : t if !contains([for m in tagged : m.image], t)],
        [for m in tagged : "${m.image}:${m.tag}"],
        [for m in maps : format("%s%s",
          join("/", compact([try(coalesce(try(tostring(m.registry), null), s.registry), ""), m.repository])),
          try(length(tostring(m.digest)) > 0, false) ? "@${m.digest}" : ":${m.tag}",
        ) if try(length(tostring(m.repository)) > 0 && length(tostring(m.tag)) > 0, false)],
      )
    ]
  ]]))) }
}

# The password of Grafana in prometheus-operator: the default of the variable grafana_password.
# OpenTofu makes it at the first apply, and keeps it in the state, so a plan with the defaults
# changes nothing. No file of the repository holds it.
resource "random_password" "grafana" {
  length  = 24
  special = false
}

# ---- the profiles ---------------------------------------------------------------------------------
#
# profile/ is the module of the profile of a team: its packs, its layer of glue, and its variables.
# Each profile of a team, here and in pebbles.tf, is a call of that module.

locals {
  # One pack block for each pin of a team.
  pins = { for k, p in local.packs : k => {
    name         = k
    type         = p.type
    tag          = p.version
    uid          = data.spectrocloud_pack.pin[k].id
    registry_uid = data.spectrocloud_registry.this[p.registry].id
    values       = local.pack_values[k]
  } }
  # The pack block of the other version of a pack beside its pin, by the name of the pack: see
  # pack_sources.
  next_pins = { for k, v in local.next_versions : k => merge(local.pins[k], {
    tag    = v
    uid    = data.spectrocloud_pack.pin["${k}-next"].id
    values = local.pack_values["${k}-next"]
  }) if v != "" }
  # Case 2: cert-manager at another version, in place in wilma-network 1.0.0, and in 1.1.0.
  other_cert_manager = [for k, p in local.next_pins : p if k == "cert-manager"]
  team_packs = { for team, packs in local.teams : team => concat(
    [for p in packs : local.pins[p]],
    [for p in local.other_cert_manager : p if team == "network" && var.network_cert_manager_in_place],
  ) }
  # The description of the profile of each team. Its copy in pebbles.tf has the same text.
  team_descriptions = {
    for team in keys(local.teams) : team => "strata live platform: the packs of the team ${team}, and its glue"
  }
  glue_values = "pack:\n  spectrocloud.com/install-priority: \"${local.glue_priority}\"\n"

  # The profiles that the cases make beside the profiles of the teams, by team. glue is the key of
  # its layer of glue in glue_teams.
  #   network        case 2: wilma-network 1.1.0 with cert-manager at another version. No cluster runs it.
  #   security       case 2 of platform-boundary.sh: wilma-security 1.1.0 with vault at another
  #                  version. An edit in place of a version that wilma runs does not reach wilma, so
  #                  wilma moves to 1.1.0, and 1.0.0 stays.
  #   observability  case 3: wilma-observability 1.1.0 with no fluentbit.
  #   logging        case 3: wilma-logging 1.0.0 with fluentbit alone.
  next_profiles = { for team, p in {
    network = {
      made    = var.network_cert_manager != ""
      version = "1.1.0"
      glue    = "network"
      about   = "wilma-network with a second cert-manager; no cluster runs it"
      packs   = concat([for p in local.teams.network : local.pins[p]], local.other_cert_manager)
    }
    security = {
      made    = var.vault_version != ""
      version = "1.1.0"
      glue    = "security"
      about   = "wilma-security with another vault"
      packs   = [for p in local.teams.security : p == "vault" ? lookup(local.next_pins, p, local.pins[p]) : local.pins[p]]
    }
    observability = {
      made    = var.move_fluentbit
      version = "1.1.0"
      glue    = "observability_moved"
      about   = "observability after the move of fluentbit"
      packs   = [for p in local.glue_teams.observability_moved : local.pins[p]]
    }
    logging = {
      made    = var.move_fluentbit
      version = "1.0.0"
      glue    = "logging"
      about   = "logging after the move of fluentbit"
      packs   = [for p in local.glue_teams.logging : local.pins[p]]
    }
  } : team => p if p.made }

  # The variable domain of the profiles. The glue and some values name it as local.domain.
  domain_variable = {
    name          = "domain"
    display_name  = "Domain"
    description   = "The domain of the platform: the private zone of external-dns"
    default_value = var.domain
    is_sensitive  = false
  }
  # The profile variables of each layer of glue, by its key in glue_teams. A profile declares each
  # variable that its glue or the values of its packs name. Palette keeps the text of a variable
  # that the profile does not declare (#701).
  profile_variables = { for t, packs in local.glue_teams : t => [
    for v in [local.domain_variable, local.grafana_password] : v
    if strcontains(join("\n", concat([local.glue[t]], [for p in packs : local.pack_values[p]])), "{{.spectro.var.${v.name}}}")
  ] }
}

module "team" {
  source          = "./profile"
  for_each        = local.team_packs
  name            = "${var.cluster_name}-${each.key}"
  profile_version = "1.0.0"
  description     = local.team_descriptions[each.key]
  packs           = each.value
  glue            = local.glue[each.key]
  glue_values     = local.glue_values
  variables       = local.profile_variables[each.key]
  skip_destroy    = var.immutable_profiles
}

# The profiles of the cases. Each one is a new version of the profile of a team, so it comes after
# that profile.
module "next" {
  source          = "./profile"
  for_each        = local.next_profiles
  name            = "${var.cluster_name}-${each.key}"
  profile_version = each.value.version
  description     = "strata live platform: ${each.value.about}"
  packs           = each.value.packs
  glue            = local.glue[each.value.glue]
  glue_values     = local.glue_values
  variables       = local.profile_variables[each.value.glue]
  skip_destroy    = var.immutable_profiles

  depends_on = [module.team]
}

locals {
  # Each profile of the state, by the resource or the module call that makes it. The tests read each
  # profile from this map, so a new profile resource or module call joins it.
  profiles = {
    team             = [for m in values(module.team) : m.profile]
    next             = [for m in values(module.next) : m.profile]
    copy             = [for m in values(module.copy) : m.profile]
    workload_team    = [for m in module.workload_team : m.profile]
    shared           = spectrocloud_cluster_profile.shared
    workload_release = spectrocloud_cluster_profile.workload_release
  }
}

# ---- the cluster ----------------------------------------------------------------------------------

locals {
  # The add-on profiles that wilma runs, by team, for the variables of the cases. A profile of a case
  # takes the place of the profile of its team, apart from wilma-network 1.1.0. The profile of the
  # tenant has the key shared.
  on_cluster = { for team, uid in merge(
    { for team, m in module.team : team => m.profile.id if !(team == "data" && !var.data_profile) },
    { for team, m in module.next : team => m.profile.id if team != "network" },
    { for p in spectrocloud_cluster_profile.shared : "shared" => p.id },
  ) : team => uid if var.addons }
}

resource "spectrocloud_cluster_aws" "wilma" {
  name             = var.cluster_name
  cloud_account_id = data.spectrocloud_cloudaccount_aws.this.id
  tags             = local.tags

  cluster_profile {
    id = data.spectrocloud_cluster_profile.release.id
  }

  dynamic "cluster_profile" {
    for_each = local.on_cluster
    content {
      id = cluster_profile.value
      # The value that wilma gives the variable domain, when case 4 sets one.
      variables = contains(local.domain_teams, cluster_profile.key) && var.cluster_domain != "" ? { domain = var.cluster_domain } : null
    }
  }

  cloud_config {
    region       = var.region
    ssh_key_name = var.ssh_key_name
  }

  machine_pool {
    name          = "cp-pool"
    count         = 1
    control_plane = true
    instance_type = var.instance_type
    azs           = [var.az]
  }

  machine_pool {
    name          = "worker-pool"
    count         = var.worker_count
    instance_type = var.instance_type
    azs           = [var.az]
  }

  timeouts {
    create = "60m"
    delete = "45m"
  }

  lifecycle {
    precondition {
      condition     = !(var.move_fluentbit && var.packs_from_oci)
      error_message = "move_fluentbit moves fluentbit, and packs_from_oci leaves fluentbit out of the platform: case 3 does not run with packs_from_oci."
    }
  }
}

# ---- the private zone of external-dns -------------------------------------------------------------
#
# The zone is in the VPC of wilma, which Palette makes with the cluster. The nodes write to it
# through the policy below, which this state adds to the role of the nodes and removes. A destroy
# removes the zone and the policy before the cluster.

data "aws_vpc" "wilma" {
  filter {
    name   = "tag-key"
    values = ["sigs.k8s.io/cluster-api-provider-aws/cluster/${var.cluster_name}"]
  }
  depends_on = [spectrocloud_cluster_aws.wilma]
}

resource "aws_route53_zone" "private" {
  name          = var.domain
  comment       = "strata live platform: the private zone of external-dns on ${var.cluster_name}"
  force_destroy = true
  vpc {
    vpc_id = data.aws_vpc.wilma.id
  }
  tags = { purpose = "strata-live-platform" }
}

resource "aws_iam_role_policy" "external_dns" {
  name = var.node_policy_name
  role = var.node_role_name
  policy = jsonencode({
    Version = "2012-10-17"
    Statement = [
      { Effect = "Allow", Action = ["route53:ChangeResourceRecordSets", "route53:ListResourceRecordSets"], Resource = [aws_route53_zone.private.arn] },
      { Effect = "Allow", Action = ["route53:ListHostedZones", "route53:ListTagsForResource"], Resource = ["*"] },
    ]
  })
}
