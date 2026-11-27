terraform {
  required_version = ">= 1.17, < 2.0"

  backend "gcs" {}

  required_providers {
    google = {
      source  = "hashicorp/google"
      version = "~> 7.46.0"
    }
    google-beta = {
      source  = "hashicorp/google-beta"
      version = "~> 7.46.0"
    }
  }
}

provider "google" {
  project = var.project_id
  region  = var.region
}

provider "google-beta" {
  project = var.project_id
  region  = var.region
}

module "app" {
  source = "../common"

  project_id                  = var.project_id
  region                      = var.region
  name                        = var.name
  image                       = var.image
  firestore_database_id       = var.firestore_database_id
  admin_emails                = var.admin_emails
  cors_allowed_origins        = var.cors_allowed_origins
  firebase_authorized_domains = var.firebase_authorized_domains
  resize_images               = var.resize_images
  from_email_address          = var.from_email_address
  sendgrid_api_key_secret     = var.sendgrid_api_key_secret
  sentry_dsn_secret           = var.sentry_dsn_secret
  batch_schedule              = var.batch_schedule
  batch_schedule_paused       = var.batch_schedule_paused
}

output "image_repository" {
  value = module.app.image_repository
}

output "service_url" {
  value = module.app.service_url
}

output "service_account" {
  value = module.app.service_account
}

output "storage_bucket" {
  value = module.app.storage_bucket
}
