resource "google_service_account" "runtime" {
  for_each = toset(["api", "worker", "pubsub", "tasks", "schedule"])

  project      = var.project_id
  account_id   = "${var.name}-${each.key}"
  display_name = "${var.name} ${each.key}"

  depends_on = [google_project_service.apis["iam.googleapis.com"]]
}

resource "google_project_iam_member" "firestore" {
  project = var.project_id
  role    = "roles/datastore.user"
  member  = google_service_account.runtime["api"].member

  condition {
    title      = "${var.name}-database-only"
    expression = "resource.name == '${google_firestore_database.app.id}' || resource.name.startsWith('${google_firestore_database.app.id}/')"
  }
}

resource "google_project_iam_member" "firebase" {
  project = var.project_id
  role    = "roles/firebaseauth.viewer"
  member  = google_service_account.runtime["api"].member

  depends_on = [google_identity_platform_config.auth]
}

resource "google_storage_bucket_iam_member" "api" {
  bucket = google_storage_bucket.files.name
  role   = "roles/storage.objectUser"
  member = google_service_account.runtime["api"].member
}

resource "google_service_account_iam_member" "storage_signer" {
  service_account_id = google_service_account.runtime["api"].name
  role               = "roles/iam.serviceAccountTokenCreator"
  member             = google_service_account.runtime["api"].member

  depends_on = [google_project_service.apis["iamcredentials.googleapis.com"]]
}

resource "google_secret_manager_secret_iam_member" "api" {
  for_each = toset(values(local.secret_env))

  project   = var.project_id
  secret_id = each.key
  role      = "roles/secretmanager.secretAccessor"
  member    = google_service_account.runtime["api"].member

  depends_on = [google_project_service.apis["secretmanager.googleapis.com"]]
}
