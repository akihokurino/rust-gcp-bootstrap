resource "google_firebase_project" "app" {
  provider = google-beta
  project  = var.project_id

  lifecycle {
    prevent_destroy = true
  }

  depends_on = [
    google_project_service.apis["cloudresourcemanager.googleapis.com"],
    google_project_service.apis["firebase.googleapis.com"],
  ]
}

resource "google_identity_platform_config" "auth" {
  project = var.project_id
  authorized_domains = distinct(concat([
    "${var.project_id}.firebaseapp.com",
    "${var.project_id}.web.app",
  ], var.firebase_authorized_domains))

  sign_in {
    email {
      enabled           = true
      password_required = true
    }
  }

  depends_on = [google_firebase_project.app, google_project_service.apis["identitytoolkit.googleapis.com"]]
}

resource "google_firestore_database" "app" {
  project                 = var.project_id
  name                    = var.firestore_database_id
  location_id             = var.region
  type                    = "FIRESTORE_NATIVE"
  delete_protection_state = "DELETE_PROTECTION_ENABLED"
  deletion_policy         = "ABANDON"

  depends_on = [google_firebase_project.app, google_project_service.apis["firestore.googleapis.com"]]
}

resource "google_firebaserules_ruleset" "firestore" {
  project = var.project_id

  source {
    files {
      name    = "firestore.rules"
      content = file("${path.module}/firestore.rules")
    }
  }

  depends_on = [google_firebase_project.app, google_project_service.apis["firebaserules.googleapis.com"]]
}

resource "google_firebaserules_release" "firestore" {
  project      = var.project_id
  name         = google_firestore_database.app.name == "(default)" ? "cloud.firestore" : "cloud.firestore/${google_firestore_database.app.name}"
  ruleset_name = google_firebaserules_ruleset.firestore.name
}

resource "google_storage_bucket" "files" {
  project                     = var.project_id
  name                        = "${var.project_id}-${var.name}-files"
  location                    = var.region
  uniform_bucket_level_access = true
  public_access_prevention    = "enforced"

  dynamic "cors" {
    for_each = length(var.cors_allowed_origins) == 0 ? [] : [var.cors_allowed_origins]
    content {
      origin          = cors.value
      method          = ["GET", "HEAD", "PUT"]
      response_header = ["Content-Type", "ETag"]
      max_age_seconds = 3600
    }
  }

  lifecycle_rule {
    condition {
      age            = 7
      matches_prefix = ["tmp/"]
    }
    action {
      type = "Delete"
    }
  }

  depends_on = [google_project_service.apis["storage.googleapis.com"]]
}
