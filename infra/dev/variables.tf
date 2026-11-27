variable "project_id" {
  description = "Existing, billing-enabled Google Cloud project."
  type        = string
}

variable "region" {
  description = "Region for Cloud Run, Firestore, GCS, and the task queue."
  type        = string
  default     = "asia-northeast1"
}

variable "name" {
  description = "Prefix for application resources. Use 6 to 21 lowercase letters, digits, or hyphens."
  type        = string
  default     = "rust-gcp-bootstrap"

  validation {
    condition     = can(regex("^[a-z][a-z0-9-]{4,19}[a-z0-9]$", var.name))
    error_message = "name must be 6–21 characters, start with a letter, and end with a letter or digit."
  }
}

variable "image" {
  description = "Artifact Registry image for the API and workers. Leave null until the image is published."
  type        = string
  default     = null
}

variable "firestore_database_id" {
  description = "Name of the Firestore Native database."
  type        = string
  default     = "app-db"

  validation {
    condition = var.firestore_database_id == "(default)" || (
      can(regex("^[a-z][a-z0-9-]{2,61}[a-z0-9]$", var.firestore_database_id)) &&
      !can(regex("^[0-9a-f]{8}(-[0-9a-f]{4}){3}-[0-9a-f]{12}$", var.firestore_database_id))
    )
    error_message = "Use (default) or a Firestore database ID of 4–63 lowercase letters, digits, or hyphens that starts with a letter, ends with a letter or digit, and is not a UUID."
  }
}

variable "admin_emails" {
  description = "Verified Firebase emails allowed to use the admin GraphQL API."
  type        = list(string)
  default     = []
}

variable "cors_allowed_origins" {
  description = "Exact browser origins allowed by the API and GCS."
  type        = list(string)
  default     = []
}

variable "firebase_authorized_domains" {
  description = "Additional hostnames authorized for Firebase Auth."
  type        = list(string)
  default     = []
}

variable "resize_images" {
  description = "Enable WebP resizing for signed download URLs."
  type        = bool
  default     = false
}

variable "from_email_address" {
  description = "Verified SendGrid sender address."
  type        = string
  default     = ""
}

variable "sendgrid_api_key_secret" {
  description = "Existing Secret Manager secret ID in this project, with an enabled version."
  type        = string
  default     = null
}

variable "sentry_dsn_secret" {
  description = "Existing Secret Manager secret ID in this project, with an enabled version."
  type        = string
  default     = null
}

variable "batch_schedule" {
  description = "Optional Cloud Scheduler cron expression for the batch job, in Asia/Tokyo."
  type        = string
  default     = null
}

variable "batch_schedule_paused" {
  description = "Keep the batch schedule paused while verifying the deployment."
  type        = bool
  default     = true
}
