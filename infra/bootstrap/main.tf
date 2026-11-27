terraform {
  required_version = ">= 1.17, < 2.0"

  required_providers {
    google = {
      source  = "hashicorp/google"
      version = "~> 7.46.0"
    }
  }
}

provider "google" {
  project = var.project_id
  region  = var.region
}

variable "project_id" {
  description = "Existing, billing-enabled Google Cloud project."
  type        = string
}

variable "region" {
  description = "Location of the Terraform state bucket."
  type        = string
  default     = "asia-northeast1"
}

variable "state_bucket_name" {
  description = "Globally unique bucket name. Defaults to PROJECT_ID-terraform-state."
  type        = string
  default     = null
}

resource "google_project_service" "storage" {
  project            = var.project_id
  service            = "storage.googleapis.com"
  disable_on_destroy = false
}

resource "google_storage_bucket" "state" {
  project                     = var.project_id
  name                        = coalesce(var.state_bucket_name, "${var.project_id}-terraform-state")
  location                    = var.region
  uniform_bucket_level_access = true
  public_access_prevention    = "enforced"

  versioning {
    enabled = true
  }

  lifecycle {
    prevent_destroy = true
  }

  depends_on = [google_project_service.storage]
}

output "state_bucket" {
  value = google_storage_bucket.state.name
}
