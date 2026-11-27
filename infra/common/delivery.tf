resource "google_pubsub_topic" "async" {
  project = var.project_id
  name    = "${var.name}-async"

  depends_on = [google_project_service.apis["pubsub.googleapis.com"]]
}

resource "google_pubsub_topic_iam_member" "publisher" {
  project = var.project_id
  topic   = google_pubsub_topic.async.name
  role    = "roles/pubsub.publisher"
  member  = google_service_account.runtime["api"].member
}

resource "google_project_service_identity" "pubsub" {
  provider = google-beta
  project  = var.project_id
  service  = google_project_service.apis["pubsub.googleapis.com"].service
}

resource "google_service_account_iam_member" "pubsub_token" {
  service_account_id = google_service_account.runtime["pubsub"].name
  role               = "roles/iam.serviceAccountTokenCreator"
  member             = "serviceAccount:${google_project_service_identity.pubsub.email}"
}

resource "google_pubsub_subscription" "worker" {
  count = var.image == null ? 0 : 1

  project              = var.project_id
  name                 = "${var.name}-worker"
  topic                = google_pubsub_topic.async.id
  ack_deadline_seconds = 60

  push_config {
    push_endpoint = google_cloud_run_v2_service.worker["pubsub"].uri
    oidc_token {
      service_account_email = google_service_account.runtime["pubsub"].email
      audience              = google_cloud_run_v2_service.worker["pubsub"].uri
    }
  }

  depends_on = [google_service_account_iam_member.pubsub_token, google_cloud_run_v2_service_iam_member.worker]
}

resource "google_cloud_tasks_queue" "async" {
  project  = var.project_id
  location = var.region
  name     = "${var.name}-async"

  depends_on = [google_project_service.apis["cloudtasks.googleapis.com"]]
}

resource "google_cloud_tasks_queue_iam_member" "enqueuer" {
  project  = var.project_id
  location = var.region
  name     = google_cloud_tasks_queue.async.name
  role     = "roles/cloudtasks.enqueuer"
  member   = google_service_account.runtime["api"].member
}

resource "google_service_account_iam_member" "tasks_act_as" {
  service_account_id = google_service_account.runtime["tasks"].name
  role               = "roles/iam.serviceAccountUser"
  member             = google_service_account.runtime["api"].member
}

resource "google_cloud_run_v2_job_iam_member" "schedule" {
  count = var.image == null || var.batch_schedule == null ? 0 : 1

  project  = var.project_id
  location = var.region
  name     = google_cloud_run_v2_job.batch[0].name
  role     = "roles/run.invoker"
  member   = google_service_account.runtime["schedule"].member
}

resource "google_cloud_scheduler_job" "batch" {
  count = var.image == null || var.batch_schedule == null ? 0 : 1

  project   = var.project_id
  region    = var.region
  name      = "${var.name}-batch"
  schedule  = var.batch_schedule
  time_zone = "Asia/Tokyo"
  paused    = var.batch_schedule_paused

  http_target {
    http_method = "POST"
    uri         = "https://run.googleapis.com/v2/${google_cloud_run_v2_job.batch[0].id}:run"

    oauth_token {
      service_account_email = google_service_account.runtime["schedule"].email
      scope                 = "https://www.googleapis.com/auth/cloud-platform"
    }
  }

  depends_on = [google_project_service.apis["cloudscheduler.googleapis.com"], google_cloud_run_v2_job_iam_member.schedule]
}
