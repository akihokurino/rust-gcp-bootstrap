locals {
  worker_commands = {
    pubsub = "/app/async_pubsub_fn"
    tasks  = "/app/async_cloud_tasks_fn"
    sync   = "/app/sync_fn"
  }
  worker_callers = {
    pubsub = google_service_account.runtime["pubsub"].member
    tasks  = google_service_account.runtime["tasks"].member
    sync   = google_service_account.runtime["api"].member
  }
  runtime_env = {
    ENV                   = "dev"
    GOOGLE_CLOUD_PROJECT  = var.project_id
    FIREBASE_PROJECT_ID   = var.project_id
    FIRESTORE_DATABASE_ID = google_firestore_database.app.name
  }
  api_env = var.image == null ? {} : merge(local.runtime_env, {
    ADMIN_EMAILS                        = join(",", var.admin_emails)
    CORS_ALLOWED_ORIGINS                = join(",", var.cors_allowed_origins)
    STORAGE_BUCKET                      = google_storage_bucket.files.name
    RESIZE_IMAGES                       = tostring(var.resize_images)
    FROM_EMAIL_ADDRESS                  = var.from_email_address
    PUBSUB_TOPIC                        = google_pubsub_topic.async.id
    CLOUD_TASKS_QUEUE                   = google_cloud_tasks_queue.async.id
    CLOUD_TASKS_HANDLER_URL             = google_cloud_run_v2_service.worker["tasks"].uri
    CLOUD_TASKS_INVOKER_SERVICE_ACCOUNT = google_service_account.runtime["tasks"].email
    SYNC_TASK_URL                       = google_cloud_run_v2_service.worker["sync"].uri
  })
  secret_env = { for key, value in {
    SENDGRID_API_KEY = var.sendgrid_api_key_secret
    SENTRY_DSN       = var.sentry_dsn_secret
  } : key => value if value != null }
}

resource "google_cloud_run_v2_service" "api" {
  count = var.image == null ? 0 : 1

  project              = var.project_id
  name                 = var.name
  location             = var.region
  ingress              = "INGRESS_TRAFFIC_ALL"
  invoker_iam_disabled = true
  deletion_protection  = true

  template {
    service_account                  = google_service_account.runtime["api"].email
    timeout                          = "60s"
    max_instance_request_concurrency = 40

    scaling {
      max_instance_count = 2
    }

    containers {
      image = var.image

      ports {
        container_port = 8080
      }

      resources {
        limits            = { cpu = "1", memory = "512Mi" }
        startup_cpu_boost = true
      }

      dynamic "env" {
        for_each = local.api_env
        content {
          name  = env.key
          value = env.value
        }
      }

      dynamic "env" {
        for_each = local.secret_env
        content {
          name = env.key
          value_source {
            secret_key_ref {
              secret  = env.value
              version = "latest"
            }
          }
        }
      }

      startup_probe {
        http_get {
          path = "/healthz"
        }
        period_seconds    = 5
        failure_threshold = 12
      }
    }
  }

  depends_on = [
    google_project_service.apis["run.googleapis.com"],
    google_project_iam_member.firestore,
    google_project_iam_member.firebase,
    google_storage_bucket_iam_member.api,
    google_service_account_iam_member.storage_signer,
    google_secret_manager_secret_iam_member.api,
  ]
}

resource "google_cloud_run_v2_service" "worker" {
  for_each = var.image == null ? {} : local.worker_commands

  project              = var.project_id
  location             = var.region
  name                 = "${var.name}-${each.key}"
  ingress              = "INGRESS_TRAFFIC_ALL"
  invoker_iam_disabled = false
  deletion_protection  = true

  template {
    service_account = google_service_account.runtime["worker"].email
    timeout         = "60s"

    scaling {
      max_instance_count = 2
    }

    containers {
      image   = var.image
      command = [each.value]

      ports {
        container_port = 8080
      }

      resources {
        limits = { cpu = "1", memory = "512Mi" }
      }

      dynamic "env" {
        for_each = local.runtime_env
        content {
          name  = env.key
          value = env.value
        }
      }
    }
  }

  depends_on = [google_project_service.apis["run.googleapis.com"]]
}

resource "google_cloud_run_v2_service_iam_member" "worker" {
  for_each = google_cloud_run_v2_service.worker

  project  = var.project_id
  location = var.region
  name     = each.value.name
  role     = "roles/run.invoker"
  member   = local.worker_callers[each.key]
}

resource "google_cloud_run_v2_job" "batch" {
  count = var.image == null ? 0 : 1

  project             = var.project_id
  location            = var.region
  name                = "${var.name}-batch"
  deletion_protection = true

  template {
    template {
      service_account = google_service_account.runtime["worker"].email
      max_retries     = 1
      timeout         = "300s"

      containers {
        image   = var.image
        command = ["/app/batch_fn"]

        resources {
          limits = { cpu = "1", memory = "512Mi" }
        }

        dynamic "env" {
          for_each = local.runtime_env
          content {
            name  = env.key
            value = env.value
          }
        }
      }
    }
  }

  depends_on = [google_project_service.apis["run.googleapis.com"]]
}
