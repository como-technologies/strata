# One add-on profile of a team of the platform. It holds the packs of the team, and a manifest layer
# with the glue of the team. It also holds each profile variable that the glue and the values name.
# Each profile of a team of wilma and of pebbles is a call of this module. So each block of a profile
# is in one place (#970).

terraform {
  required_providers {
    spectrocloud = {
      source = "spectrocloud/spectrocloud"
    }
  }
}

variable "name" {
  type = string
}

# A module block keeps the name version for itself.
variable "profile_version" {
  type = string
}

variable "description" {
  type = string
}

variable "packs" {
  description = "The pack blocks of the profile, in its order"
  type = list(object({
    name         = string
    type         = string
    tag          = string
    uid          = string
    registry_uid = string
    values       = string
  }))
}

variable "glue" {
  description = "The manifest of the layer of glue: the objects of the team, as YAML"
  type        = string
}

variable "glue_values" {
  description = "The values of the layer of glue: its install priority"
  type        = string
}

variable "variables" {
  description = "The profile variables: each one is a string that the profile does not require"
  type = list(object({
    name          = string
    display_name  = string
    description   = string
    default_value = string
    is_sensitive  = bool
  }))
}

variable "skip_destroy" {
  type = bool
}

resource "spectrocloud_cluster_profile" "this" {
  name         = var.name
  version      = var.profile_version
  description  = var.description
  cloud        = "all"
  type         = "add-on"
  skip_destroy = var.skip_destroy

  dynamic "pack" {
    for_each = var.packs
    content {
      name         = pack.value.name
      type         = pack.value.type
      tag          = pack.value.tag
      uid          = pack.value.uid
      registry_uid = pack.value.registry_uid
      values       = pack.value.values
    }
  }

  pack {
    name   = "${var.name}-glue"
    type   = "manifest"
    tag    = "1.0.0"
    values = var.glue_values
    manifest {
      name    = "${var.name}-glue"
      content = var.glue
    }
  }

  dynamic "profile_variables" {
    for_each = length(var.variables) > 0 ? [1] : []
    content {
      dynamic "variable" {
        for_each = var.variables
        iterator = v
        content {
          name          = v.value.name
          display_name  = v.value.display_name
          format        = "string"
          description   = v.value.description
          default_value = v.value.default_value
          required      = false
          is_sensitive  = v.value.is_sensitive
        }
      }
    }
  }

  lifecycle {
    create_before_destroy = true
  }
}

output "profile" {
  value = spectrocloud_cluster_profile.this
}
